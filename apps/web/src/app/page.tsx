"use client";

import Link from "next/link";
import React, { useEffect, useState } from "react";
import { loadLocalReports } from "@/lib/localStore";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

export default function HomePage() {
  const { bundle, copy } = useLocalePrefs();
  const [draftCount, setDraftCount] = useState(0);

  useEffect(() => {
    const sync = () => setDraftCount(loadLocalReports().length);
    sync();
    window.addEventListener("civic1-reports-changed", sync);
    return () => window.removeEventListener("civic1-reports-changed", sync);
  }, []);

  return (
    <section aria-labelledby="home-heading">
      <div className="card">
        <h1 id="home-heading">{copy.homeTitle}</h1>
        <p>{copy.homeSubtitle}</p>
        <Link href="/report" className="btn">
          {bundle.actions.report_issue}
        </Link>
      </div>

      <div className="grid">
        <div className="card">
          <h2>Quick Categories</h2>
          <p>
            Potholes (BMC / NHAI / PWD) · Garbage &amp; Drains (BMC) · Water Leakage (WATCO) ·
            Power Outage (TPCODL)
          </p>
        </div>
        <div className="card">
          <h2>Pilot Coverage</h2>
          <p>
            Verified authority routing for <strong>Bhubaneswar, Odisha</strong> plus nationwide
            RailMadad, NCH, and CPGRAMS assisted workflows.
          </p>
        </div>
        <div className="card">
          <h2>Offline Drafts</h2>
          <p>{draftCount} local draft(s)/report(s) stored on this device.</p>
          <Link href="/my-reports" style={{ fontWeight: 600 }}>
            View {bundle.nav.my_reports}
          </Link>
        </div>
      </div>
    </section>
  );
}
