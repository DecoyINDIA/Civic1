# Production Readiness Classification Report

_Last updated: 2026-12-15 (WP-G1)._

- **Current Readiness Classification:** **Closed-Pilot Release Candidate, Locally Verified (NOT approved for public launch / NOT Nationwide-Ready)**
- **Supported Geographical Coverage:** **Bhubaneswar, Odisha (Pilot Verified)** + nationwide assisted guidance for Indian Railways (RailMadad), National Consumer Helpline (INGRAM), and CPGRAMS. Out-of-pilot locations are explicitly disclosed as unsupported.
- **Supported Government Integrations:** Level B (Official Email via transactional outbox + `civic1-outbox-worker`: BMC `grievance@bmc.gov.in`, TPCODL) and Level C (Assisted Portal: SUJOG PGR, WATCO, NHAI Rajmargyatra, Odisha Jana Sunani, BDA/Bhubaneswar Me, CPGRAMS, RailMadad, NCH). **Zero Level A (Direct API) integrations are claimed.**
- **Verified Local Engineering Baseline (2026-12-15):**
  - Rust workspace: `cargo test --workspace` 57/57 (incl. live PostGIS persistence and outbox tests), `clippy -D warnings` 0, `fmt --check` clean.
  - Python reference oracle: `pytest` 45/45.
  - Citizen Web (9/9 pages) & Admin (4/4 pages) `typecheck`/`lint`/`build`; Playwright + axe 33/33 (0 serious/critical WCAG violations); `npm audit` 0.
  - Android: `testLocalDebugUnitTest testProdReleaseUnitTest lintProdRelease assembleProdRelease` BUILD SUCCESSFUL.
  - Docker images for API, worker, web and admin build; staging compose config validates (with and without the Caddy `edge` profile).
  - Release-mode end-to-end run (local PostGIS, RustFS S3, ClamAV, local SMTP catcher): email OTP sign-in → report → routing to BMC → clean evidence upload → citizen confirmation → `queued` → worker delivery → exactly one packet email captured; no real email sent.
- **Mandatory Gates Remaining Before Public Launch:**
  - **Hosting:** cloud account, domain/DNS, TLS edge, managed Postgres+PostGIS, managed S3-compatible storage, secrets (`JWT_KEYS`, DB, S3, SMTP).
  - **Messaging:** production SMTP relay with SPF/DKIM/DMARC; DLT SMS provider for phone OTP (optional — email OTP works without it).
  - **G2 / G8 (Device UX):** Android device/TalkBack audit and native Odia/Hindi review.
  - **G5 / G10 (Security & Legal):** external penetration test, qualified Indian DPDP/IT Act legal review, license selection, Google Play Console + keystore, authority outreach for Level B email.
  - **G11 (External Sign-Off):** independent human review of WP-G1 and staging.
