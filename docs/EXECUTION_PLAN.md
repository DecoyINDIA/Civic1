# Civic1 — End-to-End Execution Plan (Plan · Monitor · Review)

**Date:** 2026-11-29 · **Companion to:** [`REFACTORING_AND_ROADMAP.md`](REFACTORING_AND_ROADMAP.md) (the *what* and *why*). This file is the *how, who, in what order, and how it gets checked*.

---

## 1. Operating model

| Role | Who | Does | Never does |
|---|---|---|---|
| **Planner / Monitor / Reviewer** (this session) | Claude, coordinating session | Splits work into WPs, writes briefs, dispatches executor sessions, re-runs acceptance commands, reviews diffs against AGENTS.md roles B–E, keeps this board, `DEVELOPMENT_LEDGER.md`, and `DECISION_LOG.md` in sync | Writes product code; merges to `main`; marks a gate PASS without evidence |
| **Executor** (AGENTS.md Agent A) | One Claude session per WP, own git worktree + branch `wp/<id>-<slug>` | Implements exactly one WP, runs its acceptance commands, opens a PR with the evidence pasted in | Touches files outside its WP scope; edits ledger/decision log; claims external results |
| **Owner** | You (user) | Takes decisions Q1–Q6, merges PRs, does the human-only track (§6) | — |

**Rules every WP inherits**
1. Branch from latest `main`; one WP = one PR; PR body = scope, commands run, raw output, known gaps.
2. No ledger / gate / decision-log edits inside a WP (prevents merge conflicts). The reviewer syncs them after merge.
3. AGENTS.md non-negotiables apply: no fabricated integrations, IDs, test results or reviews; Bhubaneswar-only claims; no secrets or PII in git.
4. Behavior-preserving refactors must keep every existing test green with **no test edits** except moves/import paths.
5. Two WPs never write the same files at the same time (see §4 file-ownership column).

## 2. Decisions needed before / during Wave 1

| ID | Decision | My recommendation | Blocks |
|---|---|---|---|
| **Q1** | Backend of record | **Rust canonical; Python frozen as test oracle** | WP-B6, all of Phase C |
| Q2 | Pilot locales | **en / hi / or only**; park bn, mr, ta, te | WP-B3 |
| Q3 | Staging/cloud target | Decide by Wave 3 (any managed Postgres+PostGIS + S3-compatible store + container host) | WP-E1 |
| Q4 | Android DI | **Hilt** (README already promises it) | WP-D3 |
| Q5 | OTP delivery provider (SMS/email) | Decide by Wave 3; must have India DLT-registered sender | WP-C2 |
| Q6 | License for the repo | Owner/legal call | G10 |

## 3. Pre-identified P0 defects (fix first, Wave 1)

Found while reviewing `backend/api/src/main.rs`; verify-then-fix in **WP-S1**:
- **P0-1 Dev OTP fails open** (`main.rs:392`): OTP is echoed in the response unless `CIVIC1_ENV == "production"` exactly. A missing or misspelled env var leaks every OTP. → Echo only when `CIVIC1_ENV` is explicitly `development`/`test`; default closed.
- **P0-2 OTP never expires** (`OtpRecord` has only `code`, `attempts`; response claims `expires_in_seconds: 300`). → Store issue time, reject after 300s, single-use.
- **P0-3 Silent dataset fallback** (`main.rs:252–263`): if the authorities dataset fails to load/parse, the API invents a hardcoded BMC authority and keeps serving. → Fail startup loudly; no fallback routing data.
- P1: OTP from `uuid % 900000` has modulo bias → use `rand::rngs::OsRng` + uniform range.

## 4. Work packages and waves

Size: S ≤1 day, M 2–4 days, L 1–2 weeks (executor effort, not calendar). "Review" lists the AGENTS.md reviewer lenses I apply.

### Wave 1 — Truth + P0s + low-risk cleanup (all parallel)

