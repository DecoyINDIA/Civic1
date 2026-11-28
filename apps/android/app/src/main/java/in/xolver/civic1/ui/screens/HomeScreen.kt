package `in`.xolver.civic1.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AddCircleOutline
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import `in`.xolver.civic1.ui.components.IndependentPlatformBanner
import `in`.xolver.civic1.ui.localization.Civic1Strings
import `in`.xolver.civic1.ui.theme.Civic1Colors

private data class QuickCategory(val id: String, val label: String, val titlePrefix: String)

private val BhubaneswarPilotCategories = listOf(
    QuickCategory("roads_potholes", "Potholes & Roads", "Road pothole near "),
    QuickCategory("solid_waste", "Garbage & Waste", "Uncollected garbage at "),
    QuickCategory("streetlights", "Streetlights", "Non-working streetlight near "),
    QuickCategory("water_drainage", "Drainage & Water", "Water leakage / blocked drain at "),
    QuickCategory("electricity_power", "Power Hazard", "Power outage / wire hazard at "),
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun HomeScreen(
    strings: Civic1Strings,
    localReportsCount: Int,
    pendingSyncCount: Int,
    onStartReport: (categoryId: String?, titlePrefix: String?) -> Unit,
    onOpenMyReports: () -> Unit,
    onOpenExplore: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text(
            text = "Civic1",
            style = MaterialTheme.typography.displaySmall,
            color = MaterialTheme.colorScheme.primary,
            modifier = Modifier.semantics { heading() },
        )

        IndependentPlatformBanner(
            disclosureText = strings.independentDisclosure,
            pilotBadge = strings.pilotCoverageBadge,
        )

        Button(
            onClick = { onStartReport(null, null) },
            shape = RoundedCornerShape(12.dp),
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = 56.dp),
        ) {
            Icon(imageVector = Icons.Default.AddCircleOutline, contentDescription = null)
            Spacer(modifier = Modifier.padding(horizontal = 4.dp))
            Text(
                text = strings.reportIssueCta,
                style = MaterialTheme.typography.titleMedium,
            )
        }

        Text(
            text = "Quick Categories (30–60s flow)",
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.semantics { heading() },
        )

        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            BhubaneswarPilotCategories.forEach { cat ->
                AssistChip(
                    onClick = { onStartReport(cat.id, cat.titlePrefix) },
                    label = { Text(cat.label) },
                    modifier = Modifier.defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                )
            }
        }

        Card(
            onClick = onOpenMyReports,
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    text = "${strings.navMyReports}: $localReportsCount",
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    text = if (pendingSyncCount > 0) {
                        "$pendingSyncCount report(s) queued for offline sync."
                    } else {
                        "All drafts and reports are stored offline-first on this device."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        Card(
            onClick = onOpenExplore,
            modifier = Modifier.fillMaxWidth(),
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    text = strings.navExplore,
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    text = "View public civic issues in Bhubaneswar with privacy-safe approximate locations.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }

        Spacer(modifier = Modifier.height(8.dp))
        Text(
            text = strings.emergencyDisclaimer,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
