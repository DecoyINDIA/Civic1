"use client";

import React, { useState } from "react";
import {
  Civic1ApiClient,
  type AdminMetricsResponse,
  type AuditEventRecord,
  type AuthorityRecord,
  type ModerationCaseRecord,
} from "@civic1/contracts/generated/client";

const PILOT_AUTHORITIES: AuthorityRecord[] = [
  {
    id: "IN-OD-BBSR-BMC",
    official_name: "Bhubaneswar Municipal Corporation (BMC)",
    government_level: "municipal",
    submission_capability_level: "B",
    official_website: "https://bmc.gov.in",
    official_grievance_portal: "https://sujog.odisha.gov.in",
    verification_source: "Official BMC Portal & Registry",
    last_verified_at: "2026-03-01",
  },
  {
    id: "IN-OD-BBSR-WATCO",
    official_name: "Water Corporation of Odisha (WATCO)",
    government_level: "state_utility",
    submission_capability_level: "C",
    official_website: "https://watcoodisha.co.in",
    official_grievance_portal: "https://watcoodisha.co.in",
    verification_source: "Official WATCO Helpline 1929",
    last_verified_at: "2026-03-01",
  },
  {
    id: "IN-OD-CENT-TPCODL",
    official_name: "TP Central Odisha Distribution Ltd (TPCODL)",
    government_level: "utility",
    submission_capability_level: "B",
    official_website: "https://tpcentralodisha.com",
    official_grievance_portal: "https://tpcentralodisha.com",
    verification_source: "TPCODL Customer Care / 1912",
    last_verified_at: "2026-03-01",
  },
  {
    id: "IN-NAT-NHAI",
    official_name: "National Highways Authority of India (NHAI)",
    government_level: "national",
    submission_capability_level: "C",
    official_website: "https://nhai.gov.in",
    official_grievance_portal: "https://nhai.gov.in (Rajmargyatra / 1033)",
    verification_source: "NHAI Official Portal",
    last_verified_at: "2026-03-01",
  },
  {
    id: "IN-OD-JANASUNANI",
    official_name: "Odisha Jana Sunani",
    government_level: "state",
    submission_capability_level: "C",
    official_website: "https://janasunani.odisha.gov.in",
    official_grievance_portal: "https://janasunani.odisha.gov.in",
    verification_source: "Govt of Odisha Official Portal",
    last_verified_at: "2026-03-01",
  },
];

