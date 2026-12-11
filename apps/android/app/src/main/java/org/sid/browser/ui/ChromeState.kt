package org.sid.browser.ui

import android.content.Context
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

/** The person's choices about the bars and what they closed on the new tab page, kept in the app's own preferences file. */
internal class ChromePrefs private constructor(context: Context) {
    private val preferences = context.getSharedPreferences("chrome", Context.MODE_PRIVATE)

    /** The address bar sits above the page instead of above the toolbar at the bottom. */
    var barOnTop by mutableStateOf(preferences.getBoolean(KEY_TOP, false))
        private set

    /** The bars slide away while the page is read and come back when it is scrolled up. */
    var hideOnScroll by mutableStateOf(preferences.getBoolean(KEY_HIDE, true))
        private set

    /** The gesture tip card of the new tab page was closed. */
    var gestureTipHidden by mutableStateOf(preferences.getBoolean(KEY_TIP, false))
        private set

    fun chooseBarOnTop(value: Boolean) {
        barOnTop = value
        preferences.edit().putBoolean(KEY_TOP, value).apply()
    }

    fun chooseHideOnScroll(value: Boolean) {
        hideOnScroll = value
        preferences.edit().putBoolean(KEY_HIDE, value).apply()
    }

    fun hideGestureTip() {
        gestureTipHidden = true
        preferences.edit().putBoolean(KEY_TIP, true).apply()
    }

    companion object {
        private const val KEY_TOP = "bar_top"
        private const val KEY_HIDE = "hide_on_scroll"
        private const val KEY_TIP = "gesture_tip_hidden"

        @Volatile
        private var instance: ChromePrefs? = null

        fun of(context: Context): ChromePrefs = instance ?: synchronized(this) {
            instance ?: ChromePrefs(context.applicationContext).also { made -> instance = made }
        }
    }
}

/** A short message over the page with at most one action, for example "Tab closed · Undo". */
internal class ChromeToast(val text: String, val actionLabel: String?, val action: (() -> Unit)?)

/** What the bars are doing: slid away while the page is read, and the message shown over the page. */
internal class ChromeState {
    var collapsed by mutableStateOf(false)
        private set
    var toast by mutableStateOf<ChromeToast?>(null)
        private set

    /** How far the page has moved the same way since it last turned, in pixels. */
    private var travelled = 0f

    /** Scrolling caused by the bars moving (the page gets taller or shorter) is not read as the person's. */
    private var holdUntil = 0L

    /**
     * The page scrolled from [previousY] to [y]. Down by more than 30 dp hides the bars, up by more than 18 dp
     * shows them; the top and the end of the page always show them.
     */
    fun scrolled(y: Int, previousY: Int, viewport: Int, content: Int, density: Float) {
        if (SystemClock.uptimeMillis() < holdUntil) return
        val delta = y - previousY
        if (delta == 0) return
        val atEnd = y + viewport >= content - 4 * density
        if (y <= 6 * density || atEnd) {
            travelled = 0f
            set(false)
            return
        }
        if ((delta > 0) != (travelled > 0f)) travelled = 0f
        travelled += delta
        if (travelled > 30 * density) set(true) else if (travelled < -18 * density) set(false)
    }

    /** Shows the bars (a page was opened, the address is being typed, the little pill was tapped). */
    fun reveal() {
        travelled = 0f
        set(false)
    }

    private fun set(value: Boolean) {
        if (collapsed == value) return
        collapsed = value
        holdUntil = SystemClock.uptimeMillis() + HOLD_MS
    }

    fun showToast(text: String, actionLabel: String? = null, action: (() -> Unit)? = null) {
        toast = ChromeToast(text, actionLabel, action)
    }

    fun dismissToast(shown: ChromeToast) {
        if (toast === shown) toast = null
    }

    private companion object {
        const val HOLD_MS = 450L
    }
}
