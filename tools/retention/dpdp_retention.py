#!/usr/bin/env python3
"""DPDP Act 2023 / Rules 2025 technical retention and erasure job for Civic1.

Implements configurable retention windows with dry-run (default) and execute modes for:
1. Expired OTP challenges (`otp_challenges`)
2. Revoked or expired auth sessions (`auth_sessions`)
3. Deleted / pending-deletion citizen PII scrubbing & identity removal (`users`, `user_identities`,
   `notification_subscriptions`, `notification_deliveries`, `data_deletion_requests`)
4. Quarantined / scan-failed evidence cleanup (`evidence` + optional object-store deletion hook)

All retention durations are technical defaults marked PENDING_COUNSEL_SIGN_OFF until Indian
legal counsel approves final schedules under Gate G10.
"""

from __future__ import annotations

import argparse
import json
import os
import sqlite3
import uuid
from dataclasses import asdict, dataclass, field
from datetime import datetime, timedelta, timezone
from typing import Any, Callable, Iterable, Protocol, Sequence


@dataclass(frozen=True)
class RetentionConfig:
    """Configurable retention windows for Civic1 DPDP cleanup."""

    expired_otp_hours: int = 24
    revoked_session_days: int = 30
    deleted_user_pii_days: int = 30
    quarantined_evidence_days: int = 14

    def __post_init__(self) -> None:
        for field_name in (
            "expired_otp_hours",
            "revoked_session_days",
            "deleted_user_pii_days",
            "quarantined_evidence_days",
        ):
            val = getattr(self, field_name)
            if val < 0:
                raise ValueError(f"{field_name} must be non-negative, got {val}")


@dataclass
class RetentionCategoryResult:
    """Counts and cutoff metadata for a single retention category."""

    category: str
    cutoff_iso: str
    candidates: int
    affected: int
    object_keys_removed: list[str] = field(default_factory=list)


@dataclass
class RetentionReport:
    """Structured summary of a dry-run or execute retention pass."""

    mode: str
    executed_at: str
    config: dict[str, int]
    categories: dict[str, RetentionCategoryResult]
    audit_recorded: bool = False

    def to_dict(self) -> dict[str, Any]:
        return {
            "mode": self.mode,
            "executed_at": self.executed_at,
            "config": self.config,
            "categories": {k: asdict(v) for k, v in self.categories.items()},
            "audit_recorded": self.audit_recorded,
        }


class RetentionDb(Protocol):
    """Minimal database adapter protocol supporting SQLite (tests) and Postgres (prod)."""

    placeholder: str

    def fetch_all(self, query: str, params: Sequence[Any] = ()) -> list[tuple[Any, ...]]:
        ...

    def execute(self, query: str, params: Sequence[Any] = ()) -> int:
        ...

    def commit(self) -> None:
        ...

    def rollback(self) -> None:
        ...


class SqliteRetentionDb:
    """SQLite3 adapter for deterministic offline unit tests."""

    placeholder = "?"

    def __init__(self, conn: sqlite3.Connection) -> None:
        self._conn = conn

    def fetch_all(self, query: str, params: Sequence[Any] = ()) -> list[tuple[Any, ...]]:
        cur = self._conn.execute(query, tuple(params))
        return cur.fetchall()

    def execute(self, query: str, params: Sequence[Any] = ()) -> int:
        cur = self._conn.execute(query, tuple(params))
        return cur.rowcount if cur.rowcount is not None and cur.rowcount >= 0 else 0

    def commit(self) -> None:
        self._conn.commit()

    def rollback(self) -> None:
        self._conn.rollback()


class PsycopgRetentionDb:
    """PostgreSQL adapter wrapping a psycopg/psycopg2 connection."""

    placeholder = "%s"

    def __init__(self, conn: Any) -> None:
        self._conn = conn

    def fetch_all(self, query: str, params: Sequence[Any] = ()) -> list[tuple[Any, ...]]:
        with self._conn.cursor() as cur:
            cur.execute(query, tuple(params))
            return list(cur.fetchall())

    def execute(self, query: str, params: Sequence[Any] = ()) -> int:
        with self._conn.cursor() as cur:
            cur.execute(query, tuple(params))
            return cur.rowcount if cur.rowcount is not None and cur.rowcount >= 0 else 0

    def commit(self) -> None:
        self._conn.commit()

    def rollback(self) -> None:
        self._conn.rollback()


ObjectDeleteHook = Callable[[str], None]


def _noop_object_delete(_object_key: str) -> None:
    return None


def _q(template: str, ph: str) -> str:
    return template.replace("{p}", ph)


def _format_ts(dt: datetime) -> str:
    return dt.astimezone(timezone.utc).isoformat()


def _cleanup_expired_otps(
    db: RetentionDb, cutoff: datetime, execute: bool
) -> RetentionCategoryResult:
    p = db.placeholder
    cutoff_iso = _format_ts(cutoff)
    rows = db.fetch_all(
        _q("SELECT COUNT(*) FROM otp_challenges WHERE expires_at < {p}", p),
        (cutoff_iso,),
    )
    candidates = int(rows[0][0]) if rows else 0
    affected = 0
    if execute and candidates > 0:
        affected = db.execute(
            _q("DELETE FROM otp_challenges WHERE expires_at < {p}", p),
            (cutoff_iso,),
        )
    return RetentionCategoryResult(
        category="expired_otps",
        cutoff_iso=cutoff_iso,
        candidates=candidates,
        affected=affected,
    )


