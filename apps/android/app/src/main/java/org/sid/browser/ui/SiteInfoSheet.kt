package org.sid.browser.ui

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import org.sid.browser.BrowserStore
import org.sid.browser.R
import uniffi.sid_mobile.MobileSecurity
import uniffi.sid_mobile.addressSecurity
import uniffi.sid_mobile.displayHost

/**
 * The inside of the site info sheet (the design's `siteHtml`): whether the connection is secure, how many requests were
 * blocked on the page, and the switch that turns blocking off for this site only. The app counts blocked requests as one
 * number, so the design's three counts (ads, trackers, cookie notices) become one. It has no window of its own: the page
 * menu shows it in its sheet.
 */
@Composable
internal fun SiteInfoSheetBody(store: BrowserStore) {
    val tab = store.state.active ?: return
    val address = tab.address
    val host = displayHost(address).ifEmpty { address }
    val secure = store.certificateErrors[tab.id] != true && addressSecurity(address) == MobileSecurity.SECURE
    val blocking = remember(store.settingsVersion, address) { store.shields.blockingFor(address) }
    val shieldsOn = remember(store.settingsVersion) { store.shields.enabled() }
    SheetHeader(
        title = host,
        subtitle = stringResource(if (secure) R.string.address_secure else R.string.sheets_site_not_secure),
        leading = { SheetIconTile(if (secure) "lock" else "warn", tint = if (secure) sid.brand else sid.warn) },
    )
    SheetStat(value = (if (blocking) store.blockedCount() else 0).toString(), label = stringResource(R.string.sheets_site_blocked))
    Spacer(Modifier.height(12.dp))
    SheetList {
        row {
            SheetSwitchRow(
                label = stringResource(R.string.menu_shields_site),
                small = stringResource(if (shieldsOn) R.string.sheets_site_switch_note else R.string.menu_shields_off_global),
                checked = blocking,
                enabled = shieldsOn,
                onToggle = { store.setSiteBlocking(address, !blocking) },
            )
        }
    }
    SheetHint(stringResource(R.string.sheets_site_lists_hint))
}
