# Civic1 — Android Staged Rollout Plan (Bhubaneswar Closed Pilot)

**Target Application:** `in.xolver.civic1` (`prod` flavor, `bundleProdRelease`)  
**Scope:** Invite-only closed pilot in Bhubaneswar, Odisha (`PILOT_GEOGRAPHY=bhubaneswar_odisha`)  
**External Gate Status:** `PENDING_PLAY_CONSOLE_AND_KEYSTORE` (Play Console account, tester groups, and release keystore custody are human-owned external gates per [`docs/EXECUTION_PLAN.md`](../EXECUTION_PLAN.md) §6).

---

## 1. Rollout Stages (`5% -> 20% -> 50% -> 100%`)

| Stage | Target Audience / Fraction | Minimum Soak | Entry Gate |
|---|---|---|---|
| **Stage 0: Internal** | Internal QA & engineering team (`internal` track) | 24 hours | Signed `bundleProdRelease` AAB verified; smoke test on physical mid-range Android device |
| **Stage 1: Closed Pilot — 5%** | 5% of Bhubaneswar closed-pilot allowlist | 48 hours | Stage 0 green; backend `prod` `/v1/health` healthy |
| **Stage 2: Closed Pilot — 20%** | 20% of Bhubaneswar closed-pilot allowlist | 48 hours | Stage 1 metrics within thresholds; zero P0/P1 regressions |
| **Stage 3: Closed Pilot — 50%** | 50% of Bhubaneswar closed-pilot allowlist | 72 hours | Stage 2 metrics within thresholds; moderation & outbox queues keeping pace |
| **Stage 4: Closed Pilot — 100%** | 100% of Bhubaneswar closed-pilot allowlist | Ongoing (weekly review) | Stage 3 metrics within thresholds; gate review sign-off |

> Note: "100%" here means 100% of the **Bhubaneswar closed-pilot cohort**, not open nationwide release. Any expansion beyond Bhubaneswar requires a city-specific verified dataset and routing benchmark per `AGENTS.md`.

---

## 2. Quantitative Promotion & Halt Thresholds

Promotion from stage $N$ to $N+1$ requires **all** of the following during the soak window:

| Signal | Promotion Threshold | Immediate Halt / Rollback Trigger |
|---|---|---|
| Crash-free session rate (Play Vitals) | `>= 99.5%` | `< 99.0%` or any reproducible crash in report/OTP flow |
| ANR rate (Play Vitals) | `< 0.47%` | `>= 0.47%` |
| API 5xx error rate (`/v1/*`) | `< 1.0%` | `>= 2.0%` sustained for 15 minutes |
| Offline sync queue (`GrievanceSyncWorker`) failure rate | `< 2.0%` after 5 retries | `>= 5.0%` or silent data loss |
| OTP verification success rate | `>= 95.0%` | `< 90.0%` |
| Jurisdiction routing accuracy (pilot audit) | `>= 95.0%` | `< 95.0%` (pause promotion & fix dataset/rules) |

---

## 3. Halt & Rollback Procedure

1. **Halt Rollout:** In Google Play Console → Release → Closed testing (or via `release-android.yml` `rollout_percentage` update), click **Halt rollout** immediately.
2. **Triage:** Inspect Play Console stack traces (deobfuscated with the `mapping.txt` artifact uploaded by `.github/workflows/release-android.yml`) and backend PII-scrubbed logs.
3. **Remediate or Roll Forward:** Play Store does not downgrade installed APKs/AABs; either re-enable the previous healthy release for new installs or ship a hotfix `versionCode` through `release-android.yml` starting back at Stage 0/1.

---

## 4. CI & Release Parameter Mapping

In `.github/workflows/release-android.yml`:
- `track`: `internal` (Stage 0) or `alpha` / `closed-pilot` (Stages 1–4)
- `rollout_percentage`: `0.05` (5%), `0.20` (20%), `0.50` (50%), `1.00` (100%)
- Signing & Play upload remain gated on `PENDING_PLAY_CONSOLE_AND_KEYSTORE` until human custody is provisioned in GitHub Secrets.
