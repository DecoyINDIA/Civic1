import React from "react";

export default function AdminDashboardPage() {
  return (
    <main style={{ maxWidth: 1080, margin: "0 auto", padding: 24 }}>
      <h1>Civic1 RBAC Administration Console</h1>
      <p>Authorized roles only (moderator, registry_admin, super_admin). Every write action emits an immutable record to audit_events.</p>
      <ul>
        <li>Authority Registry &amp; Staleness Verification</li>
        <li>Moderation Queue &amp; Citizen Appeals</li>
        <li>Transactional Outbox &amp; Integration Health</li>
        <li>DPDP Data Deletion &amp; Audit Logs</li>
      </ul>
    </main>
  );
}
