"""Full OpenAPI v1 HTTP JSON API server with JWT auth, RBAC, rate limiting, EXIF-safe evidence, map clustering, and moderation."""
from __future__ import annotations
import base64
import json
import os
import uuid
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import parse_qs, urlparse
from .auth import AuthService, SlidingWindowRateLimiter
from .evidence import EvidenceValidationError, validate_and_sanitize_evidence
from .storage import Civic1Store
from .storage_extensions import (
    add_community_confirmation,
    add_moderated_comment,
    cluster_public_map,
    ensure_extended_tables,
    escalate_grievance,
    record_official_reference,
    verify_resolution,
)


def create_server(
    host: str = "127.0.0.1",
    port: int = 8080,
    store: Civic1Store | None = None,
    rate_limit_max: int = 200,
) -> HTTPServer:
    db = store or Civic1Store(":memory:")
    ensure_extended_tables(db.conn)
    auth = AuthService(is_user_active=db.is_user_active)
    limiter = SlidingWindowRateLimiter(max_requests=rate_limit_max, window_seconds=60)
    allowed_origins = {
        o.strip()
        for o in os.environ.get("CIVIC1_CORS_ORIGINS", "http://localhost:3000,http://127.0.0.1:3000").split(",")
        if o.strip()
    }

    class Handler(BaseHTTPRequestHandler):
        def _send(self, code: int, payload: dict):
            body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            origin = self.headers.get("Origin")
            if origin and origin in allowed_origins:
                self.send_header("Access-Control-Allow-Origin", origin)
                self.send_header("Vary", "Origin")
            self.send_header("Access-Control-Allow-Headers", "Content-Type, Authorization, Idempotency-Key")
            self.send_header("Access-Control-Allow-Methods", "GET, POST, PATCH, PUT, OPTIONS")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def _json_body(self) -> dict:
            length = int(self.headers.get("Content-Length", "0"))
            return json.loads(self.rfile.read(length).decode("utf-8")) if length else {}

        def _claims(self):
            hdr = self.headers.get("Authorization", "")
            if not hdr.startswith("Bearer "):
                return None
            return auth.verify_token(hdr[7:].strip())

        def _check_rate_limit(self) -> bool:
            key = self.client_address[0]
            if not limiter.allow(key):
                self._send(429, {"error": "rate_limit_exceeded", "message": "Too many requests; please retry shortly."})
                return False
            return True

        def log_message(self, format, *args):
            return

        def do_OPTIONS(self):
            self._send(200, {"ok": True})

        def do_GET(self):
            if not self._check_rate_limit():
                return
            parsed = urlparse(self.path)
            path = parsed.path
            qs = parse_qs(parsed.query)

            if path == "/v1/health":
                return self._send(200, {"status": "ok", "pilot_geography": "Bhubaneswar, Odisha", "runtime": "python_reference_v1"})
            if path == "/v1/categories":
                return self._send(200, {"categories": db.classifier.catalog})
            if path == "/v1/authorities":
                return self._send(200, {"authorities": list(db.router.authorities.values())})
            if path == "/v1/public/issues":
                issues = db.list_public_issues()
                cat = qs.get("category_id", [None])[0]
                if cat:
                    issues = [i for i in issues if i["category_id"] == cat]
                return self._send(200, {"issues": issues})
            if path == "/v1/public/map":
                min_lat = float(qs.get("min_lat", ["20.15"])[0])
                max_lat = float(qs.get("max_lat", ["20.42"])[0])
                min_lon = float(qs.get("min_lon", ["85.70"])[0])
                max_lon = float(qs.get("max_lon", ["85.95"])[0])
                return self._send(200, {"clusters": cluster_public_map(db, min_lat, max_lat, min_lon, max_lon)})

            claims = self._claims()
            if not claims:
                return self._send(401, {"error": "unauthorized"})

            if path == "/v1/profile":
                row = db.conn.execute(
                    "SELECT id, display_name, preferred_language, role, status, created_at FROM users WHERE id = ?",
                    (claims["sub"],),
                ).fetchone()
                if not row:
                    return self._send(404, {"error": "not_found"})
                return self._send(200, {"user": dict(row)})
            if path == "/v1/grievances":
                rows = db.conn.execute("SELECT * FROM grievances WHERE reporter_user_id = ? ORDER BY created_at DESC", (claims["sub"],)).fetchall()
                return self._send(200, {"grievances": [dict(r) for r in rows]})
            if path.startswith("/v1/grievances/") and path.count("/") == 3:
                gid = path.split("/")[3]
                try:
                    return self._send(200, db.get_grievance(gid, claims["sub"], claims["role"]))
                except KeyError:
                    return self._send(404, {"error": "not_found"})
                except PermissionError as e:
                    return self._send(403, {"error": "forbidden", "message": str(e)})
            if path == "/v1/notifications":
                rows = db.conn.execute("SELECT * FROM notifications WHERE user_id = ? ORDER BY created_at DESC", (claims["sub"],)).fetchall()
                return self._send(200, {"notifications": [dict(r) for r in rows]})
            if path in {"/v1/moderation/cases", "/v1/admin/audit-logs", "/v1/admin/metrics"}:
                if claims["role"] not in {"moderator", "registry_admin", "super_admin"}:
                    return self._send(403, {"error": "forbidden", "message": "Administrative role required."})
                if path == "/v1/moderation/cases":
                    rows = db.conn.execute("SELECT * FROM moderation_cases ORDER BY created_at DESC").fetchall()
                    return self._send(200, {"cases": [dict(r) for r in rows]})
                if path == "/v1/admin/audit-logs":
                    rows = [dict(r) for r in db.conn.execute("SELECT * FROM audit_events ORDER BY occurred_at DESC").fetchall()]
                    return self._send(200, {"audit_logs": rows, "audit_events": rows})
                if path == "/v1/admin/metrics":
                    total = db.conn.execute("SELECT COUNT(*) AS c FROM grievances").fetchone()["c"]
                    pub = db.conn.execute("SELECT COUNT(*) AS c FROM grievances WHERE visibility = 'public'").fetchone()["c"]
                    open_mod = db.conn.execute("SELECT COUNT(*) AS c FROM moderation_cases WHERE status = 'open'").fetchone()["c"]
                    return self._send(200, {"total_grievances": total, "public_issues": pub, "private_grievances": total - pub, "open_moderation_cases": open_mod})
            return self._send(404, {"error": "not_found"})

        def do_POST(self):
            if not self._check_rate_limit():
                return
            path = urlparse(self.path).path
            body = self._json_body()

            if path == "/v1/auth/otp/request":
                try:
                    return self._send(202, auth.request_otp(body["identifier"], body.get("channel", "phone_otp")))
                except ValueError as e:
                    code = 429 if "locked" in str(e).lower() else 400
                    return self._send(code, {"error": "invalid_request", "message": str(e)})
            if path == "/v1/auth/otp/verify":
                identifier = body.get("identifier", "")
                if not auth.verify_otp(identifier, body.get("code", "")):
                    return self._send(401, {"error": "invalid_otp"})
                role = body.get("role", "citizen")
                # Never allow self-escalation to admin via public OTP endpoint unless pre-seeded
                if role != "citizen":
                    role = "citizen"
                try:
                    user = db.get_or_create_user_by_identifier(
                        identifier,
                        body.get("display_name", "Citizen"),
                        body.get("language", "en"),
                        role=role,
                    )
                except PermissionError as e:
                    return self._send(403, {"error": "account_deleted", "message": str(e)})
                token = auth.issue_token(user["id"], user["role"])
                return self._send(200, {"user": user, "access_token": token, "token_type": "Bearer"})
            if path == "/v1/classify":
                return self._send(200, db.classifier.classify(body.get("description", ""), body.get("language", "en")))
            if path == "/v1/jurisdictions/resolve":
                res = db.router.resolve(
                    latitude=float(body["latitude"]),
                    longitude=float(body["longitude"]),
                    category_id=body["category_id"],
                    subcategory_id=body.get("subcategory_id", "general_other"),
                    description=body.get("description", ""),
                    address_hint=body.get("address_hint", ""),
                )
                return self._send(200, res)

            claims = self._claims()
            if not claims:
                return self._send(401, {"error": "unauthorized"})

            if path == "/v1/profile":
                row = db.conn.execute(
                    "SELECT id, display_name, preferred_language, role, status, created_at FROM users WHERE id = ?",
                    (claims["sub"],),
                ).fetchone()
                if not row:
                    return self._send(404, {"error": "not_found"})
                return self._send(200, {"user": dict(row)})
            if path == "/v1/grievances":
                created = db.create_grievance(
                    reporter_user_id=claims["sub"],
                    title=body["title"],
                    description=body["description"],
                    latitude=float(body["latitude"]),
                    longitude=float(body["longitude"]),
                    language=body.get("language", "en"),
                    visibility_override=body.get("visibility"),
                    address_hint=body.get("address_hint", ""),
                )
                return self._send(201, created)
            if path.startswith("/v1/grievances/") and path.endswith("/confirm-submit"):
                gid = path.split("/")[3]
                idem = self.headers.get("Idempotency-Key") or body.get("idempotency_key") or f"auto-{gid}"
                try:
                    return self._send(200, db.confirm_and_submit(gid, claims["sub"], idem))
                except (PermissionError, ValueError, KeyError) as e:
                    code = 403 if isinstance(e, PermissionError) else (404 if isinstance(e, KeyError) else 409)
                    return self._send(code, {"error": str(e)})
            if path.startswith("/v1/grievances/") and path.endswith("/official-reference"):
                gid = path.split("/")[3]
                try:
                    return self._send(200, record_official_reference(db, gid, claims["sub"], body.get("official_reference", "")))
                except Exception as e:
                    return self._send(400, {"error": str(e)})
            if path.startswith("/v1/grievances/") and path.endswith("/verify-resolution"):
                gid = path.split("/")[3]
                try:
                    return self._send(200, verify_resolution(db, gid, claims["sub"], bool(body.get("confirmed_resolved")), body.get("notes", "")))
                except Exception as e:
                    return self._send(400, {"error": str(e)})
            if path.startswith("/v1/grievances/") and path.endswith("/escalate"):
                gid = path.split("/")[3]
                try:
                    return self._send(200, escalate_grievance(db, gid, claims["sub"], body.get("reason", "No timely response")))
                except Exception as e:
                    return self._send(400, {"error": str(e)})
            if path.startswith("/v1/grievances/") and path.endswith("/evidence"):
                gid = path.split("/")[3]
                row = db.conn.execute("SELECT reporter_user_id FROM grievances WHERE id = ?", (gid,)).fetchone()
                if not row:
                    return self._send(404, {"error": "not_found", "message": "Grievance not found."})
                if row["reporter_user_id"] != claims["sub"]:
                    return self._send(403, {"error": "forbidden", "message": "Only the reporting citizen may attach evidence."})
                try:
                    raw = base64.b64decode(body["content_base64"])
                    meta = validate_and_sanitize_evidence(filename=body["filename"], mime_type=body["mime_type"], raw_bytes=raw)
                    sanitized_bytes = meta.pop("_sanitized_bytes")
                    eid = str(uuid.uuid4())
                    db.conn.execute(
                        "INSERT INTO evidence_records (id, grievance_id, uploader_user_id, filename, mime_type, size_bytes, sha256_hash, public_sha256_hash, exif_stripped, content_blob, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                        (
                            eid,
                            gid,
                            claims["sub"],
                            meta["filename"],
                            meta["mime_type"],
                            meta["size_bytes"],
                            meta["sha256_hash"],
                            meta["public_sha256_hash"],
                            1 if meta["exif_stripped"] else 0,
                            sanitized_bytes,
                            datetime.now(timezone.utc).isoformat(),
                        ),
                    )
                    db.conn.commit()
                    return self._send(201, {"evidence_id": eid, **meta})
                except EvidenceValidationError as e:
                    return self._send(400, {"error": "invalid_evidence", "message": str(e)})
            if path.startswith("/v1/public/issues/") and path.endswith("/confirm"):
                gid = path.split("/")[4]
                try:
                    return self._send(200, add_community_confirmation(db, gid, claims["sub"], body.get("confirmation_type", "still_exists")))
                except PermissionError as e:
                    return self._send(403, {"error": str(e)})
            if path.startswith("/v1/public/issues/") and path.endswith("/comments"):
                gid = path.split("/")[4]
                try:
                    return self._send(201, add_moderated_comment(db, gid, claims["sub"], body.get("body", "")))
                except PermissionError as e:
                    return self._send(403, {"error": str(e)})
            if path == "/v1/profile/export":
                return self._send(200, db.export_user_data(claims["sub"]))
            if path == "/v1/profile/delete":
                return self._send(202, db.delete_user_account(claims["sub"]))
            return self._send(404, {"error": "not_found"})

        def do_PATCH(self):
            if not self._check_rate_limit():
                return
            path = urlparse(self.path).path
            claims = self._claims()
            if not claims:
                return self._send(401, {"error": "unauthorized"})
            if path == "/v1/profile":
                body = self._json_body()
                row = db.conn.execute(
                    "SELECT id, display_name, preferred_language FROM users WHERE id = ?",
                    (claims["sub"],),
                ).fetchone()
                if not row:
                    return self._send(404, {"error": "not_found"})
                display_name = body.get("display_name", row["display_name"])
                preferred_language = body.get("preferred_language", body.get("language", row["preferred_language"]))
                if preferred_language not in {"en", "hi", "or"}:
                    return self._send(400, {"error": "invalid_language", "message": "Supported languages: en, hi, or."})
                db.conn.execute(
                    "UPDATE users SET display_name = ?, preferred_language = ? WHERE id = ?",
                    (display_name, preferred_language, claims["sub"]),
                )
                db.conn.commit()
                updated = db.conn.execute(
                    "SELECT id, display_name, preferred_language, role, status, created_at FROM users WHERE id = ?",
                    (claims["sub"],),
                ).fetchone()
                return self._send(200, {"user": dict(updated)})
            return self._send(404, {"error": "not_found"})

    srv = HTTPServer((host, port), Handler)
    srv.auth_service = auth
    srv.civic1_store = db
    return srv
