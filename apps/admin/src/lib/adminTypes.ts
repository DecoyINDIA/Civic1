import type { AuthorityRecord } from "@civic1/contracts/generated/client";

export const ADMIN_ROLES = ["moderator", "registry_admin", "super_admin"] as const;

export type AdminRole = (typeof ADMIN_ROLES)[number];

export function isAdminRole(role?: string | null): role is AdminRole {
  return Boolean(role && (ADMIN_ROLES as readonly string[]).includes(role));
}

export type ModerationDecision = "open" | "approved" | "rejected" | "flagged";

export interface ModerationDecisionEntry {
  caseId: string;
  targetType: string;
  targetId: string;
  decision: ModerationDecision;
  note: string;
  actorRole: string;
  decidedAt: string;
}

export const PILOT_AUTHORITIES: AuthorityRecord[] = [
  {
    id: "IN-OD-BBSR-BMC",
    official_name: "Bhubaneswar Municipal Corporation (BMC)",
    government_level: "municipal",
    submission_capability_level: "B",
    official_website: "https://bmc.gov.in",
    official_grievance_portal: "https://sujog.odisha.gov.in",
    verification_source: "Official BMC Portal & Registry",
    last_verified_at: "2026-03-01",
  },
  {
    id: "IN-OD-BBSR-WATCO",
    official_name: "Water Corporation of Odisha (WATCO)",
    government_level: "state_utility",
    submission_capability_level: "C",
    official_website: "https://watcoodisha.co.in",
    official_grievance_portal: "https://watcoodisha.co.in",
    verification_source: "Official WATCO Helpline 1929",
    last_verified_at: "2026-03-01",
  },
  {
    id: "IN-OD-CENT-TPCODL",
    official_name: "TP Central Odisha Distribution Ltd (TPCODL)",
    government_level: "utility",
    submission_capability_level: "B",
    official_website: "https://tpcentralodisha.com",
    official_grievance_portal: "https://tpcentralodisha.com",
    verification_source: "TPCODL Customer Care / 1912",
    last_verified_at: "2026-03-01",
  },
  {
    id: "IN-NAT-NHAI",
    official_name: "National Highways Authority of India (NHAI)",
    government_level: "national",
    submission_capability_level: "C",
    official_website: "https://nhai.gov.in",
    official_grievance_portal: "https://nhai.gov.in (Rajmargyatra / 1033)",
    verification_source: "NHAI Official Portal",
    last_verified_at: "2026-03-01",
  },
  {
    id: "IN-OD-JANASUNANI",
    official_name: "Odisha Jana Sunani",
    government_level: "state",
    submission_capability_level: "C",
    official_website: "https://janasunani.odisha.gov.in",
    official_grievance_portal: "https://janasunani.odisha.gov.in",
    verification_source: "Govt of Odisha Official Portal",
    last_verified_at: "2026-03-01",
  },
];
