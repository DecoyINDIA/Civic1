// AUTO-GENERATED from packages/contracts/openapi.yaml — DO NOT EDIT.
// Run `node packages/contracts/generate.mjs` to regenerate.
import type { AddCommentRequest, AddCommentResponse, AdminMetricsResponse, AuditLogsResponse, AuthoritiesResponse, CategoriesResponse, ClassificationResult, ClassifyRequest, ConfirmPublicIssueRequest, ConfirmPublicIssueResponse, ConfirmSubmitRequest, ConfirmSubmitResponse, CreateGrievanceRequest, EscalateRequest, EscalateResponse, EvidenceRecord, GrievanceListResponse, GrievanceRecord, HealthResponse, JurisdictionResolution, LogoutResponse, ModerationCasesResponse, NotificationsResponse, OfficialReferenceRequest, OfficialReferenceResponse, OtpRequest, OtpRequestResponse, OtpVerifyRequest, OtpVerifyResponse, ProfileDeleteResponse, ProfileExportResponse, ProfilePatchRequest, ProfileResponse, PublicIssuesResponse, PublicMapResponse, RefreshTokenRequest, RefreshTokenResponse, ResolveJurisdictionRequest, UploadEvidenceRequest, VerifyResolutionRequest, VerifyResolutionResponse } from "./types";

