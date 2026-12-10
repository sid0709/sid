import SwiftUI

// The three lists of Settings: saved passwords, addresses and payment cards. Each is one sheet that shows the rows and, when a
// row (or the plus) is pressed, an editor in their place. The records are read from the Keychain when the sheet comes up and
// after each change, and held only while the sheet is open.

/// The frame of a list: the title with a glass plus, one line about where things are kept, and the rows or a word that there are
/// none.
private struct VaultListFrame<Rows: View>: View {
    @Environment(\.sid) private var sid
    let title: String
    let hint: String
    let emptyText: String
    let emptyIcon: String
    let isEmpty: Bool
    let onAdd: () -> Void
    /// A search box over the rows, for a long list.
    var search: Binding<String>?
    @ViewBuilder let rows: Rows

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 10) {
                SheetText(title, size: 20, weight: 700, spacing: -0.02)
                    .accessibilityAddTraits(.isHeader)
                    .frame(maxWidth: .infinity, alignment: .leading)
                SidGlassIconButton(icon: "plus", description: t("ios_vault_add"), size: 40, iconSize: 20, action: onAdd)
            }
            .padding(EdgeInsets(top: 0, leading: 4, bottom: 0, trailing: 0))
            SheetHint(hint).padding(.bottom, 12)
            if let search {
                SheetField(text: search, label: t("ios_vault_search"), icon: "search").padding(.bottom, 12)
            }
            if isEmpty {
                VStack(spacing: 10) {
                    SidIcon(emptyIcon, size: 30, tint: sid.muted)
                    SheetText(emptyText, size: 14.5, color: sid.muted, align: .center)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 30)
            } else {
                SheetList { rows }
            }
        }
    }
}

/// One row of a list: a picture, what the record is called, a smaller line, and a chevron.
private struct VaultRow<Leading: View>: View {
    @Environment(\.sid) private var sid
    let title: String
    let subtitle: String
    let action: () -> Void
    @ViewBuilder let leading: Leading

    var body: some View {
        Button(action: action) {
            HStack(spacing: 14) {
                leading
                VStack(alignment: .leading, spacing: 0) {
                    SheetText(title, size: 15.5, maxLines: 1)
                    if !subtitle.isEmpty { SheetText(subtitle, size: 12.5, color: sid.muted, maxLines: 1) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                SheetChevron()
            }
            .padding(.horizontal, 16)
            .frame(minHeight: 60)
            .frame(maxWidth: .infinity)
            .contentShape(Rectangle())
        }
        .buttonStyle(SheetTapStyle(shape: Rectangle()))
        .overlay(alignment: .top) { sid.line.frame(height: 1).padding(.leading, 64).allowsHitTesting(false) }
    }
}

// MARK: - Passwords

struct PasswordsSheet: View {
    @Environment(\.sid) private var sid
    @ObservedObject var vault: Vault
    @ObservedObject private var prefs = VaultPrefs.shared
    @State private var items: [VaultLogin] = []
    @State private var query = ""
    @State private var editing: VaultLogin?
    @State private var creating = false

    private var shown: [VaultLogin] {
        let words = query.trimmingCharacters(in: .whitespaces).lowercased()
        guard !words.isEmpty else { return items }
        return items.filter { $0.host.contains(words) || $0.username.lowercased().contains(words) }
    }

    var body: some View {
        Group {
            if let record = editing {
                LoginEditor(record: record, isNew: creating, vault: vault, onDone: { finish() })
                    .transition(.move(edge: .trailing).combined(with: .opacity))
            } else {
                list.transition(.move(edge: .leading).combined(with: .opacity))
            }
        }
        .animation(.sidGlassQuick, value: editing?.id)
        .onAppear(perform: reload)
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: 0) {
            VaultListFrame(
                title: t("ios_vault_passwords"), hint: t("ios_vault_passwords_hint"), emptyText: t("ios_vault_passwords_empty"),
                emptyIcon: "key", isEmpty: items.isEmpty,
                onAdd: {
                    creating = true
                    editing = VaultLogin(host: "", username: "", password: "")
                },
                search: items.count > 6 ? $query : nil
            ) {
                ForEach(shown) { login in
                    VaultRow(title: login.host, subtitle: login.username.isEmpty ? t("ios_vault_no_username") : login.username, action: {
                        creating = false
                        editing = login
                    }) {
                        SiteFav(host: login.host, label: login.host, size: 34, radius: 10, fontSize: 15)
                    }
                }
            }
            if !prefs.never.isEmpty { neverList }
        }
    }

    /// The sites the person said never to offer saving for, each with a cross to take it back.
    private var neverList: some View {
        VStack(alignment: .leading, spacing: 0) {
            SheetCaption(t("ios_vault_never_heading")).padding(.top, 18)
            SheetList {
                ForEach(prefs.never, id: \.self) { host in
                    HStack(spacing: 4) {
                        SheetText(host, size: 15, maxLines: 1)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.leading, 16)
                        Button { prefs.setNever(host, false) } label: {
                            SidIcon("x", size: 18, tint: sid.muted).frame(width: 44, height: 44)
                        }
                        .buttonStyle(.plain)
                        .padding(.trailing, 6)
                        .accessibilityLabel(t("ios_vault_never_remove", host))
                    }
                    .frame(minHeight: 48)
                    .overlay(alignment: .top) { sid.line.frame(height: 1).padding(.leading, 16).allowsHitTesting(false) }
                }
            }
        }
    }

