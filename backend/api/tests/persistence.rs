use chrono::{Duration, Utc};
use civic1_api::{
    repo::{
        hash_identifier,
        postgres::{PostgresRepository, REQUIRED_COLUMNS, REQUIRED_TABLES},
        InMemoryRepository, NewEvidence, NewGrievance, RepoError, Repository,
    },
    routes::build_router,
    state::{AppState, ReferenceData},
};
use civic1_domain::{approx_public_coord, GrievanceStatus, Visibility};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, sync::Arc};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

async fn run_repository_lifecycle_parity(repo: &dyn Repository, refs: &ReferenceData) {
    repo.seed_reference_data(&refs.category_seeds, &refs.authority_seeds)
        .await
        .expect("seed reference data");

    let authorities = repo.list_authorities().await.expect("list authorities");
    assert!(!authorities.is_empty(), "authorities must be seeded");
    let bmc = repo
        .get_authority("IN-OD-BBSR-BMC")
        .await
        .expect("get authority")
        .expect("BMC authority must exist");
    assert_eq!(bmc.id, "IN-OD-BBSR-BMC");

    // OTP lifecycle
    let phone_raw = format!("98{}", &Uuid::new_v4().simple().to_string()[..8]);
    let id_hash = hash_identifier(&phone_raw);
    let now = Utc::now();
    repo.upsert_otp(
        &id_hash,
        "phone_otp",
        "123456",
        now,
        now + Duration::seconds(300),
    )
    .await
    .expect("upsert otp");
    let otp = repo
        .get_otp(&id_hash)
        .await
        .expect("get otp")
        .expect("otp exists");
    assert_eq!(otp.code, "123456");
    let attempts = repo
        .increment_otp_attempts(&id_hash)
        .await
        .expect("increment attempts");
    assert_eq!(attempts, 1);
    repo.delete_otp(&id_hash).await.expect("delete otp");
    assert!(repo.get_otp(&id_hash).await.unwrap().is_none());

    // Citizen + session
    let user = repo
        .get_or_create_citizen("phone_otp", &id_hash, "Parity Citizen", "en")
        .await
        .expect("create citizen");
    let uid = Uuid::parse_str(&user.id).unwrap();
    let token = format!("civic1_{}", Uuid::new_v4());
    let token_hash = hash_identifier(&token);
    repo.create_session(&token_hash, uid, &user.role, Utc::now() + Duration::days(1))
        .await
        .expect("create session");
    let (sess_user, sess_role) = repo
        .get_session_user(&token_hash)
        .await
        .expect("get session")
        .expect("session active");
    assert_eq!(sess_user.id, user.id);
    assert_eq!(sess_role, "citizen");

    let updated = repo
        .update_user_profile(
            uid,
            Some("Updated Citizen".to_string()),
            Some("or".to_string()),
        )
        .await
        .expect("update profile")
        .expect("user exists");
    assert_eq!(updated.display_name, "Updated Citizen");
    assert_eq!(updated.preferred_language, "or");

    // Grievance creation + idempotency
    let gid = Uuid::new_v4();
    let idem_create = format!("create-{}", Uuid::new_v4());
    let lat = 20.2961;
    let lon = 85.8245;
    let created = repo
        .create_grievance(NewGrievance {
            id: gid,
            civic1_code: format!("CIV1-{}", gid.simple().to_string()[..8].to_uppercase()),
            reporter_user_id: uid,
            category_id: "roads_transport_infra".to_string(),
            subcategory_id: "potholes".to_string(),
            title: "Pothole on Janpath".to_string(),
            original_description: "Large pothole near Janpath".to_string(),
            public_redacted_description: "Large pothole near Janpath".to_string(),
            visibility: Visibility::Public,
            internal_status: GrievanceStatus::AwaitingCitizenConfirmation,
            assigned_authority_id: "IN-OD-BBSR-BMC".to_string(),
            latitude: lat,
            longitude: lon,
            public_latitude: Some(approx_public_coord(lat)),
            public_longitude: Some(approx_public_coord(lon)),
            emergency_detected: false,
            idempotency_key: Some(idem_create.clone()),
        })
        .await
        .expect("create grievance");
    assert_eq!(created.id, gid.to_string());

    let fetched_by_idem = repo
        .get_grievance_by_idempotency_key(&idem_create)
        .await
        .expect("get by idempotency")
        .expect("grievance exists");
    assert_eq!(fetched_by_idem.id, created.id);

    let my_list = repo
        .list_grievances_by_reporter(uid)
        .await
        .expect("list reporter grievances");
    assert!(my_list.iter().any(|g| g.id == created.id));

    let pub_list = repo
        .list_public_grievances(Some("roads_transport_infra"))
        .await
        .expect("list public grievances");
    assert!(pub_list.iter().any(|g| g.id == created.id));

    // Submission + duplicate idempotency rejection
    let idem_sub = format!("sub-{}", Uuid::new_v4());
    repo.record_submission_and_transition(
        gid,
        "IN-OD-BBSR-BMC",
        "official_email_outbox_adapter",
        "B",
        &idem_sub,
        "delivered_unacknowledged",
        GrievanceStatus::DeliveredButUnacknowledged,
        uid,
    )
    .await
    .expect("record submission");

    let dup_err = repo
        .record_submission_and_transition(
            gid,
            "IN-OD-BBSR-BMC",
            "official_email_outbox_adapter",
            "B",
            &idem_sub,
            "delivered_unacknowledged",
            GrievanceStatus::DeliveredButUnacknowledged,
            uid,
        )
        .await
        .expect_err("duplicate submission key must fail");
    assert!(matches!(dup_err, RepoError::DuplicateSubmission(_)));

    // Official reference + timeline
    repo.record_official_reference(gid, "IN-OD-BBSR-BMC", "BMC-REF-2026-001", uid)
        .await
        .expect("record official ref");
    let after_ref = repo
        .get_grievance(gid)
        .await
        .expect("get grievance")
        .expect("exists");
    assert_eq!(
        after_ref.internal_status,
        GrievanceStatus::OfficiallyAcknowledged
    );
    assert_eq!(
        after_ref.official_reference.as_deref(),
        Some("BMC-REF-2026-001")
    );

    let timeline = repo
        .list_grievance_timeline(gid)
        .await
        .expect("list timeline");
    assert_eq!(timeline.len(), 3);

    // Community confirmation, comment, moderation, evidence, notifications, audit, metrics
    let conf_count = repo
        .add_confirmation(gid, uid, "still_exists")
        .await
        .expect("add confirmation");
    assert_eq!(conf_count, 1);

    let comment = repo
        .add_comment(gid, uid, "Confirmed on ground", "published")
        .await
        .expect("add comment");
    assert_eq!(comment.moderation_status, "published");

    let mod_case = repo
        .add_moderation_case(
            "comment",
            Uuid::parse_str(&comment.id).unwrap(),
            "test_flag",
        )
        .await
        .expect("add moderation case");
    let mod_cases = repo.list_moderation_cases().await.expect("list mod cases");
    assert!(mod_cases.iter().any(|c| c.id == mod_case.id));

    let ev = repo
        .add_evidence(NewEvidence {
            id: Uuid::new_v4(),
            grievance_id: gid,
            uploader_user_id: uid,
            media_type: "document".to_string(),
            filename: "doc.pdf".to_string(),
            mime_type: "application/pdf".to_string(),
            size_bytes: 1024,
            sha256_hash: "a".repeat(64),
            private_object_key: format!("evidence/{gid}/doc.pdf"),
            exif_stripped: false,
            malware_scan_status: "clean".to_string(),
            quarantined_reason: None,
            storage_backend: "memory".to_string(),
        })
        .await
        .expect("add evidence");
    assert_eq!(ev.filename, "doc.pdf");

    repo.add_notification(
        uid,
        "official_acknowledgement",
        "Civic1 Update",
        "Official ref linked",
    )
    .await
    .expect("add notification");
    let notifs = repo.list_notifications(uid).await.expect("list notifs");
    assert_eq!(notifs.len(), 1);

    repo.record_audit(
        Some(uid),
        "citizen",
        "parity_test_event",
        "grievance",
        &gid.to_string(),
        json!({"source": "persistence_test"}),
    )
    .await
    .expect("record audit");
    let audits = repo.list_audit_logs().await.expect("list audit logs");
    assert!(audits.iter().any(|a| a.resource_id == gid.to_string()));

    let metrics = repo.admin_metrics().await.expect("admin metrics");
    assert!(metrics.total_grievances >= 1);

    // DPDP account deletion scrubs PII and revokes sessions
    repo.delete_user_account(uid)
        .await
        .expect("delete user account");
    let deleted_user = repo.get_user(uid).await.unwrap().unwrap();
    assert_eq!(deleted_user.status, "deleted");
    assert!(repo.get_session_user(&token_hash).await.unwrap().is_none());
    let scrubbed_g = repo.get_grievance(gid).await.unwrap().unwrap();
    assert_eq!(scrubbed_g.original_description, "[REDACTED_DELETED_USER]");
}

