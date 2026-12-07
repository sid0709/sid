package org.sid.browser.ui

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import uniffi.sid_mobile.MobileTheme

/** Whether the app draws dark: the person's choice, or the system's for [MobileTheme.SYSTEM]. */
@Composable
internal fun isDarkFor(theme: MobileTheme): Boolean = when (theme) {
    MobileTheme.SYSTEM -> isSystemInDarkTheme()
    MobileTheme.LIGHT -> false
    MobileTheme.DARK -> true
}

/** Material 3 colours: the wallpaper's on Android 12 and later, fixed ones before. */
@Composable
internal fun SidTheme(dark: Boolean, content: @Composable () -> Unit) {
    val context = LocalContext.current
    val colors = when {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
            if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        dark -> darkColorScheme()
        else -> lightColorScheme()
    }
    MaterialTheme(colorScheme = colors, content = content)
}
