use chrono::{DateTime, Utc};
use civic1_domain::{CategoryDef, GrievanceStatus, JurisdictionZones, Visibility};
use civic1_integrations::AuthorityRecord;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, RwLock},
};
use uuid::Uuid;

use crate::config::{default_zones, find_dataset_in, parse_capability};

#[derive(Clone)]
pub struct AppState {
    pub inner: Arc<RwLock<Store>>,
}

pub struct Store {
    pub categories_raw: Value,
    pub categories: Vec<CategoryDef>,
    pub authorities_raw: Value,
    pub authorities: HashMap<String, AuthorityRecord>,
    pub zones: JurisdictionZones,
    pub users: HashMap<String, UserRecord>,
    pub identifier_to_user: HashMap<String, String>,
    pub otps: HashMap<String, OtpRecord>,
    pub tokens: HashMap<String, TokenRecord>,
    pub grievances: HashMap<String, GrievanceRecord>,
    pub idempotency_create: HashMap<String, String>,
    pub seen_submit_keys: HashSet<String>,
    pub confirmations: HashSet<(String, String, String)>,
    pub comments: Vec<CommentRecord>,
    pub moderation_cases: Vec<ModerationCase>,
    pub notifications: Vec<NotificationRecord>,
    pub audit_logs: Vec<AuditEvent>,
    pub evidence_records: Vec<EvidenceRecord>,
}

#[derive(Clone, Serialize)]
pub struct UserRecord {
    pub id: String,
    pub display_name: String,
    pub preferred_language: String,
    pub role: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Clone)]
pub struct OtpRecord {
    pub code: String,
    pub attempts: u32,
    pub issued_at: DateTime<Utc>,
}

#[derive(Clone, Serialize)]
pub struct EvidenceRecord {
    pub id: String,
    pub grievance_id: String,
    pub uploader_user_id: String,
    pub filename: String,
    pub mime_type: String,
    pub size_bytes: usize,
    pub created_at: String,
}

#[derive(Clone)]
pub struct TokenRecord {
    pub user_id: String,
    pub role: String,
}

#[derive(Clone, Serialize)]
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

#[derive(Clone, Serialize)]
pub struct CommentRecord {
    pub id: String,
    pub grievance_id: String,
    pub author_user_id: String,
    pub body: String,
    pub moderation_status: String,
    pub created_at: String,
}

#[derive(Clone, Serialize)]
pub struct ModerationCase {
    pub id: String,
    pub target_type: String,
    pub target_id: String,
    pub reason_code: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Clone, Serialize)]
pub struct NotificationRecord {
    pub id: String,
    pub user_id: String,
    pub event_type: String,
    pub lockscreen_safe_title: String,
    pub detail_body: String,
    pub read_flag: bool,
    pub created_at: String,
}

#[derive(Clone, Serialize)]
pub struct AuditEvent {
    pub id: String,
    pub actor_user_id: Option<String>,
    pub actor_role: String,
    pub action: String,
    pub resource_type: String,
    pub resource_id: String,
    pub occurred_at: String,
}

impl AppState {
    pub fn try_new() -> Result<Self, String> {
        let roots = [
            PathBuf::from("."),
            PathBuf::from(".."),
            PathBuf::from("../.."),
        ];
        Self::try_new_in(&roots)
    }

    pub fn try_new_in(roots: &[PathBuf]) -> Result<Self, String> {
        let categories_raw: Value =
            find_dataset_in(roots, "datasets/categories/grievance_categories.json")
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(|| json!({ "categories": [] }));
        let categories: Vec<CategoryDef> = categories_raw
            .get("categories")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        let authorities_text = find_dataset_in(
            roots,
            "datasets/authorities/bhubaneswar_odisha_authorities.json",
        )
        .ok_or_else(|| {
            "Failed to locate authorities dataset: datasets/authorities/bhubaneswar_odisha_authorities.json".to_string()
        })?;

        let authorities_raw: Value = serde_json::from_str(&authorities_text)
            .map_err(|err| format!("Failed to parse authorities dataset: {err}"))?;

        let mut authorities = HashMap::new();
        let arr = authorities_raw
            .get("authorities")
            .and_then(|v| v.as_array())
            .ok_or_else(|| "Authorities dataset is missing 'authorities' array".to_string())?;

        for item in arr {
            if let (Some(id), Some(name), Some(level)) = (
                item.get("id").and_then(|v| v.as_str()),
                item.get("official_name").and_then(|v| v.as_str()),
                item.get("submission_capability_level")
                    .and_then(|v| v.as_str()),
            ) {
                let email = item
                    .get("verified_contacts")
                    .and_then(|c| c.get("email"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let portal = item
                    .get("official_grievance_portal")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                authorities.insert(
                    id.to_string(),
                    AuthorityRecord {
                        id: id.to_string(),
                        official_name: name.to_string(),
                        submission_capability_level: parse_capability(level),
                        verified_email: email,
                        official_grievance_portal: portal,
                    },
                );
            }
        }
        if authorities.is_empty() {
            return Err("Authorities dataset contains no valid authority records".to_string());
        }

        let zones: JurisdictionZones =
            find_dataset_in(roots, "datasets/jurisdictions/bhubaneswar_zones.json")
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_else(default_zones);

        Ok(Self {
            inner: Arc::new(RwLock::new(Store {
                categories_raw,
                categories,
                authorities_raw,
                authorities,
                zones,
                users: HashMap::new(),
                identifier_to_user: HashMap::new(),
                otps: HashMap::new(),
                tokens: HashMap::new(),
                grievances: HashMap::new(),
                idempotency_create: HashMap::new(),
                seen_submit_keys: HashSet::new(),
                confirmations: HashSet::new(),
                comments: Vec::new(),
                moderation_cases: Vec::new(),
                notifications: Vec::new(),
                audit_logs: Vec::new(),
                evidence_records: Vec::new(),
            })),
        })
    }
}

pub fn record_audit(
    store: &mut Store,
    actor_id: Option<&str>,
    role: &str,
    action: &str,
    resource_type: &str,
    resource_id: &str,
) {
    store.audit_logs.push(AuditEvent {
        id: Uuid::new_v4().to_string(),
        actor_user_id: actor_id.map(|s| s.to_string()),
        actor_role: role.to_string(),
        action: action.to_string(),
        resource_type: resource_type.to_string(),
        resource_id: resource_id.to_string(),
        occurred_at: Utc::now().to_rfc3339(),
    });
}
