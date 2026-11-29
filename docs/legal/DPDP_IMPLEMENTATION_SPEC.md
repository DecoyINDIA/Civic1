> **DRAFT — NOT LEGAL ADVICE.** This specification is a technical implementation mapping and has not been reviewed or approved by qualified Indian legal counsel. All legal text, retention durations, and Grievance Officer details are `PENDING_COUNSEL_SIGN_OFF` under `docs/EXECUTION_PLAN.md` §6 and Gate G10.

# Civic1 DPDP Implementation Specification (WP-F2)

**Status:** `PENDING_COUNSEL_SIGN_OFF`  
**Applicable Law (Target):** Digital Personal Data Protection Act, 2023 (India) & DPDP Rules, 2025  
**Platform Scope:** Independent civic grievance platform by Xolver — **Bhubaneswar, Odisha pilot only**. No Aadhaar collection; no fabricated Level A government API integration.

---

## 1. Consent Capture & Purpose Limitation

| Aspect | Schema / API / UI Surface | Current Implementation | Counsel Sign-Off Status |
|---|---|---|---|
| **Consent Ledger** | `consent_records` (`backend/migrations/0001_initial_schema.sql`) | Stores `user_id`, `purpose`, `policy_version`, `granted`, `granted_at`, `revoked_at`. | `PENDING_COUNSEL_SIGN_OFF` |
| **Authentication & Identity** | `POST /v1/auth/otp/request`, `POST /v1/auth/otp/verify` (`backend/api/src/routes/auth.rs`) & `apps/web/src/components/OtpLoginCard.tsx` | Phone or email OTP only (`phone_otp`, `email_otp`). Explicitly discloses that Aadhaar is never required. | `PENDING_COUNSEL_SIGN_OFF` |
| **Privacy Notice Surface** | Citizen Web `/privacy` (`apps/web/src/app/privacy/page.tsx`) & `docs/PRIVACY_POLICY.md` | Displays draft privacy notice, purpose disclosures, DPDP rights links, retention summary, and Grievance Officer placeholder. | `PENDING_COUNSEL_SIGN_OFF` |
| **Public vs. Private Separation** | `grievances` (`visibility`), `grievance_locations` (`exact_geom` vs. `public_approx_geom`), `evidence` (`private_object_key` vs. `public_redacted_object_key`) | Exact reporter coordinates and unredacted evidence are separated from rounded/redacted public views. | Technical control implemented; policy text `PENDING_COUNSEL_SIGN_OFF` |

---

## 2. Citizen DPDP Rights Flows

### 2.1 Right to Access & Data Portability
- **API Endpoint:** `POST /v1/profile/export` (`backend/api/src/routes/profile.rs::export_profile`)
  - Returns authenticated `user` profile record, reporter `grievances`, and `exported_at` timestamp.
- **Citizen Web UI:**
  - `apps/web/src/app/profile/page.tsx` (`Export My Data (DPDP JSON)` button) — combines remote API export with local IndexedDB offline drafts and locale/accessibility preferences into a downloadable `civic1-dpdp-export.json` file.
  - `apps/web/src/app/privacy/page.tsx` links directly to `/profile`.

### 2.2 Right to Correction / Updation
- **API Endpoints:** `GET /v1/profile`, `PATCH /v1/profile` (`backend/api/src/routes/profile.rs::get_profile`, `patch_profile`)
  - Allows updating `display_name` and `preferred_language` (`en`, `hi`, `or`).
- **Citizen Web UI:** `apps/web/src/app/profile/page.tsx` (`Save Profile` form) and `/privacy` link.

### 2.3 Right to Erasure & Account Deletion
- **API Endpoint:** `POST /v1/profile/delete` (`backend/api/src/routes/profile.rs::delete_profile`)
  - Calls `Repo::delete_user_account(uid)` (`backend/api/src/repo/postgres.rs::delete_user_account`):
    - Marks `users.status = 'deleted'` and scrubs `display_name` to `'Deleted User'`.
    - Scrubs `grievances.original_description` and `public_redacted_description` to `'[REDACTED_DELETED_USER]'`.
    - Rounds `grievance_locations.exact_geom` to `approx_public_coord`.
  - Records an immutable `audit_events` entry (`action = 'dpdp_account_deleted'`) without citizen PII.
