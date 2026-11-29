// AUTO-GENERATED from packages/contracts/openapi.yaml — DO NOT EDIT.
// Run `node packages/contracts/generate.mjs` to regenerate.
package `in`.xolver.civic1.data.remote

import com.google.gson.annotations.SerializedName

enum class Visibility(val wireValue: String) {
    @SerializedName("public")
    PUBLIC("public"),
    @SerializedName("private")
    PRIVATE("private");
}

enum class CapabilityLevel(val wireValue: String) {
    @SerializedName("A")
    A("A"),
    @SerializedName("B")
    B("B"),
    @SerializedName("C")
    C("C"),
    @SerializedName("D")
    D("D"),
    @SerializedName("E")
    E("E");
}

enum class GrievanceStatus(val wireValue: String) {
    @SerializedName("draft")
    DRAFT("draft"),
    @SerializedName("awaiting_clarification")
    AWAITING_CLARIFICATION("awaiting_clarification"),
    @SerializedName("ready_for_submission")
    READY_FOR_SUBMISSION("ready_for_submission"),
    @SerializedName("awaiting_citizen_confirmation")
    AWAITING_CITIZEN_CONFIRMATION("awaiting_citizen_confirmation"),
    @SerializedName("queued")
    QUEUED("queued"),
    @SerializedName("submission_attempted")
    SUBMISSION_ATTEMPTED("submission_attempted"),
    @SerializedName("submission_failed")
    SUBMISSION_FAILED("submission_failed"),
    @SerializedName("delivered_but_unacknowledged")
    DELIVERED_BUT_UNACKNOWLEDGED("delivered_but_unacknowledged"),
    @SerializedName("officially_acknowledged")
    OFFICIALLY_ACKNOWLEDGED("officially_acknowledged"),
    @SerializedName("under_review")
    UNDER_REVIEW("under_review"),
    @SerializedName("assigned")
    ASSIGNED("assigned"),
    @SerializedName("in_progress")
    IN_PROGRESS("in_progress"),
    @SerializedName("additional_information_requested")
    ADDITIONAL_INFORMATION_REQUESTED("additional_information_requested"),
    @SerializedName("resolution_reported")
    RESOLUTION_REPORTED("resolution_reported"),
    @SerializedName("citizen_verification_pending")
    CITIZEN_VERIFICATION_PENDING("citizen_verification_pending"),
    @SerializedName("resolved")
    RESOLVED("resolved"),
    @SerializedName("disputed")
    DISPUTED("disputed"),
    @SerializedName("rejected")
    REJECTED("rejected"),
    @SerializedName("escalation_requested")
    ESCALATION_REQUESTED("escalation_requested"),
    @SerializedName("escalated")
    ESCALATED("escalated"),
    @SerializedName("closed")
    CLOSED("closed");
}

data class HealthResponse(
    @SerializedName("status")
    val status: String,
    @SerializedName("service")
    val service: String,
    @SerializedName("pilot_geography")
    val pilotGeography: String,
    @SerializedName("government_affiliation")
    val governmentAffiliation: Boolean
)

data class OtpRequest(
    @SerializedName("identifier")
    val identifier: String,
    @SerializedName("channel")
    val channel: String? = null
)

data class OtpRequestResponse(
    @SerializedName("identifier")
    val identifier: String,
    @SerializedName("channel")
    val channel: String,
    @SerializedName("expires_in_seconds")
    val expiresInSeconds: Int,
    @SerializedName("dev_test_otp")
    val devTestOtp: String? = null
)

data class OtpVerifyRequest(
    @SerializedName("identifier")
    val identifier: String,
    @SerializedName("code")
    val code: String,
    @SerializedName("display_name")
    val displayName: String? = null,
    @SerializedName("language")
    val language: String? = null
)

data class UserRecord(
    @SerializedName("id")
    val id: String,
    @SerializedName("display_name")
    val displayName: String,
    @SerializedName("preferred_language")
    val preferredLanguage: String,
    @SerializedName("role")
    val role: String,
    @SerializedName("status")
    val status: String,
    @SerializedName("created_at")
    val createdAt: String
)

data class OtpVerifyResponse(
    @SerializedName("access_token")
    val accessToken: String,
    @SerializedName("refresh_token")
    val refreshToken: String? = null,
    @SerializedName("token_type")
    val tokenType: String,
    @SerializedName("expires_in_seconds")
    val expiresInSeconds: Int? = null,
    @SerializedName("user")
    val user: UserRecord
)

