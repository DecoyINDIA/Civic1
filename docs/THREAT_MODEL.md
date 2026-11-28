# Threat Model (STRIDE Summary)

| Threat | Impact | Mitigation Implemented / Designed |
| :--- | :--- | :--- |
| **Information Disclosure (Private Grievance Leak)** | High | Mandatory private default for healthcare/admin/billing; public queries filter `visibility='public'`, redact PII, and round coordinates to ~150m. |
| **Spoofing / Fabricated Government Endorsement** | High | Prominent independent-platform disclosure; zero government emblems; `officially_acknowledged` blocked without verified `official_reference`. |
| **Duplicate / Spam Official Submissions** | High | Explicit citizen confirmation + unique `idempotency_key` enforcement + bounded retry cap (max 5). |
| **Emergency Misrouting** | Critical | Deterministic emergency keyword detector surfaces `112`, `108`, `1912` with explicit non-dispatch disclaimer before submission. |
| **Malicious File Uploads / EXIF Leakage** | High | Malware scanning pipeline status, SHA-256 hashing, EXIF metadata stripping, and separate private/public storage buckets. |
