pub mod admin;
pub mod auth;
pub mod evidence;
pub mod grievance;
pub mod profile;
pub mod public;

use axum::{
    extract::DefaultBodyLimit,
    routing::{get, post},
    Json, Router,
};
use serde_json::{json, Value};

use crate::state::AppState;

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "civic1-api",
        "pilot_geography": "Bhubaneswar, Odisha",
        "government_affiliation": false
    }))
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/v1/health", get(health))
        .route("/v1/auth/otp/request", post(auth::otp_request))
        .route("/v1/auth/otp/verify", post(auth::otp_verify))
        .route("/v1/auth/refresh", post(auth::refresh_token))
        .route("/v1/auth/logout", post(auth::logout))
        .route(
            "/v1/profile",
            get(profile::get_profile).patch(profile::patch_profile),
        )
        .route("/v1/profile/export", post(profile::export_profile))
        .route("/v1/profile/delete", post(profile::delete_profile))
        .route("/v1/categories", get(public::list_categories))
        .route("/v1/authorities", get(public::list_authorities))
        .route("/v1/classify", post(public::classify_handler))
        .route(
            "/v1/jurisdictions/resolve",
            post(public::resolve_jurisdiction_handler),
        )
        .route(
            "/v1/grievances",
            post(grievance::create_grievance).get(grievance::list_my_grievances),
        )
        .route("/v1/grievances/:id", get(grievance::get_grievance))
        .route(
            "/v1/grievances/:id/confirm-submit",
            post(grievance::confirm_submit),
        )
        .route(
            "/v1/grievances/:id/official-reference",
            post(grievance::record_official_ref),
        )
        .route(
            "/v1/grievances/:id/escalate",
            post(grievance::escalate_handler),
        )
        .route(
            "/v1/grievances/:id/verify-resolution",
            post(grievance::verify_resolution_handler),
        )
        .route(
            "/v1/grievances/:id/evidence",
            post(evidence::upload_evidence).layer(DefaultBodyLimit::disable()),
        )
        .route("/v1/evidence/:id", get(evidence::fetch_evidence))
        .route("/v1/public/issues", get(public::list_public_issues))
        .route("/v1/public/map", get(public::public_map))
        .route(
            "/v1/public/issues/:id/confirm",
            post(public::confirm_public_issue),
        )
        .route(
            "/v1/public/issues/:id/comments",
            post(public::add_public_comment),
        )
        .route("/v1/notifications", get(profile::list_notifications))
        .route("/v1/moderation/cases", get(admin::list_moderation_cases))
        .route("/v1/admin/audit-logs", get(admin::list_audit_logs))
        .route("/v1/admin/metrics", get(admin::admin_metrics))
        .with_state(state)
}
