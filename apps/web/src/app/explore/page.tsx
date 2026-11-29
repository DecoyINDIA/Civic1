"use client";

import React, { useEffect, useState } from "react";
import { Civic1ApiClient } from "@civic1/contracts/generated/client";
import { loadLocalReports, saveLocalReports, type LocalReport } from "@/lib/localStore";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

export default function ExplorePage() {
  const { bundle, copy } = useLocalePrefs();
  const [category, setCategory] = useState("all");
  const [issues, setIssues] = useState<LocalReport[]>([]);
  const [sourceNote, setSourceNote] = useState<string | null>(null);

  useEffect(() => {
    const syncLocal = () => {
      setIssues(loadLocalReports().filter((r) => r.visibility === "public"));
    };
    syncLocal();

    const apiBase = process.env.NEXT_PUBLIC_API_URL;
    if (apiBase) {
      const client = new Civic1ApiClient(apiBase);
      client
        .listPublicIssues(category === "all" ? undefined : { category_id: category })
        .then((res) => {
          if (res.issues.length > 0) {
            setIssues(
              res.issues.map((item) => ({
                id: item.id,
                title: item.title,
                desc: item.public_redacted_description || "",
                authority: item.assigned_authority_id || "Pending authority",
                level: "Verified API feed",
                cat: item.category_id,
                zoneLabel: "Bhubaneswar (~150m rounded)",
                visibility: "public",
                status: item.status || item.internal_status || "reported",
                official_ref: item.official_reference_number ?? item.official_reference ?? null,
                resolution_verified: false,
                confirmations: item.confirmation_count ?? 1,
                created_at: item.created_at || new Date().toISOString(),
              })),
            );
            setSourceNote("Showing live public issues from Civic1 API.");
          }
        })
        .catch(() => {
          setSourceNote("Offline/local mode: showing locally saved public issues.");
        });
    }

    window.addEventListener("civic1-reports-changed", syncLocal);
    return () => window.removeEventListener("civic1-reports-changed", syncLocal);
  }, [category]);

  const filtered = issues.filter((r) => category === "all" || r.cat === category);

  const handleConfirm = (id: string) => {
    const all = loadLocalReports();
    const updated = all.map((r) =>
      r.id === id ? { ...r, confirmations: r.confirmations + 1 } : r,
    );
    saveLocalReports(updated);
    setIssues(updated.filter((r) => r.visibility === "public"));
  };

  return (
    <section aria-labelledby="explore-heading">
      <div className="card">
        <h1 id="explore-heading">{copy.exploreTitle}</h1>
        <p style={{ color: "var(--muted)" }}>
          Private grievances (healthcare, personal documents, billing) never appear here. Public
          coordinates are rounded to ~150m for citizen privacy.
        </p>
        {sourceNote && <p style={{ fontSize: "0.9rem", color: "var(--muted)" }}>{sourceNote}</p>}

        <div className="field">
          <label htmlFor="filterCat">Filter by Category</label>
          <select id="filterCat" value={category} onChange={(e) => setCategory(e.target.value)}>
            <option value="all">All Public Infrastructure Categories</option>
            <option value="roads_transport_infra">Roads &amp; Transport</option>
            <option value="municipal_services">Municipal Services</option>
            <option value="water_sanitation">Water &amp; Sanitation</option>
            <option value="electricity">Electricity</option>
          </select>
        </div>
      </div>

      {filtered.length === 0 ? (
        <div className="card">
          <p>
            No public issues matching this filter yet. Create a public report to test community
            discovery.
          </p>
        </div>
      ) : (
        filtered.map((item) => (
          <article key={item.id} className="card">
            <div style={{ marginBottom: 8 }}>
              <span className="pill">{bundle.trust_labels.citizen_reported}</span>
              <span className="pill warn">{item.status}</span>
            </div>
            <h2>{item.title}</h2>
            <p>{item.desc}</p>
            <p style={{ fontSize: "0.9rem", color: "var(--muted)" }}>
              Authority: {item.authority} · Confirmations: {item.confirmations}
            </p>
            <button
              type="button"
              className="btn secondary"
              onClick={() => handleConfirm(item.id)}
            >
              {bundle.actions.confirm_issue} ({item.confirmations})
            </button>
          </article>
        ))
      )}
    </section>
  );
}
