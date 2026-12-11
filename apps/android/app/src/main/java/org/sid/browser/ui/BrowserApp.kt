package org.sid.browser.ui

import android.view.WindowManager
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.core.view.WindowCompat
import org.sid.browser.BrowserStore

/** The root: the theme the person chose, the system bar icons that fit it, and the private-tab screen lock. */
@Composable
internal fun BrowserApp(store: BrowserStore) {
    val dark = isDarkFor(store.settings.theme)
    val privateMode = store.state.privateMode
    val window = store.activity.window
    SideEffect {
        val controller = WindowCompat.getInsetsController(window, window.decorView)
        controller.isAppearanceLightStatusBars = !(dark || privateMode)
        controller.isAppearanceLightNavigationBars = !(dark || privateMode)
    }
    // A private tab in front hides the app from screenshots and the recent apps list.
    LaunchedEffect(privateMode) {
        if (privateMode) {
            window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
    }
    SidTheme(dark = dark, privateMode = privateMode) { BrowserScreen(store) }
}
