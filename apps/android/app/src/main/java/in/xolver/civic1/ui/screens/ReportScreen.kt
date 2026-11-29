package `in`.xolver.civic1.ui.screens

import android.Manifest
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import `in`.xolver.civic1.ui.components.BhubaneswarPilotBounds
import `in`.xolver.civic1.ui.components.CameraCaptureCard
import `in`.xolver.civic1.ui.components.EmergencyAlertBanner
import `in`.xolver.civic1.ui.components.EmergencyAlertConfig
import `in`.xolver.civic1.ui.components.PilotLocationMapCard
import `in`.xolver.civic1.ui.localization.Civic1Strings
import `in`.xolver.civic1.ui.theme.Civic1Colors
import `in`.xolver.civic1.ui.viewmodel.ReportViewModel
import kotlinx.coroutines.launch

@Composable
fun ReportScreen(
    strings: Civic1Strings,
    viewModel: ReportViewModel,
    languageCode: String,
    onCallHelpline: (String) -> Unit,
    onDraftQueuedForSync: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    val state = viewModel.state
    val locationPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestMultiplePermissions(),
    ) {
        scope.launch { viewModel.refreshCurrentLocation() }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = strings.reportIssueCta,
            style = MaterialTheme.typography.headlineSmall,
            modifier = Modifier.semantics { heading() },
        )

        if (state.isEmergency) {
            EmergencyAlertBanner(
                config = EmergencyAlertConfig(
                    emergencyType = "Public Safety / Hazard",
                    helplines = state.emergencyHelplines ?: "112 / 108 / 1912",
                    nonDispatchDisclaimer = strings.emergencyDisclaimer,
                ),
                onCallHelpline = onCallHelpline,
            )
        }

        OutlinedTextField(
            value = state.title,
            onValueChange = { viewModel.updateDescription(it, state.description) },
            label = { Text("Issue Title (short summary)") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )

        OutlinedTextField(
            value = state.description,
            onValueChange = { viewModel.updateDescription(state.title, it) },
            label = { Text("Describe the issue (location, severity)") },
            minLines = 3,
            modifier = Modifier.fillMaxWidth(),
        )

        if (state.hasSensitiveInfoWarning) {
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.error.copy(alpha = 0.08f)),
            ) {
                Text(
                    text = "Possible phone/ID number detected. Avoid personal details in public descriptions.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                    modifier = Modifier.padding(10.dp),
                )
            }
        }

        OutlinedTextField(
            value = state.addressHint,
            onValueChange = { viewModel.updateLocation(state.latitude, state.longitude, it) },
            label = { Text("Ward / Landmark (Bhubaneswar pilot)") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )

        PilotLocationMapCard(
            latitude = state.latitude ?: BhubaneswarPilotBounds.CENTER_LAT,
            longitude = state.longitude ?: BhubaneswarPilotBounds.CENTER_LON,
            locationSource = state.locationSource,
            onSelectCoordinates = { lat, lon ->
                viewModel.updateLocation(lat, lon, state.addressHint, "Map Pin")
            },
            onRequestGpsLocation = {
                locationPermissionLauncher.launch(
                    arrayOf(
                        Manifest.permission.ACCESS_FINE_LOCATION,
                        Manifest.permission.ACCESS_COARSE_LOCATION,
                    ),
                )
            },
        )

        CameraCaptureCard(
            evidencePhotoPath = state.evidencePhotoPath,
            onPhotoCaptured = { viewModel.updateEvidencePhoto(it) },
        )

        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Visibility:", style = MaterialTheme.typography.labelLarge)
            FilterChip(
                selected = state.visibility == "public",
                onClick = { viewModel.updateVisibility("public") },
                label = { Text("Public (redacted)") },
                modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
            )
            FilterChip(
                selected = state.visibility == "private",
                onClick = { viewModel.updateVisibility("private") },
                label = { Text("Private") },
                modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
            )
        }

        OutlinedButton(
            onClick = { scope.launch { viewModel.classifyAndRoute(languageCode) } },
            enabled = state.description.isNotBlank(),
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
        ) {
            Text("Classify & Preview Authority Routing")
        }

        if (state.suggestedAuthorityName != null) {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
            ) {
                Column(
                    modifier = Modifier.padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        text = "Candidate Authority: ${state.suggestedAuthorityName}",
                        style = MaterialTheme.typography.titleMedium,
                    )
                    Text(
                        text = "Category: ${state.suggestedCategory} • Capability Level: ${state.capabilityLevel ?: "C"}",
                        style = MaterialTheme.typography.bodySmall,
                    )
                    state.uncertaintyDisclosure?.let {
                        Text(
                            text = it,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }

        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
        ) {
            Checkbox(
                checked = state.citizenConfirmedSubmission,
                onCheckedChange = { viewModel.setCitizenConfirmation(it) },
            )
            Text(
                text = strings.explicitConfirmCheckbox,
                style = MaterialTheme.typography.bodySmall,
            )
        }

        Text(
            text = strings.noGuaranteeDisclosure,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            OutlinedButton(
                onClick = { scope.launch { viewModel.saveDraft(queueForUpload = false) } },
                enabled = state.title.isNotBlank() && state.description.isNotBlank() && !state.isSubmitting,
                modifier = Modifier
                    .weight(1f)
                    .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
            ) {
                Text(strings.saveDraftCta)
            }

            Button(
                onClick = {
                    scope.launch {
                        val id = viewModel.saveDraft(queueForUpload = true)
                        if (id != null) onDraftQueuedForSync()
                    }
                },
                enabled = viewModel.canSubmit() && !state.isSubmitting,
                modifier = Modifier
                    .weight(1f)
                    .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
            ) {
                Text(strings.confirmSubmitCta)
            }
        }

        state.lastSubmissionMessage?.let { msg ->
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.primaryContainer),
            ) {
                Text(
                    text = msg,
                    modifier = Modifier.padding(12.dp),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onPrimaryContainer,
                )
            }
        }
    }
}
