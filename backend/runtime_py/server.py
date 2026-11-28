"""Zero-dependency HTTP JSON API server for local verification of Civic1 API v1."""
from __future__ import annotations
import json
from http.server import BaseHTTPRequestHandler, HTTPServer
from urllib.parse import urlparse
from .storage import Civic1Store


def create_server(host: str = "127.0.0.1", port: int = 8080, store: Civic1Store | None = None) -> HTTPServer:
    db = store or Civic1Store(":memory:")

    class Handler(BaseHTTPRequestHandler):
        def _send(self, code: int, payload: dict):
            body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def _json_body(self) -> dict:
            length = int(self.headers.get("Content-Length", "0"))
            return json.loads(self.rfile.read(length).decode("utf-8")) if length else {}

        def log_message(self, format, *args):
            return  # Suppress noisy request logs; avoid logging grievance bodies

        def do_GET(self):
            path = urlparse(self.path).path
            if path == "/v1/health":
                return self._send(200, {"status": "ok", "pilot_geography": "Bhubaneswar, Odisha", "runtime": "python_reference_v1"})
            if path == "/v1/categories":
                return self._send(200, {"categories": db.classifier.catalog})
            if path == "/v1/authorities":
                return self._send(200, {"authorities": list(db.router.authorities.values())})
            if path == "/v1/public/issues":
                return self._send(200, {"issues": db.list_public_issues()})
            return self._send(404, {"error": "not_found"})

        def do_POST(self):
            path = urlparse(self.path).path
            body = self._json_body()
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
            return self._send(404, {"error": "not_found"})

    return HTTPServer((host, port), Handler)


if __name__ == "__main__":
    srv = create_server()
    print("Civic1 Reference API listening on http://127.0.0.1:8080")
    srv.serve_forever()
