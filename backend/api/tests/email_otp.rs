//! Email OTP delivery (SMTP) and per-channel routing with fail-closed phone OTP.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::{body::Body, Router};
use civic1_api::{
    auth::JwtKeyRing,
    otp::{ChannelOtpProvider, EmailOtpProvider, OtpProvider, SmsHttpConfig, SmsHttpOtpProvider},
    routes::build_router,
    state::AppState,
};
use civic1_workers::{EmailError, EmailTransport, OutboundEmail};
use http::{Method, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

#[derive(Default)]
struct CapturingTransport {
    sent: Mutex<Vec<OutboundEmail>>,
}

#[async_trait]
impl EmailTransport for CapturingTransport {
    async fn send_email(&self, msg: &OutboundEmail) -> Result<(), EmailError> {
        self.sent.lock().unwrap().push(msg.clone());
        Ok(())
    }
}

async fn send_json(router: &Router, uri: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(serde_json::to_vec(&body).unwrap()))
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(json!({})))
}

fn extract_code(body: &str) -> String {
    body.split_whitespace()
        .find(|w| w.len() == 6 && w.chars().all(|c| c.is_ascii_digit()))
        .expect("6-digit code in email body")
        .to_string()
}

#[tokio::test]
async fn email_otp_is_delivered_and_phone_fails_closed_without_sms_transport() {
    let transport = Arc::new(CapturingTransport::default());
    let sms = Arc::new(SmsHttpOtpProvider::new(SmsHttpConfig {
        dlt_sender_id: "CIVICX".to_string(),
        api_key: "configured-but-no-live-transport".to_string(),
        endpoint_url: None,
        dlt_entity_id: None,
    }));
    let provider: Arc<dyn OtpProvider> = Arc::new(ChannelOtpProvider {
        phone: Some(sms),
        email: Some(Arc::new(EmailOtpProvider::new(transport.clone()))),
    });
    let state = AppState::try_new_in_memory_with_auth(JwtKeyRing::dev_default(), provider)
        .await
        .unwrap();
    let router = build_router(state);

    // Mixed-case email is normalized for delivery and lookup.
    let (st, body) = send_json(
        &router,
        "/v1/auth/otp/request",
        json!({ "identifier": "  Citizen.One@Example.IN ", "channel": "email_otp" }),
    )
    .await;
    assert_eq!(st, StatusCode::ACCEPTED, "{body}");
    assert_eq!(body["identifier"], "citizen.one@example.in");

    let sent = transport.sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "citizen.one@example.in");
    let code = extract_code(&sent[0].body);

    let (st, auth) = send_json(
        &router,
        "/v1/auth/otp/verify",
        json!({ "identifier": "CITIZEN.ONE@example.in", "code": code }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{auth}");
    assert!(auth["access_token"].as_str().is_some());

    // Phone OTP: DLT transport not live -> 503 with a user-facing message, no config leak.
    let (st, err) = send_json(
        &router,
        "/v1/auth/otp/request",
        json!({ "identifier": "98765 43210", "channel": "phone_otp" }),
    )
    .await;
    assert_eq!(st, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(err["error"], "otp_delivery_unavailable");
    assert!(!err.to_string().contains("CIVICX"));

    // Invalid identifiers and unsupported channels are rejected before any delivery.
    for (identifier, channel, code) in [
        ("not-an-email", "email_otp", "invalid_identifier"),
        ("a@b.c\r\nBcc: x@y.z", "email_otp", "invalid_identifier"),
        ("12345", "phone_otp", "invalid_identifier"),
        ("someone@example.in", "google", "unsupported_channel"),
    ] {
        let (st, err) = send_json(
            &router,
            "/v1/auth/otp/request",
            json!({ "identifier": identifier, "channel": channel }),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{identifier}/{channel}");
        assert_eq!(err["error"], code, "{identifier}/{channel}");
    }
    assert_eq!(transport.sent.lock().unwrap().len(), 1);
}
