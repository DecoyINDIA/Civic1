package `in`.xolver.civic1.ui.screens

/**
 * UiState contract ensuring every Civic1 screen handles Loading, Empty, Error, Offline, and Success states.
 */
sealed interface Civic1UiState<out T> {
    data object Loading : Civic1UiState<Nothing>
    data object Empty : Civic1UiState<Nothing>
    data class OfflineCached<T>(val data: T, val pendingSyncCount: Int) : Civic1UiState<T>
    data class Success<T>(val data: T) : Civic1UiState<T>
    data class Error(val message: String, val recoverable: Boolean = true) : Civic1UiState<Nothing>
}

data class ReportDraftState(
    val title: String = "",
    val description: String = "",
    val latitude: Double? = 20.2961,
    val longitude: Double? = 85.8245,
    val locationSource: String = "Bhubaneswar Pilot Center",
    val addressHint: String = "",
    val evidencePhotoPath: String? = null,
    val visibility: String = "public",
    val suggestedCategory: String? = null,
    val suggestedSubcategory: String? = null,
    val suggestedAuthorityName: String? = null,
    val capabilityLevel: String? = null,
    val uncertaintyDisclosure: String? = null,
    val isEmergency: Boolean = false,
    val emergencyHelplines: String? = null,
    val hasSensitiveInfoWarning: Boolean = false,
    val citizenConfirmedSubmission: Boolean = false,
    val isSubmitting: Boolean = false,
    val lastSubmissionMessage: String? = null,
)

data class PublicIssueItem(
    val id: String,
    val civic1Code: String,
    val title: String,
    val categoryId: String,
    val redactedSummary: String,
    val approximateArea: String,
    val status: String,
    val confirmationCount: Int,
)
