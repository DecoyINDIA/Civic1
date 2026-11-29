use std::fs;
use std::path::{Path, PathBuf};

use civic1_domain::{detect_emergency, resolve_jurisdiction, JurisdictionZones};
use serde::Deserialize;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

#[derive(Deserialize)]
struct RoutingCase {
    id: String,
    description: String,
    latitude: f64,
    longitude: f64,
    category_id: String,
    subcategory_id: String,
    address_hint: String,
    expected_authority_id: String,
    expected_in_pilot_coverage: bool,
}

#[derive(Deserialize)]
struct OutOfPilotCase {
    id: String,
    description: String,
    latitude: f64,
    longitude: f64,
    category_id: String,
    subcategory_id: String,
    address_hint: String,
    expected_authority_id: String,
    expected_in_pilot_coverage: bool,
    expected_requires_clarification: bool,
    expected_disclosure_substring: String,
}

#[derive(Deserialize)]
struct EmergencyCase {
    id: String,
    text: String,
    expected_is_emergency: bool,
    expected_emergency_type: String,
    expected_helpline_substring: String,
}

#[derive(Deserialize)]
struct RoutingV2Fixture {
    min_accuracy: f64,
    cases: Vec<RoutingCase>,
    out_of_pilot_cases: Vec<OutOfPilotCase>,
    emergency_cases: Vec<EmergencyCase>,
}

fn load_v2_fixture() -> RoutingV2Fixture {
    let path = repo_root()
        .join("tests")
        .join("conformance")
        .join("routing_benchmark_v2.json");
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    serde_json::from_str(&raw)
        .unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()))
}

#[test]
fn routing_v2_rust_domain_benchmark() {
    let zones_path = repo_root()
        .join("datasets")
        .join("jurisdictions")
        .join("bhubaneswar_zones.json");
    let zones: JurisdictionZones = serde_json::from_str(
        &fs::read_to_string(&zones_path).expect("read bhubaneswar_zones.json"),
    )
    .expect("parse bhubaneswar_zones.json");

    let fixture = load_v2_fixture();
    let total = fixture.cases.len();
    assert!(
        total >= 100,
        "Expected >= 100 routing cases in v2 benchmark, got {total}"
    );

    let mut passed = 0usize;
    let mut failures = Vec::new();
    for case in &fixture.cases {
        let res = resolve_jurisdiction(
            case.latitude,
            case.longitude,
            &case.category_id,
            &case.subcategory_id,
            &case.description,
            &case.address_hint,
            &zones,
        );
        if res.primary_authority_id == case.expected_authority_id
            && res.in_pilot_coverage == case.expected_in_pilot_coverage
        {
            passed += 1;
        } else {
            failures.push(format!(
                "{}: expected ({}, {}), got ({}, {})",
                case.id,
                case.expected_authority_id,
                case.expected_in_pilot_coverage,
                res.primary_authority_id,
                res.in_pilot_coverage
            ));
        }
    }

    let accuracy = (passed as f64) / (total as f64);
    assert!(
        accuracy >= fixture.min_accuracy,
        "Routing v2 accuracy {:.1}% ({passed}/{total}) < {:.1}%; failures={:?}",
        accuracy * 100.0,
        fixture.min_accuracy * 100.0,
        failures
    );

    for case in &fixture.out_of_pilot_cases {
        let res = resolve_jurisdiction(
            case.latitude,
            case.longitude,
            &case.category_id,
            &case.subcategory_id,
            &case.description,
            &case.address_hint,
            &zones,
        );
        assert_eq!(
            res.primary_authority_id, case.expected_authority_id,
            "{}",
            case.id
        );
        assert_eq!(
            res.in_pilot_coverage, case.expected_in_pilot_coverage,
            "{}",
            case.id
        );
        assert_eq!(
            res.requires_clarification, case.expected_requires_clarification,
            "{}",
            case.id
        );
        assert!(
            res.uncertainty_disclosure
                .contains(&case.expected_disclosure_substring),
            "{}: disclosure={}",
            case.id,
            res.uncertainty_disclosure
        );
    }

    for case in &fixture.emergency_cases {
        let em = detect_emergency(&case.text);
        assert_eq!(em.is_emergency, case.expected_is_emergency, "{}", case.id);
        assert_eq!(
            em.emergency_type.as_deref(),
            Some(case.expected_emergency_type.as_str()),
            "{}",
            case.id
        );
        assert!(
            em.recommended_helplines
                .as_deref()
                .unwrap_or("")
                .contains(&case.expected_helpline_substring),
            "{}",
            case.id
        );
    }
}
