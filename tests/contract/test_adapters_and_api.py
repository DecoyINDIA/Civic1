import json
import threading
import unittest
from urllib.request import Request, urlopen
from backend.runtime_py.storage import Civic1Store
from backend.runtime_py.duplicate_detector import find_potential_duplicates
from backend.runtime_py.server import create_server


class TestAdaptersDuplicatesAndHttpApi(unittest.TestCase):
    def setUp(self):
        self.store = Civic1Store(":memory:")
        self.user = self.store.create_user("Ramesh", "or")

    def test_idempotency_and_honest_submission_status(self):
        g = self.store.create_grievance(
            reporter_user_id=self.user["id"],
            title="Garbage pile in Saheed Nagar",
            description="Garbage accumulation not cleared for 3 days near Saheed Nagar market",
            latitude=20.289,
            longitude=85.847,
        )
        res = self.store.confirm_and_submit(g["id"], self.user["id"], idempotency_key="idem-001")
        # BMC uses Level B official email; MUST NEVER fabricate official acknowledgement
        self.assertEqual(res["internal_status"], "delivered_but_unacknowledged")
        self.assertIsNone(res["official_status"])
        self.assertIsNone(res["adapter_result"]["official_reference"])

        # Re-submitting with same idempotency key is rejected
        with self.assertRaises(ValueError):
            self.store.adapter.prepare_and_submit(
                grievance=g,
                authority=self.store.router.authorities["IN-OD-BBSR-BMC"],
                idempotency_key="idem-001",
                citizen_confirmed=True,
                seen_idempotency_keys=self.store._seen_idempotency,
            )

    def test_duplicate_detection_for_public_issues_only(self):
        self.store.create_grievance(
            reporter_user_id=self.user["id"],
            title="Pothole near Saheed Nagar lane",
            description="Large pothole on Saheed Nagar main road causing traffic hazard",
            latitude=20.2890,
            longitude=85.8470,
        )
        dups = find_potential_duplicates(
            latitude=20.2892,
            longitude=85.8471,
            category_id="roads_transport_infra",
            description="Large pothole on Saheed Nagar road",
            visibility="public",
            existing_public_issues=self.store.list_public_issues(),
        )
        self.assertGreaterEqual(len(dups), 1)
        # Private complaint must return no public duplicate merge suggestions
        priv_dups = find_potential_duplicates(
            latitude=20.2892,
            longitude=85.8471,
            category_id="roads_transport_infra",
            description="Large pothole on Saheed Nagar road",
            visibility="private",
            existing_public_issues=self.store.list_public_issues(),
        )
        self.assertEqual(priv_dups, [])

    def test_http_api_server_endpoints(self):
        srv = create_server("127.0.0.1", 0, self.store)
        port = srv.server_address[1]
        t = threading.Thread(target=srv.serve_forever, daemon=True)
        t.start()
        try:
            with urlopen(f"http://127.0.0.1:{port}/v1/health") as resp:
                self.assertEqual(resp.status, 200)
                data = json.loads(resp.read().decode("utf-8"))
                self.assertEqual(data["status"], "ok")

            req = Request(
                f"http://127.0.0.1:{port}/v1/jurisdictions/resolve",
                data=json.dumps({
                    "latitude": 20.2961,
                    "longitude": 85.8245,
                    "category_id": "roads_transport_infra",
                    "subcategory_id": "potholes",
                    "description": "Pothole on NH-16 Jaydev Vihar flyover",
                }).encode("utf-8"),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            with urlopen(req) as resp:
                self.assertEqual(resp.status, 200)
                routed = json.loads(resp.read().decode("utf-8"))
                self.assertEqual(routed["primary_authority"]["id"], "IN-NAT-NHAI")
        finally:
            srv.shutdown()
            srv.server_close()
