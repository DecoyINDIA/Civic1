package `in`.xolver.civic1.ui.viewmodel

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import dagger.hilt.android.lifecycle.HiltViewModel
import `in`.xolver.civic1.data.location.LocationProvider
import `in`.xolver.civic1.data.repository.GrievanceRepository
import `in`.xolver.civic1.ui.screens.ReportDraftState
import javax.inject.Inject

/**
 * Manages the 30-60s citizen reporting state machine on Android.
 * Enforces explicit citizen confirmation before submission and preserves draft state on configuration/offline changes.
 */
@HiltViewModel
class ReportViewModel @Inject constructor(
    private val repository: GrievanceRepository,
    private val locationProvider: LocationProvider,
) : ViewModel() {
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

    fun updateLocation(
        latitude: Double?,
        longitude: Double?,
        addressHint: String,
        sourceLabel: String = state.locationSource,
    ) {
        state = state.copy(
            latitude = latitude,
            longitude = longitude,
            addressHint = addressHint,
            locationSource = sourceLabel,
        )
    }

    suspend fun refreshCurrentLocation(): Boolean {
        val coords = locationProvider.getCurrentCoordinates()
        return if (coords != null) {
            state = state.copy(
                latitude = coords.latitude,
                longitude = coords.longitude,
                locationSource = coords.sourceLabel,
            )
            true
        } else {
            state = state.copy(
                locationSource = "Bhubaneswar Pilot Fallback (GPS unavailable)",
            )
            false
        }
    }

    fun updateEvidencePhoto(path: String?) {
        state = state.copy(evidencePhotoPath = path)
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
        val lat = state.latitude ?: 20.2961
        val lon = state.longitude ?: 85.8245
        val preview = repository.classifyAndResolve(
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
        if (state.title.isBlank() || state.description.isBlank()) {
            state = state.copy(lastSubmissionMessage = "Please enter a title and description.")
            return null
        }
        state = state.copy(isSubmitting = true, lastSubmissionMessage = null)
        val saved = repository.saveOfflineDraft(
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
