import SwiftUI

/// The proxy pages go through (`ProxyPrefs`): on or off, then, while it is on, its kind (HTTP or SOCKS5), address and
/// port, and a sign-in for a proxy that asks for one. As in the system's own proxy settings, the server's fields show only
/// while a proxy is in use.
struct ProxySettingsPage: View {
    @Environment(\.sid) private var sid
    @ObservedObject private var proxy = ProxyPrefs.shared

    var body: some View {
        SettingsGroup {
            SettingsCard {
                SettingsSwitchRow(title: t("ios_proxy_use"), summary: t("ios_proxy_use_hint"), checked: proxy.enabled) {
                    proxy.enabled = $0
                }
            }
        }
        if proxy.enabled {
            SettingsGroup(title: t("ios_proxy_server_heading")) {
                SettingsSegmented(options: ProxyKind.allCases.map { ($0, $0.label) }, selected: proxy.kind) { proxy.kind = $0 }
                    .padding(.bottom, 12)
                SettingsCard {
                    SettingsField(
                        label: t("ios_proxy_address"), text: $proxy.host, keyboard: .URL, contentType: .URL,
                        prompt: t("ios_proxy_address_hint"))
                    SettingsField(label: t("ios_proxy_port"), text: $proxy.port, keyboard: .numberPad, prompt: "8080")
                }
                if !proxy.complete {
                    SettingsNote(t("ios_proxy_incomplete"), color: sid.warn)
                }
            }
            SettingsGroup(title: t("ios_proxy_auth_heading")) {
                SettingsCard {
                    SettingsField(label: t("ios_proxy_username"), text: $proxy.username, prompt: t("ios_proxy_optional"))
                    SettingsField(
                        label: t("ios_proxy_password"), text: $proxy.password, secret: true, prompt: t("ios_proxy_optional"))
                }
                SettingsNote(t("ios_proxy_note"))
            }
        }
    }
}
