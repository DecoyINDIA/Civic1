use std::net::SocketAddr;

use civic1_api::{routes::build_router, state::AppState};

#[tokio::main]
async fn main() {
    let state = AppState::from_env().await.unwrap_or_else(|err| {
        eprintln!("Fatal startup error: {err}");
        std::process::exit(1);
    });
    let addr = bind_addr().unwrap_or_else(|err| {
        eprintln!("Fatal startup error: {err}");
        std::process::exit(1);
    });
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|err| {
            eprintln!("Fatal startup error: cannot bind {addr}: {err}");
            std::process::exit(1);
        });
    eprintln!("civic1-api listening on {addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");
}

/// `APP_BIND_ADDR` (e.g. `0.0.0.0:8080`) wins; otherwise `PORT` (set by most PaaS hosts)
/// on all interfaces; otherwise `0.0.0.0:8080`.
fn bind_addr() -> Result<SocketAddr, String> {
    if let Some(raw) = std::env::var("APP_BIND_ADDR")
        .ok()
        .filter(|s| !s.trim().is_empty())
    {
        return raw
            .trim()
            .parse()
            .map_err(|_| format!("APP_BIND_ADDR is not a valid socket address: '{raw}'"));
    }
    let port = match std::env::var("PORT").ok().filter(|s| !s.trim().is_empty()) {
        Some(raw) => raw
            .trim()
            .parse::<u16>()
            .map_err(|_| format!("PORT is not a valid port number: '{raw}'"))?,
        None => 8080,
    };
    Ok(SocketAddr::from(([0, 0, 0, 0], port)))
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Utc};
    use civic1_api::config::OTP_TTL_SECONDS;
    use civic1_api::state::AppState;
    use serde_json::{json, Value};
    use std::{fs, path::PathBuf};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use uuid::Uuid;

    static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    struct EnvGuard {
        _lock: tokio::sync::MutexGuard<'static, ()>,
        key: &'static str,
        prev: Option<String>,
    }

    impl EnvGuard {
        async fn set(key: &'static str, val: Option<&str>) -> Self {
            let lock = ENV_LOCK.lock().await;
            let prev = std::env::var(key).ok();
            match val {
                Some(v) => std::env::set_var(key, v),
                None => std::env::remove_var(key),
            }
            Self {
                _lock: lock,
                key,
                prev,
            }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            match &self.prev {
                Some(v) => std::env::set_var(self.key, v),
                None => std::env::remove_var(self.key),
            }
        }
    }

    async fn spawn_test_server_with_state(state: AppState) -> SocketAddr {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = build_router(state);
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        addr
    }

    async fn spawn_test_server() -> SocketAddr {
        let state = AppState::try_new_in_memory()
            .await
            .expect("datasets must load in test");
        spawn_test_server_with_state(state).await
    }

    async fn http_request(
        addr: SocketAddr,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&str>,
    ) -> (u16, Value) {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let payload = body.unwrap_or("");
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
            payload.len()
        );
        if let Some(t) = token {
            req.push_str(&format!("Authorization: Bearer {t}\r\n"));
        }
        req.push_str("\r\n");
        req.push_str(payload);
        stream.write_all(req.as_bytes()).await.unwrap();

        let mut buf = String::new();
        stream.read_to_string(&mut buf).await.unwrap();
        let (head, resp_body) = buf.split_once("\r\n\r\n").unwrap();
        let status: u16 = head
            .lines()
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let json_val: Value = serde_json::from_str(resp_body).unwrap_or(json!({}));
        (status, json_val)
    }

    #[tokio::test]
    async fn health_and_auth_and_grievance_lifecycle() {
        let _env = EnvGuard::set("CIVIC1_ENV", Some("test")).await;
        let addr = spawn_test_server().await;

        let (st, health_body) = http_request(addr, "GET", "/v1/health", None, None).await;
        assert_eq!(st, 200);
        assert_eq!(health_body["pilot_geography"], "Bhubaneswar, Odisha");

        // Reject Aadhaar OTP request
        let (st, _) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/request",
            None,
            Some(r#"{"identifier":"123456789012","channel":"aadhaar"}"#),
        )
        .await;
        assert_eq!(st, 400);

        // Request & verify OTP (CSPRNG dev_test_otp in non-production)
        let (st, otp_resp) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/request",
            None,
            Some(r#"{"identifier":"9876543210","channel":"phone_otp"}"#),
        )
        .await;
        assert_eq!(st, 202);
        let otp_code = otp_resp["dev_test_otp"].as_str().unwrap().to_string();

        let (st, auth_body) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/verify",
            None,
            Some(&format!(
                r#"{{"identifier":"9876543210","code":"{otp_code}"}}"#
            )),
        )
        .await;
        assert_eq!(st, 200);
        let token = auth_body["access_token"].as_str().unwrap().to_string();

        // OTP lockout after MAX_OTP_ATTEMPTS (5)
        let (st, _) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/request",
            None,
            Some(r#"{"identifier":"9999999999","channel":"phone_otp"}"#),
        )
        .await;
        assert_eq!(st, 202);
        for attempt in 1..=5 {
            let (st, _) = http_request(
                addr,
                "POST",
                "/v1/auth/otp/verify",
                None,
                Some(r#"{"identifier":"9999999999","code":"000000"}"#),
            )
            .await;
            assert_eq!(st, if attempt < 5 { 401 } else { 429 });
        }

        // Create private grievance with PII and verify isolation
        let (st, created) = http_request(
            addr,
            "POST",
            "/v1/grievances",
            Some(&token),
            Some(r#"{"title":"Water pipe leak","description":"Leak near Patia, call 9876543210","latitude":20.3551,"longitude":85.8189,"visibility":"private"}"#),
        )
        .await;
        assert_eq!(st, 201);
        let gid = created["id"].as_str().unwrap().to_string();

        // Evidence upload: reject invalid magic bytes, accept valid PDF, enforce 404/403
        let (st, _) = http_request(
            addr,
            "POST",
            "/v1/grievances/nonexistent/evidence",
            Some(&token),
            Some(r#"{"filename":"doc.pdf","mime_type":"application/pdf","content_base64":"JVBERi0xLjQK"}"#),
        )
        .await;
        assert_eq!(st, 404);

        let (st, _) = http_request(
            addr,
            "POST",
            &format!("/v1/grievances/{gid}/evidence"),
            Some(&token),
            Some(r#"{"filename":"fake.png","mime_type":"image/png","content_base64":"bm90LXBuZw=="}"#),
        )
        .await;
        assert_eq!(st, 400);

        let (st, ev_res) = http_request(
            addr,
            "POST",
            &format!("/v1/grievances/{gid}/evidence"),
            Some(&token),
            Some(r#"{"filename":"evidence.pdf","mime_type":"application/pdf","content_base64":"JVBERi0xLjQK"}"#),
        )
        .await;
        assert_eq!(st, 201);
        assert_eq!(ev_res["mime_type"], "application/pdf");

        // Public feed must NOT expose private grievance
        let (st, pub_feed) = http_request(addr, "GET", "/v1/public/issues", None, None).await;
        assert_eq!(st, 200);
        assert_eq!(pub_feed["issues"].as_array().unwrap().len(), 0);

        // Confirm submit
        let (st, sub_res) = http_request(
            addr,
            "POST",
            &format!("/v1/grievances/{gid}/confirm-submit"),
            Some(&token),
            Some(r#"{"idempotency_key":"rust-test-1"}"#),
        )
        .await;
        assert_eq!(st, 200);
        assert!(sub_res["official_reference"].is_null());

        // Non-admin cannot read audit logs
        let (st, _) = http_request(addr, "GET", "/v1/admin/audit-logs", Some(&token), None).await;
        assert_eq!(st, 403);
    }

    #[tokio::test]
    async fn otp_absent_when_env_unset() {
        let _env = EnvGuard::set("CIVIC1_ENV", None).await;
        let addr = spawn_test_server().await;

        let (st, resp) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/request",
            None,
            Some(r#"{"identifier":"9111111111","channel":"phone_otp"}"#),
        )
        .await;
        assert_eq!(st, 202);
        assert!(resp.get("dev_test_otp").is_none());

        // Misspelled/non-dev env also fails closed
        std::env::set_var("CIVIC1_ENV", "prod");
        let (st, resp_prod) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/request",
            None,
            Some(r#"{"identifier":"9111111112","channel":"phone_otp"}"#),
        )
        .await;
        assert_eq!(st, 202);
        assert!(resp_prod.get("dev_test_otp").is_none());

        // Explicit development env echoes a 6-digit OTP
        std::env::set_var("CIVIC1_ENV", "development");
        let (st, resp_dev) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/request",
            None,
            Some(r#"{"identifier":"9111111113","channel":"phone_otp"}"#),
        )
        .await;
        assert_eq!(st, 202);
        let otp = resp_dev["dev_test_otp"]
            .as_str()
            .expect("dev_test_otp present");
        assert_eq!(otp.len(), 6);
        assert!(otp.chars().all(|c| c.is_ascii_digit()));
        let parsed: u32 = otp.parse().unwrap();
        assert!((100_000..1_000_000).contains(&parsed));
    }

    #[tokio::test]
    async fn expired_otp_rejected() {
        let _env = EnvGuard::set("CIVIC1_ENV", Some("test")).await;
        let state = AppState::try_new_in_memory()
            .await
            .expect("datasets must load in test");
        let addr = spawn_test_server_with_state(state.clone()).await;

        let (st, otp_resp) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/request",
            None,
            Some(r#"{"identifier":"9222222222","channel":"phone_otp"}"#),
        )
        .await;
        assert_eq!(st, 202);
        let otp_code = otp_resp["dev_test_otp"].as_str().unwrap().to_string();

        // Backdate issued_at/expires_at past the 300s TTL via repository
        state
            .repo
            .upsert_otp(
                &civic1_api::repo::hash_identifier("9222222222"),
                "phone_otp",
                &otp_code,
                Utc::now() - Duration::seconds(OTP_TTL_SECONDS + 1),
                Utc::now() - Duration::seconds(1),
            )
            .await
            .unwrap();

        let (st, err_body) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/verify",
            None,
            Some(&format!(
                r#"{{"identifier":"9222222222","code":"{otp_code}"}}"#
            )),
        )
        .await;
        assert_eq!(st, 401);
        assert_eq!(err_body["error"], "invalid_otp");
    }

    #[tokio::test]
    async fn reused_otp_rejected() {
        let _env = EnvGuard::set("CIVIC1_ENV", Some("test")).await;
        let addr = spawn_test_server().await;

        let (st, otp_resp) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/request",
            None,
            Some(r#"{"identifier":"9333333333","channel":"phone_otp"}"#),
        )
        .await;
        assert_eq!(st, 202);
        let otp_code = otp_resp["dev_test_otp"].as_str().unwrap().to_string();

        let (st, _) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/verify",
            None,
            Some(&format!(
                r#"{{"identifier":"9333333333","code":"{otp_code}"}}"#
            )),
        )
        .await;
        assert_eq!(st, 200);

        // Second verification with the same OTP must be rejected
        let (st, err_body) = http_request(
            addr,
            "POST",
            "/v1/auth/otp/verify",
            None,
            Some(&format!(
                r#"{{"identifier":"9333333333","code":"{otp_code}"}}"#
            )),
        )
        .await;
        assert_eq!(st, 401);
        assert_eq!(err_body["error"], "invalid_otp");
    }

    #[tokio::test]
    async fn missing_dataset_returns_startup_error() {
        let missing = PathBuf::from("nonexistent_civic1_dataset_root_for_test");
        let err = AppState::try_new_in_memory_in(&[missing])
            .await
            .err()
            .expect("missing dataset must fail startup");
        assert!(
            err.contains("authorities dataset"),
            "unexpected error: {err}"
        );

        // Invalid JSON in authorities dataset must also fail startup
        let tmp_dir = std::env::temp_dir().join(format!("civic1_bad_ds_{}", Uuid::new_v4()));
        let auth_dir = tmp_dir.join("datasets/authorities");
        fs::create_dir_all(&auth_dir).unwrap();
        fs::write(
            auth_dir.join("bhubaneswar_odisha_authorities.json"),
            "{not valid json",
        )
        .unwrap();
        let parse_err = AppState::try_new_in_memory_in(std::slice::from_ref(&tmp_dir))
            .await
            .err()
            .expect("invalid JSON dataset must fail startup");
        assert!(
            parse_err.contains("parse authorities dataset"),
            "unexpected error: {parse_err}"
        );
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[tokio::test]
    async fn prod_startup_fails_closed_without_database_url() {
        let _env = EnvGuard::set("DATABASE_URL", None).await;
        let err = AppState::from_env()
            .await
            .err()
            .expect("missing DATABASE_URL must fail startup");
        assert!(err.contains("DATABASE_URL"), "unexpected error: {err}");
    }
}
