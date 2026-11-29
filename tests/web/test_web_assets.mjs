import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

const root = process.cwd();

// 1. Standalone HTML demos must remain deleted (Next.js apps are canonical)
assert.equal(
  fs.existsSync(path.join(root, "apps/web/public/civic1-citizen-web.html")),
  false,
  "Standalone civic1-citizen-web.html must be removed",
);
assert.equal(
  fs.existsSync(path.join(root, "apps/admin/public/civic1-admin-console.html")),
  false,
  "Standalone civic1-admin-console.html must be removed",
);

// 2. Multilingual support (English, Hindi, Odia pilot + parked candidate bundles)
for (const locale of ["en", "hi", "or"]) {
  const bundle = JSON.parse(fs.readFileSync(path.join(root, `packages/localization/${locale}.json`), "utf8"));
  assert.equal(bundle.locale, locale);
  assert.ok(bundle.nav.home && bundle.nav.explore && bundle.nav.report && bundle.nav.my_reports && bundle.nav.profile);
}
for (const locale of ["bn", "ta", "te", "mr"]) {
  const bundle = JSON.parse(fs.readFileSync(path.join(root, `packages/localization/_candidates/${locale}.json`), "utf8"));
  assert.equal(bundle.locale, locale);
  assert.ok(bundle.nav.home && bundle.nav.explore && bundle.nav.report && bundle.nav.my_reports && bundle.nav.profile);
}

// 3. Next.js Citizen Web App completeness
const webCss = fs.readFileSync(path.join(root, "apps/web/src/app/globals.css"), "utf8");
const webShell = fs.readFileSync(path.join(root, "apps/web/src/components/AppShell.tsx"), "utf8");
const webReport = fs.readFileSync(path.join(root, "apps/web/src/app/report/page.tsx"), "utf8");
const webProfile = fs.readFileSync(path.join(root, "apps/web/src/app/profile/page.tsx"), "utf8");
assert.ok(webCss.includes("min-height: 48px"), "Next.js web CSS must enforce >= 48px touch targets");
assert.ok(webCss.includes(".high-contrast") && webCss.includes(".large-text"), "Next.js web CSS must support high-contrast & large-text");
assert.ok(webCss.includes(".sr-only"), "Next.js web CSS must define .sr-only utility");
assert.ok(webShell.includes('aria-label="Primary Citizen Navigation"'), "Next.js AppShell must have primary navigation landmark");
assert.ok(webReport.includes('role="alert"') && webReport.includes("112") && webReport.includes("108") && webReport.includes("1912"), "Next.js Report page must have emergency alert");
assert.ok(webProfile.includes("civic1-dpdp-export.json") && webProfile.includes("clearLocalReports"), "Next.js Profile page must provide DPDP export & deletion");

// 4. Admin RBAC & Audit disclosure (Next.js)
const adminPage = fs.readFileSync(path.join(root, "apps/admin/src/app/page.tsx"), "utf8");
assert.ok(adminPage.includes("Role-Based Access Control (RBAC)") && adminPage.includes("403 Forbidden") && adminPage.includes("audit_events"), "Next.js Admin Console must document RBAC & audit_events");

// 5. OpenAPI contract reconciliation
const openapi = fs.readFileSync(path.join(root, "packages/contracts/openapi.yaml"), "utf8");
for (const route of ["/grievances/{id}/evidence:", "/notifications:", "/admin/metrics:"]) {
  assert.ok(openapi.includes(route), `OpenAPI spec must include ${route}`);
}

console.log("NODE_WEB_ACCESSIBILITY_AND_I18N_TESTS_PASSED=true");
