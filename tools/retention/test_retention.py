"""Unit tests for tools/retention/dpdp_retention.py using an in-memory SQLite schema."""

from __future__ import annotations

import json
import sqlite3
import sys
from datetime import datetime, timedelta, timezone
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from dpdp_retention import RetentionConfig, SqliteRetentionDb, build_arg_parser, run_retention

NOW = datetime(2026, 11, 29, 12, 0, 0, tzinfo=timezone.utc)


def _ts(delta: timedelta) -> str:
    return (NOW + delta).isoformat()


def _create_schema(conn: sqlite3.Connection) -> None:
    conn.executescript(
        """
        CREATE TABLE users (
            id TEXT PRIMARY KEY,
            display_name TEXT,
            preferred_language TEXT NOT NULL DEFAULT 'en',
            role TEXT NOT NULL DEFAULT 'citizen',
            status TEXT NOT NULL DEFAULT 'active',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE user_identities (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            provider TEXT NOT NULL,
            provider_subject_hash TEXT NOT NULL,
            verified_at TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE otp_challenges (
            identifier_hash TEXT PRIMARY KEY,
            channel TEXT NOT NULL,
            code TEXT NOT NULL,
            attempts INTEGER NOT NULL DEFAULT 0,
            issued_at TEXT NOT NULL,
            expires_at TEXT NOT NULL
        );

        CREATE TABLE auth_sessions (
            token_hash TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            role TEXT NOT NULL,
            created_at TEXT NOT NULL,
            expires_at TEXT NOT NULL,
            revoked_at TEXT
        );

        CREATE TABLE grievances (
            id TEXT PRIMARY KEY,
            civic1_code TEXT NOT NULL,
            reporter_user_id TEXT NOT NULL,
            original_description TEXT NOT NULL,
            public_redacted_description TEXT,
            updated_at TEXT NOT NULL
        );

        CREATE TABLE evidence (
            id TEXT PRIMARY KEY,
            grievance_id TEXT NOT NULL,
            uploader_user_id TEXT NOT NULL,
            private_object_key TEXT NOT NULL,
            public_redacted_object_key TEXT,
            malware_scan_status TEXT NOT NULL,
            scanned_at TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE notification_subscriptions (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL
        );

        CREATE TABLE notification_deliveries (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL
        );

        CREATE TABLE data_deletion_requests (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            status TEXT NOT NULL,
            requested_at TEXT NOT NULL,
            completed_at TEXT
        );

        CREATE TABLE audit_events (
            id TEXT PRIMARY KEY,
            actor_user_id TEXT,
            actor_role TEXT NOT NULL,
            action TEXT NOT NULL,
            resource_type TEXT NOT NULL,
            resource_id TEXT NOT NULL,
            metadata TEXT NOT NULL,
            occurred_at TEXT NOT NULL
        );
        """
    )


