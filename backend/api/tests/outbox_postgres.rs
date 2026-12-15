//! Live Postgres check of the Level B transactional outbox lifecycle:
//! API enqueue -> worker claim -> delivered / dead-letter -> grievance status sync.
//! Skips when `DATABASE_URL` is unset (CI's ci-backend job provides PostGIS).

use chrono::Utc;
use civic1_api::{
    repo::{hash_identifier, NewGrievance, OfficialEmailOutbox, PostgresRepository, Repository},
    state::ReferenceData,
};
use civic1_domain::{approx_public_coord, GrievanceStatus, Visibility};
use civic1_workers::{OutboxStatus, OutboxStore, PostgresOutboxStore};
use serde_json::json;
use uuid::Uuid;

async fn queued_grievance(repo: &PostgresRepository, uid: Uuid) -> (Uuid, String) {
    let gid = Uuid::new_v4();
    let (lat, lon) = (20.2895, 85.8445);
    repo.create_grievance(NewGrievance {
        id: gid,
        civic1_code: format!("CIV1-{}", gid.simple().to_string()[..8].to_uppercase()),
        reporter_user_id: uid,
        category_id: "roads_transport_infra".to_string(),
        subcategory_id: "streetlights".to_string(),
        title: "Broken streetlight".to_string(),
        original_description: "Streetlight out near Saheed Nagar".to_string(),
        public_redacted_description: "Streetlight out near Saheed Nagar".to_string(),
        visibility: Visibility::Public,
        internal_status: GrievanceStatus::AwaitingCitizenConfirmation,
        assigned_authority_id: "IN-OD-BBSR-BMC".to_string(),
        latitude: lat,
        longitude: lon,
        public_latitude: Some(approx_public_coord(lat)),
        public_longitude: Some(approx_public_coord(lon)),
        emergency_detected: false,
        idempotency_key: None,
    })
    .await
    .expect("create grievance");

    let idem = format!("outbox-pg-{}", Uuid::new_v4());
    repo.record_submission_with_official_email(
        gid,
        "IN-OD-BBSR-BMC",
        "official_email_outbox_adapter",
        &idem,
        "queued",
        GrievanceStatus::SubmissionAttempted,
        uid,
        OfficialEmailOutbox {
            recipient_email: "grievance@bmc.gov.in".to_string(),
            payload: json!({ "subject": "[Civic1] Broken streetlight", "body_text": "body" }),
        },
    )
    .await
    .expect("enqueue official email");

    // Same idempotency key must not enqueue twice.
    assert!(repo
        .record_submission_with_official_email(
            gid,
            "IN-OD-BBSR-BMC",
            "official_email_outbox_adapter",
            &idem,
            "queued",
            GrievanceStatus::SubmissionAttempted,
            uid,
            OfficialEmailOutbox {
                recipient_email: "grievance@bmc.gov.in".to_string(),
                payload: json!({}),
            },
        )
        .await
        .is_err());
    (gid, idem)
}

async fn attempt_status(repo: &PostgresRepository, idem: &str) -> String {
    sqlx::query_scalar("SELECT status FROM submission_attempts WHERE idempotency_key = $1")
        .bind(idem)
        .fetch_one(repo.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn outbox_delivery_and_dead_letter_sync_grievance_status() {
    let Some(db_url) = std::env::var("DATABASE_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
    else {
        eprintln!("Skipping Postgres outbox test: DATABASE_URL is not set");
        return;
    };

    let repo = PostgresRepository::connect(&db_url).await.expect("connect");
    repo.run_migrations().await.expect("migrations");
    let refs = ReferenceData::load_default().expect("datasets");
    repo.seed_reference_data(&refs.category_seeds, &refs.authority_seeds)
        .await
        .expect("seed");
    let user = repo
        .get_or_create_citizen(
            "phone_otp",
            &hash_identifier(&format!("outbox-pg-{}", Uuid::new_v4())),
            "Outbox PG",
            "en",
        )
        .await
        .unwrap();
    let uid = Uuid::parse_str(&user.id).unwrap();
    let store = PostgresOutboxStore::new(repo.pool().clone());

    let (delivered_gid, delivered_idem) = queued_grievance(&repo, uid).await;
    let (failed_gid, failed_idem) = queued_grievance(&repo, uid).await;

    let claimed = store
        .claim_due_pending(Utc::now() + chrono::Duration::seconds(5), 500)
        .await
        .unwrap();
    let delivered_item = claimed
        .iter()
        .find(|i| i.grievance_id == delivered_gid)
        .expect("delivered item claimed");
    let failed_item = claimed
        .iter()
        .find(|i| i.grievance_id == failed_gid)
        .expect("failed item claimed");
    assert_eq!(delivered_item.status, OutboxStatus::InFlight);
    assert_eq!(
        delivered_item.recipient_email.as_deref(),
        Some("grievance@bmc.gov.in")
    );

    store
        .mark_delivered(delivered_item.id, Utc::now())
        .await
        .unwrap();
    store
        .mark_dead_letter(
            failed_item.id,
            5,
            "smtp 550 mailbox unavailable".into(),
            Utc::now(),
        )
        .await
        .unwrap();

    let delivered = repo.get_grievance(delivered_gid).await.unwrap().unwrap();
    assert_eq!(
        delivered.internal_status,
        GrievanceStatus::DeliveredButUnacknowledged
    );
    assert_eq!(
        attempt_status(&repo, &delivered_idem).await,
        "delivered_unacknowledged"
    );

    let failed = repo.get_grievance(failed_gid).await.unwrap().unwrap();
    assert_eq!(failed.internal_status, GrievanceStatus::SubmissionFailed);
    assert_eq!(attempt_status(&repo, &failed_idem).await, "failed");

    let timeline = repo.list_grievance_timeline(failed_gid).await.unwrap();
    assert!(timeline
        .iter()
        .any(|e| e.new_status == "submission_failed" && e.source == "outbox_worker"));
}
