import SwiftUI

/// One download in the list: the file's name, where it came from, how it is going, and a bar while it runs. A finished
/// or failed download is thrown away by pulling its row to the left; a running one has a button that stops it instead.
struct DownloadRow: View {
    @Environment(\.sid) private var sid
    let download: MobileDownload
    let onOpen: () -> Void
    let onShare: () -> Void
    let onCancel: () -> Void
    let onDelete: () -> Void

    var body: some View {
        let done = download.state == .done
        let running = download.state == .running
        let open: (() -> Void)? = done ? onOpen : nil
        LibrarySwipeRow(identity: download.id, enabled: !running, onThrown: onDelete) {
            LibraryRow(
                onClick: open,
                endPadding: 6,
                lead: { LibraryRowTile(icon: "file") },
                trailing: {
                    if running {
                        LibraryRowButton(icon: "x", label: t("library_download_cancel"), action: onCancel)
                    } else {
                        if done { SidIcon("check", tint: sid.muted) }
                        LibraryRowMenu(label: t("library_options_for", download.fileName)) { close in
                            if done {
                                LibraryPopItem(icon: "ext", label: t("common_open")) {
                                    close()
                                    onOpen()
                                }
                                LibraryPopItem(icon: "share", label: t("common_share")) {
                                    close()
                                    onShare()
                                }
                            }
                            LibraryPopItem(icon: "trash", label: t("common_delete"), danger: true) {
                                close()
                                onDelete()
                            }
                        }
                    }
                }
            ) {
                LibraryRowTitle(download.fileName, lines: 2)
                LibraryRowSub(hostOrAddress(download.address))
                LibraryRowSub(statusText)
                if running { DownloadBar(download: download) }
            }
        }
    }

    /// "12 MB of 40 MB" while it runs, the size and the date when it is done, or what went wrong.
    private var statusText: String {
        let received = Self.size(download.bytes)
        switch download.state {
        case .running:
            if let total = download.total, total > 0 {
                return t("library_download_running_known", received, Self.size(total))
            }
            return t("library_download_running_unknown", received)
        case .done:
            let started = Date(timeIntervalSince1970: TimeInterval(download.startedAt))
            return t("library_download_done_detail", received, Self.started.string(from: started))
        case .failed:
            return t("library_download_failed")
        case .cancelled:
            return t("library_download_canceled")
        }
    }

    private static func size(_ bytes: UInt64) -> String {
        ByteCountFormatter.string(fromByteCount: Int64(clamping: bytes), countStyle: .file)
    }

    private static let started: DateFormatter = {
        let format = DateFormatter()
        format.dateStyle = .medium
        format.timeStyle = .short
        return format
    }()
}

/// The bar under a running download (the design's `.pbar`): known total, a bar that fills; unknown, one that moves.
private struct DownloadBar: View {
    @Environment(\.sid) private var sid
    let download: MobileDownload
    /// How much of the bar the moving piece covers when the total is not known.
    private let segment: CGFloat = 0.4

    var body: some View {
        GeometryReader { bar in
            if let total = download.total, total > 0 {
                let fraction = min(max(CGFloat(download.bytes) / CGFloat(total), 0), 1)
                Capsule()
                    .fill(sid.brand)
                    .frame(width: bar.size.width * fraction)
                    .animation(.linear(duration: 0.2), value: fraction)
            } else {
                TimelineView(.animation) { timeline in
                    // The piece runs from just off the left edge to just off the right one every 1.2 s.
                    let phase = timeline.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.2) / 1.2
                    Capsule()
                        .fill(sid.brand)
                        .frame(width: bar.size.width * segment)
                        .offset(x: bar.size.width * (CGFloat(phase) * (1 + segment) - segment))
                }
            }
        }
        .frame(height: 4)
        .frame(maxWidth: .infinity)
        .background(sid.wash)
        .clipShape(Capsule())
        .padding(.top, 6)
    }
}
