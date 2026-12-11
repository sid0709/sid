import SwiftUI
import UniformTypeIdentifiers

/// The group of Settings for web extensions: the ones added (a switch each; a tap opens what it asks for and where it may
/// act), and Add an extension, which takes a folder or a zip from Files. Not shown in private mode.
struct ExtensionsSettingsGroup: View {
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        if !store.state.privateMode {
            ExtensionsList(extensions: store.extensions)
        }
    }
}

private struct ExtensionsList: View {
    @ObservedObject var extensions: WebExtensions
    @State private var importing = false
    @State private var shown: InstalledExtension?

    var body: some View {
        SettingsGroup(title: t("ios_ext_heading")) {
            if !WebExtensions.supported {
                SettingsCard { SettingsRow(title: t("ios_ext_needs_ios"), enabled: false) }
            } else {
                if !extensions.installed.isEmpty {
                    SettingsCard {
                        ForEach(extensions.installed) { item in
                            SettingsRow(title: item.name, summary: summary(item), onClick: { shown = item }) {
                                Toggle(item.name, isOn: Binding(get: { item.enabled }, set: { extensions.setEnabled(item.id, $0) }))
                                    .labelsHidden()
                            }
                        }
                    }
                    .padding(.bottom, 12)
                }
                SettingsButton(t("ios_ext_add"), icon: "plus", spinning: extensions.busy, enabled: !extensions.busy) {
                    importing = true
                }
                SettingsNote(t("ios_ext_note"))
            }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.folder, .zip]) { result in
            if case .success(let url) = result { extensions.read(url) }
        }
        .alert(
            t("ios_ext_confirm_title", extensions.pending?.name ?? ""),
            isPresented: Binding(get: { extensions.pending != nil }, set: { if !$0 { extensions.cancelPending() } }),
            presenting: extensions.pending
        ) { _ in
            Button(t("ios_ext_allow_everywhere")) { extensions.confirm(allSites: true) }
            Button(t("ios_ext_allow_chosen")) { extensions.confirm(allSites: false) }
            Button(t("common_cancel"), role: .cancel) { extensions.cancelPending() }
        } message: { pending in
            Text(question(pending))
        }
        .alert(
            t("ios_ext_heading"),
            isPresented: Binding(get: { extensions.failure != nil }, set: { if !$0 { extensions.failure = nil } })
        ) {
            Button(t("common_ok")) { extensions.failure = nil }
        } message: {
            Text(extensions.failure ?? "")
        }
        .sheet(item: $shown) { item in
            ExtensionSheet(extensions: extensions, id: item.id)
        }
    }

    private func summary(_ item: InstalledExtension) -> String {
        let sites = item.allSites ? t("ios_ext_all_sites") : tplural("ios_ext_sites_count", item.sites.count)
        return item.version.isEmpty ? sites : t("ios_ext_version", item.version) + " · " + sites
    }

    /// What the install question says: what the extension asks to use, and where.
    private func question(_ pending: PendingExtension) -> String {
        var lines: [String] = []
        if !pending.permissions.isEmpty { lines.append(t("ios_ext_confirm_permissions", pending.permissions.joined(separator: ", "))) }
        lines.append(pending.sites.isEmpty
            ? t("ios_ext_confirm_no_sites") : t("ios_ext_confirm_sites", pending.sites.prefix(12).joined(separator: ", ")))
        if !pending.problems.isEmpty { lines.append(t("ios_ext_problems", pending.problems.joined(separator: " "))) }
        return lines.joined(separator: "\n\n")
    }
}

/// One extension: on or off, its version and words, what it may use, where it may act (every site it asks for, or the sites
/// allowed one by one, which can be taken back here), its own settings page, and Remove.
private struct ExtensionSheet: View {
    @ObservedObject var extensions: WebExtensions
    let id: String
    @Environment(\.dismiss) private var dismiss
    @State private var confirmRemove = false

