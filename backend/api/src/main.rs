use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use chrono::{DateTime, Duration, Utc};
use civic1_domain::{
    approx_public_coord, classify_grievance, resolve_jurisdiction, validate_transition,
    BoundingBox, CategoryDef, GrievanceStatus, JurisdictionZones, SpecialCorridor, Visibility,
};
use civic1_integrations::{prepare_and_submit, AdapterError, AuthorityRecord, CapabilityLevel};
use rand::{rngs::OsRng, Rng};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, RwLock},
};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    inner: Arc<RwLock<Store>>,
}

struct Store {
    categories_raw: Value,
    categories: Vec<CategoryDef>,
    authorities_raw: Value,
    authorities: HashMap<String, AuthorityRecord>,
    zones: JurisdictionZones,
    users: HashMap<String, UserRecord>,
    identifier_to_user: HashMap<String, String>,
    otps: HashMap<String, OtpRecord>,
    tokens: HashMap<String, TokenRecord>,
    grievances: HashMap<String, GrievanceRecord>,
    idempotency_create: HashMap<String, String>,
    seen_submit_keys: HashSet<String>,
    confirmations: HashSet<(String, String, String)>,
    comments: Vec<CommentRecord>,
    moderation_cases: Vec<ModerationCase>,
    notifications: Vec<NotificationRecord>,
    audit_logs: Vec<AuditEvent>,
    evidence_records: Vec<EvidenceRecord>,
}

const MAX_OTP_ATTEMPTS: u32 = 5;
const OTP_TTL_SECONDS: i64 = 300;

#[derive(Clone, Serialize)]
struct UserRecord {
    id: String,
    display_name: String,
    preferred_language: String,
    role: String,
    status: String,
    created_at: String,
}

#[derive(Clone)]
struct OtpRecord {
    code: String,
    attempts: u32,
    issued_at: DateTime<Utc>,
}

#[derive(Clone, Serialize)]
struct EvidenceRecord {
    id: String,
    grievance_id: String,
    uploader_user_id: String,
    filename: String,
    mime_type: String,
    size_bytes: usize,
    created_at: String,
}

#[derive(Clone)]
struct TokenRecord {
    user_id: String,
    role: String,
}

#[derive(Clone, Serialize)]
struct GrievanceRecord {
    id: String,
    civic1_code: String,
    reporter_user_id: String,
    category_id: String,
    subcategory_id: String,
    title: String,
    original_description: String,
    public_redacted_description: String,
    visibility: Visibility,
    internal_status: GrievanceStatus,
    official_status: Option<String>,
    official_reference: Option<String>,
    assigned_authority_id: String,
    latitude: f64,
    longitude: f64,
    public_latitude: Option<f64>,
    public_longitude: Option<f64>,
    emergency_detected: bool,
    created_at: String,
}

#[derive(Clone, Serialize)]
struct CommentRecord {
    id: String,
    grievance_id: String,
    author_user_id: String,
    body: String,
    moderation_status: String,
    created_at: String,
}

#[derive(Clone, Serialize)]
struct ModerationCase {
    id: String,
    target_type: String,
    target_id: String,
    reason_code: String,
    status: String,
    created_at: String,
}

#[derive(Clone, Serialize)]
struct NotificationRecord {
    id: String,
    user_id: String,
    event_type: String,
    lockscreen_safe_title: String,
    detail_body: String,
    read_flag: bool,
    created_at: String,
}

#[derive(Clone, Serialize)]
struct AuditEvent {
    id: String,
    actor_user_id: Option<String>,
    actor_role: String,
    action: String,
    resource_type: String,
    resource_id: String,
    occurred_at: String,
}

fn find_dataset_in(roots: &[PathBuf], rel_path: &str) -> Option<String> {
    for root in roots {
        let p = root.join(rel_path);
        if let Ok(content) = fs::read_to_string(p) {
            return Some(content);
        }
    }
    None
}

fn parse_capability(s: &str) -> CapabilityLevel {
    match s {
        "A" => CapabilityLevel::A,
        "B" => CapabilityLevel::B,
        "C" => CapabilityLevel::C,
        "D" => CapabilityLevel::D,
        _ => CapabilityLevel::E,
    }
}

