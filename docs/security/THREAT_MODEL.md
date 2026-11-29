# Civic1 Threat Model (STRIDE & C1–C4 Security Architecture)

**Date:** 2026-11-29  
**Scope:** Bhubaneswar, Odisha Pilot — Rust API (`backend/api`), Outbox Workers (`backend/workers`), Postgres/PostGIS (`backend/migrations`), Evidence Object Store, Citizen Web (`apps/web`), Admin Console (`apps/admin`), Android (`apps/android`).  
**External Penetration Test Status:** `PENDING_EXTERNAL_PENTEST` (see §6).

---

## 1. System Overview & Trust Boundaries

| Boundary | Components | Primary Controls |
|---|---|---|
| **TB-1: Untrusted Client → API Edge** | Web, Admin, Android, public callers → `civic1_api` | TLS in staging/prod, JWT (`kid`-verified HMAC), DB-backed rate limiting & lockout (`auth_rate_limits`), upload size caps (10 MiB default), magic-byte validation |
| **TB-2: API / Worker → Persistence** | `civic1_api` & `civic1_workers` → Postgres + PostGIS (`sqlx`) | Parameterized `sqlx` queries, `CHECK` constraints, `visibility` isolation, PII redaction on public projections |
| **TB-3: API → Evidence Pipeline** | `civic1_api` → `ClamAvScanner` (`clamd`) & `EvidenceObjectStore` (S3 / local) | `strip_image_metadata` (EXIF/GPS removal), `INSTREAM` AV scan with `quarantined` state, `validate_object_key` traversal guard, IDOR ownership checks |
| **TB-4: Worker → External Authority Channels** | `civic1_workers` → SMTP (Level B) / Assisted Packet (Level C) | Transactional `outbox_items`, unique `idempotency_key`, bounded retries (`max_attempts <= 5`), per-authority `CircuitBreakerRegistry` |

---

## 2. STRIDE Threat Matrix (Refreshed for C1–C4)

| Category | Threat | Impact | Implemented Controls (C1–C4) |
|---|---|---|---|
| **Spoofing** | Forged or replayed JWTs; OTP brute-force or dev OTP leak | Critical | **C2:** `JwtKeyRing` (`JWT_KEYS` with `kid` header and `>=32`-byte prod secret check), `sid`/`jti` tracking, SHA-256 `refresh_token_hash` rotation & DB revocation in `auth_sessions`, `OsRng` OTPs with 300s TTL and single-use consumption, fail-closed dev OTP echo (`CIVIC1_ENV=development\|test` only), `auth_rate_limits` lockout. |
| **Spoofing** | Fabricated government endorsement or fake official IDs | High | Prominent independent-platform disclosure; zero government emblems; `officially_acknowledged` blocked without verified `official_reference`; Level C produces assisted-submission packets without fabricating portal IDs. |
| **Tampering** | SQL injection, state corruption, or path traversal in evidence keys | Critical | **C1 & C3:** `RwLock<Store>` removed from prod path; `sqlx` parameterized queries and migrations (`0001`–`0005`); `validate_object_key` rejects leading `/`, `\`, and non-normal path components. |
| **Tampering / Malware** | Malicious file upload (polyglot, oversized payload, EICAR/malware) | High | **C3:** `EVIDENCE_MAX_BYTES` (default 10 MiB, HTTP 413 on oversize), `valid_magic_bytes` MIME verification, `ClamAvScanner` (`clamd` `INSTREAM`, 15s timeout) transitioning infected uploads to `quarantined` with `quarantined_reason` and blocking normal fetch. |
| **Information Disclosure** | Private grievance / citizen PII leak or GPS EXIF leakage | High | **C1 & C3:** Mandatory private default for healthcare/admin/billing; public queries filter `visibility='public'`, redact PII, and round coordinates (~150m); `strip_image_metadata` re-encodes JPEG/PNG/WebP to strip EXIF/GPS/XMP/IPTC; IDOR checks enforce owner/admin access on evidence fetch. |
| **Denial of Service** | Auth brute-force, oversized uploads, or hammering failing authority SMTP | High | **C2, C3, C4:** DB-backed `auth_rate_limits` lockouts; 10 MiB upload cap; `outbox_items` bounded retries (`max_attempts <= 5` with exponential backoff `next_retry_at` and `dead_letter` state) + per-authority `CircuitBreakerRegistry` (`Closed` → `Open` → `HalfOpen` single probe). |
| **Repudiation** | Unaudited admin moderation or duplicate official submissions | Medium | **C1 & C4:** Persistent audit logs in Postgres; unique `idempotency_key` on `outbox_items` and grievances prevents duplicate dispatches. |
| **Elevation of Privilege** | Citizen accessing admin moderation/escalation endpoints | Critical | **C2 & D2:** Role claim (`role`) in verified JWT enforced on admin routes; deleted/revoked sessions rejected against `auth_sessions`. |

---

## 3. Component-Specific Security Notes (C1–C4)

### C1 — Postgres + PostGIS Persistence
- Production state is persisted in Postgres/PostGIS via `sqlx` repository implementations (`backend/api/src/repo/postgres.rs`), replacing in-memory `RwLock<Store>` on production paths.
- Schema constraints in `backend/migrations/0001`–`0005` enforce valid states (`malware_scan_status`, `outbox_items.status`, `max_attempts <= 5`).

### C2 — Authentication & Session Hardening
- `JwtKeyRing` supports multiple active `kid` entries in `JWT_KEYS` (`kid:secret,...`) for zero-downtime key rotation while rejecting unknown `kid`s, unsupported algorithms, expired tokens, and invalid signatures.
- Refresh tokens are stored only as SHA-256 hashes (`refresh_token_hash`) and rotated on refresh; logout and account deletion revoke sessions in `auth_sessions`.

### C3 — Evidence Pipeline
- Uploads pass: (1) size cap (`413` if exceeded), (2) base64/payload decode & `valid_magic_bytes`, (3) `strip_image_metadata` for raster images, (4) `ClamAvScanner` malware scan, and (5) `EvidenceObjectStore` persistence (S3-compatible or local).
- Quarantined or `scan_failed` artifacts cannot be served to citizens or public endpoints.

### C4 — Transactional Outbox & Circuit Breaker
- Level B official email dispatch runs asynchronously from `outbox_items` with `idempotency_key` deduplication, bounded retries (`<= 5`), and `dead_letter` terminal state.
- `CircuitBreakerRegistry` isolates failing downstream authority SMTP endpoints per `authority_id` to prevent cascading worker exhaustion.

---

## 4. Residual Risks & External Pen-Test (§6)

| Item | Status | Notes |
|---|---|---|
| **External Penetration Test (Staging Target)** | `PENDING_EXTERNAL_PENTEST` | Vendor booking, execution against staging, and remediation verification of external pen-test findings are human-owned (`docs/EXECUTION_PLAN.md` §6). |
| **Automated Dependency & Secret Scanning** | Active in CI | `.github/workflows/ci-security.yml` runs Gitleaks, `cargo audit`, `cargo clippy`, `npm audit`, `pip-audit`, and `bandit`. Local baseline findings are tracked in `docs/quality/SECURITY_AUDIT_2026-11.md`. |
