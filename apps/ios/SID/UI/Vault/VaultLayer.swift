import SwiftUI

/// What the vault draws over the page, between the bars: the bar that fills a form from what is saved, and, when a password
/// was just sent, the sheet that asks whether to keep it.
struct VaultLayer: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        VaultLayerContent(vault: store.vault)
    }
}

private struct VaultLayerContent: View {
    @ObservedObject var vault: Vault
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        ZStack {
            if let offer = vault.offer {
                FillBar(offer: offer) { vault.fill($0) }
                    .frame(maxHeight: .infinity, alignment: .bottom)
                    .padding(.bottom, 6)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
            if let ask = vault.saveAsk {
                SidSheet(onDismiss: { vault.declineSave(ask, never: false) }, label: t("ios_vault_save_title")) {
                    SaveAskSheet(ask: ask, vault: vault)
                }
                .id(ask.id)
            }
        }
        .animation(.sidGlass, value: vault.offer)
        .onChange(of: store.state.active?.id) { _, id in vault.tabChanged(to: id) }
    }
}

// MARK: - The bar over the keyboard

/// Glass chips over the page, one for each thing that is saved for the field in front: a password for this site, an address,
/// a card. A tap asks for Face ID and then fills the form.
private struct FillBar: View {
    @Environment(\.sid) private var sid
    let offer: FillOffer
    let onPick: (FillChip) -> Void

    private var icon: String {
        switch offer.kind {
        case .login: return "key"
        case .address: return "person"
        case .card: return "card"
        }
    }

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            SidGlassGroup(spacing: 8) {
                HStack(spacing: 8) {
                    ForEach(offer.chips) { chip in
                        Button { onPick(chip) } label: { face(chip) }
                            .sidGlassTouch()
                            .sidPane(Capsule(), interactive: true, fallback: SidGlassFallback(wash: sid.chrome, line: sid.line))
                            .sidGlassMaterialize()
                            .accessibilityHint(t("ios_vault_fill_hint"))
                    }
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
            }
        }
    }

    private func face(_ chip: FillChip) -> some View {
        HStack(spacing: 10) {
            SidIcon(icon, size: 20, tint: sid.accent)
            VStack(alignment: .leading, spacing: 0) {
                SheetText(chip.title, size: 14.5, weight: 650, maxLines: 1)
                if !chip.subtitle.isEmpty {
                    SheetText(chip.subtitle, size: 11.5, color: sid.muted, maxLines: 1)
                }
            }
        }
        .padding(.horizontal, 16)
        .frame(height: 48)
        .contentShape(Capsule())
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Keep this password?

/// "Save password for example.com?" with the user name and the password (hidden until the person looks), then Save, Not now
/// and Never for this site. For a password that changed the same sheet says Update.
private struct SaveAskSheet: View {
    @Environment(\.sid) private var sid
    @Environment(\.sheetDismiss) private var dismiss
    let ask: SaveAsk
    let vault: Vault
    @State private var reveal = false

    private var update: Bool { ask.replacing != nil }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 12) {
                SiteFav(host: ask.host, label: ask.host, size: 42, radius: 12, fontSize: 18)
                VStack(alignment: .leading, spacing: 1) {
                    SheetText(update ? t("ios_vault_update_title") : t("ios_vault_save_title"), size: 19, weight: 700, spacing: -0.02)
                        .accessibilityAddTraits(.isHeader)
                    SheetText(ask.host, size: 13.5, color: sid.muted, maxLines: 1)
                }
            }
            .padding(EdgeInsets(top: 4, leading: 4, bottom: 14, trailing: 4))
            SheetList {
                SheetRow(
                    ask.username.isEmpty ? t("ios_vault_no_username") : ask.username, icon: "person", small: t("ios_vault_username"))
                SheetRow(
                    reveal ? ask.password : String(repeating: "•", count: min(ask.password.count, 12)), icon: "key",
                    small: t("ios_vault_password"), action: { reveal.toggle() }
                ) {
                    SidIcon(reveal ? "eye-off" : "eye", size: 20, tint: sid.muted)
                }
            }
            SheetHint(t("ios_vault_save_hint"))
            VStack(spacing: 10) {
                SheetButton(update ? t("ios_vault_update") : t("ios_vault_save"), kind: .primary, icon: "key") {
                    dismiss(then: { vault.acceptSave(ask) })
                }
                HStack(spacing: 10) {
                    SheetButton(t("ios_vault_not_now")) { dismiss() }
                    SheetButton(t("ios_vault_never")) { dismiss(then: { vault.declineSave(ask, never: true) }) }
                }
            }
            .padding(.top, 16)
        }
    }
}