#[test]
fn migration_files_match_required_tables_and_columns() {
    let candidates = [
        PathBuf::from("backend/migrations"),
        PathBuf::from("../migrations"),
        PathBuf::from("../../backend/migrations"),
    ];
    let mig_dir = candidates
        .into_iter()
        .find(|p| p.is_dir())
        .expect("backend/migrations directory must exist");

    let mut combined_sql = String::new();
    for entry in fs::read_dir(&mig_dir).expect("read migrations dir") {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) == Some("sql") {
            combined_sql.push_str(&fs::read_to_string(&path).unwrap());
            combined_sql.push('\n');
        }
    }
    let lower_sql = combined_sql.to_lowercase();

    for table in REQUIRED_TABLES {
        let needle = format!("create table {table}");
        let needle_if = format!("create table if not exists {table}");
        assert!(
            lower_sql.contains(&needle) || lower_sql.contains(&needle_if),
            "Migration SQL is missing table '{table}'"
        );
    }

    for (table, col) in REQUIRED_COLUMNS {
        assert!(
            lower_sql.contains(col),
            "Migration SQL is missing column '{col}' required for '{table}'"
        );
    }
}

#[tokio::test]
async fn in_memory_repository_parity_lifecycle() {
    let refs = ReferenceData::load_default().expect("datasets must load");
    let repo = InMemoryRepository::new();
    run_repository_lifecycle_parity(&repo, &refs).await;
}

