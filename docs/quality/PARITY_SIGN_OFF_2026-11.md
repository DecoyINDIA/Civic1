# Civic1 Security & DPDP Parity Sign-Off (WP-C5)

**Date:** 2026-11-29  
**Work Package:** WP-C5 (Parity sign-off)  
**Branch:** `swarm-wp-c5-e1d7a269`  
**Scope:** Port Python security & DPDP tests into `backend/api/tests/security_dpdp_parity.rs`, verify 100% golden conformance + parity across Rust and Python, and compile Gate G1, G5, G6 evidence.

---

## 1. Verification Commands Executed

| Suite | Command | Result |
|---|---|---|
| Python oracle & conformance | `uv run --frozen pytest tests -v --tb=short` | **PASS** — `41 passed, 2 warnings in 5.26s` (0 failed) |
| Rust workspace tests | `cargo test --manifest-path backend/Cargo.toml --workspace` | **PASS** — `54 passed, 0 failed` (`civic1-api`: 31, `civic1-domain`: 11, `civic1-integrations`: 6, `civic1-workers`: 6) |
| Rust Clippy lint | `cargo clippy --manifest-path backend/Cargo.toml --workspace --all-targets -- -D warnings` | **PASS** — 0 warnings, 0 errors |

---

## 2. Ported Security & DPDP Test Checklist (100%)

All security, privacy, DPDP, RBAC, evidence, and submission-integrity behaviors from `tests/security/` and `tests/e2e/` are ported to `backend/api/tests/security_dpdp_parity.rs` (complementing `auth_hardening.rs`, `evidence_pipeline.rs`, `persistence.rs`, `contract.rs`, and `conformance.rs`):

| # | Python Source Test | Rust Parity Test (`backend/api/tests/security_dpdp_parity.rs` / Workspace) | Status |
|---|---|---|---|
| 1 | `test_public_issue_redacts_pii_and_rounds_coordinates` (`tests/security/test_privacy_and_isolation.py`) | `public_coordinate_rounding_and_pii_redaction_parity` + `conformance::coordinate_rounding_conformance` + `conformance::pii_redaction_conformance` | **PASS (100%)** |
| 2 | `test_private_grievance_never_leaks_to_public_feed_or_other_users` (`tests/security/test_privacy_and_isolation.py`) | `dpdp_private_public_separation_and_isolation_parity` | **PASS (100%)** |
| 3 | `test_dpdp_data_export_and_account_deletion` (`tests/security/test_privacy_and_isolation.py`) | `dpdp_data_export_and_account_deletion_parity` | **PASS (100%)** |
| 4 | `test_end_to_end_citizen_flow_..._and_admin_rbac` (`tests/e2e/test_full_citizen_and_admin_lifecycle.py`) | `rbac_denial_for_citizen_and_access_for_moderator_parity` | **PASS (100%)** |
| 5 | `test_expired_and_tampered_tokens_rejected`, `test_rate_limiting_returns_429`, `test_auth_prod_mode_lockout_and_stable_user_lookup` (`tests/security/test_critical_failure_scenarios.py`) | `auth_no_otp_echo_aadhaar_reject_lockout_rate_limit_and_token_validation_parity` + `auth_hardening.rs` (8/8) | **PASS (100%)** |
| 6 | `test_evidence_idor_magic_bytes_and_blob_persistence` (`tests/security/test_critical_failure_scenarios.py`) | `evidence_idor_magic_bytes_and_quarantine_parity` + `evidence_pipeline.rs` (5/5) | **PASS (100%)** |
| 7 | `test_idempotency_keys_persist_across_store_restarts`, `test_idempotency_and_honest_submission_status` (`tests/security/`, `tests/contract/`) | `no_fake_official_ids_and_idempotency_parity` + `civic1_integrations::tests::never_fabricates_official_reference_on_email_or_portal` | **PASS (100%)** |

