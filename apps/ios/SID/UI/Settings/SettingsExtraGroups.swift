import SwiftUI

/// The groups of Settings the features of the page tools, the tabs and the vault add, in the order they are listed. They stand
/// after the privacy group on the one-page Settings of a phone, and under the privacy page where Settings has two panes.
struct SettingsExtraGroups: View {
    var body: some View {
        ReadingToolsSettingsGroup()
        PageToolsSettingsGroup()
        PageWatchSettingsGroup()
        ExtensionsSettingsGroup()
        TabsSettingsGroup()
        VaultSettingsGroup()
    }
}
