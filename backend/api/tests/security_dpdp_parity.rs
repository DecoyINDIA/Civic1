use std::{io::Cursor, sync::Arc};

use axum::{body::Body, Router};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use civic1_api::{
    auth::JwtKeyRing, config::OTP_REQUEST_RATE_LIMIT_MAX, otp::LogOnlyDevOtpProvider,
    repo::hash_identifier, routes::build_router, scanner::EICAR_SIGNATURE, state::AppState,
};
use civic1_domain::{approx_public_coord, validate_transition, GrievanceStatus};
use http::{Method, Request, StatusCode};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct EnvGuard {
    _lock: tokio::sync::MutexGuard<'static, ()>,
    saved: Vec<(&'static str, Option<String>)>,
}

impl EnvGuard {
    async fn set_many(vars: &[(&'static str, Option<&str>)]) -> Self {
        let lock = ENV_LOCK.lock().await;
        let mut saved = Vec::with_capacity(vars.len());
        for (k, v) in vars {
            saved.push((*k, std::env::var(k).ok()));
            match v {
                Some(val) => std::env::set_var(k, val),
                None => std::env::remove_var(k),
            }
        }
        Self { _lock: lock, saved }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (k, prev) in self.saved.iter().rev() {
            match prev {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }
}

async fn send_json(
    router: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    send_json_with_headers(router, method, uri, token, &[], body).await
}

async fn send_json_with_headers(
    router: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    extra_headers: &[(&str, &str)],
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(t) = token {
        builder = builder.header("authorization", format!("Bearer {t}"));
    }
    for (k, v) in extra_headers {
        builder = builder.header(*k, *v);
    }
    let bytes = match body {
        Some(v) => serde_json::to_vec(&v).unwrap(),
        None => Vec::new(),
    };
    let req = builder.body(Body::from(bytes)).unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let resp_bytes = axum::body::to_bytes(resp.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    let val = serde_json::from_slice(&resp_bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn create_user_token(
    state: &AppState,
    phone: &str,
    role: &str,
    name: &str,
) -> (Uuid, String) {
    let id_hash = hash_identifier(phone);
    let user = state
        .repo
        .get_or_create_citizen("phone_otp", &id_hash, name, "en")
        .await
        .unwrap();
    let uid = Uuid::parse_str(&user.id).unwrap();
    let sid = Uuid::new_v4();
    let access_hash = hash_identifier(&format!("parity_access_{sid}"));
    let refresh_hash = hash_identifier(&format!("parity_refresh_{sid}"));
    state
        .repo
        .create_auth_session(
            sid,
            &access_hash,
            uid,
            role,
            chrono::Utc::now() + chrono::Duration::days(1),
            &refresh_hash,
            chrono::Utc::now() + chrono::Duration::days(7),
        )
        .await
        .unwrap();
    let token = state
        .jwt_keys
        .sign_access_token(uid, role, sid, 900)
        .unwrap();
    (uid, token)
}

fn minimal_jpeg_bytes() -> Vec<u8> {
    let img = DynamicImage::ImageRgba8(RgbaImage::from_pixel(16, 16, Rgba([15, 76, 92, 255])));
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Jpeg).unwrap();
    buf.into_inner()
}

#[tokio::test]
async fn public_coordinate_rounding_and_pii_redaction_parity() {
    let state = AppState::try_new_in_memory().await.unwrap();
    let router = build_router(state.clone());
    let (_, alice_tok) = create_user_token(&state, "+919861000001", "citizen", "Alice").await;

    let (st, created) = send_json(
        &router,
        Method::POST,
        "/v1/grievances",
        Some(&alice_tok),
        Some(json!({
            "title": "Pothole near market",
            "description": "Deep pothole outside shop, call 9861055555 or mail test@example.com; ID 1234 5678 9012",
            "latitude": 20.289765,
            "longitude": 85.847321
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(created["visibility"], "public");

    let (st_feed, feed) = send_json(&router, Method::GET, "/v1/public/issues", None, None).await;
    assert_eq!(st_feed, StatusCode::OK);
    let issues = feed["issues"].as_array().unwrap();
    assert_eq!(issues.len(), 1);
    let desc = issues[0]["description"].as_str().unwrap();
    assert!(!desc.contains("9861055555"));
    assert!(!desc.contains("test@example.com"));
    assert!(!desc.contains("1234 5678 9012"));
    assert!(desc.contains("[REDACTED_PHONE_NUMBER]"));
    assert!(desc.contains("[REDACTED_EMAIL_ADDRESS]"));
    assert!(desc.contains("[REDACTED_AADHAAR_LIKE_ID]"));

    assert_eq!(issues[0]["latitude"].as_f64().unwrap(), 20.29);
    assert_eq!(issues[0]["longitude"].as_f64().unwrap(), 85.847);

    let (st_map, map) = send_json(
        &router,
        Method::GET,
        "/v1/public/map?min_lat=20.19&max_lat=20.38&min_lon=85.75&max_lon=85.92",
        None,
        None,
    )
    .await;
    assert_eq!(st_map, StatusCode::OK);
    let clusters = map["clusters"].as_array().unwrap();
    assert_eq!(clusters.len(), 1);
    let map_issue = &clusters[0]["issues"].as_array().unwrap()[0];
    assert_eq!(map_issue["latitude"].as_f64().unwrap(), 20.29);
    assert_eq!(map_issue["longitude"].as_f64().unwrap(), 85.847);
}

#[tokio::test]
async fn dpdp_private_public_separation_and_isolation_parity() {
    let state = AppState::try_new_in_memory().await.unwrap();
    let router = build_router(state.clone());
    let (_, alice_tok) = create_user_token(&state, "+919861000010", "citizen", "Alice").await;
    let (_, bob_tok) = create_user_token(&state, "+919861000020", "citizen", "Bob").await;

    let (st, priv_g) = send_json(
        &router,
        Method::POST,
        "/v1/grievances",
        Some(&alice_tok),
        Some(json!({
            "title": "Hospital medicine shortage",
            "description": "Medicine unavailable at government hospital OPD for my patient, phone 9861099999",
            "latitude": 20.259123,
            "longitude": 85.825456,
            "visibility": "private"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(priv_g["visibility"], "private");
    let gid = priv_g["id"].as_str().unwrap();

    // Never leaks to public feed or public map
    let (_, feed) = send_json(&router, Method::GET, "/v1/public/issues", None, None).await;
    assert_eq!(feed["issues"].as_array().unwrap().len(), 0);
    let (_, map) = send_json(&router, Method::GET, "/v1/public/map", None, None).await;
    assert_eq!(map["clusters"].as_array().unwrap().len(), 0);

    // Bob cannot view, confirm, or comment on Alice's private grievance
    let (st_bob_get, _) = send_json(
        &router,
        Method::GET,
        &format!("/v1/grievances/{gid}"),
        Some(&bob_tok),
        None,
    )
    .await;
    assert_eq!(st_bob_get, StatusCode::FORBIDDEN);

    let (st_bob_confirm, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/public/issues/{gid}/confirm"),
        Some(&bob_tok),
        Some(json!({ "confirmation_type": "still_exists" })),
    )
    .await;
    assert_eq!(st_bob_confirm, StatusCode::FORBIDDEN);

    let (st_bob_comment, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/public/issues/{gid}/comments"),
        Some(&bob_tok),
        Some(json!({ "body": "Checking private issue" })),
    )
    .await;
    assert_eq!(st_bob_comment, StatusCode::FORBIDDEN);

    // Owner Alice can view
    let (st_alice_get, alice_view) = send_json(
        &router,
        Method::GET,
        &format!("/v1/grievances/{gid}"),
        Some(&alice_tok),
        None,
    )
    .await;
    assert_eq!(st_alice_get, StatusCode::OK);
    assert_eq!(alice_view["id"], gid);
}

#[tokio::test]
async fn dpdp_data_export_and_account_deletion_parity() {
    let state = AppState::try_new_in_memory().await.unwrap();
    let router = build_router(state.clone());
    let (alice_uid, alice_tok) =
        create_user_token(&state, "+919861000030", "citizen", "Alice").await;

    let (st, created) = send_json(
        &router,
        Method::POST,
        "/v1/grievances",
        Some(&alice_tok),
        Some(json!({
            "title": "Leaking water pipe",
            "description": "Pipe leaking near my house, call 9861012345",
            "latitude": 20.289765,
            "longitude": 85.847321
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let gid = created["id"].as_str().unwrap().to_string();

    // Export before deletion
    let (st_exp, exp) = send_json(
        &router,
        Method::POST,
        "/v1/profile/export",
        Some(&alice_tok),
        None,
    )
    .await;
    assert_eq!(st_exp, StatusCode::OK);
    assert_eq!(exp["user"]["id"], alice_uid.to_string());
    assert_eq!(exp["grievances"].as_array().unwrap().len(), 1);

    // Delete account
    let (st_del, del) = send_json(
        &router,
        Method::POST,
        "/v1/profile/delete",
        Some(&alice_tok),
        Some(json!({})),
    )
    .await;
    assert_eq!(st_del, StatusCode::ACCEPTED);
    assert_eq!(del["status"], "deleted");
    assert_eq!(del["pii_scrubbed"], true);

    // Deleted user's token must be rejected
    let (st_after, _) = send_json(
        &router,
        Method::GET,
        "/v1/grievances",
        Some(&alice_tok),
        None,
    )
    .await;
    assert_eq!(st_after, StatusCode::UNAUTHORIZED);

    let (st_prof_after, _) =
        send_json(&router, Method::GET, "/v1/profile", Some(&alice_tok), None).await;
    assert_eq!(st_prof_after, StatusCode::UNAUTHORIZED);

    // Verify repository PII scrubbing & coordinate rounding
    let user_after = state.repo.get_user(alice_uid).await.unwrap().unwrap();
    assert_eq!(user_after.status, "deleted");
    assert_eq!(user_after.display_name, "Deleted User");

    let grievances_after = state
        .repo
        .list_grievances_by_reporter(alice_uid)
        .await
        .unwrap();
    assert_eq!(grievances_after.len(), 1);
    let g_after = &grievances_after[0];
    assert_eq!(g_after.id, gid);
    assert!(!g_after.original_description.contains("9861012345"));
    assert_eq!(g_after.original_description, "[REDACTED_DELETED_USER]");
    assert_eq!(
        g_after.public_redacted_description,
        "[REDACTED_DELETED_USER]"
    );
    assert_eq!(g_after.latitude, approx_public_coord(20.289765));
    assert_eq!(g_after.longitude, approx_public_coord(85.847321));
}

#[tokio::test]
async fn rbac_denial_for_citizen_and_access_for_moderator_parity() {
    let state = AppState::try_new_in_memory().await.unwrap();
    let router = build_router(state.clone());
    let (_, citizen_tok) = create_user_token(&state, "+919861000040", "citizen", "Citizen").await;
    let (_, mod_tok) = create_user_token(&state, "+919861000041", "moderator", "Moderator").await;

    for path in [
        "/v1/moderation/cases",
        "/v1/admin/audit-logs",
        "/v1/admin/metrics",
    ] {
        let (st_cit, _) = send_json(&router, Method::GET, path, Some(&citizen_tok), None).await;
        assert_eq!(
            st_cit,
            StatusCode::FORBIDDEN,
            "citizen must be denied {path}"
        );

        let (st_mod, _) = send_json(&router, Method::GET, path, Some(&mod_tok), None).await;
        assert_eq!(st_mod, StatusCode::OK, "moderator must access {path}");
    }
}

#[tokio::test]
async fn auth_no_otp_echo_aadhaar_reject_lockout_rate_limit_and_token_validation_parity() {
    let _env = EnvGuard::set_many(&[("CIVIC1_ENV", Some("production"))]).await;
    let dev_provider = Arc::new(LogOnlyDevOtpProvider::new());
    let state =
        AppState::try_new_in_memory_with_auth(JwtKeyRing::dev_default(), dev_provider.clone())
            .await
            .unwrap();
    let router = build_router(state.clone());

    // 1. Aadhaar channel explicitly rejected
    let (st_aadhaar, _) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        Some(json!({ "identifier": "123456789012", "channel": "aadhaar" })),
    )
    .await;
    assert_eq!(st_aadhaar, StatusCode::BAD_REQUEST);

    // 2. Expired and tampered JWTs rejected
    let uid = Uuid::new_v4();
    let sid = Uuid::new_v4();
    let expired = state
        .jwt_keys
        .sign_access_token(uid, "citizen", sid, -10)
        .unwrap();
    let (st_exp, _) = send_json(&router, Method::GET, "/v1/profile", Some(&expired), None).await;
    assert_eq!(st_exp, StatusCode::UNAUTHORIZED);

    let valid = state
        .jwt_keys
        .sign_access_token(uid, "citizen", sid, 60)
        .unwrap();
    let tampered = if valid.ends_with("AA") {
        format!("{}BB", &valid[..valid.len() - 2])
    } else {
        format!("{}AA", &valid[..valid.len() - 2])
    };
    let (st_tamp, _) = send_json(&router, Method::GET, "/v1/profile", Some(&tampered), None).await;
    assert_eq!(st_tamp, StatusCode::UNAUTHORIZED);

    // 3. Prod mode does not echo OTP & 5 failed attempts trigger lockout
    let phone_lock = "+919861000099";
    let (st_req, req_body) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        Some(json!({ "identifier": phone_lock, "channel": "phone_otp" })),
    )
    .await;
    assert_eq!(st_req, StatusCode::ACCEPTED);
    assert!(req_body.get("dev_test_otp").is_none());

    for attempt in 1..=5 {
        let (st_v, body_v) = send_json(
            &router,
            Method::POST,
            "/v1/auth/otp/verify",
            None,
            Some(json!({ "identifier": phone_lock, "code": "000000" })),
        )
        .await;
        if attempt < 5 {
            assert_eq!(st_v, StatusCode::UNAUTHORIZED);
        } else {
            assert_eq!(st_v, StatusCode::TOO_MANY_REQUESTS);
            assert_eq!(body_v["error"], "otp_locked");
        }
    }

    let (st_locked_req, _) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        Some(json!({ "identifier": phone_lock, "channel": "phone_otp" })),
    )
    .await;
    assert_eq!(st_locked_req, StatusCode::TOO_MANY_REQUESTS);

    // 4. OTP request rate limit returns 429
    let phone_rl = "+919861000098";
    for _ in 0..OTP_REQUEST_RATE_LIMIT_MAX {
        let (st_ok, _) = send_json(
            &router,
            Method::POST,
            "/v1/auth/otp/request",
            None,
            Some(json!({ "identifier": phone_rl, "channel": "phone_otp" })),
        )
        .await;
        assert_eq!(st_ok, StatusCode::ACCEPTED);
    }
    let (st_rl, _) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        Some(json!({ "identifier": phone_rl, "channel": "phone_otp" })),
    )
    .await;
    assert_eq!(st_rl, StatusCode::TOO_MANY_REQUESTS);

    // 5. Stable user ID across logins + profile GET/PATCH
    let phone_stable = "+919861000077";
    let (st_r1, _) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        Some(json!({ "identifier": phone_stable, "channel": "phone_otp" })),
    )
    .await;
    assert_eq!(st_r1, StatusCode::ACCEPTED);
    let code1 = dev_provider
        .dispatched_records()
        .await
        .last()
        .unwrap()
        .code
        .clone();
    let (st_v1, v1) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/verify",
        None,
        Some(json!({ "identifier": phone_stable, "code": code1, "display_name": "Ramesh" })),
    )
    .await;
    assert_eq!(st_v1, StatusCode::OK);

    let (st_r2, _) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        Some(json!({ "identifier": phone_stable, "channel": "phone_otp" })),
    )
    .await;
    assert_eq!(st_r2, StatusCode::ACCEPTED);
    let code2 = dev_provider
        .dispatched_records()
        .await
        .last()
        .unwrap()
        .code
        .clone();
    let (st_v2, v2) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/verify",
        None,
        Some(json!({ "identifier": phone_stable, "code": code2, "display_name": "Ramesh" })),
    )
    .await;
    assert_eq!(st_v2, StatusCode::OK);
    assert_eq!(v1["user"]["id"], v2["user"]["id"]);

    let tok = v2["access_token"].as_str().unwrap();
    let (st_patch, patched) = send_json(
        &router,
        Method::PATCH,
        "/v1/profile",
        Some(tok),
        Some(json!({ "display_name": "Ramesh B", "preferred_language": "or" })),
    )
    .await;
    assert_eq!(st_patch, StatusCode::OK);
    assert_eq!(patched["profile"]["display_name"], "Ramesh B");
    assert_eq!(patched["profile"]["preferred_language"], "or");
}

#[tokio::test]
async fn evidence_idor_magic_bytes_and_quarantine_parity() {
    let state = AppState::try_new_in_memory().await.unwrap();
    let router = build_router(state.clone());
    let (_, alice_tok) = create_user_token(&state, "+919861000050", "citizen", "Alice").await;
    let (_, bob_tok) = create_user_token(&state, "+919861000051", "citizen", "Bob").await;

    let (st, created) = send_json(
        &router,
        Method::POST,
        "/v1/grievances",
        Some(&alice_tok),
        Some(json!({
            "title": "Broken streetlight",
            "description": "Streetlight out in Saheed Nagar lane 2",
            "latitude": 20.2895,
            "longitude": 85.8475,
            "visibility": "private"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let gid = created["id"].as_str().unwrap();
    let b64_img = STANDARD.encode(minimal_jpeg_bytes());

    // IDOR upload -> 403
    let (st_idor_up, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/grievances/{gid}/evidence"),
        Some(&bob_tok),
        Some(json!({
            "filename": "photo.jpg",
            "mime_type": "image/jpeg",
            "content_base64": b64_img
        })),
    )
    .await;
    assert_eq!(st_idor_up, StatusCode::FORBIDDEN);

    // Missing grievance -> 404
    let missing_id = Uuid::new_v4();
    let (st_404, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/grievances/{missing_id}/evidence"),
        Some(&alice_tok),
        Some(json!({
            "filename": "photo.jpg",
            "mime_type": "image/jpeg",
            "content_base64": b64_img
        })),
    )
    .await;
    assert_eq!(st_404, StatusCode::NOT_FOUND);

    // Invalid magic bytes -> 400
    let (st_bad_pdf, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/grievances/{gid}/evidence"),
        Some(&alice_tok),
        Some(json!({
            "filename": "fake.pdf",
            "mime_type": "application/pdf",
            "content_base64": STANDARD.encode(b"NOT_A_PDF")
        })),
    )
    .await;
    assert_eq!(st_bad_pdf, StatusCode::BAD_REQUEST);

    // Valid JPEG upload -> 201 & exif_stripped
    let (st_ok, ev_ok) = send_json(
        &router,
        Method::POST,
        &format!("/v1/grievances/{gid}/evidence"),
        Some(&alice_tok),
        Some(json!({
            "filename": "photo.jpg",
            "mime_type": "image/jpeg",
            "content_base64": b64_img
        })),
    )
    .await;
    assert_eq!(st_ok, StatusCode::CREATED);
    assert_eq!(ev_ok["exif_stripped"], true);
    let eid = ev_ok["id"].as_str().unwrap();

    // IDOR fetch on private grievance evidence -> 403
    let (st_idor_get, _) = send_json(
        &router,
        Method::GET,
        &format!("/v1/evidence/{eid}"),
        Some(&bob_tok),
        None,
    )
    .await;
    assert_eq!(st_idor_get, StatusCode::FORBIDDEN);

    // EICAR malware payload -> quarantined & blocked on fetch
    let (st_eicar, eicar_body) = send_json(
        &router,
        Method::POST,
        &format!("/v1/grievances/{gid}/evidence"),
        Some(&alice_tok),
        Some(json!({
            "filename": "eicar.pdf",
            "mime_type": "application/pdf",
            "content_base64": STANDARD.encode(EICAR_SIGNATURE)
        })),
    )
    .await;
    assert_eq!(st_eicar, StatusCode::CREATED);
    assert_eq!(eicar_body["malware_scan_status"], "quarantined");
    let q_eid = eicar_body["id"].as_str().unwrap();

    let (st_q_fetch, q_fetch_body) = send_json(
        &router,
        Method::GET,
        &format!("/v1/evidence/{q_eid}"),
        Some(&alice_tok),
        None,
    )
    .await;
    assert_eq!(st_q_fetch, StatusCode::FORBIDDEN);
    assert_eq!(q_fetch_body["error"], "evidence_quarantined");
}

#[tokio::test]
async fn no_fake_official_ids_and_idempotency_parity() {
    let state = AppState::try_new_in_memory().await.unwrap();
    let router = build_router(state.clone());
    let (_, alice_tok) = create_user_token(&state, "+919861000060", "citizen", "Alice").await;

    // Idempotent grievance creation
    let payload = json!({
        "title": "Blocked drain",
        "description": "Drain overflowing in Saheed Nagar, Bhubaneswar",
        "latitude": 20.2895,
        "longitude": 85.8475
    });
    let (st1, g1) = send_json_with_headers(
        &router,
        Method::POST,
        "/v1/grievances",
        Some(&alice_tok),
        &[("Idempotency-Key", "parity-idem-1")],
        Some(payload.clone()),
    )
    .await;
    assert_eq!(st1, StatusCode::CREATED);
    let (st2, g2) = send_json_with_headers(
        &router,
        Method::POST,
        "/v1/grievances",
        Some(&alice_tok),
        &[("Idempotency-Key", "parity-idem-1")],
        Some(payload),
    )
    .await;
    assert_eq!(st2, StatusCode::CREATED);
    assert_eq!(g1["id"], g2["id"]);

    let gid = g1["id"].as_str().unwrap();
    let (st_sub, sub) = send_json_with_headers(
        &router,
        Method::POST,
        &format!("/v1/grievances/{gid}/confirm-submit"),
        Some(&alice_tok),
        &[("Idempotency-Key", "parity-sub-1")],
        Some(json!({})),
    )
    .await;
    assert_eq!(st_sub, StatusCode::OK);
    // Must never fabricate an official reference ID
    assert!(sub["official_reference"].is_null());

    // Empty official reference must be rejected by both API and domain state machine
    let (st_empty_ref, _) = send_json(
        &router,
        Method::POST,
        &format!("/v1/grievances/{gid}/official-reference"),
        Some(&alice_tok),
        Some(json!({ "official_reference": "   " })),
    )
    .await;
    assert_eq!(st_empty_ref, StatusCode::BAD_REQUEST);
    assert!(validate_transition(
        GrievanceStatus::DeliveredButUnacknowledged,
        GrievanceStatus::OfficiallyAcknowledged,
        Some("   "),
    )
    .is_err());
}