fn default_zones() -> JurisdictionZones {
    JurisdictionZones {
        bmc_bounding_box: BoundingBox {
            min_lat: 20.195,
            max_lat: 20.38,
            min_lon: 85.755,
            max_lon: 85.915,
        },
        odisha_bounding_box: BoundingBox {
            min_lat: 17.78,
            max_lat: 22.57,
            min_lon: 81.37,
            max_lon: 87.53,
        },
        special_corridors: vec![
            SpecialCorridor {
                id: "NH16_BHUBANESWAR".to_string(),
                owner_authority_id: "IN-NAT-NHAI".to_string(),
                keywords: vec![
                    "nh-16".to_string(),
                    "nh16".to_string(),
                    "national highway 16".to_string(),
                ],
                polyline_waypoints: vec![[20.2569, 85.7792], [20.2961, 85.8245], [20.321, 85.881]],
                corridor_buffer_meters: 120.0,
            },
            SpecialCorridor {
                id: "PWD_ARTERIAL_BHUBANESWAR".to_string(),
                owner_authority_id: "IN-OD-WORKS-PWD".to_string(),
                keywords: vec![
                    "janpath".to_string(),
                    "sachivalaya marg".to_string(),
                    "pwd road".to_string(),
                ],
                polyline_waypoints: vec![[20.268, 85.843], [20.285, 85.844]],
                corridor_buffer_meters: 100.0,
            },
        ],
    }
}

impl AppState {
    fn try_new() -> Result<Self, String> {
        let roots = [
            PathBuf::from("."),
            PathBuf::from(".."),
            PathBuf::from("../.."),
        ];
        Self::try_new_in(&roots)
    }

    fn try_new_in(roots: &[PathBuf]) -> Result<Self, String> {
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

fn api_error(status: StatusCode, code: &str, message: &str) -> (StatusCode, Json<Value>) {
    (
        status,
        Json(json!({
            "error": code,
            "message": message,
            "status": status.as_u16()
        })),
    )
}

fn extract_auth(
    headers: &HeaderMap,
    store: &Store,
) -> Result<(String, String), (StatusCode, Json<Value>)> {
    let hdr = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let token = hdr
        .strip_prefix("Bearer ")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            api_error(
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Missing Bearer token",
            )
        })?;
    let rec = store.tokens.get(token).ok_or_else(|| {
        api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Invalid or expired token",
        )
    })?;
    let user = store
        .users
        .get(&rec.user_id)
        .ok_or_else(|| api_error(StatusCode::UNAUTHORIZED, "unauthorized", "User not found"))?;
    if user.status == "deleted" {
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Account has been deleted",
        ));
    }
    Ok((rec.user_id.clone(), rec.role.clone()))
}

fn record_audit(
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

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": "civic1-api",
        "pilot_geography": "Bhubaneswar, Odisha",
        "government_affiliation": false
    }))
}

#[derive(Deserialize)]
struct OtpRequestBody {
    identifier: String,
    #[serde(default = "default_channel")]
    channel: String,
}

fn default_channel() -> String {
    "phone_otp".to_string()
}

fn should_echo_dev_otp() -> bool {
    matches!(
        std::env::var("CIVIC1_ENV").as_deref(),
        Ok("development") | Ok("test")
    )
}

async fn otp_request(
    State(state): State<AppState>,
    Json(body): Json<OtpRequestBody>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    if body.channel.eq_ignore_ascii_case("aadhaar") {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Aadhaar is never required or accepted for Civic1 citizen registration.",
        ));
    }
    let rand_val: u32 = OsRng.gen_range(100_000..1_000_000);
    let code = format!("{rand_val:06}");
    let mut store = state.inner.write().expect("lock poisoned");
    store.otps.insert(
        body.identifier.clone(),
        OtpRecord {
            code: code.clone(),
            attempts: 0,
            issued_at: Utc::now(),
        },
    );

    let mut payload = json!({
        "identifier": body.identifier,
        "channel": body.channel,
        "expires_in_seconds": OTP_TTL_SECONDS
    });
    if should_echo_dev_otp() {
        payload["dev_test_otp"] = json!(code);
    }
    Ok((StatusCode::ACCEPTED, Json(payload)))
}

#[derive(Deserialize)]
struct OtpVerifyBody {
    identifier: String,
    code: String,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    language: Option<String>,
}

