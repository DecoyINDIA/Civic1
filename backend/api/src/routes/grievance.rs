use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::Utc;
use civic1_domain::{
    approx_public_coord, classify_grievance, resolve_jurisdiction, validate_transition,
    GrievanceStatus, Visibility,
};
use civic1_integrations::{prepare_and_submit, AdapterError};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::{extract_auth, is_admin_role},
    error::{api_error, ApiResult},
    state::{record_audit, AppState, GrievanceRecord, NotificationRecord},
};

#[derive(Deserialize)]
pub struct CreateGrievanceBody {
    title: String,
    description: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    visibility: Option<String>,
    #[serde(default)]
    address_hint: String,
}

pub async fn create_grievance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateGrievanceBody>,
) -> ApiResult<(StatusCode, Json<Value>)> {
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

pub async fn list_my_grievances(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let store = state.inner.read().expect("lock poisoned");
    let (uid, _) = extract_auth(&headers, &store)?;
    let list: Vec<&GrievanceRecord> = store
        .grievances
        .values()
        .filter(|g| g.reporter_user_id == uid)
        .collect();
    Ok(Json(json!({ "grievances": list })))
}

pub async fn get_grievance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let store = state.inner.read().expect("lock poisoned");
    let (uid, role) = extract_auth(&headers, &store)?;
    let g = store
        .grievances
        .get(&id)
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.visibility == Visibility::Private && g.reporter_user_id != uid && !is_admin_role(&role) {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Private grievance access denied.",
        ));
    }
    Ok(Json(serde_json::to_value(g).unwrap()))
}

#[derive(Deserialize)]
pub struct ConfirmSubmitBody {
    #[serde(default)]
    idempotency_key: Option<String>,
}

pub async fn confirm_submit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<ConfirmSubmitBody>>,
) -> ApiResult<Json<Value>> {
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
pub struct OfficialRefBody {
    official_reference: String,
}

pub async fn record_official_ref(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<OfficialRefBody>,
) -> ApiResult<Json<Value>> {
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
pub struct EscalateBody {
    #[serde(default = "default_reason")]
    reason: String,
}

fn default_reason() -> String {
    "No timely response".to_string()
}

pub async fn escalate_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<EscalateBody>>,
) -> ApiResult<Json<Value>> {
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
pub struct VerifyResolutionBody {
    confirmed_resolved: bool,
}

pub async fn verify_resolution_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<VerifyResolutionBody>,
) -> ApiResult<Json<Value>> {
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
