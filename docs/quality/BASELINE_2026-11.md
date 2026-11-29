# Civic1 Baseline Verification Evidence (2026-11-29)

**Work Package:** WP-A2 (Baseline evidence)  
**Base Commit:** `0f79585` (`main` at start of Wave 1)  
**Branch:** `swarm-wp-a2-8400ab94`  
**Host OS:** `Microsoft Windows NT 10.0.26300.0` (Windows 11, PowerShell `5.1.26100.10068`)  
**Scope:** Re-run all existing test, lint, typecheck, format, and build suites on clean `main` with no code modifications.

---

## 1. Tool Versions

| Tool | Version |
|---|---|
| `python` | `Python 3.14.5` |
| `uv` | `uv 0.11.16 (135a36367 2026-05-21 x86_64-pc-windows-msvc)` |
| `pytest` (via `uv run --with-requirements requirements.txt`) | `pytest 9.2.0` (`pluggy-1.7.0`) |
| `pytest` (global `C:\Users\subha\.local\bin\pytest.exe`) | `pytest 9.1.1` (lacks `Pillow` from `requirements.txt`) |
| `rustc` | `rustc 1.99.1 (58cf8f9c3 2026-10-13)` |
| `cargo` | `cargo 1.99.1 (5f94df478 2026-08-27)` |
| `cargo clippy` | `clippy 0.1.99 (58cf8f9c35 2026-10-13)` |
| `cargo fmt` | `rustfmt 1.10.0-stable (58cf8f9c35 2026-10-13)` |
| `node` | `v24.16.0` |
| `npm` | `11.13.0` |
| `java` | `openjdk version "21.0.11" 2026-04-21 LTS` (`Microsoft-13877171`) |
| `gradle` (`apps/android/gradlew.bat`) | `Gradle 8.13` (Kotlin `2.0.21`, Groovy `3.0.22`) |
| `git` | `git version 2.56.1.windows.1` |

---

## 2. Suite Summary

| Suite | Working Dir | Command | Exit Code | Result |
|---|---|---|---|---|
| Python tests (with `requirements.txt`) | `.` | `uv run --with-requirements requirements.txt pytest -v` | `0` | **PASS** — 31 passed, 2 warnings in 2.99s |
| Python tests (bare global `pytest`) | `.` | `pytest -v` | `1` | **FAIL (env)** — 2 collection errors (`No module named 'PIL'`) |
| Rust format check | `backend` | `cargo fmt --all -- --check` | `1` | **FAIL** — pre-existing formatting diffs on `main` |
| Rust Clippy | `backend` | `cargo clippy --workspace --all-targets -- -D warnings` | `0` | **PASS** — 0 warnings/errors |
| Rust tests | `backend` | `cargo test --workspace` | `0` | **PASS** — 9 passed (`civic1_api`: 1, `civic1_domain`: 5, `civic1_integrations`: 2, `civic1_workers`: 1), 0 failed |
| Citizen Web (`@civic1/web`) | `apps/web` | `npm ci && npm run typecheck && npm run lint && npm run build` | `0` | **PASS** — typecheck clean, 0 ESLint warnings/errors, Next.js `15.5.29` static build (8/8 pages) |
| Admin Console (`@civic1/admin`) | `apps/admin` | `npm ci && npm run typecheck && npm run lint && npm run build` | `0` | **PASS** — typecheck clean, 0 ESLint warnings/errors, Next.js `15.5.29` static build (4/4 pages) |
| Android Unit Tests | `apps/android` | `.\gradlew.bat testDebugUnitTest --no-daemon` | `0` | **PASS** — `BUILD SUCCESSFUL in 44s` (32 tasks executed; 6 unit tests: `Civic1LocalizationTest`: 1, `ReportViewModelTest`: 5) |

---

## 3. Raw Outputs

### 3.1 Python (`pytest`)

