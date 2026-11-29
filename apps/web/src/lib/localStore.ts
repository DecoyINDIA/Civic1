import type { Visibility } from "@civic1/contracts/generated/types";

export interface LocalReport {
  id: string;
  title: string;
  desc: string;
  authority: string;
  level: string;
  cat: string;
  zoneLabel: string;
  visibility: Visibility;
  status: string;
  official_ref: string | null;
  resolution_verified: boolean;
  confirmations: number;
  created_at: string;
}

export interface A11yPrefs {
  locale: "en" | "hi" | "or";
  highContrast: boolean;
  largeText: boolean;
  lockScreenPrivacy: boolean;
}

const REPORTS_KEY = "civic1_local_reports_v1";
const PREFS_KEY = "civic1_a11y_v1";

export const BHUBANESWAR_ZONES = [
  { value: "20.289,85.847,Saheed Nagar", label: "Saheed Nagar (BMC)", lat: 20.289, lng: 85.847 },
  {
    value: "20.2961,85.8245,NH-16 Jaydev Vihar Flyover",
    label: "NH-16 Jaydev Vihar Flyover (NHAI)",
    lat: 20.2961,
    lng: 85.8245,
  },
  {
    value: "20.275,85.8432,Janpath Arterial Road",
    label: "Janpath Arterial Road (Odisha PWD)",
    lat: 20.275,
    lng: 85.8432,
  },
  { value: "20.281,85.815,Unit-VIII", label: "Unit-VIII (BMC / WATCO)", lat: 20.281, lng: 85.815 },
  {
    value: "20.338,85.809,Sailashree Vihar",
    label: "Sailashree Vihar (BMC / TPCODL)",
    lat: 20.338,
    lng: 85.809,
  },
] as const;

export function classifyClient(desc: string, zoneStr: string) {
  const t = `${desc} ${zoneStr}`.toLowerCase();
  const emergency = /(live wire|exposed wire|sparking|collapse|ambulance|fire|electrocution)/.test(t);
  let authority = "Bhubaneswar Municipal Corporation (BMC)";
  let level = "Level B (Official Email: grievance@bmc.gov.in) / Level C (SUJOG PGR)";
  let cat = "municipal_services";

  if (/nh-16|nh16|flyover/.test(t)) {
    authority = "National Highways Authority of India (NHAI)";
    level = "Level C (Rajmargyatra Portal / 1033)";
    cat = "roads_transport_infra";
  } else if (/janpath|sachivalaya|pwd/.test(t)) {
    authority = "Works Department, Govt. of Odisha (PWD)";
    level = "Level C (Odisha Jana Sunani)";
    cat = "roads_transport_infra";
  } else if (/water|pipe|leak|watco/.test(t)) {
    authority = "Water Corporation of Odisha (WATCO)";
    level = "Level C (watcoodisha.co.in / 1929)";
    cat = "water_sanitation";
  } else if (/power|electric|wire|transformer|tpcodl/.test(t)) {
    authority = "TP Central Odisha Distribution Ltd (TPCODL)";
    level = "Level B (customercare@tpcentralodisha.com) / 1912";
    cat = "electricity";
  } else if (/pothole|road|footpath/.test(t)) {
    cat = "roads_transport_infra";
  }

  const redacted = desc
    .replace(/(?:\+91[-\s]?)?[6-9]\d{9}/g, "[REDACTED_PHONE]")
    .replace(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, "[REDACTED_EMAIL]");

  return { authority, level, cat, emergency, redacted };
}

export function loadLocalReports(): LocalReport[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(REPORTS_KEY);
    return raw ? (JSON.parse(raw) as LocalReport[]) : [];
  } catch {
    return [];
  }
}

export function saveLocalReports(reports: LocalReport[]): void {
  if (typeof window === "undefined") return;
  window.localStorage.setItem(REPORTS_KEY, JSON.stringify(reports));
  window.dispatchEvent(new Event("civic1-reports-changed"));
}

export function clearLocalReports(): void {
  if (typeof window === "undefined") return;
  window.localStorage.removeItem(REPORTS_KEY);
  window.dispatchEvent(new Event("civic1-reports-changed"));
}

export const DEFAULT_PREFS: A11yPrefs = {
  locale: "en",
  highContrast: false,
  largeText: false,
  lockScreenPrivacy: true,
};

export function loadPrefs(): A11yPrefs {
  if (typeof window === "undefined") return DEFAULT_PREFS;
  try {
    const raw = window.localStorage.getItem(PREFS_KEY);
    return raw ? { ...DEFAULT_PREFS, ...(JSON.parse(raw) as Partial<A11yPrefs>) } : DEFAULT_PREFS;
  } catch {
    return DEFAULT_PREFS;
  }
}

export function savePrefs(prefs: A11yPrefs): void {
  if (typeof window === "undefined") return;
  window.localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
  window.dispatchEvent(new Event("civic1-prefs-changed"));
}
