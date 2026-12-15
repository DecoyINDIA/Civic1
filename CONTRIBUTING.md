# Contributing to Civic1

1. Read `docs/MASTER_DEVELOPMENT_MANDATE.md`, `AGENTS.md`, and `docs/DEVELOPMENT_LEDGER.md` before starting work.
2. Keep changes scoped to a work package in `docs/DEVELOPMENT_LEDGER.md`.
3. Every authority record added to `datasets/authorities/` MUST include a verified official `verification_source` URL and `last_verified_at` date. Never fabricate phone numbers, emails, or APIs.
4. Run all automated test suites before committing:
   - `python3 -m unittest discover -s tests -p "test_*.py" -v`
   - `cargo test --workspace` (when Rust toolchain is available)
   - `./gradlew testLocalDebugUnitTest` (when Android SDK is available)
5. Never commit secrets, `.env` files, or production keystores.
