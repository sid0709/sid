import SwiftUI

extension BrowserStore {
    /// Changes some choices and saves them: copies what is set now, lets `change` edit the copy, and applies it.
    func changeSettings(_ change: (inout MobileSettings) -> Void) {
        var next = settings
        change(&next)
        applySettings(next)
    }

    /// A binding to one choice that saves each change.
    func settingBinding<Value>(_ keyPath: WritableKeyPath<MobileSettings, Value>) -> Binding<Value> {
        Binding(
            get: { self.settings[keyPath: keyPath] },
            set: { value in self.changeSettings { $0[keyPath: keyPath] = value } }
        )
    }
}

/// The words for a theme choice.
func settingsThemeLabel(_ theme: MobileTheme) -> String {
    switch theme {
    case .system: return t("settings_theme_system")
    case .light: return t("settings_theme_light")
    case .dark: return t("settings_theme_dark")
    }
}

/// The version and the build number of the installed app, from its Info.plist.
enum SettingsAppVersion {
    static var version: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    }

    static var build: Int {
        Int(Bundle.main.object(forInfoDictionaryKey: "CFBundleVersion") as? String ?? "") ?? 0
    }
}
