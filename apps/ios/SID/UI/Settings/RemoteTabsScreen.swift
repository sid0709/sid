import SwiftUI

/// What the screen shows. The answer is read off the main thread, as a real sync client may be slow.
private enum RemoteTabsLoaded {
    case loading
    case signedOut
    case ready([RemoteDevice])
}

/// A device and its tabs, in the order devices first appear.
private struct RemoteDevice: Identifiable {
    let id: String
    let name: String
    let tabs: [MobileRemoteTab]
}

/// Reads the tabs of the other devices, one group per device. Not on the main thread.
private func readRemoteTabs(_ sync: MobileSync) -> RemoteTabsLoaded {
    guard sync.signedIn() else { return .signedOut }
    var devices: [RemoteDevice] = []
    for tab in sync.remoteTabs() {
        if let index = devices.firstIndex(where: { $0.id == tab.deviceId }) {
            devices[index] = RemoteDevice(id: tab.deviceId, name: devices[index].name, tabs: devices[index].tabs + [tab])
        } else {
            devices.append(RemoteDevice(id: tab.deviceId, name: tab.deviceName, tabs: [tab]))
        }
    }
    return .ready(devices)
}

/// "Tabs from your other devices", drawn like the design's library pages: the title with a refresh and a close button,
/// then the devices as small headings over their tabs. Only reachable when `syncEnabled()` is true. The tabs come from
/// the sync provider that was handed to the bridge (`store.sync`); this screen does no networking of its own. The
/// screen paints the whole screen and keeps its content out of the notch and the gesture bar itself, whatever its host
/// does with the safe area; it closes by clearing `store.overlay`.
struct RemoteTabsScreen: View {
    let onOpen: (String) -> Void
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    @State private var loaded = RemoteTabsLoaded.loading
    @State private var reloads = 0

    var body: some View {
        GeometryReader { _ in
            // Read again whenever the screen's size changes (the device is turned), not only when the page is redrawn.
            let insets = windowInsets()
            ZStack {
                sid.bg
                VStack(spacing: 0) {
                    SettingsHeader(
                        title: t("sync_remote_tabs_title"),
                        actions: {
                            SettingsRoundButton(icon: "reload", description: t("sync_refresh")) { reloads += 1 }
                            SettingsRoundButton(icon: "x", description: t("common_close"), action: close)
                        }
                    )
                    content
                }
                .padding(.top, insets.top)
                .padding(.leading, insets.leading)
                .padding(.trailing, insets.trailing)
            }
        }
        .ignoresSafeArea(.container)
        .accessibilityAction(.escape, close)
        .task(id: reloads) {
            await store.refreshAccount()
            let sync = store.sync
            loaded = await Task.detached(priority: .userInitiated) { readRemoteTabs(sync) }.value
        }
    }

    @ViewBuilder
    private var content: some View {
        switch loaded {
        case .loading:
            spinner
        case .signedOut:
            SettingsEmpty(icon: "lock", title: t("sync_not_signed_in"))
                .frame(maxHeight: .infinity, alignment: .top)
        case .ready(let devices):
            if devices.isEmpty {
                SettingsEmpty(icon: "desktop", title: t("sync_no_tabs"))
                    .frame(maxHeight: .infinity, alignment: .top)
            } else {
                list(devices)
            }
        }
    }

    /// `.ptr`: the design's round indicator with its arrow turning, in the middle of the page while the list is read.
    private var spinner: some View {
        let shadow = sid.dark ? Color.black.opacity(0.5) : rgba(10, 20, 40, 0.16)
        let ring = sid.dark ? Color.white.opacity(0.07) : rgba(14, 22, 36, 0.06)
        return ZStack {
            Circle()
                .fill(sid.card)
                .shadow(color: shadow, radius: 15, x: 0, y: 10)
                .overlay { Circle().inset(by: -0.5).stroke(ring, lineWidth: 1) }
                .frame(width: 42, height: 42)
            SettingsSpinner()
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(t("common_loading"))
    }

    private func list(_ devices: [RemoteDevice]) -> some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                ForEach(devices) { device in
                    SettingsText(
                        device.name.isEmpty ? t("sync_device_unknown_name") : device.name,
                        size: 13, weight: 700, color: sid.muted
                    )
                    .padding(.leading, 20)
                    .padding(.top, 16)
                    .padding(.trailing, 20)
                    .padding(.bottom, 6)
                    .accessibilityAddTraits(.isHeader)
                    ForEach(Array(device.tabs.enumerated()), id: \.offset) { _, tab in row(tab) }
                }
            }
            .frame(maxWidth: 720)
            .padding(.bottom, 28 + safeBottom())
            .frame(maxWidth: .infinity)
        }
        .scrollIndicators(.hidden)
    }

    /// `.li`: the site's tile, its title over its host, on the page colour; pressed it takes the wash colour.
    private func row(_ tab: MobileRemoteTab) -> some View {
        let host = displayHost(address: tab.address)
        let shown = host.isEmpty ? tab.address : host
        return Button {
            onOpen(tab.address)
        } label: {
            HStack(spacing: 13) {
                SiteFav(host: shown)
                VStack(alignment: .leading, spacing: 0) {
                    SettingsText(tab.title.isEmpty ? tab.address : tab.title, size: 15.5, weight: 600, maxLines: 1)
                    SettingsText(shown, size: 12.5, color: sid.muted, maxLines: 1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity, minHeight: 62, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(SettingsPress(shape: Rectangle(), fill: sid.bg, pressed: sid.wash))
    }

    /// Leaves the screen: its host slides it away when the overlay is cleared.
    private func close() {
        withAnimation(.agEase(0.44)) { store.overlay = nil }
    }
}
