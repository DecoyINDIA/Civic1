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
