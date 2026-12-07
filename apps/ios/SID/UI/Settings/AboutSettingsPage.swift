import SwiftUI

/// The name, the version and where the code comes from.
struct AboutSettingsPage: View {
    var body: some View {
        List {
            Section {
                VStack(alignment: .leading, spacing: 4) {
                    Text(t("app_name"))
                        .font(.largeTitle.bold())
                        .accessibilityAddTraits(.isHeader)
                    Text(t("settings_about_version", SettingsAppVersion.version, SettingsAppVersion.build))
                        .font(.body)
                }
                .accessibilityElement(children: .combine)
                Text(t("settings_about_core"))
                    .font(.body)
            }
            Section {
                SettingsNote(text: t("settings_about_licenses"))
            }
        }
    }
}
