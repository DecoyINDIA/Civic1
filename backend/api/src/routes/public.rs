use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    Json,
};
use civic1_domain::{approx_public_coord, classify_grievance, resolve_jurisdiction, Visibility};
use civic1_integrations::AuthorityRecord;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use uuid::Uuid;

use crate::{
    auth::extract_auth,
    error::{api_error, repo_err_to_api, ApiResult},
    state::AppState,
};

pub async fn list_categories(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "categories": state.refs.categories_raw.get("categories").cloned().unwrap_or_else(|| json!([]))
    }))
}

pub async fn list_authorities(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "authorities": state.refs.authorities_raw.get("authorities").cloned().unwrap_or_else(|| json!([]))
    }))
}

#[derive(Deserialize)]
pub struct ClassifyBody {
    #[serde(default)]
    description: String,
}

pub async fn classify_handler(
    State(state): State<AppState>,
    Json(body): Json<ClassifyBody>,
) -> Json<Value> {
    let res = classify_grievance(&body.description, &state.refs.categories);
    Json(serde_json::to_value(res).unwrap_or_else(|_| json!({})))
}

#[derive(Deserialize)]
pub struct JurisdictionBody {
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

pub async fn resolve_jurisdiction_handler(
    State(state): State<AppState>,
    Json(body): Json<JurisdictionBody>,
) -> Json<Value> {
    let res = resolve_jurisdiction(
        body.latitude,
        body.longitude,
        &body.category_id,
        &body.subcategory_id,
        &body.description,
        &body.address_hint,
        &state.refs.zones,
    );
    let primary = state.refs.authorities.get(&res.primary_authority_id);
    let candidates: Vec<&AuthorityRecord> = res
        .candidate_authority_ids
        .iter()
        .filter_map(|id| state.refs.authorities.get(id))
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
pub struct PublicIssuesQuery {
    category_id: Option<String>,
}

pub async fn list_public_issues(
    State(state): State<AppState>,
    Query(q): Query<PublicIssuesQuery>,
) -> ApiResult<Json<Value>> {
    let grievances = state
        .repo
        .list_public_grievances(q.category_id.as_deref())
        .await
        .map_err(repo_err_to_api)?;
    let issues: Vec<Value> = grievances
        .into_iter()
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
    Ok(Json(json!({ "issues": issues })))
}

#[derive(Deserialize)]
pub struct MapQuery {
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

pub async fn public_map(
    State(state): State<AppState>,
    Query(q): Query<MapQuery>,
) -> ApiResult<Json<Value>> {
    let grievances = state
        .repo
        .list_public_grievances(None)
        .await
        .map_err(repo_err_to_api)?;
    let mut buckets: HashMap<(i64, i64), Vec<Value>> = HashMap::new();
    for g in grievances {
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
    Ok(Json(json!({ "clusters": clusters })))
}

#[derive(Deserialize)]
pub struct ConfirmIssueBody {
    #[serde(default = "default_confirm_type")]
    confirmation_type: String,
}

fn default_confirm_type() -> String {
    "still_exists".to_string()
}

pub async fn confirm_public_issue(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<ConfirmIssueBody>>,
) -> ApiResult<Json<Value>> {
    let (uid, _) = extract_auth(&headers, &state).await?;
    let gid = Uuid::parse_str(&id)
        .map_err(|_| api_error(StatusCode::NOT_FOUND, "not_found", "Issue not found"))?;
    let g = state
        .repo
        .get_grievance(gid)
        .await
        .map_err(repo_err_to_api)?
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
    let count = state
        .repo
        .add_confirmation(gid, uid, &ctype)
        .await
        .map_err(repo_err_to_api)?;
    Ok(Json(json!({
        "grievance_id": id,
        "confirmation_type": ctype,
        "confirmations_count": count
    })))
}

#[derive(Deserialize)]
pub struct CommentBody {
    body: String,
}

pub async fn add_public_comment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<CommentBody>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let (uid, _) = extract_auth(&headers, &state).await?;
    let gid = Uuid::parse_str(&id)
        .map_err(|_| api_error(StatusCode::NOT_FOUND, "not_found", "Issue not found"))?;
    let g = state
        .repo
        .get_grievance(gid)
        .await
        .map_err(repo_err_to_api)?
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

    let comment = state
        .repo
        .add_comment(gid, uid, &body.body, mod_status)
        .await
        .map_err(repo_err_to_api)?;
    if flagged {
        let cid = Uuid::parse_str(&comment.id).map_err(|_| {
            api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "invalid_id",
                "Invalid comment id",
            )
        })?;
        state
            .repo
            .add_moderation_case("comment", cid, "abusive_language")
            .await
            .map_err(repo_err_to_api)?;
    }
    Ok((
        StatusCode::CREATED,
        Json(json!({ "comment_id": comment.id, "moderation_status": mod_status })),
    ))
}