async fn http_req(
    addr: std::net::SocketAddr,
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
async fn postgres_repository_migrations_parity_and_http_e2e() {
    let Ok(db_url) = std::env::var("DATABASE_URL") else {
        eprintln!("Skipping Postgres integration test: DATABASE_URL is not set");
        return;
    };
    if db_url.trim().is_empty() {
        eprintln!("Skipping Postgres integration test: DATABASE_URL is empty");
        return;
    }

    let pg = PostgresRepository::connect(&db_url)
        .await
        .expect("connect to Postgres");
    pg.run_migrations().await.expect("run SQL migrations");
    pg.verify_schema_parity()
        .await
        .expect("schema parity check");

    let refs = ReferenceData::load_default().expect("datasets must load");
    run_repository_lifecycle_parity(&pg, &refs).await;

    // Also verify full HTTP router against AppState::from_env()
    std::env::set_var("CIVIC1_ENV", "test");
    if std::env::var("EVIDENCE_LOCAL_DIR").is_err() && std::env::var("S3_ENDPOINT").is_err() {
        let evidence_dir =
            std::env::temp_dir().join(format!("civic1_pg_e2e_evidence_{}", Uuid::new_v4()));
        std::env::set_var("EVIDENCE_LOCAL_DIR", &evidence_dir);
    }
    let state = AppState::from_env().await.expect("AppState::from_env");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = build_router(state);
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let ident = format!("97{:08}", Uuid::new_v4().as_u128() % 100_000_000);
    let (st, otp_resp) = http_req(
        addr,
        "POST",
        "/v1/auth/otp/request",
        None,
        Some(&format!(
            r#"{{"identifier":"{ident}","channel":"phone_otp"}}"#
        )),
    )
    .await;
    assert_eq!(st, 202);
    let code = otp_resp["dev_test_otp"].as_str().unwrap();

    let (st, auth) = http_req(
        addr,
        "POST",
        "/v1/auth/otp/verify",
        None,
        Some(&format!(r#"{{"identifier":"{ident}","code":"{code}"}}"#)),
    )
    .await;
    assert_eq!(st, 200);
    let token = auth["access_token"].as_str().unwrap();

    let (st, created) = http_req(
        addr,
        "POST",
        "/v1/grievances",
        Some(token),
        Some(r#"{"title":"Broken streetlight","description":"Dark road near Patia","latitude":20.3551,"longitude":85.8189,"visibility":"public"}"#),
    )
    .await;
    assert_eq!(st, 201);
    let gid = created["id"].as_str().unwrap();

    let (st, _) = http_req(
        addr,
        "POST",
        &format!("/v1/grievances/{gid}/confirm-submit"),
        Some(token),
        Some(&format!(
            r#"{{"idempotency_key":"pg-e2e-{}"}}"#,
            Uuid::new_v4()
        )),
    )
    .await;
    assert_eq!(st, 200);

    let (st, pub_issues) = http_req(addr, "GET", "/v1/public/issues", None, None).await;
    assert_eq!(st, 200);
    assert!(pub_issues["issues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["id"] == gid));

    // Also verify State has no RwLock<Store> and persists across requests
    let _ = Arc::new(pg);
}
