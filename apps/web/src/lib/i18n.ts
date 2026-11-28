import enBundle from "@civic1/localization/en.json";
import hiBundle from "@civic1/localization/hi.json";
import orBundle from "@civic1/localization/or.json";

export type Locale = "en" | "hi" | "or";

export interface LocalizationBundle {
  locale: string;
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
}

export const LOCALE_BUNDLES: Record<Locale, LocalizationBundle> = {
  en: enBundle,
  hi: hiBundle,
  or: orBundle,
};

export const LOCALE_NAMES: Record<Locale, string> = {
  en: "English",
  hi: "हिन्दी",
  or: "ଓଡ଼ିଆ",
};

export const PAGE_COPY: Record<
  Locale,
  {
    homeTitle: string;
    homeSubtitle: string;
    exploreTitle: string;
    reportTitle: string;
    myReportsTitle: string;
    profileTitle: string;
  }
> = {
  en: {
    homeTitle: "One citizen. One app. The right authority.",
    homeSubtitle:
      "Report public infrastructure issues in Bhubaneswar, Odisha in English, Hindi, or Odia in 30–60 seconds.",
    exploreTitle: "Explore Public Civic Issues (Bhubaneswar)",
    reportTitle: "Report an Issue (30–60s Guided Flow)",
    myReportsTitle: "My Reports & Offline Drafts",
    profileTitle: "Profile, Accessibility & DPDP Controls",
  },
  hi: {
    homeTitle: "एक नागरिक। एक ऐप। सही प्राधिकरण।",
    homeSubtitle:
      "भुवनेश्वर, ओडिशा में गड्ढे, कचरा, खराब स्ट्रीटलाइट, पानी के रिसाव या बिजली की समस्या 30–60 सेकंड में रिपोर्ट करें।",
    exploreTitle: "सार्वजनिक नागरिक समस्याएं खोजें (भुवनेश्वर)",
    reportTitle: "समस्या रिपोर्ट करें (30–60 सेकंड प्रक्रिया)",
    myReportsTitle: "मेरी रिपोर्ट और ऑफ़लाइन ड्राफ्ट",
    profileTitle: "प्रोफ़ाइल, सुगम्यता और DPDP नियंत्रण",
  },
  or: {
    homeTitle: "ଜଣେ ନାଗରିକ। ଗୋଟିଏ ଆପ୍। ସଠିକ୍ କର୍ତ୍ତୃପକ୍ଷ।",
    homeSubtitle:
      "ଭୁବନେଶ୍ୱର, ଓଡ଼ିଶାରେ ରାସ୍ତା ଗାତ, ଅଳିଆ, ଷ୍ଟ୍ରିଟ୍ ଲାଇଟ୍, ପାଣି ଲିକେଜ୍ କିମ୍ବା ବିଦ୍ୟୁତ୍ ସମସ୍ୟା 30–60 ସେକେଣ୍ଡରେ ଅଭିଯୋଗ କରନ୍ତୁ।",
    exploreTitle: "ସାର୍ବଜନୀନ ନାଗରିକ ସମସ୍ୟା ଦେଖନ୍ତୁ (ଭୁବନେଶ୍ୱର)",
    reportTitle: "ସମସ୍ୟା ଅଭିଯୋଗ କରନ୍ତୁ (30–60 ସେକେଣ୍ଡ ପ୍ରକ୍ରିୟା)",
    myReportsTitle: "ମୋ ଅଭିଯୋଗ ଏବଂ ଅଫଲାଇନ୍ ଡ୍ରାଫ୍ଟ",
    profileTitle: "ପ୍ରୋଫାଇଲ୍, ସୁଗମ୍ୟତା ଏବଂ DPDP ନିୟନ୍ତ୍ରଣ",
  },
};

export function getBundle(locale: Locale): LocalizationBundle {
  return LOCALE_BUNDLES[locale] ?? LOCALE_BUNDLES.en;
}
