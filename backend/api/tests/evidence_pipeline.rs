use axum::{
    body::{to_bytes, Body},
    Router,
};
use chrono::{Duration, Utc};
use civic1_api::{
    repo::hash_identifier,
    routes::build_router,
    scanner::{malware_scanner_from_env, ClamAvScanner, EicarTestScanner, EICAR_SIGNATURE},
    state::AppState,
    storage::{
        object_store_from_env, EvidenceObjectStore, InMemoryObjectStore, LocalFsObjectStore,
    },
};
use http::{Method, Request, StatusCode};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{json, Value};
use std::{io::Cursor, sync::Arc};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use tower::ServiceExt;
use uuid::Uuid;

static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct EnvGuard {
    _lock: tokio::sync::MutexGuard<'static, ()>,
    saved: Vec<(&'static str, Option<String>)>,
}

impl EnvGuard {
    async fn set(vars: &[(&'static str, Option<&str>)]) -> Self {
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
        for (k, prev) in &self.saved {
            match prev {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }
}

async fn response_json(resp: axum::response::Response) -> (StatusCode, Value) {
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn create_user_token(state: &AppState, phone: &str, role: &str) -> String {
    let id_hash = hash_identifier(phone);
    let user = state
        .repo
        .get_or_create_citizen("phone_otp", &id_hash, "Test User", "en")
        .await
        .unwrap();
    let uid = Uuid::parse_str(&user.id).unwrap();
    let sid = Uuid::new_v4();
    let token_hash = hash_identifier(&format!("access_{sid}"));
    let refresh_hash = hash_identifier(&format!("refresh_{sid}"));
    state
        .repo
        .create_auth_session(
            sid,
            &token_hash,
            uid,
            role,
            Utc::now() + Duration::days(1),
            &refresh_hash,
            Utc::now() + Duration::days(7),
        )
        .await
        .unwrap();
    state
        .jwt_keys
        .sign_access_token(uid, role, sid, 900)
        .unwrap()
}

async fn create_grievance(app: &Router, token: &str, visibility: &str) -> String {
    let req = Request::builder()
        .method(Method::POST)
        .uri("/v1/grievances")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {token}"))
        .body(Body::from(
            json!({
                "title": "Blocked drain near Jaydev Vihar",
                "description": "Overflowing storm drain near Jaydev Vihar, Bhubaneswar.",
                "latitude": 20.2961,
                "longitude": 85.8245,
                "visibility": visibility
            })
            .to_string(),
        ))
        .unwrap();
    let (status, body) = response_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "grievance creation failed: {body}"
    );
    body["id"].as_str().unwrap().to_string()
}

fn build_multipart_body(
    boundary: &str,
    field_name: &str,
    filename: &str,
    content_type: &str,
    file_bytes: &[u8],
) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{field_name}\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    out.extend_from_slice(file_bytes);
    out.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    out
}

fn make_tiny_image(fmt: ImageFormat) -> Vec<u8> {
    let mut img = RgbaImage::new(4, 4);
    for p in img.pixels_mut() {
        *p = Rgba([200, 100, 50, 255]);
    }
    let dyn_img = DynamicImage::ImageRgba8(img);
    let mut out = Cursor::new(Vec::new());
    dyn_img.write_to(&mut out, fmt).unwrap();
    out.into_inner()
}

/// Injects a synthetic JPEG APP1 EXIF segment immediately after the SOI (`FF D8`) marker.
fn inject_fake_exif_into_jpeg(jpeg: &[u8], secret_marker: &[u8]) -> Vec<u8> {
    assert!(jpeg.starts_with(&[0xFF, 0xD8]));
    let mut payload = Vec::from(&b"Exif\0\0"[..]);
    payload.extend_from_slice(secret_marker);
    let seg_len = (payload.len() + 2) as u16;
    let mut out = Vec::with_capacity(jpeg.len() + payload.len() + 4);
    out.extend_from_slice(&jpeg[..2]); // FF D8
    out.extend_from_slice(&[0xFF, 0xE1]); // APP1 marker
    out.extend_from_slice(&seg_len.to_be_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(&jpeg[2..]);
    out
}

#[tokio::test]
async fn oversize_multipart_and_json_return_413() {
    let _guard = EnvGuard::set(&[("EVIDENCE_MAX_BYTES", Some("256"))]).await;
    let state = AppState::try_new_in_memory().await.unwrap();
    let app = build_router(state.clone());
    let token = create_user_token(&state, "9861000001", "citizen").await;
    let gid = create_grievance(&app, &token, "private").await;

    // 1. Oversize multipart upload -> 413 Payload Too Large
    let oversize = vec![0x41u8; 512];
    let boundary = "----civic1boundary123";
    let mp_body = build_multipart_body(boundary, "file", "big.png", "image/png", &oversize);
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/grievances/{gid}/evidence"))
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(mp_body))
        .unwrap();
    let (status, body) = response_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(
        status,
        StatusCode::PAYLOAD_TOO_LARGE,
        "expected 413, got {body}"
    );
    assert_eq!(body["error"], "payload_too_large");

    // 2. Oversize JSON base64 upload -> 413 Payload Too Large
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    let b64 = STANDARD.encode(&oversize);
    let req_json = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/grievances/{gid}/evidence"))
        .header("authorization", format!("Bearer {token}"))
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "filename": "big.png",
                "mime_type": "image/png",
                "content_base64": b64
            })
            .to_string(),
        ))
        .unwrap();
    let (status_j, body_j) = response_json(app.clone().oneshot(req_json).await.unwrap()).await;
    assert_eq!(
        status_j,
        StatusCode::PAYLOAD_TOO_LARGE,
        "expected 413 for JSON, got {body_j}"
    );
}

