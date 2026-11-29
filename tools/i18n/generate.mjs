#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "../..");
const LOC_DIR = path.join(ROOT, "packages/localization");
const PILOT_LOCALES = ["en", "hi", "or"];

const ANDROID_LOCALE_DIR = {
  en: "values",
  hi: "values-hi",
  or: "values-or",
};

const DISCLOSURE_ANDROID_KEY = {
  independent_platform: "disclosure_independent",
  not_emergency: "disclosure_emergency",
  no_guarantee: "disclosure_no_guarantee",
};

export function escapeAndroidXml(value) {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/'/g, "\\'")
    .replace(/"/g, '\\"');
}

function camelToSnake(str) {
  return str.replace(/([a-z0-9])([A-Z])/g, "$1_$2").toLowerCase();
}

function collectKeyPaths(obj, prefix = "") {
  const keys = [];
  for (const key of Object.keys(obj).sort()) {
    const full = prefix ? `${prefix}.${key}` : key;
    const val = obj[key];
    if (val !== null && typeof val === "object" && !Array.isArray(val)) {
      keys.push(...collectKeyPaths(val, full));
    } else {
      keys.push(full);
    }
  }
  return keys;
}

function getAtPath(obj, dotPath) {
  return dotPath.split(".").reduce((acc, part) => (acc ? acc[part] : undefined), obj);
}

export function loadAndValidateBundles() {
  const entries = fs.readdirSync(LOC_DIR, { withFileTypes: true });
  const unexpectedJson = entries
    .filter((e) => e.isFile() && e.name.endsWith(".json"))
    .map((e) => e.name.replace(/\.json$/, ""))
    .filter((loc) => !PILOT_LOCALES.includes(loc));

  if (unexpectedJson.length > 0) {
    throw new Error(
      `Unexpected non-pilot locale files in packages/localization/: ${unexpectedJson.join(", ")}. Park non-pilot locales under packages/localization/_candidates/.`
    );
  }

  const bundles = {};
  for (const locale of PILOT_LOCALES) {
    const filePath = path.join(LOC_DIR, `${locale}.json`);
    if (!fs.existsSync(filePath)) {
      throw new Error(`Missing pilot locale file: ${path.relative(ROOT, filePath)}`);
    }
    const parsed = JSON.parse(fs.readFileSync(filePath, "utf8"));
    if (parsed.locale !== locale) {
      throw new Error(`Locale mismatch in ${locale}.json: expected "${locale}", got "${parsed.locale}"`);
    }
    bundles[locale] = parsed;
  }

  const baseKeys = collectKeyPaths(bundles.en);
  for (const locale of PILOT_LOCALES) {
    const keys = collectKeyPaths(bundles[locale]);
    const missing = baseKeys.filter((k) => !keys.includes(k));
    const extra = keys.filter((k) => !baseKeys.includes(k));
    if (missing.length > 0 || extra.length > 0) {
      throw new Error(
        `Key parity failure for "${locale}": missing=[${missing.join(", ")}] extra=[${extra.join(", ")}]`
      );
    }
    for (const k of keys) {
      const val = getAtPath(bundles[locale], k);
      if (typeof val !== "string" || val.trim().length === 0) {
        throw new Error(`Empty or non-string value in ${locale}.json at "${k}"`);
      }
    }
  }

  return bundles;
}

export function renderAndroidStringsXml(bundle) {
  const lines = [
    '<?xml version="1.0" encoding="utf-8"?>',
    "<!-- GENERATED FILE — DO NOT EDIT DIRECTLY. Run: node tools/i18n/generate.mjs -->",
    "<resources>",
    `    <string name="app_name">${escapeAndroidXml(bundle.app_name)}</string>`,
  ];

  for (const [k, v] of Object.entries(bundle.nav)) {
    lines.push(`    <string name="nav_${k}">${escapeAndroidXml(v)}</string>`);
  }
  for (const [k, v] of Object.entries(bundle.actions)) {
    lines.push(`    <string name="action_${k}">${escapeAndroidXml(v)}</string>`);
  }
  for (const [k, v] of Object.entries(bundle.disclosures)) {
    const androidKey = DISCLOSURE_ANDROID_KEY[k] ?? `disclosure_${k}`;
    lines.push(`    <string name="${androidKey}">${escapeAndroidXml(v)}</string>`);
  }
  for (const [k, v] of Object.entries(bundle.trust_labels)) {
    lines.push(`    <string name="trust_${k}">${escapeAndroidXml(v)}</string>`);
  }
  for (const [k, v] of Object.entries(bundle.page_copy)) {
    lines.push(`    <string name="page_${camelToSnake(k)}">${escapeAndroidXml(v)}</string>`);
  }

  const extraSections = [
    ["pilot", bundle.pilot_scope],
    ["escalation", bundle.escalation_levels],
    ["category", bundle.categories],
    ["report", bundle.report_flow],
    ["explore", bundle.explore_copy],
    ["my_reports", bundle.my_reports_copy],
    ["profile", bundle.profile_copy],
    ["state", bundle.states],
  ];
  for (const [prefix, section] of extraSections) {
    if (!section) continue;
    for (const [k, v] of Object.entries(section)) {
      lines.push(`    <string name="${prefix}_${camelToSnake(k)}">${escapeAndroidXml(v)}</string>`);
    }
  }

  lines.push("</resources>");
  return lines.join("\n") + "\n";
}

export function renderWebI18nTs() {
  return `// GENERATED FILE — DO NOT EDIT DIRECTLY. Run: node tools/i18n/generate.mjs

import enBundle from "@civic1/localization/en.json";
import hiBundle from "@civic1/localization/hi.json";
import orBundle from "@civic1/localization/or.json";

export type Locale = "en" | "hi" | "or";

export interface LocalizationBundle {
  locale: string;
  locale_name: string;
  app_name: string;
  nav: {
    home: string;
    explore: string;
    report: string;
    my_reports: string;
    profile: string;
  };
  actions: {
    report_issue: string;
    confirm_submit: string;
    save_draft: string;
    verify_resolution: string;
    confirm_issue: string;
    follow: string;
  };
  disclosures: {
    independent_platform: string;
    not_emergency: string;
    no_guarantee: string;
  };
  trust_labels: {
    citizen_reported: string;
    community_confirmed: string;
    moderated: string;
    officially_acknowledged: string;
    authority_reported_resolution: string;
    citizen_verified_resolution: string;
  };
  page_copy: {
    homeTitle: string;
    homeSubtitle: string;
    exploreTitle: string;
    reportTitle: string;
    myReportsTitle: string;
    profileTitle: string;
  };
  pilot_scope: {
    badge: string;
    description: string;
    location_preset_label: string;
    coordinate_privacy: string;
  };
  escalation_levels: {
    level_a_label: string;
    level_a_desc: string;
    level_b_label: string;
    level_b_desc: string;
    level_c_label: string;
    level_c_desc: string;
    uncertainty_note: string;
  };
  categories: {
    all: string;
    roads_transport: string;
    municipal_services: string;
    water_sanitation: string;
    electricity: string;
  };
  report_flow: {
    title_label: string;
    title_placeholder: string;
    desc_label: string;
    desc_placeholder: string;
    visibility_label: string;
    visibility_public: string;
    visibility_private: string;
    probable_authority: string;
    submission_channel: string;
    redacted_preview: string;
    explicit_confirm: string;
    validation_missing_fields: string;
    validation_missing_confirm: string;
    capture_photo: string;
    use_gps: string;
  };
  explore_copy: {
    privacy_notice: string;
    filter_label: string;
    live_feed_note: string;
    offline_feed_note: string;
    empty_state: string;
  };
  my_reports_copy: {
    status_separation_note: string;
    empty_state: string;
    official_ref_pending: string;
    official_ref_placeholder: string;
    save_official_ref: string;
    sync_now: string;
  };
  profile_copy: {
    intro: string;
    preferred_language: string;
    sign_in_title: string;
    high_contrast: string;
    large_text: string;
    lock_screen_privacy: string;
    export_dpdp: string;
    delete_local: string;
    export_done: string;
    delete_done: string;
  };
  states: {
    loading: string;
    offline: string;
    error_generic: string;
    retry: string;
    skip_to_main: string;
    select_language: string;
  };
}

export const LOCALE_BUNDLES: Record<Locale, LocalizationBundle> = {
  en: enBundle,
  hi: hiBundle,
  or: orBundle,
};

export const LOCALE_NAMES: Record<Locale, string> = {
  en: enBundle.locale_name,
  hi: hiBundle.locale_name,
  or: orBundle.locale_name,
};

export const PAGE_COPY: Record<Locale, LocalizationBundle["page_copy"]> = {
  en: enBundle.page_copy,
  hi: hiBundle.page_copy,
  or: orBundle.page_copy,
};

export function getBundle(locale: Locale): LocalizationBundle {
  return LOCALE_BUNDLES[locale] ?? LOCALE_BUNDLES.en;
}
`;
}

export function buildExpectedOutputs(bundles) {
  const outputs = new Map();
  for (const locale of PILOT_LOCALES) {
    const relPath = `apps/android/app/src/main/res/${ANDROID_LOCALE_DIR[locale]}/strings.xml`;
    outputs.set(relPath, renderAndroidStringsXml(bundles[locale]));
  }
  outputs.set("apps/web/src/lib/i18n.ts", renderWebI18nTs());
  return outputs;
}

function main() {
  const checkOnly = process.argv.includes("--check");
  const bundles = loadAndValidateBundles();
  const outputs = buildExpectedOutputs(bundles);

  if (checkOnly) {
    const drifted = [];
    for (const [relPath, expected] of outputs.entries()) {
      const fullPath = path.join(ROOT, relPath);
      if (!fs.existsSync(fullPath)) {
        drifted.push(`${relPath} (missing)`);
        continue;
      }
      const actual = fs.readFileSync(fullPath, "utf8").replace(/\r\n/g, "\n");
      if (actual !== expected) {
        drifted.push(`${relPath} (drifted)`);
      }
    }
    if (drifted.length > 0) {
      console.error(`i18n drift detected in:\n  - ${drifted.join("\n  - ")}`);
      console.error("Run: node tools/i18n/generate.mjs");
      process.exit(1);
    }
    console.log(`i18n check passed: ${PILOT_LOCALES.join(", ")} parity OK, 0 drifted files.`);
    return;
  }

  for (const [relPath, content] of outputs.entries()) {
    const fullPath = path.join(ROOT, relPath);
    fs.mkdirSync(path.dirname(fullPath), { recursive: true });
    fs.writeFileSync(fullPath, content, "utf8");
    console.log(`Generated ${relPath}`);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}
