"""HMAC-SHA256 stateless token authentication, OTP verification, RBAC, and sliding-window rate limiting."""
from __future__ import annotations
import base64
import hashlib
import hmac
import json
import secrets
import time
from collections import defaultdict, deque
from typing import Any, Dict, Optional

DEFAULT_SECRET = "civic1-local-dev-ephemeral-signing-key-replace-in-prod"


def _b64e(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def _b64d(text: str) -> bytes:
    pad = "=" * (-len(text) % 4)
    return base64.urlsafe_b64decode((text + pad).encode("ascii"))


class AuthService:
    def __init__(self, secret: str = DEFAULT_SECRET):
        self.secret = secret.encode("utf-8")
        self._otps: Dict[str, Dict[str, Any]] = {}

    def request_otp(self, identifier: str, channel: str = "phone_otp") -> Dict[str, Any]:
        # Strictly reject Aadhaar numbers as login identifiers (Section 50)
        if channel.lower() == "aadhaar":
            raise ValueError("Aadhaar is never required or accepted for Civic1 citizen registration.")
        code = f"{secrets.randbelow(900000) + 100000}"
        self._otps[identifier] = {"code": code, "channel": channel, "expires_at": time.time() + 300}
        return {"identifier": identifier, "channel": channel, "expires_in_seconds": 300, "dev_test_otp": code}

    def verify_otp(self, identifier: str, code: str) -> bool:
        rec = self._otps.get(identifier)
        if not rec or time.time() > rec["expires_at"]:
            return False
        if hmac.compare_digest(rec["code"], str(code)):
            self._otps.pop(identifier, None)
            return True
        return False

    def issue_token(self, user_id: str, role: str, ttl_seconds: int = 3600) -> str:
        header = _b64e(json.dumps({"alg": "HS256", "typ": "JWT"}).encode("utf-8"))
        payload = _b64e(json.dumps({
            "sub": user_id,
            "role": role,
            "iat": int(time.time()),
            "exp": int(time.time()) + ttl_seconds,
        }).encode("utf-8"))
        sig = _b64e(hmac.new(self.secret, f"{header}.{payload}".encode("ascii"), hashlib.sha256).digest())
        return f"{header}.{payload}.{sig}"

    def verify_token(self, token: str) -> Optional[Dict[str, Any]]:
        try:
            parts = token.split(".")
            if len(parts) != 3:
                return None
            header, payload, sig = parts
            expected = _b64e(hmac.new(self.secret, f"{header}.{payload}".encode("ascii"), hashlib.sha256).digest())
            if not hmac.compare_digest(sig, expected):
                return None
            claims = json.loads(_b64d(payload).decode("utf-8"))
            if claims.get("exp", 0) < time.time():
                return None
            return claims
        except Exception:
            return None


class SlidingWindowRateLimiter:
    def __init__(self, max_requests: int = 120, window_seconds: int = 60):
        self.max_requests = max_requests
        self.window_seconds = window_seconds
        self._hits: Dict[str, deque] = defaultdict(deque)

    def allow(self, key: str) -> bool:
        now = time.time()
        q = self._hits[key]
        while q and now - q[0] > self.window_seconds:
            q.popleft()
        if len(q) >= self.max_requests:
            return False
        q.append(now)
        return True
