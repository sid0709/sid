import SwiftUI

/// One download in the list: the file's name, where it came from, how it is going, and a bar while it runs.
struct DownloadRow: View {
    let download: MobileDownload
    let onOpen: () -> Void
    let onCancel: () -> Void

    private var running: Bool { download.state == .running }

    var body: some View {
        if download.state == .done {
            Button(action: onOpen) { content }
                .buttonStyle(.plain)
        } else {
            content
        }
    }

    private var content: some View {
        HStack(alignment: .top, spacing: 12) {
            Image(systemName: icon)
                .font(.title3)
                .foregroundStyle(.secondary)
                .frame(minWidth: 28)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 3) {
                Text(download.fileName)
                    .font(.body)
                    .lineLimit(2)
                    .truncationMode(.middle)
                Text(hostOrAddress(download.address))
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                Text(statusText)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                if running {
                    progressBar
                        .padding(.top, 4)
                }
            }
            .accessibilityElement(children: .combine)
            Spacer(minLength: 0)
            if running {
                Button(action: onCancel) {
                    Image(systemName: "xmark.circle.fill")
                        .font(.title3)
                        .foregroundStyle(.secondary)
                }
                .buttonStyle(.borderless)
                .accessibilityLabel(t("library_download_cancel"))
            }
        }
        .contentShape(Rectangle())
    }

    private var icon: String {
        switch download.state {
        case .running: return "arrow.down.circle"
        case .done: return "doc"
        case .failed: return "exclamationmark.triangle"
        case .cancelled: return "xmark.circle"
        }
    }

    /// Known total: a bar that fills; unknown: one that moves.
    @ViewBuilder
    private var progressBar: some View {
        if let total = download.total, total > 0 {
            ProgressView(value: min(Double(download.bytes), Double(total)), total: Double(total))
        } else {
            ProgressView()
                .progressViewStyle(.linear)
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
