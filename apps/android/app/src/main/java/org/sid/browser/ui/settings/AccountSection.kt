package org.sid.browser.ui.settings

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.sid.browser.AccountUiState
import org.sid.browser.AndroidAccount
import org.sid.browser.BrowserStore
import org.sid.browser.LibrarySyncCollection
import org.sid.browser.R
import org.sid.browser.ui.sid
import uniffi.sid_mobile.SyncException
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.isWebPage

/** The Sid account: signing in, what is synced, the tabs received from other devices. Not shown in a private tab. */
@Composable
internal fun AccountSection(store: BrowserStore) {
    if (store.state.privateMode) return
    val account = store.account ?: return
    val state by account.state.collectAsState()
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf(false) }
    var recovery by remember { mutableStateOf<String?>(null) }
    var recoveryOpen by remember { mutableStateOf(false) }
    val run: (suspend () -> Unit) -> Unit = { operation ->
        if (!busy) {
            busy = true
            error = false
            scope.launch {
                try {
                    operation()
                } catch (_: SyncException) {
                    error = true
                } finally {
                    busy = false
                }
            }
        }
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { allowed ->
        if (allowed) scope.launch { withContext(Dispatchers.IO) { account.notifications(true) } }
    }

    if (state.email == null) {
        SignInForm(state.server.orEmpty(), busy) { action, server, email, password, key ->
            run {
                val created = withContext(Dispatchers.IO) {
                    when (action) {
                        AccountAction.SignIn -> account.signIn(server, email, password).let { null }
                        AccountAction.Register -> account.register(server, email, password)
                        AccountAction.Recover -> account.recover(server, email, key, password).let { null }
                    }
                }
                recovery = created
                recoveryOpen = created != null
                store.syncAccountNow()
            }
        }
    } else {
        SignedIn(
            state = state,
            account = account,
            store = store,
            busy = busy,
            run = run,
            onNotifications = { enabled ->
                if (enabled && Build.VERSION.SDK_INT >= 33) {
                    permission.launch(Manifest.permission.POST_NOTIFICATIONS)
                } else {
                    run { withContext(Dispatchers.IO) { account.notifications(enabled) } }
                }
            },
        )
    }
    if (error) SettingsNote(stringResource(R.string.sync_account_failed), color = sid.danger)
    RecoveryKeySheet(
        visible = recoveryOpen,
        key = recovery.orEmpty(),
        onSaved = { recoveryOpen = false },
        onCopy = { store.actions.copyText(it) },
        onGone = { recovery = null },
    )
}

/** What a signed-in account shows: who it is, what is synced, the two things to do, and the tabs received. */
@Composable
private fun SignedIn(
    state: AccountUiState,
    account: AndroidAccount,
    store: BrowserStore,
    busy: Boolean,
    run: (suspend () -> Unit) -> Unit,
    onNotifications: (Boolean) -> Unit,
) {
    SettingsGroup {
        SettingsCard {
            SettingsRow(title = state.email.orEmpty(), summary = state.server)
        }
    }
    SettingsGroup {
        SettingsCard {
            SettingsSwitchRow(
                title = stringResource(R.string.sync_share_tabs),
                summary = stringResource(R.string.sync_share_tabs_detail),
                checked = state.sharedTabs,
                enabled = !busy,
                onCheckedChange = { enabled ->
                    run {
                        withContext(Dispatchers.IO) { account.shareTabs(enabled) }
                        store.syncAccountNow()
                    }
                },
            )
            LibrarySyncCollection.entries.forEach { collection ->
                SettingsSwitchRow(
                    title = stringResource(collection.title),
                    summary = null,
                    checked = collection in state.libraryCollections,
                    enabled = !busy,
                    onCheckedChange = { enabled ->
                        run {
                            withContext(Dispatchers.IO) { account.syncCollection(collection, enabled) }
                            if (enabled) store.syncAccountNow()
                        }
                    },
                )
            }
            SettingsSwitchRow(
                title = stringResource(R.string.sync_received_notifications),
                summary = null,
                checked = state.notifications,
                enabled = !busy,
                onCheckedChange = onNotifications,
            )
        }
    }
    SettingsGroup {
        SettingsCard {
            SettingsRow(
                title = stringResource(R.string.sync_now),
                icon = "reload",
                enabled = !busy,
                onClick = { run { store.syncAccountNow() } },
            )
            SettingsRow(
                title = stringResource(R.string.sync_sign_out),
                icon = "lock",
                enabled = !busy,
                onClick = { run { withContext(Dispatchers.IO) { account.signOut() } } },
            )
        }
    }
    val pages = state.received.filter { isWebPage(it.address) }
    SettingsGroup(stringResource(R.string.sync_received_title)) {
        if (state.received.isEmpty()) SettingsNote(stringResource(R.string.sync_received_empty))
        if (pages.isNotEmpty()) {
            SettingsCard {
                pages.forEach { tab ->
                    key(tab.id) {
                        SettingsRow(
                            title = tab.title.ifBlank { displayHost(tab.address) },
                            summary = displayHost(tab.address),
                            enabled = !busy,
                            onClick = {
                                if (!busy && !store.state.privateMode && isWebPage(tab.address)) {
                                    store.openTab(tab.address, inPrivate = false)
                                    run { withContext(Dispatchers.IO) { account.acknowledge(tab.id) } }
                                }
                            },
                            trailing = {
                                SettingsChip(
                                    text = stringResource(R.string.sync_dismiss_received),
                                    onClick = { run { withContext(Dispatchers.IO) { account.acknowledge(tab.id) } } },
                                    enabled = !busy,
                                )
                            },
                        )
                    }
                }
            }
        }
    }
}

/**
 * The recovery key of a new account, on a sheet that only its own buttons close: the key is shown once. `onGone` runs
 * when the sheet has left, so the key is not kept longer than it is shown.
 */
@Composable
private fun RecoveryKeySheet(
    visible: Boolean,
    key: String,
    onSaved: () -> Unit,
    onCopy: (String) -> Unit,
    onGone: () -> Unit,
) {
    SettingsSheet(visible = visible, onDismiss = {}, dismissible = false, onClosed = onGone) {
        SettingsSheetText(
            title = stringResource(R.string.sync_recovery_key),
            message = stringResource(R.string.sync_recovery_keep),
        )
        SettingsText(
            text = key,
            modifier = Modifier
                .padding(top = 10.dp)
                .fillMaxWidth()
                .background(sid.wash, RoundedCornerShape(18.dp))
                .padding(horizontal = 16.dp, vertical = 14.dp),
            size = 13f,
            lineHeight = 1.55f,
            monospace = true,
        )
        SettingsSheetButtons(
            confirm = stringResource(R.string.sync_recovery_saved),
            onConfirm = onSaved,
            onSecondary = { onCopy(key) },
            secondary = stringResource(R.string.sync_copy_key),
        )
    }
}
