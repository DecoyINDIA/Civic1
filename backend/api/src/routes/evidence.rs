use axum::{
    body::{to_bytes, Body},
    extract::{FromRequest, Multipart, Path, Request, State},
    http::{
        header::{CONTENT_DISPOSITION, CONTENT_TYPE},
        HeaderMap, StatusCode,
    },
    response::IntoResponse,
    Json,
};
use civic1_domain::Visibility;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    auth::{extract_auth, is_admin_role},
    error::{api_error, repo_err_to_api, ApiError, ApiResult},
    evidence::{decode_base64, max_evidence_bytes, strip_image_metadata, valid_magic_bytes},
    repo::NewEvidence,
    scanner::ScanVerdict,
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

struct ParsedUpload {
    filename: String,
    mime_type: String,
    bytes: Vec<u8>,
}

async fn extract_multipart_upload(
    req: Request,
    state: &AppState,
    max_bytes: usize,
) -> ApiResult<ParsedUpload> {
    let mut multipart = Multipart::from_request(req, state).await.map_err(|_| {
        api_error(
            StatusCode::BAD_REQUEST,
            "invalid_multipart",
            "Invalid multipart/form-data payload.",
        )
    })?;

    let mut filename: Option<String> = None;
    let mut mime_type: Option<String> = None;
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(mut field) = multipart.next_field().await.map_err(|err| {
        if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
            api_error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                &format!("Evidence upload exceeds {} byte limit.", max_bytes),
            )
        } else {
            api_error(
                StatusCode::BAD_REQUEST,
                "invalid_multipart",
                "Malformed multipart field.",
            )
        }
    })? {
        let name = field.name().unwrap_or("").to_string();
        if name == "mime_type" {
            if let Ok(val) = field.text().await {
                let trimmed = val.trim().to_string();
                if !trimmed.is_empty() {
                    mime_type = Some(trimmed);
                }
            }
            continue;
        }
        if name == "filename" {
            if let Ok(val) = field.text().await {
                let trimmed = val.trim().to_string();
                if !trimmed.is_empty() {
                    filename = Some(trimmed);
                }
            }
            continue;
        }
        if name == "file" || field.file_name().is_some() {
            if filename.is_none() {
                filename = field.file_name().map(str::to_string);
            }
            if mime_type.is_none() {
                mime_type = field.content_type().map(str::to_string);
            }
            let mut buf = Vec::new();
            while let Some(chunk) = field.chunk().await.map_err(|_| {
                api_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_multipart",
                    "Failed reading multipart chunk.",
                )
            })? {
                if buf.len().saturating_add(chunk.len()) > max_bytes {
                    return Err(api_error(
                        StatusCode::PAYLOAD_TOO_LARGE,
                        "payload_too_large",
                        &format!("Evidence upload exceeds {} byte limit.", max_bytes),
                    ));
                }
                buf.extend_from_slice(&chunk);
            }
            file_bytes = Some(buf);
        }
    }

    let bytes = file_bytes.ok_or_else(|| {
        api_error(
            StatusCode::BAD_REQUEST,
            "invalid_evidence",
            "Multipart request missing 'file' field.",
        )
    })?;
    Ok(ParsedUpload {
        filename: filename.unwrap_or_else(|| "evidence.bin".to_string()),
        mime_type: mime_type.unwrap_or_else(|| "application/octet-stream".to_string()),
        bytes,
    })
}

async fn extract_json_upload(req: Request, max_bytes: usize) -> ApiResult<ParsedUpload> {
    // Allow base64 expansion (~4/3) plus JSON envelope overhead, while enforcing exact decoded cap below.
    let max_envelope = max_bytes.saturating_mul(2).saturating_add(64 * 1024);
    let body_bytes = to_bytes(req.into_body(), max_envelope).await.map_err(|_| {
        api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "payload_too_large",
            &format!("Evidence upload exceeds {} byte limit.", max_bytes),
        )
    })?;
    let body: UploadEvidenceBody = serde_json::from_slice(&body_bytes).map_err(|_| {
        api_error(
            StatusCode::BAD_REQUEST,
            "invalid_json",
            "Invalid JSON upload body.",
        )
    })?;
    let raw = decode_base64(&body.content_base64)
        .map_err(|msg| api_error(StatusCode::BAD_REQUEST, "invalid_evidence", msg))?;
    if raw.len() > max_bytes {
        return Err(api_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "payload_too_large",
            &format!("Evidence upload exceeds {} byte limit.", max_bytes),
        ));
    }
    Ok(ParsedUpload {
        filename: body.filename,
        mime_type: body.mime_type,
        bytes: raw,
    })
}

