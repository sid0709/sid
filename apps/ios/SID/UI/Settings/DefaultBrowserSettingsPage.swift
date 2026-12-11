import SwiftUI
import UIKit

/// iOS has no dialog to ask for the default browser: a person chooses it in Settings, and Sid is in that list only when
/// Apple has approved the default-browser entitlement for the team that signs the build. The page says so, opens
/// Sid's own page in the Settings app, and points to the share sheet ("Open in Sid") that works without it.
struct DefaultBrowserSettingsPage: View {
    var body: some View {
        SettingsText(t("ios_set_default_explanation"), lineHeight: 1.55)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 4)
            .padding(.bottom, 16)
        SettingsGroup {
            SettingsCard {
                SettingsRow(title: t("ios_set_default_steps"), icon: "sliders")
            }
        }
        SettingsGroup {
            SettingsButton(t("ios_set_default_open_settings"), look: .primary, icon: "ext", action: openSettings)
            SettingsNote(t("ios_set_default_entitlement"))
        }
        SettingsGroup {
            SettingsCard {
                SettingsRow(title: t("ios_set_default_share_tip"), icon: "share")
            }
        }
    }

    private func openSettings() {
        guard let address = URL(string: UIApplication.openSettingsURLString) else { return }
        UIApplication.shared.open(address)
    }
}
