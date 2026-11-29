# Civic1 — Product Requirements Document (PRD)

- **Document ID:** CIVIC1-PRD-001 (implements `CIVIC1-MASTER-001`)
- **Publisher:** Xolver
- **Product:** Civic1 — Independent Citizen Grievance & Civic Accountability Platform
- **Pilot Geography:** **Bhubaneswar, Odisha** (municipal wards, NH-16 corridor, WATCO water, TPCODL electricity, BDA planning, plus Odisha Jana Sunani, CPGRAMS, RailMadad, and NCH assisted workflows). *Nationwide municipal coverage is NOT claimed.*
- **Traceability Matrix:** [`docs/product/TRACEABILITY.md`](product/TRACEABILITY.md)

---

## 1. Executive Summary & Mission

**Mission:** *One citizen. One application. Any grievance. The right authority.*

Civic1 enables citizens in Bhubaneswar, Odisha to report public infrastructure, utility, and civic service grievances in 30–60 seconds without needing to know government departmental hierarchies. Civic1 is an independent, politically neutral, B2C-first platform. It is **not** affiliated with or endorsed by any government body, **never** fabricates official government APIs or grievance reference IDs, and **never** charges citizens for preferential grievance processing.

---

## 2. Target Personas

| ID | Persona | Context & Needs | Primary Platform |
| :--- | :--- | :--- | :--- |
| **P1** | **Everyday Bhubaneswar Citizen** | Encounters potholes, broken streetlights, garbage overflow, or water/power outages on daily commute. Wants a 30–60s photo + GPS report without figuring out whether BMC, NHAI, PWD, WATCO, or TPCODL owns the issue. | Native Android / Citizen Web |
| **P2** | **Indic-Language / Low-Connectivity Citizen** | Prefers Odia (`or`) or Hindi (`hi`) over English (`en`), or experiences intermittent mobile connectivity. Needs offline draft persistence, idempotent sync, and clear non-jargon trust disclosures. | Native Android (Room + WorkManager) |
| **P3** | **Community Verifier / Neighbour** | Browses nearby public issues anonymously, confirms recurring local problems to surface shared impact, and expects citizen PII (phone numbers, exact home coordinates) to stay hidden. | Citizen Web / Android (`Explore`) |
| **P4** | **Civic1 Moderator & Ops Reviewer** | Reviews flagged/sensitive grievances, manages abuse/PII moderation queues, records verified official escalation packets, and audits system health under strict RBAC. | RBAC Admin Console (`apps/admin/`) |

---

## 3. Scope & Explicit Non-Goals

### In-Scope (Bhubaneswar Pilot)
1. **5-Tab Citizen Experience:** `Home`, `Explore`, `Report`, `My Reports`, `Profile` with a prominent `Report an Issue` entry point across Android and Web.
2. **Bhubaneswar Jurisdiction Routing:** Deterministic + assisted classification and routing across verified pilot authorities (`BMC`, `WATCO`, `TPCODL`, `NHAI NH-16`, `Odisha PWD`, `BDA`, `Odisha Jana Sunani`, `CPGRAMS`, `RailMadad`, `NCH`, `Swachhata-MoHUA`).
3. **Honest Submission Modes (Levels B–E):** Official email outbox (Level B) and assisted portal submission packets (Level C) with explicit citizen confirmation before submission.
4. **Privacy-by-Design (DPDP Act 2023 / Rules 2025):** Public/private grievance separation, PII redaction, ~150m public coordinate rounding, self-service data export, and account deletion.
5. **Multilingual Pilot Support:** English (`en`), Hindi (`hi`), and Odia (`or`).