- **Citizen Web UI:** `apps/web/src/app/profile/page.tsx` (`Delete Account & Local Data` button) — invokes `POST /v1/profile/delete`, clears IndexedDB offline drafts (`clearOfflineDrafts`), clears local reports (`clearLocalReports`), and clears stored auth tokens (`clearStoredAuth`).
- **Scheduled Post-Deletion Cleanup:** `tools/retention/dpdp_retention.py` purges `user_identities`, `notification_subscriptions`, `notification_deliveries`, marks `data_deletion_requests.status = 'completed'`, and finalizes `users.display_name = 'Deleted User (Purged)'` after `deleted_user_pii_days`.

### 2.4 Right to Grievance Redressal (Grievance Officer Placeholder)
- **Status:** `PENDING_COUNSEL_SIGN_OFF`
- **Designated Grievance Officer Name:** `[GRIEVANCE_OFFICER_NAME_PENDING_COUNSEL_SIGN_OFF]`
- **Designated Contact Email:** `[GRIEVANCE_OFFICER_EMAIL_PENDING_COUNSEL_SIGN_OFF]`
- **Postal / Office Address:** `[DESIGNATED_OFFICE_ADDRESS_PENDING_COUNSEL_SIGN_OFF]`
- **Target Response SLA:** `[RESPONSE_SLA_PENDING_COUNSEL_SIGN_OFF]`
- **Web Surface:** Surfaced on `apps/web/src/app/privacy/page.tsx` with explicit `DRAFT — NOT LEGAL ADVICE` and `PENDING_COUNSEL_SIGN_OFF` notices.

---

## 3. Technical Retention & Erasure Schedules

Implemented in `tools/retention/dpdp_retention.py` (with unit tests in `tools/retention/test_retention.py`). Default mode is `--dry-run`; mutations require `--execute`.

| Data Category | Target Table(s) / Storage | Default Technical Window | CLI Flag / Env Var | Action on `--execute` | Sign-Off |
|---|---|---|---|---|---|
| **Expired OTP Challenges** | `otp_challenges` | `24` hours past `expires_at` | `--expired-otp-hours` / `RETENTION_EXPIRED_OTP_HOURS` | `DELETE` expired challenge rows. | `PENDING_COUNSEL_SIGN_OFF` |
| **Revoked & Expired Sessions** | `auth_sessions` | `30` days past `revoked_at` or `expires_at` | `--revoked-session-days` / `RETENTION_REVOKED_SESSION_DAYS` | `DELETE` revoked/expired session rows. | `PENDING_COUNSEL_SIGN_OFF` |
| **Deleted Citizen PII** | `users`, `user_identities`, `notification_subscriptions`, `notification_deliveries`, `grievances`, `data_deletion_requests` | `30` days past `users.updated_at` where `status IN ('deleted', 'pending_deletion')` | `--deleted-user-pii-days` / `RETENTION_DELETED_USER_PII_DAYS` | Delete `user_identities` and notification rows; redact remaining grievance text; complete `data_deletion_requests`; mark user purged. | `PENDING_COUNSEL_SIGN_OFF` |
| **Quarantined / Failed Evidence** | `evidence` (+ object storage hook) | `14` days past `COALESCE(scanned_at, created_at)` where `malware_scan_status IN ('quarantined', 'scan_failed')` | `--quarantined-evidence-days` / `RETENTION_QUARANTINED_EVIDENCE_DAYS` | Invoke object-store delete hook for `private_object_key` & `public_redacted_object_key`; `DELETE` `evidence` row. | `PENDING_COUNSEL_SIGN_OFF` |
| **Retention Job Audit** | `audit_events` | Immutable operational log | N/A | Records `dpdp_retention_executed` with aggregate counts only (zero citizen PII). | `PENDING_COUNSEL_SIGN_OFF` |

---

## 4. Verification Commands

- Retention unit tests: `pytest tools/retention/test_retention.py`
- Citizen Web checks: `npm --prefix apps/web run typecheck && npm --prefix apps/web run lint && npm --prefix apps/web run build`
