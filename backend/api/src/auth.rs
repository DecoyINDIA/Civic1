use axum::http::{HeaderMap, StatusCode};
use uuid::Uuid;

use crate::{
    error::{api_error, repo_err_to_api, ApiResult},
    repo::hash_identifier,
    state::AppState,
};

pub async fn extract_auth(headers: &HeaderMap, state: &AppState) -> ApiResult<(Uuid, String)> {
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
    let token_hash = hash_identifier(token);
    let (user, role) = state
        .repo
        .get_session_user(&token_hash)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| {
            api_error(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Invalid or expired token",
            )
        })?;
    if user.status == "deleted" {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Account has been deleted",
        ));
    }
    let uid = Uuid::parse_str(&user.id).map_err(|_| {
        api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid_user_id",
            "Stored user ID is invalid",
        )
    })?;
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
