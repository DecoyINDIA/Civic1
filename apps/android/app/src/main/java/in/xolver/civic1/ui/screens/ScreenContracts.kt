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
    val latitude: Double? = null,
    val longitude: Double? = null,
    val suggestedCategory: String? = null,
    val suggestedAuthorityName: String? = null,
    val capabilityLevel: String? = null,
    val isEmergency: Boolean = false,
    val emergencyHelplines: String? = null,
    val citizenConfirmedSubmission: Boolean = false,
)