async fn otp_verify(
    State(state): State<AppState>,
    Json(body): Json<OtpVerifyBody>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let is_expired = match store.otps.get(&body.identifier) {
        Some(rec) => {
            Utc::now().signed_duration_since(rec.issued_at) >= Duration::seconds(OTP_TTL_SECONDS)
        }
        None => {
            return Err(api_error(
                StatusCode::UNAUTHORIZED,
                "invalid_otp",
                "Invalid or expired OTP code.",
            ));
        }
    };
    if is_expired {
        store.otps.remove(&body.identifier);
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_otp",
            "Invalid or expired OTP code.",
        ));
    }
    let rec = store.otps.get_mut(&body.identifier).ok_or_else(|| {
        api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_otp",
            "Invalid or expired OTP code.",
        )
    })?;
    if rec.attempts >= MAX_OTP_ATTEMPTS {
        return Err(api_error(
            StatusCode::TOO_MANY_REQUESTS,
            "otp_locked",
            "Too many failed OTP attempts; request a new OTP.",
        ));
    }
    if rec.code != body.code {
        rec.attempts += 1;
        if rec.attempts >= MAX_OTP_ATTEMPTS {
            return Err(api_error(
                StatusCode::TOO_MANY_REQUESTS,
                "otp_locked",
                "Too many failed OTP attempts; request a new OTP.",
            ));
        }
        return Err(api_error(
            StatusCode::UNAUTHORIZED,
            "invalid_otp",
            "Invalid or expired OTP code.",
        ));
    }
    store.otps.remove(&body.identifier);

    let user = if let Some(uid) = store.identifier_to_user.get(&body.identifier).cloned() {
        store.users.get(&uid).cloned().unwrap()
    } else {
        let uid = Uuid::new_v4().to_string();
        let rec = UserRecord {
            id: uid.clone(),
            display_name: body.display_name.unwrap_or_else(|| "Citizen".to_string()),
            preferred_language: body.language.unwrap_or_else(|| "en".to_string()),
            role: "citizen".to_string(),
            status: "active".to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        store
            .identifier_to_user
            .insert(body.identifier, uid.clone());
        store.users.insert(uid, rec.clone());
        rec
    };

    let token = format!("civic1_{}", Uuid::new_v4());
    store.tokens.insert(
        token.clone(),
        TokenRecord {
            user_id: user.id.clone(),
            role: user.role.clone(),
        },
    );

    Ok(Json(json!({
        "user": user,
        "access_token": token,
        "token_type": "Bearer"
    })))
}

async fn get_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let store = state.inner.read().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let user = store.users.get(&uid).unwrap();
    Ok(Json(json!({ "profile": user })))
}

#[derive(Deserialize)]
struct ProfilePatchBody {
    display_name: Option<String>,
    preferred_language: Option<String>,
}

async fn patch_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ProfilePatchBody>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let updated = {
        let user = store.users.get_mut(&uid).unwrap();
        if let Some(name) = body.display_name {
            user.display_name = name;
        }
        if let Some(lang) = body.preferred_language {
            user.preferred_language = lang;
        }
        user.clone()
    };
    Ok(Json(json!({ "profile": updated })))
}

async fn export_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let store = state.inner.read().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let user = store.users.get(&uid).cloned();
    let grievances: Vec<&GrievanceRecord> = store
        .grievances
        .values()
        .filter(|g| g.reporter_user_id == uid)
        .collect();
    Ok(Json(json!({
        "user": user,
        "grievances": grievances,
        "exported_at": Utc::now().to_rfc3339()
    })))
}

async fn delete_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, role) = extract_auth(&headers, &store)?;
    if let Some(user) = store.users.get_mut(&uid) {
        user.display_name = "Deleted User".to_string();
        user.status = "deleted".to_string();
    }
    for g in store.grievances.values_mut() {
        if g.reporter_user_id == uid {
            g.original_description = "[REDACTED_DELETED_USER]".to_string();
            g.public_redacted_description = "[REDACTED_DELETED_USER]".to_string();
            g.latitude = approx_public_coord(g.latitude);
            g.longitude = approx_public_coord(g.longitude);
        }
    }
    store.tokens.retain(|_, t| t.user_id != uid);
    record_audit(
        &mut store,
        Some(&uid),
        &role,
        "dpdp_account_deleted",
        "user",
        &uid,
    );
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({
            "user_id": uid,
            "status": "deleted",
            "pii_scrubbed": true
        })),
    ))
}

async fn list_categories(State(state): State<AppState>) -> Json<Value> {
    let store = state.inner.read().expect("lock poisoned");
    Json(json!({
        "categories": store.categories_raw.get("categories").cloned().unwrap_or_else(|| json!([]))
    }))
}

async fn list_authorities(State(state): State<AppState>) -> Json<Value> {
    let store = state.inner.read().expect("lock poisoned");
    Json(json!({
        "authorities": store.authorities_raw.get("authorities").cloned().unwrap_or_else(|| json!([]))
    }))
}

#[derive(Deserialize)]
struct ClassifyBody {
    #[serde(default)]
    description: String,
}

async fn classify_handler(
    State(state): State<AppState>,
    Json(body): Json<ClassifyBody>,
) -> Json<Value> {
    let store = state.inner.read().expect("lock poisoned");
    let res = classify_grievance(&body.description, &store.categories);
    Json(serde_json::to_value(res).unwrap_or_else(|_| json!({})))
}