    var body: some View {
        NavigationStack {
            Form {
                if let item = extensions.item(id) {
                    content(item, details: extensions.details(id))
                }
            }
            .navigationTitle(extensions.item(id)?.name ?? "")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) { Button(t("common_done")) { dismiss() } }
            }
            .confirmationDialog(
                t("ios_ext_remove_confirm", extensions.item(id)?.name ?? ""), isPresented: $confirmRemove, titleVisibility: .visible
            ) {
                Button(t("ios_ext_remove"), role: .destructive) {
                    extensions.remove(id)
                    dismiss()
                }
            }
        }
    }

    @ViewBuilder
    private func content(_ item: InstalledExtension, details: ExtensionDetails?) -> some View {
        Section {
            Toggle(t("common_on"), isOn: Binding(get: { item.enabled }, set: { extensions.setEnabled(id, $0) }))
            if !item.version.isEmpty { LabeledContent(t("ios_ext_version_label"), value: item.version) }
        } footer: {
            if let words = details?.description, !words.isEmpty { Text(words) }
        }
        if let details, !details.permissions.isEmpty {
            Section(t("ios_ext_permissions")) {
                ForEach(details.permissions, id: \.self) { Text($0) }
            }
        }
        Section {
            Picker(t("ios_ext_site_access"), selection: Binding(get: { item.allSites }, set: { extensions.setAllSites(id, $0) })) {
                Text(t("ios_ext_all_sites")).tag(true)
                Text(t("ios_ext_some_sites")).tag(false)
            }
            if !item.allSites {
                if item.sites.isEmpty {
                    Text(t("ios_ext_no_sites_yet")).foregroundStyle(.secondary)
                } else {
                    ForEach(item.sites, id: \.self) { site in Text(site) }
                        .onDelete { offsets in
                            for site in offsets.map({ item.sites[$0] }) { extensions.setSite(id, host: site, allowed: false) }
                        }
                }
            }
        } header: {
            Text(t("ios_ext_site_access"))
        } footer: {
            if let details, !details.sites.isEmpty { Text(t("ios_ext_confirm_sites", details.sites.joined(separator: ", "))) }
        }
        if details?.hasOptionsPage == true {
            Section {
                Button(t("ios_ext_options")) { extensions.openOptions(id) }
            }
        }
        if let problems = details?.problems, !problems.isEmpty {
            Section { Text(t("ios_ext_problems", problems.joined(separator: " "))).foregroundStyle(.secondary) }
        }
        Section {
            Button(t("ios_ext_remove"), role: .destructive) { confirmRemove = true }
        }
    }
}

/// The rows the page menu gets for the extensions that are on: each one's button (its popup or its click) and, where it
/// acts only on chosen sites, a switch for this site. Nothing in a private tab, nothing when no extension is on.
struct ExtensionsMenuGroup: View {
    let onPage: Bool
    @EnvironmentObject private var store: BrowserStore

    var body: some View {
        if onPage, WebExtensions.supported, !store.state.privateMode, let tab = store.state.active, !tab.private {
            ExtensionMenuRows(extensions: store.extensions, tab: tab)
        }
    }
}

private struct ExtensionMenuRows: View {
    @ObservedObject var extensions: WebExtensions
    let tab: MobileTab
    @Environment(\.sheetDismiss) private var dismiss

    var body: some View {
        let entries = extensions.menuEntries(for: tab)
        if !entries.isEmpty {
            SheetList {
                ForEach(entries) { entry in
                    SheetRow(entry.name, icon: "puzzle", small: state(entry)) {
                        HStack(spacing: 10) {
                            if !entry.allSites && entry.asksForSite {
                                Toggle(t("ios_ext_allow_site"), isOn: Binding(
                                    get: { entry.allowedHere },
                                    set: { extensions.setSite(entry.id, host: entry.host, allowed: $0) }))
                                    .labelsHidden()
                            }
                            if entry.actionLabel != nil {
                                SheetChip(icon: "arrow-r", description: entry.actionLabel ?? entry.name) {
                                    dismiss(then: { extensions.performAction(entry.id, tabID: tab.id) })
                                }
                                .disabled(!entry.actionEnabled)
                            }
                        }
                    }
                }
            }
            .padding(.top, 12)
            .id(extensions.actionsVersion)
        }
    }

    private func state(_ entry: ExtensionMenuEntry) -> String {
        let site = entry.allowedHere ? t("ios_ext_on_site") : t("ios_ext_off_site")
        return entry.badge.isEmpty ? site : entry.badge + " · " + site
    }
}
