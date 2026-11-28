# Production Release Gates Checklist (G0–G11)

| Gate | Name | Status | Evidence / Blocker |
| :--- | :--- | :--- | :--- |
| **G0** | Requirements & Architecture | **PASS** | All 34 docs, ADRs, threat model, integration matrix, and ledger complete. |
| **G1** | Engineering Foundation | **PARTIAL** | Python reference runtime + 15 tests pass; Rust/Android/Web native builds & live Postgres migration blocked by offline VM missing toolchains. |
| **G2** | Product Completeness | **PARTIAL** | Core backend engines & standalone web UI implemented; full Android Compose screens and Next.js production build pending SDK/internet. |
| **G3** | Routing Reliability | **PASS (Pilot Benchmark)** | 20/20 (100% >= 95%) accuracy on Bhubaneswar pilot benchmark (BMC, NHAI NH-16, Odisha PWD, WATCO, TPCODL, BDA, Jana Sunani, RailMadad, NCH) + explicit out-of-pilot disclosure. |
| **G4** | Submission Integrity | **PASS (Reference Runtime)** | Zero fabricated Level-A APIs or official IDs; explicit citizen confirmation gate; idempotency duplicate prevention; internal vs. official status separation verified in tests. |
| **G5** | Security | **PARTIAL** | Private isolation, RBAC design, secret hygiene, and threat model verified; independent pen-test & live S3 malware scanner pending staging. |
| **G6** | Privacy | **PASS (Core Controls)** | Strict public/private separation, PII redaction, ~150m public coordinate rounding, DPDP consent/export/deletion verified in automated tests. |
| **G7** | Performance | **BLOCKED (Env)** | Local Python API <10ms; production Rust/PostGIS p95 (<500ms) and mid-range Android startup (<3s) require target build/load environment. |
| **G8** | Accessibility | **PARTIAL** | WCAG 2.2 AA tokens (>=4.5:1 contrast, 48dp touch targets), semantic HTML, en/hi/or bundles implemented; TalkBack device audit pending Android build. |
| **G9** | Operational Reliability | **PARTIAL** | Docker Compose, CI/CD, runbooks, and DR plan authored; live monitoring/alerting and tested restore drill pending staging infrastructure. |
| **G10** | Legal & Release Readiness | **BLOCKED (External)** | Requires qualified Indian legal review (DPDP Act 2023/Rules 2025, IT Act), Xolver license choice, Google Play keystore, and production credentials. |
| **G11** | Independent Final Verification | **PENDING** | Automated self-audit complete; requires independent human/multi-model reviewers (Agents B–E). |