    private func reload() { items = vault.logins() }

    private func finish() {
        editing = nil
        reload()
    }
}

// MARK: - Addresses

struct AddressesSheet: View {
    @Environment(\.sid) private var sid
    @ObservedObject var vault: Vault
    @State private var items: [VaultAddress] = []
    @State private var editing: VaultAddress?
    @State private var creating = false

    var body: some View {
        Group {
            if let record = editing {
                AddressEditor(record: record, isNew: creating, vault: vault, onDone: { finish() })
                    .transition(.move(edge: .trailing).combined(with: .opacity))
            } else {
                list.transition(.move(edge: .leading).combined(with: .opacity))
            }
        }
        .animation(.sidGlassQuick, value: editing?.id)
        .onAppear(perform: reload)
    }

    private var list: some View {
        VaultListFrame(
            title: t("ios_vault_addresses"), hint: t("ios_vault_addresses_hint"), emptyText: t("ios_vault_addresses_empty"),
            emptyIcon: "person", isEmpty: items.isEmpty,
            onAdd: {
                creating = true
                editing = VaultAddress()
            }
        ) {
            ForEach(items) { address in
                VaultRow(title: address.title, subtitle: address.summary, action: {
                    creating = false
                    editing = address
                }) {
                    SidIcon("person", size: 20, tint: sid.brand)
                        .frame(width: 34, height: 34)
                        .background(sid.wash, in: RoundedRectangle(cornerRadius: 10))
                }
            }
        }
    }

    private func reload() { items = vault.addresses() }

    private func finish() {
        editing = nil
        reload()
    }
}

// MARK: - Cards

struct CardsSheet: View {
    @Environment(\.sid) private var sid
    @ObservedObject var vault: Vault
    @State private var items: [VaultCard] = []
    @State private var editing: VaultCard?
    @State private var creating = false

    var body: some View {
        Group {
            if let record = editing {
                CardEditor(record: record, isNew: creating, vault: vault, onDone: { finish() })
                    .transition(.move(edge: .trailing).combined(with: .opacity))
            } else {
                list.transition(.move(edge: .leading).combined(with: .opacity))
            }
        }
        .animation(.sidGlassQuick, value: editing?.id)
        .onAppear(perform: reload)
    }

    private var list: some View {
        VaultListFrame(
            title: t("ios_vault_cards"), hint: t("ios_vault_cards_hint"), emptyText: t("ios_vault_cards_empty"),
            emptyIcon: "card", isEmpty: items.isEmpty,
            onAdd: {
                creating = true
                editing = VaultCard()
            }
        ) {
            ForEach(items) { card in
                VaultRow(title: card.title, subtitle: [card.brand, card.masked, card.expiry].filter { !$0.isEmpty }.joined(separator: " · "), action: {
                    creating = false
                    editing = card
                }) {
                    SidIcon("card", size: 20, tint: sid.brand)
                        .frame(width: 34, height: 34)
                        .background(sid.wash, in: RoundedRectangle(cornerRadius: 10))
                }
            }
        }
    }

    private func reload() { items = vault.cards() }

    private func finish() {
        editing = nil
        reload()
    }
}
