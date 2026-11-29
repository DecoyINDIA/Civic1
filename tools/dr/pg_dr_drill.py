#!/usr/bin/env python3
"""Automated PostgreSQL + PostGIS backup, wipe, and restore drill for Civic1."""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timezone
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
MIGRATIONS_DIR = REPO_ROOT / "backend" / "migrations"
DEFAULT_IMAGE = "postgis/postgis:16-3.4"

SEED_SQL = """
INSERT INTO users (id, display_name, preferred_language, role, status)
VALUES (
    '11111111-1111-4111-8111-111111111111',
    'Bhubaneswar DR Citizen',
    'en',
    'citizen',
    'active'
) ON CONFLICT (id) DO NOTHING;

INSERT INTO categories (id, name_json, default_visibility, emergency_flag, pilot_supported, active)
VALUES (
    'roads_potholes',
    '{"en": "Roads & Potholes", "hi": "सड़कें और गड्ढे", "or": "ରାସ୍ତା ଏବଂ ଖାଲ"}'::jsonb,
    'public',
    FALSE,
    TRUE,
    TRUE
) ON CONFLICT (id) DO NOTHING;

INSERT INTO authorities (
    id, official_name, government_level, state, district, municipality,
    ward_or_local_jurisdiction, submission_capability_level, verification_source, last_verified_at
)
VALUES (
    'bmc_odisha',
    'Bhubaneswar Municipal Corporation',
    'municipal',
    'Odisha',
    'Khordha',
    'Bhubaneswar',
    'Ward 30 (Saheed Nagar)',
    'B',
    'https://www.bmc.gov.in/',
    '2026-11-01'
) ON CONFLICT (id) DO NOTHING;

INSERT INTO authority_jurisdictions (
    id, authority_id, jurisdiction_type, boundary_geom, dataset_version, priority
)
VALUES (
    '22222222-2222-4222-8222-222222222222',
    'bmc_odisha',
    'municipal_ward',
    ST_SetSRID(ST_GeomFromText('POLYGON((85.830 20.270, 85.865 20.270, 85.865 20.305, 85.830 20.305, 85.830 20.270))'), 4326),
    'bhubaneswar-v1',
    100
) ON CONFLICT (id) DO NOTHING;

INSERT INTO grievances (
    id, civic1_code, reporter_user_id, category_id, title, original_description,
    original_language, visibility, internal_status, assigned_authority_id,
    classification_confidence, jurisdiction_confidence
)
VALUES (
    '33333333-3333-4333-8333-333333333333',
    'CIV1-BBSR-DR-0001',
    '11111111-1111-4111-8111-111111111111',
    'roads_potholes',
    'DR Verification Pothole near Saheed Nagar',
    'Deep pothole on Janpath Road near Saheed Nagar square.',
    'en',
    'public',
    'submitted',
    'bmc_odisha',
    0.960,
    0.980
) ON CONFLICT (id) DO NOTHING;

INSERT INTO grievance_locations (
    grievance_id, exact_geom, public_approx_geom, formatted_address, state, district, city, ward, road_class
)
VALUES (
    '33333333-3333-4333-8333-333333333333',
    ST_SetSRID(ST_MakePoint(85.847, 20.289), 4326),
    ST_SetSRID(ST_MakePoint(85.847, 20.289), 4326),
    'Saheed Nagar, Bhubaneswar, Odisha',
    'Odisha',
    'Khordha',
    'Bhubaneswar',
    'Ward 30',
    'arterial'
) ON CONFLICT (grievance_id) DO NOTHING;
"""

PARITY_QUERY = """
SELECT
    (SELECT COUNT(*) FROM users) AS users_cnt,
    (SELECT COUNT(*) FROM categories) AS categories_cnt,
    (SELECT COUNT(*) FROM authorities) AS authorities_cnt,
    (SELECT COUNT(*) FROM authority_jurisdictions) AS jurisdictions_cnt,
    (SELECT COUNT(*) FROM grievances) AS grievances_cnt,
    (SELECT COUNT(*) FROM grievance_locations) AS locations_cnt,
    (SELECT ST_AsText(exact_geom) FROM grievance_locations WHERE grievance_id = '33333333-3333-4333-8333-333333333333') AS exact_point_wkt,
    (SELECT ST_Contains(aj.boundary_geom, gl.exact_geom)::text
     FROM authority_jurisdictions aj, grievance_locations gl
     WHERE aj.id = '22222222-2222-4222-8222-222222222222'
       AND gl.grievance_id = '33333333-3333-4333-8333-333333333333') AS point_in_ward;
"""