### Explicit Non-Goals
1. **No Fabricated Level-A Government APIs:** Civic1 does not claim direct authorized API integrations with Indian/Odisha portals where none are publicly authorized, and never bypasses CAPTCHA/OTP gates or invents official acknowledgement IDs.
2. **No Nationwide Municipal Coverage:** Routing outside the verified Bhubaneswar, Odisha dataset explicitly discloses unsupported municipal coverage (except national Railways/Consumer/CPGRAMS assisted guidance).
3. **No Emergency Dispatch:** Civic1 is not an emergency service (e.g., `112`, `100`, `101`, `108`); live electrical wires or life-safety hazards trigger an immediate emergency diversion warning.
4. **No Pay-to-Prioritize:** Essential grievance reporting, tracking, and escalation remain permanently free.
5. **No Unverified Legal Compliance Claim:** Legal stubs (`PRIVACY_POLICY.md`, `TERMS_OF_SERVICE.md`, `COMMUNITY_GUIDELINES.md`, `MODERATION_POLICY.md`) are `DRAFT — NOT LEGAL ADVICE` until qualified Indian legal counsel sign-off (Gate G10).

---

## 4. Success Metrics & Release Targets

| Metric | Target | Current Verified Evidence (per `DEVELOPMENT_LEDGER.md` & `TEST_RESULTS.md`) | Status |
| :--- | :--- | :--- | :--- |
| **Pilot Routing Accuracy** | >= 95% on Bhubaneswar pilot dataset | **20/20 (100%)** in `tests/integration/test_jurisdiction_routing_benchmark.py` | **Verified (Pilot Benchmark)** |
| **Non-AI API Latency** | p95 < 500 ms under load | Local Python API p95 < 500 ms (`tests/performance/test_api_latency_and_load.py`) | **Partial** (Staging Rust/PostGIS load test pending) |
| **Reporting Flow Duration** | 30–60 seconds end-to-end | UI & state flow implemented on Web & Android | **UNTESTED** (Timed E2E user/Playwright study pending) |
| **Android Cold Start** | < 3.0 seconds on mid-range device | JVM unit tests pass (6/6) | **UNTESTED** (Physical device benchmark pending) |
| **Fabricated Official IDs** | 0 | Enforced by state machine & integration adapters (Python + Rust tests) | **Verified (Automated)** |
| **Accessibility** | WCAG 2.2 AA (0 serious/critical axe issues, >=4.5:1 contrast, 48dp targets) | Web asset checks (`test_web_assets.mjs`) pass | **Partial** (Playwright+axe & Android TalkBack pending) |

---

## 5. Functional & Non-Functional Requirements

### 5.1 Citizen Reporting & UX (`REQ-001` – `REQ-005`)
- **REQ-001 (5-Tab Navigation):** Citizen apps (Web & Android) shall provide 5 top-level destinations: `Home`, `Explore`, `Report`, `My Reports`, and `Profile`, with a prominent `Report an Issue` action.
- **REQ-002 (30–60s Guided Capture Flow):** Citizens shall be able to capture/attach evidence, confirm location, review auto-classified category & routed authority, and submit in a streamlined 30–60s flow.
- **REQ-003 (Explicit Citizen Confirmation Gate):** No grievance shall transition to official/assisted submission without explicit citizen confirmation (`confirm_submit`).
- **REQ-004 (Emergency Hazard Diversion):** Descriptions indicating immediate life-safety or electrical hazards (e.g., live wire, fire, collapse) shall trigger an emergency warning directing citizens to `112`/`1912` rather than standard civic queuing.
- **REQ-005 (21-State Grievance Lifecycle):** Grievances shall follow the canonical 21-state machine, rejecting illegal state jumps and requiring an official reference only when recording external portal acknowledgements.

### 5.2 Classification, Routing & Duplicate Detection (`REQ-006` – `REQ-010`)
- **REQ-006 (Multilingual & Transliterated Classification):** The classifier shall categorize grievances in English, Hindi, Odia, Hinglish, and Romanized Odia, triggering clarification on low confidence.
- **REQ-007 (Bhubaneswar Jurisdiction Routing):** The router shall resolve coordinates, road/corridor ownership (e.g., NH-16 vs BMC), and utility categories to the verified Bhubaneswar authority with >=95% pilot accuracy.
- **REQ-008 (Out-of-Pilot Coverage Disclosure):** Coordinates outside the verified Bhubaneswar pilot boundary shall explicitly disclose unsupported municipal coverage rather than guessing a local authority.
- **REQ-009 (Public-Only Duplicate Detection):** Near-duplicate detection shall match only against `public` issues and never expose `private` grievance records.
- **REQ-010 (AI Cost-Cap & Deterministic Fallback):** AI-assisted steps shall enforce cost caps and fall back cleanly to deterministic rule-based classification.

