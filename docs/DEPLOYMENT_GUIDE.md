# Deployment Guide

_Last updated: 2026-12-15 (WP-G1). Public launch additionally requires the external gates in [`PRODUCTION_READINESS.md`](PRODUCTION_READINESS.md)._

1. **Secrets** — copy `infra/compose/.env.staging.example` to `infra/compose/.env.staging` (never commit it) and replace every `REPLACE` value:
   - `POSTGRES_*`, `DATABASE_URL` — Postgres 16 + PostGIS (managed in production).
   - `JWT_KEYS` — `kid:secret` pairs, each secret at least 32 random bytes.
   - `S3_*` — S3-compatible evidence storage (managed service in production).
   - `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`, `SMTP_FROM_ADDRESS`, `SMTP_TLS` — required: email OTP and Level B official-email delivery. Configure SPF/DKIM/DMARC for the sender domain first; confirmed Level B reports send real email to government addresses.
   - `CIVIC1_SMS_*` — optional DLT SMS transport; without it phone OTP returns `503` and citizens use email.
   - `CIVIC1_WEB_DOMAIN`, `CIVIC1_ADMIN_DOMAIN`, `CIVIC1_API_DOMAIN`, `ACME_EMAIL` — for the Caddy TLS edge.
2. **Start the stack** — `docker compose -f infra/compose/compose.staging.yml --env-file infra/compose/.env.staging up -d --build` (add `--profile edge` for Caddy/TLS). The API applies migrations `0001`–`0006` on start; the outbox worker starts once the API is healthy.
3. **Check** — `GET /v1/health` on the API, the citizen app on port 3000 and the admin console on 3001 (or the Caddy domains), then run a test report against a test authority address before pointing real SMTP at production.
4. **Verify before every release** — `just verify` and Playwright + axe (`tests/web`).
