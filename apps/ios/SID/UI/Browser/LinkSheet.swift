import SwiftUI

/// The longest text shown for an address. A `data:` image address can be huge.
private let mostAddressChars = 160

/// The sheet a long press on a link or an image opens (the design's link sheet). Every entry starts the sheet's slide away
/// and does its work at once; `onDismiss` runs when it is gone. "Share link" shows the share sheet in the same sheet.
struct LinkSheet: View {
    let target: LinkTarget
    let onDismiss: () -> Void
    @State private var sharing = false

    init(target: LinkTarget, onDismiss: @escaping () -> Void) {
        self.target = target
        self.onDismiss = onDismiss
    }

    var body: some View {
        SidSheet(onDismiss: onDismiss, label: label) {
            LinkPages(target: target, sharing: $sharing)
        }
    }

    private var label: String {
        if sharing { return t("link_share_link") }
        return t(target.link == nil ? "link_section_image" : "link_section_link")
    }
}

/// The two pages of the sheet: what can be done with the link and the image, and the share sheet of the link.
private struct LinkPages: View {
    @EnvironmentObject private var store: BrowserStore
    let target: LinkTarget
    @Binding var sharing: Bool

    var body: some View {
        ZStack(alignment: .top) {
            if sharing, let link = target.link {
                VStack(spacing: 0) {
                    ShareSheetBody(
                        title: "",
                        address: link,
                        onCopy: { store.copyLink(link) },
                        onShare: { store.shareLink(link) },
                        onSendToDevice: canSend(link) ? { store.overlay = .sendTab(title: target.text, address: link) } : nil
                    )
                }
                .transition(.opacity)
            } else {
                LinkBody(target: target, share: { sharing = true })
                    .transition(.opacity)
            }
        }
        .animation(.cssEase(0.18), value: sharing)
    }

    private func canSend(_ link: String) -> Bool {
        !target.isPrivate && syncEnabled() && isWebPage(address: link)
    }
}

private struct LinkBody: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sheetDismiss) private var dismiss
    @ObservedObject private var pagePrefs = PageToolsPrefs.shared
    let target: LinkTarget
    let share: () -> Void

    var body: some View {
        let link = target.link.flatMap { $0.isEmpty ? nil : $0 }
        let image = target.image.flatMap { $0.isEmpty ? nil : $0 }
        let address = link ?? image ?? ""
        let host = displayHost(address: address)
        let shown = shortAddress(address)
        let text = target.text.trimmingCharacters(in: .whitespacesAndNewlines)
        VStack(spacing: 0) {
            SheetHeader(
                title: text.isEmpty ? (host.isEmpty ? shown : host) : text,
                subtitle: shown.isEmpty || shown == text ? nil : shown
            ) { SiteFav(host: host) }
            if let link, pagePrefs.previewLinks, image == nil, link.lowercased().hasPrefix("https://") {
                LinkPreviewCard(address: link).padding(.bottom, 12)
            }
            if let link {
                if image != nil { SheetCaption(t("link_section_link")) }
                linkRows(link)
            }
            if let image {
                if link != nil { SheetCaption(t("link_section_image")).padding(.top, 12) }
                imageRows(image)
            }
        }
    }

    private func linkRows(_ link: String) -> some View {
        let cleaned = cleanedLink(link)
        let note = cleaned.removed > 0 ? tplural("sheets_link_copy_cleaned", cleaned.removed) : nil
        return SheetList {
            SheetRow(t("common_open_in_new_tab"), icon: "plus") {
                dismiss()
                store.openTab(link, inPrivate: store.state.privateMode, background: true)
                store.toast(t("browser_opened_new_tab"))
            }
            if !target.isPrivate {
                SheetRow(t("common_open_in_private_tab"), icon: "mask") {
                    dismiss()
                    store.openTab(link, inPrivate: true, background: true)
                    store.toast(t("browser_opened_private_tab"))
                }
            }
            SheetRow(t("common_copy_link"), icon: "copy", small: note) {
                dismiss()
                store.copyLink(link)
            }
            SheetRow(t("link_share_link"), icon: "share", action: share)
            if !target.isPrivate && syncEnabled() && isWebPage(address: link) {
                SheetRow(t("sync_send_title"), icon: "desktop") {
                    dismiss()
                    store.overlay = .sendTab(title: target.text, address: link)
                }
            }
        }
    }

    private func imageRows(_ image: String) -> some View {
        SheetList {
            SheetRow(t("link_download_image"), icon: "download") {
                dismiss()
                store.downloadImage(image)
            }
            SheetRow(t("link_open_image_in_new_tab"), icon: "ext") {
                dismiss()
                store.openTab(image, inPrivate: store.state.privateMode, background: true)
                store.toast(t("browser_opened_new_tab"))
            }
            SheetRow(t("ios_link_save_to_photos"), icon: "file") {
                dismiss()
                store.saveImageToPhotos(image)
            }
            SheetRow(t("ios_link_copy_image_address"), icon: "copy") {
                dismiss()
                store.copyText(image)
            }
        }
    }

    /// An address as host and path (no scheme, fragment or `www.`), cut to a sane length.
    private func shortAddress(_ address: String) -> String {
        let host = displayHost(address: address)
        guard !host.isEmpty else { return String(address.prefix(mostAddressChars)) }
        var path = Substring()
        if let scheme = address.range(of: "://") { path = address[scheme.upperBound...].drop { $0 != "/" }.dropFirst() }
        if let hash = path.firstIndex(of: "#") { path = path[..<hash] }
        return String((path.isEmpty ? host : "\(host)/\(path)").prefix(mostAddressChars))
    }
}
