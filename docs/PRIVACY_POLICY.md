> **DRAFT — NOT LEGAL ADVICE.** This document is a technical placeholder and has not been reviewed by qualified Indian legal counsel. Public launch is blocked until legal sign-off under Gate G10.

# Privacy Architecture & DPDP Compliance Draft (Requires Qualified Legal Review)

Grounded in India's [Digital Personal Data Protection Act, 2023](https://www.meity.gov.in/static/uploads/2024/06/2bf1f0e9f04e6fb4f8fef35e82c42aa5.pdf) and the [DPDP Rules, 2025](https://www.pib.gov.in/PressReleasePage.aspx?PRID=2190014):
- **Purpose-Specific Consent:** Recorded in `consent_records` with `policy_version` and revocation timestamps.
- **Data Minimization:** Anonymous browsing for public issues; no Aadhaar collection.
- **Citizen Rights:** Self-service data export (`/v1/profile/export`) and account deletion (`/v1/profile/delete`) implemented and verified in automated tests.
- **Non-Monetization:** Identifiable citizen grievance records are never sold or exposed in analytics/logs.
- **Legal Gate Notice:** Technical controls are implemented; formal legal compliance requires qualified Indian legal counsel sign-off before public launch (Gate G10).
