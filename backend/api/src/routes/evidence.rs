use axum::{
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    auth::extract_auth,
    error::{api_error, repo_err_to_api, ApiResult},
    evidence::{decode_base64, valid_magic_bytes},
    repo::NewEvidence,
    state::AppState,
};

#[derive(Deserialize)]
pub struct UploadEvidenceBody {
    filename: String,
    mime_type: String,
    content_base64: String,
}

fn media_type_for_mime(mime_type: &str) -> &'static str {
    if mime_type.starts_with("image/") {
        "image"
    } else if mime_type.starts_with("audio/") {
        "audio"
    } else if mime_type.starts_with("video/") {
        "video"
    } else {
        "document"
    }
}

pub async fn upload_evidence(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UploadEvidenceBody>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let (uid, _) = extract_auth(&headers, &state).await?;
    let gid = Uuid::parse_str(&id)
        .map_err(|_| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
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

    let mut hasher = Sha256::new();
    hasher.update(&raw);
    let sha256_hash = hex::encode(hasher.finalize());

    let eid = Uuid::new_v4();
    let rec = state
        .repo
        .add_evidence(NewEvidence {
            id: eid,
            grievance_id: gid,
            uploader_user_id: uid,
            media_type: media_type_for_mime(&body.mime_type).to_string(),
            filename: body.filename,
            mime_type: body.mime_type.clone(),
            size_bytes: raw.len(),
            sha256_hash,
            private_object_key: format!("evidence/{gid}/{eid}"),
        })
        .await
        .map_err(repo_err_to_api)?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(rec).unwrap()),
    ))
}
