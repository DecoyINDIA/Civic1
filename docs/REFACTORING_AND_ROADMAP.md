# Civic1 — Audit, Refactoring Plan & Completion Roadmap

**Date:** 2026-11-29 · **Basis:** read-only review of `docs/`, ledger, release gates, and repo layout. Test counts below are *as claimed in `docs/TEST_RESULTS.md`*; they were not re-run in this review.

## 1. Where the project actually stands

**Real and substantial:** 168 tracked files; Python reference runtime (~1.5k lines, 31 tests), Rust workspace (api 1,545 lines, domain 907, integrations 198, workers 23), 26-table PostGIS schema, OpenAPI contract, Next.js web/admin, Android Compose app, 20/20 Bhubaneswar routing benchmark, honest Level B/C government integration matrix.

**Overall classification (agree with `PRODUCTION_READINESS.md`):** pre-pilot engineering foundation. Nothing here is production-ready.

| Gate | My read |
|---|---|
| G0 | Pass on paper, but see doc gaps below |
| G1 | Partial — Rust API is in-memory, never touches the Postgres schema |
| G2–G4 | Local/pilot-data pass only |
| G5, G6 | Reference runtime only; Rust API parity unproven |
| G7–G11 | Blocked on staging, devices, external reviewers |

## 2. Findings

### 2.1 PRD and docs are too thin for the claims made
- `PRODUCT_REQUIREMENTS.md` is **6 lines**. `MASTER_DEVELOPMENT_MANDATE.md` says "full 93-section mandate tracked across ledger/PRD/checklist", but the 93 sections are not in the repo. Requirements are therefore **not traceable** to tests or gates.
- ~20 docs are 3–9 lines (API_REFERENCE, DATABASE_SCHEMA, DESIGN_SYSTEM, ACCESSIBILITY_REPORT, PERFORMANCE_REPORT, AI_SYSTEM_DESIGN, MODERATION_POLICY, TERMS, etc.). They read as placeholders. `TERMS_OF_SERVICE`, `PRIVACY_POLICY`, `COMMUNITY_GUIDELINES` as stubs are a G10 risk if mistaken for finished legal text.
- `DEVELOPMENT_ROADMAP.md` is 3 lines and stale. `ACCESSIBILITY_REPORT`/`PERFORMANCE_REPORT` should not exist as "reports" until measurements exist.
- Doc/code drift (confirmed): README lists Hilt and CameraX; neither is a dependency in `apps/android/app/build.gradle.kts` (Room, WorkManager and OkHttp are). No location or maps dependency either. README "quick verification" runs `unittest discover` while the evidence uses `pytest`. Verify before the next ledger sync (AGENTS.md rule 4).

### 2.2 Architecture issues
1. **Dual backend (ADR-002).** Python and Rust both implement the full domain. Two sources of truth for state machine, classifier, router, PII redaction, security. Drift risk is permanent; every feature costs 2x. The Python tests are what actually verify behavior, but Rust is "canonical".
2. **Rust API is a prototype.** `backend/api/src/main.rs`: one 1,545-line file holding models, handlers, auth, base64 decoding, magic-byte checks, router and tests, all on an in-memory `RwLock<Store>`. Hand-rolled base64 (line ~1177) instead of a crate. No `sqlx` dependency in any `Cargo.toml`, so the PostGIS schema is currently untested against any code.
3. **Web/admin don't talk to the backend.** No `fetch`/client usage found in `apps/web/src` or `apps/admin/src`; web uses `localStore.ts`. `packages/contracts/client.ts` exists but is unused by the pages. These are UI prototypes, not an integrated product.
4. **Duplicate web clients.** `apps/web/public/civic1-citizen-web.html` (367 lines) and `civic1-admin-console.html` duplicate the Next.js apps; `tests/web/test_web_assets.mjs` tests the standalone HTML, not the real app.
5. **Contract drift risk.** OpenAPI is 190 lines for ~25 routes; client types hand-written, not generated; parity test is Python-only.
6. **Localization in 4 places:** `packages/localization/*.json`, `backend/runtime_py/localization.py`, `apps/web/src/lib/i18n.ts`, Android `strings.xml` + `Civic1Strings.kt`. 7 bundles shipped (bn/mr/ta/te) though only en/hi/or are in scope and only those are reviewed.
7. **Android:** no instrumented tests, no DI (despite README), repository/ViewModel unit-tested only (6 tests). Base URL hardcoded to emulator `10.0.2.2`.
8. **Security gaps visible in design:** dev OTP returned in the response outside production (`dev_test_otp`) must be provably compiled/config-gated off; token store is in memory; no refresh/rotation story; evidence upload is base64-in-JSON (size/DoS), no real malware scan.
9. **Process:** `requirements.txt` holds only unpinned `Pillow>=10`, `pytest>=8` and there is no Python lockfile; CI has 5 workflows but no staging deploy, no contract-generation step, no coverage gates.

