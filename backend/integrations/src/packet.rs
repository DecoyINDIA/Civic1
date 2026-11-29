use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{AuthorityRecord, CapabilityLevel};

/// Input required to build a Level B official email payload or Level C assisted-submission packet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PacketInput {
    pub civic1_code: String,
    pub title: String,
    pub structured_description: String,
    pub category_id: String,
    pub location_summary: String,
    pub evidence_hashes: Vec<String>,
    pub idempotency_key: String,
    pub citizen_confirmed: bool,
}

/// Errors produced when building Level B email payloads or Level C assisted-submission packets.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PacketError {
    #[error("explicit citizen confirmation is required before preparing a submission packet")]
    CitizenConfirmationRequired,
    #[error("authority {0} does not have a verified official email for Level B delivery")]
    MissingVerifiedEmail(String),
    #[error("authority {0} does not have a verified official portal URL for Level C packet")]
    MissingPortalUrl(String),
    #[error("authority {authority_id} capability level {level:?} does not support {requested}")]
    UnsupportedCapability {
        authority_id: String,
        level: CapabilityLevel,
        requested: &'static str,
    },
    #[error("grievance code and title must not be empty")]
    InvalidInput,
}

/// Structured Level B email payload ready for transactional outbox queuing and SMTP delivery.
/// Never carries or fabricates an official reference number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfficialEmailPayload {
    pub authority_id: String,
    pub authority_name: String,
    pub to_email: String,
    pub civic1_code: String,
    pub subject: String,
    pub body_text: String,
    pub idempotency_key: String,
    pub official_reference: Option<String>,
    pub disclosure_footer: String,
}

/// Structured Level C assisted-submission packet for citizen/operator portal submission.
/// Explicitly sets `official_reference` to `None` — Civic1 never fabricates official IDs
/// and never bypasses portal authentication or CAPTCHA.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistedSubmissionPacket {
    pub packet_id: String,
    pub civic1_code: String,
    pub authority_id: String,
    pub authority_name: String,
    pub capability_level: CapabilityLevel,
    pub portal_url: String,
    pub subject: String,
    pub structured_body: String,
    pub category_id: String,
    pub location_summary: String,
    pub evidence_hashes: Vec<String>,
    pub official_reference: Option<String>,
    pub submission_status: String,
    pub disclosure: String,
    pub checklist: Vec<String>,
    pub idempotency_key: String,
}

fn validate_common(input: &PacketInput) -> Result<(), PacketError> {
    if !input.citizen_confirmed {
        return Err(PacketError::CitizenConfirmationRequired);
    }
    if input.civic1_code.trim().is_empty() || input.title.trim().is_empty() {
        return Err(PacketError::InvalidInput);
    }
    Ok(())
}

fn format_evidence_section(hashes: &[String]) -> String {
    if hashes.is_empty() {
        "Evidence SHA-256 Hashes: None attached".to_string()
    } else {
        let joined = hashes
            .iter()
            .enumerate()
            .map(|(idx, h)| format!("  {}. sha256:{}", idx + 1, h.trim()))
            .collect::<Vec<_>>()
            .join("\n");
        format!("Evidence SHA-256 Hashes:\n{joined}")
    }
}

