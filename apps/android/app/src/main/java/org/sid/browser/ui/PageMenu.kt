package org.sid.browser.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.layout
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.displayHost
import uniffi.sid_mobile.isWebPage
import uniffi.sid_mobile.syncEnabled
import uniffi.sid_mobile.textSizes

/** What the menu's sheet shows: the menu, the site info it opens from its shield, or the share sheet its Share tile opens. */
private enum class MenuPage { Menu, Site, Share }

/** One tile of the menu's grid: what it looks like and what it does. */
private class MenuTile(
    val icon: String,
    val label: String,
    val on: Boolean,
    val enabled: Boolean,
    val toggle: Boolean,
    val action: () -> Unit,
)

/** Lets a block run [by] past the padding of the column it is in, on both sides (the design's `margin: 0 -4px`). */
private fun Modifier.bleed(by: Dp): Modifier = layout { measurable, constraints ->
    val extra = by.roundToPx() * 2
    val placeable = measurable.measure(constraints.copy(minWidth = constraints.maxWidth + extra, maxWidth = constraints.maxWidth + extra))
    layout(constraints.maxWidth, placeable.height) { placeable.place(-extra / 2, 0) }
}

/**
 * The page menu, as the design draws it: the page and its site info on top, a grid of page actions, the text size, then the
 * tabs and the library; what the design has no place for (other devices, open in another app, send to a device) follows in
 * a group of its own. Share and site info replace the menu inside the same sheet.
 */
