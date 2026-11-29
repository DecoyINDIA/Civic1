use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use civic1_domain::{
    approx_public_coord, classify_grievance, resolve_jurisdiction, validate_transition,
    GrievanceStatus, Visibility,
};
use civic1_integrations::{prepare_and_submit, AdapterError, CapabilityLevel};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use uuid::Uuid;

use crate::{
    auth::{extract_auth, is_admin_role},
    error::{api_error, repo_err_to_api, ApiResult},
    repo::NewGrievance,
    state::AppState,
};

fn parse_grievance_uuid(id: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(id)
        .map_err(|_| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))
}

fn capability_str(level: CapabilityLevel) -> &'static str {
    match level {
        CapabilityLevel::A => "A",
        CapabilityLevel::B => "B",
        CapabilityLevel::C => "C",
        CapabilityLevel::D => "D",
        CapabilityLevel::E => "E",
    }
}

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
    let (uid, role) = extract_auth(&headers, &state).await?;

    let idem_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    if let Some(ref idem) = idem_key {
        if let Some(existing) = state
            .repo
            .get_grievance_by_idempotency_key(idem)
            .await
            .map_err(repo_err_to_api)?
        {
            return Ok((
                StatusCode::CREATED,
                Json(serde_json::to_value(existing).unwrap()),
            ));
        }
    }

    let cls = classify_grievance(&body.description, &state.refs.categories);
    let jur = resolve_jurisdiction(
        body.latitude,
        body.longitude,
        &cls.category_id,
        &cls.subcategory_id,
        &body.description,
        &body.address_hint,
        &state.refs.zones,
    );

    let visibility = match body.visibility.as_deref() {
        Some("public") => Visibility::Public,
        Some("private") => Visibility::Private,
        _ if cls.default_visibility == "public" => Visibility::Public,
        _ => Visibility::Private,
    };

    let id = Uuid::new_v4();
    let id_str = id.to_string();
    let civic1_code = format!("CIV1-{}", id_str[..8].to_uppercase());
    let (pub_lat, pub_lon) = if visibility == Visibility::Public {
        (
            Some(approx_public_coord(body.latitude)),
            Some(approx_public_coord(body.longitude)),
        )
    } else {
        (None, None)
    };

    let rec = state
        .repo
        .create_grievance(NewGrievance {
            id,
            civic1_code,
            reporter_user_id: uid,
            category_id: cls.category_id,
            subcategory_id: cls.subcategory_id,
            title: body.title,
            original_description: body.description,
            public_redacted_description: cls.public_redacted_preview,
            visibility,
            internal_status: GrievanceStatus::AwaitingCitizenConfirmation,
            assigned_authority_id: jur.primary_authority_id,
            latitude: body.latitude,
            longitude: body.longitude,
            public_latitude: pub_lat,
            public_longitude: pub_lon,
            emergency_detected: cls.emergency.is_emergency,
            idempotency_key: idem_key,
        })
        .await
        .map_err(repo_err_to_api)?;

    state
        .repo
        .record_audit(
            Some(uid),
            &role,
            "grievance_created",
            "grievance",
            &id_str,
            json!({}),
        )
        .await
        .map_err(repo_err_to_api)?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(rec).unwrap()),
    ))
}

pub async fn list_my_grievances(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let (uid, _) = extract_auth(&headers, &state).await?;
    let list = state
        .repo
        .list_grievances_by_reporter(uid)
        .await
        .map_err(repo_err_to_api)?;
    Ok(Json(json!({ "grievances": list })))
}

pub async fn get_grievance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Json<Value>> {
    let (uid, role) = extract_auth(&headers, &state).await?;
    let gid = parse_grievance_uuid(&id)?;
    let g = state
        .repo
        .get_grievance(gid)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.visibility == Visibility::Private
        && g.reporter_user_id != uid.to_string()
        && !is_admin_role(&role)
    {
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
    let (uid, role) = extract_auth(&headers, &state).await?;
    let gid = parse_grievance_uuid(&id)?;
    let g = state
        .repo
        .get_grievance(gid)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.reporter_user_id != uid.to_string() {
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

    let auth = state
        .refs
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

    let mut seen = HashSet::new();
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

    let new_status = if res.submission_status == "delivered_unacknowledged" {
        GrievanceStatus::DeliveredButUnacknowledged
    } else {
        GrievanceStatus::SubmissionAttempted
    };

    state
        .repo
        .record_submission_and_transition(
            gid,
            &g.assigned_authority_id,
            &res.adapter_name,
            capability_str(res.capability_level),
            &idem,
            &res.submission_status,
            new_status,
            uid,
        )
        .await
        .map_err(repo_err_to_api)?;

    state
        .repo
        .record_audit(
            Some(uid),
            &role,
            "grievance_confirmed_submit",
            "grievance",
            &id,
            json!({}),
        )
        .await
        .map_err(repo_err_to_api)?;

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
    let (uid, _) = extract_auth(&headers, &state).await?;
    let gid = parse_grievance_uuid(&id)?;
    let g = state
        .repo
        .get_grievance(gid)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.reporter_user_id != uid.to_string() {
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

    state
        .repo
        .record_official_reference(gid, &g.assigned_authority_id, &trimmed, uid)
        .await
        .map_err(repo_err_to_api)?;

    state
        .repo
        .add_notification(
            uid,
            "official_acknowledgement",
            "Civic1 Grievance Update",
            &format!("Official reference {trimmed} linked."),
        )
        .await
        .map_err(repo_err_to_api)?;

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
    let (uid, _) = extract_auth(&headers, &state).await?;
    let gid = parse_grievance_uuid(&id)?;
    let g = state
        .repo
        .get_grievance(gid)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.reporter_user_id != uid.to_string() {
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

    let reason = body.map(|b| b.0.reason).unwrap_or_else(default_reason);
    state
        .repo
        .create_escalation_request(gid, Some(&g.assigned_authority_id), &reason, uid)
        .await
        .map_err(repo_err_to_api)?;
    state
        .repo
        .update_grievance_status(
            gid,
            GrievanceStatus::EscalationRequested,
            Some(uid),
            "citizen_escalation",
            json!({ "reason": reason }),
        )
        .await
        .map_err(repo_err_to_api)?;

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
    let (uid, _) = extract_auth(&headers, &state).await?;
    let gid = parse_grievance_uuid(&id)?;
    let g = state
        .repo
        .get_grievance(gid)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    if g.reporter_user_id != uid.to_string() {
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

    state
        .repo
        .update_grievance_status(
            gid,
            target,
            Some(uid),
            "citizen_verification",
            json!({ "confirmed_resolved": body.confirmed_resolved }),
        )
        .await
        .map_err(repo_err_to_api)?;

    Ok(Json(json!({
        "grievance_id": id,
        "internal_status": target
    })))
}
