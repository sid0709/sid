import SwiftUI

/// Theme (system, light, dark) and the general text size.
struct AppearanceSettingsPage: View {
    @EnvironmentObject private var store: BrowserStore
    /// The size of body text at the person's Dynamic Type setting: the sample is this size times the chosen percent.
    @ScaledMetric(relativeTo: .body) private var bodySize: CGFloat = 17
    private let themes: [MobileTheme] = [.system, .light, .dark]
    private let sizes = textSizes()

    var body: some View {
        let settings = store.settings
        List {
            Section(t("settings_theme_heading")) {
                ForEach(themes, id: \.self) { theme in
                    SettingsRadioRow(title: settingsThemeLabel(theme), selected: theme == settings.theme) {
                        store.changeSettings { $0.theme = theme }
                    }
                }
            }
            if !sizes.isEmpty {
                let index = nearestIndex(to: settings.textSize)
                Section {
                    Text(t("settings_text_size_sample"))
                        .font(.system(size: bodySize * CGFloat(sizes[index]) / 100))
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Stepper(
                        value: Binding(
                            get: { nearestIndex(to: store.settings.textSize) },
                            set: { newIndex in
                                let step = sizes[min(max(newIndex, 0), sizes.count - 1)]
                                store.changeSettings { $0.textSize = step }
                            }
                        ),
                        in: 0...(sizes.count - 1)
                    ) {
                        Text(t("settings_text_size_value", Int(sizes[index])))
                    }
                    .accessibilityLabel(t("settings_text_size_heading"))
                    .accessibilityValue(t("settings_text_size_value", Int(sizes[index])))
                } header: {
                    Text(t("settings_text_size_heading"))
                } footer: {
                    Text(t("settings_text_size_summary"))
                }
            }
        }
    }

    /// The position of the step of the list that is closest to `value`.
    private func nearestIndex(to value: UInt32) -> Int {
        sizes.indices.min { abs(Int(sizes[$0]) - Int(value)) < abs(Int(sizes[$1]) - Int(value)) } ?? 0
    }
}
