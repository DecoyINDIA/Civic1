"use client";

import React, { useState } from "react";
import {
  Civic1ApiClient,
  type AdminMetricsResponse,
  type AuditEventRecord,
  type AuthorityRecord,
  type GrievanceRecord,
  type ModerationCaseRecord,
} from "@civic1/contracts/generated/client";
import { AuditLogSection } from "../components/AuditLogSection";
import { EscalationSection } from "../components/EscalationSection";
import { ModerationQueueSection } from "../components/ModerationQueueSection";
import {
  isAdminRole,
  PILOT_AUTHORITIES,
  type ModerationDecision,
  type ModerationDecisionEntry,
} from "../lib/adminTypes";

export default function AdminDashboardPage() {
  const [apiUrl, setApiUrl] = useState(
    process.env.NEXT_PUBLIC_API_URL || "/api",
  );
  const [token, setToken] = useState("");
  const [currentRole, setCurrentRole] = useState<string | null>(null);
  const [rbacDenied, setRbacDenied] = useState(false);
  const [canAct, setCanAct] = useState(false);

  const [authorities, setAuthorities] = useState<AuthorityRecord[]>(PILOT_AUTHORITIES);
  const [moderationCases, setModerationCases] = useState<ModerationCaseRecord[]>([]);
  const [moderationDecisions, setModerationDecisions] = useState<
    Record<string, ModerationDecision>
  >({});
  const [decisionLog, setDecisionLog] = useState<ModerationDecisionEntry[]>([]);
  const [auditLogs, setAuditLogs] = useState<AuditEventRecord[]>([]);
  const [metrics, setMetrics] = useState<AdminMetricsResponse | null>(null);
  const [knownGrievances, setKnownGrievances] = useState<GrievanceRecord[]>([]);

  const [statusNote, setStatusNote] = useState<string>(
    "Loaded verified Bhubaneswar pilot authority registry. Connect with an authorized moderator/admin Bearer token to query live moderation, metrics, and audit logs.",
  );
  const [errorNote, setErrorNote] = useState<string | null>(null);

  const clearAdminSessionData = () => {
    setModerationCases([]);
    setAuditLogs([]);
    setMetrics(null);
    setKnownGrievances([]);
    setCanAct(false);
  };

  const loadLiveConsole = async () => {
    setErrorNote(null);
    setRbacDenied(false);

    const trimmedToken = token.trim();
    if (!trimmedToken) {
      clearAdminSessionData();
      setCurrentRole(null);
      setRbacDenied(true);
      setErrorNote(
        "401/403 Unauthorized: Bearer token is required. Authorized roles (moderator, registry_admin, super_admin) only; citizen tokens receive 403 Forbidden.",
      );
      return;
    }

    const client = new Civic1ApiClient(apiUrl.replace(/\/+$/, ""), trimmedToken);

    try {
      let detectedRole: string | null = null;
      try {
        const profileRes = await client.getProfile();
        detectedRole = profileRes.profile?.role ?? null;
        setCurrentRole(detectedRole);
        if (detectedRole && !isAdminRole(detectedRole)) {
          clearAdminSessionData();
          setRbacDenied(true);
          setStatusNote(`Signed in as role "${detectedRole}" (insufficient privileges).`);
          setErrorNote(
            `403 Forbidden: Role "${detectedRole}" is not authorized for Civic1 Admin Console. Required roles: moderator, registry_admin, super_admin.`,
          );
          return;
        }
      } catch (profileErr) {
        const msg = profileErr instanceof Error ? profileErr.message : "";
        if (msg.includes("401") || msg.toLowerCase().includes("unauthorized")) {
          clearAdminSessionData();
          setCurrentRole(null);
          setRbacDenied(true);
          setErrorNote(`Admin authentication failed (${msg}).`);
          return;
        }
      }

      const [authRes, modRes, auditRes, metricsRes, issuesRes] = await Promise.all([
        client.listAuthorities(),
        client.getModerationCases(),
        client.getAdminAuditLogs(),
        client.getAdminMetrics(),
        client.listPublicIssues().catch(() => ({ issues: [] as GrievanceRecord[] })),
      ]);

      if (authRes.authorities.length) setAuthorities(authRes.authorities);
      setModerationCases(modRes.cases ?? []);
      setAuditLogs(auditRes.audit_events ?? auditRes.audit_logs ?? []);
      setMetrics(metricsRes);
      setKnownGrievances(issuesRes.issues ?? []);
      setRbacDenied(false);
      setCanAct(true);
      setStatusNote(
        `Connected to live Civic1 RBAC Admin API${detectedRole ? ` as ${detectedRole}` : ""}.`,
      );
    } catch (err) {
      clearAdminSessionData();
      setRbacDenied(true);
      const msg = err instanceof Error ? err.message : "Request failed";
      setErrorNote(
        `Admin API request failed (${msg}). Authorized roles (moderator, registry_admin, super_admin) required; citizen tokens receive 403 Forbidden.`,
      );
    }
  };

  const handleClearSession = () => {
    setToken("");
    setCurrentRole(null);
    setRbacDenied(false);
    setErrorNote(null);
    clearAdminSessionData();
    setStatusNote(
      "Session cleared. Connect with an authorized moderator/admin Bearer token to query live moderation, metrics, and audit logs.",
    );
  };

  const handleModerationDecision = (
    caseRecord: ModerationCaseRecord,
    decision: ModerationDecision,
    note: string,
  ) => {
    if (!canAct || rbacDenied) {
      setRbacDenied(true);
      setErrorNote("403 Forbidden: Authorized moderator/admin role required.");
      return;
    }
    setModerationDecisions((prev) => ({ ...prev, [caseRecord.id]: decision }));
    setDecisionLog((prev) => [
      {
        caseId: caseRecord.id,
        targetType: caseRecord.target_type,
        targetId: caseRecord.target_id,
        decision,
        note: note.trim(),
        actorRole: currentRole ?? "moderator",
        decidedAt: new Date().toISOString(),
      },
      ...prev,
    ]);
    setStatusNote(
      `Moderation case ${caseRecord.id} marked as ${decision} (session review recorded).`,
    );
  };

  return (
    <>
      <header className="admin-header">
        <div>
          <strong>Civic1 Admin Console</strong> · Role-Based Access Control (RBAC)
        </div>
        <div>
          Audit Logging: <strong>ENABLED</strong> (immutable <code>audit_events</code>)
          {currentRole && (
            <>
              {" "}
              · Role: <code>{currentRole}</code>
            </>
          )}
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
                type="text"
                inputMode="url"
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
            <button type="button" className="btn secondary" onClick={handleClearSession}>
              Clear Session
            </button>
          </div>

          <p role="status" style={{ marginTop: 12, color: "var(--muted)" }}>
            {statusNote}
          </p>
          {errorNote && (
            <p role="alert" className="badge error" data-testid="rbac-error-alert">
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

        <ModerationQueueSection
          cases={moderationCases}
          decisions={moderationDecisions}
          decisionLog={decisionLog}
          canAct={canAct}
          rbacDenied={rbacDenied}
          onDecide={handleModerationDecision}
        />

        <EscalationSection
          apiUrl={apiUrl}
          token={token}
          canAct={canAct}
          rbacDenied={rbacDenied}
          knownGrievances={knownGrievances}
          onRefreshRequested={loadLiveConsole}
        />

        <section className="card" aria-labelledby="outbox-heading">
          <h2 id="outbox-heading">Transactional Outbox &amp; Integration Health</h2>
          {metrics ? (
            <div className="metrics-grid" data-testid="admin-metrics-grid">
              <div className="metric-tile">
                <div>Total Grievances</div>
                <div className="metric-value">{metrics.total_grievances}</div>
              </div>
              <div className="metric-tile">
                <div>Public Issues</div>
                <div className="metric-value">{metrics.public_issues}</div>
              </div>
              <div className="metric-tile">
                <div>Private Grievances</div>
                <div className="metric-value">{metrics.private_grievances}</div>
              </div>
              <div className="metric-tile">
                <div>Open Moderation Cases</div>
                <div className="metric-value">{metrics.open_moderation_cases}</div>
              </div>
            </div>
          ) : (
            <p style={{ color: "var(--muted)" }}>
              Sync with an admin token to inspect <code>GET /v1/admin/metrics</code>.
            </p>
          )}
        </section>

        <AuditLogSection auditLogs={auditLogs} rbacDenied={rbacDenied} />
      </main>
    </>
  );
}
