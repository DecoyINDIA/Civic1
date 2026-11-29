import json
import threading
import time
import unittest
from urllib.request import Request, urlopen
from tools.reference_py.server import create_server


class TestApiLatencyGateG7(unittest.TestCase):
    def test_non_ai_api_p95_under_500ms_local_load(self):
        srv = create_server("127.0.0.1", 0, rate_limit_max=500)
        base = f"http://127.0.0.1:{srv.server_address[1]}"
        t = threading.Thread(target=srv.serve_forever, daemon=True)
        t.start()
        latencies_ms = []
        try:
            payload = json.dumps({
                "latitude": 20.289, "longitude": 85.847,
                "category_id": "roads_transport_infra", "subcategory_id": "potholes",
                "description": "Pothole near Saheed Nagar",
            }).encode("utf-8")
            for _ in range(100):
                t0 = time.perf_counter()
                req = Request(f"{base}/v1/jurisdictions/resolve", data=payload, headers={"Content-Type": "application/json"}, method="POST")
                with urlopen(req) as resp:
                    self.assertEqual(resp.status, 200)
                latencies_ms.append((time.perf_counter() - t0) * 1000.0)
        finally:
            srv.shutdown()
            srv.server_close()
        latencies_ms.sort()
        p95 = latencies_ms[int(len(latencies_ms) * 0.95)]
        self.assertLess(p95, 500.0, f"p95 latency {p95:.2f}ms exceeded 500ms target")
