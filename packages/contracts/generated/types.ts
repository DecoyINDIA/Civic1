// AUTO-GENERATED from packages/contracts/openapi.yaml — DO NOT EDIT.
// Run `node packages/contracts/generate.mjs` to regenerate.

export type Visibility = "public" | "private";

export type CapabilityLevel = "A" | "B" | "C" | "D" | "E";

export type GrievanceStatus = "draft" | "awaiting_clarification" | "ready_for_submission" | "awaiting_citizen_confirmation" | "queued" | "submission_attempted" | "submission_failed" | "delivered_but_unacknowledged" | "officially_acknowledged" | "under_review" | "assigned" | "in_progress" | "additional_information_requested" | "resolution_reported" | "citizen_verification_pending" | "resolved" | "disputed" | "rejected" | "escalation_requested" | "escalated" | "closed";

export interface HealthResponse {
  status: string;
  service: string;
  pilot_geography: string;
  government_affiliation: boolean;
}

export interface OtpRequest {
  identifier: string;
  channel?: string;
}

export interface OtpRequestResponse {
  identifier: string;
  channel: string;
  expires_in_seconds: number;
  dev_test_otp?: string | null;
}

export interface OtpVerifyRequest {
  identifier: string;
  code: string;
  display_name?: string | null;
  language?: string | null;
}

export interface UserRecord {
  id: string;
  display_name: string;
  preferred_language: string;
  role: string;
  status: string;
  created_at: string;
}

export interface OtpVerifyResponse {
  access_token: string;
  refresh_token?: string;
  token_type: string;
  expires_in_seconds?: number;
  user: UserRecord;
}

export interface RefreshTokenRequest {
  refresh_token: string;
}

export interface RefreshTokenResponse {
  access_token: string;
  refresh_token: string;
  token_type: string;
  expires_in_seconds: number;
}

export interface LogoutResponse {
  revoked: boolean;
}

export interface ProfileResponse {
  profile: UserRecord;
}

export interface ProfilePatchRequest {
  display_name?: string | null;
  preferred_language?: string | null;
}

export interface ProfileExportResponse {
  user?: UserRecord;
  grievances: GrievanceRecord[];
  exported_at: string;
}

export interface ProfileDeleteResponse {
  user_id: string;
  status: string;
  pii_scrubbed: boolean;
}

export interface CategoryRecord {
  id: string;
  name: string;
}

