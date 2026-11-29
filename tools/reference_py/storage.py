"""SQLite-backed local storage enforcing public/private isolation, audit logs, and DPDP export/deletion."""
from __future__ import annotations
import json
import sqlite3
import uuid
from datetime import datetime, timezone
from typing import Any, Dict, List, Optional
from .state_machine import GrievanceStatus, transition_status
from .classifier import HybridGrievanceClassifier
from .jurisdiction_router import JurisdictionResolutionEngine
from .adapters import GovernmentSubmissionAdapter


def approx_public_coord(value: float) -> float:
    # ~110-150m grid rounding to protect exact residential locations on public feeds/maps
    return round(value, 3)


class Civic1Store:
    def __init__(self, db_path: str = ":memory:"):
        self.conn = sqlite3.connect(db_path, check_same_thread=False)
        self.conn.row_factory = sqlite3.Row
        self.classifier = HybridGrievanceClassifier()
        self.router = JurisdictionResolutionEngine()
        self.adapter = GovernmentSubmissionAdapter()
        self._init_schema()
        self._seen_idempotency: set[str] = {
            r[0] for r in self.conn.execute("SELECT key FROM idempotency_keys").fetchall()
        }

    def _init_schema(self):
        self.conn.executescript("""
            CREATE TABLE IF NOT EXISTS users (
                id TEXT PRIMARY KEY,
                identifier TEXT UNIQUE,
                display_name TEXT,
                preferred_language TEXT NOT NULL DEFAULT 'en',
                role TEXT NOT NULL DEFAULT 'citizen',
                status TEXT NOT NULL DEFAULT 'active',
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS consent_records (
                id TEXT PRIMARY KEY,
                user_id TEXT NOT NULL,
                purpose TEXT NOT NULL,
                policy_version TEXT NOT NULL,
                granted INTEGER NOT NULL,
                granted_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS grievances (
                id TEXT PRIMARY KEY,
                civic1_code TEXT UNIQUE NOT NULL,
                reporter_user_id TEXT NOT NULL,
                category_id TEXT NOT NULL,
                subcategory_id TEXT NOT NULL,
                title TEXT NOT NULL,
                original_description TEXT NOT NULL,
                public_redacted_description TEXT NOT NULL,
                visibility TEXT NOT NULL,
                internal_status TEXT NOT NULL,
                official_status TEXT,
                official_reference TEXT,
                assigned_authority_id TEXT NOT NULL,
                latitude REAL NOT NULL,
                longitude REAL NOT NULL,
                public_latitude REAL,
                public_longitude REAL,
                emergency_detected INTEGER NOT NULL DEFAULT 0,
                citizen_confirmed_at TEXT,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS status_events (
                id TEXT PRIMARY KEY,
                grievance_id TEXT NOT NULL,
                previous_status TEXT,
                new_status TEXT NOT NULL,
                status_scope TEXT NOT NULL,
                source TEXT NOT NULL,
                actor TEXT NOT NULL,
                official_reference TEXT,
                occurred_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS community_confirmations (
                id TEXT PRIMARY KEY,
                grievance_id TEXT NOT NULL,
                user_id TEXT NOT NULL,
                confirmation_type TEXT NOT NULL,
                created_at TEXT NOT NULL,
                UNIQUE (grievance_id, user_id, confirmation_type)
            );
            CREATE TABLE IF NOT EXISTS audit_events (
                id TEXT PRIMARY KEY,
                actor_user_id TEXT,
                actor_role TEXT NOT NULL,
                action TEXT NOT NULL,
                resource_type TEXT NOT NULL,
                resource_id TEXT NOT NULL,
                occurred_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS idempotency_keys (
                key TEXT PRIMARY KEY,
                grievance_id TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
        """)
        self.conn.commit()

    def create_user(self, display_name: str, preferred_language: str = "en", role: str = "citizen", identifier: Optional[str] = None) -> Dict[str, Any]:
        uid = str(uuid.uuid4())
        now = datetime.now(timezone.utc).isoformat()
        self.conn.execute(
            "INSERT INTO users (id, identifier, display_name, preferred_language, role, status, created_at) VALUES (?, ?, ?, ?, ?, 'active', ?)",
            (uid, identifier, display_name, preferred_language, role, now),
        )
        self.conn.commit()
        return {"id": uid, "display_name": display_name, "preferred_language": preferred_language, "role": role, "status": "active"}

    def get_or_create_user_by_identifier(
        self,
        identifier: str,
        display_name: str = "Citizen",
        preferred_language: str = "en",
        role: str = "citizen",
    ) -> Dict[str, Any]:
        row = self.conn.execute(
            "SELECT id, display_name, preferred_language, role, status FROM users WHERE identifier = ?",
            (identifier,),
        ).fetchone()
        if row:
            if row["status"] != "active":
                raise PermissionError("User account is deleted or inactive.")
            return dict(row)
        return self.create_user(display_name, preferred_language=preferred_language, role=role, identifier=identifier)

    def is_user_active(self, user_id: str) -> bool:
        row = self.conn.execute("SELECT status FROM users WHERE id = ?", (user_id,)).fetchone()
        return bool(row and row["status"] == "active")

    def record_consent(self, user_id: str, purpose: str, policy_version: str, granted: bool = True):
        self.conn.execute(
            "INSERT INTO consent_records (id, user_id, purpose, policy_version, granted, granted_at) VALUES (?, ?, ?, ?, ?, ?)",
            (str(uuid.uuid4()), user_id, purpose, policy_version, 1 if granted else 0, datetime.now(timezone.utc).isoformat()),
        )
        self.conn.commit()

    def create_grievance(
        self,
        *,
        reporter_user_id: str,
        title: str,
        description: str,
        latitude: float,
        longitude: float,
        language: str = "en",
        visibility_override: Optional[str] = None,
        address_hint: str = "",
    ) -> Dict[str, Any]:
        cls = self.classifier.classify(description, language=language)
        route = self.router.resolve(
            latitude=latitude,
            longitude=longitude,
            category_id=cls["category_id"],
            subcategory_id=cls["subcategory_id"],
            description=description,
            address_hint=address_hint,
        )
        # Sensitive categories MUST default to private; never auto-publish private categories
        visibility = cls["default_visibility"]
        if visibility_override == "private":
            visibility = "private"
        elif visibility_override == "public" and cls["default_visibility"] == "public":
            visibility = "public"

        gid = str(uuid.uuid4())
        code = f"C1-OD-{gid[:8].upper()}"
        now = datetime.now(timezone.utc).isoformat()
        initial_status = GrievanceStatus.AWAITING_CLARIFICATION if cls["needs_clarification"] else GrievanceStatus.READY_FOR_SUBMISSION
        pub_lat = approx_public_coord(latitude) if visibility == "public" else None
        pub_lon = approx_public_coord(longitude) if visibility == "public" else None

        self.conn.execute(
            """INSERT INTO grievances (
                id, civic1_code, reporter_user_id, category_id, subcategory_id, title,
                original_description, public_redacted_description, visibility, internal_status,
                assigned_authority_id, latitude, longitude, public_latitude, public_longitude,
                emergency_detected, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                gid, code, reporter_user_id, cls["category_id"], cls["subcategory_id"], title,
                description, cls["public_redacted_preview"], visibility, initial_status.value,
                route["primary_authority"]["id"], latitude, longitude, pub_lat, pub_lon,
                1 if cls["emergency"]["is_emergency"] else 0, now,
            ),
        )
        self.conn.execute(
            "INSERT INTO status_events (id, grievance_id, previous_status, new_status, status_scope, source, actor, occurred_at) VALUES (?, ?, ?, ?, 'internal', 'classifier', ?, ?)",
            (str(uuid.uuid4()), gid, GrievanceStatus.DRAFT.value, initial_status.value, reporter_user_id, now),
        )
        self.conn.commit()
        return {
            "id": gid,
            "civic1_code": code,
            "visibility": visibility,
            "internal_status": initial_status.value,
            "classification": cls,
            "routing": route,
        }

    def confirm_and_submit(self, grievance_id: str, actor_user_id: str, idempotency_key: str) -> Dict[str, Any]:
        row = self.conn.execute("SELECT * FROM grievances WHERE id = ?", (grievance_id,)).fetchone()
        if not row:
            raise KeyError("Grievance not found")
        if row["reporter_user_id"] != actor_user_id:
            raise PermissionError("Only the reporting citizen may confirm submission.")

        authority = self.router.authorities[row["assigned_authority_id"]]
        current = GrievanceStatus(row["internal_status"])
        if current == GrievanceStatus.AWAITING_CLARIFICATION:
            ev = transition_status(current, GrievanceStatus.READY_FOR_SUBMISSION, source="citizen", actor=actor_user_id)
            self._save_event(grievance_id, ev)
            current = GrievanceStatus.READY_FOR_SUBMISSION
        if current == GrievanceStatus.READY_FOR_SUBMISSION:
            ev = transition_status(current, GrievanceStatus.AWAITING_CITIZEN_CONFIRMATION, source="citizen", actor=actor_user_id)
            self._save_event(grievance_id, ev)
            current = GrievanceStatus.AWAITING_CITIZEN_CONFIRMATION

        ev_q = transition_status(current, GrievanceStatus.QUEUED, source="citizen_confirmation", actor=actor_user_id)
        self._save_event(grievance_id, ev_q)
        ev_att = transition_status(GrievanceStatus.QUEUED, GrievanceStatus.SUBMISSION_ATTEMPTED, source="adapter", actor="system")
        self._save_event(grievance_id, ev_att)

        res = self.adapter.prepare_and_submit(
            grievance=dict(row),
            authority=authority,
            idempotency_key=idempotency_key,
            citizen_confirmed=True,
            seen_idempotency_keys=self._seen_idempotency,
        )
        final_status = GrievanceStatus.DELIVERED_UNACKNOWLEDGED if res.submission_status in {"delivered_unacknowledged", "assisted_ready", "manual_packet_ready"} else GrievanceStatus.SUBMISSION_FAILED
        ev_final = transition_status(GrievanceStatus.SUBMISSION_ATTEMPTED, final_status, source=res.adapter_name, actor="system")
        self._save_event(grievance_id, ev_final)

        self.conn.execute(
            "INSERT OR IGNORE INTO idempotency_keys (key, grievance_id, created_at) VALUES (?, ?, ?)",
            (idempotency_key, grievance_id, datetime.now(timezone.utc).isoformat()),
        )
        self.conn.execute(
            "UPDATE grievances SET internal_status = ?, citizen_confirmed_at = ? WHERE id = ?",
            (final_status.value, datetime.now(timezone.utc).isoformat(), grievance_id),
        )
        self.conn.commit()
        return {
            "grievance_id": grievance_id,
            "internal_status": final_status.value,
            "official_status": None,
            "adapter_result": res.__dict__,
        }

    def get_grievance(self, grievance_id: str, requester_user_id: Optional[str], requester_role: str = "citizen") -> Dict[str, Any]:
        row = self.conn.execute("SELECT * FROM grievances WHERE id = ?", (grievance_id,)).fetchone()
        if not row:
            raise KeyError("Grievance not found")
        if row["visibility"] == "private" and row["reporter_user_id"] != requester_user_id and requester_role not in {"moderator", "super_admin"}:
            raise PermissionError("Unauthorized access to private grievance.")
        data = dict(row)
        if row["reporter_user_id"] != requester_user_id and requester_role not in {"moderator", "super_admin"}:
            # Public viewer gets redacted text and rounded location only
            data["original_description"] = data["public_redacted_description"]
            data["latitude"] = data["public_latitude"]
            data["longitude"] = data["public_longitude"]
        return data

    def list_public_issues(self) -> List[Dict[str, Any]]:
        rows = self.conn.execute(
            """SELECT id, civic1_code, category_id, subcategory_id, title,
                      public_redacted_description AS description, visibility,
                      internal_status, official_status, assigned_authority_id,
                      public_latitude AS latitude, public_longitude AS longitude, created_at
               FROM grievances WHERE visibility = 'public' ORDER BY created_at DESC"""
        ).fetchall()
        return [dict(r) for r in rows]

    def export_user_data(self, user_id: str) -> Dict[str, Any]:
        user = dict(self.conn.execute("SELECT * FROM users WHERE id = ?", (user_id,)).fetchone())
        consents = [dict(r) for r in self.conn.execute("SELECT * FROM consent_records WHERE user_id = ?", (user_id,)).fetchall()]
        grievances = [dict(r) for r in self.conn.execute("SELECT * FROM grievances WHERE reporter_user_id = ?", (user_id,)).fetchall()]
        self._audit(user_id, "citizen", "dpdp_data_export", "user", user_id)
        return {"user": user, "consents": consents, "grievances": grievances}

    def delete_user_account(self, user_id: str) -> Dict[str, Any]:
        self.conn.execute(
            "UPDATE users SET display_name = '[DELETED]', identifier = NULL, status = 'deleted' WHERE id = ?",
            (user_id,),
        )
        self.conn.execute("DELETE FROM consent_records WHERE user_id = ?", (user_id,))
        self.conn.execute(
            """UPDATE grievances
               SET title = '[REDACTED]',
                   original_description = '[REDACTED_DPDP_DELETED]',
                   public_redacted_description = '[REDACTED_DPDP_DELETED]',
                   latitude = ROUND(latitude, 2),
                   longitude = ROUND(longitude, 2),
                   public_latitude = CASE WHEN public_latitude IS NOT NULL THEN ROUND(public_latitude, 2) ELSE NULL END,
                   public_longitude = CASE WHEN public_longitude IS NOT NULL THEN ROUND(public_longitude, 2) ELSE NULL END
               WHERE reporter_user_id = ?""",
            (user_id,),
        )
        try:
            self.conn.execute(
                "UPDATE evidence_records SET filename = '[REDACTED]', content_blob = NULL WHERE uploader_user_id = ?",
                (user_id,),
            )
        except sqlite3.OperationalError:
            pass
        self._audit(user_id, "citizen", "dpdp_account_deletion", "user", user_id)
        self.conn.commit()
        return {"user_id": user_id, "status": "deleted"}

    def _save_event(self, grievance_id: str, ev):
        self.conn.execute(
            "INSERT INTO status_events (id, grievance_id, previous_status, new_status, status_scope, source, actor, official_reference, occurred_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (str(uuid.uuid4()), grievance_id, ev.previous_status, ev.new_status, ev.status_scope, ev.source, ev.actor, ev.official_reference, ev.timestamp),
        )

    def _audit(self, actor_id: str, role: str, action: str, rtype: str, rid: str):
        self.conn.execute(
            "INSERT INTO audit_events (id, actor_user_id, actor_role, action, resource_type, resource_id, occurred_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
            (str(uuid.uuid4()), actor_id, role, action, rtype, rid, datetime.now(timezone.utc).isoformat()),
        )
        self.conn.commit()
