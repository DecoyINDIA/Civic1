use axum::http::{HeaderMap, StatusCode};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use uuid::Uuid;

use crate::{
    config::is_dev_or_test_env,
    error::{api_error, repo_err_to_api, ApiResult},
    state::AppState,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtHeader {
    pub alg: String,
    #[serde(default)]
    pub typ: Option<String>,
    pub kid: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub role: String,
    pub sid: String,
    pub jti: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, thiserror::Error)]
pub enum JwtError {
    #[error("malformed JWT")]
    Malformed,
    #[error("unsupported JWT algorithm")]
    UnsupportedAlg,
    #[error("unknown signing key")]
    UnknownKey,
    #[error("invalid JWT signature")]
    InvalidSignature,
    #[error("JWT expired")]
    Expired,
}

#[derive(Debug, Clone)]
pub struct JwtKeyRing {
    primary_kid: String,
    keys: HashMap<String, Vec<u8>>,
}

impl JwtKeyRing {
    pub fn from_keys(primary_kid: String, entries: Vec<(String, String)>) -> Result<Self, String> {
        if primary_kid.trim().is_empty() {
            return Err("Primary JWT key ID (kid) must not be empty".to_string());
        }
        let mut keys = HashMap::new();
        for (kid, secret) in entries {
            let kid = kid.trim().to_string();
            if kid.is_empty() {
                return Err("JWT key ID (kid) must not be empty".to_string());
            }
            if secret.len() < 16 {
                return Err(format!(
                    "JWT secret for kid '{kid}' must be at least 16 bytes"
                ));
            }
            keys.insert(kid, secret.into_bytes());
        }
        if !keys.contains_key(&primary_kid) {
            return Err(format!(
                "Primary JWT kid '{primary_kid}' not found in key ring"
            ));
        }
        Ok(Self { primary_kid, keys })
    }

    pub fn from_env() -> Result<Self, String> {
        let raw = std::env::var("JWT_KEYS")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        match raw {
            Some(spec) => {
                let mut entries = Vec::new();
                for pair in spec.split(',') {
                    let pair = pair.trim();
                    if pair.is_empty() {
                        continue;
                    }
                    let (kid, secret) = pair.split_once(':').ok_or_else(|| {
                        "JWT_KEYS entries must have format 'kid:secret'".to_string()
                    })?;
                    if !is_dev_or_test_env() && secret.trim().len() < 32 {
                        return Err(format!(
                            "JWT secret for kid '{}' must be at least 32 bytes in production",
                            kid.trim()
                        ));
                    }
                    entries.push((kid.trim().to_string(), secret.trim().to_string()));
                }
                let primary_kid = entries
                    .first()
                    .map(|(k, _)| k.clone())
                    .ok_or_else(|| "JWT_KEYS must contain at least one key".to_string())?;
                Self::from_keys(primary_kid, entries)
            }
            None => {
                if is_dev_or_test_env() {
                    Ok(Self::dev_default())
                } else {
                    Err(
                        "JWT_KEYS must be set in production (format: kid1:secret1,kid2:secret2)"
                            .to_string(),
                    )
                }
            }
        }
    }

    pub fn dev_default() -> Self {
        Self::from_keys(
            "dev-v1".to_string(),
            vec![(
                "dev-v1".to_string(),
                "civic1-dev-only-jwt-signing-key-not-for-prod".to_string(),
            )],
        )
        .expect("dev default JWT key ring must be valid")
    }

    pub fn primary_kid(&self) -> &str {
        &self.primary_kid
    }

