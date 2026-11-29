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
