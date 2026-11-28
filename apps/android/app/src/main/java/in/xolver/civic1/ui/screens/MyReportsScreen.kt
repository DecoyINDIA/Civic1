package `in`.xolver.civic1.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import `in`.xolver.civic1.data.local.GrievanceEntity
import `in`.xolver.civic1.data.repository.GrievanceRepository
import `in`.xolver.civic1.ui.components.TrustBadge
import `in`.xolver.civic1.ui.components.TrustIndicator
import `in`.xolver.civic1.ui.localization.Civic1Strings
import `in`.xolver.civic1.ui.theme.Civic1Colors
import kotlinx.coroutines.launch

@Composable
fun MyReportsScreen(
    strings: Civic1Strings,
    reports: List<GrievanceEntity>,
    repository: GrievanceRepository,
    onTriggerSync: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var refInputByLocalId by remember { mutableStateOf<Map<String, String>>(emptyMap()) }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = strings.navMyReports,
                style = MaterialTheme.typography.headlineSmall,
                modifier = Modifier.semantics { heading() },
            )
            OutlinedButton(
                onClick = onTriggerSync,
                modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
            ) {
                Text("Sync Now")
            }
        }

        if (reports.isEmpty()) {
            Card(
                modifier = Modifier.fillMaxWidth(),
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
            ) {
                Text(
                    text = "No drafts or submitted reports yet. Use Report to create an offline-first grievance.",
                    modifier = Modifier.padding(16.dp),
                    style = MaterialTheme.typography.bodyLarge,
                )
            }
        } else {
            LazyColumn(
                verticalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.fillMaxSize(),
            ) {
                items(reports, key = { it.localId }) { report ->
                    val indicator = runCatching { TrustIndicator.valueOf(report.trustLabel) }
                        .getOrDefault(TrustIndicator.CITIZEN_REPORTED)
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
                    ) {
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Text(
                                    text = report.civic1Code ?: "LOCAL-${report.localId.take(6)}",
                                    style = MaterialTheme.typography.labelLarge,
                                    color = MaterialTheme.colorScheme.primary,
                                )
                                TrustBadge(indicator = indicator, strings = strings)
                            }
                            Text(text = report.title, style = MaterialTheme.typography.titleMedium)
                            Text(text = report.description, style = MaterialTheme.typography.bodyMedium)
                            Text(
                                text = "Sync: ${report.syncState} • Status: ${report.internalStatus} • Visibility: ${report.visibility}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            report.authorityName?.let {
                                Text(
                                    text = "Authority: $it (Level ${report.capabilityLevel ?: "C"})",
                                    style = MaterialTheme.typography.bodySmall,
                                )
                            }
                            report.officialReference?.let {
                                Text(
                                    text = "Official Ref: $it",
                                    style = MaterialTheme.typography.labelLarge,
                                    color = MaterialTheme.colorScheme.secondary,
                                )
                            }
                            report.lastError?.let { err ->
                                Text(
                                    text = "Sync error (recoverable): $err",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.error,
                                )
                            }

                            if (report.syncState == "LOCAL_DRAFT" || report.syncState == "SYNC_FAILED") {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Button(
                                        onClick = {
                                            scope.launch {
                                                repository.queueExistingDraft(report.localId)
                                                onTriggerSync()
                                            }
                                        },
                                        modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                                    ) {
                                        Text("Queue & Sync")
                                    }
                                    OutlinedButton(
                                        onClick = { scope.launch { repository.deleteDraft(report.localId) } },
                                        modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                                    ) {
                                        Text("Delete")
                                    }
                                }
                            }

                            if (report.officialReference == null) {
                                val refValue = refInputByLocalId[report.localId].orEmpty()
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    OutlinedTextField(
                                        value = refValue,
                                        onValueChange = {
                                            refInputByLocalId = refInputByLocalId + (report.localId to it)
                                        },
                                        label = { Text("Link Official Ref #") },
                                        singleLine = true,
                                        modifier = Modifier.weight(1f),
                                    )
                                    OutlinedButton(
                                        onClick = {
                                            if (refValue.isNotBlank()) {
                                                scope.launch {
                                                    repository.recordOfficialReference(report.localId, refValue)
                                                }
                                            }
                                        },
                                        modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                                    ) {
                                        Text("Save")
                                    }
                                }
                            }

                            if (report.internalStatus != "closed") {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    OutlinedButton(
                                        onClick = {
                                            scope.launch { repository.verifyResolution(report.localId, true) }
                                        },
                                        modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                                    ) {
                                        Text(strings.verifyResolutionCta)
                                    }
                                    OutlinedButton(
                                        onClick = {
                                            scope.launch { repository.verifyResolution(report.localId, false, "Issue still persists") }
                                        },
                                        modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                                    ) {
                                        Text("Dispute")
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
