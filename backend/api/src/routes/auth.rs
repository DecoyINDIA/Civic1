use axum::{extract::State, http::StatusCode, Json};
use chrono::{Duration, Utc};
use rand::{rngs::OsRng, Rng};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    config::{should_echo_dev_otp, MAX_OTP_ATTEMPTS, OTP_TTL_SECONDS},
    error::{api_error, repo_err_to_api, ApiResult},
    repo::hash_identifier,
    state::AppState,
};

const SESSION_TTL_DAYS: i64 = 30;

#[derive(Deserialize)]
pub struct OtpRequestBody {
    identifier: String,
    #[serde(default = "default_channel")]
    channel: String,
}

fn default_channel() -> String {
    "phone_otp".to_string()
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
    let rand_val: u32 = OsRng.gen_range(100_000..1_000_000);
    let code = format!("{rand_val:06}");
    let now = Utc::now();
    let expires_at = now + Duration::seconds(OTP_TTL_SECONDS);
    let id_hash = hash_identifier(&body.identifier);

    state
        .repo
        .upsert_otp(&id_hash, &body.channel, &code, now, expires_at)
        .await
        .map_err(repo_err_to_api)?;

    let mut payload = json!({
        "identifier": body.identifier,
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
    let id_hash = hash_identifier(&body.identifier);
    let rec = state
        .repo
        .get_otp(&id_hash)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| {
            api_error(
                StatusCode::UNAUTHORIZED,
                "invalid_otp",
                "Invalid or expired OTP code.",
            )
        })?;

    if Utc::now() >= rec.expires_at
        || Utc::now().signed_duration_since(rec.issued_at) >= Duration::seconds(OTP_TTL_SECONDS)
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
        if attempts >= MAX_OTP_ATTEMPTS {
            return Err(api_error(
                StatusCode::TOO_MANY_REQUESTS,
                "otp_locked",
                "Too many failed OTP attempts; request a new OTP.",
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

    let uid = Uuid::parse_str(&user.id).map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid_user_id",
            "Stored user ID is invalid",
        )
    })?;
    let token = format!("civic1_{}", Uuid::new_v4());
    let token_hash = hash_identifier(&token);
    let expires_at = Utc::now() + Duration::days(SESSION_TTL_DAYS);
    state
        .repo
        .create_session(&token_hash, uid, &user.role, expires_at)
        .await
        .map_err(repo_err_to_api)?;

    Ok(Json(json!({
        "user": user,
        "access_token": token,
        "token_type": "Bearer"
    })))
}
