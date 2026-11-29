# Civic1 Observability & PII-Scrubbed Logging (WP-E2)

Observability configuration for the **Civic1 Bhubaneswar, Odisha pilot** staging stack (`infra/compose/compose.staging.yml`).

## Contents

- `prometheus.yml`: Scrape configuration for `postgres-exporter`, `minio` (`/minio/v2/metrics/cluster`), and `blackbox-exporter` probing `GET /v1/health` on `civic1-api`.
  - *Note:* `civic1-api` currently exposes `GET /v1/health` (unauthenticated) and `GET /v1/admin/metrics` (admin-authenticated JSON). A dedicated unauthenticated `/metrics` Prometheus endpoint is not yet wired in `backend/api` and is left as an optional/future scrape target.
- `alert-rules.yml`: Prometheus alerting rules for API availability/latency (`p95 < 500ms` non-AI SLA), PostgreSQL+PostGIS health/connections/deadlocks, MinIO availability, and DR backup staleness.
- `grafana-dashboard.json`: Provisionable Grafana dashboard (`Civic1 Staging Observability — Bhubaneswar Pilot`).
- `logging-pii-policy.yaml`: DPDP-aligned structured logging & PII-scrubbing policy (redacts phone numbers, emails, OTPs, JWTs, Aadhaar-like IDs, exact GPS coordinates, and `original_description`).

## Local Validation

Validate YAML/JSON syntax:

```bash
python3 -c "import json; json.load(open('infra/observability/grafana-dashboard.json'))"
```
