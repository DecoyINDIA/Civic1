use axum::{extract::State, http::StatusCode, Json};
use chrono::{Duration, Utc};
use rand::{rngs::OsRng, Rng};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    config::{should_echo_dev_otp, MAX_OTP_ATTEMPTS, OTP_TTL_SECONDS},
    error::{api_error, ApiResult},
    state::{AppState, OtpRecord, TokenRecord, UserRecord},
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
    let mut store = state.inner.write().expect("lock poisoned");
    store.otps.insert(
        body.identifier.clone(),
        OtpRecord {
            code: code.clone(),
            attempts: 0,
            issued_at: Utc::now(),
        },
    );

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
    let mut store = state.inner.write().expect("lock poisoned");
    let is_expired = match store.otps.get(&body.identifier) {
        Some(rec) => {
            Utc::now().signed_duration_since(rec.issued_at) >= Duration::seconds(OTP_TTL_SECONDS)
        }
        None => {
            return Err(api_error(
                StatusCode::UNAUTHORIZED,
                "invalid_otp",
                "Invalid or expired OTP code.",
            ));
        }
    };
    if is_expired {
        store.otps.remove(&body.identifier);
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_otp",
            "Invalid or expired OTP code.",
        ));
    }
    let rec = store.otps.get_mut(&body.identifier).ok_or_else(|| {
        api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_otp",
            "Invalid or expired OTP code.",
        )
    })?;
    if rec.attempts >= MAX_OTP_ATTEMPTS {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "otp_locked",
            "Too many failed OTP attempts; request a new OTP.",
        ));
    }
    if rec.code != body.code {
        rec.attempts += 1;
        if rec.attempts >= MAX_OTP_ATTEMPTS {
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
    store.otps.remove(&body.identifier);

    let user = if let Some(uid) = store.identifier_to_user.get(&body.identifier).cloned() {
        store.users.get(&uid).cloned().unwrap()
    } else {
        let uid = Uuid::new_v4().to_string();
        let rec = UserRecord {
            id: uid.clone(),
            display_name: body.display_name.unwrap_or_else(|| "Citizen".to_string()),
            preferred_language: body.language.unwrap_or_else(|| "en".to_string()),
            role: "citizen".to_string(),
            status: "active".to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        store
            .identifier_to_user
            .insert(body.identifier, uid.clone());
        store.users.insert(uid, rec.clone());
        rec
    };

    let token = format!("civic1_{}", Uuid::new_v4());
    store.tokens.insert(
        token.clone(),
        TokenRecord {
            user_id: user.id.clone(),
            role: user.role.clone(),
        },
    );

    Ok(Json(json!({
        "user": user,
        "access_token": token,
        "token_type": "Bearer"
    })))
}
