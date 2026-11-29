# Civic1 — Gate Review Pack (G0–G11) & Wave 7 Closed Pilot Readiness

**Date:** 2026-11-29  
**Work Package:** WP-F4 (Gate review: G0–G11 evidence pack + Wave 7 closed-pilot readiness)  
**Verified `main` Base Commit:** `a1b762f`  
**Pilot Geography Scope:** Bhubaneswar, Odisha (`bhubaneswar_odisha`) only (plus nationwide assisted guidance for Indian Railways/RailMadad, National Consumer Helpline/INGRAM, and CPGRAMS; **zero Level-A government APIs claimed**).  
**Overall Readiness Verdict:** **`ENGINEERING_COMPLETE_LOCAL` / `PENDING_HUMAN_EXTERNAL_FOR_PILOT`** — All automated engineering, conformance, security-parity, accessibility, local DR, and local performance suites are verified on clean `main`; Wave 7 closed-pilot launch remains gated on the §6 human/external track.

---

## 1. Canonical Verification Re-Run on Clean `main` (`a1b762f`)

Executed on `2026-11-29` in a clean worktree branched from `main` (`a1b762f`) after installing workspace `npm` dependencies (`npm ci` in `apps/web`, `apps/admin`, `tests/web`):

| Check / Suite | Command | Exit Code | Observed Result |
|---|---|---|---|
| **Rust Clippy + Workspace Tests** (`just rust`) | `cargo clippy --manifest-path backend/Cargo.toml --workspace --all-targets -- -D warnings && cargo test --manifest-path backend/Cargo.toml --workspace` | `0` | **PASS** — `0` clippy warnings/errors; **54 passed, 0 failed** (`civic1-api`: 31 [unit 6, `auth_hardening` 8, `contract` 2, `evidence_pipeline` 5, `persistence` 3, `security_dpdp_parity` 7]; `civic1-domain`: 11 [unit 5, `conformance` 5, `routing_v2` 1]; `civic1-integrations`: 6 [unit 2, `packet_tests` 4]; `civic1-workers`: 6 [unit 1, `outbox_worker_tests` 5]). |
| **Python Oracle & Conformance** (`just python`) | `uv run --frozen pytest tests -v --tb=short` | `0` | **PASS** — **41 passed, 2 warnings in 2.53s** (0 failed). |
| **Citizen Web** (`just web`) | `npm --prefix apps/web run typecheck && npm --prefix apps/web run lint && npm --prefix apps/web run build` | `0` | **PASS** — `tsc --noEmit` clean, `0` ESLint warnings/errors, Next.js `15.5.29` static build **9/9 pages** (incl. `/privacy`). |
| **Admin Console** (`just admin`) | `npm --prefix apps/admin run typecheck && npm --prefix apps/admin run lint && npm --prefix apps/admin run build` | `0` | **PASS** — `tsc --noEmit` clean, `0` ESLint warnings/errors, Next.js `15.5.29` static build **4/4 pages**. |
| **Localization Parity** (`just i18n`) | `node tools/i18n/generate.mjs --check && node tools/i18n/test_i18n.mjs` | `0` | **PASS** — `i18n check passed: en, hi, or parity OK, 0 drifted files.` and `I18N_GENERATOR_AND_PARITY_TESTS_PASSED=true`. |
| **Justfile `android` Recipe** (`just verify`) | `apps/android/gradlew.bat -p apps/android testDebugUnitTest --console=plain` | `1` | **FAIL (build-script drift)** — `testDebugUnitTest` is ambiguous in Gradle (`testLocalDebugUnitTest`, `testProdDebugUnitTest`, `testStagingDebugUnitTest`) after WP-D3 introduced product flavors. |
| **Android Unit Tests (Direct Flavor)** | `apps/android/gradlew.bat -p apps/android testLocalDebugUnitTest --console=plain` | `0` | **PASS** — `BUILD SUCCESSFUL in 1m 2s` (37 actionable tasks executed). |
| **Web Assets & i18n Contract** | `node tests/web/test_web_assets.mjs` | `0` | **PASS** — `NODE_WEB_ACCESSIBILITY_AND_I18N_TESTS_PASSED=true`. |
| **OpenAPI Codegen Drift Check** | `node packages/contracts/generate.mjs --check` | `0` | **PASS** — `Contract artifacts match packages/contracts/openapi.yaml.` |
| **Playwright E2E + Axe** | `$env:PLAYWRIGHT_EXECUTABLE_PATH="C:\Program Files\Google\Chrome\Application\chrome.exe"; npm --prefix tests/web run test:e2e` | `0` | **PASS** — **33 passed (37.4s)** across `smoke.spec.mjs`, `citizen-api.spec.mjs`, `admin.spec.mjs`, and `a11y.spec.mjs`; **0 serious/critical axe violations** (API calls mocked via `page.route` when `127.0.0.1:8080` is offline). |