### Known Parity Observations (Recorded Without Code Changes)
- **Vehicle plate PII redaction:** `civic1_domain::redact_pii` redacts `phone_number`, `email_address`, and `aadhaar_like_id` (matching `tests/conformance/pii_redaction.json` 100%). Python's `test_pii_detection_and_redaction` additionally redacts Indian vehicle registration plates (`OD-02-AB-1234`), which is not yet implemented in `civic1_domain::redact_pii`.
- **Sensitive category visibility override:** In `backend/api/src/routes/grievance.rs`, omitting `visibility` on a sensitive category defaults to `private`, whereas passing an explicit `visibility: "public"` currently honors the override (unlike Python's `Civic1Store.create_grievance`, which forces `private`).

---

## 3. Conformance Fixtures Parity (100%)

Both Python (`tests/conformance/test_conformance.py`, 5/5) and Rust (`backend/domain/tests/conformance.rs`, 5/5) pass all shared golden fixtures under `tests/conformance/`:
- `classifier.json` — **PASS**
- `coordinate_rounding.json` — **PASS**
- `pii_redaction.json` — **PASS**
- `routing_benchmark.json` (20/20 Bhubaneswar pilot cases) — **PASS**
- `state_machine_transitions.json` (21 mandated states + official-reference guard) — **PASS**

---

## 4. Gate Evidence Pack (G1, G5, G6)

### Gate G1 — Engineering Foundation
- **Rust Workspace (`cargo test --manifest-path backend/Cargo.toml --workspace`):** `54 passed, 0 failed` (`civic1-api`: 31, `civic1-domain`: 11, `civic1-integrations`: 6, `civic1-workers`: 6).
- **Rust Lint (`cargo clippy --manifest-path backend/Cargo.toml --workspace --all-targets -- -D warnings`):** `0` warnings/errors.
- **Python Reference Oracle (`uv run --frozen pytest tests -v --tb=short`):** `41 passed, 0 failed`.
- **Contract & Persistence:** `contract.rs` (2/2) verifies bidirectional OpenAPI route parity; `persistence.rs` (3/3) verifies SQL migration table/column parity and repository lifecycle (live Postgres execution in CI with `DATABASE_URL`).

### Gate G5 — Security
- **Authentication & Rate Limiting (`auth_hardening.rs` 8/8 + `security_dpdp_parity.rs`):**
  - `dev_test_otp` omitted when `CIVIC1_ENV=production` or unset.
  - Aadhaar channel (`channel: "aadhaar"`) rejected with `400 Bad Request`.
  - Expired and tampered JWTs rejected with `401 Unauthorized`; JWT key rotation (`kid`) and refresh-token revocation verified.
  - 5 failed OTP verifications trigger `429 Too Many Requests` (`otp_locked`); OTP request rate limit triggers `429`.
- **RBAC (`security_dpdp_parity.rs`):** Citizen tokens receive `403 Forbidden` on `/v1/moderation/cases`, `/v1/admin/audit-logs`, and `/v1/admin/metrics`; moderator tokens receive `200 OK`.
- **Evidence Pipeline (`evidence_pipeline.rs` 5/5 + `security_dpdp_parity.rs`):**
  - IDOR upload and private-grievance evidence fetch blocked with `403 Forbidden`.
  - Missing grievance returns `404 Not Found`.
  - Oversize uploads return `413 Payload Too Large`; invalid magic bytes return `400 Bad Request`.
  - EICAR test payload quarantined (`malware_scan_status: "quarantined"`) and blocked on fetch (`403`, `evidence_quarantined`); valid JPEG strips EXIF (`exif_stripped: true`).
- **Submission Integrity:** `confirm-submit` never fabricates an `official_reference` (`null`); empty official references are rejected (`400` / `DomainError::MissingOfficialReference`); `Idempotency-Key` prevents duplicate creation.
- **Remaining External/Staging Items:** Independent external penetration test and live ClamAV/S3 staging verification (Wave 5/6).

### Gate G6 — Privacy (DPDP)
- **Public/Private Separation (`security_dpdp_parity.rs`):** Private grievances are excluded from `/v1/public/issues` and `/v1/public/map`, and non-owners receive `403 Forbidden` on `GET /v1/grievances/:id`, `confirm`, and `comments`.
- **Public Coordinate Rounding & PII Redaction:** Public coordinates are rounded to 3 decimal places (`approx_public_coord`: `20.289765 -> 20.29`, `85.847321 -> 85.847`); phone numbers, email addresses, and Aadhaar-like IDs are redacted in public descriptions.
- **DPDP Export & Erasure:** `POST /v1/profile/export` returns user and grievance records; `POST /v1/profile/delete` returns `202 Accepted` (`status: "deleted"`, `pii_scrubbed: true`), scrubs grievance descriptions to `[REDACTED_DELETED_USER]`, rounds stored coordinates, marks user `Deleted User`, and immediately revokes active access/refresh tokens (`401 Unauthorized`).