#[derive(Deserialize)]
struct JurisdictionBody {
    latitude: f64,
    longitude: f64,
    category_id: String,
    #[serde(default = "default_subcat")]
    subcategory_id: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    address_hint: String,
}

fn default_subcat() -> String {
    "general_other".to_string()
}

async fn resolve_jurisdiction_handler(
    State(state): State<AppState>,
    Json(body): Json<JurisdictionBody>,
) -> Json<Value> {
    let store = state.inner.read().expect("lock poisoned");
    let res = resolve_jurisdiction(
        body.latitude,
        body.longitude,
        &body.category_id,
        &body.subcategory_id,
        &body.description,
        &body.address_hint,
        &store.zones,
    );
    let primary = store.authorities.get(&res.primary_authority_id);
    let candidates: Vec<&AuthorityRecord> = res
        .candidate_authority_ids
        .iter()
        .filter_map(|id| store.authorities.get(id))
        .collect();
    Json(json!({
        "primary_authority": primary,
        "candidate_authorities": candidates,
        "jurisdiction_confidence": res.jurisdiction_confidence,
        "in_pilot_coverage": res.in_pilot_coverage,
        "uncertainty_disclosure": res.uncertainty_disclosure,
        "requires_clarification": res.requires_clarification
    }))
}

#[derive(Deserialize)]
struct CreateGrievanceBody {
    title: String,
    description: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    visibility: Option<String>,
    #[serde(default)]
    address_hint: String,
}

async fn create_grievance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateGrievanceBody>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, role) = extract_auth(&headers, &store)?;

    if let Some(idem) = headers.get("idempotency-key").and_then(|v| v.to_str().ok()) {
        if let Some(existing_id) = store.idempotency_create.get(idem) {
            if let Some(existing) = store.grievances.get(existing_id) {
                return Ok((
                    StatusCode::CREATED,
                    Json(serde_json::to_value(existing).unwrap()),
                ));
            }
        }
    }

    let cls = classify_grievance(&body.description, &store.categories);
    let jur = resolve_jurisdiction(
        body.latitude,
        body.longitude,
        &cls.category_id,
        &cls.subcategory_id,
        &body.description,
        &body.address_hint,
        &store.zones,
    );

    let visibility = match body.visibility.as_deref() {
        Some("public") => Visibility::Public,
        Some("private") => Visibility::Private,
        _ if cls.default_visibility == "public" => Visibility::Public,
        _ => Visibility::Private,
    };

    let id = Uuid::new_v4().to_string();
    let civic1_code = format!("CIV1-{}", id[..8].to_uppercase());
    let (pub_lat, pub_lon) = if visibility == Visibility::Public {
        (
            Some(approx_public_coord(body.latitude)),
            Some(approx_public_coord(body.longitude)),
        )
    } else {
        (None, None)
    };

    let rec = GrievanceRecord {
        id: id.clone(),
        civic1_code,
        reporter_user_id: uid.clone(),
        category_id: cls.category_id,
        subcategory_id: cls.subcategory_id,
        title: body.title,
        original_description: body.description,
        public_redacted_description: cls.public_redacted_preview,
        visibility,
        internal_status: GrievanceStatus::AwaitingCitizenConfirmation,
        official_status: None,
        official_reference: None,
        assigned_authority_id: jur.primary_authority_id,
        latitude: body.latitude,
        longitude: body.longitude,
        public_latitude: pub_lat,
        public_longitude: pub_lon,
        emergency_detected: cls.emergency.is_emergency,
        created_at: Utc::now().to_rfc3339(),
    };

    if let Some(idem) = headers.get("idempotency-key").and_then(|v| v.to_str().ok()) {
        store
            .idempotency_create
            .insert(idem.to_string(), id.clone());
    }
    store.grievances.insert(id.clone(), rec.clone());
    record_audit(
        &mut store,
        Some(&uid),
        &role,
        "grievance_created",
        "grievance",
        &id,
    );

    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(rec).unwrap()),
    ))
}

async fn list_my_grievances(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let store = state.inner.read().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let list: Vec<&GrievanceRecord> = store
        .grievances
        .values()
        .filter(|g| g.reporter_user_id == uid)
        .collect();
    Ok(Json(json!({ "grievances": list })))
}

async fn get_grievance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let store = state.inner.read().expect("lock poisoned");
    let (uid, role) = extract_auth(&headers, &store)?;
    let g = store
        .grievances
        .get(&id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    let is_admin = matches!(
        role.as_str(),
        "moderator" | "registry_admin" | "super_admin"
    );
    if g.visibility == Visibility::Private && g.reporter_user_id != uid && !is_admin {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Private grievance access denied.",
        ));
    }
    Ok(Json(serde_json::to_value(g).unwrap()))
}

