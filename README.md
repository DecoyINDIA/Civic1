# Civic1

> **One citizen. One application. Any grievance. The right authority.**

Civic1 is an independent, politically neutral, B2C-first citizen grievance and civic accountability platform for India, published by **Xolver**. Civic1 simplifies reporting public infrastructure, municipal, utility, and public service grievances without requiring citizens to know government hierarchies or departmental boundaries.

**Affiliation Disclosure:** Civic1 is an independent platform. It is not affiliated with, endorsed by, or authorized to represent any Central, State, or Municipal government body unless explicitly documented in [`docs/GOVERNMENT_INTEGRATION_MATRIX.md`](docs/GOVERNMENT_INTEGRATION_MATRIX.md).

## Current Scope & Release Classification
- **Initial Pilot Geography:** Bhubaneswar, Odisha (Municipal wards, NH-16 corridor, WATCO water, TPCODL electricity, BDA planning, Odisha Jana Sunani & CPGRAMS assisted workflows).
- **Platform Architecture:**
  - `apps/android/`: Native Android (Kotlin, Jetpack Compose, Material 3, Room, WorkManager, Hilt, CameraX; `local`/`staging`/`prod` flavors).
  - `apps/web/`: Responsive Citizen Web Application (TypeScript/Next.js, IndexedDB offline queue).
  - `apps/admin/`: Secure RBAC Administrative & Moderation Console.
  - `backend/`: Canonical Rust/Axum/SQLx/PostGIS modular monolith (`api`, `domain`, `integrations`, `workers` incl. the `civic1-outbox-worker` binary). The Python reference oracle lives in `tools/reference_py/` (tests only).
  - `datasets/`: Version-controlled Authority Registry, Bhubaneswar Geospatial Jurisdictions, and Grievance Categories.
  - `packages/`: Canonical OpenAPI 3.1 contracts (`contracts/openapi.yaml`), WCAG 2.2 AA design tokens (`design-tokens/tokens.json`), and English/Hindi/Odia localization bundles (`localization/`).

## Quick Verification (Local Suites)
```bash
# Everything (Rust, Python oracle, web, admin, i18n, Android)
just verify

# Rust workspace (57 tests; set DATABASE_URL to also run the live PostGIS tests)
cargo test --workspace --manifest-path backend/Cargo.toml
cargo clippy --workspace --all-targets --manifest-path backend/Cargo.toml -- -D warnings

# Python reference oracle (45 tests)
uv run --frozen pytest

# Web & Admin asset/i18n checks, then Playwright + axe
node tests/web/test_web_assets.mjs

# Android JVM unit tests
apps/android/gradlew -p apps/android testLocalDebugUnitTest
```

Deployment (staging compose stack, images, required secrets): see [`infra/README.md`](infra/README.md) and [`docs/DEPLOYMENT_GUIDE.md`](docs/DEPLOYMENT_GUIDE.md).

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
