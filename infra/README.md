# Civic1 Staging Infrastructure (WP-E1)

This directory contains the cloud-agnostic Infrastructure as Code (IaC) and container definitions for the **Civic1 Bhubaneswar, Odisha pilot** staging environment.

> **Q3 Decision Status:** Per `docs/EXECUTION_PLAN.md` (§2, §6), **Q3 (staging/cloud target)** is an external human account decision. No cloud provider credentials exist in this repository. Accordingly:
> - `infra/tofu/` defines a **cloud-agnostic OpenTofu/Terraform topology and secret-manager contract** that validates locally without cloud credentials and is ready to bind to the chosen Q3 provider module.
> - `infra/compose/compose.staging.yml` and `infra/docker/` provide a complete **containerized staging stack** (API, outbox worker, Postgres+PostGIS, S3-compatible object store, ClamAV).
> - `.github/workflows/deploy-staging.yml` runs IaC validation on every trigger and gates the live `deploy-staging` job on `vars.STAGING_CLOUD_TARGET` and `secrets.STAGING_DEPLOY_TOKEN`.

## Components

1. **`civic1-api`** (`infra/docker/Dockerfile.api`): Rust Axum API server listening on port `8080`, healthcheck at `GET /v1/health`.
2. **`civic1-outbox-worker`** (`infra/docker/Dockerfile.worker`): `civic1-outbox-worker` binary. Drains Level B official-email `outbox_items` over SMTP (`SMTP_HOST`, `SMTP_FROM_ADDRESS` required outside dev/test) and moves grievances to `delivered_but_unacknowledged` / `submission_failed`.
3. **`postgres`** (`postgis/postgis:16-3.4`): Primary relational & geospatial store. Migrations are applied by `civic1-api` at startup (do **not** mount them into `docker-entrypoint-initdb.d`).
4. **`objectstore`** (`rustfs/rustfs:latest`) + **`objectstore-init`** (`amazon/aws-cli`): S3-compatible evidence store and bucket bootstrap. MinIO community images are no longer published on Docker Hub; use a managed S3-compatible service in production. `infra/observability` still scrapes MinIO-style metrics and must be retargeted to the chosen store.
5. **`web`** / **`admin`** (`infra/docker/Dockerfile.web`, `Dockerfile.admin`): Next.js citizen app (port `3000`) and admin console (port `3001`); both call the API same-origin via Next.js `/api/v1/*` rewrites to `CIVIC1_API_INTERNAL_URL` (baked at build time), so the API needs no CORS.
6. **`caddy`** (profile `edge`): TLS edge using `infra/hosting/Caddyfile`; needs public DNS for the four domains and `ACME_EMAIL`.
7. **`clamav`** (`clamav/clamav:stable`): Internal malware-scanning daemon (port `3310`) for uploaded evidence.
8. **Secrets**: Injected strictly at runtime via environment variables or the target cloud secret manager. **Zero secrets are committed to git.**

## Local Validation Commands

```bash
# Validate Docker Compose configuration
docker compose -f infra/compose/compose.staging.yml --env-file infra/compose/.env.staging.example config --quiet

# Validate OpenTofu / Terraform configuration (no cloud credentials required)
tofu -chdir=infra/tofu init -backend=false
tofu -chdir=infra/tofu fmt -check -recursive
tofu -chdir=infra/tofu validate
```
