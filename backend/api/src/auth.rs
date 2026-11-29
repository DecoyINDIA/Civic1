use axum::http::{HeaderMap, StatusCode};

use crate::{
    error::{api_error, ApiResult},
    state::Store,
};

pub fn extract_auth(headers: &HeaderMap, store: &Store) -> ApiResult<(String, String)> {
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
    let rec = store.tokens.get(token).ok_or_else(|| {
        api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Invalid or expired token",
        )
    })?;
    let user = store
        .users
        .get(&rec.user_id)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "unauthorized", "User not found"))?;
    if user.status == "deleted" {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Account has been deleted",
        ));
    }
    Ok((rec.user_id.clone(), rec.role.clone()))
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