| WP | Goal | File ownership | Acceptance (must paste output) | Size | Review |
|---|---|---|---|---|---|
| **A1** PRD & traceability | Real PRD with REQ-IDs, personas, scope/non-goals, metrics; traceability table REQ→code→test→gate; mark legal stubs `DRAFT — NOT LEGAL ADVICE`; fix README drift (Hilt/CameraX, test command) | `docs/product/*`, `docs/PRODUCT_REQUIREMENTS.md`, legal stub headers, `README.md` | Every REQ maps to ≥1 test or is marked `UNTESTED`; no claim exceeds ledger evidence | M | B, D |
| **A2** Baseline evidence | Re-run all suites on clean `main`, record versions + raw output | `docs/quality/BASELINE_2026-11.md` only | pytest, cargo test+clippy+fmt, web/admin typecheck+lint+build, gradle test — all outputs attached | S | E |
| **S1** Rust P0 fixes | Fix P0-1..3 + P1 above, with tests proving each | `backend/api/src/main.rs`, `backend/api/Cargo.toml` | New tests: OTP absent when env unset; expired OTP rejected; reused OTP rejected; missing dataset ⇒ startup error. `cargo test`, `clippy -D warnings`, `fmt --check` green | S | C, B |
| **B3** One localization source | `packages/localization/{en,hi,or}.json` generates Android `strings.xml` and web `i18n.ts`; parked locales moved to `_candidates/`; CI check fails on drift | `packages/localization/**`, `apps/android/app/src/main/res/values*/strings.xml`, `apps/web/src/lib/i18n.ts`, `tools/i18n/` | Generator idempotent; Android + web tests green; key-parity check in CI | M | D, B |
| **B4** Remove standalone HTML | Delete `apps/*/public/civic1-*.html`; retarget `tests/web` to the Next.js build (Playwright + axe) | `apps/web/public`, `apps/admin/public`, `tests/web/**`, `.github/workflows/ci-web.yml` | Playwright smoke on all 5 tabs + admin; axe: 0 serious/critical | M | D, E |
| **B5** One-command verify | Root `justfile`/`Makefile` `verify`; `uv` lockfile; pin `requirements`; CI calls the same targets | root build files, `.github/workflows/*` (except ci-web.yml lines owned by B4 — coordinate) | `just verify` green locally and in CI | S | E, B |

### Wave 2 — Structural refactor (after S1 merged; B1 and B2 parallel, B6 after Q1)

| WP | Goal | File ownership | Acceptance | Size | Review |
|---|---|---|---|---|---|
| **B1** Split Rust API | `main.rs` → `config, state, error, auth, evidence, routes/{auth,profile,grievance,public,admin,evidence}`; `base64` crate replaces hand-rolled decoder | `backend/api/src/**` | Pure move/refactor: existing tests unchanged and green; no route/behavior diff (route list identical) | M | B |
| **B2** Contract-first | `openapi.yaml` is source; generate TS client (`openapi-typescript`) and Kotlin models; Rust route-vs-spec drift test; delete hand-written `client.ts` | `packages/contracts/**`, web/admin imports, Android `data/remote/*` models, `backend/api/tests/contract.rs` | Drift test fails when a route is removed (demonstrate); all builds green | M | B |
| **B6** Freeze Python as oracle (needs Q1) | Move `backend/runtime_py` → `tools/reference_py`; extract golden fixtures to `tests/conformance/*.json` (routing 20 cases, state machine, PII redaction, coordinate rounding, classifier) consumed by **both** pytest and a Rust test | `backend/runtime_py/**`, `tools/reference_py/**`, `tests/**` (py imports), `tests/conformance/**`, `backend/domain/tests/` | 31/31 pytest still pass; Rust conformance test runs the same fixtures; ADR-005 drafted in PR body for reviewer to file | M | B, E |

### Wave 3 — Real backend (Phase C). C1 first; C2–C4 parallel after; C5 last

| WP | Goal | Acceptance | Size | Review |
|---|---|---|---|---|
| **C1** Persistence | `sqlx` + repository traits (in-mem impl for unit tests, Postgres impl); migrations run in CI against Postgres+PostGIS service container; `RwLock<Store>` removed from prod path | API integration tests pass against real Postgres in CI; schema ↔ repo parity check | L | B, C |
| **C2** Auth hardening (needs Q5) | OTP provider trait + provider impl; JWT key rotation + refresh tokens; token revocation in DB; rate limits backed by DB/Redis | Lockout, expiry, revocation, deleted-user, tampered-token tests; no OTP echo in release config | M | C |
| **C3** Evidence pipeline | Multipart/streamed upload with size caps, magic-byte + EXIF strip, S3-compatible storage, malware-scan hook (ClamAV) with quarantine state | Oversize ⇒ 413; EICAR test file quarantined; IDOR test on fetch | M | C |
| **C4** Outbox + Level B email | Transactional outbox worker drains to official email (Level B) with backoff ≤5, circuit breaker, dead-letter; Level C produces assisted-submission packet; never stores a fake official ID | Retry/backoff/dead-letter tests; e2e with SMTP sink (MailHog) | M | B, C |
| **C5** Parity sign-off | All Python security/DPDP tests ported to Rust; conformance fixtures green | Ported-test checklist 100%; G1, G5, G6 evidence pack | M | C, E |

### Wave 4 — Clients integrated (Phase D; parallel, after C1 + B2)

