# Architecture & Engineering Decision Log (ADRs)

## ADR-001: Modular Monolith Baseline (Rust/Axum + PostgreSQL/PostGIS)
- **Status:** Accepted
- **Decision:** Adopt a modular monolith in `backend/` with explicit domain boundaries (`domain`, `api`, `integrations`, `workers`) backed by PostgreSQL 16 + PostGIS and PostgreSQL-backed transactional outbox jobs, avoiding premature microservices.

## ADR-002: Dual-Track Rust Canonical Backend + Python 3 Reference Runtime for Deterministic Verification
- **Status:** Accepted
- **Context:** Rapid deterministic verification of domain rules, DPDP redaction, security controls, and Bhubaneswar routing benchmarks benefits from a lightweight executable reference runtime (`backend/runtime_py/`) alongside the canonical Rust/Axum modular monolith (`backend/`).
- **Decision:** Maintain and test both `backend/runtime_py/` (31 `pytest` tests) and the canonical Rust workspace (`backend/domain`, `backend/integrations`, `backend/workers`, `backend/api` — 9 `cargo test` tests, 0 `clippy` warnings), keeping both aligned with `packages/contracts/openapi.yaml`. Note that `backend/api` currently uses an in-memory `RwLock<Store>` pending live PostgreSQL/PostGIS (`SQLx`) wiring in staging.

## ADR-003: Honest Government Capability Levels (Zero Fabricated Level-A APIs)
- **Status:** Accepted
- **Decision:** Verified research confirms that CPGRAMS, Odisha Jana Sunani, BMC SUJOG PGR, WATCO, TPCODL, NHAI Rajmargyatra, RailMadad, and NCH do not expose open public third-party submission APIs. All pilot authorities are strictly configured at Level B (verified official email) or Level C (assisted portal submission without bypassing login/CAPTCHA). Official acknowledgements are never fabricated.

## ADR-004: Public Location Rounding (~150m) & Mandatory Private Default for Sensitive Categories
- **Status:** Accepted
- **Decision:** Public feeds and map queries round coordinates to 3 decimal places (~110–150m) and serve PII-redacted text. Healthcare, personal administration, billing/meter disputes, and unclassified grievances default strictly to `private` and cannot be force-published to public feeds.

## ADR-005: Rust Canonical Backend & Python Frozen as Test Oracle (Supersedes Dual-Track in ADR-002)
- **Status:** Accepted
- **Context:** Maintaining two active backend runtimes in `backend/` risked behavioral drift and duplicated Phase C persistence/auth/outbox work. Decision Q1 selected Rust (`backend/api`, `backend/domain`, `backend/integrations`, `backend/workers`) as the single canonical backend.
- **Decision:** Freeze the Python reference runtime at `tools/reference_py/` as a non-production test oracle. Shared domain behavior (20-case Bhubaneswar/Odisha routing benchmark, 21-state machine transitions, PII redaction, public coordinate rounding, and deterministic classification/emergency detection) is specified in language-agnostic golden fixtures under `tests/conformance/*.json` and verified against both `tools/reference_py/` (`pytest`) and `civic1-domain` (`cargo test --workspace`). New production features and Phase C persistence/auth/evidence/outbox work target Rust only.

## ADR-006: Level B Submissions Are Queued Through the Transactional Outbox, Never Reported as Delivered by the API
- **Status:** Accepted (WP-G1, 2026-12-15)
- **Context:** `POST /v1/grievances/:id/confirm-submit` marked Level B (official email) grievances `delivered_but_unacknowledged` immediately, although no email was ever enqueued or sent. That told citizens a delivery had happened when it had not.
- **Decision:** For Level B, the API builds the official-email packet (citizen-confirmed description, citizen-reported pin, SHA-256 hashes of malware-clean evidence, idempotency key) and inserts an `outbox_items` row in the same database transaction as the `submission_attempts` row (`queued`) and the `submission_attempted` status transition. Only the `civic1-outbox-worker` binary changes the grievance, to `delivered_but_unacknowledged` after the SMTP relay accepts the message, or to `submission_failed` after dead-lettering. Migration `0006` widens the `submission_attempts.status` check to the statuses the code writes. "Delivered" means accepted by our SMTP relay; it never implies an official acknowledgement or grievance ID.
- **Consequence:** Once real SMTP credentials are configured, confirmed Level B reports send real email to government addresses (e.g. `grievance@bmc.gov.in`). The frozen Python oracle (`tools/reference_py/`) still models the old immediate `delivered_unacknowledged` behaviour for Level B; it is a test oracle only and this divergence is accepted.

## ADR-007: Email OTP Over SMTP With Per-Channel Routing; Phone OTP Fails Closed Until a DLT SMS Transport Exists
- **Status:** Accepted (WP-G1, 2026-12-15)
- **Decision:** Production builds select OTP providers per channel: `email_otp` uses `EmailOtpProvider` (enabled when both `SMTP_HOST` and `SMTP_FROM_ADDRESS` are set), `phone_otp` uses the SMS provider only when `CIVIC1_SMS_*` is configured. Startup fails if neither is available. Identifiers are normalized (emails lower-cased, phone separators stripped) and validated before hashing or sending; malformed identifiers and unknown channels return `400`. Delivery failures are logged server-side and returned to the citizen as a generic `503 otp_delivery_unavailable` without provider details. The citizen web app defaults to email sign-in.

## ADR-008: Same-Origin API Proxy for Web/Admin and RustFS in the Staging Stack
- **Status:** Accepted (WP-G1, 2026-12-15)
- **Decision:** Both Next.js apps call `/api/v1/*`, rewritten to `CIVIC1_API_INTERNAL_URL` (resolved at image build time), so the API needs no CORS for browser clients. The admin console no longer defaults to `http://127.0.0.1:8000`. Because MinIO community images are no longer published, the staging compose stack uses `rustfs/rustfs` (S3-compatible) plus an `amazon/aws-cli` bucket bootstrap; production should use a managed S3-compatible service. Database migrations are owned solely by the API's embedded `sqlx` migrator (the conflicting Postgres `initdb` mount was removed).
