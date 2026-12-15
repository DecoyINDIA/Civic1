# Changelog

All notable changes to Civic1 are documented in this file.

## [0.2.0-pilot-rc1] - 2026-12-15
### Fixed
- Level B (official email) submissions no longer claim delivery at confirmation time. `confirm-submit` now enqueues the official-email packet in the transactional outbox (same DB transaction) and reports `queued`; the new `civic1-outbox-worker` binary marks the grievance `delivered_but_unacknowledged` or `submission_failed` (ADR-006, migration `0006`).
- Admin console defaulted to `http://127.0.0.1:8000` and had no API proxy; it now uses the same-origin `/api/v1` rewrite like the citizen app.
- Staging compose: removed the Postgres `initdb` migration mount that collided with the API's `sqlx` migrator, replaced unavailable MinIO images with RustFS + bucket bootstrap, renamed `JWT_SIGNING_KEY` to `JWT_KEYS`, and runs the outbox worker by default.
- Docker build images bumped to Rust 1.92 (dependencies need >= 1.89) with `--locked`; the worker image now runs a real binary instead of a placeholder.
- Android CI/justfile/Makefile used task names that no longer exist after build flavors; `gradlew` is now executable in git.
- `persistence.rs` failed in CI without object-store configuration.

### Added
- Email OTP over SMTP with per-channel provider routing; phone OTP fails closed with a generic `503` until a DLT SMS transport is configured (ADR-007). Citizen web defaults to email sign-in.
- Identifier normalization and validation for OTP request/verify (rejects malformed values, unknown channels and header injection).
- `infra/docker/Dockerfile.web`, `infra/docker/Dockerfile.admin`, `.dockerignore`, Caddy `edge` profile in the staging compose file, `start` scripts for both Next.js apps.
- Tests: `official_email_outbox.rs`, `email_otp.rs`, `outbox_postgres.rs`.

### Security
- `lettre` 0.11.26 (RUSTSEC-2026-0665..0669), `serde_json` 1.0.157, `postcss` override (`npm audit` 0 for web and admin), unused Android `RECORD_AUDIO` permission removed.

## [0.1.0-pilot-foundation] - 2026-11-28
### Added
- Initialized canonical Civic1 monorepo structure on `main`.
- Added verified Bhubaneswar, Odisha Authority Registry (`datasets/authorities/bhubaneswar_odisha_authorities.json`), Geospatial Jurisdiction rules (`datasets/jurisdictions/bhubaneswar_zones.json`), and extensible Grievance Categories (`datasets/categories/grievance_categories.json`).
- Added canonical OpenAPI 3.1 specification (`packages/contracts/openapi.yaml`), WCAG 2.2 AA design tokens (`packages/design-tokens/tokens.json`), and English/Hindi/Odia localization bundles (`packages/localization/`).
- Added normalized PostgreSQL + PostGIS database migration (`backend/migrations/0001_initial_schema.sql`).
- Implemented canonical Rust/Axum modular monolith workspace (`backend/`) and zero-dependency executable Python 3 reference runtime (`backend/runtime_py/`) with 21-state grievance state machine, hybrid classifier, geospatial jurisdiction router, duplicate detector, PII/emergency detector, and submission adapter framework.
- Implemented Native Android (Kotlin/Jetpack Compose/Room/WorkManager) project structure (`apps/android/`), Responsive Citizen Web App (`apps/web/`), and RBAC Admin Dashboard (`apps/admin/`).
- Added comprehensive automated test suites (`tests/`), CI/CD workflows (`.github/workflows/`), Docker Compose stack (`infrastructure/`), and complete `docs/` suite including independent multi-agent verification reports.

### Fixed & Verified (2026-11-28 Hardening & Verification Pass)
- **Python Reference Runtime (`backend/runtime_py/`):** Fixed IDOR and evidence persistence (`content_blob`, magic-byte & PDF active-content validation), enforced `JWT_SIGNING_KEY` outside dev/test, added 5-attempt OTP lockout (`MAX_OTP_ATTEMPTS = 5`), gated `dev_test_otp` on dev mode, added DPDP grievance PII redaction & coordinate rounding on account deletion, persisted `idempotency_keys` in SQLite, restricted CORS via `CIVIC1_CORS_ORIGINS`, added `GET/PATCH /v1/profile` & `audit_events` parity, and closed SQLite connections cleanly in backup/restore (`31/31 pytest` passing).
- **Rust Workspace (`backend/`):** Completed all 21 `GrievanceStatus` transitions, domain classifier/geospatial router, Level B/C/D/E integration adapters, and full OpenAPI `/v1/*` Axum router with CSPRNG OTP, 5-attempt lockout (`429 otp_locked`), `POST /v1/grievances/:id/evidence`, and `audit_events` parity (`9/9 cargo test`, 0 `clippy` warnings).
- **Web & Admin (`apps/web/`, `apps/admin/`):** Built full 5-tab Next.js Citizen Web App (`en`/`hi`/`or`, WCAG 2.2 AA) and RBAC Admin Console, fixed DOM XSS in `civic1-citizen-web.html`, and reconciled `packages/contracts/openapi.yaml` (`typecheck`, `lint`, `build`, and `test_web_assets.mjs` passing).
- **Android (`apps/android/`):** Completed Jetpack Compose 5-tab UI, Room DB, Retrofit API, WorkManager sync, and `en`/`hi`/`or` localization (`gradlew.bat test --console=plain` passing: 6/6 debug & release JVM unit tests).
- **Infrastructure (`infrastructure/docker-compose.yml`):** Removed obsolete `version: "3.9"` (`docker compose config -q` passing).
