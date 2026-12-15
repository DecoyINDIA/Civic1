use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::{Duration, Utc};
use rand::{rngs::OsRng, Rng};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::extract_auth_session,
    config::{
        should_echo_dev_otp, ACCESS_TOKEN_TTL_SECONDS, MAX_OTP_ATTEMPTS, OTP_LOCKOUT_SECONDS,
        OTP_RATE_WINDOW_SECONDS, OTP_REQUEST_RATE_LIMIT_MAX, OTP_TTL_SECONDS,
        OTP_VERIFY_FAIL_LOCKOUT_THRESHOLD, REFRESH_TOKEN_TTL_DAYS,
    },
    error::{api_error, repo_err_to_api, ApiResult},
    repo::hash_identifier,
    state::AppState,
};

#[derive(Deserialize)]
pub struct OtpRequestBody {
    identifier: String,
    #[serde(default = "default_channel")]
    channel: String,
}

fn default_channel() -> String {
    "phone_otp".to_string()
}

/// Canonical form used for hashing/lookup and delivery: emails are trimmed and
/// lower-cased; phone numbers drop spaces, hyphens and parentheses.
pub fn normalize_identifier(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains('@') {
        trimmed.to_ascii_lowercase()
    } else {
        trimmed
            .chars()
            .filter(|c| !matches!(c, ' ' | '-' | '(' | ')'))
            .collect()
    }
}

fn is_valid_phone(id: &str) -> bool {
    let digits = id.strip_prefix('+').unwrap_or(id);
    (10..=15).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit())
}

fn is_valid_email(id: &str) -> bool {
    id.len() <= 254
        && !id.chars().any(|c| c.is_whitespace() || c.is_control())
        && matches!(id.split_once('@'), Some((local, domain))
            if !local.is_empty() && domain.contains('.') && !domain.contains('@')
                && !domain.starts_with('.') && !domain.ends_with('.'))
}

fn generate_refresh_token() -> String {
    format!(
        "civic1_rt_{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    )
}

pub async fn otp_request(
    State(state): State<AppState>,
    Json(body): Json<OtpRequestBody>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    if body.channel.eq_ignore_ascii_case("aadhaar") {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Aadhaar is never required or accepted for Civic1 citizen registration.",
        ));
    }
    if body.identifier.trim().is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Identifier must not be empty.",
        ));
    }
    let identifier = normalize_identifier(&body.identifier);
    match body.channel.as_str() {
        "phone_otp" if is_valid_phone(&identifier) => {}
        "phone_otp" => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "invalid_identifier",
                "Enter a valid mobile number (10 digits, optionally with country code).",
            ))
        }
        "email_otp" if is_valid_email(&identifier) => {}
        "email_otp" => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "invalid_identifier",
                "Enter a valid email address.",
            ))
        }
        _ => {
            return Err(api_error(
                StatusCode::BAD_REQUEST,
                "unsupported_channel",
                "Supported sign-in channels are phone_otp and email_otp.",
            ))
        }
    }

    let now = Utc::now();
    let id_hash = hash_identifier(&identifier);

    let verify_lock = state
        .repo
        .check_rate_limit(
            "otp_verify_fail",
            &id_hash,
            now,
            OTP_RATE_WINDOW_SECONDS,
            OTP_VERIFY_FAIL_LOCKOUT_THRESHOLD,
        )
        .await
        .map_err(repo_err_to_api)?;
    if !verify_lock.allowed {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "otp_locked",
            "Too many failed verification attempts; try again later.",
        ));
    }

    let req_limit = state
        .repo
        .check_and_record_rate_limit(
            "otp_request",
            &id_hash,
            now,
            OTP_RATE_WINDOW_SECONDS,
            OTP_REQUEST_RATE_LIMIT_MAX,
            Some(OTP_LOCKOUT_SECONDS),
        )
        .await
        .map_err(repo_err_to_api)?;
    if !req_limit.allowed {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "Too many OTP requests; try again later.",
        ));
    }

    let rand_val: u32 = OsRng.gen_range(100_000..1_000_000);
    let code = format!("{rand_val:06}");
    let expires_at = now + Duration::seconds(OTP_TTL_SECONDS);

    state
        .repo
        .upsert_otp(&id_hash, &body.channel, &code, now, expires_at)
        .await
        .map_err(repo_err_to_api)?;

    state
        .otp_provider
        .send_otp(&identifier, &body.channel, &code, OTP_TTL_SECONDS)
        .await
        .map_err(|err| {
            // Log the provider detail server-side; never echo gateway/config details to clients.
            eprintln!("[otp] delivery failed channel={}: {err}", body.channel);
            let message = if body.channel == "phone_otp" {
                "We could not send an SMS code right now. Please try again later or sign in with email."
            } else {
                "We could not send the email code right now. Please try again later."
            };
            api_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "otp_delivery_unavailable",
                message,
            )
        })?;

    let mut payload = json!({
        "identifier": identifier,
        "channel": body.channel,
        "expires_in_seconds": OTP_TTL_SECONDS
    });
    if should_echo_dev_otp() {
        payload["dev_test_otp"] = json!(code);
    }
    Ok((StatusCode::ACCEPTED, Json(payload)))
}

