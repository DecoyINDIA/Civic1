"use client";

import Link from "next/link";
import React, { useCallback, useEffect, useState } from "react";
import type { GrievanceRecord } from "@civic1/contracts/generated/types";
import { OtpLoginCard } from "@/components/OtpLoginCard";
import { formatApiError, getApiClient, loadStoredAuth } from "@/lib/apiClient";
import {
  deleteOfflineDraft,
  listOfflineDrafts,
  syncPendingDrafts,
  updateOfflineDraft,
  type OfflineDraft,
} from "@/lib/offlineQueue";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

function buildTimelineSteps(item: GrievanceRecord) {
  const status = item.internal_status || item.status || "draft";
  const hasAck = Boolean(item.official_reference || item.official_reference_number);
  const isResolved = status === "resolved" || status === "closed";
  const isEscalated = status === "escalated" || status === "escalation_requested";

  return [
    {
      label: "1. Draft & Privacy Redaction Prepared",
      done: true,
      current: status === "draft" || status === "awaiting_citizen_confirmation",
    },
    {
      label: `2. Citizen Confirmed & Submitted (${status})`,
      done:
        status !== "draft" &&
        status !== "awaiting_citizen_confirmation" &&
        status !== "submission_failed",
      current:
        status === "delivered_but_unacknowledged" ||
        status === "queued" ||
        status === "submission_attempted",
    },
    {
      label: hasAck
        ? `3. Officially Acknowledged (${item.official_reference || item.official_reference_number})`
        : "3. Official Acknowledgement (Pending authority reference)",
      done: hasAck,
      current: status === "officially_acknowledged",
    },
    {
      label: isEscalated
        ? "4. Escalation Requested / Escalated"
        : "4. Authority Review & Progress",
      done:
        isResolved ||
        status === "resolution_reported" ||
        status === "citizen_verification_pending",
      current:
        status === "under_review" ||
        status === "assigned" ||
        status === "in_progress" ||
        isEscalated,
    },
    {
      label: isResolved
        ? "5. Citizen-Verified Resolution"
        : "5. Citizen Resolution Verification (Pending)",
      done: isResolved,
      current: isResolved,
    },
  ];
}