data class RefreshTokenRequest(
    @SerializedName("refresh_token")
    val refreshToken: String
)

data class RefreshTokenResponse(
    @SerializedName("access_token")
    val accessToken: String,
    @SerializedName("refresh_token")
    val refreshToken: String,
    @SerializedName("token_type")
    val tokenType: String,
    @SerializedName("expires_in_seconds")
    val expiresInSeconds: Int
)

data class LogoutResponse(
    @SerializedName("revoked")
    val revoked: Boolean
)

data class ProfileResponse(
    @SerializedName("profile")
    val profile: UserRecord
)

data class ProfilePatchRequest(
    @SerializedName("display_name")
    val displayName: String? = null,
    @SerializedName("preferred_language")
    val preferredLanguage: String? = null
)

data class ProfileExportResponse(
    @SerializedName("user")
    val user: UserRecord? = null,
    @SerializedName("grievances")
    val grievances: List<GrievanceRecord>,
    @SerializedName("exported_at")
    val exportedAt: String
)

data class ProfileDeleteResponse(
    @SerializedName("user_id")
    val userId: String,
    @SerializedName("status")
    val status: String,
    @SerializedName("pii_scrubbed")
    val piiScrubbed: Boolean
)

data class CategoryRecord(
    @SerializedName("id")
    val id: String,
    @SerializedName("name")
    val name: String
)

data class CategoriesResponse(
    @SerializedName("categories")
    val categories: List<CategoryRecord>
)

data class AuthorityRecord(
    @SerializedName("id")
    val id: String,
    @SerializedName("official_name")
    val officialName: String,
    @SerializedName("government_level")
    val governmentLevel: String,
    @SerializedName("submission_capability_level")
    val submissionCapabilityLevel: CapabilityLevel,
    @SerializedName("official_website")
    val officialWebsite: String,
    @SerializedName("official_grievance_portal")
    val officialGrievancePortal: String,
    @SerializedName("verification_source")
    val verificationSource: String,
    @SerializedName("last_verified_at")
    val lastVerifiedAt: String
)

data class AuthoritiesResponse(
    @SerializedName("authorities")
    val authorities: List<AuthorityRecord>
)

data class ClassifyRequest(
    @SerializedName("description")
    val description: String,
    @SerializedName("language")
    val language: String? = null
)

data class EmergencyInfo(
    @SerializedName("is_emergency")
    val isEmergency: Boolean,
    @SerializedName("emergency_type")
    val emergencyType: String? = null,
    @SerializedName("recommended_helplines")
    val recommendedHelplines: String? = null,
    @SerializedName("disclaimer")
    val disclaimer: String? = null
)

data class ClassificationResult(
    @SerializedName("category_id")
    val categoryId: String,
    @SerializedName("subcategory_id")
    val subcategoryId: String,
    @SerializedName("classification_confidence")
    val classificationConfidence: Double,
    @SerializedName("default_visibility")
    val defaultVisibility: Visibility,
    @SerializedName("emergency")
    val emergency: EmergencyInfo,
    @SerializedName("sensitive_info_indicators")
    val sensitiveInfoIndicators: List<String>,
    @SerializedName("public_redacted_preview")
    val publicRedactedPreview: String,
    @SerializedName("needs_clarification")
    val needsClarification: Boolean,
    @SerializedName("suggested_description")
    val suggestedDescription: String
)

data class ResolveJurisdictionRequest(
    @SerializedName("latitude")
    val latitude: Double,
    @SerializedName("longitude")
    val longitude: Double,
    @SerializedName("category_id")
    val categoryId: String,
    @SerializedName("subcategory_id")
    val subcategoryId: String,
    @SerializedName("description")
    val description: String,
    @SerializedName("address_hint")
    val addressHint: String? = null
)

data class JurisdictionResolution(
    @SerializedName("primary_authority")
    val primaryAuthority: AuthorityRecord,
    @SerializedName("candidate_authorities")
    val candidateAuthorities: List<AuthorityRecord>,
    @SerializedName("jurisdiction_confidence")
    val jurisdictionConfidence: Double,
    @SerializedName("in_pilot_coverage")
    val inPilotCoverage: Boolean,
    @SerializedName("uncertainty_disclosure")
    val uncertaintyDisclosure: String,
    @SerializedName("requires_clarification")
    val requiresClarification: Boolean
)

