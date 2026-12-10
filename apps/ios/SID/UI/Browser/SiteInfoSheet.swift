import SwiftUI

/// The inside of the site info sheet (the design's `siteHtml`): whether the connection is secure, how many requests were
/// blocked on the page (counted as `BrowserStore.blockedRequests` tells, since WebKit blocks without a word), and the
/// switch that turns blocking off for this site only. It has no window of its own: the page menu shows it in its sheet,
/// and so does the shield at the left of the address (`SiteInfoSheet`).
struct SiteInfoSheetBody: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    /// The count of blocked requests, once it is made (nil while it is, or when it cannot be told).
    @State private var blocked: Int?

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
            SheetStat(value: blocking ? (blocked.map(String.init) ?? "–") : "0", label: t("sheets_site_blocked"))
                .task(id: "\(tab.id) \(address) \(blocking) \(store.settingsVersion)") {
                    blocked = nil
                    guard blocking, let page = store.pages[tab.id] else { return }
                    blocked = await store.blockedRequests(on: page)
                }
            SheetList {
                SheetSwitchRow(
                    t("menu_shields_site"), checked: blocking,
                    small: t(shieldsOn ? "sheets_site_switch_note" : "menu_shields_off_global"), enabled: shieldsOn
                ) { store.setSiteBlocking(address, blocks: !blocking) }
            }
            .padding(.top, 12)
            SheetHint(t("sheets_site_lists_hint"))
        }
    }
}

/// The site info on its own, as the shield (or the lock, or the warning) at the left of the address opens it.
struct SiteInfoSheet: View {
    let onDismiss: () -> Void

    var body: some View {
        SidSheet(onDismiss: onDismiss, label: t("sheets_menu_site_info")) {
            VStack(spacing: 0) { SiteInfoSheetBody() }
        }
    }
}

private struct SiteInfoActionKey: EnvironmentKey {
    static let defaultValue: (() -> Void)? = nil
}

extension EnvironmentValues {
    /// Opens the site info of the page in front: what the button at the left of the address does on a web page. Nil where
    /// there is none to open; the button then starts typing an address, as the rest of the pill does.
    var openSiteInfo: (() -> Void)? {
        get { self[SiteInfoActionKey.self] }
        set { self[SiteInfoActionKey.self] = newValue }
    }
}
