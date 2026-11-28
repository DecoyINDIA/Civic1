"use client";

import React, { useState } from "react";
import { LOCALE_NAMES, type Locale } from "@/lib/i18n";
import { clearLocalReports, loadLocalReports } from "@/lib/localStore";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

export default function ProfilePage() {
  const { prefs, updatePrefs, copy } = useLocalePrefs();
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const handleExport = () => {
    const payload = {
      exported_at: new Date().toISOString(),
      preferences: prefs,
      reports: loadLocalReports(),
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "civic1-dpdp-export.json";
    a.click();
    URL.revokeObjectURL(url);
    setStatusMessage("DPDP JSON export downloaded.");
  };

  const handleDelete = () => {
    clearLocalReports();
    setStatusMessage("All local drafts and browser grievance data have been deleted.");
  };

  return (
    <section aria-labelledby="profile-heading">
      <div className="card">
        <h1 id="profile-heading">{copy.profileTitle}</h1>
        <p>
          Manage English/Hindi/Odia language preferences, WCAG 2.2 AA accessibility modes,
          notification lock-screen privacy, DPDP data export, and account deletion.
        </p>

        {statusMessage && (
          <div className="card card-subtle" role="status">
            {statusMessage}
          </div>
        )}

        <div className="field">
          <label htmlFor="profileLang">Preferred Language</label>
          <select
            id="profileLang"
            value={prefs.locale}
            onChange={(e) => updatePrefs({ locale: e.target.value as Locale })}
          >
            {(Object.keys(LOCALE_NAMES) as Locale[]).map((loc) => (
              <option key={loc} value={loc}>
                {LOCALE_NAMES[loc]}
              </option>
            ))}
          </select>
        </div>

        <div style={{ display: "flex", gap: 10, flexWrap: "wrap", marginBottom: 16 }}>
          <button
            type="button"
            className="btn secondary"
            aria-pressed={prefs.highContrast}
            onClick={() => updatePrefs({ highContrast: !prefs.highContrast })}
          >
            High Contrast: {prefs.highContrast ? "ON" : "OFF"}
          </button>
          <button
            type="button"
            className="btn secondary"
            aria-pressed={prefs.largeText}
            onClick={() => updatePrefs({ largeText: !prefs.largeText })}
          >
            Large Text: {prefs.largeText ? "ON" : "OFF"}
          </button>
          <button
            type="button"
            className="btn secondary"
            aria-pressed={prefs.lockScreenPrivacy}
            onClick={() => updatePrefs({ lockScreenPrivacy: !prefs.lockScreenPrivacy })}
          >
            Lock-Screen Privacy: {prefs.lockScreenPrivacy ? "ON" : "OFF"}
          </button>
        </div>

        <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
          <button type="button" className="btn" onClick={handleExport}>
            Export My Data (DPDP JSON)
          </button>
          <button type="button" className="btn danger" onClick={handleDelete}>
            Delete Local Account Data
          </button>
        </div>
      </div>
    </section>
  );
}
