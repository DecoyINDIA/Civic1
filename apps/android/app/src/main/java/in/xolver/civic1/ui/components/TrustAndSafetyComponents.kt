package `in`.xolver.civic1.ui.components

/**
 * Reusable trust indicator badges (Section 38) and emergency non-dispatch alert contract (Section 35).
 */
enum class TrustIndicator(val labelKey: String, val impliesGovernmentEndorsement: Boolean = false) {
    CITIZEN_REPORTED("trust_labels.citizen_reported"),
    COMMUNITY_CONFIRMED("trust_labels.community_confirmed"),
    MODERATED("trust_labels.moderated"),
    OFFICIALLY_ACKNOWLEDGED("trust_labels.officially_acknowledged"),
    AUTHORITY_REPORTED_RESOLUTION("trust_labels.authority_reported_resolution"),
    CITIZEN_VERIFIED_RESOLUTION("trust_labels.citizen_verified_resolution"),
}

data class EmergencyAlertConfig(
    val emergencyType: String,
    val helplines: String,
    val nonDispatchDisclaimer: String = "Civic1 does not dispatch emergency responders. Call emergency services immediately.",
)
