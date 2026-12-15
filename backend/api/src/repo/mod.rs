pub mod in_memory;
pub mod postgres;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use civic1_domain::{GrievanceStatus, Visibility};
use civic1_integrations::AuthorityRecord;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use thiserror::Error;
use uuid::Uuid;

pub use in_memory::{InMemoryRepository, QueuedOfficialEmail};
pub use postgres::PostgresRepository;

#[derive(Debug, Error)]
pub enum RepoError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("duplicate submission for idempotency key: {0}")]
    DuplicateSubmission(String),
    #[error("invalid data: {0}")]
    InvalidData(String),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("migration error: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
}

pub fn hash_identifier(raw: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw.trim().as_bytes());
    hex::encode(hasher.finalize())
}

pub fn status_to_str(status: GrievanceStatus) -> String {
    serde_json::to_value(status)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "draft".to_string())
}

pub fn str_to_status(s: &str) -> Result<GrievanceStatus, RepoError> {
    serde_json::from_value(Value::String(s.to_string()))
        .map_err(|e| RepoError::InvalidData(format!("invalid status '{s}': {e}")))
}

pub fn visibility_to_str(v: Visibility) -> &'static str {
    match v {
        Visibility::Public => "public",
        Visibility::Private => "private",
    }
}

pub fn str_to_visibility(s: &str) -> Result<Visibility, RepoError> {
    match s {
        "public" => Ok(Visibility::Public),
        "private" => Ok(Visibility::Private),
        _ => Err(RepoError::InvalidData(format!("invalid visibility '{s}'"))),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRecord {
    pub id: String,
    pub display_name: String,
    pub preferred_language: String,
    pub role: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct OtpRecord {
    pub identifier_hash: String,
    pub channel: String,
    pub code: String,
    pub attempts: u32,
    pub issued_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct RateLimitStatus {
    pub allowed: bool,
    pub locked_until: Option<DateTime<Utc>>,
    pub remaining: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrievanceRecord {
    pub id: String,
    pub civic1_code: String,
    pub reporter_user_id: String,
    pub category_id: String,
    pub subcategory_id: String,
    pub title: String,
    pub original_description: String,
    pub public_redacted_description: String,
    pub visibility: Visibility,
    pub internal_status: GrievanceStatus,
    pub official_status: Option<String>,
    pub official_reference: Option<String>,
    pub assigned_authority_id: String,
    pub latitude: f64,
    pub longitude: f64,
    pub public_latitude: Option<f64>,
    pub public_longitude: Option<f64>,
    pub emergency_detected: bool,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct NewGrievance {
    pub id: Uuid,
    pub civic1_code: String,
    pub reporter_user_id: Uuid,
    pub category_id: String,
    pub subcategory_id: String,
    pub title: String,
    pub original_description: String,
    pub public_redacted_description: String,
    pub visibility: Visibility,
    pub internal_status: GrievanceStatus,
    pub assigned_authority_id: String,
    pub latitude: f64,
    pub longitude: f64,
    pub public_latitude: Option<f64>,
    pub public_longitude: Option<f64>,
    pub emergency_detected: bool,
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusEventRecord {
    pub id: String,
    pub grievance_id: String,
    pub previous_status: Option<String>,
    pub new_status: String,
    pub status_scope: String,
    pub source: String,
    pub actor_id: Option<String>,
    pub official_reference: Option<String>,
    pub occurred_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceRecord {
    pub id: String,
    pub grievance_id: String,
    pub uploader_user_id: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: usize,
    pub exif_stripped: bool,
    pub malware_scan_status: String,
    pub created_at: String,
}

/// A Level B official-email delivery request written to `outbox_items` in the same
/// transaction as the submission attempt (transactional outbox). The SMTP worker
/// (`civic1-outbox-worker`) delivers it and only then moves the grievance to
/// `delivered_but_unacknowledged`.
#[derive(Debug, Clone)]
pub struct OfficialEmailOutbox {
    pub recipient_email: String,
    pub payload: Value,
}

#[derive(Debug, Clone)]
pub struct NewEvidence {
    pub id: Uuid,
    pub grievance_id: Uuid,
    pub uploader_user_id: Uuid,
    pub media_type: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: usize,
    pub sha256_hash: String,
    pub private_object_key: String,
    pub exif_stripped: bool,
    pub malware_scan_status: String,
    pub quarantined_reason: Option<String>,
    pub storage_backend: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommentRecord {
    pub id: String,
    pub grievance_id: String,
    pub author_user_id: String,
    pub body: String,
    pub moderation_status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModerationCase {
    pub id: String,
    pub target_type: String,
    pub target_id: String,
    pub reason_code: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationRecord {
    pub id: String,
    pub user_id: String,
    pub event_type: String,
    pub lockscreen_safe_title: String,
    pub detail_body: String,
    pub read_flag: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    pub id: String,
    pub actor_user_id: Option<String>,
    pub actor_role: String,
    pub action: String,
    pub resource_type: String,
    pub resource_id: String,
    pub occurred_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminMetrics {
    pub total_grievances: usize,
    pub public_issues: usize,
    pub private_grievances: usize,
    pub open_moderation_cases: usize,
}

#[derive(Debug, Clone)]
pub struct CategorySeed {
    pub id: String,
    pub name_json: Value,
    pub default_visibility: String,
    pub emergency_flag: bool,
    pub pilot_supported: bool,
}

#[derive(Debug, Clone)]
pub struct AuthoritySeed {
    pub record: AuthorityRecord,
    pub government_level: String,
    pub state: String,
    pub district: Option<String>,
    pub municipality: Option<String>,
    pub verification_source: String,
}

#[async_trait]
pub trait Repository: Send + Sync {
    // Reference data seeding & lookup
    async fn seed_reference_data(
        &self,
        categories: &[CategorySeed],
        authorities: &[AuthoritySeed],
    ) -> Result<(), RepoError>;
    async fn get_authority(&self, id: &str) -> Result<Option<AuthorityRecord>, RepoError>;
    async fn list_authorities(&self) -> Result<Vec<AuthorityRecord>, RepoError>;

    // Auth: OTPs, users, sessions
    async fn upsert_otp(
        &self,
        identifier_hash: &str,
        channel: &str,
        code: &str,
        issued_at: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<(), RepoError>;
    async fn get_otp(&self, identifier_hash: &str) -> Result<Option<OtpRecord>, RepoError>;
    async fn increment_otp_attempts(&self, identifier_hash: &str) -> Result<u32, RepoError>;
    async fn delete_otp(&self, identifier_hash: &str) -> Result<(), RepoError>;

    async fn get_or_create_citizen(
        &self,
        provider: &str,
        identifier_hash: &str,
        display_name: &str,
        language: &str,
    ) -> Result<UserRecord, RepoError>;
    async fn create_session(
        &self,
        token_hash: &str,
        user_id: Uuid,
        role: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), RepoError>;
    #[allow(clippy::too_many_arguments)]
    async fn create_auth_session(
        &self,
        session_id: Uuid,
        token_hash: &str,
        user_id: Uuid,
        role: &str,
        expires_at: DateTime<Utc>,
        refresh_token_hash: &str,
        refresh_expires_at: DateTime<Utc>,
    ) -> Result<(), RepoError>;
    async fn get_session_user(
        &self,
        token_hash: &str,
    ) -> Result<Option<(UserRecord, String)>, RepoError>;
    async fn get_session_user_by_id(
        &self,
        session_id: Uuid,
    ) -> Result<Option<(UserRecord, String)>, RepoError>;
    async fn rotate_refresh_session(
        &self,
        current_refresh_hash: &str,
        new_refresh_hash: &str,
        new_expires_at: DateTime<Utc>,
        new_refresh_expires_at: DateTime<Utc>,
    ) -> Result<Option<(Uuid, UserRecord, String)>, RepoError>;
    async fn revoke_session(&self, session_id: Uuid) -> Result<bool, RepoError>;
    async fn check_rate_limit(
        &self,
        scope: &str,
        identifier_hash: &str,
        now: DateTime<Utc>,
        window_seconds: i64,
        max_attempts: u32,
    ) -> Result<RateLimitStatus, RepoError>;
    async fn check_and_record_rate_limit(
        &self,
        scope: &str,
        identifier_hash: &str,
        now: DateTime<Utc>,
        window_seconds: i64,
        max_attempts: u32,
        lockout_seconds: Option<i64>,
    ) -> Result<RateLimitStatus, RepoError>;
    async fn clear_rate_limit(&self, scope: &str, identifier_hash: &str) -> Result<(), RepoError>;
    async fn get_user(&self, user_id: Uuid) -> Result<Option<UserRecord>, RepoError>;
    async fn update_user_profile(
        &self,
        user_id: Uuid,
        display_name: Option<String>,
        preferred_language: Option<String>,
    ) -> Result<Option<UserRecord>, RepoError>;
    async fn delete_user_account(&self, user_id: Uuid) -> Result<(), RepoError>;

    // Grievances, timeline, submission, official ref, escalation
    async fn get_grievance_by_idempotency_key(
        &self,
        key: &str,
    ) -> Result<Option<GrievanceRecord>, RepoError>;
    async fn create_grievance(&self, input: NewGrievance) -> Result<GrievanceRecord, RepoError>;
    async fn get_grievance(&self, id: Uuid) -> Result<Option<GrievanceRecord>, RepoError>;
    async fn list_grievances_by_reporter(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<GrievanceRecord>, RepoError>;
    async fn list_public_grievances(
        &self,
        category_id: Option<&str>,
    ) -> Result<Vec<GrievanceRecord>, RepoError>;
    async fn list_grievance_timeline(
        &self,
        grievance_id: Uuid,
    ) -> Result<Vec<StatusEventRecord>, RepoError>;

    #[allow(clippy::too_many_arguments)]
    async fn record_submission_and_transition(
        &self,
        grievance_id: Uuid,
        authority_id: &str,
        adapter_name: &str,
        capability_level: &str,
        idempotency_key: &str,
        submission_status: &str,
        new_status: GrievanceStatus,
        actor_id: Uuid,
    ) -> Result<(), RepoError>;

    /// Records the submission attempt, transitions the grievance, and enqueues a Level B
    /// official-email outbox item atomically.
    #[allow(clippy::too_many_arguments)]
    async fn record_submission_with_official_email(
        &self,
        grievance_id: Uuid,
        authority_id: &str,
        adapter_name: &str,
        idempotency_key: &str,
        submission_status: &str,
        new_status: GrievanceStatus,
        actor_id: Uuid,
        outbox: OfficialEmailOutbox,
    ) -> Result<(), RepoError>;

    /// SHA-256 hashes of malware-clean evidence attached to a grievance (oldest first).
    async fn list_clean_evidence_hashes(
        &self,
        grievance_id: Uuid,
    ) -> Result<Vec<String>, RepoError>;

    async fn record_official_reference(
        &self,
        grievance_id: Uuid,
        authority_id: &str,
        official_reference: &str,
        actor_id: Uuid,
    ) -> Result<(), RepoError>;

    async fn update_grievance_status(
        &self,
        grievance_id: Uuid,
        new_status: GrievanceStatus,
        actor_id: Option<Uuid>,
        source: &str,
        supporting_info: Value,
    ) -> Result<(), RepoError>;

    async fn create_escalation_request(
        &self,
        grievance_id: Uuid,
        target_authority_id: Option<&str>,
        reason: &str,
        actor_id: Uuid,
    ) -> Result<(), RepoError>;

    // Community, comments, moderation, evidence, notifications
    async fn add_confirmation(
        &self,
        grievance_id: Uuid,
        user_id: Uuid,
        confirmation_type: &str,
    ) -> Result<usize, RepoError>;
    async fn add_comment(
        &self,
        grievance_id: Uuid,
        author_user_id: Uuid,
        body: &str,
        moderation_status: &str,
    ) -> Result<CommentRecord, RepoError>;
    async fn add_moderation_case(
        &self,
        target_type: &str,
        target_id: Uuid,
        reason_code: &str,
    ) -> Result<ModerationCase, RepoError>;
    async fn list_moderation_cases(&self) -> Result<Vec<ModerationCase>, RepoError>;
    async fn add_evidence(&self, input: NewEvidence) -> Result<EvidenceRecord, RepoError>;
    async fn get_evidence(&self, id: Uuid) -> Result<Option<(EvidenceRecord, String)>, RepoError>;
    async fn add_notification(
        &self,
        user_id: Uuid,
        event_type: &str,
        lockscreen_safe_title: &str,
        detail_body: &str,
    ) -> Result<NotificationRecord, RepoError>;
    async fn list_notifications(&self, user_id: Uuid)
        -> Result<Vec<NotificationRecord>, RepoError>;
    async fn admin_metrics(&self) -> Result<AdminMetrics, RepoError>;

    // Audit logs
    async fn record_audit(
        &self,
        actor_user_id: Option<Uuid>,
        actor_role: &str,
        action: &str,
        resource_type: &str,
        resource_id: &str,
        metadata: Value,
    ) -> Result<(), RepoError>;
    async fn list_audit_logs(&self) -> Result<Vec<AuditEvent>, RepoError>;
}
