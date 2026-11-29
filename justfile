set windows-shell := ["powershell.exe", "-NoLogo", "-Command"]

# Run all canonical local verification suites
verify: rust python web admin i18n android

# Rust workspace lint and unit/integration/conformance tests
rust:
    cargo clippy --manifest-path backend/Cargo.toml --workspace --all-targets -- -D warnings
    cargo test --manifest-path backend/Cargo.toml --workspace

# Rust formatting check (kept separate until pre-existing diffs are formatted)
rust-fmt:
    cargo fmt --manifest-path backend/Cargo.toml --all -- --check

# Python reference runtime, security, conformance, and e2e suite
python:
    uv run --frozen pytest tests -v --tb=short

# Citizen web Next.js typecheck, lint, and production build
web:
    npm --prefix apps/web run typecheck
    npm --prefix apps/web run lint
    npm --prefix apps/web run build

# Admin console Next.js typecheck, lint, and production build
admin:
    npm --prefix apps/admin run typecheck
    npm --prefix apps/admin run lint
    npm --prefix apps/admin run build

# Localization key parity and generated output drift check
i18n:
    node tools/i18n/generate.mjs --check
    node tools/i18n/test_i18n.mjs

# Android JVM unit tests
[windows]
android:
    apps/android/gradlew.bat -p apps/android testLocalDebugUnitTest --console=plain

[unix]
android:
    ./apps/android/gradlew -p apps/android testLocalDebugUnitTest --console=plain
