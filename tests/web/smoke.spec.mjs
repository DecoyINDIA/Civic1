import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";

const WEB_BASE = process.env.CIVIC1_WEB_URL || "http://127.0.0.1:3000";
const ADMIN_BASE = process.env.CIVIC1_ADMIN_URL || "http://127.0.0.1:3001";

const CITIZEN_TABS = [
  { path: "/", name: "Home" },
  { path: "/explore", name: "Explore" },
  { path: "/report", name: "Report" },
  { path: "/my-reports", name: "My Reports" },
  { path: "/profile", name: "Profile" },
];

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

test.describe("Civic1 Citizen Web — 5 tabs smoke & axe", () => {
  for (const tab of CITIZEN_TABS) {
    test(`${tab.name} (${tab.path}) renders cleanly with 0 serious/critical axe violations`, async ({
      page,
    }) => {
      const pageErrors = [];
      page.on("pageerror", (err) => pageErrors.push(err.message));

      const response = await page.goto(`${WEB_BASE}${tab.path}`, {
        waitUntil: "networkidle",
      });
      expect(response?.status(), `${tab.path} HTTP status`).toBeLessThan(400);

      await expect(page.locator('nav[aria-label="Primary Citizen Navigation"]')).toBeVisible();
      await expect(page.locator('nav[aria-label="Primary Citizen Navigation"] a')).toHaveCount(5);
      await expect(page.locator(".disclosure-banner")).toContainText("Independent Platform");
      await expect(page.locator("main#main-content")).toBeVisible();

      expect(pageErrors, `${tab.path} uncaught page errors`).toEqual([]);
      await assertNoSeriousOrCriticalAxe(page, `Citizen Web ${tab.path}`);
    });
  }

  test("Citizen Web supports language switching (en/hi/or) and Report emergency disclosure", async ({
    page,
  }) => {
    await page.goto(`${WEB_BASE}/report`, { waitUntil: "networkidle" });

    await page.locator("#repDesc").fill("Live electric wire sparking on road");
    const emergencyAlert = page.locator('.emergency-alert[role="alert"]');
    await expect(emergencyAlert).toBeVisible();
    await expect(emergencyAlert).toContainText("112");
    await expect(emergencyAlert).toContainText("108");
    await expect(emergencyAlert).toContainText("1912");

    const langSelect = page.locator("#langSelect");
    await langSelect.selectOption("hi");
    await expect(page.locator("html")).toHaveAttribute("lang", "hi");

    await langSelect.selectOption("or");
    await expect(page.locator("html")).toHaveAttribute("lang", "or");

    await langSelect.selectOption("en");
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
  });
});

test.describe("Civic1 Admin Console — smoke & axe", () => {
  test("Admin Console (/) renders RBAC & audit disclosures with 0 serious/critical axe violations", async ({
    page,
  }) => {
    const pageErrors = [];
    page.on("pageerror", (err) => pageErrors.push(err.message));

    const response = await page.goto(`${ADMIN_BASE}/`, {
      waitUntil: "networkidle",
    });
    expect(response?.status(), "Admin / HTTP status").toBeLessThan(400);

    await expect(page.getByRole("heading", { name: /Civic1 RBAC Administration Console/i })).toBeVisible();
    await expect(page.locator("body")).toContainText("403 Forbidden");
    await expect(page.locator("body")).toContainText("audit_events");

    expect(pageErrors, "Admin / uncaught page errors").toEqual([]);
    await assertNoSeriousOrCriticalAxe(page, "Admin Console /");
  });
});