@Composable
internal fun PageMenu(
    store: BrowserStore,
    onDismiss: () -> Unit,
    onOverlay: (Overlay) -> Unit,
    onBookmark: () -> Unit,
    onSendToDevice: () -> Unit,
    onTextSize: () -> Unit,
) {
    val sheet = rememberSheetState()
    var page by remember { mutableStateOf(MenuPage.Menu) }
    val label = stringResource(
        when (page) {
            MenuPage.Menu -> R.string.browser_menu
            MenuPage.Site -> R.string.sheets_menu_site_info
            MenuPage.Share -> R.string.link_share_link
        },
    )
    SidSheet(onDismiss = onDismiss, label = label, state = sheet) {
        AnimatedContent(
            targetState = page,
            transitionSpec = { fadeIn(tween(180, delayMillis = 90)) togetherWith fadeOut(tween(90)) },
            label = "menuPage",
        ) { shown ->
            Column {
                when (shown) {
                    MenuPage.Menu -> MenuBody(store, sheet, onOverlay, onBookmark, onSendToDevice, onTextSize, show = { next -> page = next })
                    MenuPage.Site -> SiteInfoSheetBody(store)
                    MenuPage.Share -> {
                        val tab = store.state.active
                        ShareSheetBody(
                            sheet = sheet,
                            title = tab?.title.orEmpty(),
                            address = tab?.address.orEmpty(),
                            onCopy = { tab?.let { current -> store.actions.copyLink(current.address) } },
                            onShare = { store.actions.sharePage() },
                            onSendToDevice = onSendToDevice.takeIf { !store.state.privateMode && syncEnabled() },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun MenuBody(
    store: BrowserStore,
    sheet: SheetState,
    onOverlay: (Overlay) -> Unit,
    onBookmark: () -> Unit,
    onSendToDevice: () -> Unit,
    onTextSize: () -> Unit,
    show: (MenuPage) -> Unit,
) {
    val tab = store.state.active
    val address = tab?.address.orEmpty()
    val onPage = tab != null && isWebPage(address)
    val bookmarked = remember(store.libraryVersion, address) { onPage && store.library.isBookmarked(address) }
    val reading = remember(store.libraryVersion, address) { onPage && store.library.isInReadingList(address) }
    val desktop = remember(store.libraryVersion, address) { onPage && store.library.usesDesktopSite(address) }
    val blocking = remember(store.settingsVersion, address) { onPage && store.shields.blockingFor(address) }
    val shieldsOn = remember(store.settingsVersion) { store.shields.enabled() }
    val size = remember(store.libraryVersion, address) { store.library.textSize(address) }
    val sync = !store.state.privateMode && syncEnabled()
    val loading = tab?.loading == true
    val startPage = tab == null || tab.isStartPage
    val host = if (onPage) displayHost(address).ifEmpty { address } else ""

    SheetHeader(
        title = if (startPage) stringResource(R.string.tabs_new_tab_title) else tab?.title.orEmpty().ifEmpty { host.ifEmpty { address } },
        subtitle = if (startPage) stringResource(R.string.app_name) else host.ifEmpty { null },
        leading = { SiteFav(host = host) },
        trailing = if (onPage) {
            {
                SheetChip(
                    icon = "shield",
                    text = (if (blocking) store.blockedCount() else 0).toString(),
                    description = stringResource(R.string.sheets_menu_site_info),
                    onClick = { show(MenuPage.Site) },
                )
            }
        } else {
            null
        },
    )

    val tiles = listOf(
        MenuTile("share", stringResource(R.string.common_share), on = false, enabled = onPage, toggle = false) { show(MenuPage.Share) },
        MenuTile(
            if (bookmarked) "bm-on" else "bm",
            stringResource(if (bookmarked) R.string.menu_edit_bookmark else R.string.menu_add_bookmark),
            on = bookmarked, enabled = onPage, toggle = true,
        ) {
            sheet.dismiss()
            onBookmark()
        },
        MenuTile("book", stringResource(R.string.menu_reading_list), on = reading, enabled = onPage, toggle = true) {
            sheet.dismiss()
            store.actions.addToReadingList()
        },
        MenuTile("find", stringResource(R.string.menu_find), on = false, enabled = onPage, toggle = false) {
            sheet.dismiss()
            store.actions.openFind()
        },
        MenuTile("desktop", stringResource(R.string.menu_desktop_site), on = desktop, enabled = onPage, toggle = true) {
            sheet.dismiss()
            store.actions.toggleDesktopSite()
        },
        // Blocking is flipped in place: the sheet stays, and the page reloads behind it.
        MenuTile(
            if (blocking) "shield" else "shield-off",
            stringResource(R.string.sheets_menu_block_site),
            on = blocking, enabled = onPage && shieldsOn, toggle = true,
        ) { store.setSiteBlocking(address, !blocking) },
        MenuTile("fwd", stringResource(R.string.browser_forward), on = false, enabled = tab?.canGoForward == true, toggle = false) {
            sheet.dismiss()
            store.goForward()
        },
        MenuTile(
            if (loading) "x" else "reload",
            stringResource(if (loading) R.string.browser_stop else R.string.browser_reload),
            on = false, enabled = onPage, toggle = false,
        ) {
            sheet.dismiss()
            store.reloadOrStop()
        },
    )
    Column(Modifier.bleed(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        tiles.chunked(4).forEach { line ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                line.forEach { tile ->
                    SheetTile(tile.icon, tile.label, tile.on, tile.enabled, tile.toggle, tile.action, Modifier.weight(1f))
                }
            }
        }
    }
    Spacer(Modifier.height(12.dp))

    SheetList {
        row {
            SheetRow(
                label = stringResource(R.string.menu_text_size),
                icon = "text",
                minHeight = 58.dp,
                enabled = onPage,
                trailing = {
                    SheetText(stringResource(R.string.menu_percent, size.toInt()), 15.5f, color = sid.muted, tabular = true)
                    SheetChevron()
                },
                onClick = {
                    sheet.dismiss()
                    onTextSize()
                },
            )
        }
    }
    Spacer(Modifier.height(12.dp))

    SheetList {
        row {
            SheetRow(stringResource(R.string.common_new_tab), icon = "plus") {
                sheet.dismiss()
                store.openTab()
            }
        }
        if (store.privateSupported) {
            row {
                SheetRow(stringResource(R.string.common_new_private_tab), icon = "mask") {
                    sheet.dismiss()
                    store.openTab(inPrivate = true)
                }
            }
        }
        row { SheetRow(stringResource(R.string.menu_bookmarks), icon = "bm", trailing = { SheetChevron() }) { onOverlay(Overlay.Bookmarks) } }
        row { SheetRow(stringResource(R.string.menu_history), icon = "clock", trailing = { SheetChevron() }) { onOverlay(Overlay.History) } }
        row { SheetRow(stringResource(R.string.menu_reading_list), icon = "book", trailing = { SheetChevron() }) { onOverlay(Overlay.ReadingList) } }
        row { SheetRow(stringResource(R.string.menu_downloads), icon = "download", trailing = { SheetChevron() }) { onOverlay(Overlay.Downloads) } }
        row { SheetRow(stringResource(R.string.menu_settings), icon = "sliders", trailing = { SheetChevron() }) { onOverlay(Overlay.Settings) } }
    }

    if (sync || onPage) {
        Spacer(Modifier.height(12.dp))
        SheetList {
            if (sync) {
                row {
                    SheetRow(stringResource(R.string.menu_other_devices), icon = "phone", trailing = { SheetChevron() }) {
                        onOverlay(Overlay.RemoteTabs)
                    }
                }
            }
            if (onPage) {
                row {
                    SheetRow(stringResource(R.string.menu_open_with), icon = "ext") {
                        sheet.dismiss()
                        store.actions.openInOtherApp()
                    }
                }
            }
            if (onPage && sync) {
                row {
                    SheetRow(stringResource(R.string.menu_send_to_device), icon = "desktop") {
                        sheet.dismiss()
                        onSendToDevice()
                    }
                }
            }
        }
    }
}

/**
 * A choice of text size for the site in front, drawn as a sheet with the design's stepper (`A-  100%  A+`). Each press
 * moves one step of the list the bridge gives and applies it at once.
 */
@Composable
internal fun TextSizeDialog(current: UInt, onPick: (UInt) -> Unit, onDismiss: () -> Unit) {
    val sheet = rememberSheetState()
    val steps = remember { textSizes() }
    val smaller = steps.lastOrNull { step -> step < current }
    val larger = steps.firstOrNull { step -> step > current }
    SidSheet(onDismiss = onDismiss, label = stringResource(R.string.menu_text_size), state = sheet) {
        SheetList {
            row {
                SheetRow(
                    label = stringResource(R.string.menu_text_size),
                    icon = "text",
                    minHeight = 58.dp,
                    trailing = {
                        SheetStepper(
                            value = stringResource(R.string.menu_percent, current.toInt()),
                            onLess = { smaller?.let(onPick) },
                            onMore = { larger?.let(onPick) },
                            canLess = smaller != null,
                            canMore = larger != null,
                        )
                    },
                )
            }
        }
        Spacer(Modifier.height(16.dp))
        SheetButton(stringResource(R.string.common_done), onClick = { sheet.dismiss() }, kind = SheetButtonKind.Primary)
    }
}
