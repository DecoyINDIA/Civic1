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

## ADR-006 — Post-review remediation of release-gate claims (2026-11-29)
- **Decision:** Independent validation found local pass but unconfirmed CI/Postgres evidence, fmt drift, and a broken `verify` Android target. These were fixed; G1 is restated as "PASS (Local) / CI-UNCONFIRMED". Postgres integration tests fail when `CI` is set without `DATABASE_URL`.
- **Open:** live-API Playwright run, Android emulator test, authority contact re-verification, DR drill re-run with migrations 0001-0005 (needs Docker).
