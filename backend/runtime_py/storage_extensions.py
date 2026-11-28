"""Extended Civic1Store operations: official references, escalations, resolution verification, community, moderation, notifications, and map clustering."""
from __future__ import annotations
import json
import re
import uuid
from datetime import datetime, timezone
from typing import Any, Dict, List, Optional
from .state_machine import GrievanceStatus, transition_status
from .jurisdiction_router import haversine_meters

ABUSIVE_TERMS = re.compile(r"\b(kill|bomb|doxx|threaten|harass)\b", re.IGNORECASE)


def ensure_extended_tables(conn):
    conn.executescript("""
        CREATE TABLE IF NOT EXISTS comments (
            id TEXT PRIMARY KEY,
            grievance_id TEXT NOT NULL,
            author_user_id TEXT NOT NULL,
            body TEXT NOT NULL,
            moderation_status TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS moderation_cases (
            id TEXT PRIMARY KEY,
            target_type TEXT NOT NULL,
            target_id TEXT NOT NULL,
            reason_code TEXT NOT NULL,
            status TEXT NOT NULL,
            reviewer_user_id TEXT,
            resolution_notes TEXT,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS notifications (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            event_type TEXT NOT NULL,
            lockscreen_safe_title TEXT NOT NULL,
            detail_body TEXT NOT NULL,
            read_flag INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS escalations (
            id TEXT PRIMARY KEY,
            grievance_id TEXT NOT NULL,
            target_authority_id TEXT NOT NULL,
            reason TEXT NOT NULL,
            status TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS evidence_records (
            id TEXT PRIMARY KEY,
            grievance_id TEXT NOT NULL,
            uploader_user_id TEXT NOT NULL,
            filename TEXT NOT NULL,
            mime_type TEXT NOT NULL,
            size_bytes INTEGER,
            sha256_hash TEXT NOT NULL,
            public_sha256_hash TEXT,
            exif_stripped INTEGER NOT NULL,
            content_blob BLOB,
            created_at TEXT NOT NULL
        );
    """)
    conn.commit()


def emit_notification(conn, user_id: str, event_type: str, safe_title: str, detail_body: str):
    # Section 34: Never expose sensitive grievance details on lock screens by default
    conn.execute(
        "INSERT INTO notifications (id, user_id, event_type, lockscreen_safe_title, detail_body, read_flag, created_at) VALUES (?, ?, ?, ?, ?, 0, ?)",
        (str(uuid.uuid4()), user_id, event_type, safe_title, detail_body, datetime.now(timezone.utc).isoformat()),
    )
    conn.commit()


def record_official_reference(store, grievance_id: str, actor_user_id: str, official_ref: str) -> Dict[str, Any]:
    ensure_extended_tables(store.conn)
    row = store.conn.execute("SELECT * FROM grievances WHERE id = ?", (grievance_id,)).fetchone()
    if not row:
        raise KeyError("Grievance not found")
    if row["reporter_user_id"] != actor_user_id:
        raise PermissionError("Only the reporting citizen may attach an official reference.")
    if not official_ref.strip():
        raise ValueError("Official reference number cannot be empty.")

    current = GrievanceStatus(row["internal_status"])
    ev = transition_status(
        current,
        GrievanceStatus.OFFICIALLY_ACKNOWLEDGED,
        source="citizen_recorded",
        actor=actor_user_id,
        status_scope="official",
        official_reference=official_ref.strip(),
    )
    store._save_event(grievance_id, ev)
    store.conn.execute(
        "UPDATE grievances SET internal_status = ?, official_status = ?, official_reference = ? WHERE id = ?",
        (GrievanceStatus.OFFICIALLY_ACKNOWLEDGED.value, "officially_acknowledged", official_ref.strip(), grievance_id),
    )
    emit_notification(store.conn, actor_user_id, "official_acknowledgement", "Civic1 Grievance Update", f"Official reference {official_ref.strip()} linked.")
    store.conn.commit()
    return {"grievance_id": grievance_id, "internal_status": "officially_acknowledged", "official_reference": official_ref.strip()}


def verify_resolution(store, grievance_id: str, actor_user_id: str, confirmed_resolved: bool, notes: str = "") -> Dict[str, Any]:
    ensure_extended_tables(store.conn)
    row = store.conn.execute("SELECT * FROM grievances WHERE id = ?", (grievance_id,)).fetchone()
    if not row:
        raise KeyError("Grievance not found")
    if row["reporter_user_id"] != actor_user_id:
        raise PermissionError("Only the reporting citizen may verify or dispute resolution.")
    current = GrievanceStatus(row["internal_status"])
    # Allow transitioning through resolution_reported if authority reported resolution externally
    if current in {GrievanceStatus.OFFICIALLY_ACKNOWLEDGED, GrievanceStatus.IN_PROGRESS, GrievanceStatus.ASSIGNED}:
        ev_in = transition_status(current, GrievanceStatus.IN_PROGRESS, source="system", actor="system") if current == GrievanceStatus.OFFICIALLY_ACKNOWLEDGED else None
        if ev_in:
            store._save_event(grievance_id, ev_in)
            current = GrievanceStatus.IN_PROGRESS
        ev_rep = transition_status(current, GrievanceStatus.RESOLUTION_REPORTED, source="authority_report", actor="authority")
        store._save_event(grievance_id, ev_rep)
        current = GrievanceStatus.RESOLUTION_REPORTED

    target = GrievanceStatus.RESOLVED if confirmed_resolved else GrievanceStatus.DISPUTED
    ev = transition_status(current, target, source="citizen_verification", actor=actor_user_id, supporting_info={"notes": notes})
    store._save_event(grievance_id, ev)
    store.conn.execute("UPDATE grievances SET internal_status = ? WHERE id = ?", (target.value, grievance_id))
    emit_notification(store.conn, actor_user_id, "resolution_verified" if confirmed_resolved else "resolution_disputed", "Civic1 Status Updated", f"Grievance marked {target.value}.")
    store.conn.commit()
    return {"grievance_id": grievance_id, "internal_status": target.value, "verified_by_citizen": confirmed_resolved}