#[tokio::test]
async fn eicar_test_file_quarantined_and_blocked() {
    let _guard = EnvGuard::set(&[("EVIDENCE_MAX_BYTES", None)]).await;
    let state = AppState::try_new_in_memory().await.unwrap();
    let app = build_router(state.clone());
    let owner_token = create_user_token(&state, "9861000002", "citizen").await;
    let gid = create_grievance(&app, &owner_token, "public").await;

    let boundary = "----civic1eicar";
    let mp_body = build_multipart_body(
        boundary,
        "file",
        "eicar.pdf",
        "application/pdf",
        EICAR_SIGNATURE,
    );
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/grievances/{gid}/evidence"))
        .header("authorization", format!("Bearer {owner_token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(mp_body))
        .unwrap();
    let (status, body) = response_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::CREATED, "eicar upload response: {body}");
    assert_eq!(body["malware_scan_status"], "quarantined");
    let eid = body["id"].as_str().unwrap();

    // Owner and public must both be blocked from downloading quarantined evidence.
    let fetch_owner = Request::builder()
        .method(Method::GET)
        .uri(format!("/v1/evidence/{eid}"))
        .header("authorization", format!("Bearer {owner_token}"))
        .body(Body::empty())
        .unwrap();
    let (s1, b1) = response_json(app.clone().oneshot(fetch_owner).await.unwrap()).await;
    assert_eq!(s1, StatusCode::FORBIDDEN);
    assert_eq!(b1["error"], "evidence_quarantined");

    let fetch_public = Request::builder()
        .method(Method::GET)
        .uri(format!("/v1/evidence/{eid}"))
        .body(Body::empty())
        .unwrap();
    let (s2, b2) = response_json(app.clone().oneshot(fetch_public).await.unwrap()).await;
    assert_eq!(s2, StatusCode::FORBIDDEN);
    assert_eq!(b2["error"], "evidence_quarantined");
}

#[tokio::test]
async fn idor_on_non_public_evidence_fetch_returns_403() {
    let _guard = EnvGuard::set(&[("EVIDENCE_MAX_BYTES", None)]).await;
    let state = AppState::try_new_in_memory().await.unwrap();
    let app = build_router(state.clone());
    let owner_token = create_user_token(&state, "9861000003", "citizen").await;
    let other_citizen_token = create_user_token(&state, "9861000004", "citizen").await;
    let moderator_token = create_user_token(&state, "9861000005", "moderator").await;

    let gid = create_grievance(&app, &owner_token, "private").await;
    let png = make_tiny_image(ImageFormat::Png);
    let boundary = "----civic1idor";
    let mp_body = build_multipart_body(boundary, "file", "proof.png", "image/png", &png);
    let upload_req = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/grievances/{gid}/evidence"))
        .header("authorization", format!("Bearer {owner_token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(mp_body))
        .unwrap();
    let (up_status, up_body) = response_json(app.clone().oneshot(upload_req).await.unwrap()).await;
    assert_eq!(up_status, StatusCode::CREATED);
    let eid = up_body["id"].as_str().unwrap();

    // Unauthenticated -> 401
    let unauth_req = Request::builder()
        .method(Method::GET)
        .uri(format!("/v1/evidence/{eid}"))
        .body(Body::empty())
        .unwrap();
    let unauth_resp = app.clone().oneshot(unauth_req).await.unwrap();
    assert_eq!(unauth_resp.status(), StatusCode::UNAUTHORIZED);

    // Other citizen (IDOR attempt) -> 403 Forbidden
    let idor_req = Request::builder()
        .method(Method::GET)
        .uri(format!("/v1/evidence/{eid}"))
        .header("authorization", format!("Bearer {other_citizen_token}"))
        .body(Body::empty())
        .unwrap();
    let (idor_status, idor_body) =
        response_json(app.clone().oneshot(idor_req).await.unwrap()).await;
    assert_eq!(
        idor_status,
        StatusCode::FORBIDDEN,
        "expected 403 IDOR block: {idor_body}"
    );

    // Owner -> 200 OK
    let owner_req = Request::builder()
        .method(Method::GET)
        .uri(format!("/v1/evidence/{eid}"))
        .header("authorization", format!("Bearer {owner_token}"))
        .body(Body::empty())
        .unwrap();
    let owner_resp = app.clone().oneshot(owner_req).await.unwrap();
    assert_eq!(owner_resp.status(), StatusCode::OK);

    // Moderator -> 200 OK
    let mod_req = Request::builder()
        .method(Method::GET)
        .uri(format!("/v1/evidence/{eid}"))
        .header("authorization", format!("Bearer {moderator_token}"))
        .body(Body::empty())
        .unwrap();
    let mod_resp = app.clone().oneshot(mod_req).await.unwrap();
    assert_eq!(mod_resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn valid_image_exif_stripped_and_stored() {
    let _guard = EnvGuard::set(&[("EVIDENCE_MAX_BYTES", None)]).await;
    let store = Arc::new(InMemoryObjectStore::new());
    let state =
        AppState::try_new_in_memory_with_evidence(store.clone(), Arc::new(EicarTestScanner))
            .await
            .unwrap();
    let app = build_router(state.clone());
    let token = create_user_token(&state, "9861000006", "citizen").await;
    let gid = create_grievance(&app, &token, "private").await;

    let raw_jpeg = make_tiny_image(ImageFormat::Jpeg);
    let secret_exif = b"GPS_LAT_20.2961_SECRET_DEVICE";
    let exif_jpeg = inject_fake_exif_into_jpeg(&raw_jpeg, secret_exif);
    assert!(exif_jpeg
        .windows(secret_exif.len())
        .any(|w| w == secret_exif));

    let boundary = "----civic1exif";
    let mp_body = build_multipart_body(boundary, "file", "photo.jpg", "image/jpeg", &exif_jpeg);
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/grievances/{gid}/evidence"))
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(mp_body))
        .unwrap();
    let (status, body) = response_json(app.clone().oneshot(req).await.unwrap()).await;
    assert_eq!(status, StatusCode::CREATED, "upload failed: {body}");
    assert_eq!(body["exif_stripped"], true);
    assert_eq!(body["malware_scan_status"], "clean");
    let eid = body["id"].as_str().unwrap();

    // Fetch stored object via API and verify EXIF marker and secret payload are gone.
    let fetch_req = Request::builder()
        .method(Method::GET)
        .uri(format!("/v1/evidence/{eid}"))
        .header("authorization", format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let fetch_resp = app.clone().oneshot(fetch_req).await.unwrap();
    assert_eq!(fetch_resp.status(), StatusCode::OK);
    let stored_bytes = to_bytes(fetch_resp.into_body(), 1024 * 1024).await.unwrap();
    assert!(stored_bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
    assert!(
        !stored_bytes
            .windows(secret_exif.len())
            .any(|w| w == secret_exif),
        "EXIF secret marker leaked into stored JPEG"
    );
    assert!(
        !stored_bytes.windows(4).any(|w| w == b"Exif"),
        "Exif header leaked into stored JPEG"
    );
    // Confirm the object store actually holds the stripped bytes.
    let obj = store
        .get_object(&format!("evidence/{gid}/{eid}"))
        .await
        .unwrap()
        .expect("object must exist in store");
    assert_eq!(obj.bytes, stored_bytes.to_vec());

    // Also verify WebP re-encoding works.
    let webp = make_tiny_image(ImageFormat::WebP);
    let mp_webp = build_multipart_body(boundary, "file", "photo.webp", "image/webp", &webp);
    let req_webp = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/grievances/{gid}/evidence"))
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(mp_webp))
        .unwrap();
    let (ws, wb) = response_json(app.clone().oneshot(req_webp).await.unwrap()).await;
    assert_eq!(ws, StatusCode::CREATED, "webp upload failed: {wb}");
    assert_eq!(wb["exif_stripped"], true);
}

#[tokio::test]
async fn clamd_instream_protocol_and_local_fs_store_and_fail_closed_env() {
    // 1. Mock clamd INSTREAM server over TCP
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        for _ in 0..2 {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut cmd = [0u8; 10];
            sock.read_exact(&mut cmd).await.unwrap();
            assert_eq!(&cmd, b"zINSTREAM\0");
            let mut payload = Vec::new();
            loop {
                let mut len_buf = [0u8; 4];
                sock.read_exact(&mut len_buf).await.unwrap();
                let len = u32::from_be_bytes(len_buf) as usize;
                if len == 0 {
                    break;
                }
                let mut chunk = vec![0u8; len];
                sock.read_exact(&mut chunk).await.unwrap();
                payload.extend_from_slice(&chunk);
            }
            if payload
                .windows(EICAR_SIGNATURE.len())
                .any(|w| w == EICAR_SIGNATURE)
            {
                sock.write_all(b"stream: Eicar-Test-Signature FOUND\0")
                    .await
                    .unwrap();
            } else {
                sock.write_all(b"stream: OK\0").await.unwrap();
            }
        }
    });

    let temp_dir = std::env::temp_dir().join(format!("civic1_ev_{}", Uuid::new_v4()));
    let fs_store = Arc::new(LocalFsObjectStore::new(&temp_dir).unwrap());
    let clam = Arc::new(ClamAvScanner::new(addr.to_string()));
    let state = AppState::try_new_in_memory_with_evidence(fs_store.clone(), clam)
        .await
        .unwrap();
    let app = build_router(state.clone());
    let token = create_user_token(&state, "9861000007", "citizen").await;
    let gid = create_grievance(&app, &token, "private").await;

    let png = make_tiny_image(ImageFormat::Png);
    let boundary = "----civic1clamd";
    let mp_clean = build_multipart_body(boundary, "file", "ok.png", "image/png", &png);
    let req_clean = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/grievances/{gid}/evidence"))
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(mp_clean))
        .unwrap();
    let (cs, cb) = response_json(app.clone().oneshot(req_clean).await.unwrap()).await;
    assert_eq!(cs, StatusCode::CREATED);
    assert_eq!(cb["malware_scan_status"], "clean");

    let mp_eicar = build_multipart_body(
        boundary,
        "file",
        "bad.pdf",
        "application/pdf",
        EICAR_SIGNATURE,
    );
    let req_eicar = Request::builder()
        .method(Method::POST)
        .uri(format!("/v1/grievances/{gid}/evidence"))
        .header("authorization", format!("Bearer {token}"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(mp_eicar))
        .unwrap();
    let (es, eb) = response_json(app.clone().oneshot(req_eicar).await.unwrap()).await;
    assert_eq!(es, StatusCode::CREATED);
    assert_eq!(eb["malware_scan_status"], "quarantined");

    // Path traversal rejected by LocalFsObjectStore
    assert!(fs_store.get_object("../etc/passwd").await.is_err());
    let _ = std::fs::remove_dir_all(&temp_dir);

    // 2. Fail-closed checks in production (unset CIVIC1_ENV or production)
    let _guard = EnvGuard::set(&[
        ("CIVIC1_ENV", None),
        ("S3_ENDPOINT", None),
        ("EVIDENCE_S3_ENDPOINT", None),
        ("CLAMAV_HOST", None),
    ])
    .await;
    assert!(object_store_from_env().is_err());
    assert!(malware_scanner_from_env().is_err());
}
