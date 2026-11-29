"use client";

import React, { useMemo, useState } from "react";
import type { ModerationCaseRecord } from "@civic1/contracts/generated/client";
import type { ModerationDecision, ModerationDecisionEntry } from "../lib/adminTypes";

interface ModerationQueueSectionProps {
  cases: ModerationCaseRecord[];
  decisions: Record<string, ModerationDecision>;
  decisionLog: ModerationDecisionEntry[];
  canAct: boolean;
  rbacDenied: boolean;
  onDecide: (caseRecord: ModerationCaseRecord, decision: ModerationDecision, note: string) => void;
}

export function ModerationQueueSection({
  cases,
  decisions,
  decisionLog,
  canAct,
  rbacDenied,
  onDecide,
}: ModerationQueueSectionProps) {
  const [statusFilter, setStatusFilter] = useState<string>("all");
  const [typeFilter, setTypeFilter] = useState<string>("all");
  const [notesByCase, setNotesByCase] = useState<Record<string, string>>({});

  const targetTypes = useMemo(() => {
    const set = new Set<string>(["comment", "evidence"]);
    for (const c of cases) {
      if (c.target_type) set.add(c.target_type);
    }
    return Array.from(set);
  }, [cases]);

  const filteredCases = useMemo(() => {
    return cases.filter((c) => {
      const effectiveStatus = decisions[c.id] ?? c.status;
      if (statusFilter !== "all" && effectiveStatus !== statusFilter) return false;
      if (typeFilter !== "all" && c.target_type !== typeFilter) return false;
      return true;
    });
  }, [cases, decisions, statusFilter, typeFilter]);

  const badgeClass = (status: string) => {
    if (status === "approved") return "badge ok";
    if (status === "rejected") return "badge error";
    if (status === "flagged") return "badge warn";
    return "badge";
  };

  return (
    <section className="card" aria-labelledby="mod-heading">
      <h2 id="mod-heading">Moderation Queue &amp; Citizen Appeals</h2>

      {rbacDenied && (
        <div role="alert" className="notice denied" data-testid="moderation-rbac-denied">
          403 Forbidden: Citizen or unauthorized role cannot view or act on moderation cases.
        </div>
      )}

      {!rbacDenied && !canAct && (
        <p className="notice">
          Connect with a <code>moderator</code> or <code>super_admin</code> token to inspect{" "}
          <code>GET /v1/moderation/cases</code> and approve, reject, or flag comments and evidence.
        </p>
      )}

      <div className="controls-row" style={{ marginBottom: 12 }}>
        <div className="field">
          <label htmlFor="modStatusFilter">Filter by Status</label>
          <select
            id="modStatusFilter"
            value={statusFilter}
            onChange={(e) => setStatusFilter(e.target.value)}
          >
            <option value="all">All statuses</option>
            <option value="open">Open</option>
            <option value="approved">Approved</option>
            <option value="rejected">Rejected</option>
            <option value="flagged">Flagged</option>
          </select>
        </div>
        <div className="field">
          <label htmlFor="modTypeFilter">Filter by Target Type</label>
          <select
            id="modTypeFilter"
            value={typeFilter}
            onChange={(e) => setTypeFilter(e.target.value)}
          >
            <option value="all">All target types</option>
            {targetTypes.map((t) => (
              <option key={t} value={t}>
                {t}
              </option>
            ))}
          </select>
        </div>
      </div>

      {filteredCases.length === 0 ? (
        <p style={{ color: "var(--muted)" }}>
          {cases.length === 0
            ? "No live moderation cases loaded."
            : "No moderation cases match the selected filters."}
        </p>
      ) : (
        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th>Case ID</th>
                <th>Target</th>
                <th>Reason</th>
                <th>Status</th>
                <th>Created</th>
                <th>Moderator Note &amp; Actions</th>
              </tr>
            </thead>
            <tbody>
              {filteredCases.map((c) => {
                const effectiveStatus = decisions[c.id] ?? c.status;
                const noteVal = notesByCase[c.id] ?? "";
                return (
                  <tr key={c.id} data-testid={`mod-case-${c.id}`}>
                    <td>
                      <code>{c.id}</code>
                    </td>
                    <td>
                      <strong>{c.target_type}</strong>: <code>{c.target_id}</code>
                    </td>
                    <td>{c.reason_code}</td>
                    <td>
                      <span className={badgeClass(effectiveStatus)}>{effectiveStatus}</span>
                    </td>
                    <td>{c.created_at}</td>
                    <td>
                      <div className="field" style={{ marginBottom: 8 }}>
                        <label htmlFor={`mod-note-${c.id}`}>Review Note</label>
                        <input
                          id={`mod-note-${c.id}`}
                          type="text"
                          value={noteVal}
                          disabled={!canAct}
                          placeholder="Optional rationale"
                          onChange={(e) =>
                            setNotesByCase((prev) => ({ ...prev, [c.id]: e.target.value }))
                          }
                        />
                      </div>
                      <div className="btn-group">
                        <button
                          type="button"
                          className="btn success"
                          disabled={!canAct}
                          onClick={() => onDecide(c, "approved", noteVal)}
                        >
                          Approve
                        </button>
                        <button
                          type="button"
                          className="btn danger"
                          disabled={!canAct}
                          onClick={() => onDecide(c, "rejected", noteVal)}
                        >
                          Reject
                        </button>
                        <button
                          type="button"
                          className="btn warn"
                          disabled={!canAct}
                          onClick={() => onDecide(c, "flagged", noteVal)}
                        >
                          Flag
                        </button>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}

      {decisionLog.length > 0 && (
        <div style={{ marginTop: 16 }}>
          <h3>Session Moderation Decisions</h3>
          <ul>
            {decisionLog.map((entry, idx) => (
              <li key={`${entry.caseId}-${idx}`}>
                <code>{entry.caseId}</code> ({entry.targetType}:{entry.targetId}) →{" "}
                <strong>{entry.decision}</strong> by <code>{entry.actorRole}</code> at{" "}
                {entry.decidedAt}
                {entry.note ? ` — "${entry.note}"` : ""}
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}