| WP | Goal | Acceptance | Size | Review |
|---|---|---|---|---|
| **D1** Citizen web on API | Generated client, OTP login, report flow, my-reports, explore map, offline draft queue (IndexedDB), error/empty/offline states, trust indicators | Playwright e2e against local API; report in ≤60s scripted; axe clean | L | D, C |
| **D2** Admin console | Moderation queue, audit log, escalation + official-reference recording, RBAC denial paths | RBAC e2e (citizen cannot reach admin APIs/UI) | M | C, D |
| **D3** Android (needs Q4) | Hilt; build flavors (local/staging/prod) for base URL; CameraX capture; location + map; WorkManager sync to real API; R8 | Unit + Compose UI tests; instrumented test on emulator in CI; signed debug build | L | D, C |
| **D4** Copy & i18n pass | All user strings in en/hi/or via B3 source; plain-language review of trust/escalation copy | Key parity 100%; human Hindi/Odia review logged (§6) | S | D |

### Wave 5 — Staging & quality gates (Phase E; needs Q3 cloud decision)

| WP | Goal | Acceptance | Size |
|---|---|---|---|
| **E1** Staging IaC | Infra as code for API, workers, Postgres/PostGIS, object store, secrets manager; deploy pipeline from `main` | Staging reachable; deploy is one CI job; no secret in repo | L |
| **E2** Observability & DR | Metrics, PII-scrubbed logs, alerts, dashboards; **live** backup→wipe→restore drill | Drill report with timings (RPO/RTO) | M |
| **E3** Performance | k6 load on staging (p95 < 500ms non-AI); Android cold start < 3s on named mid-range device | Raw reports committed | M |
| **E4** Accessibility | WCAG 2.2 AA manual + axe; TalkBack audit; hi/or screen-reader check | Findings list with zero open AA blockers | M |
| **E5** Routing benchmark v2 | Expand 20 → ≥100 cases from verified ward/road-ownership data; re-verify every authority contact against live source with date | ≥95% accuracy; source URL + access date per contact | M |

### Wave 6 — Security, legal, release (Phase F)
- **F1** Security: `cargo audit`, `npm audit`, `pip-audit`, Gitleaks, SAST in CI; threat-model refresh; remediate external pen-test findings (§6).
- **F2** Legal implementation: wire final privacy notice, consent, DPDP rights flows, grievance-officer contact, retention jobs exactly as counsel specifies.
- **F3** Release engineering: Play data-safety form content, release AAB pipeline using keystore from secret store, staged rollout config, web hosting/TLS.
- **F4** Gate review: reviewer compiles G0–G11 evidence pack; external reviewers sign (§6).

### Wave 7 — Closed pilot (Phase G)
Invite-only Bhubaneswar pilot; weekly review of misroutes, delivery failures, moderation load, authority responses; publish honest metrics; expansion only city-by-city with its own verified dataset + benchmark.

## 5. Dependency graph & critical path

```
Q1 ─────────────┐
S1 ─► B1 ───────┤
B2 ─────────────┼─► C1 ─► C2,C3,C4 ─► C5 ─┐
B6 (needs Q1) ──┘          │               ├─► E1..E5 ─► F1..F4 ─► Pilot
                           └─► D1,D2,D3 ───┘
A1, A2, B3, B4, B5 : independent, Wave 1
External track (§6) runs in parallel from day 1 and gates F.
```
**Critical path:** S1 → B1 → C1 → C2/C3/C4 → C5 → E1 → E3 → F4. The external legal and pen-test track is the likeliest long pole, so start it in Wave 1.

## 6. Human / external track (cannot be done by agents)

| Item | Needed by | Start |
|---|---|---|
| Indian counsel: DPDP Act 2023 / Rules 2025, IT Act, ToS/privacy text, children's data stance | F2 | Wave 1 |
| Repo license decision (Q6) | F4 | Wave 1 |
| Pen-test vendor booking (staging target) | F1 | Wave 3 (test in Wave 6) |
| Play Console account + keystore custody | F3 | Wave 3 |
| Cloud account (Q3) + OTP provider/DLT registration (Q5) | E1, C2 | Wave 2 |
| Native Hindi + Odia reviewers | D4, E4 | Wave 4 |
| Outreach to BMC/WATCO/TPCODL re: formal channels/MoU | Pilot | Wave 1 (no Level A claim until written authorization) |
| Mid-range Android test device(s) | D3, E3 | Wave 4 |

## 7. Review protocol (what I check on every PR)

