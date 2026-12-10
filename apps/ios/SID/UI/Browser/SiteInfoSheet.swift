import SwiftUI

/// The inside of the site info sheet (the design's `siteHtml`): whether the connection is secure and the switch that turns
/// blocking off for this site only. The design's count of blocked requests is left out: WebKit blocks silently, so the app
/// has no number to show. It has no window of its own: the page menu shows it in its sheet.
struct SiteInfoSheetBody: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid

    var body: some View {
        if let tab = store.state.active {
            let address = tab.address
            let host = displayHost(address: address).isEmpty ? address : displayHost(address: address)
            let secure = !store.certificateErrors.contains(tab.id) && addressSecurity(address: address) == .secure
            let blocking = store.shields.blockingFor(address: address)
            let shieldsOn = store.shields.enabled()
            SheetHeader(title: host, subtitle: t(secure ? "address_secure" : "sheets_site_not_secure")) {
                SheetIconTile(secure ? "lock" : "warn", tint: secure ? sid.brand : sid.warn)
            }
            SheetList {
                SheetSwitchRow(
                    t("menu_shields_site"), checked: blocking,
                    small: t(shieldsOn ? "sheets_site_switch_note" : "menu_shields_off_global"), enabled: shieldsOn
                ) { store.setSiteBlocking(address, blocks: !blocking) }
            }
            SheetHint(t("sheets_site_lists_hint"))
        }
    }
}