def _cleanup_revoked_sessions(
    db: RetentionDb, cutoff: datetime, execute: bool
) -> RetentionCategoryResult:
    p = db.placeholder
    cutoff_iso = _format_ts(cutoff)
    where_clause = _q(
        "(revoked_at IS NOT NULL AND revoked_at < {p}) OR expires_at < {p}", p
    )
    rows = db.fetch_all(
        f"SELECT COUNT(*) FROM auth_sessions WHERE {where_clause}",
        (cutoff_iso, cutoff_iso),
    )
    candidates = int(rows[0][0]) if rows else 0
    affected = 0
    if execute and candidates > 0:
        affected = db.execute(
            f"DELETE FROM auth_sessions WHERE {where_clause}",
            (cutoff_iso, cutoff_iso),
        )
    return RetentionCategoryResult(
        category="revoked_and_expired_sessions",
        cutoff_iso=cutoff_iso,
        candidates=candidates,
        affected=affected,
    )


def _scrub_deleted_users(
    db: RetentionDb, cutoff: datetime, now: datetime, execute: bool
) -> RetentionCategoryResult:
    p = db.placeholder
    cutoff_iso = _format_ts(cutoff)
    now_iso = _format_ts(now)
    user_rows = db.fetch_all(
        _q(
            "SELECT id FROM users "
            "WHERE status IN ('deleted', 'pending_deletion') "
            "AND updated_at < {p} "
            "AND (display_name IS NULL OR display_name != 'Deleted User (Purged)')",
            p,
        ),
        (cutoff_iso,),
    )
    user_ids = [str(row[0]) for row in user_rows]
    candidates = len(user_ids)
    affected = 0
    if execute and user_ids:
        for uid in user_ids:
            db.execute(
                _q("DELETE FROM user_identities WHERE user_id = {p}", p),
                (uid,),
            )
            db.execute(
                _q("DELETE FROM notification_subscriptions WHERE user_id = {p}", p),
                (uid,),
            )
            db.execute(
                _q("DELETE FROM notification_deliveries WHERE user_id = {p}", p),
                (uid,),
            )
            db.execute(
                _q(
                    "UPDATE grievances "
                    "SET original_description = '[REDACTED_DELETED_USER]', "
                    "    public_redacted_description = '[REDACTED_DELETED_USER]', "
                    "    updated_at = {p} "
                    "WHERE reporter_user_id = {p} "
                    "  AND original_description != '[REDACTED_DELETED_USER]'",
                    p,
                ),
                (now_iso, uid),
            )
            db.execute(
                _q(
                    "UPDATE data_deletion_requests "
                    "SET status = 'completed', completed_at = {p} "
                    "WHERE user_id = {p} AND status IN ('requested', 'in_progress')",
                    p,
                ),
                (now_iso, uid),
            )
            affected += db.execute(
                _q(
                    "UPDATE users "
                    "SET display_name = 'Deleted User (Purged)', "
                    "    status = 'deleted', "
                    "    updated_at = {p} "
                    "WHERE id = {p}",
                    p,
                ),
                (now_iso, uid),
            )
    return RetentionCategoryResult(
        category="deleted_user_pii",
        cutoff_iso=cutoff_iso,
        candidates=candidates,
        affected=affected,
    )


def _cleanup_quarantined_evidence(
    db: RetentionDb,
    cutoff: datetime,
    execute: bool,
    delete_object: ObjectDeleteHook,
) -> RetentionCategoryResult:
    p = db.placeholder
    cutoff_iso = _format_ts(cutoff)
    rows = db.fetch_all(
        _q(
            "SELECT id, private_object_key, public_redacted_object_key "
            "FROM evidence "
            "WHERE malware_scan_status IN ('quarantined', 'scan_failed') "
            "AND COALESCE(scanned_at, created_at) < {p}",
            p,
        ),
        (cutoff_iso,),
    )
    candidates = len(rows)
    affected = 0
    removed_keys: list[str] = []
    if execute and rows:
        for ev_id, priv_key, pub_key in rows:
            for key in (priv_key, pub_key):
                if key:
                    delete_object(str(key))
                    removed_keys.append(str(key))
            affected += db.execute(
                _q("DELETE FROM evidence WHERE id = {p}", p),
                (str(ev_id),),
            )
    return RetentionCategoryResult(
        category="quarantined_evidence",
        cutoff_iso=cutoff_iso,
        candidates=candidates,
        affected=affected,
        object_keys_removed=removed_keys,
    )


