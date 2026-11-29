#!/usr/bin/env python3
"""Reproducible concurrent HTTP load runner for Civic1 non-AI endpoints.

Used when `k6` is not installed in the local environment. Mirrors the exact
endpoints and payloads in `tests/perf/k6_civic1.js`.
"""

import argparse
import concurrent.futures
import json
import math
import sys
import time
import urllib.error
import urllib.request
from collections import defaultdict


ENDPOINTS = [
    ("GET", "/v1/health", None),
    ("GET", "/v1/public/issues", None),
    ("GET", "/v1/authorities", None),
    (
        "POST",
        "/v1/classify",
        json.dumps(
            {
                "description": "Large pothole and broken streetlight near Saheed Nagar Janpath"
            }
        ).encode("utf-8"),
    ),
    (
        "POST",
        "/v1/jurisdictions/resolve",
        json.dumps(
            {
                "latitude": 20.289,
                "longitude": 85.847,
                "category_id": "roads_transport_infra",
                "subcategory_id": "potholes",
                "description": "Pothole near Saheed Nagar",
                "address_hint": "Saheed Nagar, Bhubaneswar",
            }
        ).encode("utf-8"),
    ),
]


def percentile(sorted_vals: list[float], pct: float) -> float:
    if not sorted_vals:
        return 0.0
    idx = (len(sorted_vals) - 1) * pct
    lo = math.floor(idx)
    hi = math.ceil(idx)
    if lo == hi:
        return sorted_vals[lo]
    return sorted_vals[lo] + (sorted_vals[hi] - sorted_vals[lo]) * (idx - lo)


def send_one(base_url: str, method: str, path: str, body: bytes | None, timeout: float) -> tuple[str, int, float]:
    url = f"{base_url.rstrip('/')}{path}"
    headers = {"Content-Type": "application/json"} if body is not None else {}
    req = urllib.request.Request(url, data=body, headers=headers, method=method)
    t0 = time.perf_counter()
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            resp.read()
            status = resp.status
    except urllib.error.HTTPError as exc:
        status = exc.code
    except Exception:
        status = 0
    elapsed_ms = (time.perf_counter() - t0) * 1000.0
    return f"{method} {path}", status, elapsed_ms


def main() -> int:
    parser = argparse.ArgumentParser(description="Civic1 non-AI HTTP load runner")
    parser.add_argument("--base-url", default="http://127.0.0.1:8080")
    parser.add_argument("--concurrency", type=int, default=20)
    parser.add_argument("--iterations", type=int, default=100, help="Number of 5-endpoint iterations")
    parser.add_argument("--timeout", type=float, default=10.0)
    args = parser.parse_args()

    tasks = []
    for _ in range(args.iterations):
        for method, path, body in ENDPOINTS:
            tasks.append((method, path, body))

    latencies_by_ep: dict[str, list[float]] = defaultdict(list)
    errors_by_ep: dict[str, int] = defaultdict(int)
    all_latencies: list[float] = []
    total_errors = 0

    wall_start = time.perf_counter()
    with concurrent.futures.ThreadPoolExecutor(max_workers=args.concurrency) as pool:
        futures = [
            pool.submit(send_one, args.base_url, method, path, body, args.timeout)
            for method, path, body in tasks
        ]
        for fut in concurrent.futures.as_completed(futures):
            ep, status, elapsed_ms = fut.result()
            latencies_by_ep[ep].append(elapsed_ms)
            all_latencies.append(elapsed_ms)
            if status != 200:
                errors_by_ep[ep] += 1
                total_errors += 1
    wall_secs = time.perf_counter() - wall_start

    print(
        f"Civic1 Load Test: base_url={args.base_url} concurrency={args.concurrency} "
        f"total_requests={len(tasks)} wall_time={wall_secs:.2f}s rps={len(tasks)/wall_secs:.1f}"
    )
    print(f"{'Endpoint':<34} {'Count':>6} {'Err':>4} {'Min':>8} {'p50':>8} {'p95':>8} {'p99':>8} {'Max':>8}")
    print("-" * 92)

    for method, path, _ in ENDPOINTS:
        ep = f"{method} {path}"
        vals = sorted(latencies_by_ep[ep])
        errs = errors_by_ep[ep]
        print(
            f"{ep:<34} {len(vals):>6} {errs:>4} "
            f"{vals[0]:>7.2f}ms {percentile(vals, 0.50):>7.2f}ms "
            f"{percentile(vals, 0.95):>7.2f}ms {percentile(vals, 0.99):>7.2f}ms "
            f"{vals[-1]:>7.2f}ms"
        )

    all_latencies.sort()
    overall_p50 = percentile(all_latencies, 0.50)
    overall_p95 = percentile(all_latencies, 0.95)
    overall_p99 = percentile(all_latencies, 0.99)
    print("-" * 92)
    print(
        f"{'OVERALL':<34} {len(all_latencies):>6} {total_errors:>4} "
        f"{all_latencies[0]:>7.2f}ms {overall_p50:>7.2f}ms "
        f"{overall_p95:>7.2f}ms {overall_p99:>7.2f}ms "
        f"{all_latencies[-1]:>7.2f}ms"
    )

    if total_errors > 0 or overall_p95 >= 500.0:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