#[derive(Deserialize)]
pub struct OtpVerifyBody {
    identifier: String,
    code: String,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    language: Option<String>,
}

pub async fn otp_verify(
    State(state): State<AppState>,
    Json(body): Json<OtpVerifyBody>,
) -> ApiResult<Json<Value>> {
    let now = Utc::now();
    let id_hash = hash_identifier(&normalize_identifier(&body.identifier));

    let verify_lock = state
        .repo
        .check_rate_limit(
            "otp_verify_fail",
            &id_hash,
            now,
            OTP_RATE_WINDOW_SECONDS,
            OTP_VERIFY_FAIL_LOCKOUT_THRESHOLD,
        )
        .await
        .map_err(repo_err_to_api)?;
    if !verify_lock.allowed {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "otp_locked",
            "Too many failed OTP attempts; try again later.",
        ));
    }

    let rec = match state
        .repo
        .get_otp(&id_hash)
        .await
        .map_err(repo_err_to_api)?
    {
        Some(r) => r,
        None => {
            let rl = state
                .repo
                .check_and_record_rate_limit(
                    "otp_verify_fail",
                    &id_hash,
                    now,
                    OTP_RATE_WINDOW_SECONDS,
                    OTP_VERIFY_FAIL_LOCKOUT_THRESHOLD,
                    Some(OTP_LOCKOUT_SECONDS),
                )
                .await
                .map_err(repo_err_to_api)?;
            if !rl.allowed {
                return Err(api_error(
                    StatusCode::TOO_MANY_REQUESTS,
                    "otp_locked",
                    "Too many failed OTP attempts; try again later.",
                ));
            }
            return Err(api_error(
                StatusCode::UNAUTHORIZED,
                "invalid_otp",
                "Invalid or expired OTP code.",
            ));
        }
    };

    if now >= rec.expires_at
        || now.signed_duration_since(rec.issued_at) >= Duration::seconds(OTP_TTL_SECONDS)
    {
        let _ = state.repo.delete_otp(&id_hash).await;
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_otp",
            "Invalid or expired OTP code.",
        ));
    }

    if rec.attempts >= MAX_OTP_ATTEMPTS {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "otp_locked",
            "Too many failed OTP attempts; request a new OTP.",
        ));
    }

    if rec.code != body.code {
        let attempts = state
            .repo
            .increment_otp_attempts(&id_hash)
            .await
            .map_err(repo_err_to_api)?;
        let rl = state
            .repo
            .check_and_record_rate_limit(
                "otp_verify_fail",
                &id_hash,
                now,
                OTP_RATE_WINDOW_SECONDS,
                OTP_VERIFY_FAIL_LOCKOUT_THRESHOLD,
                Some(OTP_LOCKOUT_SECONDS),
            )
            .await
            .map_err(repo_err_to_api)?;
        if attempts >= MAX_OTP_ATTEMPTS || !rl.allowed {
            return Err(api_error(
                StatusCode::TOO_MANY_REQUESTS,
                "otp_locked",
                "Too many failed OTP attempts; try again later.",
            ));
        }
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_otp",
            "Invalid or expired OTP code.",
        ));
    }

    state
        .repo
        .delete_otp(&id_hash)
        .await
        .map_err(repo_err_to_api)?;
    let _ = state
        .repo
        .clear_rate_limit("otp_verify_fail", &id_hash)
        .await;

    let provider = match rec.channel.as_str() {
        "email_otp" | "google" | "passkey" => rec.channel.as_str(),
        _ => "phone_otp",
    };
    let display_name = body.display_name.unwrap_or_else(|| "Citizen".to_string());
    let language = body.language.unwrap_or_else(|| "en".to_string());
    let user = state
        .repo
        .get_or_create_citizen(provider, &id_hash, &display_name, &language)
        .await
        .map_err(repo_err_to_api)?;

    if user.status != "active" {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Account is inactive or deleted.",
        ));
    }

    let uid = Uuid::parse_str(&user.id).map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid_user_id",
            "Stored user ID is invalid",
        )
    })?;

    let session_id = Uuid::new_v4();
    let access_token = state
        .jwt_keys
        .sign_access_token(uid, &user.role, session_id, ACCESS_TOKEN_TTL_SECONDS)
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "token_issue_failed", &e))?;
    let refresh_token = generate_refresh_token();
    let token_hash = hash_identifier(&access_token);
    let refresh_hash = hash_identifier(&refresh_token);
    let access_expires_at = now + Duration::seconds(ACCESS_TOKEN_TTL_SECONDS);
    let refresh_expires_at = now + Duration::days(REFRESH_TOKEN_TTL_DAYS);

    state
        .repo
        .create_auth_session(
            session_id,
            &token_hash,
            uid,
            &user.role,
            access_expires_at,
            &refresh_hash,
            refresh_expires_at,
        )
        .await
        .map_err(repo_err_to_api)?;

    Ok(Json(json!({
        "user": user,
        "access_token": access_token,
        "refresh_token": refresh_token,
        "token_type": "Bearer",
        "expires_in_seconds": ACCESS_TOKEN_TTL_SECONDS
    })))
}

