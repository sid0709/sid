import SwiftUI

/// The name, the version and where the code comes from.
struct AboutSettingsPage: View {
    @Environment(\.sid) private var sid

    var body: some View {
        VStack(spacing: 0) {
            SidMark(width: 44, tint: sid.brand)
            VStack(spacing: 0) {
                SettingsText(t("app_name"), size: 28, weight: 760, spacing: -0.025, align: .center)
                    .accessibilityAddTraits(.isHeader)
                SettingsText(
                    t("settings_about_version", SettingsAppVersion.version, SettingsAppVersion.build),
                    size: 13, color: sid.muted, align: .center
                )
            }
            .accessibilityElement(children: .combine)
            .padding(.top, 12)
        }
        .frame(maxWidth: .infinity)
        .padding(.top, 12)
        .padding(.bottom, 24)
        SettingsGroup {
            SettingsCard {
                SettingsRow(title: t("settings_about_core"))
            }
            SettingsNote(t("settings_about_licenses"))
        }
    }
}
