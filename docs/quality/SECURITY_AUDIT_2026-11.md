# Civic1 Security & Secret Audit Report (2026-11-29)

**Work Package:** WP-F1 (Security)  
**Base Commit:** `f5f2bb4` (`main`)  
**Branch:** `swarm-wp-f1-56098c88`  
**External Penetration Test (§6):** `PENDING_EXTERNAL_PENTEST` (vendor booking & findings remediation against staging target are human-owned).

---

## 1. Summary Table

| Check | Target | Tool / CLI Status | Exit Code | Result |
|---|---|---|---|---|
| Rust dependency audit | `backend/Cargo.lock` | `cargo-audit` installed | `1` | **2 medium vulnerabilities** (`libsqlite3-sys` `RUSTSEC-2026-0459`, `rsa` `RUSTSEC-2023-0071`), **1 unmaintained warning** (`chrono` `RUSTSEC-2026-0543`) |
| Rust SAST / Clippy | `backend/Cargo.toml` (`--workspace --all-targets`) | `cargo clippy` installed | `0` | **PASS** — 0 warnings/errors |
| Citizen Web npm audit | `apps/web` | `npm` installed | `1` | **2 vulnerabilities** (1 moderate, 1 high in `postcss <=8.5.22` via `next`) |
| Admin Console npm audit | `apps/admin` | `npm` installed | `1` | **2 vulnerabilities** (1 moderate, 1 high in `postcss <=8.5.22` via `next`) |
| Web E2E tests npm audit | `tests/web` | `npm` installed | `0` | **PASS** — 0 vulnerabilities |
| Python dependency audit | `requirements.txt` | `uv run --with pip-audit` | `0` | **PASS** — `No known vulnerabilities found` |
| Python SAST | `tools/reference_py` | `uv run --with bandit` | `0` | **PASS** — 0 medium/high issues (2 low) |
| Secret scan (`gitleaks`) | Repository | `gitleaks` CLI **NOT_INSTALLED** locally | N/A | Covered in CI (`.github/workflows/ci-security.yml`); local regex scan ran below |
| Local secret-pattern scan | Tracked git files | `git grep -n -E` | `1` | **PASS** — 0 matches for AWS/Google/OpenAI/GitHub tokens or PEM private keys |

---

## 2. Raw Tool Outputs

### 2.1 `cargo audit --file backend/Cargo.lock` (Exit `1`)
```text
    Fetching advisory database from `https://github.com/RustSec/advisory-db.git`
      Loaded 1571 security advisories (from C:\Users\subha\.cargo\advisory-db)
    Updating crates.io index
    Scanning backend/Cargo.lock for vulnerabilities (283 crate dependencies)
Crate:     libsqlite3-sys
Version:   0.30.1
Title:     `libsqlite3-sys` via C SQLite CVE-2026-119375
Date:      2026-10-30
ID:        RUSTSEC-2026-0459
URL:       https://rustsec.org/advisories/RUSTSEC-2026-0459
Severity:  6.8 (medium)
Solution:  Upgrade to >=0.39.0 (patched)

Crate:     rsa
Version:   0.9.10
Title:     Marvin Attack: potential key recovery through timing sidechannels
Date:      2023-11-22
ID:        RUSTSEC-2023-0071
URL:       https://rustsec.org/advisories/RUSTSEC-2023-0071
Severity:  5.9 (medium)
Solution:  Upgrade to >=0.10.0 (patched)

Crate:     chrono
Version:   0.4.45
Warning:   unmaintained
Title:     chrono is unmaintained
Date:      2026-09-14
ID:        RUSTSEC-2026-0543
URL:       https://rustsec.org/advisories/RUSTSEC-2026-0543
Solution:  No fixed upgrade is available!

error: 2 vulnerabilities found!
warning: 1 allowed warning found
```

### 2.2 `cargo clippy --manifest-path backend/Cargo.toml --workspace --all-targets -- -D warnings` (Exit `0`)
```text
    Checking civic1-domain v0.1.0
    Checking civic1-integrations v0.1.0
    Checking civic1-workers v0.1.0
    Checking civic1-api v0.1.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 23s
CLIPPY_EXIT=0
```

### 2.3 `npm --prefix apps/web audit` (Exit `1`)
```text
# npm audit report

