"use client";

import React, { useCallback, useEffect, useMemo, useState } from "react";
import type {
  AuthorityRecord,
  CategoryRecord,
  GrievanceRecord,
  PublicMapCluster,
} from "@civic1/contracts/generated/types";
import { formatApiError, getApiClient, loadStoredAuth } from "@/lib/apiClient";
import { BHUBANESWAR_ZONES } from "@/lib/localStore";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

const BBSR_BOUNDS = {
  minLat: 20.22,
  maxLat: 20.37,
  minLon: 85.77,
  maxLon: 85.89,
};

function projectToSvg(lat: number, lon: number) {
  const x =
    ((lon - BBSR_BOUNDS.minLon) / (BBSR_BOUNDS.maxLon - BBSR_BOUNDS.minLon)) * 560 + 20;
  const y =
    (1 - (lat - BBSR_BOUNDS.minLat) / (BBSR_BOUNDS.maxLat - BBSR_BOUNDS.minLat)) * 200 + 20;
  return {
    x: Math.max(16, Math.min(584, x)),
    y: Math.max(16, Math.min(224, y)),
  };
}

export default function ExplorePage() {
  const { bundle, copy } = useLocalePrefs();
  const [category, setCategory] = useState("all");
  const [ward, setWard] = useState("all");
  const [authorityFilter, setAuthorityFilter] = useState("all");

  const [issues, setIssues] = useState<GrievanceRecord[]>([]);
  const [clusters, setClusters] = useState<PublicMapCluster[]>([]);
  const [authorities, setAuthorities] = useState<AuthorityRecord[]>([]);
  const [categories, setCategories] = useState<CategoryRecord[]>([]);
  const [selectedIssueId, setSelectedIssueId] = useState<string | null>(null);

  const [commentDrafts, setCommentDrafts] = useState<Record<string, string>>({});
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [actionMsg, setActionMsg] = useState<string | null>(null);

  const loadExplore = useCallback(async () => {
    setLoading(true);
    setError(null);
    const client = getApiClient();
    try {
      const [issuesRes, mapRes, authRes, catRes] = await Promise.all([
        client.listPublicIssues(category === "all" ? undefined : { category_id: category }),
        client.getPublicMap(
          ward === "all"
            ? undefined
            : (() => {
                const z = BHUBANESWAR_ZONES.find((item) => item.label === ward);
                return z
                  ? {
                      min_lat: z.lat - 0.02,
                      max_lat: z.lat + 0.02,
                      min_lon: z.lng - 0.02,
                      max_lon: z.lng + 0.02,
                    }
                  : undefined;
              })(),
        ),
        client.listAuthorities(),
        client.listCategories(),
      ]);
      setIssues(issuesRes.issues);
      setClusters(mapRes.clusters);
      setAuthorities(authRes.authorities);
      setCategories(catRes.categories);
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setLoading(false);
    }
  }, [category, ward]);

  useEffect(() => {
    void loadExplore();
  }, [loadExplore]);

  const filteredIssues = useMemo(() => {
    return issues.filter((item) => {
      if (category !== "all" && item.category_id !== category) return false;
      if (
        authorityFilter !== "all" &&
        item.assigned_authority_id !== authorityFilter
      ) {
        return false;
      }
      if (ward !== "all") {
        const z = BHUBANESWAR_ZONES.find((itemZone) => itemZone.label === ward);
        if (z && item.latitude != null && item.longitude != null) {
          const nearLat = Math.abs(item.latitude - z.lat) <= 0.025;
          const nearLon = Math.abs(item.longitude - z.lng) <= 0.025;
          if (!nearLat || !nearLon) return false;
        }
      }
      if (selectedIssueId && item.id !== selectedIssueId) return false;
      return true;
    });
  }, [issues, category, authorityFilter, ward, selectedIssueId]);

  const handleConfirm = async (id: string) => {
    const { token } = loadStoredAuth();
    if (!token) {
      setActionMsg("Please sign in with OTP on Profile to confirm public issues.");
      return;
    }
    try {
      const res = await getApiClient().confirmPublicIssue(id, {
        confirmation_type: "seen_too",
      });
      setActionMsg(`Confirmed issue (${res.confirmations_count} total confirmations).`);
      await loadExplore();
    } catch (err) {
      setActionMsg(formatApiError(err));
    }
  };

  const handleAddComment = async (id: string) => {
    const body = (commentDrafts[id] || "").trim();
    if (!body) return;
    const { token } = loadStoredAuth();
    if (!token) {
      setActionMsg("Please sign in with OTP on Profile to post a public comment.");
      return;
    }
    try {
      const res = await getApiClient().addPublicComment(id, { body });
      setCommentDrafts((prev) => ({ ...prev, [id]: "" }));
      setActionMsg(`Comment submitted (moderation status: ${res.moderation_status}).`);
    } catch (err) {
      setActionMsg(formatApiError(err));
    }
  };

  return (
    <section aria-labelledby="explore-heading">
      <div className="card">
        <h1 id="explore-heading">{copy.exploreTitle}</h1>
        <p style={{ color: "var(--muted)" }}>
          <strong>Bhubaneswar, Odisha Pilot Map:</strong> Private grievances never appear here.
          Public coordinates are rounded to ~150m for citizen privacy.
        </p>

        <div className="grid">
          <div className="field">
            <label htmlFor="filterCat">Filter by Category</label>
            <select id="filterCat" value={category} onChange={(e) => setCategory(e.target.value)}>
              <option value="all">All Public Infrastructure Categories</option>
              {categories.length > 0 ? (
                categories.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))
              ) : (
                <>
                  <option value="roads_transport_infra">Roads &amp; Transport</option>
                  <option value="municipal_services">Municipal Services</option>
                  <option value="water_sanitation">Water &amp; Sanitation</option>
                  <option value="electricity">Electricity</option>
                </>
              )}
            </select>
          </div>

          <div className="field">
            <label htmlFor="filterWard">Filter by Ward / Zone</label>
            <select id="filterWard" value={ward} onChange={(e) => setWard(e.target.value)}>
              <option value="all">All Bhubaneswar Pilot Zones</option>
              {BHUBANESWAR_ZONES.map((z) => (
                <option key={z.label} value={z.label}>
                  {z.label}
                </option>
              ))}
            </select>
          </div>

          <div className="field">
            <label htmlFor="filterAuthority">Filter by Authority</label>
            <select
              id="filterAuthority"
              value={authorityFilter}
              onChange={(e) => setAuthorityFilter(e.target.value)}
            >
              <option value="all">All Authorities</option>
              {authorities.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.official_name} (Level {a.submission_capability_level})
                </option>
              ))}
            </select>
          </div>
        </div>

        <div className="map-container" aria-label="Bhubaneswar public issues map">
          <div
            style={{
              display: "flex",
              justifyContent: "space-between",
              alignItems: "center",
              marginBottom: 8,
            }}
          >
            <strong>Bhubaneswar Map ({clusters.length} cluster(s))</strong>
            {selectedIssueId && (
              <button
                type="button"
                className="btn secondary"
                onClick={() => setSelectedIssueId(null)}
              >
                Show All Markers
              </button>
            )}
          </div>
          <svg
            viewBox="0 0 600 240"
            className="map-svg"
            role="img"
            aria-label="Map of Bhubaneswar public grievance clusters"
          >
            <rect x="0" y="0" width="600" height="240" rx="10" fill="#e1eff4" />
            <line x1="60" y1="20" x2="540" y2="220" stroke="#b9d4df" strokeWidth="3" />
            <line x1="80" y1="190" x2="520" y2="50" stroke="#b9d4df" strokeWidth="2" />
            {clusters.map((cluster, idx) => {
              const pt = projectToSvg(cluster.latitude, cluster.longitude);
              const firstId = cluster.issues[0]?.id;
              return (
                <g
                  key={`${cluster.latitude}-${cluster.longitude}-${idx}`}
                  onClick={() => firstId && setSelectedIssueId(firstId)}
                  style={{ cursor: "pointer" }}
                >
                  <circle cx={pt.x} cy={pt.y} r={14} fill="#0f4c5c" />
                  <text
                    x={pt.x}
                    y={pt.y + 4}
                    textAnchor="middle"
                    fill="#ffffff"
                    fontSize="12"
                    fontWeight="700"
                  >
                    {cluster.count}
                  </text>
                </g>
              );
            })}
          </svg>
        </div>
      </div>

      {actionMsg && (
        <div className="card card-subtle" role="status">
          {actionMsg}
        </div>
      )}

      {error && (
        <div className="emergency-alert" role="alert">
          {error}
        </div>
      )}

      {loading ? (
        <div className="card">
          <p>Loading public issues from Civic1 API...</p>
        </div>
      ) : filteredIssues.length === 0 ? (
        <div className="card">
          <p>No public issues matching the current ward, authority, or category filters.</p>
        </div>
      ) : (
        filteredIssues.map((item) => {
          const status = item.internal_status || item.status || "reported";
          const confirmations = item.confirmation_count ?? 1;
          return (
            <article key={item.id} className="card">
              <div style={{ marginBottom: 8 }}>
                <span className="pill">{bundle.trust_labels.citizen_reported}</span>
                <span className="pill warn">{status}</span>
                {(item.official_reference || item.official_reference_number) && (
                  <span className="pill success">
                    {bundle.trust_labels.officially_acknowledged}:{" "}
                    {item.official_reference || item.official_reference_number}
                  </span>
                )}
              </div>
              <h2>{item.title}</h2>
              <p>{item.public_redacted_description}</p>
              <p style={{ fontSize: "0.9rem", color: "var(--muted)" }}>
                Authority: {item.assigned_authority_id || "Pending authority"} · Confirmations:{" "}
                {confirmations}
              </p>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
                <button
                  type="button"
                  className="btn secondary"
                  onClick={() => void handleConfirm(item.id)}
                >
                  {bundle.actions.confirm_issue} ({confirmations})
                </button>
                <label htmlFor={`comment-${item.id}`} className="sr-only">
                  Add public comment for {item.title}
                </label>
                <input
                  id={`comment-${item.id}`}
                  type="text"
                  placeholder="Add public update..."
                  value={commentDrafts[item.id] || ""}
                  onChange={(e) =>
                    setCommentDrafts((prev) => ({ ...prev, [item.id]: e.target.value }))
                  }
                  style={{ flex: "1 1 200px", padding: "8px 12px", borderRadius: 8 }}
                />
                <button
                  type="button"
                  className="btn secondary"
                  onClick={() => void handleAddComment(item.id)}
                >
                  Post Comment
                </button>
              </div>
            </article>
          );
        })
      )}
    </section>
  );
}
