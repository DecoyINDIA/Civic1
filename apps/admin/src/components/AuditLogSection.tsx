"use client";

import React, { useMemo, useState } from "react";
import type { AuditEventRecord } from "@civic1/contracts/generated/client";

interface AuditLogSectionProps {
  auditLogs: AuditEventRecord[];
  rbacDenied: boolean;
}

export function AuditLogSection({ auditLogs, rbacDenied }: AuditLogSectionProps) {
  const [actionFilter, setActionFilter] = useState("all");
  const [roleFilter, setRoleFilter] = useState("all");
  const [searchQuery, setSearchQuery] = useState("");

  const actions = useMemo(() => {
    const set = new Set<string>();
    for (const ev of auditLogs) {
      if (ev.action) set.add(ev.action);
    }
    return Array.from(set).sort();
  }, [auditLogs]);

  const roles = useMemo(() => {
    const set = new Set<string>();
    for (const ev of auditLogs) {
      if (ev.actor_role) set.add(ev.actor_role);
    }
    return Array.from(set).sort();
  }, [auditLogs]);

  const filteredLogs = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return auditLogs.filter((ev) => {
      if (actionFilter !== "all" && ev.action !== actionFilter) return false;
      if (roleFilter !== "all" && ev.actor_role !== roleFilter) return false;
      if (!q) return true;
      const actor = (ev.actor_user_id ?? ev.actor_id ?? "").toLowerCase();
      const targetType = (ev.resource_type ?? ev.target_type ?? "").toLowerCase();
      const targetId = (ev.resource_id ?? ev.target_id ?? "").toLowerCase();
      return (
        ev.id.toLowerCase().includes(q) ||
        ev.action.toLowerCase().includes(q) ||
        actor.includes(q) ||
        targetType.includes(q) ||
        targetId.includes(q)
      );
    });
  }, [auditLogs, actionFilter, roleFilter, searchQuery]);

  return (
    <section className="card" aria-labelledby="audit-heading">
      <h2 id="audit-heading">DPDP Data Deletion &amp; Immutable Audit Logs</h2>

      {rbacDenied && (
        <div role="alert" className="notice denied" data-testid="audit-rbac-denied">
          403 Forbidden: Citizen or unauthorized role cannot read immutable{" "}
          <code>audit_events</code>.
        </div>
      )}

      <div className="controls-row" style={{ marginBottom: 12 }}>
        <div className="field">
          <label htmlFor="auditActionFilter">Filter by Action</label>
          <select
            id="auditActionFilter"
            value={actionFilter}
            onChange={(e) => setActionFilter(e.target.value)}
          >
            <option value="all">All actions</option>
            {actions.map((a) => (
              <option key={a} value={a}>
                {a}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor="auditRoleFilter">Filter by Actor Role</label>
          <select
            id="auditRoleFilter"
            value={roleFilter}
            onChange={(e) => setRoleFilter(e.target.value)}
          >
            <option value="all">All roles</option>
            {roles.map((r) => (
              <option key={r} value={r}>
                {r}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor="auditSearch">Search Audit Events</label>
          <input
            id="auditSearch"
            type="search"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Filter by ID, actor, or resource"
          />
        </div>
      </div>

      {filteredLogs.length === 0 ? (
        <p style={{ color: "var(--muted)" }}>
          {auditLogs.length === 0
            ? "No audit events loaded. Sync with an admin token to inspect GET /v1/admin/audit-logs."
            : "No audit events match the selected filters."}
        </p>
      ) : (
        <div className="table-wrap">
          <table>
            <thead>
              <tr>
                <th>ID</th>
                <th>Actor</th>
                <th>Action</th>
                <th>Target</th>
                <th>Timestamp</th>
              </tr>
            </thead>
            <tbody>
              {filteredLogs.map((ev) => {
                const actor = ev.actor_user_id ?? ev.actor_id ?? "system";
                const resourceType = ev.resource_type ?? ev.target_type ?? "unknown";
                const resourceId = ev.resource_id ?? ev.target_id ?? "-";
                const timestamp = ev.occurred_at ?? ev.created_at ?? "";
                return (
                  <tr key={ev.id}>
                    <td>
                      <code>{ev.id}</code>
                    </td>
                    <td>
                      {actor} (<code>{ev.actor_role}</code>)
                    </td>
                    <td>
                      <code>{ev.action}</code>
                    </td>
                    <td>
                      {resourceType}:<code>{resourceId}</code>
                    </td>
                    <td>{timestamp}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