export * from "./types";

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

  health(): Promise<HealthResponse> {
    return this.request<HealthResponse>(`/v1/health`, { method: "GET" });
  }

  requestOtp(body: OtpRequest): Promise<OtpRequestResponse> {
    return this.request<OtpRequestResponse>(`/v1/auth/otp/request`, { method: "POST", body: JSON.stringify(body) });
  }

  verifyOtp(body: OtpVerifyRequest): Promise<OtpVerifyResponse> {
    return this.request<OtpVerifyResponse>(`/v1/auth/otp/verify`, { method: "POST", body: JSON.stringify(body) });
  }

  refreshToken(body: RefreshTokenRequest): Promise<RefreshTokenResponse> {
    return this.request<RefreshTokenResponse>(`/v1/auth/refresh`, { method: "POST", body: JSON.stringify(body) });
  }

  logout(): Promise<LogoutResponse> {
    return this.request<LogoutResponse>(`/v1/auth/logout`, { method: "POST" });
  }

  getProfile(): Promise<ProfileResponse> {
    return this.request<ProfileResponse>(`/v1/profile`, { method: "GET" });
  }

  patchProfile(body: ProfilePatchRequest): Promise<ProfileResponse> {
    return this.request<ProfileResponse>(`/v1/profile`, { method: "PATCH", body: JSON.stringify(body) });
  }

  exportProfile(): Promise<ProfileExportResponse> {
    return this.request<ProfileExportResponse>(`/v1/profile/export`, { method: "POST" });
  }

  deleteProfile(): Promise<ProfileDeleteResponse> {
    return this.request<ProfileDeleteResponse>(`/v1/profile/delete`, { method: "POST" });
  }

  listCategories(): Promise<CategoriesResponse> {
    return this.request<CategoriesResponse>(`/v1/categories`, { method: "GET" });
  }

  listAuthorities(): Promise<AuthoritiesResponse> {
    return this.request<AuthoritiesResponse>(`/v1/authorities`, { method: "GET" });
  }

  classify(body: ClassifyRequest): Promise<ClassificationResult> {
    return this.request<ClassificationResult>(`/v1/classify`, { method: "POST", body: JSON.stringify(body) });
  }

  resolveJurisdiction(body: ResolveJurisdictionRequest): Promise<JurisdictionResolution> {
    return this.request<JurisdictionResolution>(`/v1/jurisdictions/resolve`, { method: "POST", body: JSON.stringify(body) });
  }

  createGrievance(body: CreateGrievanceRequest, headers?: { "Idempotency-Key"?: string }): Promise<GrievanceRecord> {
    return this.request<GrievanceRecord>(`/v1/grievances`, { method: "POST", headers: headers as Record<string, string>, body: JSON.stringify(body) });
  }

  listMyGrievances(): Promise<GrievanceListResponse> {
    return this.request<GrievanceListResponse>(`/v1/grievances`, { method: "GET" });
  }

  getGrievance(id: string): Promise<GrievanceRecord> {
    return this.request<GrievanceRecord>(`/v1/grievances/${encodeURIComponent(id)}`, { method: "GET" });
  }

  confirmSubmit(id: string, headers: { "Idempotency-Key": string }, body?: ConfirmSubmitRequest): Promise<ConfirmSubmitResponse> {
    return this.request<ConfirmSubmitResponse>(`/v1/grievances/${encodeURIComponent(id)}/confirm-submit`, { method: "POST", headers: headers as Record<string, string>, body: JSON.stringify(body ?? {}) });
  }

  recordOfficialReference(id: string, body: OfficialReferenceRequest): Promise<OfficialReferenceResponse> {
    return this.request<OfficialReferenceResponse>(`/v1/grievances/${encodeURIComponent(id)}/official-reference`, { method: "POST", body: JSON.stringify(body) });
  }

  escalateGrievance(id: string, body?: EscalateRequest): Promise<EscalateResponse> {
    return this.request<EscalateResponse>(`/v1/grievances/${encodeURIComponent(id)}/escalate`, { method: "POST", body: JSON.stringify(body ?? {}) });
  }

  verifyResolution(id: string, body: VerifyResolutionRequest): Promise<VerifyResolutionResponse> {
    return this.request<VerifyResolutionResponse>(`/v1/grievances/${encodeURIComponent(id)}/verify-resolution`, { method: "POST", body: JSON.stringify(body) });
  }

  uploadEvidence(id: string, body: UploadEvidenceRequest): Promise<EvidenceRecord> {
    return this.request<EvidenceRecord>(`/v1/grievances/${encodeURIComponent(id)}/evidence`, { method: "POST", body: JSON.stringify(body) });
  }

  fetchEvidence(id: string): Promise<Record<string, unknown>> {
    return this.request<Record<string, unknown>>(`/v1/evidence/${encodeURIComponent(id)}`, { method: "GET" });
  }

  listNotifications(): Promise<NotificationsResponse> {
    return this.request<NotificationsResponse>(`/v1/notifications`, { method: "GET" });
  }

  listPublicIssues(query?: { category_id?: string }): Promise<PublicIssuesResponse> {
    const qs = new URLSearchParams();
    if (query?.category_id !== undefined) qs.set("category_id", String(query.category_id));
    const qStr = qs.toString();
    return this.request<PublicIssuesResponse>(`${`/v1/public/issues`}${qStr ? `?${qStr}` : ""}`, { method: "GET" });
  }

  getPublicMap(query?: { min_lat?: number; max_lat?: number; min_lon?: number; max_lon?: number }): Promise<PublicMapResponse> {
    const qs = new URLSearchParams();
    if (query?.min_lat !== undefined) qs.set("min_lat", String(query.min_lat));
    if (query?.max_lat !== undefined) qs.set("max_lat", String(query.max_lat));
    if (query?.min_lon !== undefined) qs.set("min_lon", String(query.min_lon));
    if (query?.max_lon !== undefined) qs.set("max_lon", String(query.max_lon));
    const qStr = qs.toString();
    return this.request<PublicMapResponse>(`${`/v1/public/map`}${qStr ? `?${qStr}` : ""}`, { method: "GET" });
  }

  confirmPublicIssue(id: string, body?: ConfirmPublicIssueRequest): Promise<ConfirmPublicIssueResponse> {
    return this.request<ConfirmPublicIssueResponse>(`/v1/public/issues/${encodeURIComponent(id)}/confirm`, { method: "POST", body: JSON.stringify(body ?? {}) });
  }

  addPublicComment(id: string, body: AddCommentRequest): Promise<AddCommentResponse> {
    return this.request<AddCommentResponse>(`/v1/public/issues/${encodeURIComponent(id)}/comments`, { method: "POST", body: JSON.stringify(body) });
  }

  getModerationCases(): Promise<ModerationCasesResponse> {
    return this.request<ModerationCasesResponse>(`/v1/moderation/cases`, { method: "GET" });
  }

  getAdminAuditLogs(): Promise<AuditLogsResponse> {
    return this.request<AuditLogsResponse>(`/v1/admin/audit-logs`, { method: "GET" });
  }

  getAdminMetrics(): Promise<AdminMetricsResponse> {
    return this.request<AdminMetricsResponse>(`/v1/admin/metrics`, { method: "GET" });
  }
}
