package `in`.xolver.civic1.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CloudOff
import androidx.compose.material.icons.filled.ErrorOutline
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import `in`.xolver.civic1.ui.localization.Civic1Strings
import `in`.xolver.civic1.ui.screens.Civic1UiState
import `in`.xolver.civic1.ui.theme.Civic1Colors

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

@Composable
fun TrustBadge(
    indicator: TrustIndicator,
    strings: Civic1Strings,
    modifier: Modifier = Modifier,
) {
    val label = when (indicator) {
        TrustIndicator.CITIZEN_REPORTED -> strings.trustCitizenReported
        TrustIndicator.COMMUNITY_CONFIRMED -> strings.trustCommunityConfirmed
        TrustIndicator.MODERATED -> strings.trustModerated
        TrustIndicator.OFFICIALLY_ACKNOWLEDGED -> strings.trustOfficiallyAcknowledged
        TrustIndicator.AUTHORITY_REPORTED_RESOLUTION -> strings.trustAuthorityResolution
        TrustIndicator.CITIZEN_VERIFIED_RESOLUTION -> strings.trustCitizenVerified
    }
    val containerColor = when (indicator) {
        TrustIndicator.OFFICIALLY_ACKNOWLEDGED,
        TrustIndicator.CITIZEN_VERIFIED_RESOLUTION,
        -> MaterialTheme.colorScheme.secondary.copy(alpha = 0.14f)
        else -> MaterialTheme.colorScheme.primaryContainer
    }
    val contentColor = when (indicator) {
        TrustIndicator.OFFICIALLY_ACKNOWLEDGED,
        TrustIndicator.CITIZEN_VERIFIED_RESOLUTION,
        -> MaterialTheme.colorScheme.secondary
        else -> MaterialTheme.colorScheme.onPrimaryContainer
    }

    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(999.dp),
        color = containerColor,
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Icon(
                imageVector = Icons.Default.VerifiedUser,
                contentDescription = null,
                tint = contentColor,
            )
            Text(
                text = label,
                style = MaterialTheme.typography.bodySmall,
                fontWeight = FontWeight.Medium,
                color = contentColor,
            )
        }
    }
}

@Composable
fun IndependentPlatformBanner(
    disclosureText: String,
    pilotBadge: String? = null,
    modifier: Modifier = Modifier,
) {
    Card(
        modifier = modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.primaryContainer),
        shape = RoundedCornerShape(12.dp),
    ) {
        Row(
            modifier = Modifier.padding(12.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = Alignment.Top,
        ) {
            Icon(
                imageVector = Icons.Default.Info,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onPrimaryContainer,
            )
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                if (!pilotBadge.isNullOrBlank()) {
                    Text(
                        text = pilotBadge,
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.onPrimaryContainer,
                    )
                }
                Text(
                    text = disclosureText,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onPrimaryContainer,
                )
            }
        }
    }
}

@Composable
fun EmergencyAlertBanner(
    config: EmergencyAlertConfig,
    onCallHelpline: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Card(
        modifier = modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.error.copy(alpha = 0.12f),
        ),
        border = BorderStroke(1.5.dp, MaterialTheme.colorScheme.error),
        shape = RoundedCornerShape(12.dp),
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = Icons.Default.Warning,
                    contentDescription = "Emergency warning",
                    tint = MaterialTheme.colorScheme.error,
                )
                Text(
                    text = "Emergency Hazard Detected (${config.emergencyType})",
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.error,
                    modifier = Modifier.semantics { heading() },
                )
            }
            Text(
                text = config.nonDispatchDisclaimer,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurface,
            )
            Button(
                onClick = { onCallHelpline("112") },
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.error,
                    contentColor = MaterialTheme.colorScheme.onPrimary,
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
            ) {
                Text("Call Emergency Services (${config.helplines})")
            }
        }
    }
}

@Composable
fun <T> Civic1StateHost(
    state: Civic1UiState<T>,
    emptyMessage: String,
    onRetry: (() -> Unit)? = null,
    content: @Composable (data: T, pendingSyncCount: Int) -> Unit,
) {
    when (state) {
        is Civic1UiState.Loading -> {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(32.dp),
                contentAlignment = Alignment.Center,
            ) {
                CircularProgressIndicator()
            }
        }

        is Civic1UiState.Empty -> {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
            ) {
                Text(
                    text = emptyMessage,
                    modifier = Modifier.padding(16.dp),
                    style = MaterialTheme.typography.bodyLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        is Civic1UiState.Error -> {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.error.copy(alpha = 0.1f),
                ),
            ) {
                Column(modifier = Modifier.padding(16.dp)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Default.ErrorOutline,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.error,
                        )
                        Text(
                            text = state.message,
                            style = MaterialTheme.typography.bodyLarge,
                            color = MaterialTheme.colorScheme.onSurface,
                        )
                    }
                    if (state.recoverable && onRetry != null) {
                        Spacer(modifier = Modifier.height(10.dp))
                        OutlinedButton(
                            onClick = onRetry,
                            modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                        ) {
                            Text("Retry")
                        }
                    }
                }
            }
        }

        is Civic1UiState.OfflineCached -> {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Card(
                    modifier = Modifier.fillMaxWidth(),
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
                ) {
                    Row(
                        modifier = Modifier.padding(12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            imageVector = Icons.Default.CloudOff,
                            contentDescription = "Offline cached",
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Text(
                            text = "Offline mode: ${state.pendingSyncCount} item(s) pending sync.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                content(state.data, state.pendingSyncCount)
            }
        }

        is Civic1UiState.Success -> {
            content(state.data, 0)
        }
    }
}
