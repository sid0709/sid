import SwiftUI
import UIKit

/// iOS has no dialog to ask for the default browser: a person chooses it in Settings, and Sid is in that list only when
/// Apple has approved the default-browser entitlement for the team that signs the build. The page says so, opens
/// Sid's own page in the Settings app, and points to the share sheet ("Open in Sid") that works without it.
struct DefaultBrowserSettingsPage: View {
    /// Whether Sid is the default browser now, where iOS says (18.2 and later, and not too often); nil when unknown.
    @State private var isDefault: Bool?

    var body: some View {
        SettingsText(t("ios_set_default_explanation"), lineHeight: 1.55)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 4)
            .padding(.bottom, 16)
            .task { isDefault = Self.checkDefault() }
        if isDefault == true {
            SettingsGroup {
                SettingsCard { SettingsRow(title: t("ios_set_default_is"), icon: "shield-check") }
            }
        }
        SettingsGroup {
            SettingsCard {
                SettingsRow(title: t("ios_set_default_steps"), icon: "sliders")
            }
        }
        SettingsGroup {
            SettingsButton(t("ios_set_default_open_settings"), look: .primary, icon: "ext", action: openSettings)
            // A build signed with the entitlement is in the system's list; one without it is not, and says why.
            if !SidCapabilities.browser { SettingsNote(t("ios_set_default_entitlement")) }
        }
        SettingsGroup {
            SettingsCard {
                SettingsRow(title: t("ios_set_default_share_tip"), icon: "share")
            }
        }
    }

    private static func checkDefault() -> Bool? {
        guard #available(iOS 18.2, *) else { return nil }
        return try? UIApplication.shared.isDefault(.webBrowser)
    }

    private func openSettings() {
        guard let address = URL(string: UIApplication.openSettingsURLString) else { return }
        UIApplication.shared.open(address)
    }
}