1. **Scope:** diff touches only the WP's owned files.
2. **Evidence:** I re-run the acceptance commands myself (or via a read-only verifier subagent) on the PR branch; pasted output alone is not accepted.
3. **Lens checklists**
   - *B Engineering:* correctness, no dead code, no new duplication, tests cover new branches, public behavior unchanged for refactors.
   - *C Security/Privacy:* fail-closed defaults, authZ on every new route, no PII in logs/fixtures, secrets via env/secret store, DPDP separation intact.
   - *D UX:* 5-tab nav, ≤60s report, en/hi/or, error/offline states, 48dp targets, contrast.
   - *E QA:* suite counts not lower than baseline (A2), flaky tests flagged, gate evidence reproducible.
   - *AGENTS.md:* no fabricated integrations/IDs/results; Bhubaneswar-only claims.
4. **Verdict:** `APPROVE` / `CHANGES REQUESTED` (sent back to the same executor session) / `BLOCKED` (needs owner decision).
5. **After owner merges:** I update ledger, release checklist, decision log, and this board in one docs PR.

## 8. Monitoring

- **Status board** (§9) updated on every executor report and every merge.
- At most **4 executor sessions live at once**; each in its own worktree.
- Executor reports are treated as claims until I've checked the branch.
- **Phase exit review** at the end of each wave: gate-by-gate status with evidence links, risks, and go/no-go for the next wave, presented to you.

## 9. Status board

| WP | Wave | Status | Session | PR | Review |
|---|---|---|---|---|---|
| A1 | 1 | Done (merged) | wp-a1 | `57934cc` | APPROVE (verifier) |
| A2 | 1 | Done (merged) | wp-a2 | `8d9d9ab` | APPROVE (verifier) |
| S1 | 1 | Done (merged) | wp-s1 | `a1d028f` | APPROVE (verifier) |
| B3 | 1 | Done (merged) | wp-b3 | `df25c83` | APPROVE (verifier) |
| B4 | 1 | Done (merged) | wp-b4 | `ad361e2` | APPROVE (verifier) |
| B5 | 1 | Done (merged) | wp-b5-2 | `6d3b419` | APPROVE (verifier) |
| B1 | 2 | Done (merged) | wp-b1 | `97dd854` | APPROVE (verifier) |
| B2 | 2 | Done (merged) | wp-b2 | `774de62` | APPROVE (verifier) |
| B6 | 2 | Done (merged) | wp-b6 | `2a248a9` | APPROVE (verifier) |
| C1 | 3 | Done (merged) | wp-c1 | `b18fbe1` | APPROVE (verifier) |
| C2 | 3 | Done (merged) | wp-c2 | `f672f8c` | APPROVE (verifier) |
| C3 | 3 | Done (merged) | wp-c3 | `64fc9c4` | APPROVE (verifier) |
| C5 | 3 | Done (merged) | wp-c5 | `7d41f1c` | APPROVE (verifier) |
| C4 | 3 | Done (merged) | wp-c4-2 | `551aa9f` | APPROVE (verifier) |
| D1 | 4 | Done (merged) | wp-d1 | `649f32e` | APPROVE (verifier) |
| D2 | 4 | Done (merged) | wp-d2 | `2b1c773` | APPROVE (verifier) |
| D4 | 4 | Done (merged; human native hi/or review pending) | wp-d4-2 | `7ffb22b` | APPROVE (verifier) |
| D3 | 4 | Done (merged) | wp-d3 | `c8cfa90` | APPROVE (verifier) |
| E1 | 5 | Done (merged; live deploy gated on Q3 cloud credentials) | wp-e1 | `5b0b3f0` | APPROVE (verifier) |
| E2 | 5 | Done (merged; live local PostGIS drill passed) | wp-e2 | `38c1a96` | APPROVE (verifier) |
| E3 | 5 | Done (merged; staging `k6` & Android cold-start `PENDING_PHYSICAL_DEVICE`) | wp-e3 | `f378fdb` | APPROVE (verifier) |
| E4 | 5 | Done (merged; physical-device TalkBack & native hi/or review `PENDING_HUMAN_DEVICE_AUDIT`) | wp-e4-2 | `efea9e0` | APPROVE (verifier) |
| E5 | 5 | Done (merged) | wp-e5 | `1580258` | APPROVE (verifier) |
| F1 | 6 | Done (merged; `PENDING_EXTERNAL_PENTEST`) | wp-f1 | `46bbe33` | APPROVE (verifier) |
| F2 | 6 | Done (merged; `PENDING_COUNSEL_SIGN_OFF`) | wp-f2 | `8af7186` | APPROVE (verifier) |
| F3 | 6 | Done (merged; `PENDING_PLAY_CONSOLE_AND_KEYSTORE`) | wp-f3 | `d3fbe77` | APPROVE (verifier) |
| F4 | 6 | Done (merged; `PENDING_HUMAN_EXTERNAL` §6 gates) | wp-f4 | `5712c59` | APPROVE (verifier) |
