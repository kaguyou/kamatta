package jp.kamatta.app.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/** docs/references/android-layout/app/src/main/res/values/colors.xml から写した配色。 */
object KamattaColors {
    val Primary = Color(0xFFF5B800)
    val PrimaryContainer = Color(0xFFFFF6D6)
    val OnPrimaryContainer = Color(0xFF8A5A00)
    val Background = Color(0xFFF6F7FB)
    val Surface = Color(0xFFFFFFFF)
    val SurfaceVariant = Color(0xFFEEF0F4)
    val Border = Color(0xFFE3E6EF)
    val BorderStrong = Color(0xFFC9CDDA)
    val Divider = Color(0xFFF0F2F7)
    val TextPrimary = Color(0xFF1B1F2A)
    val TextSecondary = Color(0xFF5A6072)
    val Avatar = Color(0xFFFBE7A1)
    val Error = Color(0xFFB42318)
    val ErrorContainer = Color(0xFFFDE7E4)
    val ErrorDark = Color(0xFF9B2316)
    val ErrorSurface = Color(0xFFFDF3F1)
    val ErrorTextDark = Color(0xFF7A1C12)
    val SaturdayBlue = Color(0xFF1F4FA8)
    val SegmentBackground = Color(0xFFEBEDF3)
    val CategoryClass = Color(0xFF0B6BB0)
    val CategoryAssignment = Color(0xFFC8501A)
    val CategoryEvent = Color(0xFFE5A000)
    val CategoryPartTime = Color(0xFF0B7A57)
    val CategoryPrivate = Color(0xFFA64D88)
    val CategoryOther = Color(0xFF6B7280)
}

private val KamattaColorScheme = lightColorScheme(
    primary = KamattaColors.Primary,
    onPrimary = KamattaColors.TextPrimary,
    primaryContainer = KamattaColors.PrimaryContainer,
    onPrimaryContainer = KamattaColors.OnPrimaryContainer,
    background = KamattaColors.Background,
    onBackground = KamattaColors.TextPrimary,
    surface = KamattaColors.Surface,
    onSurface = KamattaColors.TextPrimary,
    surfaceVariant = KamattaColors.SurfaceVariant,
    onSurfaceVariant = KamattaColors.TextSecondary,
    outline = KamattaColors.Border,
    error = KamattaColors.Error,
    onError = Color.White,
    errorContainer = KamattaColors.ErrorContainer,
    onErrorContainer = KamattaColors.ErrorDark,
)

@Composable
fun KamattaTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = KamattaColorScheme,
        content = content,
    )
}
