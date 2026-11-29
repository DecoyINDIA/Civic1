# Civic1 Accessibility Audit Report (WP-E4)

**Date:** 2026-11-29  
**Work Package:** WP-E4 (Accessibility: WCAG 2.2 AA + axe + TalkBack/hi/or check)  
**Base Commit:** `bb2757d` (`main`)  
**Branch:** `swarm-wp-e4-2-a9bd7b5b`  
**Scope:** Citizen Web (`apps/web`, locales `en`/`hi`/`or`), Admin Console (`apps/admin`), and Native Android Jetpack Compose (`apps/android`).

---

## 1. Executive Summary

| Surface | Automated Check | Serious/Critical Blockers | Human / Device Status |
|---|---|---|---|
| **Citizen Web** (`en`, `hi`, `or`, high-contrast + large-text) | Playwright + `@axe-core/playwright` (`wcag2a`, `wcag2aa`, `wcag21a`, `wcag21aa`, `wcag22aa`) | **0** | Automated pass; native `hi`/`or` screen-reader review `PENDING_HUMAN_DEVICE_AUDIT` (§6) |
| **Admin Console** (`/` default + RBAC-denied) | Playwright + `@axe-core/playwright` (`wcag2a`, `wcag2aa`, `wcag21a`, `wcag21aa`, `wcag22aa`) | **0** | Automated pass |
| **Android Compose** (`apps/android`) | `testLocalDebugUnitTest` + static Compose accessibility inspection | **0** unit test failures; 4 non-blocking / follow-up Compose findings logged in §4 | **`PENDING_HUMAN_DEVICE_AUDIT`** (physical-device TalkBack + native `hi`/`or` review per §6) |

> **Honesty & Scope Note:** No physical Android device TalkBack session or native Hindi/Odia human screen-reader evaluation was performed by agents. Those items are explicitly flagged **`PENDING_HUMAN_DEVICE_AUDIT`** per `docs/EXECUTION_PLAN.md` §6.

---

## 2. Automated Test Execution & Raw Results

### 2.1 Static Web Asset & i18n Contract Check
- **Command:** `node tests/web/test_web_assets.mjs`
- **Exit Code:** `0`
- **Output:** `NODE_WEB_ACCESSIBILITY_AND_I18N_TESTS_PASSED=true`

### 2.2 Playwright + Axe-Core Suite (`tests/web`)
- **Command:**
  ```powershell
  $env:PLAYWRIGHT_EXECUTABLE_PATH="C:\Program Files\Google\Chrome\Application\chrome.exe"
  npm --prefix tests/web run test:e2e
  ```
- **Exit Code:** `0`
- **Result:** **33 passed (44.1s)** across 4 spec files (`smoke.spec.mjs`, `citizen-api.spec.mjs`, `admin.spec.mjs`, `a11y.spec.mjs`), **0 serious/critical axe violations**.
- **Coverage:**
  - `smoke.spec.mjs`: All 5 Citizen Web tabs (`/`, `/explore`, `/report`, `/my-reports`, `/profile`), language switcher (`en`/`hi`/`or`), emergency `role="alert"` disclosure, and Admin Console (`/`).
  - `a11y.spec.mjs` (added in WP-E4):
    - All 5 Citizen Web tabs in **`en`**, **`hi`**, and **`or`** (15 tests) — 0 serious/critical axe violations; `<html lang>` verified for each locale.
    - All 5 Citizen Web tabs in **high-contrast + large-text** mode (`body.high-contrast.large-text`) — 0 serious/critical axe violations.
    - **Keyboard navigation check:** `a.skip-link` receives focus on first `Tab` press (`href="#main-content"`), `#langSelect` visible, 5-tab `nav[aria-label="Primary Citizen Navigation"]` present.
    - **Admin Console (`/`):** 0 serious/critical axe violations in both default and RBAC-denied (`rbac-error-alert`) states.
  - `citizen-api.spec.mjs` & `admin.spec.mjs`: Full scripted Citizen API and Admin RBAC E2E flows with inline axe checks (mocked API via `page.route`).

### 2.3 Android Unit Tests (`apps/android`)
- **Command:** `apps\android\gradlew.bat -p apps\android testLocalDebugUnitTest --console=plain`
- **Exit Code:** `0`
- **Result:** `BUILD SUCCESSFUL in 2m 26s` (37 actionable tasks executed), including `Civic1LocalizationTest` (verifies `en`/`hi`/`or` navigation labels and mandatory `Civic1` / `112` / no-guarantee disclosures) and `ReportViewModelTest`.

---

## 3. Citizen Web & Admin Console — Keyboard, Focus, Contrast & Target Audit

### Verified Controls
- **Skip Navigation:** `a.skip-link` (`apps/web/src/components/AppShell.tsx:95`) targets `#main-content` and becomes visible on `:focus` (`apps/web/src/app/globals.css:60-73`).
- **Landmarks & Navigation:** `nav[aria-label="Primary Citizen Navigation"]` with 5 links and `aria-current="page"` (`AppShell.tsx:162-182`).
- **Live Regions:** Emergency disclosure uses `role="alert"` (`apps/web/src/app/report/page.tsx`); offline/sync status banner uses `role="status" aria-live="polite"` (`AppShell.tsx:143`).
- **Contrast & Typography Modes:** `body.high-contrast` switches to `#000000` ink on `#ffffff` surface; `body.large-text` bumps `--font-size-base` from `16px` to `19px` (`apps/web/src/app/globals.css:1-33`).
- **Touch Targets:** Global CSS sets `min-height: 48px` on `button, select, input, textarea, .btn` and `.bottom-nav a` (`apps/web/src/app/globals.css:153-160, 224`; `apps/admin/src/app/globals.css:100-106`).

