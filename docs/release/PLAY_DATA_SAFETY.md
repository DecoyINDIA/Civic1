# Civic1 — Google Play Data Safety Form Specification

**Package / Application ID:** `in.xolver.civic1` (`prod` flavor)  
**Target SDK / Min SDK:** `34` / `24`  
**Pilot Geography:** Bhubaneswar, Odisha, India (Closed Pilot)  
**External Gate Status:** `PENDING_PLAY_CONSOLE_AND_KEYSTORE` (Google Play Console account, service account JSON, and release signing keystore custody are human-owned external gates per [`docs/EXECUTION_PLAN.md`](../EXECUTION_PLAN.md) §6).

This document maps the exact Google Play Console **Data Safety** form answers to verified permissions and data flows in `apps/android/`.

---

## 1. Overview & Security Practices

| Play Console Question | Answer | Grounding in Codebase |
|---|---|---|
| Does your app collect or share any of the required user data types? | **Yes** (collects) | Location, Photos, Phone/OTP identifier, and local/API operational records. |
| Is all of the user data collected by your app encrypted in transit? | **Yes** | `prod` flavor sets `API_BASE_URL = "https://api.civic1.in"` (`apps/android/app/build.gradle.kts`). |
| Do you provide a way for users to request that their data be deleted? | **Yes** | `Civic1ApiService.deleteAccount()` and `exportUserData()` (`apps/android/app/src/main/java/in/xolver/civic1/data/remote/Civic1ApiService.kt`), plus DPDP Act 2023 grievance officer flow. |
| Does your app sell user data or share it with third-party advertisers/data brokers? | **No** | No ad SDKs, analytics SDKs, or third-party tracking libraries exist in `apps/android/app/build.gradle.kts`. |
| Independent security review badge | **Not yet claimed** | Pending external pen-test (WP-F1 / §6). |

---

## 2. Declared Android Permissions Audit

From `apps/android/app/src/main/AndroidManifest.xml`:

| Permission | Used in Code? | Grounding |
|---|---|---|
| `INTERNET` | Yes | `OkHttpCivic1ApiService` (`Civic1ApiService.kt`) |
| `ACCESS_FINE_LOCATION` | Yes | `AndroidLocationProvider` (`LocationProvider.kt`) |
| `ACCESS_COARSE_LOCATION` | Yes | `AndroidLocationProvider` (`LocationProvider.kt`) |
| `CAMERA` | Yes | CameraX `CameraCaptureCard` (`CameraCaptureCard.kt`) |
| `POST_NOTIFICATIONS` | Yes | Grievance status notifications |
| `RECORD_AUDIO` | **Declared, not currently wired** | Present in `AndroidManifest.xml` line 8; no `MediaRecorder`/audio capture in `apps/android/app/src/main/java`. Remove before Play submission unless voice reporting is enabled and disclosed. |

---

## 3. Data Types Collected & Purposes

### 3.1 Location
- **Play Category:** Location → **Approximate location** and **Precise location**
- **Collected:** Yes (optional — if denied, `AndroidLocationProvider.getCurrentCoordinates()` returns `null` and the app falls back to the Bhubaneswar pilot center).
- **Shared:** Not shared with third parties for advertising or analytics. Coordinates are transmitted to the Civic1 API (`/v1/jurisdictions/resolve`, `/v1/grievances`) to route the grievance to the responsible municipal/utility authority only after explicit citizen confirmation. Public issue feeds apply DPDP coordinate rounding (~200m).
- **Ephemeral:** No (stored on-device in Room `Civic1Database` while queued offline and on the backend with the grievance record).
- **Purposes:** App functionality (jurisdiction resolution, map pin placement, civic routing).

### 3.2 Photos and Videos
- **Play Category:** Photos and videos → **Photos**
- **Collected:** Yes (optional — captured via CameraX in `CameraCaptureCard.kt` as grievance evidence).
- **Shared:** Not shared with third-party advertisers. Uploaded to Civic1 API private evidence storage; server-side pipeline strips EXIF metadata and scans with ClamAV before storage.
- **Ephemeral:** No (stored locally until synced by `GrievanceSyncWorker`, then stored in private evidence storage subject to retention policy).
- **Purposes:** App functionality (visual evidence for civic grievance resolution).

### 3.3 Personal Info (Phone / OTP & Profile)
- **Play Category:** Personal info → **Phone number** (and optional **Name** / `display_name`)
- **Collected:** Yes (required for authenticated submission via `/v1/auth/otp/request` and `/v1/auth/otp/verify`).
- **Shared:** Not shared with third parties for marketing. Sent only to the configured OTP delivery provider for authentication and retained in the Civic1 identity store separated from public grievance feeds (DPDP separation).
- **Ephemeral:** No (account-scoped; deletable via `deleteAccount()`).
- **Purposes:** Account management, user authentication, fraud prevention & rate limiting.

### 3.4 App Activity & Diagnostics
- **Play Category:** App info and performance / App activity
- **Third-Party Crash/Analytics SDKs:** **None** (`apps/android/app/build.gradle.kts` contains no Firebase, Crashlytics, or third-party analytics dependencies).
- **On-Device Operational State:** Offline grievance drafts are queued in Room (`Civic1Database`) and synced via `GrievanceSyncWorker` (bounded retries, `MAX_RETRY_ATTEMPTS = 5`, `Idempotency-Key` header).
- **Server-Side Operational Logs:** API request/health telemetry is PII-scrubbed; no device advertising ID (`AD_ID`) is collected.

---

## 4. Pre-Submission Checklist (Human Gate)

1. Confirm `RECORD_AUDIO` disposition in `AndroidManifest.xml` before generating the Play submission AAB.
2. Host final Counsel-approved Privacy Policy URL at `https://civic1.in/privacy` (linked in Play Console Store Listing & Data Safety form).
3. Complete Play Console Data Safety questionnaire using Section 1 & Section 3 above (`PENDING_PLAY_CONSOLE_AND_KEYSTORE`).