#[derive(Deserialize)]
struct ConfirmSubmitBody {
    #[serde(default)]
    idempotency_key: Option<String>,
}

async fn confirm_submit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<ConfirmSubmitBody>>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, role) = extract_auth(&headers, &store)?;
    let g = store
        .grievances
        .get(&id)
        .cloned()
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.reporter_user_id != uid {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Only the reporting citizen may confirm submission.",
        ));
    }

    validate_transition(g.internal_status, GrievanceStatus::Queued, None)
        .map_err(|e| api_error(StatusCode::CONFLICT, "illegal_transition", &e.to_string()))?;

    let idem = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .or_else(|| body.and_then(|b| b.0.idempotency_key))
        .unwrap_or_else(|| format!("auto-{id}"));

    let auth = store
        .authorities
        .get(&g.assigned_authority_id)
        .cloned()
        .ok_or_else(|| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "missing_authority",
                "Authority missing",
            )
        })?;

    let mut seen = store.seen_submit_keys.clone();
    let res = prepare_and_submit(&auth, &idem, true, &mut seen).map_err(|e| match e {
        AdapterError::CitizenConfirmationRequired => api_error(
            StatusCode::FORBIDDEN,
            "confirmation_required",
            "Citizen confirmation required",
        ),
        AdapterError::DuplicateSubmission(k) => api_error(
            StatusCode::CONFLICT,
            "duplicate_submission",
            &format!("Duplicate submission for {k}"),
        ),
    })?;
    store.seen_submit_keys = seen;

    let new_status = if res.submission_status == "delivered_unacknowledged" {
        GrievanceStatus::DeliveredButUnacknowledged
    } else {
        GrievanceStatus::SubmissionAttempted
    };
    if let Some(rec) = store.grievances.get_mut(&id) {
        rec.internal_status = new_status;
    }
    record_audit(
        &mut store,
        Some(&uid),
        &role,
        "grievance_confirmed_submit",
        "grievance",
        &id,
    );
    Ok(Json(serde_json::to_value(res).unwrap()))
}

#[derive(Deserialize)]
struct OfficialRefBody {
    official_reference: String,
}

async fn record_official_ref(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<OfficialRefBody>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let g = store
        .grievances
        .get(&id)
        .cloned()
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.reporter_user_id != uid {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Only reporting citizen can attach reference",
        ));
    }
    let trimmed = body.official_reference.trim().to_string();
    validate_transition(
        g.internal_status,
        GrievanceStatus::OfficiallyAcknowledged,
        Some(&trimmed),
    )
    .map_err(|e| {
        api_error(
            StatusCode::BAD_REQUEST,
            "invalid_transition",
            &e.to_string(),
        )
    })?;

    if let Some(rec) = store.grievances.get_mut(&id) {
        rec.internal_status = GrievanceStatus::OfficiallyAcknowledged;
        rec.official_status = Some("officially_acknowledged".to_string());
        rec.official_reference = Some(trimmed.clone());
    }
    store.notifications.push(NotificationRecord {
        id: Uuid::new_v4().to_string(),
        user_id: uid,
        event_type: "official_acknowledgement".to_string(),
        lockscreen_safe_title: "Civic1 Grievance Update".to_string(),
        detail_body: format!("Official reference {trimmed} linked."),
        read_flag: false,
        created_at: Utc::now().to_rfc3339(),
    });

    Ok(Json(json!({
        "grievance_id": id,
        "internal_status": "officially_acknowledged",
        "official_reference": trimmed
    })))
}

#[derive(Deserialize)]
struct EscalateBody {
    #[serde(default = "default_reason")]
    reason: String,
}

fn default_reason() -> String {
    "No timely response".to_string()
}

async fn escalate_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<EscalateBody>>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let g = store
        .grievances
        .get(&id)
        .cloned()
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.reporter_user_id != uid {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Only reporting citizen can escalate",
        ));
    }
    validate_transition(
        g.internal_status,
        GrievanceStatus::EscalationRequested,
        None,
    )
    .map_err(|e| {
        api_error(
            StatusCode::BAD_REQUEST,
            "invalid_transition",
            &e.to_string(),
        )
    })?;

    if let Some(rec) = store.grievances.get_mut(&id) {
        rec.internal_status = GrievanceStatus::EscalationRequested;
    }
    let reason = body.map(|b| b.0.reason).unwrap_or_else(default_reason);
    Ok(Json(json!({
        "grievance_id": id,
        "internal_status": "escalation_requested",
        "reason": reason
    })))
}

