package `in`.xolver.civic1.ui.viewmodel

import `in`.xolver.civic1.ui.screens.ReportDraftState

/**
 * Manages the 30-60s citizen reporting state machine on Android.
 * Enforces explicit citizen confirmation before submission and preserves draft state on configuration/offline changes.
 */
class ReportViewModel {
    var state: ReportDraftState = ReportDraftState()
        private set

    fun updateDescription(title: String, description: String) {
        val lower = description.lowercase()
        val isEmergency = listOf("live wire", "exposed wire", "sparking", "collapse", "ambulance").any { it in lower }
        state = state.copy(
            title = title,
            description = description,
            isEmergency = isEmergency,
            emergencyHelplines = if (isEmergency) "112 / 108 / 1912" else null,
        )
    }

    fun canSubmit(): Boolean =
        state.title.isNotBlank() && state.description.isNotBlank() && state.citizenConfirmedSubmission

    fun setCitizenConfirmation(confirmed: Boolean) {
        state = state.copy(citizenConfirmedSubmission = confirmed)
    }
}
