"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import React, { useEffect, useState } from "react";
import { getBundle, LOCALE_NAMES, type Locale } from "@/lib/i18n";
import { DEFAULT_PREFS, loadPrefs, savePrefs, type A11yPrefs } from "@/lib/localStore";

export function AppShell({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const [prefs, setPrefs] = useState<A11yPrefs>(DEFAULT_PREFS);

  useEffect(() => {
    const sync = () => {
      const loaded = loadPrefs();
      setPrefs(loaded);
      document.documentElement.lang = loaded.locale;
      document.body.classList.toggle("high-contrast", loaded.highContrast);
      document.body.classList.toggle("large-text", loaded.largeText);
    };
    sync();
    window.addEventListener("civic1-prefs-changed", sync);
    return () => window.removeEventListener("civic1-prefs-changed", sync);
  }, []);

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
          <span style={{ opacity: 0.85 }}>· Bhubaneswar, Odisha Pilot (by Xolver)</span>
        </div>
        <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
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
