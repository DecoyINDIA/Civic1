"use client";

import { useRouter } from "next/navigation";
import React, { useMemo, useState } from "react";
import type { Visibility } from "@civic1/contracts/generated/types";
import {
  BHUBANESWAR_ZONES,
  classifyClient,
  loadLocalReports,
  saveLocalReports,
  type LocalReport,
} from "@/lib/localStore";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

export default function ReportPage() {
  const router = useRouter();
  const { bundle, copy } = useLocalePrefs();
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [zone, setZone] = useState<string>(BHUBANESWAR_ZONES[0].value);
  const [visibility, setVisibility] = useState<Visibility>("public");
  const [confirmedReview, setConfirmedReview] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);

  const analysis = useMemo(() => classifyClient(description, zone), [description, zone]);

  const buildReport = (status: "local_draft" | "delivered_but_unacknowledged"): LocalReport => ({
    id: status === "local_draft" ? `C1-LOCAL-${Date.now()}` : `C1-OD-${String(Date.now()).slice(-6)}`,
    title: title.trim() || "Untitled Civic Draft",
    desc: analysis.redacted,
    authority: analysis.authority,
    level: analysis.level,
    cat: analysis.cat,
    zoneLabel: zone.split(",")[2] || "Bhubaneswar",
    visibility,
    status,
    official_ref: null,
    resolution_verified: false,
    confirmations: 1,
    created_at: new Date().toISOString(),
  });

  const handleSaveDraft = () => {
    const list = loadLocalReports();
    list.unshift(buildReport("local_draft"));
    saveLocalReports(list);
    router.push("/my-reports");
  };

  const handleConfirmSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || !description.trim()) {
      setFeedback("Please provide both a short title and a description.");
      return;
    }
    if (!confirmedReview) {
      setFeedback("Please check the explicit citizen confirmation box before submitting.");
      return;
    }
    const list = loadLocalReports();
    list.unshift(buildReport("delivered_but_unacknowledged"));
    saveLocalReports(list);
    router.push("/my-reports");
  };

  return (
    <section aria-labelledby="report-heading">
      <form className="card" onSubmit={handleConfirmSubmit} noValidate>
        <h1 id="report-heading">{copy.reportTitle}</h1>

        {analysis.emergency && (
          <div className="emergency-alert" role="alert">
            EMERGENCY WARNING: Your description indicates potential immediate danger. Civic1 does
            NOT dispatch emergency responders. Please call 112 (Emergency), 108 (Ambulance), or
            1912 (Electricity Hazard) immediately.
          </div>
        )}

        {feedback && (
          <div className="emergency-alert" role="alert">
            {feedback}
          </div>
        )}

        <div className="field">
          <label htmlFor="repTitle">Short Issue Title</label>
          <input
            id="repTitle"
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="e.g., Large pothole near Jaydev Vihar flyover"
            required
          />
        </div>

        <div className="field">
          <label htmlFor="repDesc">Describe the Issue (English, Hindi, or Odia)</label>
          <textarea
            id="repDesc"
            rows={3}
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder="Describe what happened and nearby landmark..."
            required
          />
        </div>

        <div className="grid">
          <div className="field">
            <label htmlFor="repZone">Bhubaneswar Location Preset</label>
            <select id="repZone" value={zone} onChange={(e) => setZone(e.target.value)}>
              {BHUBANESWAR_ZONES.map((z) => (
                <option key={z.value} value={z.value}>
                  {z.label}
                </option>
              ))}
            </select>
          </div>

          <div className="field">
            <label htmlFor="repVis">Visibility</label>
            <select
              id="repVis"
              value={visibility}
              onChange={(e) => setVisibility(e.target.value as Visibility)}
            >
              <option value="public">Public Infrastructure Issue (PII redacted, ~150m)</option>
              <option value="private">Private Grievance (Visible only to you)</option>
            </select>
          </div>
        </div>

        <div className="card card-subtle" aria-live="polite">
          <p style={{ margin: "0 0 6px" }}>
            <strong>Probable Authority:</strong> {analysis.authority}
          </p>
          <p style={{ margin: "0 0 6px" }}>
            <strong>Submission Channel:</strong> {analysis.level}
          </p>
          <p style={{ margin: 0 }}>
            <strong>Public Redacted Preview:</strong> {analysis.redacted || "(empty)"}
          </p>
        </div>

        <div className="field">
          <label style={{ display: "flex", alignItems: "center", gap: 10, fontWeight: 500 }}>
            <input
              type="checkbox"
              checked={confirmedReview}
              onChange={(e) => setConfirmedReview(e.target.checked)}
              style={{ width: 24, height: 24, minHeight: 24 }}
            />
            <span>
              I confirm preparing/submitting this report to {analysis.authority}.{" "}
              {bundle.disclosures.no_guarantee}
            </span>
          </label>
        </div>

        <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
          <button type="button" className="btn secondary" onClick={handleSaveDraft}>
            {bundle.actions.save_draft}
          </button>
          <button type="submit" className="btn">
            {bundle.actions.confirm_submit}
          </button>
        </div>
      </form>
    </section>
  );
}
