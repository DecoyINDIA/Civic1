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

const LOCALES = ["en", "hi", "or"];

async function runAxeAudit(page, label) {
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

  return results;
}

test.describe("WP-E4 Multi-Locale WCAG 2.2 AA & Axe Accessibility Suite", () => {
  for (const locale of LOCALES) {
    test.describe(`Citizen Web (${locale})`, () => {
      for (const tab of CITIZEN_TABS) {
        test(`${tab.name} (${tab.path}) [${locale}] passes axe WCAG 2.2 AA (0 serious/critical)`, async ({
          page,
        }) => {
          await page.addInitScript((loc) => {
            window.localStorage.setItem(
              "civic1_a11y_v1",
              JSON.stringify({
                locale: loc,
                highContrast: false,
                largeText: false,
                lockScreenPrivacy: true,
              }),
            );
          }, locale);

          const response = await page.goto(`${WEB_BASE}${tab.path}`, {
            waitUntil: "networkidle",
          });
          expect(response?.status()).toBeLessThan(400);
          await expect(page.locator("html")).toHaveAttribute("lang", locale);

          await runAxeAudit(page, `Citizen Web ${tab.path} [${locale}]`);
        });
      }
    });
  }

  test("Citizen Web high-contrast + large-text mode passes axe WCAG 2.2 AA", async ({
    page,
  }) => {
    await page.addInitScript(() => {
      window.localStorage.setItem(
        "civic1_a11y_v1",
        JSON.stringify({
          locale: "en",
          highContrast: true,
          largeText: true,
          lockScreenPrivacy: true,
        }),
      );
    });

    for (const tab of CITIZEN_TABS) {
      await page.goto(`${WEB_BASE}${tab.path}`, { waitUntil: "networkidle" });
      await expect(page.locator("body")).toHaveClass(/high-contrast/);
      await expect(page.locator("body")).toHaveClass(/large-text/);
      await runAxeAudit(page, `Citizen Web ${tab.path} [high-contrast+large-text]`);
    }
  });

  test("Citizen Web keyboard navigation: skip link, language selector, and 5-tab nav", async ({
    page,
  }) => {
    await page.goto(`${WEB_BASE}/`, { waitUntil: "networkidle" });

    await page.keyboard.press("Tab");
    const skipLink = page.locator("a.skip-link");
    await expect(skipLink).toBeFocused();
    await expect(skipLink).toHaveAttribute("href", "#main-content");

    await expect(page.locator("#langSelect")).toBeVisible();
    await expect(
      page.locator('nav[aria-label="Primary Citizen Navigation"] a'),
    ).toHaveCount(5);
  });

  test("Admin Console (/) passes axe WCAG 2.2 AA in default and RBAC-denied states", async ({
    page,
  }) => {
    await page.goto(`${ADMIN_BASE}/`, { waitUntil: "networkidle" });
    await runAxeAudit(page, "Admin Console / [default]");

    await page.getByRole("button", { name: "Sync Live RBAC Data" }).click();
    await expect(page.getByTestId("rbac-error-alert")).toBeVisible();
    await runAxeAudit(page, "Admin Console / [rbac-denied]");
  });
});
