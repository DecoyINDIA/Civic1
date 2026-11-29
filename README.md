# Civic1

> **One citizen. One application. Any grievance. The right authority.**

Civic1 is an independent, politically neutral, B2C-first citizen grievance and civic accountability platform for India, published by **Xolver**. Civic1 simplifies reporting public infrastructure, municipal, utility, and public service grievances without requiring citizens to know government hierarchies or departmental boundaries.

**Affiliation Disclosure:** Civic1 is an independent platform. It is not affiliated with, endorsed by, or authorized to represent any Central, State, or Municipal government body unless explicitly documented in [`docs/GOVERNMENT_INTEGRATION_MATRIX.md`](docs/GOVERNMENT_INTEGRATION_MATRIX.md).

## Current Scope & Release Classification
- **Initial Pilot Geography:** Bhubaneswar, Odisha (Municipal wards, NH-16 corridor, WATCO water, TPCODL electricity, BDA planning, Odisha Jana Sunani & CPGRAMS assisted workflows).
- **Platform Architecture:**
  - `apps/android/`: Native Android (Kotlin, Jetpack Compose, Material 3, Room, WorkManager; Hilt and CameraX planned for Wave 4 / WP-D3).
  - `apps/web/`: Responsive Citizen Web Application (TypeScript/Next.js + standalone offline-verifiable client).
  - `apps/admin/`: Secure RBAC Administrative & Moderation Console.
  - `backend/`: Canonical Rust/Axum/SQLx/PostGIS modular monolith + zero-dependency Python 3 reference runtime (`backend/runtime_py/`) for deterministic local verification.
  - `datasets/`: Version-controlled Authority Registry, Bhubaneswar Geospatial Jurisdictions, and Grievance Categories.
  - `packages/`: Canonical OpenAPI 3.1 contracts (`contracts/openapi.yaml`), WCAG 2.2 AA design tokens (`design-tokens/tokens.json`), and English/Hindi/Odia localization bundles (`localization/`).

## Quick Verification (Local Suites)
```bash
# Python reference runtime & security/e2e suite (31 tests)
uv run --with-requirements requirements.txt pytest tests -v --tb=short

# Rust workspace tests & clippy
cargo test --workspace --manifest-path backend/Cargo.toml
cargo clippy --workspace --all-targets --manifest-path backend/Cargo.toml -- -D warnings

# Web & Admin accessibility/i18n + Next.js checks
node tests/web/test_web_assets.mjs

# Android JVM unit tests (Windows)
apps/android/gradlew.bat -p apps/android test --console=plain
```

## Key Documentation
- [`docs/MASTER_DEVELOPMENT_MANDATE.md`](docs/MASTER_DEVELOPMENT_MANDATE.md) — Canonical product & engineering mandate
- [`docs/PRODUCT_REQUIREMENTS.md`](docs/PRODUCT_REQUIREMENTS.md) — Product Requirements Document (PRD), personas, scope, and metrics
- [`docs/product/TRACEABILITY.md`](docs/product/TRACEABILITY.md) — Requirements-to-code-to-test-to-gate traceability matrix
- [`docs/DEVELOPMENT_LEDGER.md`](docs/DEVELOPMENT_LEDGER.md) — Persistent work package ledger & verification evidence
- [`docs/DECISION_LOG.md`](docs/DECISION_LOG.md) — Architecture Decision Records (ADRs)
- [`docs/GOVERNMENT_INTEGRATION_MATRIX.md`](docs/GOVERNMENT_INTEGRATION_MATRIX.md) — Verified official portal research & capability levels
- [`docs/PRODUCTION_READINESS.md`](docs/PRODUCTION_READINESS.md) — Release Gate G0–G11 assessment
- [`docs/KNOWN_LIMITATIONS.md`](docs/KNOWN_LIMITATIONS.md) — Environmental blockers & external dependencies

*Licensing notice: No open-source or commercial license is published in this repository without explicit owner authorization from Xolver.*
