use axum::{extract::State, http::HeaderMap, Json};
use serde_json::{json, Value};

use crate::{
    auth::{extract_auth, require_admin},
    error::{repo_err_to_api, ApiResult},
    state::AppState,
};

pub async fn list_moderation_cases(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (_, role) = extract_auth(&headers, &state).await?;
    require_admin(&role)?;
    let cases = state
        .repo
        .list_moderation_cases()
        .await
        .map_err(repo_err_to_api)?;
    Ok(Json(json!({ "cases": cases })))
}

pub async fn list_audit_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (_, role) = extract_auth(&headers, &state).await?;
    require_admin(&role)?;
    let logs = state
        .repo
        .list_audit_logs()
        .await
        .map_err(repo_err_to_api)?;
    Ok(Json(json!({
        "audit_logs": logs,
        "audit_events": logs
    })))
}

pub async fn admin_metrics(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (_, role) = extract_auth(&headers, &state).await?;
    require_admin(&role)?;
    let metrics = state.repo.admin_metrics().await.map_err(repo_err_to_api)?;
    Ok(Json(serde_json::to_value(metrics).unwrap()))
}
