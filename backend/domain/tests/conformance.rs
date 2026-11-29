use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use civic1_domain::{
    approx_public_coord, classify_grievance, redact_pii, resolve_jurisdiction, validate_transition,
    CategoryDef, GrievanceStatus, JurisdictionZones,
};
use serde::Deserialize;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn load_conformance_json<T: for<'de> Deserialize<'de>>(filename: &str) -> T {
    let path = repo_root().join("tests").join("conformance").join(filename);
    let raw = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("failed to parse {}: {e}", path.display()))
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
struct RoutingFixture {
    min_accuracy: f64,
    cases: Vec<RoutingCase>,
    out_of_pilot_cases: Vec<OutOfPilotCase>,
}

#[test]
fn routing_benchmark_conformance() {
    let zones_path = repo_root()
        .join("datasets")
        .join("jurisdictions")
        .join("bhubaneswar_zones.json");
    let zones: JurisdictionZones = serde_json::from_str(
        &fs::read_to_string(&zones_path).expect("read bhubaneswar_zones.json"),
    )
    .expect("parse bhubaneswar_zones.json");

    let fixture: RoutingFixture = load_conformance_json("routing_benchmark.json");
    let total = fixture.cases.len();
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
        "Routing accuracy {:.1}% < {:.1}%; failures={:?}",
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
}

#[derive(Deserialize)]
struct TransitionCase {
    id: String,
    from: GrievanceStatus,
    to: GrievanceStatus,
    official_reference: Option<String>,
    allowed: bool,
}

#[derive(Deserialize)]
struct StateMachineFixture {
    expected_states: Vec<GrievanceStatus>,
    transitions: Vec<TransitionCase>,
}

#[test]
fn state_machine_conformance() {
    let fixture: StateMachineFixture = load_conformance_json("state_machine_transitions.json");
    assert_eq!(fixture.expected_states.len(), 21);
    let unique: HashSet<String> = fixture
        .expected_states
        .iter()
        .map(|s| serde_json::to_string(s).unwrap())
        .collect();
    assert_eq!(unique.len(), 21);

    for case in &fixture.transitions {
        let res = validate_transition(case.from, case.to, case.official_reference.as_deref());
        assert_eq!(
            res.is_ok(),
            case.allowed,
            "transition {} ({:?} -> {:?}): expected allowed={}, got {:?}",
            case.id,
            case.from,
            case.to,
            case.allowed,
            res
        );
    }
}

#[derive(Deserialize)]
struct PiiCase {
    id: String,
    input: String,
    expected_indicators: Vec<String>,
    forbidden_substrings: Vec<String>,
    expected_tokens: Vec<String>,
}

#[derive(Deserialize)]
struct PiiFixture {
    cases: Vec<PiiCase>,
}

#[test]
fn pii_redaction_conformance() {
    let fixture: PiiFixture = load_conformance_json("pii_redaction.json");
    for case in &fixture.cases {
        let (redacted, indicators) = redact_pii(&case.input);
        for expected in &case.expected_indicators {
            assert!(
                indicators.contains(expected),
                "{}: missing indicator {expected}, got {:?}",
                case.id,
                indicators
            );
        }
        if case.expected_indicators.is_empty() {
            assert!(indicators.is_empty(), "{}: expected no indicators", case.id);
        }
        for forbidden in &case.forbidden_substrings {
            assert!(
                !redacted.contains(forbidden),
                "{}: unredacted {forbidden} in {redacted}",
                case.id
            );
        }
        for token in &case.expected_tokens {
            assert!(
                redacted.contains(token),
                "{}: missing token {token} in {redacted}",
                case.id
            );
        }
    }
}

#[derive(Deserialize)]
struct CoordCase {
    id: String,
    input: f64,
    expected: f64,
}

#[derive(Deserialize)]
struct CoordFixture {
    cases: Vec<CoordCase>,
}

#[test]
fn coordinate_rounding_conformance() {
    let fixture: CoordFixture = load_conformance_json("coordinate_rounding.json");
    for case in &fixture.cases {
        let actual = approx_public_coord(case.input);
        assert!(
            (actual - case.expected).abs() < 1e-6,
            "{}: expected {}, got {}",
            case.id,
            case.expected,
            actual
        );
    }
}

#[derive(Deserialize)]
struct CategoriesCatalog {
    categories: Vec<CategoryDef>,
}

#[derive(Deserialize)]
struct ClassifierCase {
    id: String,
    text: String,
    expected_category_id: String,
    expected_subcategory_id: String,
    expected_default_visibility: String,
    expected_is_emergency: bool,
    expected_emergency_type: Option<String>,
    expected_helpline_substring: Option<String>,
    expected_needs_clarification: bool,
}

#[derive(Deserialize)]
struct ClassifierFixture {
    cases: Vec<ClassifierCase>,
}

#[test]
fn classifier_conformance() {
    let cats_path = repo_root()
        .join("datasets")
        .join("categories")
        .join("grievance_categories.json");
    let catalog: CategoriesCatalog = serde_json::from_str(
        &fs::read_to_string(&cats_path).expect("read grievance_categories.json"),
    )
    .expect("parse grievance_categories.json");

    let fixture: ClassifierFixture = load_conformance_json("classifier.json");
    for case in &fixture.cases {
        let res = classify_grievance(&case.text, &catalog.categories);
        assert_eq!(res.category_id, case.expected_category_id, "{}", case.id);
        assert_eq!(
            res.subcategory_id, case.expected_subcategory_id,
            "{}",
            case.id
        );
        assert_eq!(
            res.default_visibility, case.expected_default_visibility,
            "{}",
            case.id
        );
        assert_eq!(
            res.emergency.is_emergency, case.expected_is_emergency,
            "{}",
            case.id
        );
        assert_eq!(
            res.needs_clarification, case.expected_needs_clarification,
            "{}",
            case.id
        );
        if let Some(expected_type) = &case.expected_emergency_type {
            assert_eq!(
                res.emergency.emergency_type.as_deref(),
                Some(expected_type.as_str()),
                "{}",
                case.id
            );
        }
        if let Some(expected_helpline) = &case.expected_helpline_substring {
            let helplines = res.emergency.recommended_helplines.as_deref().unwrap_or("");
            assert!(
                helplines.contains(expected_helpline),
                "{}: helplines={helplines}",
                case.id
            );
        }
    }
}
