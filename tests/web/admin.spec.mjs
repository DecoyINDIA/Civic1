import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";

const ADMIN_BASE = process.env.CIVIC1_ADMIN_URL || "http://127.0.0.1:3001";
const MOCK_API_BASE = "http://127.0.0.1:18080";

async function assertNoSeriousOrCriticalAxe(page, label) {
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
    .analyze();

  const blocking = results.violations.filter(
    (v) => v.impact === "serious" || v.impact === "critical",
  );
  expect(
    blocking,
    `${label} had serious/critical axe violations: ${JSON.stringify(
      blocking.map((v) => ({ id: v.id, impact: v.impact, nodes: v.nodes.length })),
      null,
      2,
    )}`,
  ).toEqual([]);
}

test.describe("Civic1 Admin Console — RBAC, Moderation, Audit, Escalation & Official Reference", () => {
  test("Unauthenticated sync is denied and admin write controls remain disabled", async ({
    page,
  }) => {
    await page.goto(`${ADMIN_BASE}/`, { waitUntil: "networkidle" });

    await page.getByRole("button", { name: "Sync Live RBAC Data" }).click();

    await expect(page.getByTestId("rbac-error-alert")).toContainText("401/403");
    await expect(page.getByTestId("moderation-rbac-denied")).toContainText("403 Forbidden");
    await expect(page.getByTestId("escalation-rbac-denied")).toContainText("403 Forbidden");
    await expect(page.getByTestId("audit-rbac-denied")).toContainText("403 Forbidden");

    await expect(page.getByRole("button", { name: "Record Official Reference" })).toBeDisabled();
    await expect(page.getByRole("button", { name: "Escalate Grievance" })).toBeDisabled();
  });

  test("Citizen token/role receives 403 Forbidden denial and cannot access admin UI actions or API routes", async ({
    page,
  }) => {
    let adminEndpointCalled = false;

    await page.route(`${MOCK_API_BASE}/**`, async (route) => {
      const url = new URL(route.request().url());
      if (url.pathname === "/v1/profile") {
        return route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({
            profile: {
              id: "user-citizen-1",
              display_name: "Test Citizen",
              preferred_language: "en",
              role: "citizen",
              status: "active",
              created_at: "2026-11-29T00:00:00Z",
            },
          }),
        });
      }
      if (
        url.pathname === "/v1/moderation/cases" ||
        url.pathname === "/v1/admin/audit-logs" ||
        url.pathname === "/v1/admin/metrics"
      ) {
        adminEndpointCalled = true;
        return route.fulfill({
          status: 403,
          contentType: "application/json",
          body: JSON.stringify({
            error: "forbidden",
            message: "Administrative role required.",
          }),
        });
      }
      return route.fulfill({ status: 404, contentType: "application/json", body: "{}" });
    });

    await page.goto(`${ADMIN_BASE}/`, { waitUntil: "networkidle" });
    await page.locator("#adminApiUrl").fill(MOCK_API_BASE);
    await page.locator("#adminToken").fill("citizen-jwt-token");
    await page.getByRole("button", { name: "Sync Live RBAC Data" }).click();

    await expect(page.getByTestId("rbac-error-alert")).toContainText("403 Forbidden");
    await expect(page.getByTestId("rbac-error-alert")).toContainText("citizen");
    await expect(page.getByTestId("moderation-rbac-denied")).toBeVisible();
    await expect(page.getByTestId("escalation-rbac-denied")).toBeVisible();
    await expect(page.getByTestId("audit-rbac-denied")).toBeVisible();
    await expect(page.getByRole("button", { name: "Record Official Reference" })).toBeDisabled();
    await expect(page.getByRole("button", { name: "Escalate Grievance" })).toBeDisabled();
    expect(adminEndpointCalled).toBe(false);
  });

  test("Backend 403 Forbidden on admin routes enforces RBAC denial even if profile check is bypassed", async ({
    page,
  }) => {
    await page.route(`${MOCK_API_BASE}/**`, async (route) => {
      const url = new URL(route.request().url());
      if (url.pathname === "/v1/profile") {
        return route.fulfill({
          status: 404,
          contentType: "application/json",
          body: JSON.stringify({ error: "not_found", message: "Not found" }),
        });
      }
      if (url.pathname === "/v1/authorities") {
        return route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({ authorities: [] }),
        });
      }
      if (
        url.pathname === "/v1/moderation/cases" ||
        url.pathname === "/v1/admin/audit-logs" ||
        url.pathname === "/v1/admin/metrics"
      ) {
        return route.fulfill({
          status: 403,
          contentType: "application/json",
          body: JSON.stringify({
            error: "forbidden",
            message: "Administrative role required.",
          }),
        });
      }
      return route.fulfill({ status: 404, contentType: "application/json", body: "{}" });
    });

    await page.goto(`${ADMIN_BASE}/`, { waitUntil: "networkidle" });
    await page.locator("#adminApiUrl").fill(MOCK_API_BASE);
    await page.locator("#adminToken").fill("citizen-jwt-token");
    await page.getByRole("button", { name: "Sync Live RBAC Data" }).click();

    await expect(page.getByTestId("rbac-error-alert")).toContainText(
      "Administrative role required.",
    );
    await expect(page.getByTestId("moderation-rbac-denied")).toBeVisible();
    await expect(page.getByRole("button", { name: "Record Official Reference" })).toBeDisabled();
  });

  test("Authorized admin completes moderation, audit log filtering, official reference recording, and escalation with 0 axe violations", async ({
    page,
  }) => {
    const recordedRefs = [];
    const escalations = [];

    await page.route(`${MOCK_API_BASE}/**`, async (route) => {
      const url = new URL(route.request().url());
      const auth = route.request().headers()["authorization"];
      if (auth !== "Bearer super-admin-jwt") {
        return route.fulfill({
          status: 403,
          contentType: "application/json",
          body: JSON.stringify({ error: "forbidden", message: "Administrative role required." }),
        });
      }

      if (url.pathname === "/v1/profile") {
        return route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({
            profile: {
              id: "user-admin-1",
              display_name: "Bhubaneswar Moderator",
              preferred_language: "en",
              role: "super_admin",
              status: "active",
              created_at: "2026-11-29T00:00:00Z",
            },
          }),
        });
      }

      if (url.pathname === "/v1/authorities") {
        return route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({
            authorities: [
              {
                id: "IN-OD-BBSR-BMC",
                official_name: "Bhubaneswar Municipal Corporation (BMC)",
                government_level: "municipal",
                submission_capability_level: "B",
                official_website: "https://bmc.gov.in",
                official_grievance_portal: "https://sujog.odisha.gov.in",
                verification_source: "Official BMC Portal & Registry",
                last_verified_at: "2026-03-01",
              },
            ],
          }),
        });
      }

      if (url.pathname === "/v1/moderation/cases") {
        return route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({
            cases: [
              {
                id: "mod-101",
                target_type: "comment",
                target_id: "cmt-55",
                reason_code: "possible_pii",
                status: "open",
                created_at: "2026-11-29T06:00:00Z",
              },
              {
                id: "mod-102",
                target_type: "evidence",
                target_id: "ev-88",
                reason_code: "blurry_or_unverified",
                status: "open",
                created_at: "2026-11-29T06:15:00Z",
              },
            ],
          }),
        });
      }

      if (url.pathname === "/v1/admin/audit-logs") {
        return route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({
            audit_events: [
              {
                id: "aud-1",
                actor_user_id: "user-citizen-9",
                actor_role: "citizen",
                action: "profile_delete",
                resource_type: "user",
                resource_id: "user-citizen-9",
                occurred_at: "2026-11-29T05:30:00Z",
              },
              {
                id: "aud-2",
                actor_user_id: "user-admin-1",
                actor_role: "super_admin",
                action: "authority_registry_sync",
                resource_type: "authority",
                resource_id: "IN-OD-BBSR-BMC",
                occurred_at: "2026-11-29T06:20:00Z",
              },
            ],
          }),
        });
      }

      if (url.pathname === "/v1/admin/metrics") {
        return route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({
            total_grievances: 12,
            public_issues: 8,
            private_grievances: 4,
            open_moderation_cases: 2,
          }),
        });
      }

      if (url.pathname === "/v1/public/issues") {
        return route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({
            issues: [
              {
                id: "g-101",
                civic1_code: "CVC-BBSR-101",
                title: "Overflowing drain near Saheed Nagar",
                category_id: "sanitation",
                subcategory_id: "drainage",
                visibility: "public",
                internal_status: "delivered_but_unacknowledged",
                assigned_authority_id: "IN-OD-BBSR-BMC",
              },
            ],
          }),
        });
      }

      if (url.pathname === "/v1/grievances/g-101/official-reference") {
        const body = route.request().postDataJSON();
        recordedRefs.push(body);
        return route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({
            grievance_id: "g-101",
            internal_status: "officially_acknowledged",
            official_reference: body.official_reference,
          }),
        });
      }

      if (url.pathname === "/v1/grievances/g-101/escalate") {
        const body = route.request().postDataJSON();
        escalations.push(body);
        return route.fulfill({
          status: 200,
          contentType: "application/json",
          body: JSON.stringify({
            grievance_id: "g-101",
            internal_status: "escalation_requested",
            reason: body.reason,
          }),
        });
      }

      return route.fulfill({ status: 404, contentType: "application/json", body: "{}" });
    });

    await page.goto(`${ADMIN_BASE}/`, { waitUntil: "networkidle" });
    await page.locator("#adminApiUrl").fill(MOCK_API_BASE);
    await page.locator("#adminToken").fill("super-admin-jwt");
    await page.getByRole("button", { name: "Sync Live RBAC Data" }).click();

    await expect(page.getByTestId("admin-metrics-grid")).toContainText("12");
    await expect(page.getByTestId("mod-case-mod-101")).toBeVisible();
    await expect(page.getByTestId("mod-case-mod-102")).toBeVisible();

    // 1. Moderation Queue: approve comment, flag evidence
    const row1 = page.getByTestId("mod-case-mod-101");
    await row1.getByLabel("Review Note").fill("No PII present");
    await row1.getByRole("button", { name: "Approve" }).click();
    await expect(row1).toContainText("approved");

    const row2 = page.getByTestId("mod-case-mod-102");
    await row2.getByRole("button", { name: "Flag" }).click();
    await expect(row2).toContainText("flagged");

    // 2. Audit Log Viewer: filter by search query
    await expect(page.locator("body")).toContainText("profile_delete");
    await expect(page.locator("body")).toContainText("authority_registry_sync");
    await page.locator("#auditSearch").fill("profile_delete");
    await expect(page.locator("body")).not.toContainText("IN-OD-BBSR-BMC · authority_registry_sync");

    // 3. Official Reference Recording (never fabricated) & Escalation
    await page.locator("#knownGrievanceSelect").selectOption("g-101");
    await expect(page.locator("#officialRefValue")).toHaveValue("");
    await page.locator("#officialRefValue").fill("BMC-SUJOG-2026-00999");
    await page.getByRole("button", { name: "Record Official Reference" }).click();
    await expect(page.locator("body")).toContainText("BMC-SUJOG-2026-00999");
    expect(recordedRefs).toEqual([{ official_reference: "BMC-SUJOG-2026-00999" }]);

    await page.locator("#escalateReason").fill("Delayed beyond SLA");
    await page.getByRole("button", { name: "Escalate Grievance" }).click();
    await expect(page.locator("body")).toContainText("escalation_requested");
    expect(escalations).toEqual([{ reason: "Delayed beyond SLA" }]);

    // 4. Accessibility check
    await assertNoSeriousOrCriticalAxe(page, "Admin Console (authenticated)");
  });
});