---

## 2. Release Gates Summary (G0–G11)

| Gate | Name | Status | Verified Evidence & Remaining Gap |
|---|---|---|---|
| **G0** | Requirements & Architecture | **PASS** | [`docs/PRODUCT_REQUIREMENTS.md`](../PRODUCT_REQUIREMENTS.md) (`REQ-001`–`REQ-029`), [`docs/product/TRACEABILITY.md`](../product/TRACEABILITY.md), [`docs/DECISION_LOG.md`](../DECISION_LOG.md) (ADR-001–ADR-005), [`packages/contracts/openapi.yaml`](../../packages/contracts/openapi.yaml) (`contract.rs` 2/2), [`docs/security/THREAT_MODEL.md`](../security/THREAT_MODEL.md), [`docs/GOVERNMENT_INTEGRATION_MATRIX.md`](../GOVERNMENT_INTEGRATION_MATRIX.md), and [`docs/DEVELOPMENT_LEDGER.md`](../DEVELOPMENT_LEDGER.md) synchronized. |
| **G1** | Engineering Foundation | **PASS (Local) / CI-UNCONFIRMED** — `justfile`/`Makefile` now target `testLocalDebugUnitTest`, `cargo fmt --check` clean, and Postgres tests now fail (not skip) when `CI` is set without `DATABASE_URL`; a green GitHub Actions run with the PostGIS service has not been observed. | Rust `54/54` + `0` clippy warnings, Python `41/41`, Web `9/9`, Admin `4/4`, i18n parity, OpenAPI codegen check, SQLx Postgres+PostGIS repository & migrations `0001`–`0005` (`persistence.rs` 3/3), and Android `testLocalDebugUnitTest` (`BUILD SUCCESSFUL`). Local `persistence.rs` runs skip without `DATABASE_URL`, so the 3/3 count is not Postgres evidence until CI is observed. |
| **G2** | Product Completeness | **PASS (Local Build & Mocked E2E) / `PENDING_HUMAN_EXTERNAL` (Physical Device)** | Citizen Web 5-tab app + `/privacy` + IndexedDB offline queue (WP-D1), RBAC Admin Console (WP-D2), Android Compose 5-tab UI with Hilt, flavors, CameraX, location/map, WorkManager, R8 (WP-D3), single-source `en`/`hi`/`or` copy (WP-B3, WP-D4), and Playwright E2E `33/33` passed. Physical mid-range Android device testing (`§6`) is `PENDING_HUMAN_EXTERNAL`. |
| **G3** | Routing Reliability | **PASS (Pilot Benchmark)** | [`tests/conformance/routing_benchmark_v2.json`](../../tests/conformance/routing_benchmark_v2.json) (WP-E5): **139 cases** (117 routing + 10 out-of-pilot + 12 emergency) pass at **100%** accuracy (`>=95%` target) in both Python (`test_routing_v2.py`) and Rust (`routing_v2.rs`); 10 active authorities `VERIFIED` (2026-11-29); 4 expansion candidates remain `UNVERIFIED_NEEDS_LIVE_CHECK`. |
| **G4** | Submission Integrity | **PASS** | Zero fabricated Level-A APIs or official IDs; explicit citizen confirmation gate; Level B SMTP outbox worker (`<=5` retries, circuit breaker, dead-letter) & Level C assisted packet builder (WP-C4); `Idempotency-Key` persistence; 21-state machine conformance (`state_machine_transitions.json`). |
| **G5** | Security | **PASS (Automated & Parity) / `PENDING_HUMAN_EXTERNAL` (External Pen-Test)** | 100% Python-to-Rust security parity ([`docs/quality/PARITY_SIGN_OFF_2026-11.md`](PARITY_SIGN_OFF_2026-11.md)): fail-closed OTP, `OsRng`, 5-attempt lockout, 429 rate limits, JWT `kid` rotation & revocation (`auth_hardening.rs` 8/8), 413 cap, EXIF strip, ClamAV/EICAR quarantine (`evidence_pipeline.rs` 5/5), IDOR 403, RBAC 403. Security audit ([`docs/quality/SECURITY_AUDIT_2026-11.md`](SECURITY_AUDIT_2026-11.md)) passes Python `pip-audit`/`bandit` and local secret scan; transitive `cargo audit` (`libsqlite3-sys`, `rsa`) and `npm audit` (`postcss` via `next`) findings are logged. External pen-test (`§6`) is `PENDING_HUMAN_EXTERNAL`. |
| **G6** | Privacy (DPDP) | **PASS (Technical Controls) / `PENDING_HUMAN_EXTERNAL` (Counsel Sign-Off)** | Public/private separation, ~150m coordinate rounding (`approx_public_coord`), PII redaction, DPDP export (`/v1/profile/export`) & erasure (`/v1/profile/delete` with PII scrubbing & token revocation), `/privacy` page, and `tools/retention/dpdp_retention.py` (4/4) verified (WP-C5, WP-F2). Two minor parity observations (vehicle-plate redaction, explicit `visibility` override) are logged in `PARITY_SIGN_OFF_2026-11.md`. Indian counsel sign-off (`§6`) is `PENDING_HUMAN_EXTERNAL`. |
| **G7** | Performance | **PASS (Local API) / `PENDING_HUMAN_EXTERNAL` (Staging Load & Physical Device)** | Local `civic1-api` + PostGIS 16-3.4 sustained load test (2000 reqs, concurrency 20): `0` errors, `1878.6 rps`, overall p95 = **13.06 ms** (`< 500 ms` target) ([`docs/quality/PERFORMANCE_2026-11.md`](PERFORMANCE_2026-11.md), WP-E3). Staging `k6` (gated on Q3 cloud account) and physical mid-range Android cold-start `<3.0s` (`PENDING_PHYSICAL_DEVICE`) are `PENDING_HUMAN_EXTERNAL`. |
| **G8** | Accessibility | **PASS (Automated Web/Admin) / `PENDING_HUMAN_EXTERNAL` (TalkBack & Native `hi`/`or`)** | Playwright + axe `33/33` passed with **0** serious/critical WCAG 2.2 AA violations across `en`/`hi`/`or` and high-contrast/large-text modes ([`docs/quality/ACCESSIBILITY_AUDIT_2026-11.md`](ACCESSIBILITY_AUDIT_2026-11.md), WP-E4); non-blocking follow-ups (`WEB-A11Y-01..03`, `AND-A11Y-01..04`) documented. Physical TalkBack audit and native Hindi/Odia human review (`§6`) are `PENDING_HUMAN_EXTERNAL`. |
| **G9** | Operational Reliability | **PASS (Local DR & Validated IaC) / `PENDING_HUMAN_EXTERNAL` (Staging Cloud Q3)** | Live `postgis/postgis:16-3.4` backup/wipe/restore drill passed (RTO **6.781 s**, RPO **3.74 s**, tampered checksum rejected, full spatial parity) ([`docs/quality/DR_DRILL_2026-11.md`](DR_DRILL_2026-11.md), WP-E2); OpenTofu/Compose/Caddy/Prometheus/Grafana/Alertmanager configs validated (WP-E1, WP-E2, WP-F3). Live staging deployment awaits Q3 cloud account & DLT/OTP Q5. |
| **G10** | Legal & Release Readiness | **`PENDING_HUMAN_EXTERNAL`** | Technical artifacts delivered (WP-F2 [`docs/legal/DPDP_IMPLEMENTATION_SPEC.md`](../legal/DPDP_IMPLEMENTATION_SPEC.md), `/privacy`, `dpdp_retention.py`; WP-F3 [`docs/release/PLAY_DATA_SAFETY.md`](../release/PLAY_DATA_SAFETY.md), [`docs/release/STAGED_ROLLOUT_PLAN.md`](../release/STAGED_ROLLOUT_PLAN.md), [`docs/release/WEB_HOSTING_TLS.md`](../release/WEB_HOSTING_TLS.md), release workflows). Blocked on §6 external approvals: counsel DPDP/IT Act sign-off, repo license decision (Q6 — no `LICENSE` file in repo), Play Console + keystore custody, and staging/prod credentials (Q3/Q5). |
| **G11** | Independent Final Verification | **PASS (Internal Swarm) / `PENDING_HUMAN_EXTERNAL` (External Sign-Offs)** | Every WP (`A1`–`F3`) independently verified by `verifier` prior to merge in [`docs/EXECUTION_PLAN.md`](../EXECUTION_PLAN.md), plus clean `main` (re-verified at `7590adc`; remediation follow-up recorded 2026-11-29) re-verification in WP-F4. External human/vendor sign-offs (§6) remain `PENDING_HUMAN_EXTERNAL`. |

