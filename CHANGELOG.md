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
