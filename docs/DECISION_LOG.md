# Architecture & Engineering Decision Log (ADRs)

## ADR-001: Modular Monolith Baseline (Rust/Axum + PostgreSQL/PostGIS)
- **Status:** Accepted
- **Decision:** Adopt a modular monolith in `backend/` with explicit domain boundaries (`domain`, `api`, `integrations`, `workers`) backed by PostgreSQL 16 + PostGIS and PostgreSQL-backed transactional outbox jobs, avoiding premature microservices.

## ADR-002: Zero-Dependency Python 3 Executable Reference Runtime for Offline Verification
- **Status:** Accepted (Environmental Adaptation)
- **Context:** The build sandbox has `python3 3.11.2`, `node 18.20.4`, `git 2.39.5`, and `openjdk 17.0.21` installed, while `rustc`, `cargo`, `gradle`, `javac`, `ANDROID_SDK`, `docker`, `psql`, and outbound internet/package installation are disabled.
- **Decision:** Maintain the canonical Rust/Axum, Kotlin/Compose Android, and Next.js Web/Admin source workspaces AND implement a 100% deterministic, zero-dependency Python 3 reference runtime (`backend/runtime_py/`) + full automated test suites (`tests/`) so every critical domain rule (21-state machine, hybrid classifier, Bhubaneswar >=95% routing benchmark, public/private isolation, PII redaction, emergency handling, adapter idempotency, and HTTP API) is genuinely executed and verified right now without fabricating Rust/Android build results.

## ADR-003: Honest Government Capability Levels (Zero Fabricated Level-A APIs)
- **Status:** Accepted
- **Decision:** Verified research confirms that CPGRAMS, Odisha Jana Sunani, BMC SUJOG PGR, WATCO, TPCODL, NHAI Rajmargyatra, RailMadad, and NCH do not expose open public third-party submission APIs. All pilot authorities are strictly configured at Level B (verified official email) or Level C (assisted portal submission without bypassing login/CAPTCHA). Official acknowledgements are never fabricated.

## ADR-004: Public Location Rounding (~150m) & Mandatory Private Default for Sensitive Categories
- **Status:** Accepted
- **Decision:** Public feeds and map queries round coordinates to 3 decimal places (~110–150m) and serve PII-redacted text. Healthcare, personal administration, billing/meter disputes, and unclassified grievances default strictly to `private` and cannot be force-published to public feeds.
