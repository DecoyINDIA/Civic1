package `in`.xolver.civic1.ui.viewmodel

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import `in`.xolver.civic1.data.repository.GrievanceRepository
import `in`.xolver.civic1.ui.screens.ReportDraftState

/**
 * Manages the 30-60s citizen reporting state machine on Android.
 * Enforces explicit citizen confirmation before submission and preserves draft state on configuration/offline changes.
 */
class ReportViewModel(
    private val repository: GrievanceRepository? = null,
) {
    var state: ReportDraftState by mutableStateOf(ReportDraftState())
        private set

    fun updateDescription(title: String, description: String) {
        val lower = description.lowercase()
        val isEmergency = listOf(
            "live wire",
            "exposed wire",
            "sparking",
            "collapse",
            "ambulance",
            "fire",
            "flood",
        ).any { it in lower }
        val hasPii = Regex("""\b\d{10}\b|\b\d{12}\b""").containsMatchIn(description)
        state = state.copy(
            title = title,
            description = description,
            isEmergency = isEmergency,
            emergencyHelplines = if (isEmergency) "112 / 108 / 1912" else null,
            hasSensitiveInfoWarning = hasPii,
            lastSubmissionMessage = null,
        )
    }

    fun updateLocation(latitude: Double?, longitude: Double?, addressHint: String) {
        state = state.copy(
            latitude = latitude,
            longitude = longitude,
            addressHint = addressHint,
        )
    }

    fun updateVisibility(visibility: String) {
        state = state.copy(visibility = if (visibility == "private") "private" else "public")
    }

    fun applyCategoryPreset(categoryId: String, titlePrefix: String) {
        state = state.copy(
            suggestedCategory = categoryId,
            title = if (state.title.isBlank()) titlePrefix else state.title,
        )
    }

    suspend fun classifyAndRoute(language: String = "en") {
        val repo = repository ?: return
        val lat = state.latitude ?: 20.2961
        val lon = state.longitude ?: 85.8245
        val preview = repo.classifyAndResolve(
            description = state.description,
            language = language,
            latitude = lat,
            longitude = lon,
            addressHint = state.addressHint,
        )
        state = state.copy(
            suggestedCategory = preview.categoryId,
            suggestedSubcategory = preview.subcategoryId,
            suggestedAuthorityName = preview.authorityName,
            capabilityLevel = preview.capabilityLevel,
            uncertaintyDisclosure = preview.uncertaintyDisclosure,
            isEmergency = state.isEmergency || preview.isEmergency,
            emergencyHelplines = preview.emergencyHelplines ?: state.emergencyHelplines,
        )
    }

    fun canSubmit(): Boolean =
        state.title.isNotBlank() && state.description.isNotBlank() && state.citizenConfirmedSubmission

    fun setCitizenConfirmation(confirmed: Boolean) {
        state = state.copy(citizenConfirmedSubmission = confirmed)
    }

    suspend fun saveDraft(queueForUpload: Boolean): String? {
        val repo = repository ?: return null
        if (state.title.isBlank() || state.description.isBlank()) {
            state = state.copy(lastSubmissionMessage = "Please enter a title and description.")
            return null
        }
        state = state.copy(isSubmitting = true, lastSubmissionMessage = null)
        val saved = repo.saveOfflineDraft(
            title = state.title.trim(),
            description = state.description.trim(),
            categoryId = state.suggestedCategory ?: "roads_potholes",
            subcategoryId = state.suggestedSubcategory ?: "pothole",
            authorityName = state.suggestedAuthorityName,
            capabilityLevel = state.capabilityLevel ?: "C",
            latitude = state.latitude ?: 20.2961,
            longitude = state.longitude ?: 85.8245,
            visibility = state.visibility,
            queueForUpload = queueForUpload,
        )
        state = if (queueForUpload) {
            ReportDraftState(
                lastSubmissionMessage = "Queued for upload (Local ID: ${saved.localId.take(8)}). Check My Reports for sync status.",
            )
        } else {
            state.copy(
                isSubmitting = false,
                lastSubmissionMessage = "Saved offline draft (${saved.localId.take(8)}).",
            )
        }
        return saved.localId
    }
}
