"use client";

import React, { useEffect, useState } from "react";
import { loadLocalReports, saveLocalReports, type LocalReport } from "@/lib/localStore";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

export default function MyReportsPage() {
  const { bundle, copy } = useLocalePrefs();
  const [reports, setReports] = useState<LocalReport[]>([]);
  const [refDrafts, setRefDrafts] = useState<Record<string, string>>({});

  useEffect(() => {
    const sync = () => setReports(loadLocalReports());
    sync();
    window.addEventListener("civic1-reports-changed", sync);
    return () => window.removeEventListener("civic1-reports-changed", sync);
  }, []);

  const saveOfficialRef = (id: string) => {
    const refVal = (refDrafts[id] || "").trim();
    if (!refVal) return;
    const updated = reports.map((r) =>
      r.id === id ? { ...r, official_ref: refVal, status: "officially_acknowledged" } : r,
    );
    setReports(updated);
    saveLocalReports(updated);
  };

  const verifyResolution = (id: string) => {
    const updated = reports.map((r) =>
      r.id === id
        ? { ...r, resolution_verified: true, status: "citizen_verified_resolution" }
        : r,
    );
    setReports(updated);
    saveLocalReports(updated);
  };

  return (
    <section aria-labelledby="my-reports-heading">
      <div className="card">
        <h1 id="my-reports-heading">{copy.myReportsTitle}</h1>
        <p style={{ color: "var(--muted)" }}>
          Civic1 always separates internal/prepared status from officially acknowledged government
          reference numbers.
        </p>
      </div>

      {reports.length === 0 ? (
        <div className="card">
          <p>No drafts or submitted grievances yet.</p>
        </div>
      ) : (
        reports.map((item) => (
          <article key={item.id} className="card">
            <div style={{ marginBottom: 8 }}>
              <span className={item.visibility === "private" ? "pill private" : "pill"}>
                {item.visibility}
              </span>
              <span className={item.resolution_verified ? "pill success" : "pill warn"}>
                {item.status}
              </span>
              {item.official_ref && (
                <span className="pill success">
                  {bundle.trust_labels.officially_acknowledged}: {item.official_ref}
                </span>
              )}
            </div>
            <h2>
              {item.id}: {item.title}
            </h2>
            <p>{item.desc}</p>
            <p style={{ fontSize: "0.9rem", color: "var(--muted)" }}>
              Authority: {item.authority} ({item.level}) · Official Ref:{" "}
              {item.official_ref || "Pending authority acknowledgement"}
            </p>

            {!item.official_ref && item.status !== "local_draft" && (
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap", marginTop: 10 }}>
                <label htmlFor={`ref-${item.id}`} className="sr-only">
                  Record official portal reference number for {item.id}
                </label>
                <input
                  id={`ref-${item.id}`}
                  type="text"
                  placeholder="Enter citizen-received portal ref (e.g. BMC-2026-...)"
                  value={refDrafts[item.id] || ""}
                  onChange={(e) =>
                    setRefDrafts((prev) => ({ ...prev, [item.id]: e.target.value }))
                  }
                  style={{ flex: "1 1 240px", padding: "8px 12px", borderRadius: 8 }}
                />
                <button
                  type="button"
                  className="btn secondary"
                  onClick={() => saveOfficialRef(item.id)}
                >
                  Save Official Reference
                </button>
              </div>
            )}

            {!item.resolution_verified && item.status !== "local_draft" && (
              <div style={{ marginTop: 10 }}>
                <button
                  type="button"
                  className="btn"
                  onClick={() => verifyResolution(item.id)}
                >
                  {bundle.actions.verify_resolution}
                </button>
              </div>
            )}
          </article>
        ))
      )}
    </section>
  );
}