#[derive(Deserialize)]
struct VerifyResolutionBody {
    confirmed_resolved: bool,
}

async fn verify_resolution_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<VerifyResolutionBody>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let g = store
        .grievances
        .get(&id)
        .cloned()
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.reporter_user_id != uid {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Only reporting citizen can verify resolution",
        ));
    }
    let target = if body.confirmed_resolved {
        GrievanceStatus::Resolved
    } else {
        GrievanceStatus::Disputed
    };
    validate_transition(g.internal_status, target, None).map_err(|e| {
        api_error(
            StatusCode::BAD_REQUEST,
            "invalid_transition",
            &e.to_string(),
        )
    })?;
    if let Some(rec) = store.grievances.get_mut(&id) {
        rec.internal_status = target;
    }
    Ok(Json(json!({
        "grievance_id": id,
        "internal_status": target
    })))
}

#[derive(Deserialize)]
struct PublicIssuesQuery {
    category_id: Option<String>,
}

async fn list_public_issues(
    State(state): State<AppState>,
    Query(q): Query<PublicIssuesQuery>,
) -> Json<Value> {
    let store = state.inner.read().expect("lock poisoned");
    let issues: Vec<Value> = store
        .grievances
        .values()
        .filter(|g| g.visibility == Visibility::Public)
        .filter(|g| {
            q.category_id
                .as_ref()
                .map(|c| c == &g.category_id)
                .unwrap_or(true)
        })
        .map(|g| {
            json!({
                "id": g.id,
                "civic1_code": g.civic1_code,
                "category_id": g.category_id,
                "subcategory_id": g.subcategory_id,
                "title": g.title,
                "description": g.public_redacted_description,
                "internal_status": g.internal_status,
                "latitude": g.public_latitude.unwrap_or_else(|| approx_public_coord(g.latitude)),
                "longitude": g.public_longitude.unwrap_or_else(|| approx_public_coord(g.longitude)),
                "created_at": g.created_at
            })
        })
        .collect();
    Json(json!({ "issues": issues }))
}

#[derive(Deserialize)]
struct MapQuery {
    #[serde(default = "default_min_lat")]
    min_lat: f64,
    #[serde(default = "default_max_lat")]
    max_lat: f64,
    #[serde(default = "default_min_lon")]
    min_lon: f64,
    #[serde(default = "default_max_lon")]
    max_lon: f64,
}

fn default_min_lat() -> f64 {
    20.15
}
fn default_max_lat() -> f64 {
    20.42
}
fn default_min_lon() -> f64 {
    85.70
}
fn default_max_lon() -> f64 {
    85.95
}

async fn public_map(State(state): State<AppState>, Query(q): Query<MapQuery>) -> Json<Value> {
    let store = state.inner.read().expect("lock poisoned");
    let mut buckets: HashMap<(i64, i64), Vec<Value>> = HashMap::new();
    for g in store
        .grievances
        .values()
        .filter(|g| g.visibility == Visibility::Public)
    {
        let lat = g
            .public_latitude
            .unwrap_or_else(|| approx_public_coord(g.latitude));
        let lon = g
            .public_longitude
            .unwrap_or_else(|| approx_public_coord(g.longitude));
        if (q.min_lat..=q.max_lat).contains(&lat) && (q.min_lon..=q.max_lon).contains(&lon) {
            let key = ((lat * 100.0).round() as i64, (lon * 100.0).round() as i64);
            buckets.entry(key).or_default().push(json!({
                "id": g.id,
                "civic1_code": g.civic1_code,
                "category_id": g.category_id,
                "latitude": lat,
                "longitude": lon
            }));
        }
    }
    let clusters: Vec<Value> = buckets
        .into_iter()
        .map(|((lat_k, lon_k), items)| {
            json!({
                "latitude": (lat_k as f64) / 100.0,
                "longitude": (lon_k as f64) / 100.0,
                "count": items.len(),
                "issues": items
            })
        })
        .collect();
    Json(json!({ "clusters": clusters }))
}

#[derive(Deserialize)]
struct ConfirmIssueBody {
    #[serde(default = "default_confirm_type")]
    confirmation_type: String,
}

fn default_confirm_type() -> String {
    "still_exists".to_string()
}

async fn confirm_public_issue(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<ConfirmIssueBody>>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let g = store
        .grievances
        .get(&id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Issue not found"))?;
    if g.visibility != Visibility::Public {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Cannot confirm private grievance",
        ));
    }
    let ctype = body
        .map(|b| b.0.confirmation_type)
        .unwrap_or_else(default_confirm_type);
    store.confirmations.insert((id.clone(), uid, ctype.clone()));
    let count = store
        .confirmations
        .iter()
        .filter(|(gid, _, _)| gid == &id)
        .count();
    Ok(Json(json!({
        "grievance_id": id,
        "confirmation_type": ctype,
        "confirmations_count": count
    })))
}