## 3. Refactoring & restructuring plan

Principle: **one source of truth per concern, generated where possible, delete before adding.**

| # | Change | Why | Risk |
|---|---|---|---|
| R1 | **Decide backend of record: Rust.** Demote Python to `tools/reference/` (conformance oracle + fixtures), freeze features, update ADR-002. Port its tests as shared JSON golden fixtures (`tests/conformance/`) that both Rust and Python consume. | Ends double-implementation; keeps Python as cheap oracle | Medium |
| R2 | **Split `backend/api/src/main.rs`** into `routes/{auth,profile,grievance,public,admin,evidence}.rs`, `auth.rs`, `error.rs`, `state.rs`, `evidence.rs`, `config.rs`; replace hand-rolled base64 with the `base64` crate. | 1,545-line file, untestable seams | Low |
| R3 | **Introduce a repository trait** (`GrievanceRepo`, `UserRepo`, …) with an in-memory impl (tests) and a `sqlx`/PostGIS impl; add `backend/migrations` run in CI against a Postgres service container. | Real persistence without rewriting handlers | Medium |
| R4 | **Contract-first:** make `openapi.yaml` the source; generate TS client (`openapi-typescript`), Kotlin models, and a Rust conformance test that fails on route/schema drift. Delete hand-written `client.ts`. | Removes drift across 4 clients | Low |
| R5 | **Single localization source:** `packages/localization/*.json` → generate Android `strings.xml`, web `i18n.ts`, and backend strings. Keep en/hi/or only; move bn/mr/ta/te to `packages/localization/_candidates/` until reviewed. | 4 copies → 1 | Low |
| R6 | **Delete standalone HTML** clients; retarget `tests/web` to Next.js (Playwright + axe). | Duplicate untested surface | Low |
| R7 | **Wire web/admin to the API** through the generated client; replace `localStore.ts` with API + offline queue (IndexedDB) for drafts only. | Currently disconnected | Medium |
| R8 | **Android:** add Hilt (or Koin) as README claims, inject `baseUrl` via BuildConfig flavors (local/staging/prod), add CameraX capture + location, add instrumented/Compose UI tests. | Close claim gap | Medium |
| R9 | **Monorepo tooling:** root `Makefile`/`justfile` (`make verify` runs py, cargo, web, android), `pnpm` workspace for web/admin/contracts, Python lockfile via `uv.lock`. | One command to verify | Low |
| R10 | **Docs consolidation:** merge stubs into real documents (see §4 Phase A); move `docs/` to `docs/{product,architecture,security,legal,ops,quality}/`; add requirement-ID traceability table (REQ-### → test → gate). | Docs match reality | Low |

Target layout:
```
apps/{android,web,admin}
backend/{api,domain,integrations,workers,migrations}   # Rust, canonical
tools/reference_py/                                    # oracle only
packages/{contracts,localization,design-tokens}        # generated outputs checked by CI
tests/{conformance,e2e,security,perf,recovery}
docs/{product,architecture,security,legal,ops,quality}
```

## 4. Step-by-step roadmap to completion

Estimates assume one small team; "External" items have lead times outside engineering control — **start them in Phase A**.

### Phase A — Truth & traceability (1–2 weeks)
1. Write the real PRD: personas, problem, scope/non-goals, numbered requirements (REQ-IDs), success metrics, pilot definition. Reconcile with the 93-section mandate or record which sections are dropped.
2. Expand or delete each stub doc; mark legal docs `DRAFT — NOT LEGAL ADVICE` until reviewed.
3. Add traceability table (REQ → code → test → gate). Fix README drift (Hilt/CameraX, test command).
4. Re-run all four suites and record fresh evidence; sync ledger + decision log.
5. **Kick off external lead-time items:** engage Indian counsel (DPDP Act 2023/Rules, IT Act), choose Xolver license, create Play Console + keystore plan, pick cloud provider, book a pen-test slot, and email BMC/WATCO/TPCODL for any MoU/API path (don't claim Level A without it).
- *Exit:* docs consistent with code; ledger green; external engagements opened.

### Phase B — Refactor foundation (2–3 weeks) — R1, R2, R4, R5, R6, R9
5. Freeze Python; extract golden fixtures; ADR-005 recording Rust as canonical.
6. Split `main.rs`; swap base64 crate; add rustfmt/clippy gates.
7. Generate clients from OpenAPI; add drift test in CI.
8. Collapse localization to one source; delete standalone HTML; add root `make verify`.
- *Exit:* `make verify` green; no duplicated contract/localization; behavior unchanged (fixtures pass).

### Phase C — Real persistence & backend parity (3–4 weeks) — R3
9. Add `sqlx`, repository traits, Postgres impl, migrations in CI (Postgres+PostGIS service).
10. Move OTP/tokens/evidence metadata to DB; evidence blobs to S3-compatible storage; transactional outbox worker actually draining Level B email.
11. Real JWT config (key rotation, refresh), OTP provider integration (SMS/email) with dev-OTP compiled out of release builds.
12. Run the golden conformance fixtures against Rust; port remaining Python security tests (IDOR, lockout, DPDP export/delete, rate limit).
13. Streaming/multipart evidence upload with size limits + ClamAV (or provider) scan.
- *Exit:* G1 pass; G5/G6 pass on the Rust API.

### Phase D — Client integration (3–4 weeks) — R7, R8
14. Web/admin on generated client; auth flow, offline drafts, error/empty/offline states, trust indicators.
15. Android: DI, CameraX, location + map, WorkManager sync against real API, flavors, ProGuard/R8, crash reporting (privacy-safe).
16. Admin: moderation queue, audit log view, escalation/official-reference recording, RBAC tests.
17. Native Hindi/Odia copy review by fluent reviewers; fix transliteration edge cases.
- *Exit:* end-to-end report in 30–60s measured on a mid-range device; G2 pass.

### Phase E — Staging & quality gates (2–3 weeks)
18. Deploy staging (container platform + managed Postgres/PostGIS + object storage); IaC checked in.
19. Observability: metrics, structured logs (PII-scrubbed), alerts, dashboards; backup + **live** restore drill.
20. Load test on Rust/PostGIS (p95 < 500ms target); Android cold-start < 3s on mid-range device; battery/data checks.
21. Accessibility: axe + manual WCAG 2.2 AA pass; TalkBack audit; Hindi/Odia screen-reader checks.
22. Routing accuracy: grow benchmark beyond 20 cases with real, ward-boundary-verified data (≥95%); verify every authority contact against the live source again.
- *Exit:* G3, G7, G8, G9 pass with real evidence.

### Phase F — Security, legal, release (3–4 weeks, partly parallel)
23. External penetration test; remediate; threat-model refresh; secret scanning + dependency audit in CI (`cargo audit`, `npm audit`, `pip-audit`).
24. Legal review: privacy policy, ToS, consent/notice flows, DPDP rights (access, erasure, grievance officer), data retention and children's-data stance. Publish final text.
25. Play Store: signing keystore (outside repo), data-safety form, release AAB, staged rollout; web hosting + domain/TLS; license decision applied.
26. Independent final verification (human reviewers for security, UX, accessibility) → G11 sign-off.
- *Exit:* G4, G5, G10, G11 pass.

### Phase G — Closed pilot, then iterate
27. Invite-only Bhubaneswar pilot (e.g. 100–500 users); weekly review of misroutes, delivery failures, moderation load, authority response.
28. Publish honest pilot metrics; fix top issues; only then consider Odisha expansion (`odisha_expansion_candidates.json`) one city at a time, each with its own verified dataset and benchmark.
29. Pursue formal authority partnerships; upgrade a capability level only after written authorization.
30. Later: iOS, notifications, analytics — out of pilot scope.

## 5. Risks to watch
- **Government APIs:** zero Level A is a product constraint — pilot value depends on Level B email reliability and assisted flows; set user expectations in UI copy.
- **Legal/DPDP:** do not publish before counsel signs off; sensitive-category private default (ADR-004) must hold in every client.
- **Scope creep:** 7 locale bundles, nationwide guidance, commercial strategy doc — defer until pilot gates pass.
- **Spend:** AI cost cap exists in Python only; port to Rust or keep LLM out of the pilot critical path.

## 6. Immediate next three actions
1. Phase A items 1–4 (PRD + doc truth + fresh test run).
2. R1/ADR-005 decision (Rust canonical, Python oracle) — it unblocks everything in Phase B/C.
3. Open the external lead-time items (legal, pen-test, Play account, cloud).