def run(cmd: list[str], *, input_text: str | None = None, check: bool = True) -> subprocess.CompletedProcess[str]:
    res = subprocess.run(
        cmd,
        input=input_text,
        text=True,
        capture_output=True,
        check=False,
    )
    if check and res.returncode != 0:
        raise RuntimeError(
            f"Command {cmd} failed with exit {res.returncode}\nSTDOUT:\n{res.stdout}\nSTDERR:\n{res.stderr}"
        )
    return res


def docker_exec_psql(container: str, user: str, db: str, sql: str, *, tuples_only: bool = False) -> str:
    args = ["docker", "exec", "-i", container, "psql", "-v", "ON_ERROR_STOP=1", "-U", user, "-d", db]
    if tuples_only:
        args.extend(["-t", "-A"])
    res = run(args, input_text=sql)
    return res.stdout.strip()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def verify_checksum_and_restore(
    *,
    container: str,
    user: str,
    db: str,
    backup_file: Path,
    expected_sha256: str,
) -> None:
    actual_sha256 = sha256_file(backup_file)
    if actual_sha256 != expected_sha256:
        raise ValueError(f"Checksum mismatch: expected {expected_sha256}, got {actual_sha256}")

    container_dump = "/tmp/civic1_restore.dump"
    run(["docker", "cp", str(backup_file), f"{container}:{container_dump}"])
    run([
        "docker", "exec", container, "pg_restore",
        "-U", user, "-d", db, "--no-owner", "--no-acl", "--exit-on-error", container_dump,
    ])


def wait_for_postgres(container: str, user: str, db: str, timeout_s: int = 90) -> float:
    start = time.monotonic()
    while time.monotonic() - start < timeout_s:
        res = run(["docker", "exec", container, "pg_isready", "-h", "127.0.0.1", "-U", user, "-d", db], check=False)
        if res.returncode == 0:
            return round(time.monotonic() - start, 3)
        time.sleep(1.0)
    raise TimeoutError(f"Postgres in container {container} did not become ready within {timeout_s}s")


def parse_parity(raw: str) -> dict[str, str]:
    parts = [p.strip() for p in raw.strip().splitlines()[-1].split("|")]
    keys = [
        "users_cnt",
        "categories_cnt",
        "authorities_cnt",
        "jurisdictions_cnt",
        "grievances_cnt",
        "locations_cnt",
        "exact_point_wkt",
        "point_in_ward",
    ]
    return dict(zip(keys, parts, strict=True))


