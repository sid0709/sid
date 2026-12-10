import SwiftUI

/// "Translate into": the languages the system translates into, in a sheet of the system's own list. The language pages are
/// translated into stands first, checked, with the device's language and the person's other preferred languages; then all
/// of them, which a search narrows. A choice translates the page in front and is kept for the next pages.
struct TranslateLanguageSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.sid) private var sid
    @ObservedObject var translator: PageTranslator
    /// Why the choice opened on its own, shown above the list (the page was in the chosen language already).
    let note: String?
    let onPick: (Locale.Language) -> Void
    @State private var query = ""

    var body: some View {
        let all = translator.languages
        let chosen = PageTranslator.fitted(PageTranslator.target, among: all)
        let suggested = suggestions(all, chosen: chosen)
        NavigationStack {
            List {
                if let note, query.isEmpty {
                    Section { Text(note).foregroundStyle(.secondary) }
                }
                if query.isEmpty && !suggested.isEmpty {
                    Section(t("ios_tr_suggested")) {
                        ForEach(suggested, id: \.maximalIdentifier) { row($0, chosen: chosen) }
                    }
                }
                Section(t("ios_tr_all")) {
                    ForEach(matching(all), id: \.maximalIdentifier) { row($0, chosen: chosen) }
                }
            }
            .overlay { if all.isEmpty { ProgressView() } }
            .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always))
            .navigationTitle(t("ios_tr_into"))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(t("common_cancel")) { dismiss() } }
            }
        }
        .tint(sid.accent)
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .task { await translator.loadLanguages() }
    }

    /// The chosen language, the device's, and the person's other preferred languages, as the system supports them.
    private func suggestions(_ all: [Locale.Language], chosen: Locale.Language) -> [Locale.Language] {
        guard !all.isEmpty else { return [] }
        let wanted = [chosen, PageTranslator.deviceLanguage] + Locale.preferredLanguages.map { Locale.Language(identifier: $0) }
        let known = Set(all.map(\.maximalIdentifier))
        var seen = Set<String>()
        return wanted
            .map { PageTranslator.fitted($0, among: all) }
            .filter { known.contains($0.maximalIdentifier) && seen.insert($0.maximalIdentifier).inserted }
    }

    /// The languages whose name, in the person's language or in their own, has the words searched for.
    private func matching(_ all: [Locale.Language]) -> [Locale.Language] {
        let words = query.trimmingCharacters(in: .whitespaces)
        guard !words.isEmpty else { return all }
        return all.filter {
            PageTranslator.name(of: $0).localizedCaseInsensitiveContains(words)
                || PageTranslator.ownName(of: $0).localizedCaseInsensitiveContains(words)
        }
    }

    private func row(_ language: Locale.Language, chosen: Locale.Language) -> some View {
        let picked = language.maximalIdentifier == chosen.maximalIdentifier
        let name = PageTranslator.name(of: language)
        let own = PageTranslator.ownName(of: language)
        return Button {
            dismiss()
            onPick(language)
        } label: {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(name).foregroundStyle(.primary)
                    if own != name { Text(own).font(.footnote).foregroundStyle(.secondary) }
                }
                Spacer(minLength: 8)
                if picked { Image(systemName: "checkmark").fontWeight(.semibold).foregroundStyle(sid.accent) }
            }
            .contentShape(Rectangle())
        }
        .accessibilityAddTraits(picked ? .isSelected : [])
    }
}

/// The Settings row that picks the language pages are translated into: the system's menu picker, the device's language
/// first.
struct TranslateTargetRow: View {
    @Environment(\.sid) private var sid
    @ObservedObject var translator: PageTranslator
    @ObservedObject private var prefs = TranslatePrefs.shared

    var body: some View {
        SettingsStaticRow(minHeight: 60) {
            SettingsSummaryRow(title: t("ios_tr_into"))
            Picker(t("ios_tr_into"), selection: $prefs.target) {
                Text(t("ios_tr_device", PageTranslator.name(of: PageTranslator.deviceLanguage))).tag("")
                ForEach(translator.languages, id: \.maximalIdentifier) { language in
                    Text(PageTranslator.name(of: language)).tag(language.maximalIdentifier)
                }
            }
            .pickerStyle(.menu)
            .labelsHidden()
            .tint(sid.accent)
            .fixedSize()
        }
        .task { await translator.loadLanguages() }
    }
}
