// GENERATED FILE — DO NOT EDIT DIRECTLY. Run: node tools/i18n/generate.mjs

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