#[derive(Deserialize)]
struct CommentBody {
    body: String,
}

async fn add_public_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<CommentBody>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let g = store
        .grievances
        .get(&id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Issue not found"))?;
    if g.visibility != Visibility::Public {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Cannot comment on private grievance",
        ));
    }

    let lower = body.body.to_lowercase();
    let flagged = ["kill", "bomb", "doxx", "threaten", "harass"]
        .iter()
        .any(|t| lower.contains(t));
    let mod_status = if flagged {
        "held_for_moderation"
    } else {
        "published"
    };
    let cid = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    store.comments.push(CommentRecord {
        id: cid.clone(),
        grievance_id: id,
        author_user_id: uid,
        body: body.body,
        moderation_status: mod_status.to_string(),
        created_at: now.clone(),
    });
    if flagged {
        store.moderation_cases.push(ModerationCase {
            id: Uuid::new_v4().to_string(),
            target_type: "comment".to_string(),
            target_id: cid.clone(),
            reason_code: "abusive_language".to_string(),
            status: "open".to_string(),
            created_at: now,
        });
    }
    Ok((
        StatusCode::CREATED,
        Json(json!({ "comment_id": cid, "moderation_status": mod_status })),
    ))
}

async fn list_notifications(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let store = state.inner.read().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let items: Vec<&NotificationRecord> = store
        .notifications
        .iter()
        .filter(|n| n.user_id == uid)
        .collect();
    Ok(Json(json!({ "notifications": items })))
}

fn require_admin(role: &str) -> Result<(), (StatusCode, Json<Value>)> {
    if matches!(role, "moderator" | "registry_admin" | "super_admin") {
        Ok(())
    } else {
        Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Administrative role required.",
        ))
    }
}

async fn list_moderation_cases(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let store = state.inner.read().expect("lock poisoned");
    let (_, role) = extract_auth(&headers, &store)?;
    require_admin(&role)?;
    Ok(Json(json!({ "cases": store.moderation_cases })))
}

async fn list_audit_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let store = state.inner.read().expect("lock poisoned");
    let (_, role) = extract_auth(&headers, &store)?;
    require_admin(&role)?;
    Ok(Json(json!({
        "audit_logs": store.audit_logs,
        "audit_events": store.audit_logs
    })))
}

fn decode_base64(input: &str) -> Result<Vec<u8>, &'static str> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.is_empty() || !clean.len().is_multiple_of(4) {
        return Err("Invalid base64 length");
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.as_chunks::<4>().0 {
        let mut vals = [0u8; 4];
        let mut pad = 0usize;
        for (i, &b) in chunk.iter().enumerate() {
            if b == b'=' {
                if i < 2 {
                    return Err("Invalid base64 padding");
                }
                pad += 1;
                vals[i] = 0;
            } else {
                vals[i] = match b {
                    b'A'..=b'Z' => b - b'A',
                    b'a'..=b'z' => b - b'a' + 26,
                    b'0'..=b'9' => b - b'0' + 52,
                    b'+' => 62,
                    b'/' => 63,
                    _ => return Err("Invalid base64 character"),
                };
            }
        }
        out.push((vals[0] << 2) | (vals[1] >> 4));
        if pad < 2 {
            out.push((vals[1] << 4) | (vals[2] >> 2));
        }
        if pad == 0 {
            out.push((vals[2] << 6) | vals[3]);
        }
    }
    Ok(out)
}

fn valid_magic_bytes(mime_type: &str, bytes: &[u8]) -> bool {
    match mime_type {
        "image/jpeg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/png" => bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]),
        "image/webp" => bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "application/pdf" => bytes.starts_with(b"%PDF-"),
        "audio/wav" => bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
        "audio/mpeg" => {
            bytes.starts_with(b"ID3")
                || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0)
        }
        _ => false,
    }
}

#[derive(Deserialize)]
struct UploadEvidenceBody {
    filename: String,
    mime_type: String,
    content_base64: String,
}

