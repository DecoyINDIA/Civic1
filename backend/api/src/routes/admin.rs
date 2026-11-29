use axum::{extract::State, http::HeaderMap, Json};
use civic1_domain::Visibility;
use serde_json::{json, Value};

use crate::{
    auth::{extract_auth, require_admin},
    error::ApiResult,
    state::AppState,
};

pub async fn list_moderation_cases(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let store = state.inner.read().expect("lock poisoned");
    let (_, role) = extract_auth(&headers, &store)?;
    require_admin(&role)?;
    Ok(Json(json!({ "cases": store.moderation_cases })))
}

pub async fn list_audit_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let store = state.inner.read().expect("lock poisoned");
    let (_, role) = extract_auth(&headers, &store)?;
    require_admin(&role)?;
    Ok(Json(json!({
        "audit_logs": store.audit_logs,
        "audit_events": store.audit_logs
    })))
}

pub async fn admin_metrics(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let store = state.inner.read().expect("lock poisoned");
    let (_, role) = extract_auth(&headers, &store)?;
    require_admin(&role)?;
    let total = store.grievances.len();
    let pub_count = store
        .grievances
        .values()
        .filter(|g| g.visibility == Visibility::Public)
        .count();
    let open_mod = store
        .moderation_cases
        .iter()
        .filter(|c| c.status == "open")
        .count();
    Ok(Json(json!({
        "total_grievances": total,
        "public_issues": pub_count,
        "private_grievances": total - pub_count,
        "open_moderation_cases": open_mod
    })))
}
