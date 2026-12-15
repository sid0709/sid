import SwiftUI

/// The Sid account at the top of Settings, as Chrome has it: signed out, why to sign in and a button to do it; signed in,
/// who it is and whether sync is on. Either goes to the account's page.
struct SettingsAccountCard: View {
    @Environment(\.sid) private var sid
    @ObservedObject var account: AccountController
    @ObservedObject var choices: AccountSyncChoices
    let open: () -> Void

    var body: some View {
        SettingsGroup {
            if let email = account.view.email {
                SettingsCard {
                    SettingsEntryRow(title: email, summary: choices.syncsAnything ? t("ios_sync_on") : t("ios_sync_off"), onClick: open)
                }
            } else {
                SettingsCard {
                    HStack(alignment: .top, spacing: 12) {
                        SidMark(width: 26, tint: sid.brand).padding(.top, 2)
                        VStack(alignment: .leading, spacing: 4) {
                            SettingsText(t("ios_sync_promo_title"), size: 17, weight: 600)
                            SettingsText(t("ios_sync_promo_body"), size: 14.5, color: sid.muted)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(16)
                }
                SettingsButton(t("ios_sync_promo_button"), look: .primary, action: open)
                    .padding(.top, 10)
            }
        }
    }
}
