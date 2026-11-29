# Civic1 Disaster Recovery (DR) Tooling

Automated PostgreSQL 16 + PostGIS 3.4 backup, wipe, SHA-256 verification, and restore drill runner (`pg_dr_drill.py`).

## Usage

Run an ephemeral live drill against `postgis/postgis:16-3.4`:

```bash
python tools/dr/pg_dr_drill.py --ephemeral-container
```

Run against an already-running Postgres container (e.g., staging compose):

```bash
python tools/dr/pg_dr_drill.py --container <container_name> --db civic1_staging --user civic1
```

## What It Verifies

1. Applies `backend/migrations/*.sql` (including `postgis` and `uuid-ossp` extensions).
2. Seeds deterministic Bhubaneswar, Odisha pilot records with PostGIS `GEOMETRY(Point, 4326)` and `GEOMETRY(Geometry, 4326)` geometries.
3. Captures pre-wipe row counts and spatial query checksums.
4. Executes `pg_dump --format=custom` inside the container, copies the dump out, and computes SHA-256.
5. Verifies tampered-checksum rejection.
6. Wipes the database (`DROP DATABASE` + `CREATE DATABASE`) and confirms zero user tables remain.
7. Restores via `pg_restore` after SHA-256 verification, measures **RTO** and **RPO**, and asserts 100% row-count and PostGIS geometry parity.
