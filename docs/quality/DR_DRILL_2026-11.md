# Civic1 Disaster Recovery & Observability Drill Report (2026-11)

- **Work Package:** WP-E2 (Observability & DR)
- **Pilot Geography:** Bhubaneswar, Odisha (`bhubaneswar_odisha`)
- **Executed At (UTC):** `2026-11-29T08:47:18.382522+00:00`
- **Container Image:** `postgis/postgis:16-3.4` (Docker `29.9.3`)
- **Drill Script:** `tools/dr/pg_dr_drill.py --ephemeral-container`
- **Overall Result:** **PASS**

## 1. Live Backup → Wipe → Restore Drill Summary

| Metric / Check | Measured Result |
|---|---|
| Migrations Applied | `0001_initial_schema.sql`, `0002_auth_sessions_and_api_support.sql`, `0003_auth_hardening.sql` |
| Postgres Ready Time | `55.483 s` |
| `pg_dump` Duration (`--format=custom`) | `2.196 s` |
| Backup Artifact Size | `74,472 bytes` |
| Backup SHA-256 | `28da9389477a12284ffe3aa9471a7f196b6e9d059ce99bf9c22e277ea85aedfe` |
| Tampered Checksum Rejection | `true` (restore aborted before touching DB) |
| Post-Wipe Public Table Count | `0` (verified after `DROP DATABASE ... WITH (FORCE)` + `CREATE DATABASE`) |
| **Measured RTO** (checksum check + `pg_restore` + parity verification) | **`6.781 s`** |
| **Measured RPO** (snapshot delta from final write to backup completion) | **`3.74 s`** (scheduled daily snapshot policy target: `<= 24 h`; WAL archiving recommended for `< 5 min` production RPO) |
| Row-Count & PostGIS Spatial Parity | `true` (`users=1`, `categories=1`, `authorities=1`, `authority_jurisdictions=1`, `grievances=1`, `grievance_locations=1`, `ST_AsText(exact_geom)=POINT(85.847 20.289)`, `ST_Contains=true`) |

## 2. Raw Drill Output

Command executed:

```bash
python tools/dr/pg_dr_drill.py --ephemeral-container
```

Raw JSON output:

```json
{
  "status": "PASS",
  "started_at_utc": "2026-11-29T08:47:18.382522+00:00",
  "image": "postgis/postgis:16-3.4",
  "container": "civic1-dr-drill-1795942038",
  "postgres_ready_seconds": 55.483,
  "migrations_applied": [
    "0001_initial_schema.sql",
    "0002_auth_sessions_and_api_support.sql",
    "0003_auth_hardening.sql"
  ],
  "backup_duration_seconds": 2.196,
  "backup_size_bytes": 74472,
  "backup_sha256": "28da9389477a12284ffe3aa9471a7f196b6e9d059ce99bf9c22e277ea85aedfe",
  "tampered_checksum_rejected": true,
  "wiped_public_table_count": 0,
  "rto_seconds": 6.781,
  "rpo_snapshot_delta_seconds": 3.74,
  "parity_verified": true,
  "pre_wipe": {
    "users_cnt": "1",
    "categories_cnt": "1",
    "authorities_cnt": "1",
    "jurisdictions_cnt": "1",
    "grievances_cnt": "1",
    "locations_cnt": "1",
    "exact_point_wkt": "POINT(85.847 20.289)",
    "point_in_ward": "true"
  },
  "post_restore": {
    "users_cnt": "1",
    "categories_cnt": "1",
    "authorities_cnt": "1",
    "jurisdictions_cnt": "1",
    "grievances_cnt": "1",
    "locations_cnt": "1",
    "exact_point_wkt": "POINT(85.847 20.289)",
    "point_in_ward": "true"
  }
}
```

## 3. Observability Deliverables (`infra/observability/`)

- `infra/observability/prometheus.yml`: Scrapes `postgres-exporter`, `minio` (`/minio/v2/metrics/cluster`), and `blackbox-exporter` probing `GET /v1/health` on `civic1-api`.
- `infra/observability/alert-rules.yml`: Alerts for `Civic1ApiDown`, `Civic1ApiHighHealthLatency` (>500ms), `Civic1PostgresDown`, `Civic1PostgresHighConnections`, `Civic1PostgresDeadlocks`, `Civic1MinioDown`, and `Civic1BackupStale` (>24h).
- `infra/observability/grafana-dashboard.json`: 8-panel Grafana dashboard (`Civic1 Staging Observability — Bhubaneswar Pilot`).
- `infra/observability/logging-pii-policy.yaml`: DPDP Act 2023 structured JSON logging & PII-redaction policy (phone, email, OTP, JWT, Aadhaar-like 12-digit numbers, DB credentials, `original_description`, and `exact_geom`).