    pub fn sign_access_token(
        &self,
        user_id: Uuid,
        role: &str,
        session_id: Uuid,
        ttl_seconds: i64,
    ) -> Result<String, String> {
        let key = self
            .keys
            .get(&self.primary_kid)
            .ok_or_else(|| "Primary signing key missing".to_string())?;
        let now = Utc::now().timestamp();
        let header = JwtHeader {
            alg: "HS256".to_string(),
            typ: Some("JWT".to_string()),
            kid: self.primary_kid.clone(),
        };
        let claims = JwtClaims {
            sub: user_id.to_string(),
            role: role.to_string(),
            sid: session_id.to_string(),
            jti: Uuid::new_v4().to_string(),
            iat: now,
            exp: now + ttl_seconds,
        };
        let header_json =
            serde_json::to_vec(&header).map_err(|e| format!("JWT header encode error: {e}"))?;
        let claims_json =
            serde_json::to_vec(&claims).map_err(|e| format!("JWT claims encode error: {e}"))?;
        let signing_input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header_json),
            URL_SAFE_NO_PAD.encode(claims_json)
        );
        let sig = hmac_sha256(key, signing_input.as_bytes());
        Ok(format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(sig)))
    }

    pub fn verify_access_token(&self, token: &str) -> Result<JwtClaims, JwtError> {
        let mut parts = token.split('.');
        let header_b64 = parts.next().ok_or(JwtError::Malformed)?;
        let claims_b64 = parts.next().ok_or(JwtError::Malformed)?;
        let sig_b64 = parts.next().ok_or(JwtError::Malformed)?;
        if parts.next().is_some() {
            return Err(JwtError::Malformed);
        }

        let header_bytes = URL_SAFE_NO_PAD
            .decode(header_b64)
            .map_err(|_| JwtError::Malformed)?;
        let header: JwtHeader =
            serde_json::from_slice(&header_bytes).map_err(|_| JwtError::Malformed)?;
        if header.alg != "HS256" {
            return Err(JwtError::UnsupportedAlg);
        }
        if let Some(typ) = header.typ.as_deref() {
            if !typ.eq_ignore_ascii_case("JWT") {
                return Err(JwtError::Malformed);
            }
        }

        let key = self.keys.get(&header.kid).ok_or(JwtError::UnknownKey)?;
        let sig_bytes = URL_SAFE_NO_PAD
            .decode(sig_b64)
            .map_err(|_| JwtError::Malformed)?;
        let signing_input = format!("{header_b64}.{claims_b64}");
        let expected_sig = hmac_sha256(key, signing_input.as_bytes());
        if !constant_time_eq(&sig_bytes, &expected_sig) {
            return Err(JwtError::InvalidSignature);
        }

        let claims_bytes = URL_SAFE_NO_PAD
            .decode(claims_b64)
            .map_err(|_| JwtError::Malformed)?;
        let claims: JwtClaims =
            serde_json::from_slice(&claims_bytes).map_err(|_| JwtError::Malformed)?;

        if Utc::now().timestamp() >= claims.exp {
            return Err(JwtError::Expired);
        }
        Ok(claims)
    }
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    const BLOCK_SIZE: usize = 64;
    let mut k_block = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        let digest = Sha256::digest(key);
        k_block[..32].copy_from_slice(&digest);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(data);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub async fn extract_auth_session(
    headers: &HeaderMap,
    state: &AppState,
) -> ApiResult<(Uuid, String, Uuid)> {
    let hdr = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let token = hdr
        .strip_prefix("Bearer ")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            api_error(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Missing Bearer token",
            )
        })?;

    let claims = state.jwt_keys.verify_access_token(token).map_err(|_| {
        api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Invalid or expired token",
        )
    })?;

    let sid = Uuid::parse_str(&claims.sid).map_err(|_| {
        api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Invalid session claim",
        )
    })?;
    let claim_uid = Uuid::parse_str(&claims.sub).map_err(|_| {
        api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Invalid subject claim",
        )
    })?;

    let (user, role) = state
        .repo
        .get_session_user_by_id(sid)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| {
            api_error(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Session revoked or expired",
            )
        })?;

    if user.status != "active" {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Account is inactive or deleted",
        ));
    }

    let uid = Uuid::parse_str(&user.id).map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid_user_id",
            "Stored user ID is invalid",
        )
    })?;
    if uid != claim_uid {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Token subject mismatch",
        ));
    }
    Ok((uid, role, sid))
}

pub async fn extract_auth(headers: &HeaderMap, state: &AppState) -> ApiResult<(Uuid, String)> {
    let (uid, role, _) = extract_auth_session(headers, state).await?;
    Ok((uid, role))
}

pub fn is_admin_role(role: &str) -> bool {
    matches!(role, "moderator" | "registry_admin" | "super_admin")
}

pub fn require_admin(role: &str) -> ApiResult<()> {
    if is_admin_role(role) {
        Ok(())
    } else {
        Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Administrative role required.",
        ))
    }
}
