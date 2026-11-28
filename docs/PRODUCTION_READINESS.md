# Production Readiness Classification Report

- **Current Readiness Classification:** **Pre-Pilot Engineering Foundation & Locally Verified Multi-Platform Build (NOT Production-Ready / NOT Nationwide-Ready)**
- **Supported Geographical Coverage:** **Bhubaneswar, Odisha (Pilot Verified)** + nationwide assisted guidance for Indian Railways (RailMadad), National Consumer Helpline (INGRAM), and CPGRAMS. Out-of-pilot locations are explicitly disclosed as unsupported.
- **Supported Government Integrations:** Level B (Official Email: BMC `grievance@bmc.gov.in`, TPCODL `customercare@tpcentralodisha.com`) and Level C (Assisted Portal: SUJOG PGR, WATCO, NHAI Rajmargyatra, Odisha Jana Sunani, BDA/Bhubaneswar Me, CPGRAMS, RailMadad, NCH). **Zero Level A (Direct API) integrations are claimed.**
- **Verified Local Engineering Baseline:**
  - Python reference runtime (`31/31 pytest` incl. security, DPDP, 20/20 routing, recovery, e2e).
  - Rust workspace (`9/9 cargo test`, `0` clippy warnings).
  - Citizen Web App & RBAC Admin Console (`typecheck`, `lint`, `build`, `test_web_assets.mjs`).
  - Android Compose App (`6/6` debug & release JVM unit tests via Gradle 8.13).
- **Mandatory Gates Remaining Before Pilot Launch:**
  - **G1 / G7 / G9 (Staging & Persistence):** Wire `backend/api` to live PostgreSQL/PostGIS (`SQLx`), run staging load tests, and execute live Postgres/S3 backup-restore drill.
  - **G2 / G8 (Device UX):** Run Android instrumented/device tests, TalkBack audit, and native Odia/Hindi usability review.
  - **G5 / G10 (Security & Legal):** External penetration test, S3 malware scanning, qualified Indian DPDP legal review, license selection, Google Play keystore, and production credentials.
  - **G11 (External Sign-Off):** Independent human sign-off on staging and legal/security deliverables.
