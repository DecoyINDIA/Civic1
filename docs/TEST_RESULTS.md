# Automated Test Execution Evidence (2026-11-28 — Multi-Agent Verification)

## 1. Python Reference Runtime & Security/E2E Suite
```bash
uv run --with-requirements requirements.txt pytest tests -v --tb=short
```
- **Result:** **31 passed, 0 failed** (verified in 3.00s–3.14s after final #27 edits).
- **Breakdown:**
  - `tests/unit/` (13 passed): 21-state machine, classifier, PII/emergency detection, transliteration, official submission/escalation packets, outbox retries & circuit breaker, staleness detector, Prometheus metrics & AI cost-cap fallback.
  - `tests/contract/` (5 passed): OpenAPI 3.1 parity, verified HTTP authority sources, duplicate detection (public-only), HTTP API endpoints, idempotency & honest submission status.
  - `tests/integration/` (2 passed): Bhubaneswar pilot routing benchmark (**20/20 = 100%**, >=95% Gate G3 target) & out-of-pilot region disclosure.
  - `tests/security/` (8 passed): private grievance isolation, public PII redaction & ~150m coordinate rounding, DPDP export & account deletion (with grievance PII redaction & deleted-user token rejection), expired/tampered JWT rejection, 429 rate limiting, IDOR & magic-byte/PDF active-content evidence validation, production-mode auth & 5-attempt OTP lockout, SQLite idempotency persistence, and CORS allowlist.
  - `tests/performance/` (1 passed): local non-AI API p95 latency < 500ms.
  - `tests/recovery/` (1 passed): SQLite backup, wipe, and verified restore.
  - `tests/e2e/` (1 passed): full citizen flow, Pillow EXIF stripping, community confirmation, and admin RBAC.
- **Note:** Minor `DeprecationWarning` for `Image.Image.getdata` in `backend/runtime_py/evidence.py:62` (Pillow 14 deprecation).

## 2. Rust Workspace (`backend/`)
```cmd
cd /d d:\XOLVER\Civic1\backend && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings
```
- **Result:** **9 passed, 0 failed**; `cargo clippy --workspace --all-targets -- -D warnings` exited 0 with **0 warnings, 0 errors**.
- **Breakdown:**
  - `civic1-domain`: **5 passed, 0 failed** (21-state machine, coordinate rounding, haversine/polyline distance, emergency/PII detection, transliteration, classifier, Bhubaneswar jurisdiction routing).
  - `civic1-integrations`: **2 passed, 0 failed** (Level B/C/D/E adapters, explicit confirmation, idempotency, zero fabricated official IDs).
  - `civic1-workers`: **1 passed, 0 failed** (`next_backoff_seconds`).
  - `civic1-api`: **1 passed, 0 failed** (`tests::health_and_auth_and_grievance_lifecycle` covering health, CSPRNG `dev_test_otp`, 5-attempt OTP lockout `429`, grievance lifecycle, and `/evidence` `404`/`400`/`201`).

## 3. Citizen Web App, Admin Console & Accessibility/i18n (`apps/web/`, `apps/admin/`, `tests/web/`)
- `node tests/web/test_web_assets.mjs`: exit 0 (`NODE_WEB_ACCESSIBILITY_AND_I18N_TESTS_PASSED=true`) — verifies DOM XSS mitigation, `.sr-only` CSS, `en`/`hi`/`or` `data-i18n` coverage, Next.js web/admin completeness, and OpenAPI routes.
- `apps/web`: `npm run typecheck` (0 errors), `npm run lint` (`No ESLint warnings or errors`), `npm run build` (Next.js 15.5.29, **8/8 static pages**: `/`, `/_not-found`, `/explore`, `/my-reports`, `/profile`, `/report`).
- `apps/admin`: `npm run typecheck` (0 errors), `npm run lint` (`No ESLint warnings or errors`), `npm run build` (Next.js 15.5.29, **4/4 static pages**: `/`, `/_not-found`).

## 4. Native Android App (`apps/android/`)
```cmd
gradlew.bat test --console=plain
```
- **Result:** **BUILD SUCCESSFUL** in 1m 26s (exit 0; Gradle 8.13, Java 21 `openjdk 21.0.11`).
- **Breakdown:**
  - `testDebugUnitTest`: **6 passed, 0 failed, 0 skipped** (`Civic1LocalizationTest`: 1, `ReportViewModelTest`: 5).
  - `testReleaseUnitTest`: **6 passed, 0 failed, 0 skipped** (`Civic1LocalizationTest`: 1, `ReportViewModelTest`: 5).
- **Scope Limitation:** Unit tests run on JVM; instrumented UI tests, TalkBack screen-reader verification, and physical mid-range Android cold-start (<3s) benchmarks have not been executed yet.

## 5. Infrastructure Configuration (`infrastructure/`)
- `docker compose -f infrastructure/docker-compose.yml config -q`: exit 0, 0 warnings.
