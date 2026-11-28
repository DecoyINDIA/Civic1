# Security Policy

Civic1 handles sensitive citizen reports, location data, and supporting media. Security and citizen privacy are foundational requirements.

## Reporting a Vulnerability
Do not open public GitHub issues for security vulnerabilities. Report vulnerabilities privately to Xolver Security (`security@xolver.example` — replace with verified Xolver security contact prior to public launch).

## Core Security Guarantees
- Strict separation between public infrastructure feeds and private citizen grievances.
- Automated pre-publication PII & metadata stripping (EXIF GPS/device removal, face/plate/phone/ID redaction workflow).
- Explicit citizen confirmation required before any external transmission.
- Idempotency keys and transactional outbox on all external submission adapters.
- Zero hardcoded credentials; Android Keystore and TLS 1.3 enforced in production.
