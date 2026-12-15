import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";

const WEB_BASE = process.env.CIVIC1_WEB_URL || "http://127.0.0.1:3000";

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

function createStatefulMockApi() {
  const state = {
    user: {
      id: "user-bbsr-1",
      display_name: "Asha Citizen",
      preferred_language: "en",
      role: "citizen",
      status: "active",
      created_at: "2026-11-29T00:00:00Z",
    },
    token: "mock-jwt-token-123",
    grievances: [
      {
        id: "grv-seed-1",
        civic1_code: "CIV1-SEED0001",
        reporter_user_id: "user-bbsr-1",
        title: "Broken streetlight near Saheed Nagar",
        public_redacted_description: "Streetlight out near Saheed Nagar market",
        original_description: "Streetlight out near Saheed Nagar market",
        category_id: "electricity",
        subcategory_id: "streetlight",
        visibility: "public",
        internal_status: "delivered_but_unacknowledged",
        official_reference: null,
        assigned_authority_id: "tpcodl",
        latitude: 20.289,
        longitude: 85.847,
        public_latitude: 20.289,
        public_longitude: 85.847,
        emergency_detected: false,
        confirmation_count: 2,
        created_at: "2026-11-29T01:00:00Z",
      },
    ],
  };

  const authorities = [
    {
      id: "bmc",
      official_name: "Bhubaneswar Municipal Corporation (BMC)",
      government_level: "municipal",
      submission_capability_level: "B",
      official_website: "https://bmc.gov.in",
      official_grievance_portal: "https://sujog.odisha.gov.in",
      verification_source: "pilot_registry",
      last_verified_at: "2026-11-29",
    },
    {
      id: "tpcodl",
      official_name: "TP Central Odisha Distribution Ltd (TPCODL)",
      government_level: "state_utility",
      submission_capability_level: "B",
      official_website: "https://tpcentralodisha.com",
      official_grievance_portal: "https://tpcentralodisha.com",
      verification_source: "pilot_registry",
      last_verified_at: "2026-11-29",
    },
  ];

  const categories = [
    { id: "roads_transport_infra", name: "Roads & Transport" },
    { id: "municipal_services", name: "Municipal Services" },
    { id: "water_sanitation", name: "Water & Sanitation" },
    { id: "electricity", name: "Electricity" },
  ];

  return {
    state,
    async attach(page) {
      await page.route("**/v1/**", async (route) => {
        const req = route.request();
        const url = new URL(req.url());
        const path = url.pathname.replace(/^\/api/, "");
        const method = req.method();

        const json = (status, body) =>
          route.fulfill({
            status,
            contentType: "application/json",
            body: JSON.stringify(body),
          });

        if (path === "/v1/health" && method === "GET") {
          return json(200, {
            status: "ok",
            service: "civic1-api",
            pilot_geography: "Bhubaneswar, Odisha",
            government_affiliation: false,
          });
        }
        if (path === "/v1/authorities" && method === "GET") {
          return json(200, { authorities });
        }
        if (path === "/v1/categories" && method === "GET") {
          return json(200, { categories });
        }
        if (path === "/v1/auth/otp/request" && method === "POST") {
          const body = req.postDataJSON();
          return json(202, {
            identifier: body.identifier,
            channel: body.channel || "phone_otp",
            expires_in_seconds: 300,
            dev_test_otp: "123456",
          });
        }
        if (path === "/v1/auth/otp/verify" && method === "POST") {
          const body = req.postDataJSON();
          if (body.code !== "123456") {
            return json(401, { error: "invalid_otp", message: "Invalid or expired OTP code." });
          }
          if (body.display_name) state.user.display_name = body.display_name;
          return json(200, {
            access_token: state.token,
            token_type: "Bearer",
            user: state.user,
          });
        }
        if (path === "/v1/profile" && method === "GET") {
          return json(200, { profile: state.user });
        }
        if (path === "/v1/profile" && method === "PATCH") {
          const body = req.postDataJSON();
          if (body.display_name) state.user.display_name = body.display_name;
          if (body.preferred_language) state.user.preferred_language = body.preferred_language;
          return json(200, { profile: state.user });
        }
        if (path === "/v1/profile/export" && method === "POST") {
          return json(200, {
            user: state.user,
            grievances: state.grievances,
            exported_at: new Date().toISOString(),
          });
        }
        if (path === "/v1/notifications" && method === "GET") {
          return json(200, {
            notifications: [
              {
                id: "notif-1",
                user_id: state.user.id,
                event_type: "grievance_submitted",
                lockscreen_safe_title: "Civic1 update available",
                detail_body: "Your grievance was prepared for authority delivery.",
                read_flag: false,
                created_at: new Date().toISOString(),
              },
            ],
          });
        }
        if (path === "/v1/classify" && method === "POST") {
          const body = req.postDataJSON();
          const desc = String(body.description || "");
          return json(200, {
            category_id: "roads_transport_infra",
            subcategory_id: "pothole",
            classification_confidence: 0.92,
            default_visibility: "public",
            emergency: { is_emergency: /live wire|sparking|fire/i.test(desc) },
            sensitive_info_indicators: [],
            public_redacted_preview: desc.replace(/\d{10}/g, "[REDACTED_PHONE]"),
            needs_clarification: false,
            suggested_description: desc,
          });
        }
        if (path === "/v1/jurisdictions/resolve" && method === "POST") {
          return json(200, {
            primary_authority: authorities[0],
            candidate_authorities: authorities,
            jurisdiction_confidence: 0.91,
            in_pilot_coverage: true,
            uncertainty_disclosure: "Verified Bhubaneswar ward boundary match.",
            requires_clarification: false,
          });
        }
        if (path === "/v1/grievances" && method === "POST") {
          const body = req.postDataJSON();
          const id = `grv-${state.grievances.length + 1}`;
          const rec = {
            id,
            civic1_code: `CIV1-000${state.grievances.length + 1}`,
            reporter_user_id: state.user.id,
            title: body.title,
            public_redacted_description: body.description,
            original_description: body.description,
            category_id: "roads_transport_infra",
            subcategory_id: "pothole",
            visibility: body.visibility || "public",
            internal_status: "awaiting_citizen_confirmation",
            official_reference: null,
            assigned_authority_id: "bmc",
            latitude: body.latitude,
            longitude: body.longitude,
            public_latitude: 20.289,
            public_longitude: 85.847,
            emergency_detected: false,
            confirmation_count: 1,
            created_at: new Date().toISOString(),
          };
          state.grievances.unshift(rec);
          return json(201, rec);
        }
        if (path === "/v1/grievances" && method === "GET") {
          return json(200, { grievances: state.grievances });
        }
        const confirmSubmitMatch = path.match(/^\/v1\/grievances\/([^/]+)\/confirm-submit$/);
        if (confirmSubmitMatch && method === "POST") {
          const g = state.grievances.find((x) => x.id === confirmSubmitMatch[1]);
          if (g) g.internal_status = "delivered_but_unacknowledged";
          return json(200, {
            capability_level: "B",
            adapter_name: "official_email_adapter",
            submission_status: "delivered_but_unacknowledged",
            official_reference: null,
            disclosure: "Prepared for BMC official email delivery; no guarantee of resolution.",
            next_steps: ["Wait for BMC acknowledgement or record official reference if received."],
            idempotency_key: "idem-1",
          });
        }
        const refMatch = path.match(/^\/v1\/grievances\/([^/]+)\/official-reference$/);
        if (refMatch && method === "POST") {
          const body = req.postDataJSON();
          const g = state.grievances.find((x) => x.id === refMatch[1]);
          if (g) {
            g.official_reference = body.official_reference;
            g.internal_status = "officially_acknowledged";
          }
          return json(200, {
            grievance_id: refMatch[1],
            internal_status: "officially_acknowledged",
            official_reference: body.official_reference,
          });
        }
        const detailMatch = path.match(/^\/v1\/grievances\/([^/]+)$/);
        if (detailMatch && method === "GET") {
          const g = state.grievances.find((x) => x.id === detailMatch[1]);
          return g ? json(200, g) : json(404, { error: "not_found" });
        }
        if (path === "/v1/public/issues" && method === "GET") {
          const pub = state.grievances.filter((g) => g.visibility === "public");
          return json(200, { issues: pub });
        }
        if (path === "/v1/public/map" && method === "GET") {
          const pub = state.grievances.filter((g) => g.visibility === "public");
          return json(200, {
            clusters: pub.map((g) => ({
              latitude: g.public_latitude || 20.289,
              longitude: g.public_longitude || 85.847,
              count: 1,
              issues: [
                {
                  id: g.id,
                  civic1_code: g.civic1_code,
                  category_id: g.category_id,
                  latitude: g.public_latitude || 20.289,
                  longitude: g.public_longitude || 85.847,
                },
              ],
            })),
          });
        }
        const confirmPubMatch = path.match(/^\/v1\/public\/issues\/([^/]+)\/confirm$/);
        if (confirmPubMatch && method === "POST") {
          const g = state.grievances.find((x) => x.id === confirmPubMatch[1]);
          if (g) g.confirmation_count = (g.confirmation_count || 1) + 1;
          return json(200, {
            grievance_id: confirmPubMatch[1],
            confirmation_type: "seen_too",
            confirmations_count: g ? g.confirmation_count : 2,
          });
        }
        const commentMatch = path.match(/^\/v1\/public\/issues\/([^/]+)\/comments$/);
        if (commentMatch && method === "POST") {
          return json(201, {
            comment_id: "cmt-1",
            moderation_status: "pending_moderation",
          });
        }
        return json(404, { error: "unhandled_mock_route", path });
      });
    },
  };
}

