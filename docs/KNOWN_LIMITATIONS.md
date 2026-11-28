# Known Limitations & Environmental Blockers

1. **Offline Sandbox / GitHub Push Blocked:** Outbound internet access is disabled in the build sandbox; `https://github.com/DecoyINDIA/Civic1` could not be cloned or pushed directly. Complete local `main` branch is packaged in `Civic1-main-repo.zip` for immediate `git push`.
2. **Missing Native Toolchains in Sandbox:** `rustc`/`cargo`, `ANDROID_SDK`/`gradle`/`javac`, `docker`, `psql`, and npm package installation are unavailable offline. Therefore, Android APK/AAB binaries, compiled Rust binaries, and Next.js production bundles have **not** been compiled or executed on target runtimes yet.
3. **Zero Level-A Government APIs Authorized:** Official Indian/Odisha portals (CPGRAMS, Jana Sunani, BMC SUJOG, WATCO, TPCODL, NHAI, RailMadad, NCH) do not provide open third-party submission APIs. Level B (official email) and Level C (assisted portal) fallbacks are implemented.
4. **Geographic Scope:** Verified authority & road-ownership routing covers **Bhubaneswar, Odisha** only (plus nationwide Railways/Consumer/CPGRAMS assisted guidance). Nationwide municipal coverage is NOT claimed.
5. **External Approvals Pending (Gate G10):** Qualified Indian legal review (DPDP Act 2023 / Rules 2025, IT Act), Xolver license selection, Google Play release signing keystore, and production cloud credentials are required before public release.
