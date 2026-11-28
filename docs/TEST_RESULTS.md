# Automated Test Execution Evidence (2026-11-28)

## Command Executed
```bash
python3 -m unittest discover -s tests -p "test_*.py" -v
```

## Verbatim Output
```text
test_duplicate_detection_for_public_issues_only (contract.test_adapters_and_api.TestAdaptersDuplicatesAndHttpApi.test_duplicate_detection_for_public_issues_only) ... ok
test_http_api_server_endpoints (contract.test_adapters_and_api.TestAdaptersDuplicatesAndHttpApi.test_http_api_server_endpoints) ... ok
test_idempotency_and_honest_submission_status (contract.test_adapters_and_api.TestAdaptersDuplicatesAndHttpApi.test_idempotency_and_honest_submission_status) ... ok
test_out_of_pilot_region_discloses_unsupported_coverage (integration.test_jurisdiction_routing_benchmark.TestJurisdictionRoutingBenchmark.test_out_of_pilot_region_discloses_unsupported_coverage) ... ok
test_pilot_benchmark_meets_95_percent_gate_g3 (integration.test_jurisdiction_routing_benchmark.TestJurisdictionRoutingBenchmark.test_pilot_benchmark_meets_95_percent_gate_g3) ... ok
test_dpdp_data_export_and_account_deletion (security.test_privacy_and_isolation.TestPrivacyAndIsolation.test_dpdp_data_export_and_account_deletion) ... ok
test_private_grievance_never_leaks_to_public_feed_or_other_users (security.test_privacy_and_isolation.TestPrivacyAndIsolation.test_private_grievance_never_leaks_to_public_feed_or_other_users) ... ok
test_public_issue_redacts_pii_and_rounds_coordinates (security.test_privacy_and_isolation.TestPrivacyAndIsolation.test_public_issue_redacts_pii_and_rounds_coordinates) ... ok
test_emergency_detection_for_live_wire (unit.test_classifier_and_safety.TestClassifierAndSafety.test_emergency_detection_for_live_wire) ... ok
test_low_confidence_triggers_clarification (unit.test_classifier_and_safety.TestClassifierAndSafety.test_low_confidence_triggers_clarification) ... ok
test_multilingual_classification (unit.test_classifier_and_safety.TestClassifierAndSafety.test_multilingual_classification) ... ok
test_pii_detection_and_redaction (unit.test_classifier_and_safety.TestClassifierAndSafety.test_pii_detection_and_redaction) ... ok
test_all_21_mandated_states_exist (unit.test_state_machine.TestGrievanceStateMachine.test_all_21_mandated_states_exist) ... ok
test_illegal_jump_rejected (unit.test_state_machine.TestGrievanceStateMachine.test_illegal_jump_rejected) ... ok
test_valid_lifecycle_and_official_reference_requirement (unit.test_state_machine.TestGrievanceStateMachine.test_valid_lifecycle_and_official_reference_requirement) ... ok

----------------------------------------------------------------------
Ran 15 tests in 0.518s

OK
```

## Unexecuted Suites (Environmental Blockers — Never Fabricated)
- `cargo test --workspace`: **NOT EXECUTED** (`rustc`/`cargo` not installed in sandbox).
- `./gradlew testDebugUnitTest assembleDebug`: **NOT EXECUTED** (`ANDROID_SDK`/`gradle`/`javac` not installed; offline sandbox).
- `npm run build` / Playwright E2E: **NOT EXECUTED** (offline sandbox; `node_modules` cannot be fetched).
- PostgreSQL + PostGIS live migration test: **NOT EXECUTED** (`docker`/`psql` not installed in sandbox).