### 5.3 Submission Integrity & Outbox (`REQ-011` – `REQ-014`)
- **REQ-011 (Zero Fabricated Level-A Claims or IDs):** Integration adapters shall operate only at verified capability levels (Level B email / Level C assisted packet) and never invent official grievance IDs.
- **REQ-012 (Idempotent Grievance & Submission Operations):** Repeated create/confirm requests with the same `Idempotency-Key` shall not create duplicate grievances or duplicate outbox dispatches, surviving store restarts.
- **REQ-013 (Bounded Outbox Retries & Circuit Breaker):** Official email/outbox delivery shall enforce bounded retries with exponential backoff and a circuit breaker.
- **REQ-014 (Staleness Detection & Escalation Packets):** Stale unresolved grievances shall be flagged, and escalation guidance/packets shall be generated without fabricating resolution guarantees.

### 5.4 Privacy & DPDP Compliance (`REQ-015` – `REQ-019`)
- **REQ-015 (Public vs. Private Grievance Isolation):** Private grievances shall never appear in public feeds (`/v1/public/issues`) or be accessible to other citizens.
- **REQ-016 (PII Redaction & ~150m Coordinate Rounding):** Publicly visible issue payloads shall redact detected PII (phone numbers, emails, Aadhaar-like numbers) and round coordinates to ~150m precision.
- **REQ-017 (DPDP Self-Service Data Export):** Authenticated citizens shall be able to export their personal data and grievance records (`/v1/profile/export`).
- **REQ-018 (DPDP Account Deletion & Token Revocation):** Account deletion (`/v1/profile/delete`) shall redact citizen PII from retained records and immediately reject subsequent requests using deleted-user tokens.
- **REQ-019 (Legal & Consent Governance):** Privacy policy, terms of service, community guidelines, and moderation policy shall remain marked `DRAFT — NOT LEGAL ADVICE` until Indian legal counsel sign-off (Gate G10).

### 5.5 Security & Evidence Pipeline (`REQ-020` – `REQ-024`)
- **REQ-020 (Fail-Closed Authentication & OTP Lockout):** OTP verification shall enforce single-use expiry, CSPRNG generation, 5-attempt lockout (`429`), and fail-closed production mode (no OTP echo in prod).
- **REQ-021 (JWT Integrity & Rate Limiting):** Expired or tampered JWTs shall be rejected, and abusive request bursts shall be rate-limited (`429`).
- **REQ-022 (Evidence Validation, EXIF Stripping & IDOR Protection):** Uploaded evidence shall validate magic bytes, reject active PDF content, strip image EXIF metadata, and enforce strict ownership (IDOR) checks.
- **REQ-023 (RBAC Admin & Moderation Console):** Administrative moderation, audit-log inspection, and escalation actions shall enforce role-based access control, blocking citizen tokens.
- **REQ-024 (CORS & XSS Hardening):** Web and API surfaces shall enforce strict CORS allowlists and prevent DOM XSS.

### 5.6 Offline, Localization, Accessibility & Operations (`REQ-025` – `REQ-029`)
- **REQ-025 (Offline-First Android Drafts & Durable Sync):** Android shall persist drafts locally via Room and sync idempotently via WorkManager, surfacing recoverable errors without discarding drafts.
- **REQ-026 (English, Hindi & Odia Localization):** Citizen UI strings, disclosures, and navigation labels shall be available in `en`, `hi`, and `or` with key parity across platforms.
- **REQ-027 (WCAG 2.2 AA Accessibility):** Design tokens and UI components shall enforce >=4.5:1 contrast, >=48px/48dp touch targets, semantic labels, and screen-reader support.
- **REQ-028 (Observability & Non-AI Performance):** Services shall expose Prometheus-compatible metrics (without PII) and maintain non-AI p95 latency < 500 ms.
- **REQ-029 (Backup, Restore & Persistent DB Readiness):** Data stores shall support verified backup/restore drills and migrate from in-memory/SQLite to PostgreSQL + PostGIS (`0001_initial_schema.sql`).
