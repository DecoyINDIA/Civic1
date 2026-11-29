"use client";

import Link from "next/link";
import React, { useMemo, useState } from "react";
import type {
  ClassificationResult,
  ConfirmSubmitResponse,
  GrievanceRecord,
  JurisdictionResolution,
  Visibility,
} from "@civic1/contracts/generated/types";
import { OtpLoginCard } from "@/components/OtpLoginCard";
import {
  formatApiError,
  getApiClient,
  isOfflineError,
  loadStoredAuth,
} from "@/lib/apiClient";
import { BHUBANESWAR_ZONES, classifyClient } from "@/lib/localStore";
import { saveOfflineDraft, type DraftEvidence } from "@/lib/offlineQueue";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

export default function ReportPage() {
  const { bundle, copy, prefs } = useLocalePrefs();
  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [zone, setZone] = useState<string>(BHUBANESWAR_ZONES[0].value);
  const [customCoords, setCustomCoords] = useState<{ lat: number; lng: number } | null>(null);
  const [addressHint, setAddressHint] = useState("");
  const [visibility, setVisibility] = useState<Visibility>("public");
  const [evidence, setEvidence] = useState<DraftEvidence | null>(null);
  const [confirmedReview, setConfirmedReview] = useState(false);

  const [classifyRes, setClassifyRes] = useState<ClassificationResult | null>(null);
  const [jurisdictionRes, setJurisdictionRes] = useState<JurisdictionResolution | null>(null);
  const [previewOffline, setPreviewOffline] = useState(false);
  const [loadingStep, setLoadingStep] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [needsAuth, setNeedsAuth] = useState(false);

  const [submittedRecord, setSubmittedRecord] = useState<GrievanceRecord | null>(null);
  const [submitReceipt, setSubmitReceipt] = useState<ConfirmSubmitResponse | null>(null);

  const localAnalysis = useMemo(() => classifyClient(description, zone), [description, zone]);

  const activeCoords = useMemo(() => {
    if (customCoords) return customCoords;
    const [latStr, lngStr] = zone.split(",");
    return { lat: Number(latStr) || 20.2961, lng: Number(lngStr) || 85.8245 };
  }, [customCoords, zone]);

  const zoneLabel = useMemo(() => zone.split(",")[2] || "Bhubaneswar", [zone]);

  const handleUseGps = () => {
    if (typeof navigator === "undefined" || !navigator.geolocation) {
      setFeedback("Geolocation is unavailable in this browser. Using selected Bhubaneswar preset.");
      return;
    }
    navigator.geolocation.getCurrentPosition(
      (pos) => {
        setCustomCoords({
          lat: Number(pos.coords.latitude.toFixed(5)),
          lng: Number(pos.coords.longitude.toFixed(5)),
        });
        setFeedback("GPS coordinates captured.");
      },
      () => {
        setFeedback("Unable to read GPS location. Using selected Bhubaneswar preset.");
      },
      { timeout: 5000 },
    );
  };

  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) {
      setEvidence(null);
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      const result = typeof reader.result === "string" ? reader.result : "";
      const base64 = result.includes(",") ? result.split(",")[1] : result;
      setEvidence({
        filename: file.name,
        mime_type: file.type || "application/octet-stream",
        content_base64: base64,
      });
    };
    reader.readAsDataURL(file);
  };

  const handleNextToPreview = async () => {
    if (!title.trim() || !description.trim()) {
      setFeedback("Please provide both a short title and a description.");
      return;
    }
    setFeedback(null);
    setLoadingStep(true);
    setPreviewOffline(false);

    try {
      const client = getApiClient();
      const cls = await client.classify({
        description: description.trim(),
        language: prefs.locale,
      });
      setClassifyRes(cls);
      const jur = await client.resolveJurisdiction({
        latitude: activeCoords.lat,
        longitude: activeCoords.lng,
        category_id: cls.category_id,
        subcategory_id: cls.subcategory_id,
        description: description.trim(),
        address_hint: addressHint.trim() || zoneLabel,
      });
      setJurisdictionRes(jur);
    } catch {
      setClassifyRes(null);
      setJurisdictionRes(null);
      setPreviewOffline(true);
    } finally {
      setLoadingStep(false);
      setStep(2);
    }
  };

  const queueDraft = async (syncStatus: "draft" | "pending_sync") => {
    const now = new Date().toISOString();
    const localId = `draft-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    await saveOfflineDraft({
      localId,
      title: title.trim() || "Untitled Civic Draft",
      description: description.trim(),
      latitude: activeCoords.lat,
      longitude: activeCoords.lng,
      zoneLabel,
      addressHint: addressHint.trim() || zoneLabel,
      visibility,
      category_id: classifyRes?.category_id || localAnalysis.cat,
      authority_name:
        jurisdictionRes?.primary_authority.official_name || localAnalysis.authority,
      capability_level: jurisdictionRes?.primary_authority
        ? `Level ${jurisdictionRes.primary_authority.submission_capability_level}`
        : localAnalysis.level,
      redacted_preview: classifyRes?.public_redacted_preview || localAnalysis.redacted,
      syncStatus,
      evidence,
      created_at: now,
      updated_at: now,
    });
    return localId;
  };

  const handleSaveOfflineDraft = async () => {
    await queueDraft("draft");
    setFeedback(
      "Saved to IndexedDB offline draft queue. You can review or sync it anytime from My Reports.",
    );
  };

  const submitOnline = async () => {
    const { token } = loadStoredAuth();
    if (!token) {
      setNeedsAuth(true);
      setFeedback("Please sign in with OTP below to submit to Civic1 API, or save offline.");
      return;
    }

    setSubmitting(true);
    setFeedback(null);
    setNeedsAuth(false);
    try {
      const client = getApiClient();
      const idemBase = `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
      const created = await client.createGrievance(
        {
          title: title.trim(),
          description: description.trim(),
          latitude: activeCoords.lat,
          longitude: activeCoords.lng,
          visibility,
          address_hint: addressHint.trim() || zoneLabel,
          language: prefs.locale,
        },
        { "Idempotency-Key": `create-${idemBase}` },
      );

      if (evidence) {
        await client.uploadEvidence(created.id, evidence);
      }

      const receipt = await client.confirmSubmit(created.id, {
        "Idempotency-Key": `confirm-${idemBase}`,
      });
      setSubmittedRecord(created);
      setSubmitReceipt(receipt);
    } catch (err) {
      if (isOfflineError(err)) {
        await queueDraft("pending_sync");
        setFeedback(
          "Device is offline or API is unreachable. Report queued in IndexedDB and will sync automatically when online.",
        );
      } else {
        setFeedback(formatApiError(err));
      }
    } finally {
      setSubmitting(false);
    }
  };

  const handleConfirmSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || !description.trim()) {
      setFeedback("Please provide both a short title and a description.");
      return;
    }
    if (!confirmedReview) {
      setFeedback("Please check the explicit citizen confirmation box before submitting.");
      return;
    }
    if (typeof navigator !== "undefined" && !navigator.onLine) {
      await queueDraft("pending_sync");
      setFeedback(
        "Offline mode detected: report queued in IndexedDB and will sync automatically when back online.",
      );
      return;
    }
    await submitOnline();
  };

  const isEmergency = classifyRes?.emergency.is_emergency ?? localAnalysis.emergency;
  const authorityName =
    jurisdictionRes?.primary_authority.official_name || localAnalysis.authority;
  const capabilityDisclosure = jurisdictionRes?.primary_authority
    ? `Level ${jurisdictionRes.primary_authority.submission_capability_level} (${jurisdictionRes.primary_authority.official_grievance_portal})`
    : localAnalysis.level;
  const redactedPreview =
    classifyRes?.public_redacted_preview ?? localAnalysis.redacted;

  if (submittedRecord && submitReceipt) {
    return (
      <section aria-labelledby="report-success-heading">
        <div className="card">
          <span className="pill success">Submitted ({submitReceipt.submission_status})</span>
          <span className="pill">Level {submitReceipt.capability_level}</span>
          <h1 id="report-success-heading">
            Report Prepared: {submittedRecord.civic1_code || submittedRecord.id}
          </h1>
          <p>{submitReceipt.disclosure}</p>
          <p style={{ color: "var(--muted)", fontSize: "0.92rem" }}>
            Adapter: {submitReceipt.adapter_name} · Official Reference:{" "}
            {submitReceipt.official_reference || "Pending authority acknowledgement"}
          </p>
          {submitReceipt.next_steps.length > 0 && (
            <>
              <h2>Next Steps</h2>
              <ul>
                {submitReceipt.next_steps.map((ns) => (
                  <li key={ns}>{ns}</li>
                ))}
              </ul>
            </>
          )}
          <div style={{ display: "flex", gap: 10, flexWrap: "wrap", marginTop: 14 }}>
            <Link href="/my-reports" className="btn">
              View in {bundle.nav.my_reports}
            </Link>
            <button
              type="button"
              className="btn secondary"
              onClick={() => {
                setSubmittedRecord(null);
                setSubmitReceipt(null);
                setTitle("");
                setDescription("");
                setConfirmedReview(false);
                setEvidence(null);
                setStep(1);
              }}
            >
              Report Another Issue
            </button>
          </div>
        </div>
      </section>
    );
  }

  return (
    <section aria-labelledby="report-heading">
      <form className="card" onSubmit={handleConfirmSubmit} noValidate>
        <h1 id="report-heading">{copy.reportTitle}</h1>
        <p style={{ color: "var(--muted)", marginTop: 0 }}>
          Guided 3-step flow (~30–60s). Automated routing verified for{" "}
          <strong>Bhubaneswar, Odisha</strong> pilot only.
        </p>

        <div className="stepper" role="group" aria-label="Report progress">
          <span className={`step-pill ${step === 1 ? "active" : ""}`}>
            1. Issue &amp; Location
          </span>
          <span className={`step-pill ${step === 2 ? "active" : ""}`}>
            2. Authority &amp; Privacy
          </span>
          <span className={`step-pill ${step === 3 ? "active" : ""}`}>
            3. Confirm &amp; Submit
          </span>
        </div>

        {isEmergency && (
          <div className="emergency-alert" role="alert">
            EMERGENCY WARNING: Your description indicates potential immediate danger. Civic1 does
            NOT dispatch emergency responders. Please call 112 (Emergency), 108 (Ambulance), or
            1912 (Electricity Hazard) immediately.
          </div>
        )}

        {feedback && (
          <div className="card card-subtle" role="alert">
            {feedback}
          </div>
        )}

        {step === 1 && (
          <>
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
                <select
                  id="repZone"
                  value={zone}
                  onChange={(e) => {
                    setZone(e.target.value);
                    setCustomCoords(null);
                  }}
                >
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

            <div className="grid">
              <div className="field">
                <label htmlFor="repAddress">Landmark / Address Hint (optional)</label>
                <input
                  id="repAddress"
                  type="text"
                  value={addressHint}
                  onChange={(e) => setAddressHint(e.target.value)}
                  placeholder="e.g., Near Saheed Nagar Market"
                />
              </div>
              <div className="field">
                <label htmlFor="repEvidence">Photo / Evidence (optional)</label>
                <input
                  id="repEvidence"
                  type="file"
                  accept="image/*,.pdf"
                  onChange={handleFileChange}
                />
              </div>
            </div>

            <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
              <button type="button" className="btn secondary" onClick={handleUseGps}>
                Use Current GPS ({activeCoords.lat.toFixed(3)}, {activeCoords.lng.toFixed(3)})
              </button>
              <button
                type="button"
                className="btn secondary"
                onClick={handleSaveOfflineDraft}
              >
                {bundle.actions.save_draft}
              </button>
              <button
                type="button"
                className="btn"
                onClick={handleNextToPreview}
                disabled={loadingStep}
              >
                {loadingStep ? "Analyzing..." : "Next: Authority & Privacy"}
              </button>
            </div>
          </>
        )}

        {step === 2 && (
          <>
            <div className="trust-box" aria-live="polite">
              <p style={{ margin: "0 0 6px" }}>
                <strong>Probable Authority:</strong> {authorityName}
              </p>
              <p style={{ margin: "0 0 6px" }}>
                <strong>Submission Channel (Level A/B/C):</strong> {capabilityDisclosure}
              </p>
              <p style={{ margin: "0 0 6px" }}>
                <strong>Pilot Coverage:</strong>{" "}
                {jurisdictionRes
                  ? jurisdictionRes.in_pilot_coverage
                    ? "Verified inside Bhubaneswar, Odisha pilot"
                    : "Outside Bhubaneswar pilot — manual verification required"
                  : "Bhubaneswar, Odisha pilot (offline deterministic preview)"}
              </p>
              {jurisdictionRes?.uncertainty_disclosure && (
                <p style={{ margin: "0 0 6px", color: "var(--muted)" }}>
                  {jurisdictionRes.uncertainty_disclosure}
                </p>
              )}
              <p style={{ margin: 0 }}>
                <strong>Public Redacted Preview:</strong> {redactedPreview || "(empty)"}
              </p>
              {previewOffline && (
                <p style={{ margin: "6px 0 0", fontSize: "0.88rem", color: "var(--muted)" }}>
                  API unreachable — showing local classification preview.
                </p>
              )}
            </div>

            <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
              <button type="button" className="btn secondary" onClick={() => setStep(1)}>
                Back
              </button>
              <button type="button" className="btn secondary" onClick={handleSaveOfflineDraft}>
                {bundle.actions.save_draft}
              </button>
              <button type="button" className="btn" onClick={() => setStep(3)}>
                Next: Confirm &amp; Submit
              </button>
            </div>
          </>
        )}

        {step === 3 && (
          <>
            <div className="card card-subtle">
              <p style={{ margin: "0 0 6px" }}>
                <strong>Title:</strong> {title}
              </p>
              <p style={{ margin: "0 0 6px" }}>
                <strong>Authority:</strong> {authorityName} · {capabilityDisclosure}
              </p>
              <p style={{ margin: 0 }}>
                <strong>Visibility:</strong> {visibility} ({zoneLabel})
              </p>
            </div>

            <div className="field">
              <label style={{ display: "flex", alignItems: "center", gap: 10, fontWeight: 500 }}>
                <input
                  id="repConfirmCheck"
                  type="checkbox"
                  checked={confirmedReview}
                  onChange={(e) => setConfirmedReview(e.target.checked)}
                  style={{ width: 24, height: 24, minHeight: 24 }}
                />
                <span>
                  I confirm preparing/submitting this report to {authorityName}.{" "}
                  {bundle.disclosures.no_guarantee}
                </span>
              </label>
            </div>

            <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
              <button type="button" className="btn secondary" onClick={() => setStep(2)}>
                Back
              </button>
              <button type="button" className="btn secondary" onClick={handleSaveOfflineDraft}>
                {bundle.actions.save_draft}
              </button>
              <button type="submit" className="btn" disabled={submitting}>
                {submitting ? "Submitting..." : bundle.actions.confirm_submit}
              </button>
            </div>
          </>
        )}
      </form>

      {needsAuth && (
        <OtpLoginCard
          heading="Sign in to Submit Report"
          onSuccess={() => {
            setNeedsAuth(false);
            if (confirmedReview) {
              void submitOnline();
            }
          }}
        />
      )}
    </section>
  );
}
