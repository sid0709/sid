import SwiftUI

private enum DevicesLoaded {
    case loading
    case signedOut
    case ready([MobileDevice])
}

/// How a send ended. The text of the bridge's error is never shown: the person gets the app's own words.
private enum SendOutcome: Equatable {
    case sent
    case notSignedIn
    case unavailable
    case failed

    var message: String? {
        switch self {
        case .sent: return nil
        case .notSignedIn: return t("sync_send_error_not_signed_in")
        case .unavailable: return t("sync_send_error_unavailable")
        case .failed: return t("sync_send_error_failed")
        }
    }
}

/// The devices a page can be sent to. Not on the main thread.
private func readDevices(_ sync: MobileSync) -> DevicesLoaded {
    sync.signedIn() ? .ready(sync.devices()) : .signedOut
}

/// Sends the page. Not on the main thread.
private func sendPage(_ sync: MobileSync, deviceId: String, title: String, address: String) -> SendOutcome {
    do {
        try sync.sendTab(deviceId: deviceId, title: title, address: address)
        return .sent
    } catch let error as SyncError {
        switch error {
        case .NotSignedIn: return .notSignedIn
        case .Unavailable: return .unavailable
        case .Failed: return .failed
        }
    } catch {
        return .failed
    }
}

/// "Send to device": pick one of the person's other devices and send it the page. Only when sync is on. The sending
/// is done by the sync provider behind `store.sync`; this sheet does no networking of its own. Put it at the root of the
/// screen while it is up; `onDismiss` is called once it has slid away.
struct SendToDeviceSheet: View {
    let title: String
    let address: String
    let onDismiss: () -> Void

    init(title: String, address: String, onDismiss: @escaping () -> Void) {
        self.title = title
        self.address = address
        self.onDismiss = onDismiss
    }

    var body: some View {
        SidSheet(onDismiss: onDismiss, label: t("sync_send_title")) { SendToDeviceBody(title: title, address: address) }
    }
}

private struct SendToDeviceBody: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    @Environment(\.sheetDismiss) private var dismiss
    let title: String
    let address: String
    @State private var devices = DevicesLoaded.loading
    @State private var sendingTo: String?
    @State private var failure: SendOutcome?

    var body: some View {
        let host = displayHost(address: address)
        let page = title.isEmpty ? (host.isEmpty ? address : host) : title
        VStack(spacing: 0) {
            SheetHeader(title: t("sync_send_title"), subtitle: page) { SiteFav(host: host, label: page) }
            switch devices {
            case .loading:
                SheetSpinner(size: 24)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 24)
            case .signedOut:
                explanation(t("sync_send_not_signed_in"))
            case .ready(let found):
                if found.isEmpty {
                    explanation(t("sync_send_no_devices"))
                } else {
                    SheetList {
                        ForEach(found, id: \.id) { device in row(device) }
                    }
                }
            }
            if let message = failure?.message {
                SheetText(message, size: 13, color: sid.danger, lineHeight: 1.5)
                    .padding(EdgeInsets(top: 10, leading: 4, bottom: 0, trailing: 4))
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .task {
            await store.refreshAccount()
            let sync = store.sync
            devices = await Task.detached(priority: .userInitiated) { readDevices(sync) }.value
        }
    }

    /// What the sheet says when there is nothing to pick: not signed in, or no other device.
    private func explanation(_ text: String) -> some View {
        SheetText(text, size: 14, color: sid.muted, lineHeight: 1.55)
            .padding(.horizontal, 4)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity, alignment: .leading)
    }

    /// A device of the list: its name, what kind it is under it, and a turning ring while the page goes to it.
    private func row(_ device: MobileDevice) -> some View {
        let name = device.name.isEmpty ? t("sync_device_unknown_name") : device.name
        return SheetRow(
            name, icon: device.kind == "desktop" ? "desktop" : "phone", small: kindLabel(device.kind),
            enabled: sendingTo == nil || sendingTo == device.id, action: { send(device, name: name) }
        ) {
            if sendingTo == device.id { SheetSpinner() }
        }
    }

    private func kindLabel(_ kind: String) -> String? {
        switch kind {
        case "phone": return t("sync_device_kind_phone")
        case "tablet": return t("sync_device_kind_tablet")
        case "desktop": return t("sync_device_kind_desktop")
        default: return nil
        }
    }

    @MainActor
    private func send(_ device: MobileDevice, name: String) {
        guard sendingTo == nil else { return }
        sendingTo = device.id
        failure = nil
        let sync = store.sync
        let (id, title, address) = (device.id, title, address)
        Task { @MainActor in
            let outcome = await Task.detached(priority: .userInitiated) {
                sendPage(sync, deviceId: id, title: title, address: address)
            }.value
            sendingTo = nil
            if outcome == .sent {
                store.toast(t("sync_send_done", name))
                dismiss()
            } else {
                failure = outcome
                if let message = outcome.message {
                    AccessibilityNotification.Announcement(message).post()
                }
            }
        }
    }
}
