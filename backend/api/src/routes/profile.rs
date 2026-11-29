use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    auth::extract_auth,
    error::{api_error, repo_err_to_api, ApiResult},
    state::AppState,
};

pub async fn get_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (uid, _) = extract_auth(&headers, &state).await?;
    let user = state
        .repo
        .get_user(uid)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "User not found"))?;
    Ok(Json(json!({ "profile": user })))
}

#[derive(Deserialize)]
pub struct ProfilePatchBody {
    display_name: Option<String>,
    preferred_language: Option<String>,
}

pub async fn patch_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ProfilePatchBody>,
) -> ApiResult<Json<Value>> {
    let (uid, _) = extract_auth(&headers, &state).await?;
    let updated = state
        .repo
        .update_user_profile(uid, body.display_name, body.preferred_language)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "User not found"))?;
    Ok(Json(json!({ "profile": updated })))
}

pub async fn export_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (uid, _) = extract_auth(&headers, &state).await?;
    let user = state.repo.get_user(uid).await.map_err(repo_err_to_api)?;
    let grievances = state
        .repo
        .list_grievances_by_reporter(uid)
        .await
        .map_err(repo_err_to_api)?;
    Ok(Json(json!({
        "user": user,
        "grievances": grievances,
        "exported_at": Utc::now().to_rfc3339()
    })))
}

pub async fn delete_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let (uid, role) = extract_auth(&headers, &state).await?;
    state
        .repo
        .delete_user_account(uid)
        .await
        .map_err(repo_err_to_api)?;
    let uid_str = uid.to_string();
    state
        .repo
        .record_audit(
            Some(uid),
            &role,
            "dpdp_account_deleted",
            "user",
            &uid_str,
            json!({}),
        )
        .await
        .map_err(repo_err_to_api)?;
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({
            "user_id": uid_str,
            "status": "deleted",
            "pii_scrubbed": true
        })),
    ))
}

pub async fn list_notifications(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (uid, _) = extract_auth(&headers, &state).await?;
    let items = state
        .repo
        .list_notifications(uid)
        .await
        .map_err(repo_err_to_api)?;
    Ok(Json(json!({ "notifications": items })))
}