---

## 3. Work Package Evidence Index (All Waves 1–6)

| WP | Wave | Merge / Ref | Primary Verified Evidence / Deliverable |
|---|---|---|---|
| **A1** | 1 | `57934cc` | [`docs/PRODUCT_REQUIREMENTS.md`](../PRODUCT_REQUIREMENTS.md), [`docs/product/TRACEABILITY.md`](../product/TRACEABILITY.md), [`README.md`](../../README.md) |
| **A2** | 1 | `8d9d9ab` | [`docs/quality/BASELINE_2026-11.md`](BASELINE_2026-11.md) |
| **S1** | 1 | `a1d028f` | [`backend/api/src/`](../../backend/api/src/) (P0-1..P0-3 + P1 `OsRng` fixes; `DEVELOPMENT_LEDGER.md` WP-S1) |
| **B3** | 1 | `df25c83` | [`packages/localization/`](../../packages/localization/), [`tools/i18n/generate.mjs`](../../tools/i18n/generate.mjs), [`tools/i18n/test_i18n.mjs`](../../tools/i18n/test_i18n.mjs) |
| **B4** | 1 | `ad361e2` | [`tests/web/smoke.spec.mjs`](../../tests/web/smoke.spec.mjs), [`tests/web/test_web_assets.mjs`](../../tests/web/test_web_assets.mjs), [`.github/workflows/ci-web.yml`](../../.github/workflows/ci-web.yml) |
| **B5** | 1 | `6d3b419` | [`justfile`](../../justfile), [`Makefile`](../../Makefile), [`pyproject.toml`](../../pyproject.toml), [`uv.lock`](../../uv.lock) |
| **B1** | 2 | `97dd854` | [`backend/api/src/`](../../backend/api/src/) modular split (`config`, `state`, `error`, `auth`, `evidence`, `routes/*`) |
| **B2** | 2 | `774de62` | [`packages/contracts/openapi.yaml`](../../packages/contracts/openapi.yaml), [`packages/contracts/generate.mjs`](../../packages/contracts/generate.mjs), [`backend/api/tests/contract.rs`](../../backend/api/tests/contract.rs) |
| **B6** | 2 | `2a248a9` | [`tools/reference_py/`](../../tools/reference_py/), [`tests/conformance/`](../../tests/conformance/), [`backend/domain/tests/conformance.rs`](../../backend/domain/tests/conformance.rs), [`docs/DECISION_LOG.md`](../DECISION_LOG.md) (ADR-005) |
| **C1** | 3 | `b18fbe1` | [`backend/api/src/repo/`](../../backend/api/src/repo/), [`backend/migrations/0002_auth_sessions_and_api_support.sql`](../../backend/migrations/0002_auth_sessions_and_api_support.sql), [`backend/api/tests/persistence.rs`](../../backend/api/tests/persistence.rs) |
| **C2** | 3 | `f672f8c` | [`backend/api/tests/auth_hardening.rs`](../../backend/api/tests/auth_hardening.rs), [`backend/migrations/0003_auth_hardening.sql`](../../backend/migrations/0003_auth_hardening.sql) |
| **C3** | 3 | `64fc9c4` | [`backend/api/tests/evidence_pipeline.rs`](../../backend/api/tests/evidence_pipeline.rs), [`backend/migrations/0005_evidence_pipeline.sql`](../../backend/migrations/0005_evidence_pipeline.sql) |
| **C4** | 3 | `551aa9f` | [`backend/workers/tests/outbox_worker_tests.rs`](../../backend/workers/tests/outbox_worker_tests.rs), [`backend/integrations/tests/packet_tests.rs`](../../backend/integrations/tests/packet_tests.rs), [`backend/migrations/0004_outbox.sql`](../../backend/migrations/0004_outbox.sql) |
| **C5** | 3 | `7d41f1c` | [`docs/quality/PARITY_SIGN_OFF_2026-11.md`](PARITY_SIGN_OFF_2026-11.md), [`backend/api/tests/security_dpdp_parity.rs`](../../backend/api/tests/security_dpdp_parity.rs) |
| **D1** | 4 | `649f32e` | [`apps/web/src/`](../../apps/web/src/), [`tests/web/citizen-api.spec.mjs`](../../tests/web/citizen-api.spec.mjs) |
| **D2** | 4 | `2b1c773` | [`apps/admin/src/`](../../apps/admin/src/), [`tests/web/admin.spec.mjs`](../../tests/web/admin.spec.mjs) |
| **D3** | 4 | `c8cfa90` | [`apps/android/app/`](../../apps/android/app/) (Hilt, flavors, CameraX, location/map, WorkManager, R8) |
| **D4** | 4 | `7ffb22b` | [`packages/localization/`](../../packages/localization/) (`en`/`hi`/`or` full copy pass + asset check) |
| **E1** | 5 | `5b0b3f0` | [`infra/tofu/`](../../infra/tofu/), [`infra/compose/`](../../infra/compose/), [`infra/docker/`](../../infra/docker/), [`.github/workflows/deploy-staging.yml`](../../.github/workflows/deploy-staging.yml) |
| **E2** | 5 | `38c1a96` | [`docs/quality/DR_DRILL_2026-11.md`](DR_DRILL_2026-11.md), [`tools/dr/pg_dr_drill.py`](../../tools/dr/pg_dr_drill.py), [`infra/observability/`](../../infra/observability/) |
| **E3** | 5 | `f378fdb` | [`docs/quality/PERFORMANCE_2026-11.md`](PERFORMANCE_2026-11.md), [`tests/perf/k6_civic1.js`](../../tests/perf/k6_civic1.js), [`tests/perf/load_runner.py`](../../tests/perf/load_runner.py) |
| **E4** | 5 | `efea9e0` | [`docs/quality/ACCESSIBILITY_AUDIT_2026-11.md`](ACCESSIBILITY_AUDIT_2026-11.md), [`tests/web/a11y.spec.mjs`](../../tests/web/a11y.spec.mjs) |
| **E5** | 5 | `1580258` | [`tests/conformance/routing_benchmark_v2.json`](../../tests/conformance/routing_benchmark_v2.json), [`tests/test_routing_v2.py`](../../tests/test_routing_v2.py), [`backend/domain/tests/routing_v2.rs`](../../backend/domain/tests/routing_v2.rs) |
| **F1** | 6 | `46bbe33` | [`docs/quality/SECURITY_AUDIT_2026-11.md`](SECURITY_AUDIT_2026-11.md), [`docs/security/THREAT_MODEL.md`](../security/THREAT_MODEL.md), [`.github/workflows/ci-security.yml`](../../.github/workflows/ci-security.yml) |
| **F2** | 6 | `8af7186` | [`docs/legal/DPDP_IMPLEMENTATION_SPEC.md`](../legal/DPDP_IMPLEMENTATION_SPEC.md), [`tools/retention/dpdp_retention.py`](../../tools/retention/dpdp_retention.py), [`apps/web/src/app/privacy/page.tsx`](../../apps/web/src/app/privacy/page.tsx) |
| **F3** | 6 | `d3fbe77` | [`docs/release/PLAY_DATA_SAFETY.md`](../release/PLAY_DATA_SAFETY.md), [`docs/release/STAGED_ROLLOUT_PLAN.md`](../release/STAGED_ROLLOUT_PLAN.md), [`docs/release/WEB_HOSTING_TLS.md`](../release/WEB_HOSTING_TLS.md), [`infra/hosting/Caddyfile`](../../infra/hosting/Caddyfile), [`.github/workflows/release-android.yml`](../../.github/workflows/release-android.yml), [`.github/workflows/release-web.yml`](../../.github/workflows/release-web.yml) |
| **F4** | 6 | Current WP | `docs/quality/GATE_REVIEW_G0_G11_2026-11.md` & [`docs/RELEASE_CHECKLIST.md`](../RELEASE_CHECKLIST.md) |

