use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::Utc;
use civic1_domain::approx_public_coord;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    auth::extract_auth,
    error::ApiResult,
    state::{record_audit, AppState, GrievanceRecord, NotificationRecord},
};

pub async fn get_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let store = state.inner.read().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let user = store.users.get(&uid).unwrap();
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
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let updated = {
        let user = store.users.get_mut(&uid).unwrap();
        if let Some(name) = body.display_name {
            user.display_name = name;
        }
        if let Some(lang) = body.preferred_language {
            user.preferred_language = lang;
        }
        user.clone()
    };
    Ok(Json(json!({ "profile": updated })))
}

pub async fn export_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let store = state.inner.read().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let user = store.users.get(&uid).cloned();
    let grievances: Vec<&GrievanceRecord> = store
        .grievances
        .values()
        .filter(|g| g.reporter_user_id == uid)
        .collect();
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
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, role) = extract_auth(&headers, &store)?;
    if let Some(user) = store.users.get_mut(&uid) {
        user.display_name = "Deleted User".to_string();
        user.status = "deleted".to_string();
    }
    for g in store.grievances.values_mut() {
        if g.reporter_user_id == uid {
            g.original_description = "[REDACTED_DELETED_USER]".to_string();
            g.public_redacted_description = "[REDACTED_DELETED_USER]".to_string();
            g.latitude = approx_public_coord(g.latitude);
            g.longitude = approx_public_coord(g.longitude);
        }
    }
    store.tokens.retain(|_, t| t.user_id != uid);
    record_audit(
        &mut store,
        Some(&uid),
        &role,
        "dpdp_account_deleted",
        "user",
        &uid,
    );
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({
            "user_id": uid,
            "status": "deleted",
            "pii_scrubbed": true
        })),
    ))
}

pub async fn list_notifications(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let store = state.inner.read().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let items: Vec<&NotificationRecord> = store
        .notifications
        .iter()
        .filter(|n| n.user_id == uid)
        .collect();
    Ok(Json(json!({ "notifications": items })))
}
