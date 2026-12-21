package jp.kamatta.app.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import jp.kamatta.app.generated.resources.Res
import jp.kamatta.app.generated.resources.noto_sans_jp_bold
import jp.kamatta.app.generated.resources.noto_sans_jp_regular
import org.jetbrains.compose.resources.Font

/**
 * docs/references/android-layout/app/src/main/res/values/colors.xml の色をすべて名前付きで写したもの(ADR-0104)。
 * 画面では 16 進を直書きせず、ここの名前を使う。`Cxxxxxx` はデザインに名前が無い色(colors.xml の `c_xxxxxx`)。
 */
object KamattaColors {
    // 名前付きの色(colors.xml の上半分)
    val Avatar = Color(0xFFFBE7A1)
    val Background = Color(0xFFF6F7FB)
    val Border = Color(0xFFE3E6EF)
    val BorderStrong = Color(0xFFC9CDDA)
    val CategoryAssignment = Color(0xFFC8501A)
    val CategoryClass = Color(0xFF0B6BB0)
    val CategoryEvent = Color(0xFFE5A000)
    val CategoryOther = Color(0xFF6B7280)
    val CategoryPartTime = Color(0xFF0B7A57)
    val CategoryPrivate = Color(0xFFA64D88)
    val Divider = Color(0xFFF0F2F7)
    val Error = Color(0xFFB42318)
    val ErrorContainer = Color(0xFFFDE7E4)
    val ErrorDark = Color(0xFF9B2316)
    val ErrorField = Color(0xFFFFF8F7)
    val OnPrimaryContainer = Color(0xFF8A5A00)
    val Primary = Color(0xFFF5B800)
    val PrimaryContainer = Color(0xFFFFF6D6)
    val SaturdayBlue = Color(0xFF1F4FA8)
    val SegmentBackground = Color(0xFFEBEDF3)
    val Success = Color(0xFF14673A)
    val SuccessContainer = Color(0xFFE3F4EA)
    val SurfaceVariant = Color(0xFFEEF0F4)
    val TextBody = Color(0xFF3A3F4E)
    val TextHint = Color(0xFF9AA1B2)
    val TextPrimary = Color(0xFF1B1F2A)
    val TextSecondary = Color(0xFF5A6072)
    val White = Color(0xFFFFFFFF)

    /** カード・バーの地(white)。 */
    val Surface = White

    // 透明度つき(colors.xml の *_aXX)
    val PrimaryContainerA80 = Color(0x80FFF6D6)
    val TextPrimaryA26 = Color(0x261B1F2A)
    val TextPrimaryA73 = Color(0x731B1F2A)
    val TextPrimaryA80 = Color(0x801B1F2A)
    val TextPrimaryA8C = Color(0x8C1B1F2A)
    val TextPrimaryA99 = Color(0x991B1F2A)
    val TextPrimaryAB2 = Color(0xB21B1F2A)
    val TextPrimaryAB8 = Color(0xB81B1F2A)
    val WhiteABF = Color(0xBFFFFFFF)

    // 名前の無い色(colors.xml の c_xxxxxx)
    val C000000 = Color(0xFF000000)
    val C0B4F85 = Color(0xFF0B4F85)
    val C2F9E5B = Color(0xFF2F9E5B)
    val C5A3A00 = Color(0xFF5A3A00)
    val C5B5F6B = Color(0xFF5B5F6B)
    val C6B4600 = Color(0xFF6B4600)
    val C6B4800 = Color(0xFF6B4800)
    val C7A1C12 = Color(0xFF7A1C12)
    val C7A5200 = Color(0xFF7A5200)
    val C7D3567 = Color(0xFF7D3567)
    val C8A4B00 = Color(0xFF8A4B00)
    val C8F3610 = Color(0xFF8F3610)
    val C9A5B00 = Color(0xFF9A5B00)
    val CAEB3BE = Color(0xFFAEB3BE)
    val CB9C7B0 = Color(0xFFB9C7B0)
    val CBFCFD9 = Color(0xFFBFCFD9)
    val CBFD3E6 = Color(0xFFBFD3E6)
    val CBFDDF5 = Color(0xFFBFDDF5)
    val CBFE6CD = Color(0xFFBFE6CD)
    val CC7C0D8 = Color(0xFFC7C0D8)
    val CC9D8C5 = Color(0xFFC9D8C5)
    val CCFDCE8 = Color(0xFFCFDCE8)
    val CD3E4F2 = Color(0xFFD3E4F2)
    val CD5D8DF = Color(0xFFD5D8DF)
    val CD5D9E3 = Color(0xFFD5D9E3)
    val CD93A26 = Color(0xFFD93A26)
    val CD9CBE3 = Color(0xFFD9CBE3)
    val CDCE6C9 = Color(0xFFDCE6C9)
    val CDDE0E8 = Color(0xFFDDE0E8)
    val CE3F0FA = Color(0xFFE3F0FA)
    val CE5D3B3 = Color(0xFFE5D3B3)
    val CE6C9CF = Color(0xFFE6C9CF)
    val CE8C4B8 = Color(0xFFE8C4B8)
    val CE9ECF3 = Color(0xFFE9ECF3)
    val CEAF4FC = Color(0xFFEAF4FC)
    val CEEDFB8 = Color(0xFFEEDFB8)
    val CF0CDBF = Color(0xFFF0CDBF)
    val CF2D7A6 = Color(0xFFF2D7A6)
    val CF3E0C6 = Color(0xFFF3E0C6)
    val CF5C2BC = Color(0xFFF5C2BC)
    val CF5D77A = Color(0xFFF5D77A)
    val CF6CFC9 = Color(0xFFF6CFC9)
    val CF7E6F1 = Color(0xFFF7E6F1)
    val CFAFBFC = Color(0xFFFAFBFC)
    val CFBBDB5 = Color(0xFFFBBDB5)
    val CFBE9E0 = Color(0xFFFBE9E0)
    val CFDF3F1 = Color(0xFFFDF3F1)
    val CFFE58A = Color(0xFFFFE58A)
    val CFFE98A = Color(0xFFFFE98A)
    val CFFE9C7 = Color(0xFFFFE9C7)
    val CFFF0B8 = Color(0xFFFFF0B8)
    val CFFF0BF = Color(0xFFFFF0BF)
    val CFFF1DC = Color(0xFFFFF1DC)
    val CFFF3D1 = Color(0xFFFFF3D1)
    val CFFFBEB = Color(0xFFFFFBEB)

