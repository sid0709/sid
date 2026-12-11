package org.sid.browser.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import uniffi.sid_mobile.MobileTheme

/** Whether the app draws dark: the person's choice, or the system's for [MobileTheme.SYSTEM]. */
@Composable
internal fun isDarkFor(theme: MobileTheme): Boolean = when (theme) {
    MobileTheme.SYSTEM -> isSystemInDarkTheme()
    MobileTheme.LIGHT -> false
    MobileTheme.DARK -> true
}

private fun hex(value: Long) = Color(0xFF000000 or value)

private fun rgba(r: Int, g: Int, b: Int, a: Float) = Color(r, g, b, (a * 255f + .5f).toInt())

/**
 * The colours of the design, one set per look: light, dark, and the purple night of a private tab. The names and the
 * values are those of the design prototype's `tokens.css` (`--bg`, `--wash`, `--pill`, ...); the iOS app has the same.
 */
@Immutable
internal class SidColors(
    val dark: Boolean,
    val isPrivate: Boolean,
    val brand: Color,
    val accent: Color,
    val ink: Color,
    val muted: Color,
    val paper: Color,
    val bg: Color,
    val wash: Color,
    val line: Color,
    /** The bars: translucent in the design, so over the page. */
    val chrome: Color,
    val pill: Color,
    val sheet: Color,
    val card: Color,
    val scrim: Color,
    val onAccent: Color,
    val danger: Color,
    val warn: Color,
    val ok: Color,
) {
    /** [chrome] over [bg]: what the bars look like where nothing can show through them. */
    val chromeSolid: Color get() = chrome.compositeOver(bg)

    /** [pill] over [chromeSolid]: the address pill. */
    val pillSolid: Color get() = pill.compositeOver(chromeSolid)
}

internal val LightSid = SidColors(
    dark = false, isPrivate = false,
    brand = hex(0x5584FB), accent = hex(0x2750D6), ink = hex(0x0E1624), muted = hex(0x586478), paper = hex(0xFFFFFF),
    bg = hex(0xEEF1F7), wash = hex(0xF1F4F9), line = rgba(14, 22, 36, .10f), chrome = rgba(250, 251, 254, .84f),
    pill = rgba(14, 22, 36, .065f), sheet = hex(0xFFFFFF), card = hex(0xFFFFFF), scrim = rgba(8, 14, 26, .44f),
    onAccent = hex(0xFFFFFF), danger = hex(0xC42E1B), warn = hex(0x9A5200), ok = hex(0x157347),
)

internal val DarkSid = SidColors(
    dark = true, isPrivate = false,
    brand = hex(0x5584FB), accent = hex(0x8FADFF), ink = hex(0xE9EDF5), muted = hex(0x9AA6BA), paper = hex(0x121722),
    bg = hex(0x0B0F16), wash = hex(0x1A202D), line = rgba(255, 255, 255, .10f), chrome = rgba(16, 21, 31, .82f),
    pill = rgba(255, 255, 255, .09f), sheet = hex(0x171D2A), card = hex(0x1B2230), scrim = rgba(0, 0, 0, .58f),
    onAccent = hex(0x0B1226), danger = hex(0xFF8B7B), warn = hex(0xF0B35C), ok = hex(0x6BD39B),
)

internal val PrivateSid = SidColors(
    dark = true, isPrivate = true,
    brand = hex(0x5584FB), accent = hex(0xC6B4FF), ink = hex(0xF1ECFF), muted = hex(0xAAA0CB), paper = hex(0x191430),
    bg = hex(0x0F0C18), wash = hex(0x221C3B), line = rgba(190, 170, 255, .18f), chrome = rgba(23, 18, 41, .84f),
    pill = rgba(190, 170, 255, .15f), sheet = hex(0x1E1836), card = hex(0x261F44), scrim = rgba(4, 2, 12, .62f),
    onAccent = hex(0x17102E), danger = hex(0xFF8B7B), warn = hex(0xF0B35C), ok = hex(0x6BD39B),
)

internal val LocalSidColors = staticCompositionLocalOf { LightSid }

/** The colours in force here: `sid.wash`, `sid.ink`, ... */
internal val sid: SidColors
    @Composable @ReadOnlyComposable get() = LocalSidColors.current

/**
 * The look of the app: the design's own colours, not the wallpaper's. Material's components get the same colours
 * through its scheme, so what is not drawn by hand still fits.
 */
@Composable
internal fun SidTheme(dark: Boolean, privateMode: Boolean = false, content: @Composable () -> Unit) {
    val colors = when {
        privateMode -> PrivateSid
        dark -> DarkSid
        else -> LightSid
    }
    val tint = colors.accent.copy(alpha = .16f).compositeOver(colors.paper)
    val scheme = (if (colors.dark) darkColorScheme() else lightColorScheme()).copy(
        primary = colors.accent, onPrimary = colors.onAccent, primaryContainer = tint, onPrimaryContainer = colors.accent,
        inversePrimary = colors.brand,
        secondary = colors.muted, onSecondary = colors.paper, secondaryContainer = colors.wash, onSecondaryContainer = colors.ink,
        tertiary = colors.brand, onTertiary = colors.onAccent, tertiaryContainer = colors.wash, onTertiaryContainer = colors.ink,
        background = colors.bg, onBackground = colors.ink,
        surface = colors.sheet, onSurface = colors.ink, surfaceVariant = colors.wash, onSurfaceVariant = colors.muted,
        surfaceTint = colors.accent, inverseSurface = colors.ink, inverseOnSurface = colors.paper,
        error = colors.danger, onError = colors.paper, errorContainer = colors.wash, onErrorContainer = colors.danger,
        outline = colors.muted, outlineVariant = colors.line, scrim = colors.scrim,
        surfaceBright = colors.paper, surfaceDim = colors.bg,
        surfaceContainerLowest = colors.paper, surfaceContainerLow = colors.bg, surfaceContainer = colors.wash,
        surfaceContainerHigh = colors.card, surfaceContainerHighest = colors.card,
    )
    CompositionLocalProvider(LocalSidColors provides colors) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}
