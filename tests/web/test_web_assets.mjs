import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

const root = process.cwd();
const citizenHtml = fs.readFileSync(path.join(root, "apps/web/public/civic1-citizen-web.html"), "utf8");
const adminHtml = fs.readFileSync(path.join(root, "apps/admin/public/civic1-admin-console.html"), "utf8");

// 1. Accessibility & semantic landmarks
assert.ok(citizenHtml.includes('role="alert"'), "Citizen web app must have ARIA alert role for emergency banner");
assert.ok(citizenHtml.includes('aria-label="Primary Citizen Navigation"'), "Citizen web app must have primary navigation landmark");
assert.ok(citizenHtml.includes("min-height: 48px"), "Touch targets must enforce >= 48px accessibility floor");
assert.ok(citizenHtml.includes("high-contrast") && citizenHtml.includes("large-text"), "Accessibility toggles must be present");

// 2. Non-affiliation & non-emergency disclosures
assert.ok(citizenHtml.includes("not affiliated with any government agency"), "Independent platform disclosure required");
assert.ok(citizenHtml.includes("112") && citizenHtml.includes("108") && citizenHtml.includes("1912"), "Verified emergency helplines required");

// 3. Multilingual support (English, Hindi, Odia)
for (const locale of ["en", "hi", "or", "bn", "ta", "te", "mr"]) {
  const bundle = JSON.parse(fs.readFileSync(path.join(root, `packages/localization/${locale}.json`), "utf8"));
  assert.equal(bundle.locale, locale);
  assert.ok(bundle.nav.home && bundle.nav.explore && bundle.nav.report && bundle.nav.my_reports && bundle.nav.profile);
}

// 4. Admin RBAC & Audit disclosure
assert.ok(adminHtml.includes("Role-Based Access Control (RBAC)") && adminHtml.includes("403 Forbidden"), "Admin console must document RBAC enforcement");

console.log("NODE_WEB_ACCESSIBILITY_AND_I18N_TESTS_PASSED=true");