#### `uv run --with-requirements requirements.txt pytest -v` (Exit `0`)
```text
pytest 9.2.0
============================= test session starts =============================
platform win32 -- Python 3.14.5, pytest-9.2.0, pluggy-1.7.0 -- C:\Users\subha\AppData\Local\uv\cache\builds-v0\.tmpdxlbFN\Scripts\python.exe
cachedir: .pytest_cache
rootdir: C:\Users\subha\.gemini\antigravity\worktrees\57757e88-e225-4249-9429-071fe72e4e0e\swarm-wp-a2-8400ab94
collecting ... collected 31 items

tests/contract/test_adapters_and_api.py::TestAdaptersDuplicatesAndHttpApi::test_duplicate_detection_for_public_issues_only PASSED [  3%]
tests/contract/test_adapters_and_api.py::TestAdaptersDuplicatesAndHttpApi::test_http_api_server_endpoints PASSED [  6%]
tests/contract/test_adapters_and_api.py::TestAdaptersDuplicatesAndHttpApi::test_idempotency_and_honest_submission_status PASSED [  9%]
tests/contract/test_openapi_parity.py::TestOpenApiAndDatasetIntegrity::test_all_authorities_have_verified_http_sources PASSED [ 12%]
tests/contract/test_openapi_parity.py::TestOpenApiAndDatasetIntegrity::test_openapi_core_paths_implemented_in_server PASSED [ 16%]
tests/e2e/test_full_citizen_and_admin_lifecycle.py::TestFullCitizenAndAdminLifecycle::test_end_to_end_citizen_flow_evidence_exif_community_and_admin_rbac PASSED [ 19%]
tests/integration/test_jurisdiction_routing_benchmark.py::TestJurisdictionRoutingBenchmark::test_out_of_pilot_region_discloses_unsupported_coverage PASSED [ 22%]
tests/integration/test_jurisdiction_routing_benchmark.py::TestJurisdictionRoutingBenchmark::test_pilot_benchmark_meets_95_percent_gate_g3 PASSED [ 25%]
tests/performance/test_api_latency_and_load.py::TestApiLatencyGateG7::test_non_ai_api_p95_under_500ms_local_load PASSED [ 29%]
tests/recovery/test_backup_and_restore.py::TestDisasterRecoveryBackupRestore::test_backup_wipe_and_verified_restore_preserves_grievances PASSED [ 32%]
tests/security/test_critical_failure_scenarios.py::TestCriticalFailureScenarios::test_auth_prod_mode_lockout_and_stable_user_lookup PASSED [ 35%]
tests/security/test_critical_failure_scenarios.py::TestCriticalFailureScenarios::test_evidence_idor_magic_bytes_and_blob_persistence PASSED [ 38%]
tests/security/test_critical_failure_scenarios.py::TestCriticalFailureScenarios::test_expired_and_tampered_tokens_rejected PASSED [ 41%]
tests/security/test_critical_failure_scenarios.py::TestCriticalFailureScenarios::test_idempotency_keys_persist_across_store_restarts PASSED [ 45%]
tests/security/test_critical_failure_scenarios.py::TestCriticalFailureScenarios::test_rate_limiting_returns_429 PASSED [ 48%]
tests/security/test_privacy_and_isolation.py::TestPrivacyAndIsolation::test_dpdp_data_export_and_account_deletion PASSED [ 51%]
tests/security/test_privacy_and_isolation.py::TestPrivacyAndIsolation::test_private_grievance_never_leaks_to_public_feed_or_other_users PASSED [ 54%]
tests/security/test_privacy_and_isolation.py::TestPrivacyAndIsolation::test_public_issue_redacts_pii_and_rounds_coordinates PASSED [ 58%]
tests/unit/test_classifier_and_safety.py::TestClassifierAndSafety::test_emergency_detection_for_live_wire PASSED [ 61%]
tests/unit/test_classifier_and_safety.py::TestClassifierAndSafety::test_low_confidence_triggers_clarification PASSED [ 64%]
tests/unit/test_classifier_and_safety.py::TestClassifierAndSafety::test_multilingual_classification PASSED [ 67%]
tests/unit/test_classifier_and_safety.py::TestClassifierAndSafety::test_pii_detection_and_redaction PASSED [ 70%]
tests/unit/test_operations_outbox_and_staleness.py::TestOperationsReliability::test_escalation_guidance_never_fabricates_guarantees PASSED [ 74%]
tests/unit/test_operations_outbox_and_staleness.py::TestOperationsReliability::test_outbox_bounded_retries_and_circuit_breaker PASSED [ 77%]
tests/unit/test_operations_outbox_and_staleness.py::TestOperationsReliability::test_staleness_detector_flags_old_records PASSED [ 80%]
tests/unit/test_state_machine.py::TestGrievanceStateMachine::test_all_21_mandated_states_exist PASSED [ 83%]
tests/unit/test_state_machine.py::TestGrievanceStateMachine::test_illegal_jump_rejected PASSED [ 87%]
tests/unit/test_state_machine.py::TestGrievanceStateMachine::test_valid_lifecycle_and_official_reference_requirement PASSED [ 90%]
tests/unit/test_transliteration_packets_and_observability.py::TestSprint4Capabilities::test_observability_prometheus_and_ai_cost_cap_fallback PASSED [ 93%]
tests/unit/test_transliteration_packets_and_observability.py::TestSprint4Capabilities::test_odia_roman_and_hinglish_transliteration_classification PASSED [ 96%]
tests/unit/test_transliteration_packets_and_observability.py::TestSprint4Capabilities::test_official_submission_and_escalation_packets PASSED [100%]

============================== warnings summary ===============================
tests/e2e/test_full_citizen_and_admin_lifecycle.py::TestFullCitizenAndAdminLifecycle::test_end_to_end_citizen_flow_evidence_exif_community_and_admin_rbac
tests/security/test_critical_failure_scenarios.py::TestCriticalFailureScenarios::test_evidence_idor_magic_bytes_and_blob_persistence
  C:\Users\subha\.gemini\antigravity\worktrees\57757e88-e225-4249-9429-071fe72e4e0e\swarm-wp-a2-8400ab94\backend\runtime_py\evidence.py:62: DeprecationWarning: Image.Image.getdata is deprecated and will be removed in Pillow 14 (2027-10-15). Use get_flattened_data instead.
    clean.putdata(list(img.getdata()))

-- Docs: https://docs.pytest.org/en/stable/how-to/capture-warnings.html
======================= 31 passed, 2 warnings in 2.99s ========================
```