data class CreateGrievanceRequest(
    @SerializedName("title")
    val title: String,
    @SerializedName("description")
    val description: String,
    @SerializedName("latitude")
    val latitude: Double,
    @SerializedName("longitude")
    val longitude: Double,
    @SerializedName("visibility")
    val visibility: Visibility? = null,
    @SerializedName("address_hint")
    val addressHint: String? = null,
    @SerializedName("language")
    val language: String? = null
)

data class GrievanceRecord(
    @SerializedName("id")
    val id: String,
    @SerializedName("civic1_code")
    val civic1Code: String? = null,
    @SerializedName("reporter_user_id")
    val reporterUserId: String? = null,
    @SerializedName("title")
    val title: String,
    @SerializedName("public_redacted_description")
    val publicRedactedDescription: String? = null,
    @SerializedName("original_description")
    val originalDescription: String? = null,
    @SerializedName("category_id")
    val categoryId: String,
    @SerializedName("subcategory_id")
    val subcategoryId: String,
    @SerializedName("visibility")
    val visibility: Visibility,
    @SerializedName("status")
    val status: String? = null,
    @SerializedName("internal_status")
    val internalStatus: GrievanceStatus? = null,
    @SerializedName("official_status")
    val officialStatus: String? = null,
    @SerializedName("official_reference")
    val officialReference: String? = null,
    @SerializedName("official_reference_number")
    val officialReferenceNumber: String? = null,
    @SerializedName("assigned_authority_id")
    val assignedAuthorityId: String? = null,
    @SerializedName("latitude")
    val latitude: Double? = null,
    @SerializedName("longitude")
    val longitude: Double? = null,
    @SerializedName("public_latitude")
    val publicLatitude: Double? = null,
    @SerializedName("public_longitude")
    val publicLongitude: Double? = null,
    @SerializedName("emergency_detected")
    val emergencyDetected: Boolean? = null,
    @SerializedName("confirmation_count")
    val confirmationCount: Int? = null,
    @SerializedName("created_at")
    val createdAt: String? = null
)

data class GrievanceListResponse(
    @SerializedName("grievances")
    val grievances: List<GrievanceRecord>
)

data class ConfirmSubmitRequest(
    @SerializedName("idempotency_key")
    val idempotencyKey: String? = null
)

data class ConfirmSubmitResponse(
    @SerializedName("capability_level")
    val capabilityLevel: CapabilityLevel,
    @SerializedName("adapter_name")
    val adapterName: String,
    @SerializedName("submission_status")
    val submissionStatus: String,
    @SerializedName("official_reference")
    val officialReference: String? = null,
    @SerializedName("disclosure")
    val disclosure: String,
    @SerializedName("next_steps")
    val nextSteps: List<String>,
    @SerializedName("idempotency_key")
    val idempotencyKey: String
)

data class OfficialReferenceRequest(
    @SerializedName("official_reference")
    val officialReference: String
)

data class OfficialReferenceResponse(
    @SerializedName("grievance_id")
    val grievanceId: String,
    @SerializedName("internal_status")
    val internalStatus: String,
    @SerializedName("official_reference")
    val officialReference: String
)

data class EscalateRequest(
    @SerializedName("reason")
    val reason: String? = null
)

data class EscalateResponse(
    @SerializedName("grievance_id")
    val grievanceId: String,
    @SerializedName("internal_status")
    val internalStatus: String,
    @SerializedName("reason")
    val reason: String
)

data class VerifyResolutionRequest(
    @SerializedName("confirmed_resolved")
    val confirmedResolved: Boolean,
    @SerializedName("notes")
    val notes: String? = null
)

data class VerifyResolutionResponse(
    @SerializedName("grievance_id")
    val grievanceId: String,
    @SerializedName("internal_status")
    val internalStatus: String
)

data class UploadEvidenceRequest(
    @SerializedName("filename")
    val filename: String,
    @SerializedName("mime_type")
    val mimeType: String,
    @SerializedName("content_base64")
    val contentBase64: String
)

