//! Level B submissions must be queued in the transactional outbox, not reported as
//! delivered before any email has been sent.

use std::{path::PathBuf, sync::Arc};

use axum::{body::Body, Router};
use civic1_api::{
    repo::{hash_identifier, InMemoryRepository, Repository},
    routes::build_router,
    state::AppState,
};
use http::{Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

async fn send_json(
    router: &Router,
    method: Method,
    uri: &str,
    token: &str,
    body: Value,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn citizen_token(state: &AppState, phone: &str) -> String {
    let user = state
        .repo
        .get_or_create_citizen("phone_otp", &hash_identifier(phone), "Outbox Citizen", "en")
        .await
        .unwrap();
    let uid = Uuid::parse_str(&user.id).unwrap();
    let sid = Uuid::new_v4();
    state
        .repo
        .create_auth_session(
            sid,
            &hash_identifier(&format!("outbox_access_{sid}")),
            uid,
            "citizen",
            chrono::Utc::now() + chrono::Duration::days(1),
            &hash_identifier(&format!("outbox_refresh_{sid}")),
            chrono::Utc::now() + chrono::Duration::days(7),
        )
        .await
        .unwrap();
    state
        .jwt_keys
        .sign_access_token(uid, "citizen", sid, 900)
        .unwrap()
}

fn dataset_roots() -> Vec<PathBuf> {
    vec![
        PathBuf::from("."),
        PathBuf::from(".."),
        PathBuf::from("../.."),
    ]
}

#[tokio::test]
async fn level_b_submission_is_queued_not_reported_delivered() {
    let mem = Arc::new(InMemoryRepository::new());
    let repo: Arc<dyn Repository> = mem.clone();
    let state = AppState::try_new_with_repo(repo, &dataset_roots())
        .await
        .unwrap();
    let router = build_router(state.clone());
    let token = citizen_token(&state, "+919861000777").await;

    let (st, created) = send_json(
        &router,
        Method::POST,
        "/v1/grievances",
        &token,
        json!({
            "title": "Broken streetlight",
            "description": "Streetlight not working for a week near Saheed Nagar market",
            "latitude": 20.2895,
            "longitude": 85.8445,
            "visibility": "public"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create failed: {created}");
    let gid = created["id"].as_str().unwrap().to_string();

    let authority_id = created["assigned_authority_id"]
        .as_str()
        .or_else(|| created["routing"]["authority_id"].as_str())
        .unwrap_or_default()
        .to_string();
    let authority = state
        .refs
        .authorities
        .get(&authority_id)
        .cloned()
        .unwrap_or_else(|| panic!("unexpected routing result: {created}"));
    assert_eq!(
        authority.submission_capability_level,
        civic1_integrations::CapabilityLevel::B,
        "fixture must route to a Level B (official email) authority, got {authority_id}"
    );

    let (st, sub) = send_json(
        &router,
        Method::POST,
        &format!("/v1/grievances/{gid}/confirm-submit"),
        &token,
        json!({ "idempotency_key": "outbox-test-1" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "confirm-submit failed: {sub}");
    assert_eq!(sub["submission_status"], "queued");
    assert!(sub["official_reference"].is_null());

    // The grievance must not claim delivery before the SMTP worker has sent the email.
    let g = state
        .repo
        .get_grievance(Uuid::parse_str(&gid).unwrap())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        g.internal_status,
        civic1_domain::GrievanceStatus::SubmissionAttempted
    );

    let queued = mem.queued_official_emails().await;
    assert_eq!(queued.len(), 1);
    let item = &queued[0];
    assert_eq!(item.grievance_id.to_string(), gid);
    assert_eq!(item.authority_id, authority_id);
    assert_eq!(item.idempotency_key, "outbox-test-1");
    assert_eq!(
        Some(item.recipient_email.as_str()),
        authority.verified_email.as_deref()
    );
    let subject = item.payload["subject"].as_str().unwrap();
    let body = item.payload["body_text"].as_str().unwrap();
    assert!(subject.contains("Broken streetlight"));
    assert!(body.contains("Saheed Nagar"));
    assert!(item.payload["official_reference"].is_null());

    // Replaying the same idempotency key must not enqueue a second email.
    let (st, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/grievances/{gid}/confirm-submit"),
        &token,
        json!({ "idempotency_key": "outbox-test-1" }),
    )
    .await;
    assert_ne!(st, StatusCode::OK);
    assert_eq!(mem.queued_official_emails().await.len(), 1);
}