---

### 3.2 Rust (`backend/`)

#### `cargo fmt --all -- --check` (Exit `1`)
Exited with code `1` due to pre-existing formatting diffs in `backend/api/src/main.rs` (and other workspace files; 718 lines of `rustfmt --check` diff output on `main`).

#### `cargo clippy --workspace --all-targets -- -D warnings` (Exit `0`)
```text
    Checking hyper-util v0.1.21
    Checking axum v0.7.9
    Checking civic1-api v0.1.0 (C:\Users\subha\.gemini\antigravity\worktrees\57757e88-e225-4249-9429-071fe72e4e0e\swarm-wp-a2-8400ab94\backend\api)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 22.76s
EXIT:0
```

#### `cargo test --workspace` (Exit `0`)
```text
    Finished `test` profile [unoptimized + debuginfo] target(s) in 47.79s
     Running unittests src\main.rs (target\debug\deps\civic1_api-71911fa92ee344da.exe)

running 1 test
test tests::health_and_auth_and_grievance_lifecycle ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s

     Running unittests src\lib.rs (target\debug\deps\civic1_domain-9375aee26221b86f.exe)

running 5 tests
test tests::covers_full_21_state_lifecycle ... ok
test tests::allows_valid_acknowledgement_with_reference ... ok
test tests::classifies_transliterated_and_resolves_nh16 ... ok
test tests::detects_emergency_and_redacts_pii ... ok
test tests::rejects_official_acknowledgement_without_reference ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src\lib.rs (target\debug\deps\civic1_integrations-4d419b68dc90dce9.exe)

running 2 tests
test tests::requires_explicit_citizen_confirmation ... ok
test tests::never_fabricates_official_reference_on_email_or_portal ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src\lib.rs (target\debug\deps\civic1_workers-fcd4dd9cc5574ce3.exe)

running 1 test
test tests::backoff_is_bounded_and_exponential ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests civic1_domain

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests civic1_integrations

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests civic1_workers

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

EXIT:0
```