def main() -> int:
    parser = argparse.ArgumentParser(description="Civic1 Postgres+PostGIS DR drill")
    parser.add_argument("--ephemeral-container", action="store_true", help="Launch and tear down an ephemeral PostGIS container")
    parser.add_argument("--image", default=DEFAULT_IMAGE, help="Docker image for ephemeral container")
    parser.add_argument("--container", default=f"civic1-dr-drill-{int(time.time())}", help="Docker container name")
    parser.add_argument("--db", default="civic1_staging", help="Database name")
    parser.add_argument("--user", default="civic1", help="Postgres user")
    parser.add_argument("--password", default="civic1_dr_ephemeral_pw", help="Postgres password for ephemeral container")
    args = parser.parse_args()

    started_at = datetime.now(timezone.utc).isoformat()
    container = args.container
    launched = False

    try:
        if args.ephemeral_container:
            run([
                "docker", "run", "-d", "--rm",
                "--name", container,
                "-e", f"POSTGRES_DB={args.db}",
                "-e", f"POSTGRES_USER={args.user}",
                "-e", f"POSTGRES_PASSWORD={args.password}",
                args.image,
            ])
            launched = True
            ready_s = wait_for_postgres(container, args.user, args.db)
        else:
            ready_s = wait_for_postgres(container, args.user, args.db, timeout_s=15)

        migration_files = sorted(MIGRATIONS_DIR.glob("*.sql"))
        if not migration_files:
            raise FileNotFoundError(f"No migration SQL files found in {MIGRATIONS_DIR}")

        for mig in migration_files:
            docker_exec_psql(container, args.user, args.db, mig.read_text(encoding="utf-8"))

        docker_exec_psql(container, args.user, args.db, SEED_SQL)
        last_write_ts = float(
            docker_exec_psql(container, args.user, args.db, "SELECT EXTRACT(EPOCH FROM NOW());", tuples_only=True)
        )
        pre_wipe = parse_parity(docker_exec_psql(container, args.user, args.db, PARITY_QUERY, tuples_only=True))

        with tempfile.TemporaryDirectory() as tmpdir:
            local_dump = Path(tmpdir) / "civic1_dr_backup.dump"
            container_dump = "/tmp/civic1_dr_backup.dump"

            backup_t0 = time.monotonic()
            run([
                "docker", "exec", container, "pg_dump",
                "-U", args.user, "-d", args.db,
                "--format=custom", "--no-owner", "--no-acl", "-f", container_dump,
            ])
            backup_ts = float(
                docker_exec_psql(container, args.user, args.db, "SELECT EXTRACT(EPOCH FROM NOW());", tuples_only=True)
            )
            run(["docker", "cp", f"{container}:{container_dump}", str(local_dump)])
            backup_duration_s = round(time.monotonic() - backup_t0, 3)
            dump_bytes = local_dump.stat().st_size
            dump_sha256 = sha256_file(local_dump)

            # Negative test: tampered checksum must fail before restore
            tampered_rejected = False
            try:
                verify_checksum_and_restore(
                    container=container,
                    user=args.user,
                    db=args.db,
                    backup_file=local_dump,
                    expected_sha256="0" * 64,
                )
            except ValueError:
                tampered_rejected = True
            if not tampered_rejected:
                raise RuntimeError("Tampered checksum was not rejected!")

            # Simulate catastrophic primary database loss (wipe)
            run([
                "docker", "exec", container, "psql", "-v", "ON_ERROR_STOP=1",
                "-U", args.user, "-d", "postgres",
                "-c", f"DROP DATABASE {args.db} WITH (FORCE);",
            ])
            run([
                "docker", "exec", container, "psql", "-v", "ON_ERROR_STOP=1",
                "-U", args.user, "-d", "postgres",
                "-c", f"CREATE DATABASE {args.db} OWNER {args.user};",
            ])
            wiped_table_count = int(
                docker_exec_psql(
                    container, args.user, args.db,
                    "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = 'public';",
                    tuples_only=True,
                )
            )
            if wiped_table_count != 0:
                raise RuntimeError(f"Expected 0 public tables after wipe, found {wiped_table_count}")

            # Restore & measure RTO
            restore_t0 = time.monotonic()
            verify_checksum_and_restore(
                container=container,
                user=args.user,
                db=args.db,
                backup_file=local_dump,
                expected_sha256=dump_sha256,
            )
            post_restore = parse_parity(docker_exec_psql(container, args.user, args.db, PARITY_QUERY, tuples_only=True))
            rto_seconds = round(time.monotonic() - restore_t0, 3)

        if pre_wipe != post_restore:
            raise AssertionError(f"Parity mismatch!\nPre-wipe: {pre_wipe}\nPost-restore: {post_restore}")

        rpo_seconds = round(max(0.0, backup_ts - last_write_ts), 3)
        report = {
            "status": "PASS",
            "started_at_utc": started_at,
            "image": args.image if args.ephemeral_container else "existing_container",
            "container": container,
            "postgres_ready_seconds": ready_s,
            "migrations_applied": [m.name for m in migration_files],
            "backup_duration_seconds": backup_duration_s,
            "backup_size_bytes": dump_bytes,
            "backup_sha256": dump_sha256,
            "tampered_checksum_rejected": tampered_rejected,
            "wiped_public_table_count": wiped_table_count,
            "rto_seconds": rto_seconds,
            "rpo_snapshot_delta_seconds": rpo_seconds,
            "parity_verified": True,
            "pre_wipe": pre_wipe,
            "post_restore": post_restore,
        }
        print(json.dumps(report, indent=2))
        return 0
    finally:
        if launched:
            run(["docker", "rm", "-f", container], check=False)


if __name__ == "__main__":
    sys.exit(main())