export interface CategoriesResponse {
  categories: CategoryRecord[];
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

export interface AuthoritiesResponse {
  authorities: AuthorityRecord[];
}

export interface ClassifyRequest {
  description: string;
  language?: string | null;
}

export interface EmergencyInfo {
  is_emergency: boolean;
  emergency_type?: string | null;
  recommended_helplines?: string | null;
  disclaimer?: string | null;
}

export interface ClassificationResult {
  category_id: string;
  subcategory_id: string;
  classification_confidence: number;
  default_visibility: Visibility;
  emergency: EmergencyInfo;
  sensitive_info_indicators: string[];
  public_redacted_preview: string;
  needs_clarification: boolean;
  suggested_description: string;
}

export interface ResolveJurisdictionRequest {
  latitude: number;
  longitude: number;
  category_id: string;
  subcategory_id: string;
  description: string;
  address_hint?: string | null;
}

export interface JurisdictionResolution {
  primary_authority: AuthorityRecord;
  candidate_authorities: AuthorityRecord[];
  jurisdiction_confidence: number;
  in_pilot_coverage: boolean;
  uncertainty_disclosure: string;
  requires_clarification: boolean;
}

export interface CreateGrievanceRequest {
  title: string;
  description: string;
  latitude: number;
  longitude: number;
  visibility?: Visibility;
  address_hint?: string | null;
  language?: string | null;
}

export interface GrievanceRecord {
  id: string;
  civic1_code?: string | null;
  reporter_user_id?: string | null;
  title: string;
  public_redacted_description?: string | null;
  original_description?: string | null;
  category_id: string;
  subcategory_id: string;
  visibility: Visibility;
  status?: string | null;
  internal_status?: GrievanceStatus;
  official_status?: string | null;
  official_reference?: string | null;
  official_reference_number?: string | null;
  assigned_authority_id?: string | null;
  latitude?: number | null;
  longitude?: number | null;
  public_latitude?: number | null;
  public_longitude?: number | null;
  emergency_detected?: boolean | null;
  confirmation_count?: number | null;
  created_at?: string | null;
}

export interface GrievanceListResponse {
  grievances: GrievanceRecord[];
}

export interface ConfirmSubmitRequest {
  idempotency_key?: string | null;
}

export interface ConfirmSubmitResponse {
  capability_level: CapabilityLevel;
  adapter_name: string;
  submission_status: string;
  official_reference?: string | null;
  disclosure: string;
  next_steps: string[];
  idempotency_key: string;
}

export interface OfficialReferenceRequest {
  official_reference: string;
}

export interface OfficialReferenceResponse {
  grievance_id: string;
  internal_status: string;
  official_reference: string;
}

export interface EscalateRequest {
  reason?: string | null;
}

export interface EscalateResponse {
  grievance_id: string;
  internal_status: string;
  reason: string;
}

export interface VerifyResolutionRequest {
  confirmed_resolved: boolean;
  notes?: string | null;
}

export interface VerifyResolutionResponse {
  grievance_id: string;
  internal_status: string;
}

export interface UploadEvidenceRequest {
  filename: string;
  mime_type: string;
  content_base64: string;
}

export interface EvidenceRecord {
  id: string;
  grievance_id: string;
  uploader_user_id: string;
  filename: string;
  mime_type: string;
  size_bytes: number;
  exif_stripped: boolean;
  malware_scan_status: string;
  created_at: string;
}

export interface NotificationRecord {
  id: string;
  user_id: string;
  event_type: string;
  lockscreen_safe_title: string;
  detail_body: string;
  read_flag: boolean;
  created_at: string;
}

export interface NotificationsResponse {
  notifications: NotificationRecord[];
}

export interface PublicIssuesResponse {
  issues: GrievanceRecord[];
}

export interface PublicMapMarker {
  id: string;
  civic1_code: string;
  category_id: string;
  latitude: number;
  longitude: number;
}

export interface PublicMapCluster {
  latitude: number;
  longitude: number;
  count: number;
  issues: PublicMapMarker[];
}

export interface PublicMapResponse {
  clusters: PublicMapCluster[];
}

export interface ConfirmPublicIssueRequest {
  confirmation_type?: string | null;
}

export interface ConfirmPublicIssueResponse {
  grievance_id: string;
  confirmation_type: string;
  confirmations_count: number;
}

export interface AddCommentRequest {
  body: string;
}

export interface AddCommentResponse {
  comment_id: string;
  moderation_status: string;
}

export interface ModerationCaseRecord {
  id: string;
  target_type: string;
  target_id: string;
  reason_code: string;
  status: string;
  created_at: string;
}

export interface ModerationCasesResponse {
  cases: ModerationCaseRecord[];
}

export interface AuditEventRecord {
  id: string;
  actor_user_id?: string | null;
  actor_id?: string | null;
  actor_role: string;
  action: string;
  resource_type?: string | null;
  target_type?: string | null;
  resource_id?: string | null;
  target_id?: string | null;
  occurred_at?: string | null;
  created_at?: string | null;
}

export interface AuditLogsResponse {
  audit_logs?: AuditEventRecord[];
  audit_events: AuditEventRecord[];
}

export interface AdminMetricsResponse {
  total_grievances: number;
  public_issues: number;
  private_grievances: number;
  open_moderation_cases: number;
}

export interface ApiPaths {
  "/health": {
    get: {
      operationId: "health";
      request: never;
      response: HealthResponse;
    };
  };
  "/auth/otp/request": {
    post: {
      operationId: "requestOtp";
      request: OtpRequest;
      response: OtpRequestResponse;
    };
  };
  "/auth/otp/verify": {
    post: {
      operationId: "verifyOtp";
      request: OtpVerifyRequest;
      response: OtpVerifyResponse;
    };
  };
  "/auth/refresh": {
    post: {
      operationId: "refreshToken";
      request: RefreshTokenRequest;
      response: RefreshTokenResponse;
    };
  };
  "/auth/logout": {
    post: {
      operationId: "logout";
      request: never;
      response: LogoutResponse;
    };
  };
  "/profile": {
    get: {
      operationId: "getProfile";
      request: never;
      response: ProfileResponse;
    };
    patch: {
      operationId: "patchProfile";
      request: ProfilePatchRequest;
      response: ProfileResponse;
    };
  };
  "/profile/export": {
    post: {
      operationId: "exportProfile";
      request: never;
      response: ProfileExportResponse;
    };
  };
  "/profile/delete": {
    post: {
      operationId: "deleteProfile";
      request: never;
      response: ProfileDeleteResponse;
    };
  };
  "/categories": {
    get: {
      operationId: "listCategories";
      request: never;
      response: CategoriesResponse;
    };
  };
  "/authorities": {
    get: {
      operationId: "listAuthorities";
      request: never;
      response: AuthoritiesResponse;
    };
  };
  "/classify": {
    post: {
      operationId: "classify";
      request: ClassifyRequest;
      response: ClassificationResult;
    };
  };
  "/jurisdictions/resolve": {
    post: {
      operationId: "resolveJurisdiction";
      request: ResolveJurisdictionRequest;
      response: JurisdictionResolution;
    };
  };
  "/grievances": {
    post: {
      operationId: "createGrievance";
      request: CreateGrievanceRequest;
      response: GrievanceRecord;
    };
    get: {
      operationId: "listMyGrievances";
      request: never;
      response: GrievanceListResponse;
    };
  };
  "/grievances/{id}": {
    get: {
      operationId: "getGrievance";
      request: never;
      response: GrievanceRecord;
    };
  };
  "/grievances/{id}/confirm-submit": {
    post: {
      operationId: "confirmSubmit";
      request: ConfirmSubmitRequest;
      response: ConfirmSubmitResponse;
    };
  };
  "/grievances/{id}/official-reference": {
    post: {
      operationId: "recordOfficialReference";
      request: OfficialReferenceRequest;
      response: OfficialReferenceResponse;
    };
  };
  "/grievances/{id}/escalate": {
    post: {
      operationId: "escalateGrievance";
      request: EscalateRequest;
      response: EscalateResponse;
    };
  };
  "/grievances/{id}/verify-resolution": {
    post: {
      operationId: "verifyResolution";
      request: VerifyResolutionRequest;
      response: VerifyResolutionResponse;
    };
  };
  "/grievances/{id}/evidence": {
    post: {
      operationId: "uploadEvidence";
      request: UploadEvidenceRequest;
      response: EvidenceRecord;
    };
  };
  "/evidence/{id}": {
    get: {
      operationId: "fetchEvidence";
      request: never;
      response: Record<string, unknown>;
    };
  };
  "/notifications": {
    get: {
      operationId: "listNotifications";
      request: never;
      response: NotificationsResponse;
    };
  };
  "/public/issues": {
    get: {
      operationId: "listPublicIssues";
      request: never;
      response: PublicIssuesResponse;
    };
  };
  "/public/map": {
    get: {
      operationId: "getPublicMap";
      request: never;
      response: PublicMapResponse;
    };
  };
  "/public/issues/{id}/confirm": {
    post: {
      operationId: "confirmPublicIssue";
      request: ConfirmPublicIssueRequest;
      response: ConfirmPublicIssueResponse;
    };
  };
  "/public/issues/{id}/comments": {
    post: {
      operationId: "addPublicComment";
      request: AddCommentRequest;
      response: AddCommentResponse;
    };
  };
  "/moderation/cases": {
    get: {
      operationId: "getModerationCases";
      request: never;
      response: ModerationCasesResponse;
    };
  };
  "/admin/audit-logs": {
    get: {
      operationId: "getAdminAuditLogs";
      request: never;
      response: AuditLogsResponse;
    };
  };
  "/admin/metrics": {
    get: {
      operationId: "getAdminMetrics";
      request: never;
      response: AdminMetricsResponse;
    };
  };
}
