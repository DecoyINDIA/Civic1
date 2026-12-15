use std::sync::Arc;

use axum::{body::Body, Router};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chrono::{Duration, Utc};
use civic1_api::{
    auth::JwtKeyRing,
    config::{OTP_REQUEST_RATE_LIMIT_MAX, OTP_TTL_SECONDS},
    otp::{
        select_otp_provider_from_env, LogOnlyDevOtpProvider, OtpProvider, SmsHttpConfig,
        SmsHttpOtpProvider,
    },
    repo::hash_identifier,
    routes::build_router,
    state::AppState,
};
use http::{Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct EnvGuard {
    _lock: tokio::sync::MutexGuard<'static, ()>,
    saved: Vec<(&'static str, Option<String>)>,
}

impl EnvGuard {
    async fn set_many(vars: &[(&'static str, Option<&str>)]) -> Self {
        let lock = ENV_LOCK.lock().await;
        let mut saved = Vec::with_capacity(vars.len());
        for (key, val) in vars {
            saved.push((*key, std::env::var(key).ok()));
            match val {
                Some(v) => std::env::set_var(key, v),
                None => std::env::remove_var(key),
            }
        }
        Self { _lock: lock, saved }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (key, prev) in self.saved.iter().rev() {
            match prev {
                Some(v) => std::env::set_var(key, v),
                None => std::env::remove_var(key),
            }
        }
    }
}

async fn send_json(
    router: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(t) = token {
        builder = builder.header("authorization", format!("Bearer {t}"));
    }
    let req = builder
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    let val: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, val)
}

async fn login_with_dev_provider(
    router: &Router,
    dev_provider: &LogOnlyDevOtpProvider,
    identifier: &str,
) -> (String, String, Value) {
    let (status, _) = send_json(
        router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        json!({ "identifier": identifier, "channel": "phone_otp" }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);

    let records = dev_provider.dispatched_records().await;
    let code = records
        .last()
        .expect("dev provider must have recorded OTP")
        .code
        .clone();

    let (verify_status, verify_body) = send_json(
        router,
        Method::POST,
        "/v1/auth/otp/verify",
        None,
        json!({
            "identifier": identifier,
            "code": code,
            "display_name": "Hardened Citizen",
            "language": "en"
        }),
    )
    .await;
    assert_eq!(verify_status, StatusCode::OK);
    let access_token = verify_body["access_token"].as_str().unwrap().to_string();
    let refresh_token = verify_body["refresh_token"].as_str().unwrap().to_string();
    (access_token, refresh_token, verify_body)
}

#[tokio::test]
async fn no_otp_echo_when_env_unset_or_prod() {
    let dev_provider = Arc::new(LogOnlyDevOtpProvider::new());
    let state = AppState::try_new_in_memory_with_auth(JwtKeyRing::dev_default(), dev_provider)
        .await
        .unwrap();
    let router = build_router(state);

    {
        let _env = EnvGuard::set_many(&[("CIVIC1_ENV", None)]).await;
        let (status, body) = send_json(
            &router,
            Method::POST,
            "/v1/auth/otp/request",
            None,
            json!({ "identifier": "9876500001", "channel": "phone_otp" }),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert!(
            body.get("dev_test_otp").is_none(),
            "OTP must never be echoed when CIVIC1_ENV is unset"
        );
    }

    {
        let _env = EnvGuard::set_many(&[("CIVIC1_ENV", Some("production"))]).await;
        let (status, body) = send_json(
            &router,
            Method::POST,
            "/v1/auth/otp/request",
            None,
            json!({ "identifier": "9876500002", "channel": "phone_otp" }),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert!(
            body.get("dev_test_otp").is_none(),
            "OTP must never be echoed in production"
        );
    }
}

#[tokio::test]
async fn lockout_after_repeated_bad_otps_and_request_rate_limit() {
    let dev_provider = Arc::new(LogOnlyDevOtpProvider::new());
    let state = AppState::try_new_in_memory_with_auth(JwtKeyRing::dev_default(), dev_provider)
        .await
        .unwrap();
    let router = build_router(state);

    let phone = "9876500010";
    let (req_status, _) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        json!({ "identifier": phone, "channel": "phone_otp" }),
    )
    .await;
    assert_eq!(req_status, StatusCode::ACCEPTED);

    for attempt in 1..=5 {
        let (status, body) = send_json(
            &router,
            Method::POST,
            "/v1/auth/otp/verify",
            None,
            json!({ "identifier": phone, "code": "000000" }),
        )
        .await;
        if attempt < 5 {
            assert_eq!(status, StatusCode::UNAUTHORIZED);
        } else {
            assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
            assert_eq!(body["error"], "otp_locked");
        }
    }

    // Even requesting a new OTP is blocked while locked out from failed verifications
    let (locked_req_status, locked_req_body) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        json!({ "identifier": phone, "channel": "phone_otp" }),
    )
    .await;
    assert_eq!(locked_req_status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(locked_req_body["error"], "otp_locked");

    // Separate identifier: test OTP request rate limit
    let rate_phone = "9876500011";
    for _ in 0..OTP_REQUEST_RATE_LIMIT_MAX {
        let (s, _) = send_json(
            &router,
            Method::POST,
            "/v1/auth/otp/request",
            None,
            json!({ "identifier": rate_phone, "channel": "phone_otp" }),
        )
        .await;
        assert_eq!(s, StatusCode::ACCEPTED);
    }
    let (over_status, over_body) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        json!({ "identifier": rate_phone, "channel": "phone_otp" }),
    )
    .await;
    assert_eq!(over_status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(over_body["error"], "rate_limited");
}

#[tokio::test]
async fn expired_otp_is_rejected() {
    let dev_provider = Arc::new(LogOnlyDevOtpProvider::new());
    let state = AppState::try_new_in_memory_with_auth(JwtKeyRing::dev_default(), dev_provider)
        .await
        .unwrap();
    let phone = "9876500020";
    let id_hash = hash_identifier(phone);
    let old_issued = Utc::now() - Duration::seconds(OTP_TTL_SECONDS + 30);
    let old_expires = old_issued + Duration::seconds(OTP_TTL_SECONDS);
    state
        .repo
        .upsert_otp(&id_hash, "phone_otp", "654321", old_issued, old_expires)
        .await
        .unwrap();

    let router = build_router(state.clone());
    let (status, body) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/verify",
        None,
        json!({ "identifier": phone, "code": "654321" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "invalid_otp");
    assert!(
        state.repo.get_otp(&id_hash).await.unwrap().is_none(),
        "expired OTP should be cleaned up on rejection"
    );
}

#[tokio::test]
async fn token_revocation_logout_and_refresh_rotation() {
    let dev_provider = Arc::new(LogOnlyDevOtpProvider::new());
    let state =
        AppState::try_new_in_memory_with_auth(JwtKeyRing::dev_default(), dev_provider.clone())
            .await
            .unwrap();
    let router = build_router(state);

    let (access_1, refresh_1, _) =
        login_with_dev_provider(&router, &dev_provider, "9876500030").await;

    // Access works before refresh/logout
    let (p_status, _) = send_json(
        &router,
        Method::GET,
        "/v1/profile",
        Some(&access_1),
        json!({}),
    )
    .await;
    assert_eq!(p_status, StatusCode::OK);

    // Refresh rotates refresh_token and issues fresh access_token
    let (r_status, r_body) = send_json(
        &router,
        Method::POST,
        "/v1/auth/refresh",
        None,
        json!({ "refresh_token": refresh_1 }),
    )
    .await;
    assert_eq!(r_status, StatusCode::OK);
    let access_2 = r_body["access_token"].as_str().unwrap().to_string();
    let refresh_2 = r_body["refresh_token"].as_str().unwrap().to_string();
    assert_ne!(refresh_1, refresh_2, "refresh token must rotate");

    // Reusing old refresh_1 fails
    let (reuse_status, _) = send_json(
        &router,
        Method::POST,
        "/v1/auth/refresh",
        None,
        json!({ "refresh_token": refresh_1 }),
    )
    .await;
    assert_eq!(reuse_status, StatusCode::UNAUTHORIZED);

    // Logout revokes session in DB
    let (logout_status, logout_body) = send_json(
        &router,
        Method::POST,
        "/v1/auth/logout",
        Some(&access_2),
        json!({}),
    )
    .await;
    assert_eq!(logout_status, StatusCode::OK);
    assert_eq!(logout_body["revoked"], true);

    // Subsequent API call with access_2 is rejected
    let (after_logout_status, _) = send_json(
        &router,
        Method::GET,
        "/v1/profile",
        Some(&access_2),
        json!({}),
    )
    .await;
    assert_eq!(after_logout_status, StatusCode::UNAUTHORIZED);

    // Subsequent refresh with refresh_2 is also rejected
    let (after_logout_refresh, _) = send_json(
        &router,
        Method::POST,
        "/v1/auth/refresh",
        None,
        json!({ "refresh_token": refresh_2 }),
    )
    .await;
    assert_eq!(after_logout_refresh, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn deleted_user_rejected_on_access_and_refresh() {
    let dev_provider = Arc::new(LogOnlyDevOtpProvider::new());
    let state =
        AppState::try_new_in_memory_with_auth(JwtKeyRing::dev_default(), dev_provider.clone())
            .await
            .unwrap();
    let router = build_router(state);

    let (access_token, refresh_token, _) =
        login_with_dev_provider(&router, &dev_provider, "9876500040").await;

    let (del_status, _) = send_json(
        &router,
        Method::POST,
        "/v1/profile/delete",
        Some(&access_token),
        json!({}),
    )
    .await;
    assert_eq!(del_status, StatusCode::ACCEPTED);

    let (after_del_profile, _) = send_json(
        &router,
        Method::GET,
        "/v1/profile",
        Some(&access_token),
        json!({}),
    )
    .await;
    assert_eq!(after_del_profile, StatusCode::UNAUTHORIZED);

    let (after_del_refresh, _) = send_json(
        &router,
        Method::POST,
        "/v1/auth/refresh",
        None,
        json!({ "refresh_token": refresh_token }),
    )
    .await;
    assert_eq!(after_del_refresh, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn tampered_tokens_are_rejected() {
    let dev_provider = Arc::new(LogOnlyDevOtpProvider::new());
    let state =
        AppState::try_new_in_memory_with_auth(JwtKeyRing::dev_default(), dev_provider.clone())
            .await
            .unwrap();
    let router = build_router(state);

    let (access_token, _, _) = login_with_dev_provider(&router, &dev_provider, "9876500050").await;
    let parts: Vec<&str> = access_token.split('.').collect();
    assert_eq!(parts.len(), 3);

    // 1. Tamper payload
    let mut claims: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    claims["role"] = json!("super_admin");
    let tampered_payload_token = format!(
        "{}.{}.{}",
        parts[0],
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap()),
        parts[2]
    );
    let (s1, _) = send_json(
        &router,
        Method::GET,
        "/v1/profile",
        Some(&tampered_payload_token),
        json!({}),
    )
    .await;
    assert_eq!(s1, StatusCode::UNAUTHORIZED);

    // 2. alg=none downgrade attempt
    let none_header = URL_SAFE_NO_PAD.encode(br#"{"alg":"none","typ":"JWT","kid":"dev-v1"}"#);
    let none_token = format!("{}.{}.", none_header, parts[1]);
    let (s2, _) = send_json(
        &router,
        Method::GET,
        "/v1/profile",
        Some(&none_token),
        json!({}),
    )
    .await;
    assert_eq!(s2, StatusCode::UNAUTHORIZED);

    // 3. Unknown kid
    let unknown_kid_header =
        URL_SAFE_NO_PAD.encode(br#"{"alg":"HS256","typ":"JWT","kid":"nonexistent"}"#);
    let unknown_kid_token = format!("{}.{}.{}", unknown_kid_header, parts[1], parts[2]);
    let (s3, _) = send_json(
        &router,
        Method::GET,
        "/v1/profile",
        Some(&unknown_kid_token),
        json!({}),
    )
    .await;
    assert_eq!(s3, StatusCode::UNAUTHORIZED);

    // 4. Malformed opaque string
    let (s4, _) = send_json(
        &router,
        Method::GET,
        "/v1/profile",
        Some("civic1_not_a_jwt"),
        json!({}),
    )
    .await;
    assert_eq!(s4, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn jwt_key_rotation_verifies_previous_kid_and_issues_primary() {
    let k1 = (
        "k1".to_string(),
        "key-one-secret-material-at-least-32-bytes".to_string(),
    );
    let k2 = (
        "k2".to_string(),
        "key-two-secret-material-at-least-32-bytes".to_string(),
    );

    // Phase 1: issued under k1
    let ring_v1 = JwtKeyRing::from_keys("k1".to_string(), vec![k1.clone()]).unwrap();
    let dev_provider = Arc::new(LogOnlyDevOtpProvider::new());
    let state_v1 = AppState::try_new_in_memory_with_auth(ring_v1, dev_provider.clone())
        .await
        .unwrap();
    let router_v1 = build_router(state_v1.clone());
    let (token_k1, refresh_token, _) =
        login_with_dev_provider(&router_v1, &dev_provider, "9876500060").await;

    let hdr_k1: Value = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(token_k1.split('.').next().unwrap())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(hdr_k1["kid"], "k1");

    // Phase 2: rotated to primary k2, keeping k1 for verification on same repo
    let ring_v2 = JwtKeyRing::from_keys("k2".to_string(), vec![k2.clone(), k1]).unwrap();
    let mut state_v2 = state_v1.clone();
    state_v2.jwt_keys = Arc::new(ring_v2);
    let router_v2 = build_router(state_v2.clone());

    // Old k1 token still verifies under rotated ring
    let (s_old, _) = send_json(
        &router_v2,
        Method::GET,
        "/v1/profile",
        Some(&token_k1),
        json!({}),
    )
    .await;
    assert_eq!(s_old, StatusCode::OK);

    // Refresh issues new token signed with k2
    let (r_status, r_body) = send_json(
        &router_v2,
        Method::POST,
        "/v1/auth/refresh",
        None,
        json!({ "refresh_token": refresh_token }),
    )
    .await;
    assert_eq!(r_status, StatusCode::OK);
    let token_k2 = r_body["access_token"].as_str().unwrap();
    let hdr_k2: Value = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(token_k2.split('.').next().unwrap())
            .unwrap(),
    )
    .unwrap();
    assert_eq!(hdr_k2["kid"], "k2");

    // Phase 3: k1 retired (only k2 remains) -> k1 token rejected, k2 token accepted
    let ring_v3 = JwtKeyRing::from_keys("k2".to_string(), vec![k2]).unwrap();
    let mut state_v3 = state_v2;
    state_v3.jwt_keys = Arc::new(ring_v3);
    let router_v3 = build_router(state_v3);

    let (s_retired, _) = send_json(
        &router_v3,
        Method::GET,
        "/v1/profile",
        Some(&token_k1),
        json!({}),
    )
    .await;
    assert_eq!(s_retired, StatusCode::UNAUTHORIZED);

    let (s_new, _) = send_json(
        &router_v3,
        Method::GET,
        "/v1/profile",
        Some(token_k2),
        json!({}),
    )
    .await;
    assert_eq!(s_new, StatusCode::OK);
}

#[tokio::test]
async fn sms_http_provider_and_prod_env_fail_closed() {
    {
        let _env = EnvGuard::set_many(&[
            ("CIVIC1_ENV", Some("production")),
            ("CIVIC1_SMS_DLT_SENDER_ID", None),
            ("CIVIC1_SMS_API_KEY", None),
            ("SMTP_HOST", None),
            ("SMTP_FROM_ADDRESS", None),
            ("JWT_KEYS", None),
        ])
        .await;

        assert!(
            SmsHttpOtpProvider::from_env().is_err(),
            "SmsHttpOtpProvider must fail closed when DLT sender ID / API key missing"
        );
        assert!(
            select_otp_provider_from_env().is_err(),
            "Production env must not fall back to LogOnlyDevOtpProvider"
        );
        assert!(
            JwtKeyRing::from_env().is_err(),
            "Production env must require JWT_KEYS"
        );
    }

    // Even when configured with DLT credentials, SmsHttpOtpProvider never fabricates live SMS delivery
    let sms_provider = Arc::new(SmsHttpOtpProvider::new(SmsHttpConfig {
        dlt_sender_id: "CIVIC1".to_string(),
        api_key: "dummy-configured-key".to_string(),
        endpoint_url: None,
        dlt_entity_id: None,
    }));
    assert!(sms_provider
        .send_otp("9876500070", "phone_otp", "123456", 300)
        .await
        .is_err());

    let state = AppState::try_new_in_memory_with_auth(JwtKeyRing::dev_default(), sms_provider)
        .await
        .unwrap();
    let router = build_router(state);
    let (status, body) = send_json(
        &router,
        Method::POST,
        "/v1/auth/otp/request",
        None,
        json!({ "identifier": "9876500070", "channel": "phone_otp" }),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"], "otp_delivery_unavailable");
}
