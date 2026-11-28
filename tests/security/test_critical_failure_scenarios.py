import json
import threading
import unittest
from urllib.error import HTTPError
from urllib.request import Request, urlopen
from backend.runtime_py.auth import AuthService
from backend.runtime_py.server import create_server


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
