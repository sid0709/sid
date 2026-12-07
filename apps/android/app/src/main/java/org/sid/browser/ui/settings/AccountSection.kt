package org.sid.browser.ui.settings

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.sid.browser.BrowserStore
import org.sid.browser.LibrarySyncCollection
import org.sid.browser.R
import uniffi.sid_mobile.SyncException
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.isWebPage

private enum class Action { SignIn, Register, Recover }

@Composable
internal fun AccountSection(store: BrowserStore) {
    if (store.state.privateMode) return
    val account = store.account ?: return
    val state by account.state.collectAsState()
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf(false) }
    var recovery by remember { mutableStateOf<String?>(null) }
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
                recovery = withContext(Dispatchers.IO) {
                    when (action) {
                        Action.SignIn -> account.signIn(server, email, password).let { null }
                        Action.Register -> account.register(server, email, password)
                        Action.Recover -> account.recover(server, email, key, password).let { null }
                    }
                }
                store.syncAccountNow()
            }
        }
    } else {
        SettingsHeading(state.email.orEmpty())
        state.server?.let { SettingsNote(it) }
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
            onCheckedChange = { enabled ->
                if (enabled && Build.VERSION.SDK_INT >= 33) {
                    permission.launch(Manifest.permission.POST_NOTIFICATIONS)
                } else {
                    run { withContext(Dispatchers.IO) { account.notifications(enabled) } }
                }
            },
        )
        Row(Modifier.padding(horizontal = 8.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            TextButton(enabled = !busy, onClick = { run { store.syncAccountNow() } }) {
                Text(stringResource(R.string.sync_now))
            }
            TextButton(enabled = !busy, onClick = { run { withContext(Dispatchers.IO) { account.signOut() } } }) {
                Text(stringResource(R.string.sync_sign_out))
            }
        }

        SettingsHeading(stringResource(R.string.sync_received_title))
        if (state.received.isEmpty()) SettingsNote(stringResource(R.string.sync_received_empty))
        state.received.forEach { tab ->
            if (isWebPage(tab.address)) {
                SettingsEntryRow(
                    title = tab.title.ifBlank { displayHost(tab.address) },
                    summary = displayHost(tab.address),
                    onClick = {
                        if (!busy && !store.state.privateMode && isWebPage(tab.address)) {
                            store.openTab(tab.address, inPrivate = false)
                            run { withContext(Dispatchers.IO) { account.acknowledge(tab.id) } }
                        }
                    },
                )
                TextButton(
                    enabled = !busy,
                    onClick = { run { withContext(Dispatchers.IO) { account.acknowledge(tab.id) } } },
                    modifier = Modifier.padding(horizontal = 8.dp),
                ) { Text(stringResource(R.string.sync_dismiss_received)) }
            }
        }
    }
    if (error) SettingsNote(stringResource(R.string.sync_account_failed))
    recovery?.let { key ->
        AlertDialog(
            onDismissRequest = {},
            title = { Text(stringResource(R.string.sync_recovery_key)) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(stringResource(R.string.sync_recovery_keep))
                    Text(key, style = MaterialTheme.typography.bodyLarge)
                }
            },
            confirmButton = {
                TextButton(onClick = { recovery = null }) { Text(stringResource(R.string.sync_recovery_saved)) }
            },
            dismissButton = {
                TextButton(onClick = { store.actions.copyText(key) }) { Text(stringResource(R.string.sync_copy_key)) }
            },
        )
    }
}

@Composable
private fun SignInForm(
    defaultServer: String,
    busy: Boolean,
    onSubmit: (Action, String, String, String, String) -> Unit,
) {
    var server by remember(defaultServer) { mutableStateOf(defaultServer) }
    var email by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var key by remember { mutableStateOf("") }
    var action by remember { mutableStateOf(Action.SignIn) }
    val submit = {
        val suppliedPassword = password
        val suppliedKey = key.trim()
        password = ""
        key = ""
        onSubmit(action, server.trim(), email.trim(), suppliedPassword, suppliedKey)
    }
    Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedTextField(
            value = server, onValueChange = { server = it }, enabled = !busy,
            label = { Text(stringResource(R.string.sync_server)) }, singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri), modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = email, onValueChange = { email = it }, enabled = !busy,
            label = { Text(stringResource(R.string.sync_email)) }, singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email), modifier = Modifier.fillMaxWidth(),
        )
        if (action == Action.Recover) {
            OutlinedTextField(
                value = key, onValueChange = { key = it }, enabled = !busy,
                label = { Text(stringResource(R.string.sync_recovery_key)) }, singleLine = true,
                visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth(),
            )
        }
        OutlinedTextField(
            value = password, onValueChange = { password = it }, enabled = !busy,
            label = { Text(stringResource(if (action == Action.Recover) R.string.sync_new_password else R.string.sync_password)) },
            singleLine = true, visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password), modifier = Modifier.fillMaxWidth(),
        )
        val ready = !busy && server.isNotBlank() && email.isNotBlank() && password.isNotEmpty() &&
            (action != Action.Recover || key.isNotBlank())
        Button(onClick = submit, enabled = ready) {
            Text(stringResource(when (action) {
                Action.SignIn -> R.string.sync_sign_in
                Action.Register -> R.string.sync_create_account
                Action.Recover -> R.string.sync_recover_account
            }))
        }
        if (action == Action.SignIn) {
            TextButton(onClick = { action = Action.Register }, enabled = !busy) {
                Text(stringResource(R.string.sync_create_account))
            }
            TextButton(onClick = { action = Action.Recover }, enabled = !busy) {
                Text(stringResource(R.string.sync_recover_account))
            }
        } else {
            TextButton(onClick = {
                action = Action.SignIn
                key = ""
            }, enabled = !busy) {
                Text(stringResource(R.string.sync_sign_in))
            }
        }
    }
}
