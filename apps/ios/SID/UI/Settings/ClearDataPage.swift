import SwiftUI

/// What to clear is chosen here; all three are on at first. Nothing is cleared until the person confirms.
struct ClearDataPage: View {
    @EnvironmentObject private var store: BrowserStore
    @State private var history = true
    @State private var siteData = true
    @State private var cache = true
    @State private var confirming = false
    @State private var clearing = false
    @State private var cleared = false

    var body: some View {
        List {
            Section {
                Toggle(t("settings_clear_history"), isOn: $history)
                Toggle(t("settings_clear_site_data"), isOn: $siteData)
                Toggle(t("settings_clear_cache"), isOn: $cache)
            } footer: {
                Text(t("settings_clear_dialog_warning"))
            }
            Section {
                Button(role: .destructive) {
                    confirming = true
                } label: {
                    HStack {
                        Text(t("common_clear"))
                        if clearing {
                            Spacer()
                            ProgressView()
                        }
                    }
                }
                .disabled(clearing || !(history || siteData || cache))
                if cleared {
                    // The browser screen's own message may be hidden behind Settings, so it is also said here.
                    Label(t("settings_clear_done"), systemImage: "checkmark.circle.fill")
                        .foregroundStyle(.green)
                }
            }
        }
        .navigationTitle(t("settings_clear_dialog_title"))
        .navigationBarTitleDisplayMode(.inline)
        .confirmationDialog(t("settings_clear_dialog_title"), isPresented: $confirming, titleVisibility: .visible) {
            Button(t("common_clear"), role: .destructive) { clear() }
            Button(t("common_cancel"), role: .cancel) {}
        } message: {
            Text(t("settings_clear_dialog_warning"))
        }
    }

    @MainActor
    private func clear() {
        clearing = true
        cleared = false
        let (history, siteData, cache) = (history, siteData, cache)
        Task { @MainActor in
            await store.clearBrowsingData(history: history, siteData: siteData, cache: cache)
            clearing = false
            cleared = true
            store.toast(t("settings_clear_done"))
            AccessibilityNotification.Announcement(t("settings_clear_done")).post()
        }
    }
}
