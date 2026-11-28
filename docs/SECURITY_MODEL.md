# Security Model & Threat Controls

Aligned with OWASP ASVS, MASVS, and API Security Top 10:
- **Authentication:** Mobile OTP, Email OTP, Google Sign-In, Passkeys; **no Aadhaar required** for standard registration.
- **Authorization:** Strict object-level authorization (`reporter_user_id == requester` for private grievances) and RBAC (`citizen`, `moderator`, `registry_admin`, `super_admin`).
- **Evidence Protection:** Private S3 bucket for originals; public bucket receives EXIF-stripped, PII-redacted copies only after automated/human check.
- **Secret Hygiene:** Zero hardcoded secrets; `.env` ignored; Android Keystore for client tokens; Gitleaks CI workflow.
- **Abuse Controls:** Rate limits, idempotency keys preventing duplicate official submissions, immutable `audit_events` for all admin/privacy actions.
