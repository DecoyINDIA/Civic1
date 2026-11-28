import React from "react";
import "./globals.css";
import { AppShell } from "@/components/AppShell";

export const metadata = {
  title: "Civic1 — Citizen Grievance Platform (Bhubaneswar Pilot)",
  description:
    "Independent citizen grievance gateway by Xolver. One citizen. One app. The right authority.",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>
        <AppShell>{children}</AppShell>
      </body>
    </html>
  );
}