data class EvidenceRecord(
    @SerializedName("id")
    val id: String,
    @SerializedName("grievance_id")
    val grievanceId: String,
    @SerializedName("uploader_user_id")
    val uploaderUserId: String,
    @SerializedName("filename")
    val filename: String,
    @SerializedName("mime_type")
    val mimeType: String,
    @SerializedName("size_bytes")
    val sizeBytes: Int,
    @SerializedName("exif_stripped")
    val exifStripped: Boolean,
    @SerializedName("malware_scan_status")
    val malwareScanStatus: String,
    @SerializedName("created_at")
    val createdAt: String
)

data class NotificationRecord(
    @SerializedName("id")
    val id: String,
    @SerializedName("user_id")
    val userId: String,
    @SerializedName("event_type")
    val eventType: String,
    @SerializedName("lockscreen_safe_title")
    val lockscreenSafeTitle: String,
    @SerializedName("detail_body")
    val detailBody: String,
    @SerializedName("read_flag")
    val readFlag: Boolean,
    @SerializedName("created_at")
    val createdAt: String
)

data class NotificationsResponse(
    @SerializedName("notifications")
    val notifications: List<NotificationRecord>
)

data class PublicIssuesResponse(
    @SerializedName("issues")
    val issues: List<GrievanceRecord>
)

data class PublicMapMarker(
    @SerializedName("id")
    val id: String,
    @SerializedName("civic1_code")
    val civic1Code: String,
    @SerializedName("category_id")
    val categoryId: String,
    @SerializedName("latitude")
    val latitude: Double,
    @SerializedName("longitude")
    val longitude: Double
)

data class PublicMapCluster(
    @SerializedName("latitude")
    val latitude: Double,
    @SerializedName("longitude")
    val longitude: Double,
    @SerializedName("count")
    val count: Int,
    @SerializedName("issues")
    val issues: List<PublicMapMarker>
)

data class PublicMapResponse(
    @SerializedName("clusters")
    val clusters: List<PublicMapCluster>
)

data class ConfirmPublicIssueRequest(
    @SerializedName("confirmation_type")
    val confirmationType: String? = null
)

data class ConfirmPublicIssueResponse(
    @SerializedName("grievance_id")
    val grievanceId: String,
    @SerializedName("confirmation_type")
    val confirmationType: String,
    @SerializedName("confirmations_count")
    val confirmationsCount: Int
)

data class AddCommentRequest(
    @SerializedName("body")
    val body: String
)

data class AddCommentResponse(
    @SerializedName("comment_id")
    val commentId: String,
    @SerializedName("moderation_status")
    val moderationStatus: String
)

data class ModerationCaseRecord(
    @SerializedName("id")
    val id: String,
    @SerializedName("target_type")
    val targetType: String,
    @SerializedName("target_id")
    val targetId: String,
    @SerializedName("reason_code")
    val reasonCode: String,
    @SerializedName("status")
    val status: String,
    @SerializedName("created_at")
    val createdAt: String
)

data class ModerationCasesResponse(
    @SerializedName("cases")
    val cases: List<ModerationCaseRecord>
)

data class AuditEventRecord(
    @SerializedName("id")
    val id: String,
    @SerializedName("actor_user_id")
    val actorUserId: String? = null,
    @SerializedName("actor_id")
    val actorId: String? = null,
    @SerializedName("actor_role")
    val actorRole: String,
    @SerializedName("action")
    val action: String,
    @SerializedName("resource_type")
    val resourceType: String? = null,
    @SerializedName("target_type")
    val targetType: String? = null,
    @SerializedName("resource_id")
    val resourceId: String? = null,
    @SerializedName("target_id")
    val targetId: String? = null,
    @SerializedName("occurred_at")
    val occurredAt: String? = null,
    @SerializedName("created_at")
    val createdAt: String? = null
)

data class AuditLogsResponse(
    @SerializedName("audit_logs")
    val auditLogs: List<AuditEventRecord>? = null,
    @SerializedName("audit_events")
    val auditEvents: List<AuditEventRecord>
)

data class AdminMetricsResponse(
    @SerializedName("total_grievances")
    val totalGrievances: Int,
    @SerializedName("public_issues")
    val publicIssues: Int,
    @SerializedName("private_grievances")
    val privateGrievances: Int,
    @SerializedName("open_moderation_cases")
    val openModerationCases: Int
)