#[derive(Deserialize)]
pub struct RefreshTokenBody {
    refresh_token: String,
}

pub async fn refresh_token(
    State(state): State<AppState>,
    Json(body): Json<RefreshTokenBody>,
) -> ApiResult<Json<Value>> {
    if body.refresh_token.trim().is_empty() {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_refresh_token",
            "Missing refresh token.",
        ));
    }

    let now = Utc::now();
    let current_hash = hash_identifier(&body.refresh_token);
    let new_refresh_token = generate_refresh_token();
    let new_refresh_hash = hash_identifier(&new_refresh_token);
    let new_access_expires = now + Duration::seconds(ACCESS_TOKEN_TTL_SECONDS);
    let new_refresh_expires = now + Duration::days(REFRESH_TOKEN_TTL_DAYS);

    let (session_id, user, role) = state
        .repo
        .rotate_refresh_session(
            &current_hash,
            &new_refresh_hash,
            new_access_expires,
            new_refresh_expires,
        )
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| {
            api_error(
                StatusCode::UNAUTHORIZED,
                "invalid_refresh_token",
                "Invalid, expired, or revoked refresh token.",
            )
        })?;

    if user.status != "active" {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Account is inactive or deleted.",
        ));
    }

    let uid = Uuid::parse_str(&user.id).map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid_user_id",
            "Stored user ID is invalid",
        )
    })?;

    let access_token = state
        .jwt_keys
        .sign_access_token(uid, &role, session_id, ACCESS_TOKEN_TTL_SECONDS)
        .map_err(|e| api_error(StatusCode::INTERNAL_SERVER_ERROR, "token_issue_failed", &e))?;

    Ok(Json(json!({
        "access_token": access_token,
        "refresh_token": new_refresh_token,
        "token_type": "Bearer",
        "expires_in_seconds": ACCESS_TOKEN_TTL_SECONDS
    })))
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    let (uid, role, sid) = extract_auth_session(&headers, &state).await?;
    let revoked = state
        .repo
        .revoke_session(sid)
        .await
        .map_err(repo_err_to_api)?;
    let _ = state
        .repo
        .record_audit(
            Some(uid),
            &role,
            "auth_logout",
            "auth_session",
            &sid.to_string(),
            json!({ "revoked": revoked }),
        )
        .await;
    Ok(Json(json!({ "revoked": revoked })))
}
