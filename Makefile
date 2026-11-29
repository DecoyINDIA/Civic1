ifeq ($(OS),Windows_NT)
GRADLEW := apps/android/gradlew.bat
else
GRADLEW := ./apps/android/gradlew
endif

.PHONY: verify rust rust-fmt python web admin i18n android

verify: rust python web admin i18n android

rust:
	cargo clippy --manifest-path backend/Cargo.toml --workspace --all-targets -- -D warnings
	cargo test --manifest-path backend/Cargo.toml --workspace

rust-fmt:
	cargo fmt --manifest-path backend/Cargo.toml --all -- --check

python:
	uv run --frozen pytest tests -v --tb=short

web:
	npm --prefix apps/web run typecheck
	npm --prefix apps/web run lint
	npm --prefix apps/web run build

admin:
	npm --prefix apps/admin run typecheck
	npm --prefix apps/admin run lint
	npm --prefix apps/admin run build

i18n:
	node tools/i18n/generate.mjs --check
	node tools/i18n/test_i18n.mjs

android:
	$(GRADLEW) -p apps/android testLocalDebugUnitTest --console=plain
