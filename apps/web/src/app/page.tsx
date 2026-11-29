"use client";

import Link from "next/link";
import React, { useEffect, useState } from "react";
import type {
  AuthorityRecord,
  HealthResponse,
  NotificationRecord,
} from "@civic1/contracts/generated/types";
import { formatApiError, getApiClient, loadStoredAuth } from "@/lib/apiClient";
import { listOfflineDrafts } from "@/lib/offlineQueue";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

export default function HomePage() {
  const { bundle, copy, prefs } = useLocalePrefs();
  const [draftCount, setDraftCount] = useState(0);
  const [pendingCount, setPendingCount] = useState(0);
  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [authorities, setAuthorities] = useState<AuthorityRecord[]>([]);
  const [notifications, setNotifications] = useState<NotificationRecord[]>([]);
  const [apiError, setApiError] = useState<string | null>(null);
  const [isSignedIn, setIsSignedIn] = useState(false);

  useEffect(() => {
    const syncDrafts = async () => {
      const drafts = await listOfflineDrafts();
      setDraftCount(drafts.length);
      setPendingCount(
        drafts.filter((d) => d.syncStatus === "pending_sync" || d.syncStatus === "sync_error")
          .length,
      );
    };

    const loadApi = async () => {
      const { token } = loadStoredAuth();
      setIsSignedIn(Boolean(token));
      const client = getApiClient();
      try {
        const [h, authRes] = await Promise.all([
          client.health(),
          client.listAuthorities(),
        ]);
        setHealth(h);
        setAuthorities(authRes.authorities);
        setApiError(null);
        if (token) {
          const notifRes = await client.listNotifications();
          setNotifications(notifRes.notifications);
        } else {
          setNotifications([]);
        }
      } catch (err) {
        setApiError(formatApiError(err));
      }
    };

    void syncDrafts();
    void loadApi();

    const onAuth = () => void loadApi();
    const onDrafts = () => void syncDrafts();
    window.addEventListener("civic1-drafts-changed", onDrafts);
    window.addEventListener("civic1-auth-changed", onAuth);
    return () => {
      window.removeEventListener("civic1-drafts-changed", onDrafts);
      window.removeEventListener("civic1-auth-changed", onAuth);
    };
  }, []);

  return (
    <section aria-labelledby="home-heading">
      <div className="card">
        <h1 id="home-heading">{copy.homeTitle}</h1>
        <p>{copy.homeSubtitle}</p>
        <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
          <Link href="/report" className="btn">
            {bundle.actions.report_issue}
          </Link>
          <Link href="/explore" className="btn secondary">
            {bundle.nav.explore}
          </Link>
        </div>
      </div>

      <div className="trust-box" role="note" aria-label="Bhubaneswar Pilot Coverage Notice">
        <strong>Bhubaneswar-Only Pilot Notice:</strong> Automated ward &amp; authority routing is
        verified only for <strong>Bhubaneswar, Odisha</strong>{" "}
        {health ? `(${health.pilot_geography}, service: ${health.status})` : ""}. Civic1 is an
        independent civic platform and is not affiliated with any government agency.
      </div>

      {apiError && (
        <div className="card card-subtle" role="status">
          <strong>API Status:</strong> {apiError}
        </div>
      )}

      <div className="grid">
        <div className="card">
          <h2>Submission Capability (Level A / B / C)</h2>
          <p style={{ fontSize: "0.92rem", color: "var(--muted)" }}>
            <strong>Level A:</strong> Direct official API (none active without MoU).{" "}
            <strong>Level B:</strong> Official grievance email delivery.{" "}
            <strong>Level C:</strong> Assisted submission packet for official portals.
          </p>
          {authorities.length > 0 && (
            <p style={{ fontSize: "0.88rem", marginBottom: 0 }}>
              {authorities.length} verified Bhubaneswar authorities loaded from API.
            </p>
          )}
        </div>

        <div className="card">
          <h2>Offline Draft Queue (IndexedDB)</h2>
          <p>
            {draftCount} local draft(s) stored on this device
            {pendingCount > 0 ? ` (${pendingCount} pending sync)` : ""}.
          </p>
          <Link href="/my-reports" style={{ fontWeight: 600 }}>
            View {bundle.nav.my_reports}
          </Link>
        </div>

        <div className="card">
          <h2>Notifications</h2>
          {!isSignedIn ? (
            <p style={{ color: "var(--muted)" }}>
              Sign in with OTP on{" "}
              <Link href="/profile" style={{ fontWeight: 600 }}>
                {bundle.nav.profile}
              </Link>{" "}
              to view grievance updates.
            </p>
          ) : notifications.length === 0 ? (
            <p style={{ color: "var(--muted)" }}>No notifications yet.</p>
          ) : (
            <ul style={{ paddingLeft: 18, margin: 0 }}>
              {notifications.slice(0, 3).map((n) => (
                <li key={n.id} style={{ marginBottom: 6 }}>
                  <strong>{n.lockscreen_safe_title}</strong>
                  {!prefs.lockScreenPrivacy && n.detail_body ? ` — ${n.detail_body}` : ""}
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>
    </section>
  );
}
