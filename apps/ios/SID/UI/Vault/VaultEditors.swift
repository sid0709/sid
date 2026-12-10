import SwiftUI
import UIKit

// The editors that take the place of the rows in the lists of the vault: one for a password, one for an address, one for a
// payment card. Back returns to the list without saving; Save keeps the record in the Keychain.

/// A labelled box for one value: the label above and the text in a rounded field; for a secret, with an eye that shows it.
struct VaultFormField: View {
    @Environment(\.sid) private var sid
    let label: String
    @Binding var text: String
    var keyboard: UIKeyboardType = .default
    /// No capital letters and no corrections: for addresses, names of accounts, numbers.
    var plain = false
    var secret = false
    @State private var reveal = false

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            SheetText(label, size: 12.5, color: sid.muted, weight: 650)
                .padding(.leading, 4)
            HStack(spacing: 6) {
                input
                if secret {
                    Button { reveal.toggle() } label: {
                        SidIcon(reveal ? "eye-off" : "eye", size: 20, tint: sid.muted)
                            .frame(width: 36, height: 36)
                            .contentShape(Circle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(reveal ? t("ios_vault_hide") : t("ios_vault_show"))
                }
            }
            .padding(.leading, 14)
            .padding(.trailing, secret ? 6 : 14)
            .frame(height: 46)
            .background(sid.wash, in: RoundedRectangle(cornerRadius: 14))
        }
    }

    @ViewBuilder private var input: some View {
        if secret && !reveal {
            SecureField("", text: $text)
                .font(agFont(16))
                .foregroundStyle(sid.ink)
                .tint(sid.ink)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .accessibilityLabel(label)
        } else {
            TextField("", text: $text)
                .font(agFont(16))
                .foregroundStyle(sid.ink)
                .tint(sid.ink)
                .keyboardType(keyboard)
                .textInputAutocapitalization(plain ? .never : .sentences)
                .autocorrectionDisabled(plain)
                .accessibilityLabel(label)
        }
    }
}

/// The head and the foot of an editor: Back and the title, the fields, then Save and, for a record that is kept, Delete (which
/// asks once more).
struct VaultEditorFrame<Fields: View>: View {
    @Environment(\.sid) private var sid
    let title: String
    let canSave: Bool
    let onBack: () -> Void
    let onSave: () -> Void
    var onDelete: (() -> Void)?
    @ViewBuilder let fields: Fields
    @State private var confirming = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 6) {
                Button(action: onBack) {
                    SidIcon("back", size: 22, tint: sid.ink)
                        .frame(width: 40, height: 40)
                        .contentShape(Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(t("ios_vault_back"))
                SheetText(title, size: 19, weight: 700, spacing: -0.02, maxLines: 1)
                    .accessibilityAddTraits(.isHeader)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            VStack(spacing: 12) { fields }
                .padding(.top, 10)
            VStack(spacing: 10) {
                SheetButton(t("ios_vault_save_button"), kind: .primary, action: onSave)
                    .disabled(!canSave)
                    .opacity(canSave ? 1 : 0.5)
                if let onDelete {
                    SheetButton(confirming ? t("ios_vault_delete_confirm") : t("ios_vault_delete"), kind: .danger) {
                        if confirming { onDelete() } else { confirming = true }
                    }
                }
            }
            .padding(.top, 18)
        }
        .animation(.sidGlassQuick, value: confirming)
    }
}

// MARK: - Password

struct LoginEditor: View {
    @Environment(\.sid) private var sid
    let vault: Vault
    let isNew: Bool
    let onDone: () -> Void
    @State private var record: VaultLogin
    @State private var site: String

    init(record: VaultLogin, isNew: Bool, vault: Vault, onDone: @escaping () -> Void) {
        _record = State(initialValue: record)
        _site = State(initialValue: record.host)
        self.vault = vault
        self.isNew = isNew
        self.onDone = onDone
    }

    private var valid: Bool { !VaultHost.key(typed: site).isEmpty && !record.password.isEmpty }

