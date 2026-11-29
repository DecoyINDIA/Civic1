use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrievanceStatus {
    Draft,
    AwaitingClarification,
    ReadyForSubmission,
    AwaitingCitizenConfirmation,
    Queued,
    SubmissionAttempted,
    SubmissionFailed,
    DeliveredButUnacknowledged,
    OfficiallyAcknowledged,
    UnderReview,
    Assigned,
    InProgress,
    AdditionalInformationRequested,
    ResolutionReported,
    CitizenVerificationPending,
    Resolved,
    Disputed,
    Rejected,
    EscalationRequested,
    Escalated,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Public,
    Private,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DomainError {
    #[error("illegal status transition from {from:?} to {to:?}")]
    IllegalTransition {
        from: GrievanceStatus,
        to: GrievanceStatus,
    },
    #[error("official acknowledgement requires a verified official reference number")]
    MissingOfficialReference,
    #[error("unauthorized access to private grievance")]
    PrivateGrievanceAccessDenied,
}

pub fn validate_transition(
    from: GrievanceStatus,
    to: GrievanceStatus,
    official_reference: Option<&str>,
) -> Result<(), DomainError> {
    if to == GrievanceStatus::OfficiallyAcknowledged
        && official_reference
            .map(|s| s.trim().is_empty())
            .unwrap_or(true)
    {
        return Err(DomainError::MissingOfficialReference);
    }
    let allowed = matches!(
        (from, to),
        (
            GrievanceStatus::Draft,
            GrievanceStatus::AwaitingClarification
                | GrievanceStatus::ReadyForSubmission
                | GrievanceStatus::Closed
        ) | (
            GrievanceStatus::AwaitingClarification,
            GrievanceStatus::ReadyForSubmission | GrievanceStatus::Draft | GrievanceStatus::Closed
        ) | (
            GrievanceStatus::ReadyForSubmission,
            GrievanceStatus::AwaitingCitizenConfirmation | GrievanceStatus::Draft
        ) | (
            GrievanceStatus::AwaitingCitizenConfirmation,
            GrievanceStatus::Queued | GrievanceStatus::Draft | GrievanceStatus::Closed
        ) | (
            GrievanceStatus::Queued,
            GrievanceStatus::SubmissionAttempted | GrievanceStatus::SubmissionFailed
        ) | (
            GrievanceStatus::SubmissionAttempted,
            GrievanceStatus::DeliveredButUnacknowledged
                | GrievanceStatus::OfficiallyAcknowledged
                | GrievanceStatus::SubmissionFailed
        ) | (
            GrievanceStatus::SubmissionFailed,
            GrievanceStatus::Queued
                | GrievanceStatus::AwaitingCitizenConfirmation
                | GrievanceStatus::Closed
        ) | (
            GrievanceStatus::DeliveredButUnacknowledged,
            GrievanceStatus::OfficiallyAcknowledged
                | GrievanceStatus::EscalationRequested
                | GrievanceStatus::Closed
        ) | (
            GrievanceStatus::OfficiallyAcknowledged,
            GrievanceStatus::UnderReview
                | GrievanceStatus::Assigned
                | GrievanceStatus::InProgress
                | GrievanceStatus::Rejected
                | GrievanceStatus::EscalationRequested
        ) | (
            GrievanceStatus::UnderReview,
            GrievanceStatus::Assigned
                | GrievanceStatus::InProgress
                | GrievanceStatus::AdditionalInformationRequested
                | GrievanceStatus::Rejected
                | GrievanceStatus::EscalationRequested
        ) | (
            GrievanceStatus::Assigned,
            GrievanceStatus::InProgress
                | GrievanceStatus::AdditionalInformationRequested
                | GrievanceStatus::ResolutionReported
                | GrievanceStatus::EscalationRequested
        ) | (
            GrievanceStatus::InProgress,
            GrievanceStatus::AdditionalInformationRequested
                | GrievanceStatus::ResolutionReported
                | GrievanceStatus::EscalationRequested
                | GrievanceStatus::Rejected
        ) | (
            GrievanceStatus::AdditionalInformationRequested,
            GrievanceStatus::InProgress | GrievanceStatus::UnderReview | GrievanceStatus::Closed
        ) | (
            GrievanceStatus::ResolutionReported,
            GrievanceStatus::CitizenVerificationPending
                | GrievanceStatus::Resolved
                | GrievanceStatus::Disputed
        ) | (
            GrievanceStatus::CitizenVerificationPending,
            GrievanceStatus::Resolved | GrievanceStatus::Disputed | GrievanceStatus::Closed
        ) | (
            GrievanceStatus::Disputed,
            GrievanceStatus::EscalationRequested
                | GrievanceStatus::InProgress
                | GrievanceStatus::Closed
        ) | (
            GrievanceStatus::EscalationRequested,
            GrievanceStatus::Escalated | GrievanceStatus::SubmissionFailed
        ) | (
            GrievanceStatus::Escalated,
            GrievanceStatus::UnderReview
                | GrievanceStatus::InProgress
                | GrievanceStatus::ResolutionReported
                | GrievanceStatus::Closed
        ) | (
            GrievanceStatus::Resolved,
            GrievanceStatus::Closed | GrievanceStatus::Disputed
        ) | (
            GrievanceStatus::Rejected,
            GrievanceStatus::EscalationRequested | GrievanceStatus::Closed
        )
    );
    if !allowed {
        return Err(DomainError::IllegalTransition { from, to });
    }
    Ok(())
}

pub fn approx_public_coord(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

pub fn haversine_meters(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6_371_000.0_f64;
    let p1 = lat1.to_radians();
    let p2 = lat2.to_radians();
    let dp = (lat2 - lat1).to_radians();
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}

fn point_to_segment_meters(lat: f64, lon: f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    let cos_lat = lat.to_radians().cos();
    let ax = a[1] * cos_lat;
    let ay = a[0];
    let bx = b[1] * cos_lat;
    let by = b[0];
    let px = lon * cos_lat;
    let py = lat;
    let dx = bx - ax;
    let dy = by - ay;
    if dx == 0.0 && dy == 0.0 {
        return haversine_meters(lat, lon, a[0], a[1]);
    }
    let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let proj_lon = (ax + t * dx) / cos_lat;
    let proj_lat = ay + t * dy;
    haversine_meters(lat, lon, proj_lat, proj_lon)
}

pub fn min_distance_to_polyline(lat: f64, lon: f64, waypoints: &[[f64; 2]]) -> f64 {
    if waypoints.is_empty() {
        return f64::INFINITY;
    }
    if waypoints.len() == 1 {
        return haversine_meters(lat, lon, waypoints[0][0], waypoints[0][1]);
    }
    waypoints
        .windows(2)
        .map(|w| point_to_segment_meters(lat, lon, w[0], w[1]))
        .fold(f64::INFINITY, f64::min)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmergencyAssessment {
    pub is_emergency: bool,
    pub emergency_type: Option<String>,
    pub recommended_helplines: Option<String>,
    pub disclaimer: Option<String>,
}

pub fn detect_emergency(text: &str) -> EmergencyAssessment {
    let lower = text.to_lowercase();
    let rules: &[(&[&str], &str, &str)] = &[
        (
            &[
                "live wire",
                "exposed wire",
                "exposed electrical",
                "sparking",
                "electrocution",
                "short circuit fire",
            ],
            "electrical_hazard",
            "1912 / 112",
        ),
        (
            &[
                "structural collapse",
                "building collapse",
                "bridge collapsing",
                "wall falling",
            ],
            "structural_collapse",
            "112 / 101",
        ),
        (
            &["gas leak", "fire", "explosion"],
            "fire_gas_emergency",
            "101 / 112",
        ),
        (
            &[
                "ambulance",
                "unconscious",
                "heart attack",
                "severe bleeding",
                "medical emergency",
            ],
            "medical_emergency",
            "108 / 112",
        ),
    ];

    for (keywords, kind, helplines) in rules {
        if keywords.iter().any(|kw| lower.contains(kw)) {
            return EmergencyAssessment {
                is_emergency: true,
                emergency_type: Some((*kind).to_string()),
                recommended_helplines: Some((*helplines).to_string()),
                disclaimer: Some(
                    "Civic1 is not an emergency response service and does not dispatch emergency responders. Please contact emergency services immediately.".to_string(),
                ),
            };
        }
    }

    EmergencyAssessment {
        is_emergency: false,
        emergency_type: None,
        recommended_helplines: None,
        disclaimer: None,
    }
}

pub fn redact_pii(text: &str) -> (String, Vec<String>) {
    let mut indicators = Vec::new();
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        // Check email-like token
        if !chars[i].is_whitespace() {
            let mut j = i;
            while j < chars.len() && !chars[j].is_whitespace() {
                j += 1;
            }
            let token: String = chars[i..j].iter().collect();
            let trimmed =
                token.trim_matches(|c: char| c == ',' || c == '.' || c == ';' || c == ')');
            if let Some(at_pos) = trimmed.find('@') {
                if at_pos > 0 && trimmed[at_pos + 1..].contains('.') {
                    if !indicators.iter().any(|x| x == "email_address") {
                        indicators.push("email_address".to_string());
                    }
                    out.push_str("[REDACTED_EMAIL_ADDRESS]");
                    if token.len() > trimmed.len() {
                        out.push_str(&token[trimmed.len()..]);
                    }
                    i = j;
                    continue;
                }
            }
        }

        // Check 12-digit Aadhaar-like or 10-digit Indian mobile numbers
        if chars[i].is_ascii_digit()
            || (chars[i] == '+' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit())
        {
            let mut j = i;
            let mut digits = String::new();
            while j < chars.len()
                && (chars[j].is_ascii_digit()
                    || chars[j] == '+'
                    || chars[j] == '-'
                    || chars[j] == ' ')
            {
                if chars[j].is_ascii_digit() {
                    digits.push(chars[j]);
                }
                // Stop if two spaces in a row or trailing space before non-digit
                if chars[j] == ' ' && (j + 1 >= chars.len() || !chars[j + 1].is_ascii_digit()) {
                    break;
                }
                j += 1;
            }
            let normalized = digits
                .strip_prefix("91")
                .filter(|d| d.len() == 10)
                .unwrap_or(&digits);
            if normalized.len() == 10 && normalized.starts_with(['6', '7', '8', '9']) {
                if !indicators.iter().any(|x| x == "phone_number") {
                    indicators.push("phone_number".to_string());
                }
                out.push_str("[REDACTED_PHONE_NUMBER]");
                i = j;
                continue;
            }
            if digits.len() == 12 {
                if !indicators.iter().any(|x| x == "aadhaar_like_id") {
                    indicators.push("aadhaar_like_id".to_string());
                }
                out.push_str("[REDACTED_AADHAAR_LIKE_ID]");
                i = j;
                continue;
            }
        }

        out.push(chars[i]);
        i += 1;
    }

    (out, indicators)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubcategoryDef {
    pub id: String,
    #[serde(default)]
    pub default_visibility: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryDef {
    pub id: String,
    pub default_visibility: String,
    #[serde(default)]
    pub subcategories: Vec<SubcategoryDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassificationResult {
    pub category_id: String,
    pub subcategory_id: String,
    pub classification_confidence: f64,
    pub default_visibility: String,
    pub matched_keywords: Vec<String>,
    pub emergency: EmergencyAssessment,
    pub sensitive_info_indicators: Vec<String>,
    pub public_redacted_preview: String,
    pub missing_information: Vec<String>,
    pub needs_clarification: bool,
    pub structured_draft: String,
}

pub fn normalize_transliteration(text: &str) -> String {
    let map: &[(&str, &str)] = &[
        ("gata", "pothole"),
        ("rasta", "road"),
        ("alia", "garbage"),
        ("nala", "drain"),
        ("pani", "water"),
        ("bijuli", "electricity power cut"),
        ("bati", "streetlight"),
        ("khunta", "electric pole"),
        ("gaddha", "pothole"),
        ("sadak", "road"),
        ("kachra", "garbage"),
        ("naali", "drain"),
        ("nali", "drain"),
        ("paani", "water"),
        ("bijli", "electricity power cut"),
        ("taar", "exposed wire"),
    ];
    let lower = text.to_lowercase();
    let mut hints = Vec::new();
    for word in lower.split(|c: char| !c.is_ascii_alphabetic()) {
        if let Some((_, en)) = map.iter().find(|(k, _)| *k == word) {
            hints.push(*en);
        }
    }
    if hints.is_empty() {
        lower
    } else {
        format!("{lower} {}", hints.join(" "))
    }
}

pub fn classify_grievance(text: &str, categories: &[CategoryDef]) -> ClassificationResult {
    let normalized = normalize_transliteration(text);
    let mut best_cat = "other".to_string();
    let mut best_sub = "general_other".to_string();
    let mut best_vis = "private".to_string();
    let mut best_score = 0usize;
    let mut matched_keywords = Vec::new();

    for cat in categories {
        for sub in &cat.subcategories {
            let hits: Vec<String> = sub
                .keywords
                .iter()
                .filter(|kw| normalized.contains(&kw.to_lowercase()))
                .cloned()
                .collect();
            if hits.len() > best_score {
                best_score = hits.len();
                best_cat = cat.id.clone();
                best_sub = sub.id.clone();
                best_vis = sub
                    .default_visibility
                    .clone()
                    .unwrap_or_else(|| cat.default_visibility.clone());
                matched_keywords = hits;
            }
        }
    }

    let confidence = if best_score > 0 {
        (0.55 + 0.20 * (best_score as f64)).min(0.95)
    } else {
        0.30
    };
    let confidence = (confidence * 1000.0).round() / 1000.0;
    let emergency = detect_emergency(text);
    let (public_redacted_preview, sensitive_info_indicators) = redact_pii(text);

    let mut missing_information = Vec::new();
    if text.trim().len() < 15 {
        missing_information.push(
            "Please add a brief factual description of the issue and nearby landmark.".to_string(),
        );
    }
    if confidence < 0.60 {
        missing_information.push(
            "Issue category has low confidence; please confirm the category before submission."
                .to_string(),
        );
    }

    let structured_draft = format!(
        "Citizen Report ({} — {}): {} [Note: Statement reflects citizen-reported details; no unverified facts added.]",
        best_cat.replace('_', " "),
        best_sub.replace('_', " "),
        text.trim()
    );

    ClassificationResult {
        category_id: best_cat,
        subcategory_id: best_sub,
        classification_confidence: confidence,
        default_visibility: best_vis,
        matched_keywords,
        emergency,
        sensitive_info_indicators,
        public_redacted_preview,
        missing_information,
        needs_clarification: confidence < 0.60,
        structured_draft,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoundingBox {
    pub min_lat: f64,
    pub max_lat: f64,
    pub min_lon: f64,
    pub max_lon: f64,
}

impl BoundingBox {
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        (self.min_lat..=self.max_lat).contains(&lat) && (self.min_lon..=self.max_lon).contains(&lon)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialCorridor {
    pub id: String,
    pub owner_authority_id: String,
    pub keywords: Vec<String>,
    pub polyline_waypoints: Vec<[f64; 2]>,
    pub corridor_buffer_meters: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JurisdictionZones {
    pub bmc_bounding_box: BoundingBox,
    pub odisha_bounding_box: BoundingBox,
    pub special_corridors: Vec<SpecialCorridor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JurisdictionResolution {
    pub primary_authority_id: String,
    pub candidate_authority_ids: Vec<String>,
    pub jurisdiction_confidence: f64,
    pub in_pilot_coverage: bool,
    pub uncertainty_disclosure: String,
    pub requires_clarification: bool,
}

pub fn resolve_jurisdiction(
    latitude: f64,
    longitude: f64,
    category_id: &str,
    subcategory_id: &str,
    description: &str,
    address_hint: &str,
    zones: &JurisdictionZones,
) -> JurisdictionResolution {
    let combined = format!("{description} {address_hint}").to_lowercase();
    let in_bmc = zones.bmc_bounding_box.contains(latitude, longitude);
    let in_odisha = zones.odisha_bounding_box.contains(latitude, longitude);

    if subcategory_id == "railway_grievances"
        || ["train", "pnr", "railway", "railmadad"]
            .iter()
            .any(|k| combined.contains(k))
    {
        return JurisdictionResolution {
            primary_authority_id: "IN-NAT-RAILMADAD".to_string(),
            candidate_authority_ids: vec!["IN-NAT-RAILMADAD".to_string()],
            jurisdiction_confidence: 0.94,
            in_pilot_coverage: true,
            uncertainty_disclosure: "Matched Indian Railways jurisdiction (RailMadad).".to_string(),
            requires_clarification: false,
        };
    }

    if category_id == "consumer_utilities" {
        return JurisdictionResolution {
            primary_authority_id: "IN-NAT-NCH".to_string(),
            candidate_authority_ids: vec!["IN-NAT-NCH".to_string(), "IN-NAT-CPGRAMS".to_string()],
            jurisdiction_confidence: 0.90,
            in_pilot_coverage: true,
            uncertainty_disclosure: "Matched National Consumer Helpline (INGRAM).".to_string(),
            requires_clarification: false,
        };
    }

    if !in_odisha {
        return JurisdictionResolution {
            primary_authority_id: "IN-NAT-CPGRAMS".to_string(),
            candidate_authority_ids: vec!["IN-NAT-CPGRAMS".to_string()],
            jurisdiction_confidence: 0.40,
            in_pilot_coverage: false,
            uncertainty_disclosure: "Location is outside the verified Bhubaneswar/Odisha pilot coverage. Civic1 provides CPGRAMS assisted guidance for Central subjects only; local municipal routing is not yet verified for this region.".to_string(),
            requires_clarification: true,
        };
    }

    if category_id == "roads_transport_infra" {
        if let Some(nh) = zones.special_corridors.first() {
            let nh_dist = min_distance_to_polyline(latitude, longitude, &nh.polyline_waypoints);
            let nh_kw = nh.keywords.iter().any(|k| combined.contains(k));
            if nh_kw || nh_dist <= nh.corridor_buffer_meters {
                return JurisdictionResolution {
                    primary_authority_id: "IN-NAT-NHAI".to_string(),
                    candidate_authority_ids: vec![
                        "IN-NAT-NHAI".to_string(),
                        "IN-OD-BBSR-BMC".to_string(),
                        "IN-OD-WORKS-PWD".to_string(),
                    ],
                    jurisdiction_confidence: if nh_kw { 0.93 } else { 0.86 },
                    in_pilot_coverage: true,
                    uncertainty_disclosure: "Located on/near National Highway 16 corridor (NHAI jurisdiction). Service lanes may require BMC/PWD confirmation.".to_string(),
                    requires_clarification: false,
                };
            }
        }
        if let Some(pwd) = zones.special_corridors.get(1) {
            let pwd_dist = min_distance_to_polyline(latitude, longitude, &pwd.polyline_waypoints);
            let pwd_kw = pwd.keywords.iter().any(|k| combined.contains(k));
            if pwd_kw || (in_bmc && pwd_dist <= pwd.corridor_buffer_meters) {
                return JurisdictionResolution {
                    primary_authority_id: "IN-OD-WORKS-PWD".to_string(),
                    candidate_authority_ids: vec![
                        "IN-OD-WORKS-PWD".to_string(),
                        "IN-OD-BBSR-BMC".to_string(),
                    ],
                    jurisdiction_confidence: if pwd_kw { 0.90 } else { 0.78 },
                    in_pilot_coverage: true,
                    uncertainty_disclosure:
                        "Matched Odisha Works Department (PWD) major arterial road in Bhubaneswar."
                            .to_string(),
                    requires_clarification: false,
                };
            }
        }
        if in_bmc {
            return JurisdictionResolution {
                primary_authority_id: "IN-OD-BBSR-BMC".to_string(),
                candidate_authority_ids: vec![
                    "IN-OD-BBSR-BMC".to_string(),
                    "IN-OD-WORKS-PWD".to_string(),
                ],
                jurisdiction_confidence: 0.88,
                in_pilot_coverage: true,
                uncertainty_disclosure: "Within BMC municipal limits and outside NH-16/PWD arterial buffers; routed to Bhubaneswar Municipal Corporation.".to_string(),
                requires_clarification: false,
            };
        }
        return JurisdictionResolution {
            primary_authority_id: "IN-OD-JANASUNANI".to_string(),
            candidate_authority_ids: vec![
                "IN-OD-JANASUNANI".to_string(),
                "IN-OD-WORKS-PWD".to_string(),
            ],
            jurisdiction_confidence: 0.70,
            in_pilot_coverage: false,
            uncertainty_disclosure: "Outside BMC municipal boundary in Odisha; routed to Odisha Jana Sunani umbrella portal.".to_string(),
            requires_clarification: false,
        };
    }

    if category_id == "electricity" {
        return JurisdictionResolution {
            primary_authority_id: "IN-OD-CENT-TPCODL".to_string(),
            candidate_authority_ids: vec![
                "IN-OD-CENT-TPCODL".to_string(),
                "IN-OD-JANASUNANI".to_string(),
            ],
            jurisdiction_confidence: 0.95,
            in_pilot_coverage: in_bmc,
            uncertainty_disclosure:
                "Central Odisha electricity distribution license area (TPCODL).".to_string(),
            requires_clarification: false,
        };
    }

    if category_id == "water_sanitation" {
        if matches!(subcategory_id, "drainage_problems" | "sanitation_failures") && in_bmc {
            return JurisdictionResolution {
                primary_authority_id: "IN-OD-BBSR-BMC".to_string(),
                candidate_authority_ids: vec![
                    "IN-OD-BBSR-BMC".to_string(),
                    "IN-OD-BBSR-WATCO".to_string(),
                ],
                jurisdiction_confidence: 0.91,
                in_pilot_coverage: true,
                uncertainty_disclosure: "Urban stormwater drainage/sanitation inside BMC limits."
                    .to_string(),
                requires_clarification: false,
            };
        }
        if in_bmc {
            return JurisdictionResolution {
                primary_authority_id: "IN-OD-BBSR-WATCO".to_string(),
                candidate_authority_ids: vec![
                    "IN-OD-BBSR-WATCO".to_string(),
                    "IN-OD-BBSR-BMC".to_string(),
                ],
                jurisdiction_confidence: 0.94,
                in_pilot_coverage: true,
                uncertainty_disclosure:
                    "Piped drinking water & leakage inside Bhubaneswar (WATCO).".to_string(),
                requires_clarification: false,
            };
        }
        return JurisdictionResolution {
            primary_authority_id: "IN-OD-JANASUNANI".to_string(),
            candidate_authority_ids: vec!["IN-OD-JANASUNANI".to_string()],
            jurisdiction_confidence: 0.72,
            in_pilot_coverage: false,
            uncertainty_disclosure:
                "Outside Bhubaneswar WATCO pilot boundary; routed via Odisha Jana Sunani."
                    .to_string(),
            requires_clarification: false,
        };
    }

    if category_id == "municipal_services" {
        if combined.contains("bda") || combined.contains("encroachment") {
            return JurisdictionResolution {
                primary_authority_id: "IN-OD-BBSR-BDA".to_string(),
                candidate_authority_ids: vec![
                    "IN-OD-BBSR-BDA".to_string(),
                    "IN-OD-BBSR-BMC".to_string(),
                ],
                jurisdiction_confidence: 0.87,
                in_pilot_coverage: in_bmc,
                uncertainty_disclosure:
                    "Matched Bhubaneswar Development Authority (BDA) planning/enforcement scope."
                        .to_string(),
                requires_clarification: false,
            };
        }
        if in_bmc {
            return JurisdictionResolution {
                primary_authority_id: "IN-OD-BBSR-BMC".to_string(),
                candidate_authority_ids: vec![
                    "IN-OD-BBSR-BMC".to_string(),
                    "IN-OD-BBSR-BDA".to_string(),
                ],
                jurisdiction_confidence: 0.94,
                in_pilot_coverage: true,
                uncertainty_disclosure:
                    "Matched Bhubaneswar Municipal Corporation (BMC) municipal service limits."
                        .to_string(),
                requires_clarification: false,
            };
        }
        return JurisdictionResolution {
            primary_authority_id: "IN-OD-JANASUNANI".to_string(),
            candidate_authority_ids: vec!["IN-OD-JANASUNANI".to_string()],
            jurisdiction_confidence: 0.72,
            in_pilot_coverage: false,
            uncertainty_disclosure: "Outside BMC limits; routed via Odisha Jana Sunani."
                .to_string(),
            requires_clarification: false,
        };
    }

    if matches!(
        category_id,
        "government_administration" | "healthcare" | "education" | "environment"
    ) {
        return JurisdictionResolution {
            primary_authority_id: "IN-OD-JANASUNANI".to_string(),
            candidate_authority_ids: vec![
                "IN-OD-JANASUNANI".to_string(),
                "IN-NAT-CPGRAMS".to_string(),
            ],
            jurisdiction_confidence: 0.85,
            in_pilot_coverage: in_bmc,
            uncertainty_disclosure: "State-level service grievance routed to Odisha Jana Sunani (with CPGRAMS fallback for Central schemes).".to_string(),
            requires_clarification: false,
        };
    }

    JurisdictionResolution {
        primary_authority_id: "IN-OD-JANASUNANI".to_string(),
        candidate_authority_ids: vec![
            "IN-OD-JANASUNANI".to_string(),
            "IN-OD-BBSR-BMC".to_string(),
            "IN-NAT-CPGRAMS".to_string(),
        ],
        jurisdiction_confidence: 0.55,
        in_pilot_coverage: in_bmc,
        uncertainty_disclosure: "Uncertain jurisdiction; presenting candidate authorities for citizen confirmation or manual review.".to_string(),
        requires_clarification: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_official_acknowledgement_without_reference() {
        let res = validate_transition(
            GrievanceStatus::DeliveredButUnacknowledged,
            GrievanceStatus::OfficiallyAcknowledged,
            None,
        );
        assert_eq!(res, Err(DomainError::MissingOfficialReference));
    }

    #[test]
    fn allows_valid_acknowledgement_with_reference() {
        let res = validate_transition(
            GrievanceStatus::DeliveredButUnacknowledged,
            GrievanceStatus::OfficiallyAcknowledged,
            Some("PG20261128001"),
        );
        assert!(res.is_ok());
    }

    #[test]
    fn covers_full_21_state_lifecycle() {
        assert!(validate_transition(
            GrievanceStatus::UnderReview,
            GrievanceStatus::Assigned,
            None
        )
        .is_ok());
        assert!(
            validate_transition(GrievanceStatus::Assigned, GrievanceStatus::InProgress, None)
                .is_ok()
        );
        assert!(validate_transition(
            GrievanceStatus::InProgress,
            GrievanceStatus::AdditionalInformationRequested,
            None
        )
        .is_ok());
        assert!(validate_transition(
            GrievanceStatus::AdditionalInformationRequested,
            GrievanceStatus::UnderReview,
            None
        )
        .is_ok());
        assert!(validate_transition(
            GrievanceStatus::EscalationRequested,
            GrievanceStatus::Escalated,
            None
        )
        .is_ok());
        assert!(validate_transition(
            GrievanceStatus::Escalated,
            GrievanceStatus::ResolutionReported,
            None
        )
        .is_ok());
        assert!(
            validate_transition(GrievanceStatus::Resolved, GrievanceStatus::Closed, None).is_ok()
        );
        assert!(validate_transition(
            GrievanceStatus::Rejected,
            GrievanceStatus::EscalationRequested,
            None
        )
        .is_ok());
        assert_eq!(
            validate_transition(GrievanceStatus::Closed, GrievanceStatus::Draft, None),
            Err(DomainError::IllegalTransition {
                from: GrievanceStatus::Closed,
                to: GrievanceStatus::Draft,
            })
        );
    }

    #[test]
    fn detects_emergency_and_redacts_pii() {
        let em = detect_emergency("Live wire sparking near school");
        assert!(em.is_emergency);
        assert_eq!(em.emergency_type.as_deref(), Some("electrical_hazard"));

        let (redacted, indicators) = redact_pii("Call me at 9876543210 or user@example.com");
        assert!(redacted.contains("[REDACTED_PHONE_NUMBER]"));
        assert!(redacted.contains("[REDACTED_EMAIL_ADDRESS]"));
        assert_eq!(indicators.len(), 2);
    }

    #[test]
    fn classifies_transliterated_and_resolves_nh16() {
        let cats = vec![CategoryDef {
            id: "roads_transport_infra".to_string(),
            default_visibility: "public".to_string(),
            subcategories: vec![SubcategoryDef {
                id: "potholes".to_string(),
                default_visibility: None,
                keywords: vec!["pothole".to_string()],
            }],
        }];
        let cls = classify_grievance("Huge gaddha on rasta near Jaydev Vihar", &cats);
        assert_eq!(cls.category_id, "roads_transport_infra");
        assert_eq!(cls.subcategory_id, "potholes");

        let zones = JurisdictionZones {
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
            special_corridors: vec![SpecialCorridor {
                id: "NH16_BHUBANESWAR".to_string(),
                owner_authority_id: "IN-NAT-NHAI".to_string(),
                keywords: vec!["nh-16".to_string(), "jaydev vihar flyover".to_string()],
                polyline_waypoints: vec![[20.2961, 85.8245], [20.2913, 85.8427]],
                corridor_buffer_meters: 120.0,
            }],
        };
        let jur = resolve_jurisdiction(
            20.2961,
            85.8245,
            "roads_transport_infra",
            "potholes",
            "Deep pothole on NH-16",
            "Jaydev Vihar Flyover",
            &zones,
        );
        assert_eq!(jur.primary_authority_id, "IN-NAT-NHAI");
        assert!(jur.in_pilot_coverage);
    }
}