def run_retention(
    db: RetentionDb,
    config: RetentionConfig | None = None,
    *,
    execute: bool = False,
    now: datetime | None = None,
    delete_object: ObjectDeleteHook | None = None,
) -> RetentionReport:
    """Run a DPDP retention pass in dry-run (default) or execute mode."""
    cfg = config or RetentionConfig()
    ref_now = (now or datetime.now(timezone.utc)).astimezone(timezone.utc)
    obj_hook = delete_object or _noop_object_delete

    otp_cutoff = ref_now - timedelta(hours=cfg.expired_otp_hours)
    session_cutoff = ref_now - timedelta(days=cfg.revoked_session_days)
    user_cutoff = ref_now - timedelta(days=cfg.deleted_user_pii_days)
    evidence_cutoff = ref_now - timedelta(days=cfg.quarantined_evidence_days)

    categories: dict[str, RetentionCategoryResult] = {}
    audit_recorded = False

    try:
        categories["expired_otps"] = _cleanup_expired_otps(db, otp_cutoff, execute)
        categories["revoked_and_expired_sessions"] = _cleanup_revoked_sessions(
            db, session_cutoff, execute
        )
        categories["deleted_user_pii"] = _scrub_deleted_users(
            db, user_cutoff, ref_now, execute
        )
        categories["quarantined_evidence"] = _cleanup_quarantined_evidence(
            db, evidence_cutoff, execute, obj_hook
        )

        if execute:
            summary_counts = {
                name: res.affected for name, res in categories.items()
            }
            p = db.placeholder
            db.execute(
                _q(
                    "INSERT INTO audit_events "
                    "(id, actor_user_id, actor_role, action, resource_type, resource_id, metadata, occurred_at) "
                    "VALUES ({p}, NULL, 'system', 'dpdp_retention_executed', 'retention_job', 'scheduled', {p}, {p})",
                    p,
                ),
                (
                    str(uuid.uuid4()),
                    json.dumps({"counts": summary_counts, "config": asdict(cfg)}),
                    _format_ts(ref_now),
                ),
            )
            db.commit()
            audit_recorded = True
        else:
            db.rollback()
    except Exception:
        db.rollback()
        raise

    return RetentionReport(
        mode="execute" if execute else "dry_run",
        executed_at=_format_ts(ref_now),
        config=asdict(cfg),
        categories=categories,
        audit_recorded=audit_recorded,
    )


def _connect_postgres(dsn: str) -> PsycopgRetentionDb:
    try:
        import psycopg  # type: ignore[import-not-found]

        return PsycopgRetentionDb(psycopg.connect(dsn))
    except ImportError:
        import psycopg2  # type: ignore[import-not-found]

        return PsycopgRetentionDb(psycopg2.connect(dsn))


def build_arg_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Civic1 DPDP technical retention & erasure job (dry-run by default)."
    )
    mode_group = parser.add_mutually_exclusive_group()
    mode_group.add_argument(
        "--dry-run",
        action="store_true",
        default=True,
        help="Report candidate records without modifying data (default).",
    )
    mode_group.add_argument(
        "--execute",
        action="store_true",
        help="Execute deletions and PII scrubbing against the database.",
    )
    parser.add_argument(
        "--database-url",
        default=os.environ.get("DATABASE_URL", ""),
        help="PostgreSQL connection DSN (defaults to DATABASE_URL env var).",
    )
    parser.add_argument(
        "--expired-otp-hours",
        type=int,
        default=int(os.environ.get("RETENTION_EXPIRED_OTP_HOURS", "24")),
        help="Hours past expires_at before expired OTPs are purged (default: 24).",
    )
    parser.add_argument(
        "--revoked-session-days",
        type=int,
        default=int(os.environ.get("RETENTION_REVOKED_SESSION_DAYS", "30")),
        help="Days past revocation/expiry before auth_sessions are purged (default: 30).",
    )
    parser.add_argument(
        "--deleted-user-pii-days",
        type=int,
        default=int(os.environ.get("RETENTION_DELETED_USER_PII_DAYS", "30")),
        help="Days past deletion before remaining user PII/identities are purged (default: 30).",
    )
    parser.add_argument(
        "--quarantined-evidence-days",
        type=int,
        default=int(os.environ.get("RETENTION_QUARANTINED_EVIDENCE_DAYS", "14")),
        help="Days past scan/creation before quarantined evidence is purged (default: 14).",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Emit machine-readable JSON output.",
    )
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    parser = build_arg_parser()
    args = parser.parse_args(argv)

    if not args.database_url:
        parser.error("--database-url or DATABASE_URL environment variable is required.")

    config = RetentionConfig(
        expired_otp_hours=args.expired_otp_hours,
        revoked_session_days=args.revoked_session_days,
        deleted_user_pii_days=args.deleted_user_pii_days,
        quarantined_evidence_days=args.quarantined_evidence_days,
    )
    db = _connect_postgres(args.database_url)
    report = run_retention(db, config=config, execute=bool(args.execute))

    if args.json:
        print(json.dumps(report.to_dict(), indent=2))
    else:
        print(f"Civic1 DPDP Retention ({report.mode}) @ {report.executed_at}")
        for name, res in report.categories.items():
            print(
                f"  - {name}: candidates={res.candidates}, affected={res.affected}, cutoff={res.cutoff_iso}"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
