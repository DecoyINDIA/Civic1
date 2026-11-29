import Link from "next/link";
import React from "react";

export const metadata = {
  title: "Privacy Notice & DPDP Rights — Civic1 (Bhubaneswar Pilot)",
  description:
    "Draft DPDP Act 2023 privacy notice, consent disclosures, data rights, retention summary, and Grievance Officer placeholder for Civic1.",
};

export default function PrivacyPage() {
  return (
    <section aria-labelledby="privacy-heading">
      <div className="disclosure-banner" role="note" style={{ marginBottom: 16 }}>
        <strong>DRAFT — NOT LEGAL ADVICE (PENDING_COUNSEL_SIGN_OFF):</strong> This privacy notice
        is a technical placeholder for the Bhubaneswar, Odisha pilot and has not yet been signed
        off by qualified Indian legal counsel (Gate G10).
      </div>

      <div className="card">
        <h1 id="privacy-heading">Privacy Notice &amp; DPDP Data Rights</h1>
        <p style={{ color: "var(--muted)", marginTop: 0 }}>
          Civic1 is an independent civic grievance platform operated by Xolver. It is{" "}
          <strong>not a government app or portal</strong>, and automated authority routing is
          currently verified only for <strong>Bhubaneswar, Odisha</strong>.
        </p>

        <h2>1. Data We Collect &amp; Purpose-Specific Consent</h2>
        <ul>
          <li>
            <strong>Authentication:</strong> Phone number or email address for OTP login only.
            Civic1 <strong>never requires Aadhaar</strong>.
          </li>
          <li>
            <strong>Grievance Submission:</strong> Category, description, approximate/exact
            location, and optional photo/video/document evidence needed to route or prepare your
            civic report.
          </li>
          <li>
            <strong>Public vs. Private Separation:</strong> Public issue feeds use rounded
            coordinates and redacted descriptions/media; exact details are restricted to the
            submission packet and authorized handling workflows.
          </li>
          <li>
            <strong>Consent Ledger:</strong> Purpose-specific consent and policy version
            acknowledgements are tracked under <code>consent_records</code> (final policy text{" "}
            <code>PENDING_COUNSEL_SIGN_OFF</code>).
          </li>
        </ul>
      </div>

      <div className="card">
        <h2>2. Your DPDP Act 2023 Rights</h2>
        <p style={{ color: "var(--muted)", marginTop: 0 }}>
          Use your Profile settings to exercise self-service data rights directly:
        </p>
        <div className="grid">
          <div className="card card-subtle" style={{ marginBottom: 0 }}>
            <h3 style={{ marginTop: 0 }}>Access &amp; Portability</h3>
            <p>
              Download a JSON export of your profile, submitted grievances, and local offline
              drafts via <code>POST /v1/profile/export</code>.
            </p>
            <Link href="/profile" className="btn">
              Export Data in Profile
            </Link>
          </div>

          <div className="card card-subtle" style={{ marginBottom: 0 }}>
            <h3 style={{ marginTop: 0 }}>Correction &amp; Preferences</h3>
            <p>
              Update your display name, preferred language (English, Hindi, Odia), and lock-screen
              privacy settings via <code>PATCH /v1/profile</code>.
            </p>
            <Link href="/profile" className="btn secondary">
              Update Profile
            </Link>
          </div>

          <div className="card card-subtle" style={{ marginBottom: 0 }}>
            <h3 style={{ marginTop: 0 }}>Erasure &amp; Account Deletion</h3>
            <p>
              Request account deletion via <code>POST /v1/profile/delete</code> to scrub personal
              identifiers, redact grievance text, and clear local IndexedDB drafts.
            </p>
            <Link href="/profile" className="btn danger">
              Manage Account Deletion
            </Link>
          </div>
        </div>
      </div>

      <div className="card">
        <h2>3. Technical Retention &amp; Erasure Windows (Draft)</h2>
        <p style={{ color: "var(--muted)", marginTop: 0 }}>
          Automated cleanup is implemented in <code>tools/retention/dpdp_retention.py</code>.
          Exact durations remain <code>PENDING_COUNSEL_SIGN_OFF</code>:
        </p>
        <ul>
          <li>
            <strong>Expired OTP Challenges:</strong> Purged 24 hours after expiry.
          </li>
          <li>
            <strong>Revoked &amp; Expired Sessions:</strong> Purged 30 days after revocation or
            expiry.
          </li>
          <li>
            <strong>Deleted Account PII:</strong> Remaining identities and notification records
            purged 30 days after account deletion.
          </li>
          <li>
            <strong>Quarantined / Scan-Failed Evidence:</strong> Purged 14 days after scan/upload
            failure.
          </li>
        </ul>
      </div>

      <div className="card">
        <h2>4. Grievance Officer Contact (Placeholder)</h2>
        <p style={{ color: "var(--muted)", marginTop: 0 }}>
          <strong>Status:</strong> <code>PENDING_COUNSEL_SIGN_OFF</code> — Do not treat placeholder
          values below as final statutory contact details until Gate G10 sign-off.
        </p>
        <ul>
          <li>
            <strong>Grievance Officer:</strong>{" "}
            <code>[GRIEVANCE_OFFICER_NAME_PENDING_COUNSEL_SIGN_OFF]</code>
          </li>
          <li>
            <strong>Email:</strong>{" "}
            <code>[GRIEVANCE_OFFICER_EMAIL_PENDING_COUNSEL_SIGN_OFF]</code>
          </li>
          <li>
            <strong>Address:</strong>{" "}
            <code>[DESIGNATED_OFFICE_ADDRESS_PENDING_COUNSEL_SIGN_OFF]</code>
          </li>
          <li>
            <strong>Target Response SLA:</strong>{" "}
            <code>[RESPONSE_SLA_PENDING_COUNSEL_SIGN_OFF]</code>
          </li>
        </ul>
        <div style={{ display: "flex", gap: 10, flexWrap: "wrap", marginTop: 12 }}>
          <Link href="/report" className="btn">
            Report a Civic Issue
          </Link>
          <Link href="/my-reports" className="btn secondary">
            View My Reports
          </Link>
        </div>
      </div>
    </section>
  );
}