    // 既存画面で使っている別名(中身は上の色と同じ)
    /** 削除確認などの淡い赤の地(c_fdf3f1)。 */
    val ErrorSurface = CFDF3F1

    /** 淡い赤の地の上の濃い赤文字(c_7a1c12)。 */
    val ErrorTextDark = C7A1C12

    /** 動画枠の地(デザインに動画枠の色が無いので文字色の濃色を使う)。 */
    val VideoBackground = TextPrimary
}

/** dimens.xml の文字サイズ(1px = 1sp)。 */
object KamattaTextSize {
    val T9: TextUnit = 9.sp
    val T10: TextUnit = 10.sp
    val T11: TextUnit = 11.sp
    val T12: TextUnit = 12.sp
    val T13: TextUnit = 13.sp
    val T14: TextUnit = 14.sp
    val T15: TextUnit = 15.sp
    val T16: TextUnit = 16.sp
    val T17: TextUnit = 17.sp
    val T18: TextUnit = 18.sp
    val T19: TextUnit = 19.sp
    val T20: TextUnit = 20.sp
    val T24: TextUnit = 24.sp
}

private val KamattaColorScheme = lightColorScheme(
    primary = KamattaColors.Primary,
    onPrimary = KamattaColors.TextPrimary,
    primaryContainer = KamattaColors.PrimaryContainer,
    onPrimaryContainer = KamattaColors.OnPrimaryContainer,
    secondary = KamattaColors.OnPrimaryContainer,
    onSecondary = KamattaColors.White,
    secondaryContainer = KamattaColors.PrimaryContainer,
    onSecondaryContainer = KamattaColors.OnPrimaryContainer,
    background = KamattaColors.Background,
    onBackground = KamattaColors.TextPrimary,
    surface = KamattaColors.Surface,
    onSurface = KamattaColors.TextPrimary,
    surfaceVariant = KamattaColors.SurfaceVariant,
    onSurfaceVariant = KamattaColors.TextSecondary,
    surfaceContainerLowest = KamattaColors.White,
    surfaceContainerLow = KamattaColors.White,
    surfaceContainer = KamattaColors.White,
    surfaceContainerHigh = KamattaColors.White,
    surfaceContainerHighest = KamattaColors.SurfaceVariant,
    outline = KamattaColors.BorderStrong,
    outlineVariant = KamattaColors.Border,
    error = KamattaColors.Error,
    onError = KamattaColors.White,
    errorContainer = KamattaColors.ErrorContainer,
    onErrorContainer = KamattaColors.ErrorDark,
    scrim = KamattaColors.TextPrimaryA8C,
)

/**
 * デザインのフォント Noto Sans JP(400 / 700。ADR-0104)。
 * Android の TextView と同じく字間 0・行の高さはフォントなりにするため、Material3 の既定の行の高さと字間を外す。
 */
@Composable
private fun kamattaTypography(): Typography {
    val regular = Font(Res.font.noto_sans_jp_regular, FontWeight.Normal)
    val bold = Font(Res.font.noto_sans_jp_bold, FontWeight.Bold)
    return remember(regular, bold) {
        val family = FontFamily(regular, bold)
        val base = Typography()
        fun TextStyle.design(): TextStyle = copy(
            fontFamily = family,
            letterSpacing = 0.sp,
            lineHeight = TextUnit.Unspecified,
        )
        Typography(
            displayLarge = base.displayLarge.design(),
            displayMedium = base.displayMedium.design(),
            displaySmall = base.displaySmall.design(),
            headlineLarge = base.headlineLarge.design(),
            headlineMedium = base.headlineMedium.design(),
            headlineSmall = base.headlineSmall.design(),
            titleLarge = base.titleLarge.design(),
            titleMedium = base.titleMedium.design(),
            titleSmall = base.titleSmall.design(),
            // Text の既定(LocalTextStyle)は bodyLarge。デザインの本文 14sp・文字色 text_primary に合わせる
            bodyLarge = base.bodyLarge.design().copy(fontSize = KamattaTextSize.T14),
            bodyMedium = base.bodyMedium.design(),
            bodySmall = base.bodySmall.design(),
            labelLarge = base.labelLarge.design(),
            labelMedium = base.labelMedium.design(),
            labelSmall = base.labelSmall.design(),
        )
    }
}

@Composable
fun KamattaTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = KamattaColorScheme,
        typography = kamattaTypography(),
        content = content,
    )
}
