package `in`.xolver.civic1.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

/**
 * WCAG 2.2 AA Light & Dark color tokens synchronized with packages/design-tokens/tokens.json.
 */
object Civic1Colors {
    const val LightPrimary: Long = 0xFF0F4C5C
    const val LightOnPrimary: Long = 0xFFFFFFFF
    const val LightPrimaryContainer: Long = 0xFFD2EEF5
    const val LightOnPrimaryContainer: Long = 0xFF062A34
    const val LightSecondary: Long = 0xFF2E6F40
    const val LightOnSecondary: Long = 0xFFFFFFFF
    const val LightSurface: Long = 0xFFF8FAFB
    const val LightSurfaceVariant: Long = 0xFFEAEFF2
    const val LightOnSurface: Long = 0xFF141C21
    const val LightOnSurfaceVariant: Long = 0xFF45535C
    const val LightEmergency: Long = 0xFFB00020
    const val LightOutline: Long = 0xFF73828C

    const val DarkPrimary: Long = 0xFF7ED4EA
    const val DarkOnPrimary: Long = 0xFF04252E
    const val DarkPrimaryContainer: Long = 0xFF0A3A47
    const val DarkOnPrimaryContainer: Long = 0xFFD2EEF5
    const val DarkSecondary: Long = 0xFF8AD49E
    const val DarkOnSecondary: Long = 0xFF0B2E16
    const val DarkSurface: Long = 0xFF0E1418
    const val DarkSurfaceVariant: Long = 0xFF1B242B
    const val DarkOnSurface: Long = 0xFFE6EEF2
    const val DarkOnSurfaceVariant: Long = 0xFFB4C2CA
    const val DarkEmergency: Long = 0xFFCF6679
    const val DarkOutline: Long = 0xFF8C9CA6

    const val MinTouchTargetDp: Int = 48
}

private val Civic1LightColorScheme = lightColorScheme(
    primary = Color(Civic1Colors.LightPrimary),
    onPrimary = Color(Civic1Colors.LightOnPrimary),
    primaryContainer = Color(Civic1Colors.LightPrimaryContainer),
    onPrimaryContainer = Color(Civic1Colors.LightOnPrimaryContainer),
    secondary = Color(Civic1Colors.LightSecondary),
    onSecondary = Color(Civic1Colors.LightOnSecondary),
    surface = Color(Civic1Colors.LightSurface),
    surfaceVariant = Color(Civic1Colors.LightSurfaceVariant),
    onSurface = Color(Civic1Colors.LightOnSurface),
    onSurfaceVariant = Color(Civic1Colors.LightOnSurfaceVariant),
    error = Color(Civic1Colors.LightEmergency),
    outline = Color(Civic1Colors.LightOutline),
)

private val Civic1DarkColorScheme = darkColorScheme(
    primary = Color(Civic1Colors.DarkPrimary),
    onPrimary = Color(Civic1Colors.DarkOnPrimary),
    primaryContainer = Color(Civic1Colors.DarkPrimaryContainer),
    onPrimaryContainer = Color(Civic1Colors.DarkOnPrimaryContainer),
    secondary = Color(Civic1Colors.DarkSecondary),
    onSecondary = Color(Civic1Colors.DarkOnSecondary),
    surface = Color(Civic1Colors.DarkSurface),
    surfaceVariant = Color(Civic1Colors.DarkSurfaceVariant),
    onSurface = Color(Civic1Colors.DarkOnSurface),
    onSurfaceVariant = Color(Civic1Colors.DarkOnSurfaceVariant),
    error = Color(Civic1Colors.DarkEmergency),
    outline = Color(Civic1Colors.DarkOutline),
)

private val Civic1Typography = Typography(
    displaySmall = TextStyle(fontSize = 28.sp, lineHeight = 34.sp, fontWeight = FontWeight.Bold),
    headlineSmall = TextStyle(fontSize = 22.sp, lineHeight = 28.sp, fontWeight = FontWeight.SemiBold),
    titleMedium = TextStyle(fontSize = 18.sp, lineHeight = 24.sp, fontWeight = FontWeight.SemiBold),
    bodyLarge = TextStyle(fontSize = 16.sp, lineHeight = 24.sp, fontWeight = FontWeight.Normal),
    labelLarge = TextStyle(fontSize = 14.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium),
    bodySmall = TextStyle(fontSize = 12.sp, lineHeight = 16.sp, fontWeight = FontWeight.Normal),
)

@Composable
fun Civic1Theme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    val colorScheme = if (darkTheme) Civic1DarkColorScheme else Civic1LightColorScheme
    MaterialTheme(
        colorScheme = colorScheme,
        typography = Civic1Typography,
        content = content,
    )
}
