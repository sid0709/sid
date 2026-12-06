package org.sid.browser.ui.settings

import android.widget.Toast
import androidx.annotation.StringRes
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.MobileDevice
import uniffi.sid_mobile.SyncException
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.isWebPage

private sealed interface DevicesState {
    data object Loading : DevicesState
    data object SignedOut : DevicesState
    data class Ready(val devices: List<MobileDevice>) : DevicesState
}

private enum class SendResult { Sent, NotSignedIn, Unavailable, Failed }

/** The devices a page can be sent to; read off the main thread. */
private fun readDevices(store: BrowserStore): DevicesState =
    try {
        if (store.account?.privateMode == false && store.sync.signedIn()) {
            DevicesState.Ready(store.sync.devices())
        } else {
            DevicesState.SignedOut
        }
    } catch (error: Exception) {
        DevicesState.Ready(emptyList())
    }

/** Sends the page. The bridge reports a refusal as a [SyncException]; its text is never shown. */
private fun sendTo(store: BrowserStore, deviceId: String, title: String, address: String): SendResult =
    try {
        if (store.account?.privateMode != false || !isWebPage(address)) throw SyncException.Unavailable()
        store.sync.sendTab(deviceId, title, address)
        SendResult.Sent
    } catch (error: SyncException) {
        when (error) {
            is SyncException.NotSignedIn -> SendResult.NotSignedIn
            is SyncException.Unavailable -> SendResult.Unavailable
            else -> SendResult.Failed
        }
    }

private fun kindLabel(kind: String): Int? = when (kind) {
    "phone" -> R.string.sync_device_kind_phone
    "tablet" -> R.string.sync_device_kind_tablet
    "desktop" -> R.string.sync_device_kind_desktop
    else -> null
}

@StringRes
private fun failureText(result: SendResult): Int = when (result) {
    SendResult.NotSignedIn -> R.string.sync_send_error_not_signed_in
    SendResult.Unavailable -> R.string.sync_send_error_unavailable
    else -> R.string.sync_send_error_failed
}

/** "Send to device": pick one of the person's other devices and send it the page. Only when sync is on. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun SendToDeviceSheet(store: BrowserStore, title: String, address: String, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val devices by produceState<DevicesState>(DevicesState.Loading, store) {
        value = withContext(Dispatchers.IO) { readDevices(store) }
    }
    var sendingTo by remember { mutableStateOf<String?>(null) }
    var failure by remember { mutableStateOf<SendResult?>(null) }

    val send: (MobileDevice) -> Unit = { device ->
        if (sendingTo == null) {
            sendingTo = device.id
            failure = null
            val sentName = device.name.ifEmpty { context.getString(R.string.sync_device_unknown_name) }
            val sentMessage = context.getString(R.string.sync_send_done, sentName)
            scope.launch {
                val result = withContext(Dispatchers.IO) { sendTo(store, device.id, title, address) }
                sendingTo = null
                if (result == SendResult.Sent) {
                    Toast.makeText(context, sentMessage, Toast.LENGTH_SHORT).show()
                    onDismiss()
                } else {
                    failure = result
                }
            }
        }
    }

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(Modifier.fillMaxWidth().padding(bottom = 24.dp)) {
            Text(
                text = stringResource(R.string.sync_send_title),
                style = MaterialTheme.typography.titleLarge,
                modifier = Modifier
                    .padding(horizontal = 16.dp, vertical = 8.dp)
                    .semantics { heading() },
            )
            Text(
                text = title.ifEmpty { displayHost(address).ifEmpty { address } },
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.padding(horizontal = 16.dp),
            )
            when (val state = devices) {
                DevicesState.Loading -> Box(
                    Modifier.fillMaxWidth().padding(24.dp),
                    contentAlignment = Alignment.Center,
                ) { CircularProgressIndicator() }
                DevicesState.SignedOut -> Explanation(stringResource(R.string.sync_send_not_signed_in))
                is DevicesState.Ready ->
                    if (state.devices.isEmpty()) {
                        Explanation(stringResource(R.string.sync_send_no_devices))
                    } else {
                        state.devices.forEach { device ->
                            DeviceRow(
                                device = device,
                                sending = sendingTo == device.id,
                                enabled = sendingTo == null,
                                onClick = { send(device) },
                            )
                        }
                    }
            }
            failure?.let { result ->
                Text(
                    text = stringResource(failureText(result)),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.error,
                    modifier = Modifier
                        .padding(horizontal = 16.dp, vertical = 8.dp)
                        .semantics { liveRegion = LiveRegionMode.Polite },
                )
            }
        }
    }
}

@Composable
private fun Explanation(text: String) {
    Text(
        text = text,
        style = MaterialTheme.typography.bodyLarge,
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 16.dp),
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DeviceRow(device: MobileDevice, sending: Boolean, enabled: Boolean, onClick: () -> Unit) {
    val kind = kindLabel(device.kind)
    val unknownName = stringResource(R.string.sync_device_unknown_name)
    val name = device.name.ifEmpty { unknownName }
    val kindText: @Composable () -> Unit = { if (kind != null) Text(stringResource(kind)) }
    val progress: @Composable () -> Unit = {
        CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.dp)
    }
    ListItem(
        headlineContent = { Text(name) },
        supportingContent = if (kind == null) null else kindText,
        trailingContent = if (sending) progress else null,
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        modifier = Modifier.clickable(enabled = enabled, role = Role.Button, onClick = onClick),
    )
}
