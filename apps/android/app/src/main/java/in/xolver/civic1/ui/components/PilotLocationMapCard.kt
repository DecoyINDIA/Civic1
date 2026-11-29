package `in`.xolver.civic1.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import `in`.xolver.civic1.ui.theme.Civic1Colors
import java.util.Locale

data class PilotMapPin(
    val label: String,
    val latitude: Double,
    val longitude: Double,
    val isPrimary: Boolean = true,
)

object BhubaneswarPilotBounds {
    const val MIN_LAT = 20.15
    const val MAX_LAT = 20.42
    const val MIN_LON = 85.70
    const val MAX_LON = 85.95
    const val CENTER_LAT = 20.2961
    const val CENTER_LON = 85.8245

    fun contains(lat: Double, lon: Double): Boolean =
        lat in MIN_LAT..MAX_LAT && lon in MIN_LON..MAX_LON
}

/**
 * Offline-capable Bhubaneswar pilot map preview with tap-to-pin coordinate adjustment
 * and optional GPS refresh trigger. Works deterministically without proprietary map SDK keys.
 */
@Composable
fun PilotLocationMapCard(
    latitude: Double,
    longitude: Double,
    locationSource: String,
    pins: List<PilotMapPin> = listOf(PilotMapPin("Selected", latitude, longitude, isPrimary = true)),
    onSelectCoordinates: ((Double, Double) -> Unit)? = null,
    onRequestGpsLocation: (() -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val primaryColor = MaterialTheme.colorScheme.primary
    val secondaryColor = MaterialTheme.colorScheme.tertiary
    val gridColor = MaterialTheme.colorScheme.outlineVariant

    Card(
        modifier = modifier.fillMaxWidth(),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
    ) {
        Column(
            modifier = Modifier.padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = "Bhubaneswar Pilot Map",
                    style = MaterialTheme.typography.titleSmall,
                )
                Text(
                    text = if (BhubaneswarPilotBounds.contains(latitude, longitude)) "In Pilot Zone" else "Outside Pilot",
                    style = MaterialTheme.typography.labelSmall,
                    color = if (BhubaneswarPilotBounds.contains(latitude, longitude)) {
                        MaterialTheme.colorScheme.primary
                    } else {
                        MaterialTheme.colorScheme.error
                    },
                )
            }

            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(140.dp)
                    .pointerInput(onSelectCoordinates) {
                        if (onSelectCoordinates != null) {
                            detectTapGestures { offset ->
                                val normX = (offset.x / size.width).coerceIn(0f, 1f)
                                val normY = (offset.y / size.height).coerceIn(0f, 1f)
                                val lon = BhubaneswarPilotBounds.MIN_LON +
                                    normX * (BhubaneswarPilotBounds.MAX_LON - BhubaneswarPilotBounds.MIN_LON)
                                val lat = BhubaneswarPilotBounds.MAX_LAT -
                                    normY * (BhubaneswarPilotBounds.MAX_LAT - BhubaneswarPilotBounds.MIN_LAT)
                                onSelectCoordinates(lat, lon)
                            }
                        }
                    },
            ) {
                drawRect(color = Color(0xFFEAF2EF))

                // Pilot grid lines
                val steps = 4
                for (i in 1 until steps) {
                    val x = size.width * i / steps
                    val y = size.height * i / steps
                    drawLine(
                        color = gridColor,
                        start = Offset(x, 0f),
                        end = Offset(x, size.height),
                        strokeWidth = 1.5f,
                        pathEffect = PathEffect.dashPathEffect(floatArrayOf(8f, 8f)),
                    )
                    drawLine(
                        color = gridColor,
                        start = Offset(0f, y),
                        end = Offset(size.width, y),
                        strokeWidth = 1.5f,
                        pathEffect = PathEffect.dashPathEffect(floatArrayOf(8f, 8f)),
                    )
                }

                // Plot pins
                pins.forEach { pin ->
                    val normX = ((pin.longitude - BhubaneswarPilotBounds.MIN_LON) /
                        (BhubaneswarPilotBounds.MAX_LON - BhubaneswarPilotBounds.MIN_LON)).toFloat().coerceIn(0.05f, 0.95f)
                    val normY = ((BhubaneswarPilotBounds.MAX_LAT - pin.latitude) /
                        (BhubaneswarPilotBounds.MAX_LAT - BhubaneswarPilotBounds.MIN_LAT)).toFloat().coerceIn(0.05f, 0.95f)
                    val center = Offset(normX * size.width, normY * size.height)
                    drawCircle(
                        color = if (pin.isPrimary) primaryColor.copy(alpha = 0.25f) else secondaryColor.copy(alpha = 0.25f),
                        radius = if (pin.isPrimary) 22f else 15f,
                        center = center,
                    )
                    drawCircle(
                        color = if (pin.isPrimary) primaryColor else secondaryColor,
                        radius = if (pin.isPrimary) 10f else 7f,
                        center = center,
                    )
                }
            }

            Text(
                text = String.format(
                    Locale.US,
                    "Coords: %.4f, %.4f • Source: %s",
                    latitude,
                    longitude,
                    locationSource,
                ),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )

            if (onRequestGpsLocation != null) {
                OutlinedButton(
                    onClick = onRequestGpsLocation,
                    modifier = Modifier
                        .fillMaxWidth()
                        .defaultMinSize(minHeight = Civic1Colors.MinTouchTargetDp.dp),
                ) {
                    Text("Use Current GPS Location")
                }
            }
        }
    }
}
