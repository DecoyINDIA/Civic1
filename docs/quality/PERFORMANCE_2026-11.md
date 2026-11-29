# Civic1 Performance Report (WP-E3)

**Date:** 2026-11-29  
**Work Package:** WP-E3 (Performance)  
**Target Branch Base:** `f9b5294` (`main`)  
**Geography Scope:** Bhubaneswar, Odisha pilot dataset only  

---

## 1. Summary

| Check | Target | Result | Status |
|---|---|---|---|
| Non-AI API p95 latency (local `civic1-api` + PostGIS) | `p95 < 500ms` | `13.06ms` overall p95 (2000 reqs, 0 errors, 1878.6 req/s) | **PASS (local)** |
| Non-AI API p95 latency (staging) | `p95 < 500ms` | Script ready at `tests/perf/k6_civic1.js`; awaiting Q3 cloud staging | `PENDING_STAGING (Q3)` |
| Android cold start on named mid-range physical device | `< 3.0s` | No physical mid-range device connected (only AVD `emulator-5554` / `sdk_gphone64_x86_64`) | `PENDING_PHYSICAL_DEVICE (§6)` |

---

## 2. Load Test Artifacts & Route Mapping

- **k6 script:** [`tests/perf/k6_civic1.js`](../../tests/perf/k6_civic1.js)  
- **Reproducible local runner (stdlib Python, used because `k6` is not installed locally):** [`tests/perf/load_runner.py`](../../tests/perf/load_runner.py)

### Canonical Route Mapping (`backend/api/src/routes/mod.rs`)
The WP-E3 brief referenced `/v1/public/grievances` and `/v1/route`. In the canonical Rust API router (`backend/api/src/routes/mod.rs`), those endpoints are:
- `GET /v1/health`
- `GET /v1/public/issues` (public grievances feed)
- `GET /v1/authorities`
- `POST /v1/classify`
- `POST /v1/jurisdictions/resolve` (jurisdiction routing)

Both `tests/perf/k6_civic1.js` and `tests/perf/load_runner.py` target these 5 canonical endpoints.

---

## 3. Local API Load Test Results (`civic1-api` + PostGIS 16-3.4)

### Environment
- **Server:** `civic1-api` (`dev` profile binary `backend/target/debug/civic1-api.exe`)
- **Database:** `postgis/postgis:16-3.4` Docker container (`127.0.0.1:5439`) with migrations + seed datasets loaded
- **Config:** `CIVIC1_ENV=test`
- **Runner:** `python tests/perf/load_runner.py` (`k6` binary not installed in local environment)

### Run A: 500 Requests (20 concurrent workers × 100 iterations)

```text
$ python tests/perf/load_runner.py --base-url http://127.0.0.1:8080 --concurrency 20 --iterations 100
Civic1 Load Test: base_url=http://127.0.0.1:8080 concurrency=20 total_requests=500 wall_time=0.71s rps=700.9
Endpoint                            Count  Err      Min      p50      p95      p99      Max
--------------------------------------------------------------------------------------------
GET /v1/health                        100    0    2.00ms    7.55ms   35.03ms  387.66ms  389.83ms
GET /v1/public/issues                 100    0    5.61ms   12.77ms  129.40ms  447.73ms  450.20ms
GET /v1/authorities                   100    0    3.30ms    9.08ms   37.67ms  385.63ms  388.87ms
POST /v1/classify                     100    0    2.66ms    8.68ms   34.31ms  382.91ms  387.05ms
POST /v1/jurisdictions/resolve        100    0    2.69ms    7.59ms   34.56ms  383.59ms  389.47ms
--------------------------------------------------------------------------------------------
OVERALL                               500    0    2.00ms    9.05ms   85.94ms  389.47ms  450.20ms
```

### Run B: 2000 Requests Sustained (20 concurrent workers × 400 iterations)

```text
$ python tests/perf/load_runner.py --base-url http://127.0.0.1:8080 --concurrency 20 --iterations 400
Civic1 Load Test: base_url=http://127.0.0.1:8080 concurrency=20 total_requests=2000 wall_time=1.06s rps=1878.6
Endpoint                            Count  Err      Min      p50      p95      p99      Max
--------------------------------------------------------------------------------------------
GET /v1/health                        400    0    1.88ms    7.12ms   11.42ms   17.01ms  197.02ms
GET /v1/public/issues                 400    0    4.86ms    9.49ms   13.81ms   21.27ms  195.15ms
GET /v1/authorities                   400    0    3.38ms    7.98ms   12.59ms   20.66ms  196.84ms
POST /v1/classify                     400    0    3.76ms    8.56ms   13.15ms   20.07ms  192.97ms
POST /v1/jurisdictions/resolve        400    0    2.55ms    8.19ms   13.04ms   20.66ms  197.88ms
--------------------------------------------------------------------------------------------
OVERALL                              2000    0    1.88ms    8.22ms   13.06ms   21.27ms  197.88ms
```

### Reproducing Against Staging (when Q3 cloud target is provisioned)

```bash
k6 run -e BASE_URL=https://staging-api.civic1.in tests/perf/k6_civic1.js
```

---

## 4. Android Cold-Start Check

- **Gate Status:** `PENDING_PHYSICAL_DEVICE` (§6 of `docs/EXECUTION_PLAN.md`)
- **Reason:** No physical mid-range Android device is connected (`adb devices` lists only AVD `emulator-5554`, model `sdk_gphone64_x86_64`, Android 14). Physical device testing is a human/external-track dependency (§6).
- **Emulator Observation (`localDebug` APK, non-gating):** `apps/android/gradlew.bat -p apps/android installLocalDebug` succeeded, and 3 cold-start trials via `adb -s emulator-5554 shell am start -S -W in.xolver.civic1.local/in.xolver.civic1.MainActivity` timed out waiting for `LaunchState` on the software-rendered AVD (`WaitTime: 13375`, `10980`, `11003` ms; `Status: timeout`). Release-build (`R8` + baseline profile) cold-start verification on a named physical mid-range device remains `PENDING_PHYSICAL_DEVICE`.