    var body: some View {
        VaultEditorFrame(
            title: isNew ? t("ios_vault_new_password") : record.host, canSave: valid, onBack: onDone, onSave: save,
            onDelete: isNew ? nil : delete
        ) {
            VaultFormField(label: t("ios_vault_website"), text: $site, keyboard: .URL, plain: true)
            VaultFormField(label: t("ios_vault_username"), text: $record.username, keyboard: .emailAddress, plain: true)
            VaultFormField(label: t("ios_vault_password"), text: $record.password, plain: true, secret: true)
            Button(action: generate) {
                HStack(spacing: 8) {
                    SidIcon("sparkles", size: 18, tint: sid.accent)
                    SheetText(t("ios_vault_generate"), size: 14, color: sid.accent, weight: 650)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.leading, 4)
                .frame(minHeight: 36)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        }
    }

    private func save() {
        var next = record
        next.host = VaultHost.key(typed: site)
        next.username = record.username.trimmingCharacters(in: .whitespacesAndNewlines)
        next.modified = Date()
        if vault.keep(next) { onDone() }
    }

    private func delete() {
        vault.remove(.login, id: record.id)
        onDone()
    }

    /// A long password of letters (without the pairs that look alike), digits and a few marks, with at least one of each.
    private func generate() {
        let lower = Array("abcdefghijkmnopqrstuvwxyz")
        let upper = Array("ABCDEFGHJKLMNPQRSTUVWXYZ")
        let digits = Array("23456789")
        let marks = Array("-_!?")
        let all = lower + upper + digits + marks
        var generator = SystemRandomNumberGenerator()
        var chars: [Character] = []
        repeat {
            chars = (0..<20).map { _ in all.randomElement(using: &generator) ?? "a" }
        } while !(chars.contains { lower.contains($0) } && chars.contains { upper.contains($0) } && chars.contains { digits.contains($0) })
        record.password = String(chars)
    }
}

// MARK: - Address

struct AddressEditor: View {
    let vault: Vault
    let isNew: Bool
    let onDone: () -> Void
    @State private var record: VaultAddress

    init(record: VaultAddress, isNew: Bool, vault: Vault, onDone: @escaping () -> Void) {
        _record = State(initialValue: record)
        self.vault = vault
        self.isNew = isNew
        self.onDone = onDone
    }

    var body: some View {
        VaultEditorFrame(
            title: isNew ? t("ios_vault_new_address") : record.title, canSave: !record.isEmpty, onBack: onDone, onSave: save,
            onDelete: isNew ? nil : delete
        ) {
            VaultFormField(label: t("ios_vault_label"), text: $record.label)
            VaultFormField(label: t("ios_vault_name"), text: $record.name)
            VaultFormField(label: t("ios_vault_organization"), text: $record.organization)
            VaultFormField(label: t("ios_vault_street"), text: $record.street)
            VaultFormField(label: t("ios_vault_street2"), text: $record.street2)
            VaultFormField(label: t("ios_vault_city"), text: $record.city)
            VaultFormField(label: t("ios_vault_region"), text: $record.region)
            VaultFormField(label: t("ios_vault_postal"), text: $record.postal, plain: true)
            VaultFormField(label: t("ios_vault_country"), text: $record.country)
            VaultFormField(label: t("ios_vault_phone"), text: $record.phone, keyboard: .phonePad, plain: true)
            VaultFormField(label: t("ios_vault_email"), text: $record.email, keyboard: .emailAddress, plain: true)
        }
    }

    private func save() {
        var next = record
        next.modified = Date()
        if vault.keep(next) { onDone() }
    }

    private func delete() {
        vault.remove(.address, id: record.id)
        onDone()
    }
}

// MARK: - Card

struct CardEditor: View {
    let vault: Vault
    let isNew: Bool
    let onDone: () -> Void
    @State private var record: VaultCard

    init(record: VaultCard, isNew: Bool, vault: Vault, onDone: @escaping () -> Void) {
        _record = State(initialValue: record)
        self.vault = vault
        self.isNew = isNew
        self.onDone = onDone
    }

    private static func digits(_ text: String) -> String { text.filter { $0.isASCII && $0.isNumber } }

    private var valid: Bool {
        guard (12...19).contains(Self.digits(record.number).count) else { return false }
        guard let month = Int(Self.digits(record.month)), (1...12).contains(month) else { return false }
        let year = Self.digits(record.year).count
        return year == 2 || year == 4
    }

    var body: some View {
        VaultEditorFrame(
            title: isNew ? t("ios_vault_new_card") : record.title, canSave: valid, onBack: onDone, onSave: save,
            onDelete: isNew ? nil : delete
        ) {
            VaultFormField(label: t("ios_vault_label"), text: $record.label)
            VaultFormField(label: t("ios_vault_card_holder"), text: $record.holder)
            VaultFormField(label: t("ios_vault_card_number"), text: $record.number, keyboard: .numberPad, plain: true)
            HStack(spacing: 12) {
                VaultFormField(label: t("ios_vault_card_month"), text: $record.month, keyboard: .numberPad, plain: true)
                VaultFormField(label: t("ios_vault_card_year"), text: $record.year, keyboard: .numberPad, plain: true)
            }
            SheetHint(t("ios_vault_card_note"))
        }
    }

    private func save() {
        var next = record
        next.number = Self.digits(record.number)
        next.month = String(format: "%02d", Int(Self.digits(record.month)) ?? 1)
        let year = Self.digits(record.year)
        next.year = year.count == 2 ? "20" + year : year
        next.modified = Date()
        if vault.keep(next) { onDone() }
    }

    private func delete() {
        vault.remove(.card, id: record.id)
        onDone()
    }
}
