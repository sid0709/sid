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
/// is done by the sync provider behind `store.sync`; this sheet does no networking of its own.
struct SendToDeviceSheet: View {
    let title: String
    let address: String
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.dismiss) private var dismiss
    @State private var devices = DevicesLoaded.loading
    @State private var sendingTo: String?
    @State private var failure: SendOutcome?

    var body: some View {
        NavigationStack {
            List {
                Section {
                    page
                } footer: {
                    if let message = failure?.message {
                        Text(message)
                            .foregroundStyle(.red)
                    }
                }
                switch devices {
                case .loading:
                    Section {
                        ProgressView(t("common_loading"))
                            .frame(maxWidth: .infinity)
                    }
                case .signedOut:
                    Section { explanation(t("sync_send_not_signed_in")) }
                case .ready(let found):
                    if found.isEmpty {
                        Section { explanation(t("sync_send_no_devices")) }
                    } else {
                        Section {
                            ForEach(found, id: \.id) { device in
                                row(device)
                            }
                        }
                    }
                }
            }
            .navigationTitle(t("sync_send_title"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button(t("common_done")) { dismiss() }
                }
            }
        }
        .presentationDetents([.medium, .large])
        .task {
            await store.refreshAccount()
            let sync = store.sync
            devices = await Task.detached(priority: .userInitiated) { readDevices(sync) }.value
        }
    }

    /// The page that is sent: its title, or its host.
    private var page: some View {
        let host = displayHost(address: address)
        return Text(title.isEmpty ? (host.isEmpty ? address : host) : title)
            .font(.body)
            .foregroundStyle(.secondary)
            .lineLimit(1)
    }

    private func explanation(_ text: String) -> some View {
        Text(text)
            .font(.body)
    }

    private func row(_ device: MobileDevice) -> some View {
        let name = device.name.isEmpty ? t("sync_device_unknown_name") : device.name
        let kind = kindLabel(device.kind)
        return Button {
            send(device, name: name)
        } label: {
            HStack(spacing: 8) {
                SettingsSummaryRow(title: name, summary: kind)
                Spacer(minLength: 8)
                if sendingTo == device.id {
                    ProgressView()
                        .accessibilityLabel(t("common_loading"))
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(sendingTo != nil)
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
