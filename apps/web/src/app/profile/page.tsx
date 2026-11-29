"use client";

import React, { useCallback, useEffect, useState } from "react";
import type { UserRecord } from "@civic1/contracts/generated/types";
import { OtpLoginCard } from "@/components/OtpLoginCard";
import {
  clearStoredAuth,
  formatApiError,
  getApiClient,
  loadStoredAuth,
  updateStoredUser,
} from "@/lib/apiClient";
import { LOCALE_NAMES, type Locale } from "@/lib/i18n";
import { clearLocalReports } from "@/lib/localStore";
import { clearOfflineDrafts, listOfflineDrafts } from "@/lib/offlineQueue";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

export default function ProfilePage() {
  const { prefs, updatePrefs, copy } = useLocalePrefs();
  const [user, setUser] = useState<UserRecord | null>(null);
  const [displayName, setDisplayName] = useState("");
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const syncProfile = useCallback(async () => {
    const auth = loadStoredAuth();
    setUser(auth.user);
    setDisplayName(auth.user?.display_name || "");
    if (!auth.token) return;
    try {
      const res = await getApiClient().getProfile();
      setUser(res.profile);
      setDisplayName(res.profile.display_name || "");
      updateStoredUser(res.profile);
    } catch {
      // keep cached user if offline
    }
  }, []);

  useEffect(() => {
    void syncProfile();
    const onAuth = () => void syncProfile();
    window.addEventListener("civic1-auth-changed", onAuth);
    return () => window.removeEventListener("civic1-auth-changed", onAuth);
  }, [syncProfile]);

  const handleSaveProfile = async (e: React.FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(null);
    setStatusMessage(null);
    try {
      const res = await getApiClient().patchProfile({
        display_name: displayName.trim(),
        preferred_language: prefs.locale,
      });
      setUser(res.profile);
      updateStoredUser(res.profile);
      setStatusMessage("Profile updated.");
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleExport = async () => {
    setBusy(true);
    setError(null);
    try {
      const drafts = await listOfflineDrafts();
      const { token } = loadStoredAuth();
      const remoteExport = token ? await getApiClient().exportProfile() : null;
      const payload = {
        exported_at: new Date().toISOString(),
        preferences: prefs,
        offline_drafts: drafts,
        api_export: remoteExport,
      };
      const blob = new Blob([JSON.stringify(payload, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = "civic1-dpdp-export.json";
      a.click();
      URL.revokeObjectURL(url);
      setStatusMessage("DPDP JSON export downloaded.");
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDelete = async () => {
    setBusy(true);
    setError(null);
    try {
      const { token } = loadStoredAuth();
      if (token) {
        await getApiClient().deleteProfile();
      }
      await clearOfflineDrafts();
      clearLocalReports();
      clearStoredAuth();
      setUser(null);
      setStatusMessage("Account PII scrubbed and local IndexedDB drafts deleted.");
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section aria-labelledby="profile-heading">
      <div className="card">
        <h1 id="profile-heading">{copy.profileTitle}</h1>
        <p>
          Manage OTP authentication, English/Hindi/Odia language preferences, WCAG 2.2 AA
          accessibility modes, notification lock-screen privacy, and DPDP data rights.
        </p>

        {error && (
          <div className="emergency-alert" role="alert">
            {error}
          </div>
        )}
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
          <button type="button" className="btn" onClick={() => void handleExport()} disabled={busy}>
            Export My Data (DPDP JSON)
          </button>
          <button
            type="button"
            className="btn danger"
            onClick={() => void handleDelete()}
            disabled={busy}
          >
            Delete Account &amp; Local Data
          </button>
        </div>
      </div>

      {!user ? (
        <OtpLoginCard onSuccess={() => void syncProfile()} />
      ) : (
        <div className="card">
          <h2>Citizen Account ({user.id})</h2>
          <form onSubmit={handleSaveProfile}>
            <div className="field">
              <label htmlFor="profileDisplayName">Display Name</label>
              <input
                id="profileDisplayName"
                type="text"
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
              />
            </div>
            <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
              <button type="submit" className="btn" disabled={busy}>
                Save Profile
              </button>
              <button
                type="button"
                className="btn secondary"
                onClick={() => {
                  clearStoredAuth();
                  setUser(null);
                  setStatusMessage("Signed out.");
                }}
              >
                Sign Out
              </button>
            </div>
          </form>
        </div>
      )}

      <div className="card">
        <h2>Help &amp; Trust Disclosures</h2>
        <ul>
          <li>
            <strong>Bhubaneswar-Only Pilot:</strong> Automated authority routing is verified only
            for Bhubaneswar, Odisha.
          </li>
          <li>
            <strong>Level A (Direct API):</strong> None active without formal government MoU.
          </li>
          <li>
            <strong>Level B (Official Email):</strong> Dispatches grievance email to verified
            authority address.
          </li>
          <li>
            <strong>Level C (Assisted Submission):</strong> Prepares a structured packet for the
            citizen to submit on the official portal.
          </li>
          <li>
            <strong>Emergency Helplines:</strong> Call 112 (Emergency), 108 (Ambulance), or 1912
            (Electricity Hazard).
          </li>
        </ul>
      </div>
    </section>
  );
}
