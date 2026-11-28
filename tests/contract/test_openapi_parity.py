import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class TestOpenApiAndDatasetIntegrity(unittest.TestCase):
    def test_all_authorities_have_verified_http_sources(self):
        for rel in [
            "datasets/authorities/bhubaneswar_odisha_authorities.json",
            "datasets/authorities/odisha_expansion_candidates.json",
        ]:
            data = json.loads((ROOT / rel).read_text(encoding="utf-8"))
            items = data.get("authorities") or data.get("candidates")
            self.assertGreater(len(items), 0)
            for item in items:
                self.assertTrue(
                    item["verification_source"].startswith("https://") or item["verification_source"].startswith("http://"),
                    f"Missing verified source URL for {item['id']}",
                )

    def test_openapi_core_paths_implemented_in_server(self):
        server_src = (ROOT / "backend/runtime_py/server.py").read_text(encoding="utf-8")
        for endpoint in [
            "/v1/health",
            "/v1/auth/otp/request",
            "/v1/auth/otp/verify",
            "/v1/categories",
            "/v1/authorities",
            "/v1/classify",
            "/v1/jurisdictions/resolve",
            "/v1/grievances",
            "/v1/public/issues",
            "/v1/public/map",
            "/v1/notifications",
            "/v1/moderation/cases",
            "/v1/admin/audit-logs",
            "/v1/profile/export",
            "/v1/profile/delete",
        ]:
            self.assertIn(endpoint, server_src, f"Endpoint {endpoint} missing in server.py")
