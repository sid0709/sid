package org.sid.browser.ui.settings

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.ChromePrefs
import uniffi.sid_mobile.MobileTheme
import uniffi.sid_mobile.textSizes

/** The words for a theme choice. */
@StringRes
internal fun themeLabelRes(theme: MobileTheme): Int = when (theme) {
    MobileTheme.SYSTEM -> R.string.settings_theme_system
    MobileTheme.LIGHT -> R.string.settings_theme_light
    MobileTheme.DARK -> R.string.settings_theme_dark
}

/** The step of the text size list that is closest to `value`; `value` itself when the list is empty. */
private fun nearestStep(value: UInt, steps: List<UInt>): UInt =
    steps.minByOrNull { abs(it.toInt() - value.toInt()) } ?: value

/** Theme (system, light, dark) and the general text size. */
@Composable
internal fun AppearanceSection(store: BrowserStore) {
    val settings = remember(store.settingsVersion) { store.library.settings() }
    val sizes = remember { textSizes() }
    val selectedSize = nearestStep(settings.textSize, sizes)
    val chrome = ChromePrefs.of(LocalContext.current)
    Column {
        SettingsHeading(stringResource(R.string.settings_theme_heading))
        MobileTheme.entries.forEach { theme ->
            SettingsRadioRow(
                title = stringResource(themeLabelRes(theme)),
                summary = null,
                selected = theme == settings.theme,
                onSelect = { store.applySettings(store.library.settings().copy(theme = theme)) },
            )
        }
        HorizontalDivider(Modifier.padding(vertical = 8.dp))
        SettingsHeading(stringResource(R.string.settings_bar_heading))
        SettingsRadioRow(
            title = stringResource(R.string.settings_bar_bottom),
            summary = null,
            selected = !chrome.barOnTop,
            onSelect = { chrome.chooseBarOnTop(false) },
        )
        SettingsRadioRow(
            title = stringResource(R.string.settings_bar_top),
            summary = null,
            selected = chrome.barOnTop,
            onSelect = { chrome.chooseBarOnTop(true) },
        )
        SettingsSwitchRow(
            title = stringResource(R.string.settings_hide_on_scroll),
            summary = stringResource(R.string.settings_hide_on_scroll_summary),
            checked = chrome.hideOnScroll,
            onCheckedChange = { chrome.chooseHideOnScroll(it) },
        )
        HorizontalDivider(Modifier.padding(vertical = 8.dp))
        SettingsHeading(stringResource(R.string.settings_text_size_heading))
        Text(
            text = stringResource(R.string.settings_text_size_sample),
            fontSize = (16f * selectedSize.toInt() / 100f).sp,
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp),
        )
        sizes.forEach { size ->
            SettingsRadioRow(
                title = stringResource(R.string.settings_text_size_value, size.toInt()),
                summary = null,
                selected = size == selectedSize,
                onSelect = { store.applySettings(store.library.settings().copy(textSize = size)) },
            )
        }
        SettingsNote(stringResource(R.string.settings_text_size_summary))
    }
}