---

### 3.3 Citizen Web (`apps/web`)

```text
=== npm ci (web) ===
added 305 packages, and audited 306 packages in 35s
EXIT:0

=== npm run typecheck (web) ===
> @civic1/web@0.1.0 typecheck
> tsc --noEmit
EXIT:0

=== npm run lint (web) ===
> @civic1/web@0.1.0 lint
> next lint
✔ No ESLint warnings or errors
EXIT:0

=== npm run build (web) ===
> @civic1/web@0.1.0 build
> next build

   ▲ Next.js 15.5.29
   - Experiments (use with caution):
     ✓ externalDir

   Creating an optimized production build ...
 ✓ Compiled successfully in 6.2s
   Linting and checking validity of types ...
   Collecting page data ...
   Generating static pages (0/8) ...
   Generating static pages (2/8) 
   Generating static pages (4/8) 
   Generating static pages (6/8) 
 ✓ Generating static pages (8/8)
   Finalizing page optimization ...
   Collecting build traces ...

Route (app)                                 Size  First Load JS
┌ ○ /                                    4.52 kB         111 kB
├ ○ /_not-found                            991 B         104 kB
├ ○ /explore                             5.85 kB         109 kB
├ ○ /my-reports                          4.94 kB         108 kB
├ ○ /profile                             4.84 kB         108 kB
└ ○ /report                              5.52 kB         108 kB
+ First Load JS shared by all             103 kB
  ├ chunks/493-d3099f0aa7768a9d.js       46.6 kB
  ├ chunks/4bd1b696-c023c6e3521b1417.js  54.2 kB
  └ other shared chunks (total)          1.99 kB

○  (Static)  prerendered as static content

EXIT:0
```

---

### 3.4 Admin Console (`apps/admin`)

```text
=== npm ci (admin) ===
added 305 packages, and audited 306 packages in 49s
EXIT:0

=== npm run typecheck (admin) ===
> @civic1/admin@0.1.0 typecheck
> tsc --noEmit
EXIT:0

=== npm run lint (admin) ===
> @civic1/admin@0.1.0 lint
> next lint
✔ No ESLint warnings or errors
EXIT:0

=== npm run build (admin) ===
> @civic1/admin@0.1.0 build
> next build

   ▲ Next.js 15.5.29
   - Experiments (use with caution):
     ✓ externalDir

   Creating an optimized production build ...
 ✓ Compiled successfully in 6.2s
   Linting and checking validity of types ...
   Collecting page data ...
   Generating static pages (0/4) ...
   Generating static pages (1/4) 
   Generating static pages (2/4) 
   Generating static pages (3/4) 
 ✓ Generating static pages (4/4)
   Finalizing page optimization ...
   Collecting build traces ...

Route (app)                                 Size  First Load JS
┌ ○ /                                    3.04 kB         106 kB
└ ○ /_not-found                            991 B         104 kB
+ First Load JS shared by all             103 kB
  ├ chunks/255-73938ce8a8eac1ad.js       46.6 kB
  ├ chunks/4bd1b696-c023c6e3521b1417.js  54.2 kB
  └ other shared chunks (total)          1.96 kB

○  (Static)  prerendered as static content

EXIT:0
```

---

### 3.5 Android (`apps/android`)

#### `.\gradlew.bat testDebugUnitTest --no-daemon` (Exit `0`)
```text
> Task :app:testDebugUnitTest

BUILD SUCCESSFUL in 44s
32 actionable tasks: 32 executed
EXIT:0
```

XML test reports in `apps/android/app/build/test-results/testDebugUnitTest/`:
- `TEST-in.xolver.civic1.Civic1LocalizationTest.xml`: `tests="1" skipped="0" failures="0" errors="0"`
- `TEST-in.xolver.civic1.ReportViewModelTest.xml`: `tests="5" skipped="0" failures="0" errors="0"`
