import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

const root = process.cwd();
const citizenHtml = fs.readFileSync(path.join(root, "apps/web/public/civic1-citizen-web.html"), "utf8");
const adminHtml = fs.readFileSync(path.join(root, "apps/admin/public/civic1-admin-console.html"), "utf8");

// 1. Accessibility & semantic landmarks (static demo)
assert.ok(citizenHtml.includes('role="alert"'), "Citizen web app must have ARIA alert role for emergency banner");
assert.ok(citizenHtml.includes('aria-label="Primary Citizen Navigation"'), "Citizen web app must have primary navigation landmark");
assert.ok(citizenHtml.includes("min-height: 48px"), "Touch targets must enforce >= 48px accessibility floor");
assert.ok(citizenHtml.includes("high-contrast") && citizenHtml.includes("large-text"), "Accessibility toggles must be present");
assert.ok(citizenHtml.includes(".sr-only {"), ".sr-only utility CSS must be defined");
assert.ok(!citizenHtml.includes(".innerHTML ="), "Citizen web demo must not use unsafe innerHTML assignment");

// 2. Non-affiliation & non-emergency disclosures
assert.ok(citizenHtml.includes("not affiliated with any government agency"), "Independent platform disclosure required");
assert.ok(citizenHtml.includes("112") && citizenHtml.includes("108") && citizenHtml.includes("1912"), "Verified emergency helplines required");

// 3. Multilingual support (English, Hindi, Odia + extensible bundles)
for (const locale of ["en", "hi", "or", "bn", "ta", "te", "mr"]) {
  const bundle = JSON.parse(fs.readFileSync(path.join(root, `packages/localization/${locale}.json`), "utf8"));
  assert.equal(bundle.locale, locale);
  assert.ok(bundle.nav.home && bundle.nav.explore && bundle.nav.report && bundle.nav.my_reports && bundle.nav.profile);
}
for (const key of ["nav_home", "nav_explore", "nav_report", "nav_my_reports", "nav_profile", "save_draft", "confirm_submit"]) {
  assert.ok(citizenHtml.includes(`data-i18n="${key}"`), `Citizen web demo must wire data-i18n="${key}"`);
}

// 4. Next.js Citizen Web App completeness
const webCss = fs.readFileSync(path.join(root, "apps/web/src/app/globals.css"), "utf8");
const webShell = fs.readFileSync(path.join(root, "apps/web/src/components/AppShell.tsx"), "utf8");
const webReport = fs.readFileSync(path.join(root, "apps/web/src/app/report/page.tsx"), "utf8");
const webProfile = fs.readFileSync(path.join(root, "apps/web/src/app/profile/page.tsx"), "utf8");
assert.ok(webCss.includes("min-height: 48px"), "Next.js web CSS must enforce >= 48px touch targets");
assert.ok(webCss.includes(".high-contrast") && webCss.includes(".large-text"), "Next.js web CSS must support high-contrast & large-text");
assert.ok(webShell.includes('aria-label="Primary Citizen Navigation"'), "Next.js AppShell must have primary navigation landmark");
assert.ok(webReport.includes('role="alert"') && webReport.includes("112") && webReport.includes("108") && webReport.includes("1912"), "Next.js Report page must have emergency alert");
assert.ok(webProfile.includes("civic1-dpdp-export.json") && webProfile.includes("clearLocalReports"), "Next.js Profile page must provide DPDP export & deletion");

// 5. Admin RBAC & Audit disclosure (static + Next.js)
assert.ok(adminHtml.includes("Role-Based Access Control (RBAC)") && adminHtml.includes("403 Forbidden"), "Admin console must document RBAC enforcement");
const adminPage = fs.readFileSync(path.join(root, "apps/admin/src/app/page.tsx"), "utf8");
assert.ok(adminPage.includes("Role-Based Access Control (RBAC)") && adminPage.includes("403 Forbidden") && adminPage.includes("audit_events"), "Next.js Admin Console must document RBAC & audit_events");

// 6. OpenAPI contract reconciliation
const openapi = fs.readFileSync(path.join(root, "packages/contracts/openapi.yaml"), "utf8");
for (const route of ["/grievances/{id}/evidence:", "/notifications:", "/admin/metrics:"]) {
  assert.ok(openapi.includes(route), `OpenAPI spec must include ${route}`);
}

console.log("NODE_WEB_ACCESSIBILITY_AND_I18N_TESTS_PASSED=true");
