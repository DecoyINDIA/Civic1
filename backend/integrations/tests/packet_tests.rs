use civic1_integrations::{
    build_assisted_submission_packet, build_official_email_payload, AuthorityRecord,
    CapabilityLevel, PacketError, PacketInput,
};

fn sample_input(confirmed: bool) -> PacketInput {
    PacketInput {
        civic1_code: "CIVIC1-BBSR-2026-0042".to_string(),
        title: "Broken streetlight near Saheed Nagar Ward 30".to_string(),
        structured_description: "Streetlight pole #14 has been non-functional for 5 nights."
            .to_string(),
        category_id: "street_lighting".to_string(),
        location_summary: "Saheed Nagar, Ward 30, Bhubaneswar, Odisha".to_string(),
        evidence_hashes: vec![
            "a3f1e2d4c5b6a7f8e9d0c1b2a3f4e5d6c7b8a9f0e1d2c3b4a5f6e7d8c9b0a1b2".to_string(),
        ],
        idempotency_key: "idem-bbsr-0042".to_string(),
        citizen_confirmed: confirmed,
    }
}

#[test]
fn level_c_packet_builder_never_fabricates_official_id() {
    let auth = AuthorityRecord {
        id: "IN-NAT-CPGRAMS".to_string(),
        official_name: "CPGRAMS".to_string(),
        submission_capability_level: CapabilityLevel::C,
        verified_email: None,
        official_grievance_portal: Some("https://pgportal.gov.in".to_string()),
    };

    let packet = build_assisted_submission_packet(&auth, &sample_input(true)).unwrap();
    assert_eq!(packet.capability_level, CapabilityLevel::C);
    assert_eq!(packet.submission_status, "assisted_ready");
    assert!(packet.official_reference.is_none());
    assert_eq!(packet.portal_url, "https://pgportal.gov.in");
    assert!(packet.structured_body.contains("CIVIC1-BBSR-2026-0042"));
    assert!(packet.structured_body.contains("sha256:a3f1e2d4"));
    assert!(packet
        .disclosure
        .contains("without bypassing authentication or CAPTCHA"));
    assert_eq!(packet.checklist.len(), 4);
}

#[test]
fn level_c_packet_requires_citizen_confirmation() {
    let auth = AuthorityRecord {
        id: "IN-NAT-CPGRAMS".to_string(),
        official_name: "CPGRAMS".to_string(),
        submission_capability_level: CapabilityLevel::C,
        verified_email: None,
        official_grievance_portal: Some("https://pgportal.gov.in".to_string()),
    };

    let err = build_assisted_submission_packet(&auth, &sample_input(false)).unwrap_err();
    assert_eq!(err, PacketError::CitizenConfirmationRequired);
}

#[test]
fn level_c_packet_rejects_missing_portal_or_unsupported_level() {
    let missing_portal = AuthorityRecord {
        id: "IN-OD-TEST".to_string(),
        official_name: "Test Authority".to_string(),
        submission_capability_level: CapabilityLevel::C,
        verified_email: None,
        official_grievance_portal: Some("   ".to_string()),
    };
    assert_eq!(
        build_assisted_submission_packet(&missing_portal, &sample_input(true)).unwrap_err(),
        PacketError::MissingPortalUrl("IN-OD-TEST".to_string())
    );

    let level_e = AuthorityRecord {
        id: "IN-OD-UNSUPPORTED".to_string(),
        official_name: "Unsupported".to_string(),
        submission_capability_level: CapabilityLevel::E,
        verified_email: None,
        official_grievance_portal: None,
    };
    assert!(matches!(
        build_assisted_submission_packet(&level_e, &sample_input(true)).unwrap_err(),
        PacketError::UnsupportedCapability { .. }
    ));
}

#[test]
fn level_b_email_payload_builder_produces_honest_disclosure() {
    let auth = AuthorityRecord {
        id: "IN-OD-BBSR-BMC".to_string(),
        official_name: "Bhubaneswar Municipal Corporation".to_string(),
        submission_capability_level: CapabilityLevel::B,
        verified_email: Some("grievance@bmc.gov.in".to_string()),
        official_grievance_portal: Some("https://janasunani.odisha.gov.in".to_string()),
    };

    let payload = build_official_email_payload(&auth, &sample_input(true)).unwrap();
    assert_eq!(payload.to_email, "grievance@bmc.gov.in");
    assert!(payload.official_reference.is_none());
    assert!(payload.subject.contains("CIVIC1-BBSR-2026-0042"));
    assert!(payload.body_text.contains("delivered_unacknowledged"));
}
