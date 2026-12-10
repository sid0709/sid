import SwiftUI

/// The tabs that were closed for resting too long, the last one first: a tap opens one again, the cross forgets it. At the
/// foot, open them all or empty the archive.
struct TabArchiveSheet: View {
    @Environment(\.sid) private var sid
    @Environment(\.sheetDismiss) private var dismiss
    @ObservedObject var extras: TabExtras

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SwitcherText(t("ios_tx_archive_title"), size: 20, weight: 700, color: sid.ink, spacing: -0.02)
                .padding(EdgeInsets(top: 4, leading: 4, bottom: 4, trailing: 4))
            SheetHint(t("ios_tx_archive_hint")).padding(.bottom, 12)
            if extras.archive.isEmpty {
                SheetText(t("ios_tx_archive_empty"), size: 14.5, color: sid.muted, align: .center)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 28)
            } else {
                SheetList {
                    ForEach(extras.archive) { item in
                        ArchivedRow(item: item, open: { open(item) }, forget: { extras.forget(item) })
                    }
                }
                HStack(spacing: 10) {
                    SheetButton(t("ios_tx_archive_clear"), kind: .danger) { extras.clearArchive() }
                    SheetButton(t("ios_tx_archive_open_all"), kind: .primary) {
                        dismiss(then: { extras.reopenAll() })
                    }
                }
                .padding(.top, 14)
            }
        }
        .animation(.sidGlassQuick, value: extras.archive.count)
    }

    private func open(_ item: ArchivedTab) {
        dismiss(then: { extras.reopen(item) })
    }
}

/// One archived tab: the site's tile, its name, when it was closed, and a cross.
private struct ArchivedRow: View {
    @Environment(\.sid) private var sid
    let item: ArchivedTab
    let open: () -> Void
    let forget: () -> Void

    private var host: String { displayHost(address: item.address) }
    private var title: String { item.title.isEmpty ? (host.isEmpty ? item.address : host) : item.title }

    private var when: String {
        let formatter = RelativeDateTimeFormatter()
        formatter.unitsStyle = .short
        return formatter.localizedString(for: item.closed, relativeTo: Date())
    }

    var body: some View {
        HStack(spacing: 4) {
            Button(action: open) {
                HStack(spacing: 14) {
                    SiteFav(host: host, label: host, size: 34, radius: 10, fontSize: 15)
                    VStack(alignment: .leading, spacing: 0) {
                        SheetText(title, size: 15.5, maxLines: 1)
                        SheetText("\(host) · \(when)", size: 12.5, color: sid.muted, maxLines: 1)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.leading, 16)
                .frame(minHeight: 60)
                .contentShape(Rectangle())
            }
            .buttonStyle(SheetTapStyle(shape: Rectangle()))
            .accessibilityLabel(title)
            .accessibilityHint(t("ios_tx_archive_open_hint"))
            Button(action: forget) {
                SidIcon("x", size: 18, tint: sid.muted).frame(width: 44, height: 44)
            }
            .buttonStyle(.plain)
            .padding(.trailing, 6)
            .accessibilityLabel(t("ios_tx_archive_forget"))
        }
        .overlay(alignment: .top) { sid.line.frame(height: 1).padding(.leading, 64).allowsHitTesting(false) }
    }
}
