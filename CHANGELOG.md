# Changelog

All notable changes to Civic1 are documented in this file.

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
