import base64
import io
import json
import os
import tempfile
import threading
import unittest
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen
from PIL import Image
from tools.reference_py.auth import MAX_OTP_ATTEMPTS, AuthService
from tools.reference_py.server import create_server
from tools.reference_py.storage import Civic1Store


def _http_json(url: str, method: str = "GET", payload: dict | None = None, headers: dict | None = None):
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    hdrs = {"Content-Type": "application/json"}
    if headers:
        hdrs.update(headers)
    req = Request(url, data=data, headers=hdrs, method=method)
    with urlopen(req) as resp:
        return resp.status, dict(resp.headers), json.loads(resp.read().decode("utf-8"))


class TestCriticalFailureScenarios(unittest.TestCase):
    def test_expired_and_tampered_tokens_rejected(self):
        auth = AuthService()
        expired = auth.issue_token("u1", "citizen", ttl_seconds=-10)
        self.assertIsNone(auth.verify_token(expired))
        valid = auth.issue_token("u1", "citizen", ttl_seconds=60)
        tampered = valid[:-2] + ("AA" if not valid.endswith("AA") else "BB")
        self.assertIsNone(auth.verify_token(tampered))

    def test_rate_limiting_returns_429(self):
        srv = create_server("127.0.0.1", 0, rate_limit_max=5)
        base = f"http://127.0.0.1:{srv.server_address[1]}"
        t = threading.Thread(target=srv.serve_forever, daemon=True)
        t.start()
        try:
            for _ in range(5):
                with urlopen(f"{base}/v1/health") as resp:
                    self.assertEqual(resp.status, 200)
            with self.assertRaises(HTTPError) as ctx:
                urlopen(f"{base}/v1/health")
            self.assertEqual(ctx.exception.code, 429)
        finally:
            srv.shutdown()
            srv.server_close()

    def test_auth_prod_mode_lockout_and_stable_user_lookup(self):
        prev_key = os.environ.pop("JWT_SIGNING_KEY", None)
        try:
            with self.assertRaises(RuntimeError):
                AuthService(dev_mode=False)
        finally:
            if prev_key is not None:
                os.environ["JWT_SIGNING_KEY"] = prev_key

        prod_auth = AuthService(secret="test-prod-secret-key", dev_mode=False)
        otp_resp = prod_auth.request_otp("+919861000099")
        self.assertNotIn("dev_test_otp", otp_resp)

        # Lockout after MAX_OTP_ATTEMPTS failed verifications
        for _ in range(MAX_OTP_ATTEMPTS):
            self.assertFalse(prod_auth.verify_otp("+919861000099", "000000"))
        with self.assertRaises(ValueError):
            prod_auth.request_otp("+919861000099")

        # Stable user lookup across logins & token invalidation after DPDP deletion
        srv = create_server("127.0.0.1", 0)
        base = f"http://127.0.0.1:{srv.server_address[1]}"
        t = threading.Thread(target=srv.serve_forever, daemon=True)
        t.start()
        try:
            _, _, r1 = _http_json(f"{base}/v1/auth/otp/request", "POST", {"identifier": "+919861000077"})
            _, _, v1 = _http_json(f"{base}/v1/auth/otp/verify", "POST", {"identifier": "+919861000077", "code": r1["dev_test_otp"], "display_name": "Ramesh"})
            _, _, r2 = _http_json(f"{base}/v1/auth/otp/request", "POST", {"identifier": "+919861000077"})
            _, _, v2 = _http_json(f"{base}/v1/auth/otp/verify", "POST", {"identifier": "+919861000077", "code": r2["dev_test_otp"], "display_name": "Ramesh"})
            self.assertEqual(v1["user"]["id"], v2["user"]["id"])

            # GET and PATCH /v1/profile
            _, _, prof = _http_json(f"{base}/v1/profile", headers={"Authorization": f"Bearer {v2['access_token']}"})
            self.assertEqual(prof["user"]["id"], v2["user"]["id"])
            _, _, patched = _http_json(
                f"{base}/v1/profile",
                "PATCH",
                {"display_name": "Ramesh B", "preferred_language": "or"},
                headers={"Authorization": f"Bearer {v2['access_token']}"},
            )
            self.assertEqual(patched["user"]["display_name"], "Ramesh B")
            self.assertEqual(patched["user"]["preferred_language"], "or")

            # CORS must not be wildcard *
            _, hdrs, _ = _http_json(f"{base}/v1/health", headers={"Origin": "https://evil.example"})
            self.assertIsNone(hdrs.get("Access-Control-Allow-Origin"))
            _, ok_hdrs, _ = _http_json(f"{base}/v1/health", headers={"Origin": "http://localhost:3000"})
            self.assertEqual(ok_hdrs.get("Access-Control-Allow-Origin"), "http://localhost:3000")

            # Delete user -> token must be rejected
            _http_json(f"{base}/v1/profile/delete", "POST", {}, headers={"Authorization": f"Bearer {v2['access_token']}"})
            with self.assertRaises(HTTPError) as ctx:
                _http_json(f"{base}/v1/grievances", headers={"Authorization": f"Bearer {v2['access_token']}"})
            self.assertEqual(ctx.exception.code, 401)
        finally:
            srv.shutdown()
            srv.server_close()

    def test_evidence_idor_magic_bytes_and_blob_persistence(self):
        srv = create_server("127.0.0.1", 0)
        base = f"http://127.0.0.1:{srv.server_address[1]}"
        t = threading.Thread(target=srv.serve_forever, daemon=True)
        t.start()
        try:
            _, _, r_a = _http_json(f"{base}/v1/auth/otp/request", "POST", {"identifier": "+919861000011"})
            _, _, v_a = _http_json(f"{base}/v1/auth/otp/verify", "POST", {"identifier": "+919861000011", "code": r_a["dev_test_otp"]})
            _, _, r_b = _http_json(f"{base}/v1/auth/otp/request", "POST", {"identifier": "+919861000022"})
            _, _, v_b = _http_json(f"{base}/v1/auth/otp/verify", "POST", {"identifier": "+919861000022", "code": r_b["dev_test_otp"]})
            h_a = {"Authorization": f"Bearer {v_a['access_token']}"}
            h_b = {"Authorization": f"Bearer {v_b['access_token']}"}

            _, _, created = _http_json(f"{base}/v1/grievances", "POST", {
                "title": "Broken streetlight",
                "description": "Streetlight out in Saheed Nagar lane 2",
                "latitude": 20.2895,
                "longitude": 85.8475,
            }, headers=h_a)
            gid = created["id"]

            img = Image.new("RGB", (16, 16), color=(10, 20, 30))
            buf = io.BytesIO()
            img.save(buf, format="JPEG")
            b64_img = base64.b64encode(buf.getvalue()).decode("ascii")

            # Other user cannot attach evidence (IDOR -> 403)
            with self.assertRaises(HTTPError) as ctx403:
                _http_json(f"{base}/v1/grievances/{gid}/evidence", "POST", {
                    "filename": "photo.jpg",
                    "mime_type": "image/jpeg",
                    "content_base64": b64_img,
                }, headers=h_b)
            self.assertEqual(ctx403.exception.code, 403)

            # Missing grievance -> 404
            with self.assertRaises(HTTPError) as ctx404:
                _http_json(f"{base}/v1/grievances/nonexistent-id/evidence", "POST", {
                    "filename": "photo.jpg",
                    "mime_type": "image/jpeg",
                    "content_base64": b64_img,
                }, headers=h_a)
            self.assertEqual(ctx404.exception.code, 404)

            # Invalid magic bytes for PDF -> 400
            with self.assertRaises(HTTPError) as ctx400:
                _http_json(f"{base}/v1/grievances/{gid}/evidence", "POST", {
                    "filename": "fake.pdf",
                    "mime_type": "application/pdf",
                    "content_base64": base64.b64encode(b"NOT_A_PDF").decode("ascii"),
                }, headers=h_a)
            self.assertEqual(ctx400.exception.code, 400)

            # Owner valid upload -> 201 and blob persisted
            st, _, ev_resp = _http_json(f"{base}/v1/grievances/{gid}/evidence", "POST", {
                "filename": "photo.jpg",
                "mime_type": "image/jpeg",
                "content_base64": b64_img,
            }, headers=h_a)
            self.assertEqual(st, 201)
            row = srv.civic1_store.conn.execute(
                "SELECT content_blob FROM evidence_records WHERE id = ?",
                (ev_resp["evidence_id"],),
            ).fetchone()
            self.assertIsNotNone(row["content_blob"])
            self.assertGreater(len(row["content_blob"]), 0)
        finally:
            srv.shutdown()
            srv.server_close()

    def test_idempotency_keys_persist_across_store_restarts(self):
        with tempfile.TemporaryDirectory() as td:
            db_path = str(Path(td) / "civic1.db")
            s1 = Civic1Store(db_path)
            u = s1.create_user("Citizen One")
            g = s1.create_grievance(
                reporter_user_id=u["id"],
                title="Pothole",
                description="Pothole near Saheed Nagar",
                latitude=20.2895,
                longitude=85.8475,
            )
            s1.confirm_and_submit(g["id"], u["id"], "idem-persist-1")
            s1.conn.close()

            s2 = Civic1Store(db_path)
            self.assertIn("idem-persist-1", s2._seen_idempotency)
            with self.assertRaises(ValueError):
                s2.confirm_and_submit(g["id"], u["id"], "idem-persist-1")
            s2.conn.close()
