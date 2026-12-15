# Known Limitations & Environmental Blockers

_Last updated: 2026-12-15 (WP-G1)._

1. **No live deployment yet:** The API, outbox worker, web and admin images build and run locally, and a release-mode end-to-end run passed against local PostGIS, an S3-compatible store (RustFS), ClamAV and a local SMTP catcher. Nothing has been deployed to a cloud host, domain, or TLS edge. Staging `k6` load tests and a live backup/restore drill on hosted infrastructure have not run.
2. **Phone (SMS) OTP is unavailable:** India requires a DLT-registered SMS sender. Until `CIVIC1_SMS_*` points at a live DLT transport, `phone_otp` returns `503 otp_delivery_unavailable`; citizens sign in with email OTP, which needs a production SMTP relay (`SMTP_HOST`, `SMTP_FROM_ADDRESS`, credentials).
3. **Level B emails go to real government inboxes:** With real SMTP configured, each confirmed Level B report (e.g. BMC `grievance@bmc.gov.in`, TPCODL) sends an email. Sender reputation (SPF/DKIM/DMARC), authority consent/outreach, and volume limits must be settled before public launch. "Delivered" means accepted by our relay, not acknowledged by the authority.
4. **Zero Level-A Government APIs Authorized:** Official Indian/Odisha portals (CPGRAMS, Jana Sunani, BMC SUJOG, WATCO, TPCODL, NHAI, RailMadad, NCH) do not provide open third-party submission APIs. Level B (official email) and Level C (assisted portal) fallbacks are implemented; zero official reference IDs are fabricated.
5. **Geographic Scope:** Verified authority & road-ownership routing covers **Bhubaneswar, Odisha** only (plus nationwide Railways/Consumer/CPGRAMS assisted guidance). Nationwide municipal coverage is NOT claimed.
6. **Android device verification:** JVM unit tests, lint and an R8 `prodRelease` build pass, but emulator/physical-device, TalkBack, and cold-start (<3s) checks have not run, and there is no Play signing keystore.
7. **Observability:** `infra/observability/prometheus.yml` still targets MinIO-style metrics and must be retargeted to the chosen object store.
8. **Python oracle divergence:** `tools/reference_py/` still models Level B as immediately `delivered_unacknowledged` (see ADR-006); it is a frozen test oracle, not a runtime.
9. **Dependency advisories:** `cargo audit` still lists `rsa` and `libsqlite3-sys` (lockfile-only via `sqlx` features not compiled into the binaries) and unmaintained-crate warnings (e.g. `chrono` transitive). `npm audit` is clean for web and admin.
10. **External Approvals Pending (Gate G10):** Qualified Indian legal review (DPDP Act 2023 / Rules 2025, IT Act), license selection (no `LICENSE` file), external penetration test, Google Play Console + keystore, production cloud credentials, and native Hindi/Odia review are required before public release.
