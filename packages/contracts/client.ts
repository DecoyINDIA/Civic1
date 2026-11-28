/**
 * Canonical TypeScript API v1 client aligned with packages/contracts/openapi.yaml.
 * Never fabricates official government acknowledgements or bypasses citizen confirmation.
 */
export type Visibility = "public" | "private";
export type CapabilityLevel = "A" | "B" | "C" | "D" | "E";

export interface ClassificationResult {
  category_id: string;
  subcategory_id: string;
  classification_confidence: number;
  default_visibility: Visibility;
  emergency: {
    is_emergency: boolean;
    emergency_type: string | null;
    recommended_helplines: string | null;
    disclaimer: string | null;
  };
  sensitive_info_indicators: string[];
  public_redacted_preview: string;
  needs_clarification: boolean;
  suggested_description: string;
}

export interface AuthorityRecord {
  id: string;
  official_name: string;
  government_level: string;
  submission_capability_level: CapabilityLevel;
  official_website: string;
  official_grievance_portal: string;
  verification_source: string;
  last_verified_at: string;
}

export interface JurisdictionResolution {
  primary_authority: AuthorityRecord;
  candidate_authorities: AuthorityRecord[];
  jurisdiction_confidence: number;
  in_pilot_coverage: boolean;
  uncertainty_disclosure: string;
  requires_clarification: boolean;
}

export class Civic1ApiClient {
  constructor(private readonly baseUrl: string, private token?: string) {}

  setToken(token: string) {
    this.token = token;
  }

  private async request<T>(path: string, init: RequestInit = {}): Promise<T> {
    const headers: Record<string, string> = {
      "Content-Type": "application/json",
      ...(init.headers as Record<string, string> | undefined),
    };
    if (this.token) headers["Authorization"] = `Bearer ${this.token}`;
    const res = await fetch(`${this.baseUrl}${path}`, { ...init, headers });
    if (!res.ok) {
      const err = await res.json().catch(() => ({ error: res.statusText }));
      throw new Error(err.message || err.error || `HTTP ${res.status}`);
    }
    return res.json() as Promise<T>;
  }

  health() { return this.request<{ status: string; pilot_geography: string }>("/v1/health"); }
  classify(description: string, language = "en") {
    return this.request<ClassificationResult>("/v1/classify", {
      method: "POST",
      body: JSON.stringify({ description, language }),
    });
  }
  resolveJurisdiction(payload: { latitude: number; longitude: number; category_id: string; subcategory_id: string; description: string; address_hint?: string }) {
    return this.request<JurisdictionResolution>("/v1/jurisdictions/resolve", {
      method: "POST",
      body: JSON.stringify(payload),
    });
  }
  listPublicIssues(categoryId?: string) {
    const q = categoryId ? `?category_id=${encodeURIComponent(categoryId)}` : "";
    return this.request<{ issues: Array<Record<string, unknown>> }>(`/v1/public/issues${q}`);
  }
  confirmSubmit(grievanceId: string, idempotencyKey: string) {
    return this.request<Record<string, unknown>>(`/v1/grievances/${grievanceId}/confirm-submit`, {
      method: "POST",
      headers: { "Idempotency-Key": idempotencyKey },
      body: JSON.stringify({}),
    });
  }
}
