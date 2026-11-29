"""Operational reliability: bounded-retry outbox worker, circuit breaker, authority staleness detector, escalation evaluator, and backup/restore DR drill."""
from __future__ import annotations
import hashlib
import sqlite3
from contextlib import closing
from dataclasses import dataclass
from datetime import date, datetime, timezone
from pathlib import Path
from typing import Any, Dict, List, Optional


MAX_RETRIES = 5
CIRCUIT_OPEN_THRESHOLD = 3


@dataclass
class OutboxJob:
    job_id: str
    grievance_id: str
    authority_id: str
    idempotency_key: str
    attempts: int = 0
    status: str = "queued"  # queued | succeeded | failed_permanent | deferred_circuit_open
    last_error: Optional[str] = None


class TransactionalOutboxWorker:
    def __init__(self):
        self.consecutive_failures: Dict[str, int] = {}

    def is_circuit_open(self, authority_id: str) -> bool:
        return self.consecutive_failures.get(authority_id, 0) >= CIRCUIT_OPEN_THRESHOLD

    def process(self, job: OutboxJob, deliver_fn) -> OutboxJob:
        if self.is_circuit_open(job.authority_id):
            job.status = "deferred_circuit_open"
            job.last_error = "Circuit breaker open for authority channel; deferred without discarding."
            return job
        if job.attempts >= MAX_RETRIES:
            job.status = "failed_permanent"
            job.last_error = "Bounded retry limit (5) exhausted; surfaced for manual/admin review."
            return job
        job.attempts += 1
        try:
            deliver_fn(job)
            job.status = "succeeded"
            job.last_error = None
            self.consecutive_failures[job.authority_id] = 0
        except Exception as exc:
            self.consecutive_failures[job.authority_id] = self.consecutive_failures.get(job.authority_id, 0) + 1
            job.last_error = str(exc)
            job.status = "failed_permanent" if job.attempts >= MAX_RETRIES else "queued"
        return job


def detect_stale_authorities(authorities: List[Dict[str, Any]], as_of: date, max_age_days: int = 90) -> List[Dict[str, Any]]:
    flagged: List[Dict[str, Any]] = []
    for auth in authorities:
        src = auth.get("verification_source", "")
        vdate_str = auth.get("last_verified_at", "")
        reasons = []
        if not src.startswith("http"):
            reasons.append("missing_verified_source_url")
        try:
            vdate = date.fromisoformat(vdate_str)
            age = (as_of - vdate).days
            if age > max_age_days:
                reasons.append(f"stale_record_{age}_days")
        except Exception:
            reasons.append("invalid_verification_date")
        if reasons:
            flagged.append({"authority_id": auth["id"], "reasons": reasons})
    return flagged


def evaluate_escalation_options(authority: Dict[str, Any], days_since_submission: int, threshold_days: int = 15) -> Dict[str, Any]:
    hierarchy = authority.get("escalation_hierarchy", [])
    eligible = days_since_submission >= threshold_days and len(hierarchy) > 0
    return {
        "authority_id": authority["id"],
        "eligible_for_escalation_guidance": eligible,
        "days_since_submission": days_since_submission,
        "escalation_hierarchy": hierarchy,
        "disclosure": "Civic1 provides escalation preparation based on published hierarchies and does not fabricate statutory deadlines or guarantee escalation outcomes.",
    }


def backup_sqlite_db(source_path: Path, backup_path: Path) -> str:
    backup_path.parent.mkdir(parents=True, exist_ok=True)
    with closing(sqlite3.connect(str(source_path))) as src, closing(sqlite3.connect(str(backup_path))) as dst:
        src.backup(dst)
    return hashlib.sha256(backup_path.read_bytes()).hexdigest()


def restore_sqlite_db(backup_path: Path, target_path: Path, expected_sha256: str) -> bool:
    actual = hashlib.sha256(backup_path.read_bytes()).hexdigest()
    if actual != expected_sha256:
        raise ValueError("Backup integrity check failed: SHA-256 mismatch.")
    target_path.parent.mkdir(parents=True, exist_ok=True)
    with closing(sqlite3.connect(str(backup_path))) as src, closing(sqlite3.connect(str(target_path))) as dst:
        src.backup(dst)
    return True
