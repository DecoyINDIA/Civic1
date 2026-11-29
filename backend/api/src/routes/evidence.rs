use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::{
    auth::extract_auth,
    error::{api_error, ApiResult},
    evidence::{decode_base64, valid_magic_bytes},
    state::{AppState, EvidenceRecord},
};

#[derive(Deserialize)]
pub struct UploadEvidenceBody {
    filename: String,
    mime_type: String,
    content_base64: String,
}

pub async fn upload_evidence(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UploadEvidenceBody>,
) -> ApiResult<(StatusCode, Json<Value>)> {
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
