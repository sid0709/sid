import SwiftUI

/// What a tab shows before it has a page: a search box, the sites the person visits most, and shortcuts to the
/// library. A private tab explains what private means instead.
struct NewTabPage: View {
    @EnvironmentObject private var store: BrowserStore
    let isPrivate: Bool
    let onSearch: () -> Void

    private let columns = [GridItem(.adaptive(minimum: 76), spacing: 12, alignment: .top)]

    var body: some View {
        let _ = store.libraryVersion
        ScrollView {
            VStack(spacing: 24) {
                Button(action: onSearch) {
                    HStack(spacing: 10) {
                        Image(systemName: "magnifyingglass")
                        Text(t("newtab_search_hint")).lineLimit(1)
                        Spacer(minLength: 0)
                    }
                    .foregroundStyle(.secondary)
                    .padding(14)
                    .background(Color(.secondarySystemBackground), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                }
                .buttonStyle(.plain)
                .accessibilityLabel(t("newtab_search_hint"))
                if isPrivate {
                    privateExplanation
                } else {
                    sites
                    shortcuts
                }
            }
            .padding(20)
            .frame(maxWidth: 640)
            .frame(maxWidth: .infinity)
        }
        .background(isPrivate ? Color.purple.opacity(0.08) : Color(.systemBackground))
        .scrollDismissesKeyboard(.interactively)
    }

    @ViewBuilder
    private var sites: some View {
        let sites = store.library.topSites(limit: 8)
        if !sites.isEmpty {
            LazyVGrid(columns: columns, spacing: 16) {
                ForEach(sites, id: \.address) { site in
                    Button { store.openInActive(site.address) } label: {
                        VStack(spacing: 6) {
                            ZStack {
                                Circle().fill(Color(.secondarySystemBackground))
                                Text(initial(of: site)).font(.title3.weight(.semibold)).foregroundStyle(.secondary)
                            }
                            .frame(width: 54, height: 54)
                            Text(label(of: site)).font(.caption).lineLimit(2).multilineTextAlignment(.center)
                        }
                        .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.plain)
                    .contextMenu {
                        Button(role: .destructive) {
                            if !store.library.removeShortcut(address: site.address) {
                                _ = store.library.removeVisit(address: site.address)
                            }
                            store.libraryChanged()
                        } label: { Label(t("common_remove"), systemImage: "trash") }
                    }
                    .accessibilityLabel(label(of: site))
                    .accessibilityAction(named: t("common_remove")) {
                        if !store.library.removeShortcut(address: site.address) {
                            _ = store.library.removeVisit(address: site.address)
                        }
                        store.libraryChanged()
                    }
                }
            }
        }
    }

    private var shortcuts: some View {
        HStack(spacing: 12) {
            shortcut("book", t("newtab_bookmarks"), .bookmarks)
            shortcut("clock", t("newtab_history"), .history)
            shortcut("list.bullet", t("newtab_reading_list"), .readingList)
            shortcut("arrow.down.circle", t("newtab_downloads"), .downloads)
        }
    }

    private func shortcut(_ symbol: String, _ title: String, _ overlay: Overlay) -> some View {
        Button { store.overlay = overlay } label: {
            VStack(spacing: 6) {
                Image(systemName: symbol).font(.title3)
                Text(title).font(.caption).lineLimit(1).minimumScaleFactor(0.7)
            }
            .frame(maxWidth: .infinity, minHeight: 64)
            .background(Color(.secondarySystemBackground), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
        .buttonStyle(.plain)
    }

    private var privateExplanation: some View {
        VStack(spacing: 14) {
            Image(systemName: "eyeglasses").font(.system(size: 44)).foregroundStyle(.purple)
            Text(t("newtab_private_title")).font(.title2.weight(.semibold))
            Text(t("newtab_private_not_saved"))
            Text(t("newtab_private_kept"))
            Text(t("newtab_private_visible")).foregroundStyle(.secondary)
        }
        .multilineTextAlignment(.center)
        .padding(.top, 24)
    }

    private func label(of site: MobileSite) -> String {
        site.title.isEmpty ? displayHost(address: site.address) : site.title
    }

    private func initial(of site: MobileSite) -> String {
        let host = displayHost(address: site.address)
        return String((host.isEmpty ? label(of: site) : host).prefix(1)).uppercased()
    }
}