### Non-Blocking Findings (Web & Admin)
1. **WEB-A11Y-01 (Low — Target Size):** In `apps/web/src/components/AppShell.tsx:126`, `#langSelect` sets inline `style={{ minHeight: 40 }}`, overriding the global `48px` `select` rule. It still exceeds WCAG 2.2 SC 2.5.8 (24×24 CSS px), but should be aligned to `48px` for touch parity.
2. **WEB-A11Y-02 (Medium — Map Marker Keyboard Operability):** In `apps/web/src/app/explore/page.tsx:238-254`, SVG cluster markers (`<g onClick={...}>`) do not have `role="button"`, `tabIndex={0}`, `onKeyDown`, or `aria-label`. Issue details and actions remain keyboard-accessible via the issue cards below the map, so this is not a complete blocker, but interactive SVG markers should be keyboard-operable.
3. **WEB-A11Y-03 (Low — Focus Ring Styling):** `apps/web/src/app/globals.css` and `apps/admin/src/app/globals.css` rely on browser default `:focus-visible` outlines rather than an explicit high-contrast custom `:focus-visible` style.

---

## 4. Android Jetpack Compose Accessibility Audit (`apps/android`)

Static inspection of `apps/android/app/src/main/java/in/xolver/civic1/ui/`:

### Verified Controls
- **48dp Touch Targets:** `Civic1Colors.MinTouchTargetDp = 48` (`Civic1Theme.kt:44`) is applied via `Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp)` on `Button`, `OutlinedButton`, and `FilterChip` across `HomeScreen.kt` (56dp primary CTA), `ExploreScreen.kt`, `ReportScreen.kt`, `MyReportsScreen.kt`, `ProfileScreen.kt`, `CameraCaptureCard.kt`, `PilotLocationMapCard.kt`, and `TrustAndSafetyComponents.kt`.
- **Heading Semantics:** `Modifier.semantics { heading() }` is applied to screen and section headings across all 5 screens and `TrustAndSafetyComponents.kt`.
- **Decorative Icons:** Non-interactive decorative icons (`VerifiedUser`, `Info`, `ErrorOutline`, `AddCircleOutline`) set `contentDescription = null`.
- **Color Tokens:** `Civic1Colors` (`Civic1Theme.kt:17-45`) provides WCAG 2.2 AA light and dark palettes synchronized with `packages/design-tokens/tokens.json`.

### Follow-Up Findings (Android Compose)
1. **AND-A11Y-01 (Medium — Hardcoded English `contentDescription`):** `TrustAndSafetyComponents.kt:175` (`contentDescription = "Emergency warning"`) and `TrustAndSafetyComponents.kt:288` (`contentDescription = "Offline cached"`) are hardcoded in English instead of using `Civic1Strings` (`en`/`hi`/`or`).
2. **AND-A11Y-02 (Medium — Tap-Only Map Canvas):** `PilotLocationMapCard.kt:91-108` uses `pointerInput` + `detectTapGestures` for tap-to-pin coordinates without `semantics { contentDescription = ... }` or keyboard/TalkBack coordinate-adjustment alternatives.
3. **AND-A11Y-03 (Medium — Partial Localization in Subcomponents):** `CameraCaptureCard.kt`, `PilotLocationMapCard.kt`, and `ReportScreen.kt` (`OutlinedTextField` labels at lines 85 and 93) contain hardcoded English strings outside `Civic1Strings`, which impacts TalkBack users in `hi` and `or` locales.
4. **AND-A11Y-04 (Low — Missing Compose UI Semantics Tests):** `apps/android/app/src/androidTest` does not yet exist; automated Compose `SemanticsNodeInteraction` / AccessibilityChecks tests should be added once emulator CI is wired.

---

## 5. Human & Physical-Device Audit Track (§6) — `PENDING_HUMAN_DEVICE_AUDIT`

Per `docs/EXECUTION_PLAN.md` §6, the following checks **cannot** be automated or simulated by agents and remain **`PENDING_HUMAN_DEVICE_AUDIT`** until executed by human reviewers on a mid-range Android device:

| ID | Check | Required Reviewer / Asset (§6) | Status |
|---|---|---|---|
| **HD-01** | TalkBack full 5-tab traversal & 30–60s report flow on physical Android device | Mid-range Android test device | `PENDING_HUMAN_DEVICE_AUDIT` |
| **HD-02** | TalkBack + CameraX capture & `PilotLocationMapCard` coordinate selection | Mid-range Android test device | `PENDING_HUMAN_DEVICE_AUDIT` |
| **HD-03** | System font scale 200% + Dark Mode visual/truncation check on Android | Mid-range Android test device | `PENDING_HUMAN_DEVICE_AUDIT` |
| **HD-04** | Native Hindi (`hi`) & Odia (`or`) screen-reader pronunciation & comprehension check (Android TalkBack + Web NVDA/VoiceOver) | Native Hindi + Odia reviewers | `PENDING_HUMAN_DEVICE_AUDIT` |
