package org.sid.browser.ui

import androidx.compose.runtime.Composable
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.syncEnabled

/** The questions that wait for an answer: site permissions, risky downloads, a bookmarks file, a link's menu. */
@Composable
internal fun BrowserPrompts(store: BrowserStore, onSendLink: (String) -> Unit) {
    store.permissions.current?.let { ask ->
        PermissionPromptDialog(
            host = ask.host,
            permissions = ask.permissions,
            canRemember = ask.canRemember,
            onDecision = { allow, remember -> store.permissions.decide(allow, remember) },
            onDismiss = { store.permissions.dismiss() },
        )
    }
    store.actions.pendingDownload?.let { pending ->
        DownloadWarningDialog(
            fileName = pending.request.fileName,
            host = displayHost(pending.request.url).ifEmpty { pending.request.url },
            warning = pending.warning,
            onDownload = { store.actions.confirmDownload() },
            onCancel = { store.actions.cancelPendingDownload() },
        )
    }
    store.actions.pendingImport?.let { pending ->
        ImportBookmarksSheet(
            name = pending.name,
            onConfirm = { store.actions.confirmImport() },
            onCancel = { store.actions.cancelImport() },
        )
    }
    store.linkTarget?.let { target ->
        LinkSheet(
            target = target,
            privateAvailable = store.privateSupported,
            onOpenInNewTab = { address ->
                store.openTab(address, inPrivate = store.state.privateMode, background = true)
                store.toast(R.string.browser_opened_new_tab)
            },
            onOpenInPrivateTab = { address ->
                store.openTab(address, inPrivate = true, background = true)
                store.toast(R.string.browser_opened_private_tab)
            },
            onCopyLink = { address -> store.actions.copyLink(address) },
            onShare = { address -> store.actions.shareLink(address) },
            onSendToDevice = onSendLink.takeIf { !store.state.privateMode && syncEnabled() },
            onDownloadImage = { address -> store.actions.downloadImage(address) },
            onOpenImageInNewTab = { address ->
                store.openTab(address, inPrivate = store.state.privateMode, background = true)
                store.toast(R.string.browser_opened_new_tab)
            },
            onDismiss = { store.linkTarget = null },
        )
    }
}
