package org.sid.browser.ui.settings

import androidx.activity.compose.BackHandler
import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.sid
import uniffi.sid_mobile.MobileSettings
import uniffi.sid_mobile.searchEngines

/** The pages of Settings, in the order they are listed. */
internal enum class SettingsSection(@param:StringRes val title: Int) {
    Search(R.string.settings_section_search),
    Account(R.string.sync_account),
    Appearance(R.string.settings_section_appearance),
    Privacy(R.string.settings_section_privacy),
    Shields(R.string.settings_section_shields),
    Permissions(R.string.settings_section_permissions),
    DefaultBrowser(R.string.settings_section_default_browser),
    About(R.string.settings_section_about),
}

/**
 * Settings, drawn as the design's settings sheet: a page on the background colour with the title and a close button
 * on top and the pages as rows on a card. On a narrow screen the list of pages is replaced by the page that is opened
 * (the back button returns to the list first, then leaves); from 600 dp wide the list stays at the left and the page
 * is shown beside it.
 */
@Composable
internal fun SettingsScreen(store: BrowserStore, onBack: () -> Unit, openAccount: Boolean = false) {
    val wide = LocalConfiguration.current.screenWidthDp >= 600
    val showAccount = store.account != null && !store.state.privateMode
    var openName by rememberSaveable(openAccount) {
        mutableStateOf(if (openAccount && showAccount) SettingsSection.Account.name else null)
    }
    var message by remember { mutableStateOf<SettingsMessage?>(null) }
    val showMessage: (String) -> Unit = { text -> message = SettingsMessage(text) }
    val open = SettingsSection.entries.firstOrNull {
        it.name == openName && (it != SettingsSection.Account || showAccount)
    }
    val inSection = !wide && open != null

    BackHandler(enabled = inSection) { openName = null }

    Box(Modifier.fillMaxSize().background(sid.bg)) {
        Column(Modifier.fillMaxSize().imePadding()) {
            if (inSection) {
                SettingsHeader(
                    title = stringResource(open.title),
                    leading = {
                        SettingsRoundButton("back", stringResource(R.string.common_back), onClick = { openName = null })
                    },
                )
            } else {
                SettingsHeader(
                    title = stringResource(R.string.settings_title),
                    actions = { SettingsRoundButton("x", stringResource(R.string.common_close), onClick = onBack) },
                )
            }
            Box(Modifier.weight(1f)) {
                val onOpen: (SettingsSection) -> Unit = { section -> openName = section.name }
                if (wide) {
                    TwoPane(store, open ?: SettingsSection.Search, onOpen, showMessage)
                } else {
                    SinglePane(store, open, onOpen, showMessage)
                }
            }
        }
        SettingsToast(message) { message = null }
    }
}

@Composable
private fun SinglePane(
    store: BrowserStore,
    open: SettingsSection?,
    onOpen: (SettingsSection) -> Unit,
    showMessage: (String) -> Unit,
) {
    key(open) {
        SettingsBody {
            if (open == null) {
                SectionList(store = store, selected = null, inPane = false, onOpen = onOpen)
            } else {
                SectionContent(open, store, onOpen, showMessage)
            }
        }
    }
}

@Composable
private fun TwoPane(
    store: BrowserStore,
    shown: SettingsSection,
    onOpen: (SettingsSection) -> Unit,
    showMessage: (String) -> Unit,
) {
    Row(Modifier.fillMaxSize()) {
        SettingsBody(Modifier.width(320.dp)) {
            SectionList(store = store, selected = shown, inPane = true, onOpen = onOpen)
        }
        Box(Modifier.fillMaxHeight().width(1.dp).background(sid.line))
        key(shown) {
            SettingsBody(Modifier.weight(1f)) {
                SettingsText(
                    text = stringResource(shown.title),
                    modifier = Modifier.padding(start = 8.dp, top = 8.dp, bottom = 14.dp).semantics { heading() },
                    size = 20f,
                    weight = 700,
                    spacing = -.02f,
                )
                SectionContent(shown, store, onOpen, showMessage)
            }
        }
    }
}

/** The list of pages, each with a line saying how it is set now. */
@Composable
private fun SectionList(
    store: BrowserStore,
    selected: SettingsSection?,
    inPane: Boolean,
    onOpen: (SettingsSection) -> Unit,
) {
    val context = LocalContext.current
    val settings = remember(store.settingsVersion) { store.library.settings() }
    val permissionCount = remember(store.libraryVersion) { store.library.sitePermissions().size }
    val engines = remember { searchEngines() }
    val versionName = remember { settingsVersionName(context) }
    val engineName = engines.firstOrNull { it.key == settings.searchEngine }?.name ?: settings.searchEngine
    val showAccount = store.account != null && !store.state.privateMode
    SettingsGroup {
        SettingsCard {
            SettingsSection.entries.filter { it != SettingsSection.Account || showAccount }.forEach { section ->
                SettingsEntryRow(
                    title = stringResource(section.title),
                    summary = sectionSummary(section, store, settings, engineName, permissionCount, versionName),
                    onClick = { onOpen(section) },
                    selected = inPane && section == selected,
                    inPane = inPane,
                )
            }
        }
    }
}

@Composable
private fun sectionSummary(
    section: SettingsSection,
    store: BrowserStore,
    settings: MobileSettings,
    engineName: String,
    permissionCount: Int,
    versionName: String,
): String? = when (section) {
    SettingsSection.Search -> engineName
    SettingsSection.Account -> null
    SettingsSection.Appearance -> stringResource(
        R.string.settings_summary_appearance,
        stringResource(themeLabelRes(settings.theme)),
        settings.textSize.toInt(),
    )
    SettingsSection.Privacy -> stringResource(R.string.settings_summary_privacy)
    SettingsSection.Shields ->
        stringResource(if (store.shields.enabled()) R.string.common_on else R.string.common_off)
    SettingsSection.Permissions ->
        pluralStringResource(R.plurals.settings_summary_permissions, permissionCount, permissionCount)
    SettingsSection.DefaultBrowser -> stringResource(R.string.settings_summary_default_browser)
    SettingsSection.About -> versionName.ifEmpty { null }
}

@Composable
private fun SectionContent(
    section: SettingsSection,
    store: BrowserStore,
    onOpen: (SettingsSection) -> Unit,
    showMessage: (String) -> Unit,
) {
    when (section) {
        SettingsSection.Search -> SearchSection(store)
        SettingsSection.Account -> AccountSection(store)
        SettingsSection.Appearance -> AppearanceSection(store)
        SettingsSection.Privacy -> PrivacySection(
            store = store,
            onOpenPermissions = { onOpen(SettingsSection.Permissions) },
            showMessage = showMessage,
        )
        SettingsSection.Shields -> ShieldsSection(store)
        SettingsSection.Permissions -> PermissionsSection(store)
        SettingsSection.DefaultBrowser -> DefaultBrowserSection()
        SettingsSection.About -> AboutSection()
    }
}
