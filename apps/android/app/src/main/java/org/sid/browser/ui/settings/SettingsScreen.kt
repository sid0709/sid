package org.sid.browser.ui.settings

import androidx.activity.compose.BackHandler
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.MobileSettings
import uniffi.sid_mobile.searchEngines

/** The pages of Settings, in the order they are listed. */
internal enum class SettingsSection(@StringRes val title: Int) {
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
 * Settings. On a narrow screen the list of pages is replaced by the page that is opened (the back
 * arrow returns to the list first, then leaves); from 600 dp wide the list stays at the left and the
 * page is shown beside it.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun SettingsScreen(store: BrowserStore, onBack: () -> Unit, openAccount: Boolean = false) {
    val wide = LocalConfiguration.current.screenWidthDp >= 600
    val showAccount = store.account != null && !store.state.privateMode
    var openName by rememberSaveable(openAccount) {
        mutableStateOf(if (openAccount && showAccount) SettingsSection.Account.name else null)
    }
    val snackbar = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()
    val showMessage: (String) -> Unit = { text -> scope.launch { snackbar.showSnackbar(text) } }
    val open = SettingsSection.entries.firstOrNull {
        it.name == openName && (it != SettingsSection.Account || showAccount)
    }
    val inSection = !wide && open != null

    BackHandler(enabled = inSection) { openName = null }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Text(stringResource(if (!wide && open != null) open.title else R.string.settings_title))
                },
                navigationIcon = {
                    IconButton(
                        onClick = {
                            if (inSection) {
                                openName = null
                            } else {
                                onBack()
                            }
                        },
                    ) {
                        Icon(
                            Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = stringResource(R.string.common_back),
                        )
                    }
                },
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
    ) { padding ->
        Box(Modifier.fillMaxSize().padding(padding)) {
            val onOpen: (SettingsSection) -> Unit = { section -> openName = section.name }
            if (wide) {
                TwoPane(store, open ?: SettingsSection.Search, onOpen, showMessage)
            } else {
                SinglePane(store, open, onOpen, showMessage)
            }
        }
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
        Column(
            modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Column(Modifier.widthIn(max = 720.dp).fillMaxWidth()) {
                if (open == null) {
                    SectionList(store = store, selected = null, inPane = false, onOpen = onOpen)
                } else {
                    SectionContent(open, store, onOpen, showMessage)
                }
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
        Column(Modifier.width(280.dp).fillMaxHeight().verticalScroll(rememberScrollState())) {
            SectionList(store = store, selected = shown, inPane = true, onOpen = onOpen)
        }
        VerticalDivider()
        key(shown) {
            Column(Modifier.weight(1f).fillMaxHeight().verticalScroll(rememberScrollState())) {
                Column(Modifier.widthIn(max = 720.dp).fillMaxWidth()) {
                    Text(
                        text = stringResource(shown.title),
                        style = MaterialTheme.typography.headlineSmall,
                        modifier = Modifier
                            .padding(horizontal = 16.dp, vertical = 12.dp)
                            .semantics { heading() },
                    )
                    SectionContent(shown, store, onOpen, showMessage)
                }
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
    Column {
        val showAccount = store.account != null && !store.state.privateMode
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
