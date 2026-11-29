use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub mod packet;
pub use packet::{
    build_assisted_submission_packet, build_official_email_payload, AssistedSubmissionPacket,
    OfficialEmailPayload, PacketError, PacketInput,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CapabilityLevel {
    A, // Authorized API
    B, // Official Email
    C, // Assisted Portal
    D, // Manual Procedure
    E, // Unsupported
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterCapabilities {
    pub authority_id: String,
    pub capability_level: CapabilityLevel,
    pub supports_direct_api: bool,
    pub supports_official_email: bool,
    pub supports_assisted_portal: bool,
    pub supports_status_sync: bool,
    pub supports_escalation_api: bool,
    pub unsupported_operations_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorityRecord {
    pub id: String,
    pub official_name: String,
    pub submission_capability_level: CapabilityLevel,
    pub verified_email: Option<String>,
    pub official_grievance_portal: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterResult {
    pub capability_level: CapabilityLevel,
    pub adapter_name: String,
    pub submission_status: String,
    pub official_reference: Option<String>,
    pub disclosure: String,
    pub next_steps: Vec<String>,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterError {
    CitizenConfirmationRequired,
    DuplicateSubmission(String),
}

pub fn capabilities_for(authority: &AuthorityRecord) -> AdapterCapabilities {
    let level = authority.submission_capability_level;
    let has_email = authority
        .verified_email
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let has_portal = authority
        .official_grievance_portal
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    AdapterCapabilities {
        authority_id: authority.id.clone(),
        capability_level: level,
        supports_direct_api: false, // No Level A APIs currently authorized
        supports_official_email: level == CapabilityLevel::B && has_email,
        supports_assisted_portal: matches!(level, CapabilityLevel::B | CapabilityLevel::C) && has_portal,
        supports_status_sync: false,
        supports_escalation_api: false,
        unsupported_operations_note: "Direct government submission API (Level A) is not authorized for this authority. Civic1 never fabricates official acknowledgements.".to_string(),
    }
}

pub fn prepare_and_submit(
    authority: &AuthorityRecord,
    idempotency_key: &str,
    citizen_confirmed: bool,
    seen_idempotency_keys: &mut HashSet<String>,
) -> Result<AdapterResult, AdapterError> {
    if !citizen_confirmed {
        return Err(AdapterError::CitizenConfirmationRequired);
    }
    if seen_idempotency_keys.contains(idempotency_key) {
        return Err(AdapterError::DuplicateSubmission(
            idempotency_key.to_string(),
        ));
    }
    seen_idempotency_keys.insert(idempotency_key.to_string());

    let level = authority.submission_capability_level;
    if level == CapabilityLevel::B {
        if let Some(email) = authority
            .verified_email
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            return Ok(AdapterResult {
                capability_level: CapabilityLevel::B,
                adapter_name: "official_email_outbox_adapter".to_string(),
                submission_status: "delivered_unacknowledged".to_string(),
                official_reference: None,
                disclosure: format!(
                    "Prepared structured grievance for verified official email channel ({email}). Email delivery does not constitute official registration until the authority issues a reference number."
                ),
                next_steps: vec![
                    format!("Verify delivery to {email} via SMTP outbox worker."),
                    "Record the official grievance ID when received from the authority.".to_string(),
                ],
                idempotency_key: idempotency_key.to_string(),
            });
        }
    }

    if matches!(level, CapabilityLevel::B | CapabilityLevel::C) {
        if let Some(portal) = authority
            .official_grievance_portal
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            return Ok(AdapterResult {
                capability_level: CapabilityLevel::C,
                adapter_name: "assisted_portal_adapter".to_string(),
                submission_status: "assisted_ready".to_string(),
                official_reference: None,
                disclosure: format!(
                    "Direct API integration is not available for {}. Civic1 has prepared your structured grievance packet for assisted submission on the official portal without bypassing authentication or CAPTCHA.",
                    authority.official_name
                ),
                next_steps: vec![
                    format!("Open official portal: {portal}"),
                    "Paste the structured grievance text and attach your evidence.".to_string(),
                    "Enter the official reference number back into Civic1 to track progress.".to_string(),
                ],
                idempotency_key: idempotency_key.to_string(),
            });
        }
    }

    if level == CapabilityLevel::D {
        return Ok(AdapterResult {
            capability_level: CapabilityLevel::D,
            adapter_name: "manual_procedure_adapter".to_string(),
            submission_status: "manual_packet_ready".to_string(),
            official_reference: None,
            disclosure: "Digital integration is unavailable; generated a printable/manual grievance packet with verified contact details.".to_string(),
            next_steps: vec![
                "Submit via verified helpline or office diary and log receipt number in Civic1.".to_string(),
            ],
            idempotency_key: idempotency_key.to_string(),
        });
    }

    Ok(AdapterResult {
        capability_level: CapabilityLevel::E,
        adapter_name: "unsupported_channel_adapter".to_string(),
        submission_status: "unsupported".to_string(),
        official_reference: None,
        disclosure: "No verified submission channel exists for this authority yet; grievance preserved locally and flagged for authority registry research.".to_string(),
        next_steps: vec!["Monitor Civic1 authority registry updates.".to_string()],
        idempotency_key: idempotency_key.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_fabricates_official_reference_on_email_or_portal() {
        let auth = AuthorityRecord {
            id: "IN-OD-BBSR-BMC".to_string(),
            official_name: "Bhubaneswar Municipal Corporation".to_string(),
            submission_capability_level: CapabilityLevel::B,
            verified_email: Some("grievance@bmc.gov.in".to_string()),
            official_grievance_portal: Some("https://janasunani.odisha.gov.in".to_string()),
        };
        let mut seen = HashSet::new();
        let res = prepare_and_submit(&auth, "idem-1", true, &mut seen).unwrap();
        assert_eq!(res.submission_status, "delivered_unacknowledged");
        assert!(res.official_reference.is_none());
        assert_eq!(
            prepare_and_submit(&auth, "idem-1", true, &mut seen).unwrap_err(),
            AdapterError::DuplicateSubmission("idem-1".to_string())
        );
    }

    #[test]
    fn requires_explicit_citizen_confirmation() {
        let auth = AuthorityRecord {
            id: "IN-NAT-CPGRAMS".to_string(),
            official_name: "CPGRAMS".to_string(),
            submission_capability_level: CapabilityLevel::C,
            verified_email: None,
            official_grievance_portal: Some("https://pgportal.gov.in".to_string()),
        };
        let mut seen = HashSet::new();
        assert_eq!(
            prepare_and_submit(&auth, "idem-2", false, &mut seen).unwrap_err(),
            AdapterError::CitizenConfirmationRequired
        );
    }
}