def _seed_sample_data(conn: sqlite3.Connection) -> None:
    # Users: 1 active, 1 deleted > 30d ago, 1 deleted 5d ago
    conn.execute(
        "INSERT INTO users VALUES (?, ?, 'en', 'citizen', 'active', ?, ?)",
        ("u-active", "Active Citizen", _ts(timedelta(days=-60)), _ts(timedelta(days=-1))),
    )
    conn.execute(
        "INSERT INTO users VALUES (?, ?, 'hi', 'citizen', 'deleted', ?, ?)",
        ("u-del-old", "Deleted User", _ts(timedelta(days=-90)), _ts(timedelta(days=-45))),
    )
    conn.execute(
        "INSERT INTO users VALUES (?, ?, 'or', 'citizen', 'pending_deletion', ?, ?)",
        ("u-del-recent", "Recent Citizen", _ts(timedelta(days=-20)), _ts(timedelta(days=-5))),
    )

    # Identities & notifications for deleted and active users
    conn.execute(
        "INSERT INTO user_identities VALUES ('id-1', 'u-active', 'phone_otp', 'hash-a', ?, ?)",
        (_ts(timedelta(days=-60)), _ts(timedelta(days=-60))),
    )
    conn.execute(
        "INSERT INTO user_identities VALUES ('id-2', 'u-del-old', 'phone_otp', 'hash-b', ?, ?)",
        (_ts(timedelta(days=-90)), _ts(timedelta(days=-90))),
    )
    conn.execute("INSERT INTO notification_subscriptions VALUES ('sub-1', 'u-del-old')")
    conn.execute("INSERT INTO notification_deliveries VALUES ('del-1', 'u-del-old')")
    conn.execute(
        "INSERT INTO data_deletion_requests VALUES ('ddr-1', 'u-del-old', 'requested', ?, NULL)",
        (_ts(timedelta(days=-45)),),
    )

    # Grievances
    conn.execute(
        "INSERT INTO grievances VALUES ('g-1', 'CIV1-001', 'u-del-old', 'Leak near my house +919999999999', 'Leak near ward 12', ?)",
        (_ts(timedelta(days=-50)),),
    )
    conn.execute(
        "INSERT INTO grievances VALUES ('g-2', 'CIV1-002', 'u-active', 'Pothole on Janpath', 'Pothole on Janpath', ?)",
        (_ts(timedelta(days=-2)),),
    )

    # OTP challenges: 1 expired > 24h ago, 1 expired 2h ago, 1 active
    conn.execute(
        "INSERT INTO otp_challenges VALUES ('otp-old', 'phone_otp', '111111', 0, ?, ?)",
        (_ts(timedelta(hours=-49)), _ts(timedelta(hours=-48))),
    )
    conn.execute(
        "INSERT INTO otp_challenges VALUES ('otp-recent', 'phone_otp', '222222', 0, ?, ?)",
        (_ts(timedelta(hours=-3)), _ts(timedelta(hours=-2))),
    )
    conn.execute(
        "INSERT INTO otp_challenges VALUES ('otp-active', 'email_otp', '333333', 0, ?, ?)",
        (_ts(timedelta(minutes=-2)), _ts(timedelta(minutes=3))),
    )

    # Auth sessions: 1 revoked > 30d ago, 1 expired > 30d ago, 1 active
    conn.execute(
        "INSERT INTO auth_sessions VALUES ('tok-rev-old', 'u-active', 'citizen', ?, ?, ?)",
        (_ts(timedelta(days=-50)), _ts(timedelta(days=-40)), _ts(timedelta(days=-45))),
    )
    conn.execute(
        "INSERT INTO auth_sessions VALUES ('tok-exp-old', 'u-active', 'citizen', ?, ?, NULL)",
        (_ts(timedelta(days=-50)), _ts(timedelta(days=-35))),
    )
    conn.execute(
        "INSERT INTO auth_sessions VALUES ('tok-active', 'u-active', 'citizen', ?, ?, NULL)",
        (_ts(timedelta(days=-1)), _ts(timedelta(days=7))),
    )

    # Evidence: 1 quarantined > 14d, 1 scan_failed > 14d, 1 quarantined 2d ago, 1 clean > 14d
    conn.execute(
        "INSERT INTO evidence VALUES ('ev-q-old', 'g-2', 'u-active', 'priv/q-old.jpg', 'pub/q-old.jpg', 'quarantined', ?, ?)",
        (_ts(timedelta(days=-20)), _ts(timedelta(days=-20))),
    )
    conn.execute(
        "INSERT INTO evidence VALUES ('ev-sf-old', 'g-2', 'u-active', 'priv/sf-old.jpg', NULL, 'scan_failed', NULL, ?)",
        (_ts(timedelta(days=-16)),),
    )
    conn.execute(
        "INSERT INTO evidence VALUES ('ev-q-new', 'g-2', 'u-active', 'priv/q-new.jpg', NULL, 'quarantined', ?, ?)",
        (_ts(timedelta(days=-2)), _ts(timedelta(days=-2))),
    )
    conn.execute(
        "INSERT INTO evidence VALUES ('ev-clean', 'g-2', 'u-active', 'priv/clean.jpg', 'pub/clean.jpg', 'clean', ?, ?)",
        (_ts(timedelta(days=-40)), _ts(timedelta(days=-40))),
    )
    conn.commit()


def test_dry_run_reports_candidates_without_mutating() -> None:
    conn = sqlite3.connect(":memory:")
    _create_schema(conn)
    _seed_sample_data(conn)
    db = SqliteRetentionDb(conn)
    deleted_keys: list[str] = []

    report = run_retention(db, execute=False, now=NOW, delete_object=deleted_keys.append)

    assert report.mode == "dry_run"
    assert report.audit_recorded is False
    assert deleted_keys == []
    assert report.categories["expired_otps"].candidates == 1
    assert report.categories["expired_otps"].affected == 0
    assert report.categories["revoked_and_expired_sessions"].candidates == 2
    assert report.categories["revoked_and_expired_sessions"].affected == 0
    assert report.categories["deleted_user_pii"].candidates == 1
    assert report.categories["deleted_user_pii"].affected == 0
    assert report.categories["quarantined_evidence"].candidates == 2
    assert report.categories["quarantined_evidence"].affected == 0

    # Verify DB untouched
    assert conn.execute("SELECT COUNT(*) FROM otp_challenges").fetchone()[0] == 3
    assert conn.execute("SELECT COUNT(*) FROM auth_sessions").fetchone()[0] == 3
    assert conn.execute("SELECT COUNT(*) FROM user_identities").fetchone()[0] == 2
    assert conn.execute("SELECT COUNT(*) FROM evidence").fetchone()[0] == 4
    assert conn.execute("SELECT COUNT(*) FROM audit_events").fetchone()[0] == 0


