package org.sid.browser.ui.settings

import android.widget.Toast
import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.sid.browser.BrowserStore
import org.sid.browser.R
import org.sid.browser.ui.SheetHeader
import org.sid.browser.ui.SheetList
import org.sid.browser.ui.SheetRow
import org.sid.browser.ui.SheetSpinner
import org.sid.browser.ui.SheetText
import org.sid.browser.ui.SidSheet
import org.sid.browser.ui.SiteFav
import org.sid.browser.ui.rememberSheetState
import org.sid.browser.ui.sid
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
@Composable
internal fun SendToDeviceSheet(store: BrowserStore, title: String, address: String, onDismiss: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val devices by produceState<DevicesState>(DevicesState.Loading, store) {
        value = withContext(Dispatchers.IO) { readDevices(store) }
    }
    var sendingTo by remember { mutableStateOf<String?>(null) }
    var failure by remember { mutableStateOf<SendResult?>(null) }
    val sheet = rememberSheetState()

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
                    sheet.dismiss()
                } else {
                    failure = result
                }
            }
        }
    }

    val host = displayHost(address)
    val page = title.ifEmpty { host.ifEmpty { address } }
    val heading = stringResource(R.string.sync_send_title)
    SidSheet(onDismiss = onDismiss, label = heading, state = sheet) {
        SheetHeader(title = heading, subtitle = page, leading = { SiteFav(host = host, label = page) })
        when (val state = devices) {
            DevicesState.Loading -> Box(Modifier.fillMaxWidth().padding(vertical = 24.dp), contentAlignment = Alignment.Center) {
                SheetSpinner(size = 24.dp)
            }
            DevicesState.SignedOut -> Explanation(stringResource(R.string.sync_send_not_signed_in))
            is DevicesState.Ready ->
                if (state.devices.isEmpty()) {
                    Explanation(stringResource(R.string.sync_send_no_devices))
                } else {
                    SheetList {
                        state.devices.forEach { device ->
                            row {
                                DeviceRow(
                                    device = device,
                                    sending = sendingTo == device.id,
                                    enabled = sendingTo == null || sendingTo == device.id,
                                    onClick = { send(device) },
                                )
                            }
                        }
                    }
                }
        }
        failure?.let { result ->
            SheetText(
                text = stringResource(failureText(result)),
                size = 13f,
                modifier = Modifier.padding(start = 4.dp, top = 10.dp, end = 4.dp).semantics { liveRegion = LiveRegionMode.Polite },
                color = sid.danger,
                lineHeight = 1.5f,
            )
        }
    }
}

/** What the sheet says when there is nothing to pick: not signed in, or no other device. */
@Composable
private fun Explanation(text: String) {
    SheetText(text, 14f, Modifier.padding(horizontal = 4.dp, vertical = 8.dp), color = sid.muted, lineHeight = 1.55f)
}

/** A device of the list: its name, what kind it is under it, and a turning ring while the page goes to it. */
@Composable
private fun DeviceRow(device: MobileDevice, sending: Boolean, enabled: Boolean, onClick: () -> Unit) {
    val kind = kindLabel(device.kind)
    val unknownName = stringResource(R.string.sync_device_unknown_name)
    SheetRow(
        label = device.name.ifEmpty { unknownName },
        icon = if (device.kind == "desktop") "desktop" else "phone",
        small = kind?.let { stringResource(it) },
        enabled = enabled,
        trailing = if (sending) ({ SheetSpinner() }) else null,
        onClick = onClick,
    )
}
