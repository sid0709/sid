import SwiftUI
import UIKit

/// iOS has no dialog to ask for the default browser: a person chooses it in Settings, and Sid is in that list only when
/// Apple has approved the default-browser entitlement for the team that signs the build. The page says so, opens
/// Sid's own page in the Settings app, and points to the share sheet ("Open in Sid") that works without it.
struct DefaultBrowserSettingsPage: View {
    var body: some View {
        List {
            Section {
                Text(t("ios_set_default_explanation"))
                    .font(.body)
                Label(t("ios_set_default_steps"), systemImage: "gearshape")
                    .font(.body)
            }
            Section {
                Button {
                    openSettings()
                } label: {
                    Label(t("ios_set_default_open_settings"), systemImage: "arrow.up.forward.app")
                }
            } footer: {
                Text(t("ios_set_default_entitlement"))
            }
            Section {
                Label(t("ios_set_default_share_tip"), systemImage: "square.and.arrow.up")
                    .font(.body)
            }
        }
    }

    private func openSettings() {
        guard let address = URL(string: UIApplication.openSettingsURLString) else { return }
        UIApplication.shared.open(address)
    }
}
