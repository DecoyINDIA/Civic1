package `in`.xolver.civic1.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import `in`.xolver.civic1.data.repository.GrievanceRepository
import `in`.xolver.civic1.ui.components.BhubaneswarPilotBounds
import `in`.xolver.civic1.ui.components.Civic1StateHost
import `in`.xolver.civic1.ui.components.PilotLocationMapCard
import `in`.xolver.civic1.ui.components.PilotMapPin
import `in`.xolver.civic1.ui.components.TrustBadge
import `in`.xolver.civic1.ui.components.TrustIndicator
import `in`.xolver.civic1.ui.localization.Civic1Strings
import `in`.xolver.civic1.ui.theme.Civic1Colors
import kotlinx.coroutines.launch

private val SampleOfflinePublicIssues = listOf(
    PublicIssueItem(
        id = "pilot-pub-1",
        civic1Code = "C1-BBSR-0101",
        title = "Deep pothole near Patia Square",
        categoryId = "roads_potholes",
        redactedSummary = "Waterlogged pothole affecting two-wheelers near Patia main road.",
        approximateArea = "Patia, Bhubaneswar (~20.35, 85.82)",
        status = "ready_for_submission",
        confirmationCount = 4,
    ),
    PublicIssueItem(
        id = "pilot-pub-2",
        civic1Code = "C1-BBSR-0102",
        title = "Streetlight outage on Janpath",
        categoryId = "streetlights",
        redactedSummary = "Four consecutive streetlights non-functional near Master Canteen.",
        approximateArea = "Janpath, Bhubaneswar (~20.27, 85.84)",
        status = "community_confirmed",
        confirmationCount = 7,
    ),
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ExploreScreen(
    strings: Civic1Strings,
    repository: GrievanceRepository,
    modifier: Modifier = Modifier,
) {
    val scope = rememberCoroutineScope()
    var selectedCategory by remember { mutableStateOf<String?>(null) }
    var uiState by remember { mutableStateOf<Civic1UiState<List<PublicIssueItem>>>(Civic1UiState.Loading) }

    fun loadIssues() {
        scope.launch {
            uiState = Civic1UiState.Loading
            uiState = try {
                val raw = repository.listPublicIssues(selectedCategory)
                val mapped = raw.mapNotNull { row ->
                    val id = row["id"]?.toString() ?: return@mapNotNull null
                    PublicIssueItem(
                        id = id,
                        civic1Code = row["civic1_code"]?.toString() ?: id.take(8),
                        title = row["title"]?.toString() ?: "Public Civic Issue",
                        categoryId = row["category_id"]?.toString() ?: "general",
                        redactedSummary = row["public_redacted_description"]?.toString()
                            ?: row["description"]?.toString().orEmpty(),
                        approximateArea = row["approximate_location"]?.toString() ?: "Bhubaneswar, Odisha",
                        status = row["internal_status"]?.toString() ?: "citizen_reported",
                        confirmationCount = (row["confirmation_count"] as? Number)?.toInt() ?: 1,
                    )
                }
                if (mapped.isEmpty()) Civic1UiState.Empty else Civic1UiState.Success(mapped)
            } catch (_: Exception) {
                val filtered = if (selectedCategory == null) {
                    SampleOfflinePublicIssues
                } else {
                    SampleOfflinePublicIssues.filter { it.categoryId == selectedCategory }
                }
                Civic1UiState.OfflineCached(filtered, pendingSyncCount = 0)
            }
        }
    }

    LaunchedEffect(selectedCategory) {
        loadIssues()
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = strings.navExplore,
            style = MaterialTheme.typography.headlineSmall,
            modifier = Modifier.semantics { heading() },
        )

        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            listOf(
                null to "All",
                "roads_potholes" to "Roads",
                "solid_waste" to "Waste",
                "streetlights" to "Lights",
                "water_drainage" to "Water",
            ).forEach { (catId, label) ->
                FilterChip(
                    selected = selectedCategory == catId,
                    onClick = { selectedCategory = catId },
                    label = { Text(label) },
                    modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                )
            }
        }

        Civic1StateHost(
            state = uiState,
            emptyMessage = "No public civic issues found for this filter.",
            onRetry = { loadIssues() },
        ) { items, _ ->
            LazyColumn(
                verticalArrangement = Arrangement.spacedBy(10.dp),
                modifier = Modifier.fillMaxSize(),
            ) {
                item(key = "pilot_map_preview") {
                    PilotLocationMapCard(
                        latitude = BhubaneswarPilotBounds.CENTER_LAT,
                        longitude = BhubaneswarPilotBounds.CENTER_LON,
                        locationSource = "Bhubaneswar Public Issues (${items.size})",
                        pins = items.mapIndexed { idx, issue ->
                            PilotMapPin(
                                label = issue.civic1Code,
                                latitude = BhubaneswarPilotBounds.CENTER_LAT + ((idx % 5) - 2) * 0.025,
                                longitude = BhubaneswarPilotBounds.CENTER_LON + ((idx % 4) - 1.5) * 0.025,
                                isPrimary = idx == 0,
                            )
                        },
                    )
                }
                items(items, key = { it.id }) { item ->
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
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = item.civic1Code,
                                    style = MaterialTheme.typography.labelLarge,
                                    color = MaterialTheme.colorScheme.primary,
                                )
                                TrustBadge(
                                    indicator = if (item.confirmationCount > 1) {
                                        TrustIndicator.COMMUNITY_CONFIRMED
                                    } else {
                                        TrustIndicator.CITIZEN_REPORTED
                                    },
                                    strings = strings,
                                )
                            }
                            Text(text = item.title, style = MaterialTheme.typography.titleMedium)
                            Text(text = item.redactedSummary, style = MaterialTheme.typography.bodyLarge)
                            Text(
                                text = "Approx. location: ${item.approximateArea} • Confirmations: ${item.confirmationCount}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            OutlinedButton(
                                onClick = {
                                    scope.launch {
                                        runCatching { repository.confirmPublicIssue(item.id) }
                                        loadIssues()
                                    }
                                },
                                modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                            ) {
                                Text(strings.confirmIssueCta)
                            }
                        }
                    }
                }
            }
        }
    }
}