test.describe("Civic1 Citizen Web — API integration, Offline IndexedDB & E2E", () => {
  test("OTP login flow on Profile, trust disclosures on Home, and 0 axe violations", async ({
    page,
  }) => {
    const api = createStatefulMockApi();
    await api.attach(page);

    await page.goto(`${WEB_BASE}/`, { waitUntil: "networkidle" });
    await expect(page.getByText("Bhubaneswar-Only Pilot Notice:")).toBeVisible();
    await expect(page.getByText("Submission Capability (Level A / B / C)")).toBeVisible();
    await assertNoSeriousOrCriticalAxe(page, "Home API view");

    await page.goto(`${WEB_BASE}/profile`, { waitUntil: "networkidle" });
    await page.locator("#otpChannel").selectOption("phone_otp");
    await page.locator("#otpIdentifier").fill("+919876543210");
    await page.getByRole("button", { name: "Send OTP" }).click();
    await expect(page.getByTestId("dev-otp-code")).toHaveText("123456");

    await page.locator("#otpCode").fill("123456");
    await page.getByRole("button", { name: "Verify & Sign In" }).click();

    await expect(page.getByRole("heading", { name: /Citizen Account \(user-bbsr-1\)/i })).toBeVisible();
    await assertNoSeriousOrCriticalAxe(page, "Profile signed-in view");
  });

  test("<=60s guided report flow submits to API and My Reports detail/timeline works", async ({
    page,
  }) => {
    const api = createStatefulMockApi();
    await api.attach(page);

    await page.addInitScript(() => {
      window.localStorage.setItem("civic1_auth_token_v1", "mock-jwt-token-123");
      window.localStorage.setItem(
        "civic1_auth_user_v1",
        JSON.stringify({
          id: "user-bbsr-1",
          display_name: "Asha Citizen",
          preferred_language: "en",
          role: "citizen",
          status: "active",
          created_at: "2026-11-29T00:00:00Z",
        }),
      );
    });

    await page.goto(`${WEB_BASE}/report`, { waitUntil: "networkidle" });
    await page.locator("#repTitle").fill("Deep pothole on Janpath");
    await page.locator("#repDesc").fill("Large pothole near Saheed Nagar, call 9876543210");
    await page.getByRole("button", { name: "Next: Authority & Privacy" }).click();

    await expect(page.getByText("Bhubaneswar Municipal Corporation (BMC)")).toBeVisible();
    await expect(page.getByText("[REDACTED_PHONE]")).toBeVisible();
    await page.getByRole("button", { name: "Next: Confirm & Submit" }).click();

    await page.locator("#repConfirmCheck").check();
    await page.getByRole("button", { name: "Confirm & Submit" }).click();

    await expect(page.getByRole("heading", { name: /Report Prepared: CIV1-/i })).toBeVisible();
    await assertNoSeriousOrCriticalAxe(page, "Report submitted view");

    await page.goto(`${WEB_BASE}/my-reports`, { waitUntil: "networkidle" });
    await expect(page.getByText("Deep pothole on Janpath")).toBeVisible();
    await page.getByRole("button", { name: "View Detail & Timeline" }).first().click();
    await expect(page.getByRole("heading", { name: "Grievance Timeline" })).toBeVisible();

    await page.locator('input[placeholder*="BMC-2026"]').first().fill("BMC-2026-991");
    await page.getByRole("button", { name: "Save Official Reference" }).first().click();
    await expect(page.getByText(/Officially Acknowledged: BMC-2026-991/)).toBeVisible();
    await assertNoSeriousOrCriticalAxe(page, "My Reports detail & timeline");
  });

  test("Explore map with ward and authority filters + community confirm", async ({ page }) => {
    const api = createStatefulMockApi();
    await api.attach(page);

    await page.addInitScript(() => {
      window.localStorage.setItem("civic1_auth_token_v1", "mock-jwt-token-123");
      window.localStorage.setItem(
        "civic1_auth_user_v1",
        JSON.stringify({
          id: "user-bbsr-1",
          display_name: "Asha Citizen",
          preferred_language: "en",
          role: "citizen",
          status: "active",
          created_at: "2026-11-29T00:00:00Z",
        }),
      );
    });

    await page.goto(`${WEB_BASE}/explore`, { waitUntil: "networkidle" });
    await expect(page.locator('svg[aria-label="Map of Bhubaneswar public grievance clusters"]')).toBeVisible();
    await expect(page.getByRole("heading", { name: "Broken streetlight near Saheed Nagar" })).toBeVisible();

    await page.locator("#filterAuthority").selectOption("tpcodl");
    await expect(page.getByRole("heading", { name: "Broken streetlight near Saheed Nagar" })).toBeVisible();

    await page.locator("#filterAuthority").selectOption("bmc");
    await expect(
      page.getByText("No public issues matching the current ward, authority, or category filters."),
    ).toBeVisible();

    await page.locator("#filterAuthority").selectOption("all");
    await page.getByRole("button", { name: /Confirm/i }).first().click();
    await expect(page.getByText(/total confirmations/)).toBeVisible();
    await assertNoSeriousOrCriticalAxe(page, "Explore map & filters");
  });

  test("IndexedDB offline draft queue persists across reload and syncs when online", async ({
    page,
  }) => {
    const api = createStatefulMockApi();
    await api.attach(page);

    await page.goto(`${WEB_BASE}/report`, { waitUntil: "networkidle" });
    await page.locator("#repTitle").fill("Offline water leak report");
    await page.locator("#repDesc").fill("WATCO pipe leaking in Unit-VIII");
    await page.getByRole("button", { name: "Save Offline Draft" }).click();

    await expect(page.getByText(/Saved to IndexedDB offline draft queue/)).toBeVisible();

    await page.goto(`${WEB_BASE}/my-reports`, { waitUntil: "networkidle" });
    await page.reload({ waitUntil: "networkidle" });
    await expect(page.getByText("IndexedDB Offline Drafts & Sync Queue (1)")).toBeVisible();
    await expect(page.getByText("Offline water leak report")).toBeVisible();

    // Sign in via OTP on My Reports and sync the IndexedDB draft to API
    await page.locator("#otpChannel").selectOption("phone_otp");
    await page.locator("#otpIdentifier").fill("+919876543210");
    await page.getByRole("button", { name: "Send OTP" }).click();
    await page.locator("#otpCode").fill("123456");
    await page.getByRole("button", { name: "Verify & Sign In" }).click();

    await expect(page.getByRole("heading", { name: /Submitted Grievances/i })).toBeVisible();
    await page.getByRole("button", { name: "Submit / Sync to API" }).click();

    await expect(page.getByText("IndexedDB Offline Drafts & Sync Queue (0)")).toBeVisible();
    await expect(page.getByText("Offline water leak report")).toBeVisible();
    await assertNoSeriousOrCriticalAxe(page, "My Reports after IndexedDB sync");
  });
});
