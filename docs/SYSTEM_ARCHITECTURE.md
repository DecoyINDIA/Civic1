# System Architecture

Civic1 is structured as a modular monolith with strict domain boundaries:
1. **Clients:** Native Android (`apps/android/` — Kotlin, Jetpack Compose, Room offline cache, WorkManager sync), Responsive Citizen Web (`apps/web/`), and RBAC Admin Console (`apps/admin/`).
2. **Backend (`backend/`):**
   - Canonical Rust/Axum/SQLx/PostGIS workspace (`domain`, `api`, `integrations`, `workers`).
   - Executable Python 3 reference runtime (`backend/runtime_py/`) implementing the exact same domain state machine, hybrid classifier, geospatial jurisdiction router, duplicate detector, PII/emergency engine, and submission adapters.
3. **Data & Geospatial Layer:** PostgreSQL 16 + PostGIS (`backend/migrations/0001_initial_schema.sql`, 26 normalized tables) + versioned JSON registries (`datasets/`).
4. **Submission Reliability:** Explicit citizen confirmation gate -> idempotency key -> PostgreSQL transactional outbox -> bounded retries (max 5) -> honest capability-level adapter execution.