/// Builds a structured Level B official email payload for an authority with a verified email.
pub fn build_official_email_payload(
    authority: &AuthorityRecord,
    input: &PacketInput,
) -> Result<OfficialEmailPayload, PacketError> {
    validate_common(input)?;

    if authority.submission_capability_level != CapabilityLevel::B {
        return Err(PacketError::UnsupportedCapability {
            authority_id: authority.id.clone(),
            level: authority.submission_capability_level,
            requested: "Level B official email",
        });
    }

    let to_email = authority
        .verified_email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.contains('@'))
        .ok_or_else(|| PacketError::MissingVerifiedEmail(authority.id.clone()))?
        .to_string();

    let subject = format!(
        "[Civic1 {}] {} - {}",
        input.civic1_code.trim(),
        input.category_id.trim(),
        input.title.trim()
    );

    let disclosure_footer = format!(
        "Disclosure: Submitted via Civic1 Level B Official Email Channel to {} ({}). \
         Email delivery is 'delivered_unacknowledged' and does not constitute official \
         grievance registration until {} issues an official reference number.",
        authority.official_name, to_email, authority.official_name
    );

    let body_text = format!(
        "Civic1 Grievance Reference (Internal): {code}\n\
         Idempotency Key: {idem}\n\
         Authority: {auth_name} ({auth_id})\n\
         Category: {cat}\n\
         Location Summary: {loc}\n\n\
         Title: {title}\n\n\
         Description:\n{desc}\n\n\
         {evidence}\n\n\
         ---\n\
         {disclosure}",
        code = input.civic1_code.trim(),
        idem = input.idempotency_key.trim(),
        auth_name = authority.official_name.trim(),
        auth_id = authority.id.trim(),
        cat = input.category_id.trim(),
        loc = input.location_summary.trim(),
        title = input.title.trim(),
        desc = input.structured_description.trim(),
        evidence = format_evidence_section(&input.evidence_hashes),
        disclosure = disclosure_footer,
    );

    Ok(OfficialEmailPayload {
        authority_id: authority.id.clone(),
        authority_name: authority.official_name.clone(),
        to_email,
        civic1_code: input.civic1_code.trim().to_string(),
        subject,
        body_text,
        idempotency_key: input.idempotency_key.trim().to_string(),
        official_reference: None,
        disclosure_footer,
    })
}

/// Builds a Level C assisted-submission packet for portals where direct API integration
/// is unavailable. Never fabricates an official reference ID and never bypasses CAPTCHA/auth.
pub fn build_assisted_submission_packet(
    authority: &AuthorityRecord,
    input: &PacketInput,
) -> Result<AssistedSubmissionPacket, PacketError> {
    validate_common(input)?;

    if !matches!(
        authority.submission_capability_level,
        CapabilityLevel::B | CapabilityLevel::C
    ) {
        return Err(PacketError::UnsupportedCapability {
            authority_id: authority.id.clone(),
            level: authority.submission_capability_level,
            requested: "Level C assisted portal packet",
        });
    }

    let portal_url = authority
        .official_grievance_portal
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| PacketError::MissingPortalUrl(authority.id.clone()))?
        .to_string();

    let subject = format!("{} ({})", input.title.trim(), input.civic1_code.trim());

    let structured_body = format!(
        "Summary: {title}\n\
         Category: {cat}\n\
         Location: {loc}\n\
         Civic1 Tracking Code: {code}\n\n\
         Details:\n{desc}\n\n\
         {evidence}",
        title = input.title.trim(),
        cat = input.category_id.trim(),
        loc = input.location_summary.trim(),
        code = input.civic1_code.trim(),
        desc = input.structured_description.trim(),
        evidence = format_evidence_section(&input.evidence_hashes),
    );

    let disclosure = format!(
        "Direct API integration is not authorized for {}. Civic1 prepared this structured \
         grievance packet for assisted submission on the official portal without bypassing \
         authentication or CAPTCHA. No official reference ID has been issued yet.",
        authority.official_name
    );

    let checklist = vec![
        format!("Open the official portal: {portal_url}"),
        "Sign in or complete any required verification/CAPTCHA on the official portal.".to_string(),
        "Copy the structured grievance summary and attach redacted evidence files.".to_string(),
        "Submit on the official portal and record the official reference number in Civic1."
            .to_string(),
    ];

    Ok(AssistedSubmissionPacket {
        packet_id: format!("pkt-{}", input.idempotency_key.trim()),
        civic1_code: input.civic1_code.trim().to_string(),
        authority_id: authority.id.clone(),
        authority_name: authority.official_name.clone(),
        capability_level: CapabilityLevel::C,
        portal_url,
        subject,
        structured_body,
        category_id: input.category_id.trim().to_string(),
        location_summary: input.location_summary.trim().to_string(),
        evidence_hashes: input.evidence_hashes.clone(),
        official_reference: None,
        submission_status: "assisted_ready".to_string(),
        disclosure,
        checklist,
        idempotency_key: input.idempotency_key.trim().to_string(),
    })
}
