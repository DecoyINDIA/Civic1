import React from "react";

export default function HomePage() {
  return (
    <section aria-labelledby="home-heading">
      <h1 id="home-heading">Civic1 — Bhubaneswar, Odisha Pilot</h1>
      <p>Report public infrastructure issues in English, Hindi, or Odia in 30–60 seconds. Civic1 identifies the probable responsible authority and prepares verified submission packets.</p>
      <a href="/report" style={{ display: "inline-block", background: "#0F4C5C", color: "#FFF", padding: "14px 20px", borderRadius: 10, textDecoration: "none", fontWeight: 600 }}>
        Report an Issue
      </a>
    </section>
  );
}