def escalate_grievance(store, grievance_id: str, actor_user_id: str, reason: str) -> Dict[str, Any]:
    ensure_extended_tables(store.conn)
    row = store.conn.execute("SELECT * FROM grievances WHERE id = ?", (grievance_id,)).fetchone()
    if not row:
        raise KeyError("Grievance not found")
    if row["reporter_user_id"] != actor_user_id:
        raise PermissionError("Only the reporting citizen may request escalation.")
    current = GrievanceStatus(row["internal_status"])
    ev = transition_status(current, GrievanceStatus.ESCALATION_REQUESTED, source="citizen_escalation", actor=actor_user_id, supporting_info={"reason": reason})
    store._save_event(grievance_id, ev)
    store.conn.execute("UPDATE grievances SET internal_status = ? WHERE id = ?", (GrievanceStatus.ESCALATION_REQUESTED.value, grievance_id))
    esc_id = str(uuid.uuid4())
    store.conn.execute(
        "INSERT INTO escalations (id, grievance_id, target_authority_id, reason, status, created_at) VALUES (?, ?, ?, ?, 'requested', ?)",
        (esc_id, grievance_id, row["assigned_authority_id"], reason, datetime.now(timezone.utc).isoformat()),
    )
    store.conn.commit()
    return {"escalation_id": esc_id, "grievance_id": grievance_id, "internal_status": "escalation_requested"}


def add_community_confirmation(store, grievance_id: str, user_id: str, confirmation_type: str = "still_exists") -> Dict[str, Any]:
    row = store.conn.execute("SELECT visibility FROM grievances WHERE id = ?", (grievance_id,)).fetchone()
    if not row or row["visibility"] != "public":
        raise PermissionError("Community participation is restricted to public infrastructure issues.")
    store.conn.execute(
        "INSERT OR IGNORE INTO community_confirmations (id, grievance_id, user_id, confirmation_type, created_at) VALUES (?, ?, ?, ?, ?)",
        (str(uuid.uuid4()), grievance_id, user_id, confirmation_type, datetime.now(timezone.utc).isoformat()),
    )
    store.conn.commit()
    count = store.conn.execute(
        "SELECT COUNT(*) AS c FROM community_confirmations WHERE grievance_id = ? AND confirmation_type = ?",
        (grievance_id, confirmation_type),
    ).fetchone()["c"]
    return {"grievance_id": grievance_id, "confirmation_type": confirmation_type, "count": count, "trust_label": "community_confirmed"}


def add_moderated_comment(store, grievance_id: str, user_id: str, body: str) -> Dict[str, Any]:
    ensure_extended_tables(store.conn)
    row = store.conn.execute("SELECT visibility FROM grievances WHERE id = ?", (grievance_id,)).fetchone()
    if not row or row["visibility"] != "public":
        raise PermissionError("Public comments are restricted to public issues.")
    redacted_body, pii = store.classifier.scan_and_redact_pii(body)
    flagged = bool(ABUSIVE_TERMS.search(body)) or bool(pii)
    status = "flagged" if flagged else "approved"
    cid = str(uuid.uuid4())
    now = datetime.now(timezone.utc).isoformat()
    store.conn.execute(
        "INSERT INTO comments (id, grievance_id, author_user_id, body, moderation_status, created_at) VALUES (?, ?, ?, ?, ?, ?)",
        (cid, grievance_id, user_id, redacted_body, status, now),
    )
    if flagged:
        store.conn.execute(
            "INSERT INTO moderation_cases (id, target_type, target_id, reason_code, status, created_at) VALUES (?, 'comment', ?, ?, 'open', ?)",
            (str(uuid.uuid4()), cid, "automated_abuse_or_pii_flag", now),
        )
    store.conn.commit()
    return {"comment_id": cid, "moderation_status": status, "body": redacted_body}


def cluster_public_map(store, min_lat: float, max_lat: float, min_lon: float, max_lon: float) -> List[Dict[str, Any]]:
    issues = store.list_public_issues()
    buckets: Dict[tuple, List[Dict[str, Any]]] = {}
    for iss in issues:
        lat, lon = iss.get("latitude"), iss.get("longitude")
        if lat is None or lon is None:
            continue
        if not (min_lat <= lat <= max_lat and min_lon <= lon <= max_lon):
            continue
        key = (round(lat, 2), round(lon, 2))
        buckets.setdefault(key, []).append(iss)
    return [
        {
            "cluster_lat": k[0],
            "cluster_lon": k[1],
            "count": len(v),
            "categories": sorted({i["category_id"] for i in v}),
            "sample_codes": [i["civic1_code"] for i in v[:5]],
        }
        for k, v in buckets.items()
    ]