def test_execute_purges_expired_records_and_preserves_active_data() -> None:
    conn = sqlite3.connect(":memory:")
    _create_schema(conn)
    _seed_sample_data(conn)
    db = SqliteRetentionDb(conn)
    deleted_keys: list[str] = []

    report = run_retention(db, execute=True, now=NOW, delete_object=deleted_keys.append)

    assert report.mode == "execute"
    assert report.audit_recorded is True
    assert report.categories["expired_otps"].affected == 1
    assert report.categories["revoked_and_expired_sessions"].affected == 2
    assert report.categories["deleted_user_pii"].affected == 1
    assert report.categories["quarantined_evidence"].affected == 2
    assert sorted(deleted_keys) == ["priv/q-old.jpg", "priv/sf-old.jpg", "pub/q-old.jpg"]

    # Active & recent rows preserved
    otp_ids = [r[0] for r in conn.execute("SELECT identifier_hash FROM otp_challenges").fetchall()]
    assert sorted(otp_ids) == ["otp-active", "otp-recent"]

    sess_ids = [r[0] for r in conn.execute("SELECT token_hash FROM auth_sessions").fetchall()]
    assert sess_ids == ["tok-active"]

    ev_ids = [r[0] for r in conn.execute("SELECT id FROM evidence").fetchall()]
    assert sorted(ev_ids) == ["ev-clean", "ev-q-new"]

    # Deleted user PII scrubbed & deletion request completed
    u_old = conn.execute(
        "SELECT display_name, status FROM users WHERE id = 'u-del-old'"
    ).fetchone()
    assert u_old == ("Deleted User (Purged)", "deleted")
    assert conn.execute("SELECT COUNT(*) FROM user_identities WHERE user_id = 'u-del-old'").fetchone()[0] == 0
    assert conn.execute("SELECT COUNT(*) FROM user_identities WHERE user_id = 'u-active'").fetchone()[0] == 1
    ddr = conn.execute(
        "SELECT status, completed_at FROM data_deletion_requests WHERE id = 'ddr-1'"
    ).fetchone()
    assert ddr[0] == "completed" and ddr[1] is not None

    g1_desc = conn.execute(
        "SELECT original_description FROM grievances WHERE id = 'g-1'"
    ).fetchone()[0]
    assert g1_desc == "[REDACTED_DELETED_USER]"

    # Audit event recorded without citizen PII
    audit = conn.execute("SELECT action, metadata FROM audit_events").fetchone()
    assert audit[0] == "dpdp_retention_executed"
    parsed_meta = json.loads(audit[1])
    assert parsed_meta["counts"]["deleted_user_pii"] == 1


def test_custom_retention_windows_and_validation() -> None:
    conn = sqlite3.connect(":memory:")
    _create_schema(conn)
    _seed_sample_data(conn)
    db = SqliteRetentionDb(conn)

    cfg = RetentionConfig(
        expired_otp_hours=1,
        revoked_session_days=1,
        deleted_user_pii_days=3,
        quarantined_evidence_days=1,
    )
    report = run_retention(db, config=cfg, execute=True, now=NOW)
    assert report.categories["expired_otps"].affected == 2
    assert report.categories["deleted_user_pii"].affected == 2
    assert report.categories["quarantined_evidence"].affected == 3

    with pytest.raises(ValueError):
        RetentionConfig(expired_otp_hours=-1)


def test_cli_parser_defaults_to_dry_run() -> None:
    parser = build_arg_parser()
    args = parser.parse_args(["--database-url", "postgresql://localhost/civic1"])
    assert args.dry_run is True
    assert args.execute is False
    assert args.expired_otp_hours == 24
    assert args.revoked_session_days == 30
    assert args.deleted_user_pii_days == 30
    assert args.quarantined_evidence_days == 14