pub async fn upload_evidence(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    req: Request,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let (uid, role) = extract_auth(&headers, &state).await?;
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

    let max_bytes = max_evidence_bytes();
    if let Some(cl) = headers
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<usize>().ok())
    {
        let content_type = headers
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let hard_cap = if content_type.starts_with("multipart/form-data") {
            max_bytes.saturating_add(64 * 1024)
        } else {
            max_bytes.saturating_mul(2).saturating_add(64 * 1024)
        };
        if cl > hard_cap {
            return Err(api_error(
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                &format!("Evidence upload exceeds {} byte limit.", max_bytes),
            ));
        }
    }

    let is_multipart = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.to_ascii_lowercase().starts_with("multipart/form-data"))
        .unwrap_or(false);

    let upload = if is_multipart {
        extract_multipart_upload(req, &state, max_bytes).await?
    } else {
        extract_json_upload(req, max_bytes).await?
    };

    if upload.bytes.is_empty() {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_evidence",
            "Evidence file must not be empty.",
        ));
    }

    let lower_name = upload.filename.to_lowercase();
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

    let eid = Uuid::new_v4();
    let verdict = state
        .malware_scanner
        .scan(&upload.bytes)
        .await
        .map_err(|err| {
            eprintln!("Malware scanner failure: {err}");
            api_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "malware_scanner_unavailable",
                "Malware scanning service is temporarily unavailable.",
            )
        })?;

    if let ScanVerdict::Infected { signature } = verdict {
        let quarantine_key = format!("quarantine/{gid}/{eid}");
        let sha256_hash = hex::encode(Sha256::digest(&upload.bytes));
        let rec = state
            .repo
            .add_evidence(NewEvidence {
                id: eid,
                grievance_id: gid,
                uploader_user_id: uid,
                media_type: media_type_for_mime(&upload.mime_type).to_string(),
                filename: upload.filename,
                mime_type: upload.mime_type,
                size_bytes: upload.bytes.len(),
                sha256_hash,
                private_object_key: quarantine_key,
                exif_stripped: false,
                malware_scan_status: "quarantined".to_string(),
                quarantined_reason: Some(format!("Malware signature detected: {signature}")),
                storage_backend: state.object_store.backend_name().to_string(),
            })
            .await
            .map_err(repo_err_to_api)?;

        let _ = state
            .repo
            .record_audit(
                Some(uid),
                &role,
                "evidence_quarantined",
                "evidence",
                &eid.to_string(),
                json!({ "grievance_id": gid.to_string(), "signature": signature }),
            )
            .await;

        return Ok((
            StatusCode::CREATED,
            Json(serde_json::to_value(rec).unwrap()),
        ));
    }

    if !valid_magic_bytes(&upload.mime_type, &upload.bytes) {
        return Err(api_error(
            StatusCode::BAD_REQUEST,
            "invalid_evidence",
            "File magic bytes do not match declared MIME type.",
        ));
    }

    let (sanitized_bytes, exif_stripped) =
        strip_image_metadata(&upload.mime_type, &upload.bytes)
            .map_err(|msg| api_error(StatusCode::BAD_REQUEST, "invalid_evidence", msg))?;

    let sha256_hash = hex::encode(Sha256::digest(&sanitized_bytes));
    let object_key = format!("evidence/{gid}/{eid}");
    state
        .object_store
        .put_object(&object_key, &upload.mime_type, &sanitized_bytes)
        .await
        .map_err(|err| {
            eprintln!("Evidence object store error: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
                "Failed to store evidence object.",
            )
        })?;

    let rec = state
        .repo
        .add_evidence(NewEvidence {
            id: eid,
            grievance_id: gid,
            uploader_user_id: uid,
            media_type: media_type_for_mime(&upload.mime_type).to_string(),
            filename: upload.filename,
            mime_type: upload.mime_type,
            size_bytes: sanitized_bytes.len(),
            sha256_hash,
            private_object_key: object_key,
            exif_stripped,
            malware_scan_status: "clean".to_string(),
            quarantined_reason: None,
            storage_backend: state.object_store.backend_name().to_string(),
        })
        .await
        .map_err(repo_err_to_api)?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::to_value(rec).unwrap()),
    ))
}

pub async fn fetch_evidence(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, ApiError> {
    let eid = Uuid::parse_str(&id)
        .map_err(|_| api_error(StatusCode::BAD_REQUEST, "invalid_id", "Invalid evidence ID"))?;
    let (ev, object_key) = state
        .repo
        .get_evidence(eid)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Evidence not found"))?;

    if ev.malware_scan_status == "quarantined" {
        return Err(api_error(
            StatusCode::FORBIDDEN,
            "evidence_quarantined",
            "Evidence is quarantined due to malware detection and cannot be downloaded.",
        ));
    }

    let gid = Uuid::parse_str(&ev.grievance_id)
        .map_err(|_| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;
    let g = state
        .repo
        .get_grievance(gid)
        .await
        .map_err(repo_err_to_api)?
        .ok_or_else(|| api_error(StatusCode::NOT_FOUND, "not_found", "Grievance not found"))?;

    if g.visibility != Visibility::Public {
        let (uid, role) = extract_auth(&headers, &state).await?;
        let is_owner = g.reporter_user_id == uid.to_string();
        if !is_owner && !is_admin_role(&role) {
            return Err(api_error(
                StatusCode::FORBIDDEN,
                "forbidden",
                "Only the reporting citizen or an authorized moderator/admin may access non-public evidence.",
            ));
        }
    }

    let stored = state
        .object_store
        .get_object(&object_key)
        .await
        .map_err(|err| {
            eprintln!("Evidence object fetch error: {err}");
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
                "Failed to retrieve evidence object.",
            )
        })?
        .ok_or_else(|| {
            api_error(
                StatusCode::NOT_FOUND,
                "not_found",
                "Evidence object not found",
            )
        })?;

    let safe_filename: String = ev
        .filename
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let disp_name = if safe_filename.is_empty() {
        "evidence".to_string()
    } else {
        safe_filename
    };

    Ok((
        StatusCode::OK,
        [
            (CONTENT_TYPE, stored.content_type),
            (
                CONTENT_DISPOSITION,
                format!("inline; filename=\"{disp_name}\""),
            ),
        ],
        Body::from(stored.bytes),
    ))
}
