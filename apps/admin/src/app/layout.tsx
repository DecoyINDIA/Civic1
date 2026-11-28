import React from "react";
import "./globals.css";

export const metadata = {
  title: "Civic1 — RBAC Administrative & Moderation Console",
  description:
    "Role-Based Access Control (RBAC) console for Authority Registry, Moderation Queue, Outbox Health, and Audit Logs.",
};

export default function AdminRootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
