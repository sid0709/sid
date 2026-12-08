package org.sid.browser.ui.settings

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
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

/** The short words for a theme choice in the segmented control, where "System default" would not fit. */
@StringRes
private fun themeSegmentRes(theme: MobileTheme): Int = when (theme) {
    MobileTheme.SYSTEM -> R.string.settings_ui_theme_system
    MobileTheme.LIGHT -> R.string.settings_theme_light
    MobileTheme.DARK -> R.string.settings_theme_dark
}

/** The step of the text size list that is closest to `value`; `value` itself when the list is empty. */
private fun nearestStep(value: UInt, steps: List<UInt>): UInt =
    steps.minByOrNull { abs(it.toInt() - value.toInt()) } ?: value

/** Theme (system, light, dark), where the address bar sits, whether the bars hide, and the general text size. */
@Composable
internal fun AppearanceSection(store: BrowserStore) {
    val settings = remember(store.settingsVersion) { store.library.settings() }
    val sizes = remember { textSizes() }
    val selectedSize = nearestStep(settings.textSize, sizes)
    val chrome = ChromePrefs.of(LocalContext.current)
    val themes = MobileTheme.entries.map { theme -> theme to stringResource(themeSegmentRes(theme)) }
    SettingsGroup(stringResource(R.string.settings_theme_heading)) {
        SettingsSegmented(
            options = themes,
            selected = settings.theme,
            onSelect = { theme -> store.applySettings(store.library.settings().copy(theme = theme)) },
        )
    }
    SettingsGroup(stringResource(R.string.settings_ui_bar_heading)) {
        SettingsBarPicker(
            onTop = chrome.barOnTop,
            onChange = { onTop -> chrome.chooseBarOnTop(onTop) },
            bottomLabel = stringResource(R.string.settings_ui_bar_bottom),
            topLabel = stringResource(R.string.settings_ui_bar_top),
        )
        SettingsNote(stringResource(R.string.settings_ui_bar_hint))
    }
    SettingsGroup(stringResource(R.string.settings_ui_screen_heading)) {
        SettingsCard {
            SettingsSwitchRow(
                title = stringResource(R.string.settings_hide_on_scroll),
                summary = stringResource(R.string.settings_hide_on_scroll_summary),
                checked = chrome.hideOnScroll,
                onCheckedChange = { chrome.chooseHideOnScroll(it) },
            )
        }
    }
    SettingsGroup(stringResource(R.string.settings_text_size_heading)) {
        val index = sizes.indexOf(selectedSize)
        val apply: (UInt) -> Unit = { size -> store.applySettings(store.library.settings().copy(textSize = size)) }
        SettingsCard {
            SettingsStaticRow(minHeight = 58.dp) {
                SettingsText(
                    text = stringResource(R.string.settings_ui_text_size_default),
                    modifier = Modifier.weight(1f),
                    size = 15.5f,
                )
                SettingsStepper(
                    value = stringResource(R.string.settings_text_size_value, selectedSize.toInt()),
                    smallerLabel = stringResource(R.string.settings_ui_step_smaller),
                    smallerDescription = stringResource(R.string.settings_ui_text_smaller),
                    onSmaller = if (index > 0) ({ apply(sizes[index - 1]) }) else null,
                    largerLabel = stringResource(R.string.settings_ui_step_larger),
                    largerDescription = stringResource(R.string.settings_ui_text_larger),
                    onLarger = if (index in 0 until sizes.lastIndex) ({ apply(sizes[index + 1]) }) else null,
                )
            }
            SettingsStaticRow {
                SettingsText(
                    text = stringResource(R.string.settings_text_size_sample),
                    size = 16f * selectedSize.toInt() / 100f,
                )
            }
        }
        SettingsNote(stringResource(R.string.settings_text_size_summary))
    }
}