async fn upload_evidence(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UploadEvidenceBody>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let mut store = state.inner.write().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let g = store
        .grievances
        .get(&id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.reporter_user_id != uid {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Only the reporting citizen may upload evidence.",
        ));
    }

    let lower_name = body.filename.to_lowercase();
    if [".exe", ".sh", ".bat", ".js", ".php", ".apk"]
        .iter()
        .any(|ext| lower_name.ends_with(ext))
    {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_evidence",
            "Executable or script uploads are prohibited.",
        ));
    }

    let raw = decode_base64(&body.content_base64)
        .map_err(|msg| api_error(StatusCode::BAD_REQUEST, "invalid_evidence", msg))?;
    if raw.is_empty() || raw.len() > 10 * 1024 * 1024 {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_evidence",
            "Evidence file is empty or exceeds 10 MB limit.",
        ));
    }
    if !valid_magic_bytes(&body.mime_type, &raw) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_evidence",
            "File magic bytes do not match declared MIME type.",
        ));
    }

    let eid = Uuid::new_v4().to_string();
    let rec = EvidenceRecord {
        id: eid.clone(),
        grievance_id: id,
        uploader_user_id: uid,
        filename: body.filename,
        mime_type: body.mime_type,
        size_bytes: raw.len(),
        created_at: Utc::now().to_rfc3339(),
    };
    store.evidence_records.push(rec.clone());
    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(rec).unwrap()),
    ))
}

async fn admin_metrics(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let store = state.inner.read().expect("lock poisoned");
    let (_, role) = extract_auth(&headers, &store)?;
    require_admin(&role)?;
    let total = store.grievances.len();
    let pub_count = store
        .grievances
        .values()
        .filter(|g| g.visibility == Visibility::Public)
        .count();
    let open_mod = store
        .moderation_cases
        .iter()
        .filter(|c| c.status == "open")
        .count();
    Ok(Json(json!({
        "total_grievances": total,
        "public_issues": pub_count,
        "private_grievances": total - pub_count,
        "open_moderation_cases": open_mod
    })))
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/v1/health", get(health))
        .route("/v1/auth/otp/request", post(otp_request))
        .route("/v1/auth/otp/verify", post(otp_verify))
        .route("/v1/profile", get(get_profile).patch(patch_profile))
        .route("/v1/profile/export", post(export_profile))
        .route("/v1/profile/delete", post(delete_profile))
        .route("/v1/categories", get(list_categories))
        .route("/v1/authorities", get(list_authorities))
        .route("/v1/classify", post(classify_handler))
        .route(
            "/v1/jurisdictions/resolve",
            post(resolve_jurisdiction_handler),
        )
        .route(
            "/v1/grievances",
            post(create_grievance).get(list_my_grievances),
        )
        .route("/v1/grievances/:id", get(get_grievance))
        .route("/v1/grievances/:id/confirm-submit", post(confirm_submit))
        .route(
            "/v1/grievances/:id/official-reference",
            post(record_official_ref),
        )
        .route("/v1/grievances/:id/escalate", post(escalate_handler))
        .route(
            "/v1/grievances/:id/verify-resolution",
            post(verify_resolution_handler),
        )
        .route("/v1/grievances/:id/evidence", post(upload_evidence))
        .route("/v1/public/issues", get(list_public_issues))
        .route("/v1/public/map", get(public_map))
        .route("/v1/public/issues/:id/confirm", post(confirm_public_issue))
        .route("/v1/public/issues/:id/comments", post(add_public_comment))
        .route("/v1/notifications", get(list_notifications))
        .route("/v1/moderation/cases", get(list_moderation_cases))
        .route("/v1/admin/audit-logs", get(list_audit_logs))
        .route("/v1/admin/metrics", get(admin_metrics))
        .with_state(state)
}

#[tokio::main]
async fn main() {
    let state = AppState::try_new().unwrap_or_else(|err| {
        eprintln!("Fatal startup error: {err}");
        std::process::exit(1);
    });
    let app = build_router(state);
    let addr = SocketAddr::from(([0, 0, 0, 0], 8080));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("bind failed");
    axum::serve(listener, app).await.expect("server error");
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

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
        let state = AppState::try_new().expect("datasets must load in test");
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
        let state = AppState::try_new().expect("datasets must load in test");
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

        // Backdate issued_at past the 300s TTL
        {
            let mut store = state.inner.write().unwrap();
            let rec = store.otps.get_mut("9222222222").unwrap();
            rec.issued_at = Utc::now() - Duration::seconds(OTP_TTL_SECONDS + 1);
        }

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

    #[test]
    fn missing_dataset_returns_startup_error() {
        let missing = PathBuf::from("nonexistent_civic1_dataset_root_for_test");
        let err = AppState::try_new_in(&[missing])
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
        let parse_err = AppState::try_new_in(std::slice::from_ref(&tmp_dir))
            .err()
            .expect("invalid JSON dataset must fail startup");
        assert!(
            parse_err.contains("parse authorities dataset"),
            "unexpected error: {parse_err}"
        );
        let _ = fs::remove_dir_all(&tmp_dir);
    }
}