postcss  <=8.5.22
Severity: high
PostCSS has XSS via Unescaped </style> in its CSS Stringify Output - https://github.com/advisories/GHSA-qx2v-qp2m-jg93
PostCSS: Arbitrary file read and information disclosure via attacker-controlled sourceMappingURL in CSS comments - https://github.com/advisories/GHSA-6g55-p6wh-862q
PostCSS: incomplete fix of GHSA-6g55-p6wh-862q — attacker-controlled sourceMappingURL reads arbitrary .map files when `from` is unset - https://github.com/advisories/GHSA-fxqj-rqcc-2cmp
PostCSS: Path Traversal in Previous Source Map Auto-Loading (sourceMappingURL) leads to Arbitrary .map File Disclosure - https://github.com/advisories/GHSA-r28c-9q8g-f849
fix available via `npm audit fix --force`
Will install next@16.4.6, which is a breaking change
node_modules/postcss
  next  9.3.4-canary.0 - 16.3.0-preview.10
  Depends on vulnerable versions of postcss
  node_modules/next

2 vulnerabilities (1 moderate, 1 high)

To address all issues (including breaking changes), run:
  npm audit fix --force
```

### 2.4 `npm --prefix apps/admin audit` (Exit `1`)
```text
# npm audit report

postcss  <=8.5.22
Severity: high
PostCSS has XSS via Unescaped </style> in its CSS Stringify Output - https://github.com/advisories/GHSA-qx2v-qp2m-jg93
PostCSS: Arbitrary file read and information disclosure via attacker-controlled sourceMappingURL in CSS comments - https://github.com/advisories/GHSA-6g55-p6wh-862q
PostCSS: incomplete fix of GHSA-6g55-p6wh-862q — attacker-controlled sourceMappingURL reads arbitrary .map files when `from` is unset - https://github.com/advisories/GHSA-fxqj-rqcc-2cmp
PostCSS: Path Traversal in Previous Source Map Auto-Loading (sourceMappingURL) leads to Arbitrary .map File Disclosure - https://github.com/advisories/GHSA-r28c-9q8g-f849
fix available via `npm audit fix --force`
Will install next@16.4.6, which is a breaking change
node_modules/postcss
  next  9.3.4-canary.0 - 16.3.0-preview.10
  Depends on vulnerable versions of postcss
  node_modules/next

2 vulnerabilities (1 moderate, 1 high)

To address all issues (including breaking changes), run:
  npm audit fix --force
```

### 2.5 `npm --prefix tests/web audit` (Exit `0`)
```text
found 0 vulnerabilities
```

### 2.6 `uv run --with pip-audit pip-audit -r requirements.txt` (Exit `0`)
```text
Using CPython 3.14.5
Creating virtual environment at: .venv
Installed 7 packages in 1.47s
Installed 28 packages in 1.87s
No known vulnerabilities found
```

### 2.7 `uv run --with bandit bandit -r tools/reference_py -ll` (Exit `0`)
```text
[main]	INFO	running on Python 3.14.5
Run started:2026-11-29 08:52:25.864148+00:00

Test results:
	No issues identified.

Code scanned:
	Total lines of code: 1755
	Total lines skipped (#nosec): 0
	Total potential issues skipped due to specifically being disabled (e.g., #nosec BXXX): 0

Run metrics:
	Total issues (by severity):
		Undefined: 0
		Low: 2
		Medium: 0
		High: 0
	Total issues (by confidence):
		Undefined: 0
		Low: 0
		Medium: 2
		High: 0
Files skipped (0):
```

### 2.8 Secret Scan (`gitleaks` & Fallback Pattern Scan)
- `gitleaks` CLI: `NOT_INSTALLED` on local Windows host. Configured in `.github/workflows/ci-security.yml` (`gitleaks/gitleaks-action@v2`, `fetch-depth: 0`).
- Local tracked-file pattern scan:
  ```text
  git grep -n -E "(AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z\-_]{35}|sk-[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{36}|-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----)" -- .
  SECRET_SCAN_EXIT=1 (0 matches)
  ```

---

## 3. Remediation & Follow-Up Notes
- **Rust (`sqlx` transitive `libsqlite3-sys` / `rsa`):** Upgrade `sqlx` when a release drops `rsa 0.9.x` / bumps `libsqlite3-sys >=0.39.0` (note: Civic1 uses Postgres, not SQLite/RSA, at runtime).
- **Web / Admin (`postcss` via `next`):** Upgrading `next` to `16.4.6` is a major breaking change; schedule in a dedicated dependency-upgrade PR with full Playwright/build verification.
- **External Pen-Test (§6):** `PENDING_EXTERNAL_PENTEST`.
