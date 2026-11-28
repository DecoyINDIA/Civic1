# Automated Test Execution Evidence (2026-11-28 — Sprint 4 Complete)

## 1. Python Full Suite
```bash
python3 -m unittest discover -s tests -p "test_*.py" -v
```
```text
test_duplicate_detection_for_public_issues_only (contract.test_adapters_and_api.TestAdaptersDuplicatesAndHttpApi.test_duplicate_detection_for_public_issues_only) ... ok
test_http_api_server_endpoints (contract.test_adapters_and_api.TestAdaptersDuplicatesAndHttpApi.test_http_api_server_endpoints) ... ok
test_idempotency_and_honest_submission_status (contract.test_adapters_and_api.TestAdaptersDuplicatesAndHttpApi.test_idempotency_and_honest_submission_status) ... ok
test_all_authorities_have_verified_http_sources (contract.test_openapi_parity.TestOpenApiAndDatasetIntegrity.test_all_authorities_have_verified_http_sources) ... ok
test_openapi_core_paths_implemented_in_server (contract.test_openapi_parity.TestOpenApiAndDatasetIntegrity.test_openapi_core_paths_implemented_in_server) ... ok
test_end_to_end_citizen_flow_evidence_exif_community_and_admin_rbac (e2e.test_full_citizen_and_admin_lifecycle.TestFullCitizenAndAdminLifecycle.test_end_to_end_citizen_flow_evidence_exif_community_and_admin_rbac) ... ok
test_out_of_pilot_region_discloses_unsupported_coverage (integration.test_jurisdiction_routing_benchmark.TestJurisdictionRoutingBenchmark.test_out_of_pilot_region_discloses_unsupported_coverage) ... ok
test_pilot_benchmark_meets_95_percent_gate_g3 (integration.test_jurisdiction_routing_benchmark.TestJurisdictionRoutingBenchmark.test_pilot_benchmark_meets_95_percent_gate_g3) ... ok
test_non_ai_api_p95_under_500ms_local_load (performance.test_api_latency_and_load.TestApiLatencyGateG7.test_non_ai_api_p95_under_500ms_local_load) ... ok
test_backup_wipe_and_verified_restore_preserves_grievances (recovery.test_backup_and_restore.TestDisasterRecoveryBackupRestore.test_backup_wipe_and_verified_restore_preserves_grievances) ... ok
test_expired_and_tampered_tokens_rejected (security.test_critical_failure_scenarios.TestCriticalFailureScenarios.test_expired_and_tampered_tokens_rejected) ... ok
test_rate_limiting_returns_429 (security.test_critical_failure_scenarios.TestCriticalFailureScenarios.test_rate_limiting_returns_429) ... ok
test_dpdp_data_export_and_account_deletion (security.test_privacy_and_isolation.TestPrivacyAndIsolation.test_dpdp_data_export_and_account_deletion) ... ok
test_private_grievance_never_leaks_to_public_feed_or_other_users (security.test_privacy_and_isolation.TestPrivacyAndIsolation.test_private_grievance_never_leaks_to_public_feed_or_other_users) ... ok
test_public_issue_redacts_pii_and_rounds_coordinates (security.test_privacy_and_isolation.TestPrivacyAndIsolation.test_public_issue_redacts_pii_and_rounds_coordinates) ... ok
test_emergency_detection_for_live_wire (unit.test_classifier_and_safety.TestClassifierAndSafety.test_emergency_detection_for_live_wire) ... ok
test_low_confidence_triggers_clarification (unit.test_classifier_and_safety.TestClassifierAndSafety.test_low_confidence_triggers_clarification) ... ok
test_multilingual_classification (unit.test_classifier_and_safety.TestClassifierAndSafety.test_multilingual_classification) ... ok
test_pii_detection_and_redaction (unit.test_classifier_and_safety.TestClassifierAndSafety.test_pii_detection_and_redaction) ... ok
test_escalation_guidance_never_fabricates_guarantees (unit.test_operations_outbox_and_staleness.TestOperationsReliability.test_escalation_guidance_never_fabricates_guarantees) ... ok
test_outbox_bounded_retries_and_circuit_breaker (unit.test_operations_outbox_and_staleness.TestOperationsReliability.test_outbox_bounded_retries_and_circuit_breaker) ... ok
test_staleness_detector_flags_old_records (unit.test_operations_outbox_and_staleness.TestOperationsReliability.test_staleness_detector_flags_old_records) ... ok
test_all_21_mandated_states_exist (unit.test_state_machine.TestGrievanceStateMachine.test_all_21_mandated_states_exist) ... ok
test_illegal_jump_rejected (unit.test_state_machine.TestGrievanceStateMachine.test_illegal_jump_rejected) ... ok
test_valid_lifecycle_and_official_reference_requirement (unit.test_state_machine.TestGrievanceStateMachine.test_valid_lifecycle_and_official_reference_requirement) ... ok
test_observability_prometheus_and_ai_cost_cap_fallback (unit.test_transliteration_packets_and_observability.TestSprint4Capabilities.test_observability_prometheus_and_ai_cost_cap_fallback) ... ok
test_odia_roman_and_hinglish_transliteration_classification (unit.test_transliteration_packets_and_observability.TestSprint4Capabilities.test_odia_roman_and_hinglish_transliteration_classification) ... ok
test_official_submission_and_escalation_packets (unit.test_transliteration_packets_and_observability.TestSprint4Capabilities.test_official_submission_and_escalation_packets) ... ok

----------------------------------------------------------------------
Ran 28 tests in 1.604s

OK
```

## 2. Node.js Accessibility & 7-Language Localization Suite
```bash
node tests/web/test_web_assets.mjs
```
```text
NODE_WEB_ACCESSIBILITY_AND_I18N_TESTS_PASSED=true
```
