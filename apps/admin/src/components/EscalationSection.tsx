"use client";

import React, { useState } from "react";
import {
  Civic1ApiClient,
  type GrievanceRecord,
} from "@civic1/contracts/generated/client";

interface EscalationSectionProps {
  apiUrl: string;
  token: string;
  canAct: boolean;
  rbacDenied: boolean;
  knownGrievances: GrievanceRecord[];
  onRefreshRequested: () => Promise<void>;
}

export function EscalationSection({
  apiUrl,
  token,
  canAct,
  rbacDenied,
  knownGrievances,
  onRefreshRequested,
}: EscalationSectionProps) {
  const [grievanceId, setGrievanceId] = useState("");
  const [loadedGrievance, setLoadedGrievance] = useState<GrievanceRecord | null>(null);
  const [officialRef, setOfficialRef] = useState("");
  const [escalationReason, setEscalationReason] = useState("");
  const [actionStatus, setActionStatus] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const getClient = () =>
    new Civic1ApiClient(apiUrl.replace(/\/+$/, ""), token.trim() || undefined);

  const handleLookup = async () => {
    setActionError(null);
    setActionStatus(null);
    const id = grievanceId.trim();
    if (!id) {
      setActionError("Enter a grievance ID to look up.");
      return;
    }
    setBusy(true);
    try {
      const rec = await getClient().getGrievance(id);
      setLoadedGrievance(rec);
      setActionStatus(`Loaded grievance ${rec.civic1_code ?? rec.id} (${rec.internal_status ?? rec.status ?? "unknown"}).`);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Lookup failed";
      setActionError(`Grievance lookup failed: ${msg}`);
    } finally {
      setBusy(false);
    }
  };

  const handleRecordOfficialRef = async (e: React.FormEvent) => {
    e.preventDefault();
    setActionError(null);
    setActionStatus(null);
    if (!canAct) {
      setActionError("403 Forbidden: Authorized admin role required.");
      return;
    }
    const id = grievanceId.trim();
    const refValue = officialRef.trim();
    if (!id) {
      setActionError("Select or enter a grievance ID.");
      return;
    }
    if (!refValue) {
      setActionError("Enter the verified official reference ID issued by the authority.");
      return;
    }
    setBusy(true);
    try {
      const res = await getClient().recordOfficialReference(id, {
        official_reference: refValue,
      });
      setOfficialRef("");
      setActionStatus(
        `Recorded official reference "${res.official_reference}" on ${res.grievance_id} (status: ${res.internal_status}).`,
      );
      if (loadedGrievance?.id === id) {
        setLoadedGrievance({
          ...loadedGrievance,
          official_reference: res.official_reference,
          internal_status: "officially_acknowledged",
        });
      }
      await onRefreshRequested();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Failed to record official reference";
      setActionError(`Official reference update failed: ${msg}`);
    } finally {
      setBusy(false);
    }
  };

  const handleEscalate = async (e: React.FormEvent) => {
    e.preventDefault();
    setActionError(null);
    setActionStatus(null);
    if (!canAct) {
      setActionError("403 Forbidden: Authorized admin role required.");
      return;
    }
    const id = grievanceId.trim();
    if (!id) {
      setActionError("Select or enter a grievance ID.");
      return;
    }
    const reason = escalationReason.trim() || "No timely response";
    setBusy(true);
    try {
      const res = await getClient().escalateGrievance(id, { reason });
      setEscalationReason("");
      setActionStatus(
        `Escalated grievance ${res.grievance_id} → ${res.internal_status} (reason: ${res.reason}).`,
      );
      if (loadedGrievance?.id === id) {
        setLoadedGrievance({
          ...loadedGrievance,
          internal_status: "escalation_requested",
        });
      }
      await onRefreshRequested();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Escalation failed";
      setActionError(`Escalation failed: ${msg}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="card" aria-labelledby="esc-heading">
      <h2 id="esc-heading">Grievance Escalation &amp; Official-Reference Recording</h2>
      <p className="notice">
        <strong>Honest Disclosure:</strong> Enter only an official reference ID issued by the
        government authority or portal (e.g., BMC/SUJOG/Jana Sunani receipt). Civic1{" "}
        <strong>never fabricates</strong> official grievance IDs.
      </p>

      {rbacDenied && (
        <div role="alert" className="notice denied" data-testid="escalation-rbac-denied">
          403 Forbidden: Citizen or unauthorized role cannot record official references or trigger
          admin escalations.
        </div>
      )}

      <div className="controls-row" style={{ marginBottom: 12 }}>
        {knownGrievances.length > 0 && (
          <div className="field">
            <label htmlFor="knownGrievanceSelect">Select Loaded Issue</label>
            <select
              id="knownGrievanceSelect"
              value={grievanceId}
              disabled={!canAct}
              onChange={(e) => {
                const nextId = e.target.value;
                setGrievanceId(nextId);
                const found = knownGrievances.find((g) => g.id === nextId) ?? null;
                setLoadedGrievance(found);
              }}
            >
              <option value="">-- Choose a grievance --</option>
              {knownGrievances.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.civic1_code ?? g.id} · {g.title}
                </option>
              ))}
            </select>
          </div>
        )}
        <div className="field">
          <label htmlFor="adminGrievanceId">Grievance ID</label>
          <input
            id="adminGrievanceId"
            type="text"
            value={grievanceId}
            disabled={!canAct}
            onChange={(e) => setGrievanceId(e.target.value)}
            placeholder="Paste grievance UUID"
          />
        </div>
        <button
          type="button"
          className="btn secondary"
          disabled={!canAct || busy}
          onClick={handleLookup}
        >
          Load Grievance
        </button>
      </div>

      {loadedGrievance && (
        <div className="subcard" style={{ marginBottom: 12 }}>
          <strong>{loadedGrievance.title}</strong> ·{" "}
          <code>{loadedGrievance.civic1_code ?? loadedGrievance.id}</code>
          <div style={{ color: "var(--muted)", fontSize: "0.9rem", marginTop: 4 }}>
            Status: <code>{loadedGrievance.internal_status ?? loadedGrievance.status ?? "unknown"}</code>{" "}
            · Authority: <code>{loadedGrievance.assigned_authority_id ?? "unassigned"}</code> ·
            Official Ref:{" "}
            <code>
              {loadedGrievance.official_reference ??
                loadedGrievance.official_reference_number ??
                "None recorded"}
            </code>
          </div>
        </div>
      )}

      <div className="split-grid">
        <form className="subcard" onSubmit={handleRecordOfficialRef}>
          <h3>Record Official Reference</h3>
          <div className="field" style={{ marginBottom: 10 }}>
            <label htmlFor="officialRefValue">Verified Official Reference ID</label>
            <input
              id="officialRefValue"
              type="text"
              value={officialRef}
              disabled={!canAct || busy}
              onChange={(e) => setOfficialRef(e.target.value)}
              placeholder="e.g. BMC-SUJOG-2026-00412"
            />
          </div>
          <button type="submit" className="btn" disabled={!canAct || busy}>
            Record Official Reference
          </button>
        </form>

        <form className="subcard" onSubmit={handleEscalate}>
          <h3>Escalate Grievance</h3>
          <div className="field" style={{ marginBottom: 10 }}>
            <label htmlFor="escalateReason">Escalation Reason</label>
            <input
              id="escalateReason"
              type="text"
              value={escalationReason}
              disabled={!canAct || busy}
              onChange={(e) => setEscalationReason(e.target.value)}
              placeholder="No timely response from assigned authority"
            />
          </div>
          <button type="submit" className="btn warn" disabled={!canAct || busy}>
            Escalate Grievance
          </button>
        </form>
      </div>

      {actionStatus && (
        <p role="status" className="badge ok" style={{ marginTop: 12 }}>
          {actionStatus}
        </p>
      )}
      {actionError && (
        <p role="alert" className="badge error" style={{ marginTop: 12 }}>
          {actionError}
        </p>
      )}
    </section>
  );
}