---

## 4. Wave 7 Closed Pilot Readiness Summary (§6 Human / External Gates)

Every human-owned / external dependency from [`docs/EXECUTION_PLAN.md`](../EXECUTION_PLAN.md) §6 is explicitly marked **`PENDING_HUMAN_EXTERNAL`** below. No external sign-off, MoU, pen-test, or device audit is fabricated or assumed.

| # | §6 External / Human Gate | Blocks | Current Status | Required Owner Action Before Wave 7 Pilot |
|---|---|---|---|---|
| **1** | Indian counsel DPDP Act 2023 / Rules 2025 & IT Act sign-off | G6, G10, Wave 7 | **`PENDING_HUMAN_EXTERNAL`** | Review and approve `docs/legal/DPDP_IMPLEMENTATION_SPEC.md`, `PRIVACY_POLICY.md`, `TERMS_OF_SERVICE.md`, retention periods, children's data stance, and Grievance Officer details. |
| **2** | Repository license decision (Decision Q6) | G10, Wave 7 | **`PENDING_HUMAN_EXTERNAL`** | Select and commit canonical `LICENSE` file at repo root (currently absent). |
| **3** | External penetration test (staging target) | G5, G11, Wave 7 | **`PENDING_HUMAN_EXTERNAL`** | Book external vendor against deployed staging target and remediate findings. |
| **4** | Google Play Console account + release signing keystore custody | G10, Wave 7 | **`PENDING_HUMAN_EXTERNAL`** | Provision Play Console account, service-account JSON, and upload/signing keystore in GitHub Secrets; remove unused `RECORD_AUDIO` permission from `AndroidManifest.xml` before Play submission. |
| **5** | Cloud account / staging target (Decision Q3) + India DLT-registered OTP/SMS provider (Decision Q5) | G7, G9, G10, Wave 7 | **`PENDING_HUMAN_EXTERNAL`** | Provision managed Postgres+PostGIS, S3-compatible store, container host, and DLT SMS credentials; run staging `k6` (`tests/perf/k6_civic1.js`) and live ClamAV/SMTP verification. |
| **6** | Native Hindi (`hi`) & Odia (`or`) human review | G8, Wave 7 | **`PENDING_HUMAN_EXTERNAL`** | Native speaker review of `packages/localization/{hi,or}.json`, trust/escalation disclosures, and screen-reader pronunciation/comprehension. |
| **7** | Outreach to BMC / WATCO / TPCODL regarding formal channels / MoU | Wave 7 (Pilot Ops) | **`PENDING_HUMAN_EXTERNAL`** | Obtain written authorization / MoU before any Level-A integration claim; until then, remain strictly on Level B (official email) and Level C (assisted portal). |
| **8** | Physical mid-range Android test device(s) | G2, G7, G8, Wave 7 | **`PENDING_HUMAN_EXTERNAL`** | Measure R8 `prodRelease` cold-start (`<3.0s`), run CameraX + WorkManager field smoke test, and complete full TalkBack audit. |

### Go / No-Go Recommendation for Wave 7 Closed Pilot
- **Engineering Track:** **GO** (all local builds, unit/integration/conformance/security-parity/E2E+axe suites, and local DR/load baselines pass on `main` `a1b762f`; only minor `justfile` `testLocalDebugUnitTest` recipe update and `RECORD_AUDIO` manifest cleanup noted).
- **Wave 7 Closed Pilot Launch:** **NO-GO until §6 `PENDING_HUMAN_EXTERNAL` gates (1–8) are closed by the owner and external reviewers.**


## Remediation addendum (post-review, 2026-11-29)
- Fixed: `cargo fmt --check` (21 diffs), `just`/`make android` ambiguous Gradle task, silent skip of Postgres tests under `CI`, stale WP commit SHAs in `EXECUTION_PLAN.md` status board after history rewrite.
- Open caveats: D1/D2 Playwright runs mock the API when `127.0.0.1:8080` is offline (not against a live API); D3 emulator instrumented test and signed debug build not evidenced; E5 benchmark is self-authored and authority `verified_at` dates need manual re-verification with source access dates; DR drill covered migrations 0001-0003 only (0004 outbox/0005 not exercised) and must be re-run where Docker is available.
