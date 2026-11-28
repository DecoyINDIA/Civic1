import React from "react";

export const metadata = {
  title: "Civic1 — Citizen Grievance Platform (Bhubaneswar Pilot)",
  description: "Independent citizen grievance gateway by Xolver. One citizen. One app. The right authority.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body style={{ margin: 0, fontFamily: "Noto Sans, system-ui, sans-serif", background: "#F8FAFB", color: "#141C21" }}>
        <div role="note" style={{ background: "#FFF4E5", borderLeft: "4px solid #9A5B00", padding: "10px 16px", fontSize: "0.9rem" }}>
          <strong>Independent Platform:</strong> Civic1 (Xolver) is not affiliated with any government agency. For emergencies, call 112, 108, or 1912.
        </div>
        <main style={{ maxWidth: 960, margin: "0 auto", padding: "16px 16px 88px" }}>{children}</main>
      </body>
    </html>
  );
}
