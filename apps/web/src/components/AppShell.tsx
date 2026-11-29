"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import React, { useCallback, useEffect, useState } from "react";
import { getApiClient, loadStoredAuth, type StoredAuth } from "@/lib/apiClient";
import { getBundle, LOCALE_NAMES, type Locale } from "@/lib/i18n";
import { DEFAULT_PREFS, loadPrefs, savePrefs, type A11yPrefs } from "@/lib/localStore";
import { listOfflineDrafts, syncPendingDrafts } from "@/lib/offlineQueue";

export function AppShell({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const [prefs, setPrefs] = useState<A11yPrefs>(DEFAULT_PREFS);
  const [auth, setAuth] = useState<StoredAuth>({ token: null, user: null });
  const [isOnline, setIsOnline] = useState(true);
  const [pendingSyncCount, setPendingSyncCount] = useState(0);
  const [syncNotice, setSyncNotice] = useState<string | null>(null);

  const refreshDraftCount = useCallback(async () => {
    const drafts = await listOfflineDrafts();
    setPendingSyncCount(
      drafts.filter((d) => d.syncStatus === "pending_sync" || d.syncStatus === "sync_error")
        .length,
    );
  }, []);

  const attemptAutoSync = useCallback(async () => {
    if (typeof navigator !== "undefined" && !navigator.onLine) return;
    const { token } = loadStoredAuth();
    if (!token) return;
    const drafts = await listOfflineDrafts();
    const hasPending = drafts.some(
      (d) => d.syncStatus === "pending_sync" || d.syncStatus === "sync_error",
    );
    if (!hasPending) return;
    const res = await syncPendingDrafts(getApiClient());
    await refreshDraftCount();
    if (res.syncedCount > 0) {
      setSyncNotice(`Synced ${res.syncedCount} offline queued report(s) to Civic1 API.`);
    }
  }, [refreshDraftCount]);

  useEffect(() => {
    const syncPrefs = () => {
      const loaded = loadPrefs();
      setPrefs(loaded);
      document.documentElement.lang = loaded.locale;
      document.body.classList.toggle("high-contrast", loaded.highContrast);
      document.body.classList.toggle("large-text", loaded.largeText);
    };
    const syncAuth = () => setAuth(loadStoredAuth());
    const handleOnline = () => {
      setIsOnline(true);
      void attemptAutoSync();
    };
    const handleOffline = () => setIsOnline(false);

    syncPrefs();
    syncAuth();
    setIsOnline(typeof navigator === "undefined" ? true : navigator.onLine);
    void refreshDraftCount();

    window.addEventListener("civic1-prefs-changed", syncPrefs);
    window.addEventListener("civic1-auth-changed", syncAuth);
    window.addEventListener("civic1-drafts-changed", refreshDraftCount);
    window.addEventListener("online", handleOnline);
    window.addEventListener("offline", handleOffline);
    return () => {
      window.removeEventListener("civic1-prefs-changed", syncPrefs);
      window.removeEventListener("civic1-auth-changed", syncAuth);
      window.removeEventListener("civic1-drafts-changed", refreshDraftCount);
      window.removeEventListener("online", handleOnline);
      window.removeEventListener("offline", handleOffline);
    };
  }, [attemptAutoSync, refreshDraftCount]);

  const bundle = getBundle(prefs.locale);

  const handleLocaleChange = (nextLocale: Locale) => {
    const updated = { ...prefs, locale: nextLocale };
    setPrefs(updated);
    savePrefs(updated);
  };

  const navItems = [
    { href: "/", label: bundle.nav.home, isReport: false },
    { href: "/explore", label: bundle.nav.explore, isReport: false },
    { href: "/report", label: bundle.nav.report, isReport: true },
    { href: "/my-reports", label: bundle.nav.my_reports, isReport: false },
    { href: "/profile", label: bundle.nav.profile, isReport: false },
  ];

  return (
    <>
      <a href="#main-content" className="skip-link">
        Skip to main content
      </a>

      <header className="site-header">
        <div>
          <strong>Civic1</strong>{" "}
          <span style={{ opacity: 0.9 }}>· Bhubaneswar, Odisha Pilot Only (by Xolver)</span>
        </div>
        <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
          <Link
            href="/profile"
            style={{
              color: "#ffffff",
              textDecoration: "underline",
              fontSize: "0.9rem",
              fontWeight: 600,
            }}
          >
            {auth.user
              ? `Signed in: ${auth.user.display_name || auth.user.id}`
              : "Sign in (OTP)"}
          </Link>
          <label htmlFor="langSelect" className="sr-only">
            Select interface language
          </label>
          <select
            id="langSelect"
            aria-label="Select interface language"
            value={prefs.locale}
            onChange={(e) => handleLocaleChange(e.target.value as Locale)}
            style={{ minHeight: 40, borderRadius: 8, padding: "4px 8px" }}
          >
            {(Object.keys(LOCALE_NAMES) as Locale[]).map((loc) => (
              <option key={loc} value={loc}>
                {LOCALE_NAMES[loc]}
              </option>
            ))}
          </select>
        </div>
      </header>

      <div className="disclosure-banner" role="note">
        <strong>Independent Platform:</strong> {bundle.disclosures.independent_platform}{" "}
        {bundle.disclosures.not_emergency}
      </div>

      {(!isOnline || pendingSyncCount > 0 || syncNotice) && (
        <div className="offline-banner" role="status" aria-live="polite">
          <span>
            {!isOnline
              ? "Offline mode: reports are saved to your IndexedDB queue and will sync when online."
              : syncNotice ||
                `${pendingSyncCount} offline report(s) queued for sync.`}
          </span>
          {pendingSyncCount > 0 && (
            <Link href="/my-reports" style={{ fontWeight: 700, color: "#4d2c00" }}>
              Review Queue
            </Link>
          )}
        </div>
      )}

      <main id="main-content" className="main-content">
        {children}
      </main>

      <nav className="bottom-nav" aria-label="Primary Citizen Navigation">
        {navItems.map((item) => {
          const isActive = pathname === item.href;
          const classes = [
            isActive ? "active" : "",
            item.isReport ? "report-cta" : "",
          ]
            .filter(Boolean)
            .join(" ");
          return (
            <Link
              key={item.href}
              href={item.href}
              className={classes || undefined}
              aria-current={isActive ? "page" : undefined}
            >
              {item.label}
            </Link>
          );
        })}
      </nav>
    </>
  );
}
