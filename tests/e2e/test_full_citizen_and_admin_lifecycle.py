import base64
import io
import json
import threading
import unittest
from urllib.error import HTTPError
from urllib.request import Request, urlopen
from PIL import Image
from tools.reference_py.server import create_server


def _req(url: str, method: str = "GET", payload: dict | None = None, headers: dict | None = None):
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    hdrs = {"Content-Type": "application/json"}
    if headers:
        hdrs.update(headers)
    req = Request(url, data=data, headers=hdrs, method=method)
    with urlopen(req) as resp:
        return resp.status, json.loads(resp.read().decode("utf-8"))


class TestFullCitizenAndAdminLifecycle(unittest.TestCase):
    def setUp(self):
        self.srv = create_server("127.0.0.1", 0)
        self.base = f"http://127.0.0.1:{self.srv.server_address[1]}"
        self.thread = threading.Thread(target=self.srv.serve_forever, daemon=True)
        self.thread.start()

    def tearDown(self):
        self.srv.shutdown()
        self.srv.server_close()

    def test_end_to_end_citizen_flow_evidence_exif_community_and_admin_rbac(self):
        # 1. OTP Login (Aadhaar explicitly rejected)
        with self.assertRaises(HTTPError) as ctx:
            _req(f"{self.base}/v1/auth/otp/request", "POST", {"identifier": "123456789012", "channel": "aadhaar"})
        self.assertEqual(ctx.exception.code, 400)

        code_status, otp_resp = _req(f"{self.base}/v1/auth/otp/request", "POST", {"identifier": "+919861000001", "channel": "phone_otp"})
        self.assertEqual(code_status, 202)
        st, auth_resp = _req(f"{self.base}/v1/auth/otp/verify", "POST", {"identifier": "+919861000001", "code": otp_resp["dev_test_otp"], "display_name": "Sita"})
        self.assertEqual(st, 200)
        token = auth_resp["access_token"]
        h = {"Authorization": f"Bearer {token}"}

        # 2. Create public pothole report
        st, created = _req(f"{self.base}/v1/grievances", "POST", {
            "title": "Deep pothole near Saheed Nagar",
            "description": "Large pothole on Saheed Nagar lane causing hazard",
            "latitude": 20.2895,
            "longitude": 85.8475,
        }, headers=h)
        self.assertEqual(st, 201)
        gid = created["id"]

        # 3. Upload JPEG evidence with Pillow EXIF stripping
        img = Image.new("RGB", (32, 32), color=(15, 76, 92))
        buf = io.BytesIO()
        img.save(buf, format="JPEG")
        b64 = base64.b64encode(buf.getvalue()).decode("ascii")
        st, ev = _req(f"{self.base}/v1/grievances/{gid}/evidence", "POST", {
            "filename": "pothole.jpg", "mime_type": "image/jpeg", "content_base64": b64
        }, headers=h)
        self.assertEqual(st, 201)
        self.assertTrue(ev["exif_stripped"])

        # 4. Malicious executable upload rejected
        with self.assertRaises(HTTPError) as ctx:
            _req(f"{self.base}/v1/grievances/{gid}/evidence", "POST", {
                "filename": "malware.exe", "mime_type": "application/octet-stream", "content_base64": b64
            }, headers=h)
        self.assertEqual(ctx.exception.code, 400)

        # 5. Confirm & Submit -> Official Reference -> Verify Resolution
        st, sub = _req(f"{self.base}/v1/grievances/{gid}/confirm-submit", "POST", {}, headers={**h, "Idempotency-Key": "e2e-idem-1"})
        self.assertEqual(st, 200)
        self.assertEqual(sub["internal_status"], "delivered_but_unacknowledged")

        st, ref = _req(f"{self.base}/v1/grievances/{gid}/official-reference", "POST", {"official_reference": "BMC-2026-9988"}, headers=h)
        self.assertEqual(st, 200)
        self.assertEqual(ref["internal_status"], "officially_acknowledged")

        # 6. Public map clustering & community confirmation + moderated comment flagging PII
        st, clusters = _req(f"{self.base}/v1/public/map?min_lat=20.19&max_lat=20.38&min_lon=85.75&max_lon=85.92")
        self.assertEqual(st, 200)
        self.assertGreaterEqual(len(clusters["clusters"]), 1)

        st, conf = _req(f"{self.base}/v1/public/issues/{gid}/confirm", "POST", {"confirmation_type": "still_exists"}, headers=h)
        self.assertEqual(conf["count"], 1)

        st, cmt = _req(f"{self.base}/v1/public/issues/{gid}/comments", "POST", {"body": "Call me on 9861011111 about this"}, headers=h)
        self.assertEqual(cmt["moderation_status"], "flagged")
        self.assertNotIn("9861011111", cmt["body"])

        # 7. Citizen cannot access Admin Moderation Queue (403); Admin token can (200)
        with self.assertRaises(HTTPError) as ctx:
            _req(f"{self.base}/v1/moderation/cases", "GET", headers=h)
        self.assertEqual(ctx.exception.code, 403)

        admin_user = self.srv.civic1_store.create_user("Mod Admin", "en", role="moderator")
        admin_tok = self.srv.auth_service.issue_token(admin_user["id"], "moderator")
        st, cases = _req(f"{self.base}/v1/moderation/cases", "GET", headers={"Authorization": f"Bearer {admin_tok}"})
        self.assertEqual(st, 200)
        self.assertGreaterEqual(len(cases["cases"]), 1)

        # 8. False resolution claim -> citizen disputes -> escalates
        st, disp = _req(f"{self.base}/v1/grievances/{gid}/verify-resolution", "POST", {"confirmed_resolved": False, "notes": "Pothole still open"}, headers=h)
        self.assertEqual(disp["internal_status"], "disputed")
        st, esc = _req(f"{self.base}/v1/grievances/{gid}/escalate", "POST", {"reason": "Marked resolved without repair"}, headers=h)
        self.assertEqual(esc["internal_status"], "escalation_requested")
