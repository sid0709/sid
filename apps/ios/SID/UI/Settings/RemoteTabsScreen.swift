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

/// "Tabs from your other devices". Only reachable when `syncEnabled()` is true. The tabs come from the sync provider
/// that was handed to the bridge (`store.sync`); this screen does no networking of its own.
struct RemoteTabsScreen: View {
    let onOpen: (String) -> Void
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.dismiss) private var dismiss
    @State private var loaded = RemoteTabsLoaded.loading
    @State private var reloads = 0

    var body: some View {
        NavigationStack {
            content
                .navigationTitle(t("sync_remote_tabs_title"))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button {
                            reloads += 1
                        } label: {
                            Label(t("sync_refresh"), systemImage: "arrow.clockwise")
                        }
                    }
                    ToolbarItem(placement: .confirmationAction) {
                        Button(t("common_done")) { dismiss() }
                    }
                }
        }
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
            ProgressView(t("common_loading"))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        case .signedOut:
            message(t("sync_not_signed_in"))
        case .ready(let devices):
            if devices.isEmpty {
                message(t("sync_no_tabs"))
            } else {
                list(devices)
            }
        }
    }

    private func list(_ devices: [RemoteDevice]) -> some View {
        List {
            ForEach(devices) { device in
                Section {
                    ForEach(Array(device.tabs.enumerated()), id: \.offset) { _, tab in
                        row(tab)
                    }
                } header: {
                    // A device's own name, not a heading to shout: no capitals.
                    Text(device.name.isEmpty ? t("sync_device_unknown_name") : device.name)
                        .textCase(nil)
                }
            }
        }
    }

    private func row(_ tab: MobileRemoteTab) -> some View {
        let host = displayHost(address: tab.address)
        return Button {
            onOpen(tab.address)
        } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(tab.title.isEmpty ? tab.address : tab.title)
                    .font(.body)
                    .lineLimit(1)
                Text(host.isEmpty ? tab.address : host)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityElement(children: .combine)
    }

    private func message(_ text: String) -> some View {
        Text(text)
            .font(.body)
            .multilineTextAlignment(.center)
            .padding(24)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}
