# Civic1 — Web Hosting, TLS & Reverse Proxy Specification

**Reverse Proxy:** Caddy v2 (`infra/hosting/Caddyfile`)  
**Upstreams:**
- Citizen Web (`apps/web`, Next.js 15): `web:3000` (`{$WEB_UPSTREAM}`)
- Admin Console (`apps/admin`, Next.js 15): `admin:3001` (`{$ADMIN_UPSTREAM}`)
- Civic1 Rust API (`backend/api`): `api:8080` (`{$API_UPSTREAM}`)

**External Gate Status:** Live DNS, ACME certificate issuance, and production web deploy are gated on human-owned cloud/domain provisioning (Decision Q3 / [`docs/EXECUTION_PLAN.md`](../EXECUTION_PLAN.md) §2 & §6) and `PENDING_PLAY_CONSOLE_AND_KEYSTORE` for Android release coupling.

---

## 1. Domain & Routing Topology

| Hostname (Env Override) | Upstream | Purpose |
|---|---|---|
| `www.civic1.in` (`CIVIC1_WWW_DOMAIN`) | — | Permanent HTTPS redirect (`308`) to `https://civic1.in` |
| `civic1.in` (`CIVIC1_WEB_DOMAIN`) | `web:3000` (and `/v1/*` → `api:8080`) | Citizen web PWA / 5-tab reporting & public feed |
| `admin.civic1.in` (`CIVIC1_ADMIN_DOMAIN`) | `admin:3001` | Moderation, audit log, and authority escalation console |
| `api.civic1.in` (`CIVIC1_API_DOMAIN`) | `api:8080` | Canonical REST API (`/v1/*`) for Android (`prod` flavor) & web clients |

---

## 2. TLS & Transport Security

- **ACME Automation:** Caddy automatically provisions and renews TLS certificates via ACME (Let's Encrypt / ZeroSSL) using `{$ACME_EMAIL:ops@civic1.in}`.
- **TLS Protocols:** Enforced minimum `tls1.2` and `tls1.3` (`protocols tls1.2 tls1.3`).
- **HSTS:** `Strict-Transport-Security: max-age=31536000; includeSubDomains; preload` applied to all host blocks.
- **HTTP→HTTPS Redirect:** Caddy automatically redirects port `80` HTTP traffic to port `443` HTTPS.

---

## 3. Security Headers & Content Security Policy (CSP)

| Header | Citizen Web (`civic1.in`) | Admin (`admin.civic1.in`) | API (`api.civic1.in`) |
|---|---|---|---|
| `Strict-Transport-Security` | `max-age=31536000; includeSubDomains; preload` | Same | Same |
| `X-Content-Type-Options` | `nosniff` | `nosniff` | `nosniff` |
| `X-Frame-Options` | `DENY` | `DENY` | `DENY` |
| `Referrer-Policy` | `strict-origin-when-cross-origin` | Same | Same |
| `Permissions-Policy` | `camera=(self), geolocation=(self), microphone=()` | `camera=(), geolocation=(), microphone=()` | `camera=(), geolocation=(), microphone=()` |
| `Content-Security-Policy` | `default-src 'self'`, `connect-src 'self' https://api.civic1.in`, `img-src 'self' data: blob: https://api.civic1.in`, `frame-ancestors 'none'` | Same without `blob:` | `default-src 'none'; frame-ancestors 'none'; base-uri 'none'` |

---

## 4. Validation & Deployment

- **Syntax Validation:** `.github/workflows/release-web.yml` validates `infra/hosting/Caddyfile` on every run via `caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile` using `caddy:2-alpine`.
- **Production Deploy Gate:** `.github/workflows/release-web.yml` builds and validates `apps/web` and `apps/admin`, then gates image push/deploy on `vars.PROD_WEB_DEPLOY_ENABLED` and `secrets.PROD_DEPLOY_TOKEN`.