export default function MyReportsPage() {
  const { bundle, copy } = useLocalePrefs();
  const [drafts, setDrafts] = useState<OfflineDraft[]>([]);
  const [grievances, setGrievances] = useState<GrievanceRecord[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [selectedDetail, setSelectedDetail] = useState<GrievanceRecord | null>(null);
  const [refInput, setRefInput] = useState("");
  const [escalateReason, setEscalateReason] = useState("");
  const [verifyNotes, setVerifyNotes] = useState("");
  const [isSignedIn, setIsSignedIn] = useState(false);
  const [loading, setLoading] = useState(false);
  const [syncing, setSyncing] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    const local = await listOfflineDrafts();
    setDrafts(local);

    const { token } = loadStoredAuth();
    setIsSignedIn(Boolean(token));
    if (!token) {
      setGrievances([]);
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const res = await getApiClient().listMyGrievances();
      setGrievances(res.grievances);
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadData();
    const onDrafts = () => void loadData();
    const onAuth = () => void loadData();
    window.addEventListener("civic1-drafts-changed", onDrafts);
    window.addEventListener("civic1-auth-changed", onAuth);
    return () => {
      window.removeEventListener("civic1-drafts-changed", onDrafts);
      window.removeEventListener("civic1-auth-changed", onAuth);
    };
  }, [loadData]);

  const handleSelectGrievance = async (g: GrievanceRecord) => {
    if (selectedId === g.id) {
      setSelectedId(null);
      setSelectedDetail(null);
      return;
    }
    setSelectedId(g.id);
    setSelectedDetail(g);
    try {
      const fresh = await getApiClient().getGrievance(g.id);
      setSelectedDetail(fresh);
    } catch {
      // keep list item if detail fetch fails offline
    }
  };

  const handleQueueDraftForSync = async (localId: string) => {
    await updateOfflineDraft(localId, { syncStatus: "pending_sync", syncError: null });
    if (isSignedIn && (typeof navigator === "undefined" || navigator.onLine)) {
      await handleSyncAll();
    } else {
      setStatusMsg("Draft marked for sync when online and signed in.");
    }
  };

  const handleSyncAll = async () => {
    if (!isSignedIn) {
      setError("Please sign in with OTP to sync offline drafts to Civic1 API.");
      return;
    }
    setSyncing(true);
    setError(null);
    setStatusMsg(null);
    try {
      const res = await syncPendingDrafts(getApiClient());
      await loadData();
      if (res.syncedCount > 0) {
        setStatusMsg(`Synced ${res.syncedCount} offline report(s) to Civic1 API.`);
      } else if (res.failedCount > 0) {
        setError(res.errors.join(" | "));
      } else {
        setStatusMsg("No pending offline reports to sync.");
      }
    } finally {
      setSyncing(false);
    }
  };

  const handleRecordOfficialRef = async (id: string) => {
    if (!refInput.trim()) return;
    setError(null);
    try {
      await getApiClient().recordOfficialReference(id, {
        official_reference: refInput.trim(),
      });
      setRefInput("");
      setStatusMsg("Official government reference recorded.");
      await loadData();
      const fresh = await getApiClient().getGrievance(id);
      setSelectedDetail(fresh);
    } catch (err) {
      setError(formatApiError(err));
    }
  };

  const handleEscalate = async (id: string) => {
    setError(null);
    try {
      await getApiClient().escalateGrievance(id, {
        reason: escalateReason.trim() || "No official acknowledgement within SLA window",
      });
      setEscalateReason("");
      setStatusMsg("Escalation requested.");
      await loadData();
      const fresh = await getApiClient().getGrievance(id);
      setSelectedDetail(fresh);
    } catch (err) {
      setError(formatApiError(err));
    }
  };

  const handleVerifyResolution = async (id: string, confirmed: boolean) => {
    setError(null);
    try {
      await getApiClient().verifyResolution(id, {
        confirmed_resolved: confirmed,
        notes: verifyNotes.trim() || undefined,
      });
      setVerifyNotes("");
      setStatusMsg(
        confirmed ? "Resolution verified by citizen." : "Resolution disputed by citizen.",
      );
      await loadData();
      const fresh = await getApiClient().getGrievance(id);
      setSelectedDetail(fresh);
    } catch (err) {
      setError(formatApiError(err));
    }
  };

  return (
    <section aria-labelledby="my-reports-heading">
      <div className="card">
        <h1 id="my-reports-heading">{copy.myReportsTitle}</h1>
        <p style={{ color: "var(--muted)", marginBottom: 0 }}>
          Civic1 always separates internal/prepared status from officially acknowledged government
          reference numbers.
        </p>
      </div>

      {error && (
        <div className="emergency-alert" role="alert">
          {error}
        </div>
      )}
      {statusMsg && (
        <div className="card card-subtle" role="status">
          {statusMsg}
        </div>
      )}

      <div className="card" aria-labelledby="offline-queue-heading">
        <div
          style={{
            display: "flex",
            justifyContent: "space-between",
            alignItems: "center",
            flexWrap: "wrap",
            gap: 10,
          }}
        >
          <h2 id="offline-queue-heading" style={{ margin: 0 }}>
            IndexedDB Offline Drafts &amp; Sync Queue ({drafts.length})
          </h2>
          {drafts.some((d) => d.syncStatus !== "draft") && (
            <button
              type="button"
              className="btn"
              onClick={handleSyncAll}
              disabled={syncing}
            >
              {syncing ? "Syncing..." : "Sync Pending Queue"}
            </button>
          )}
        </div>

        {drafts.length === 0 ? (
          <p style={{ color: "var(--muted)", marginBottom: 0 }}>
            No offline drafts stored on this device.{" "}
            <Link href="/report">Create a new report</Link>.
          </p>
        ) : (
          <div style={{ marginTop: 12 }}>
            {drafts.map((d) => (
              <article key={d.localId} className="card card-subtle">
                <div style={{ marginBottom: 6 }}>
                  <span className="pill">{d.visibility}</span>
                  <span
                    className={
                      d.syncStatus === "sync_error" ? "pill warn" : "pill"
                    }
                  >
                    {d.syncStatus}
                  </span>
                </div>
                <h3 style={{ margin: "4px 0" }}>{d.title}</h3>
                <p style={{ margin: "4px 0" }}>{d.redacted_preview || d.description}</p>
                <p style={{ fontSize: "0.88rem", color: "var(--muted)", margin: "4px 0" }}>
                  Authority: {d.authority_name} · {d.capability_level} · {d.zoneLabel}
                </p>
                {d.syncError && (
                  <p style={{ color: "var(--error)", fontSize: "0.88rem" }}>
                    Sync error: {d.syncError}
                  </p>
                )}
                <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 8 }}>
                  <button
                    type="button"
                    className="btn"
                    onClick={() => handleQueueDraftForSync(d.localId)}
                    disabled={syncing}
                  >
                    Submit / Sync to API
                  </button>
                  <button
                    type="button"
                    className="btn secondary"
                    onClick={() => void deleteOfflineDraft(d.localId)}
                  >
                    Delete Draft
                  </button>
                </div>
              </article>
            ))}
          </div>
        )}
      </div>

      {!isSignedIn ? (
        <OtpLoginCard
          heading="Sign in to View Submitted API Reports"
          onSuccess={() => void loadData()}
        />
      ) : (
        <div className="card" aria-labelledby="api-reports-heading">
          <h2 id="api-reports-heading">Submitted Grievances ({grievances.length})</h2>
          {loading ? (
            <p>Loading your grievances from Civic1 API...</p>
          ) : grievances.length === 0 ? (
            <p style={{ color: "var(--muted)", marginBottom: 0 }}>
              No submitted grievances on your account yet.{" "}
              <Link href="/report">Submit a report</Link>.
            </p>
          ) : (
            grievances.map((item) => {
              const officialRef =
                item.official_reference || item.official_reference_number || null;
              const status = item.internal_status || item.status || "draft";
              const isOpen = selectedId === item.id;
              const detail = isOpen && selectedDetail ? selectedDetail : item;
              const timeline = buildTimelineSteps(detail);

              return (
                <article key={item.id} className="card card-subtle">
                  <div style={{ marginBottom: 8 }}>
                    <span className={item.visibility === "private" ? "pill private" : "pill"}>
                      {item.visibility}
                    </span>
                    <span className={status === "resolved" ? "pill success" : "pill warn"}>
                      {status}
                    </span>
                    {officialRef && (
                      <span className="pill success">
                        {bundle.trust_labels.officially_acknowledged}: {officialRef}
                      </span>
                    )}
                  </div>
                  <h3 style={{ margin: "4px 0" }}>
                    {item.civic1_code || item.id}: {item.title}
                  </h3>
                  <p style={{ margin: "4px 0" }}>
                    {item.public_redacted_description || item.original_description}
                  </p>
                  <p style={{ fontSize: "0.9rem", color: "var(--muted)" }}>
                    Authority: {item.assigned_authority_id || "Pending"} · Official Ref:{" "}
                    {officialRef || "Pending authority acknowledgement"}
                  </p>

                  <button
                    type="button"
                    className="btn secondary"
                    aria-expanded={isOpen}
                    onClick={() => void handleSelectGrievance(item)}
                  >
                    {isOpen ? "Hide Detail & Timeline" : "View Detail & Timeline"}
                  </button>

                  {isOpen && (
                    <div style={{ marginTop: 14, borderTop: "1px solid var(--border)", paddingTop: 12 }}>
                      <h4 style={{ margin: "0 0 8px" }}>Grievance Timeline</h4>
                      <ol className="timeline">
                        {timeline.map((step) => (
                          <li
                            key={step.label}
                            className={`timeline-step ${step.done ? "done" : ""} ${
                              step.current ? "current" : ""
                            }`}
                          >
                            {step.label}
                          </li>
                        ))}
                      </ol>

                      {!officialRef && (
                        <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 12 }}>
                          <label htmlFor={`ref-${item.id}`} className="sr-only">
                            Record official portal reference number for {item.id}
                          </label>
                          <input
                            id={`ref-${item.id}`}
                            type="text"
                            placeholder="Enter citizen-received portal ref (e.g. BMC-2026-...)"
                            value={refInput}
                            onChange={(e) => setRefInput(e.target.value)}
                            style={{ flex: "1 1 240px", padding: "8px 12px", borderRadius: 8 }}
                          />
                          <button
                            type="button"
                            className="btn secondary"
                            onClick={() => void handleRecordOfficialRef(item.id)}
                          >
                            Save Official Reference
                          </button>
                        </div>
                      )}

                      {status !== "resolved" && status !== "closed" && (
                        <div style={{ marginTop: 12 }}>
                          <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginBottom: 8 }}>
                            <label htmlFor={`esc-${item.id}`} className="sr-only">
                              Escalation reason
                            </label>
                            <input
                              id={`esc-${item.id}`}
                              type="text"
                              placeholder="Optional escalation reason"
                              value={escalateReason}
                              onChange={(e) => setEscalateReason(e.target.value)}
                              style={{ flex: "1 1 220px", padding: "8px 12px", borderRadius: 8 }}
                            />
                            <button
                              type="button"
                              className="btn secondary"
                              onClick={() => void handleEscalate(item.id)}
                            >
                              Escalate Grievance
                            </button>
                          </div>

                          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                            <label htmlFor={`ver-${item.id}`} className="sr-only">
                              Resolution verification notes
                            </label>
                            <input
                              id={`ver-${item.id}`}
                              type="text"
                              placeholder="Verification notes (optional)"
                              value={verifyNotes}
                              onChange={(e) => setVerifyNotes(e.target.value)}
                              style={{ flex: "1 1 220px", padding: "8px 12px", borderRadius: 8 }}
                            />
                            <button
                              type="button"
                              className="btn"
                              onClick={() => void handleVerifyResolution(item.id, true)}
                            >
                              {bundle.actions.verify_resolution}
                            </button>
                            <button
                              type="button"
                              className="btn secondary"
                              onClick={() => void handleVerifyResolution(item.id, false)}
                            >
                              Dispute Resolution
                            </button>
                          </div>
                        </div>
                      )}
                    </div>
                  )}
                </article>
              );
            })
          )}
        </div>
      )}
    </section>
  );
}