export default function AdminDashboardPage() {
  const [apiUrl, setApiUrl] = useState(
    process.env.NEXT_PUBLIC_API_URL || "http://127.0.0.1:8000",
  );
  const [token, setToken] = useState("");
  const [authorities, setAuthorities] = useState<AuthorityRecord[]>(PILOT_AUTHORITIES);
  const [moderationCases, setModerationCases] = useState<ModerationCaseRecord[]>([]);
  const [auditLogs, setAuditLogs] = useState<AuditEventRecord[]>([]);
  const [metrics, setMetrics] = useState<AdminMetricsResponse | null>(null);
  const [statusNote, setStatusNote] = useState<string>(
    "Loaded verified Bhubaneswar pilot authority registry. Connect with an authorized moderator/admin Bearer token to query live moderation, metrics, and audit logs.",
  );
  const [errorNote, setErrorNote] = useState<string | null>(null);

  const loadLiveConsole = async () => {
    setErrorNote(null);
    const client = new Civic1ApiClient(apiUrl.replace(/\/+$/, ""), token.trim() || undefined);
    try {
      const [authRes, modRes, auditRes, metricsRes] = await Promise.all([
        client.listAuthorities(),
        client.getModerationCases(),
        client.getAdminAuditLogs(),
        client.getAdminMetrics(),
      ]);
      if (authRes.authorities.length) setAuthorities(authRes.authorities);
      setModerationCases(modRes.cases);
      setAuditLogs(auditRes.audit_events);
      setMetrics(metricsRes);
      setStatusNote("Connected to live Civic1 RBAC Admin API.");
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Request failed";
      setErrorNote(
        `Admin API request failed (${msg}). Authorized roles (moderator, registry_admin, super_admin) required; citizen tokens receive 403 Forbidden.`,
      );
    }
  };

  return (
    <>
      <header className="admin-header">
        <div>
          <strong>Civic1 Admin Console</strong> · Role-Based Access Control (RBAC)
        </div>
        <div>
          Audit Logging: <strong>ENABLED</strong> (immutable <code>audit_events</code>)
        </div>
      </header>

      <main className="admin-main">
        <section className="card" aria-labelledby="rbac-heading">
          <h1 id="rbac-heading">Civic1 RBAC Administration Console</h1>
          <p>
            Authorized roles only (<code>moderator</code>, <code>registry_admin</code>,{" "}
            <code>super_admin</code>). Citizen tokens receive HTTP <code>403 Forbidden</code>.
            Every write action emits an immutable record to <code>audit_events</code>.
          </p>

          <div className="controls-row">
            <div className="field">
              <label htmlFor="adminApiUrl">API Base URL</label>
              <input
                id="adminApiUrl"
                type="url"
                value={apiUrl}
                onChange={(e) => setApiUrl(e.target.value)}
              />
            </div>
            <div className="field">
              <label htmlFor="adminToken">RBAC Bearer Token (never stored)</label>
              <input
                id="adminToken"
                type="password"
                value={token}
                onChange={(e) => setToken(e.target.value)}
                placeholder="Paste moderator / admin JWT"
              />
            </div>
            <button type="button" className="btn" onClick={loadLiveConsole}>
              Sync Live RBAC Data
            </button>
          </div>

          <p role="status" style={{ marginTop: 12, color: "var(--muted)" }}>
            {statusNote}
          </p>
          {errorNote && (
            <p role="alert" className="badge error">
              {errorNote}
            </p>
          )}
        </section>

        <section className="card" aria-labelledby="reg-heading">
          <h2 id="reg-heading">Authority Registry &amp; Staleness Verification</h2>
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>Authority ID</th>
                  <th>Official Name</th>
                  <th>Level</th>
                  <th>Capability</th>
                  <th>Portal / Channel</th>
                  <th>Last Verified</th>
                </tr>
              </thead>
              <tbody>
                {authorities.map((auth) => (
                  <tr key={auth.id}>
                    <td>
                      <code>{auth.id}</code>
                    </td>
                    <td>{auth.official_name}</td>
                    <td>{auth.government_level}</td>
                    <td>
                      <span className="badge">Level {auth.submission_capability_level}</span>
                    </td>
                    <td>{auth.official_grievance_portal || auth.official_website}</td>
                    <td>
                      <span className="badge ok">{auth.last_verified_at}</span>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </section>

        <section className="card" aria-labelledby="mod-heading">
          <h2 id="mod-heading">Moderation Queue &amp; Citizen Appeals</h2>
          {moderationCases.length === 0 ? (
            <p style={{ color: "var(--muted)" }}>
              No live moderation cases loaded. Sync with a <code>moderator</code> or{" "}
              <code>super_admin</code> token to inspect <code>GET /v1/moderation/cases</code>.
            </p>
          ) : (
            <ul>
              {moderationCases.map((c, idx) => (
                <li key={String(c.id ?? idx)}>{JSON.stringify(c)}</li>
              ))}
            </ul>
          )}
        </section>

        <section className="card" aria-labelledby="outbox-heading">
          <h2 id="outbox-heading">Transactional Outbox &amp; Integration Health</h2>
          {metrics ? (
            <pre style={{ overflowX: "auto" }}>{JSON.stringify(metrics, null, 2)}</pre>
          ) : (
            <p style={{ color: "var(--muted)" }}>
              Sync with an admin token to inspect <code>GET /v1/admin/metrics</code>.
            </p>
          )}
        </section>

        <section className="card" aria-labelledby="audit-heading">
          <h2 id="audit-heading">DPDP Data Deletion &amp; Immutable Audit Logs</h2>
          {auditLogs.length === 0 ? (
            <p style={{ color: "var(--muted)" }}>
              No audit events loaded. Sync with an admin token to inspect{" "}
              <code>GET /v1/admin/audit-logs</code>.
            </p>
          ) : (
            <div className="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>ID</th>
                    <th>Actor</th>
                    <th>Action</th>
                    <th>Target</th>
                    <th>Timestamp</th>
                  </tr>
                </thead>
                <tbody>
                  {auditLogs.map((ev) => (
                    <tr key={ev.id}>
                      <td>{ev.id}</td>
                      <td>
                        {ev.actor_id} ({ev.actor_role})
                      </td>
                      <td>{ev.action}</td>
                      <td>
                        {ev.target_type}:{ev.target_id}
                      </td>
                      <td>{ev.created_at}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </section>
      </main>
    </>
  );
}
