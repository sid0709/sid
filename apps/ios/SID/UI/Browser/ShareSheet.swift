import SwiftUI

/// The longest piece of a removed parameter the note quotes.
private let mostSampleChars = 60

/// A link as it is copied or shared: without its tracking parameters, with how many went and one of them as a sample.
struct CleanedLink {
    let link: String
    let removed: Int
    let sample: String
}

/// What `shareableLink` leaves of `address`, and which `name=value` parts of its query that took away.
func cleanedLink(_ address: String) -> CleanedLink {
    let link = shareableLink(address: address)
    let kept = Set(queryParts(link))
    let gone = queryParts(address).filter { !kept.contains($0) }
    return CleanedLink(link: link, removed: gone.count, sample: String((gone.first ?? "").prefix(mostSampleChars)))
}

private func queryParts(_ address: String) -> [String] {
    guard let mark = address.firstIndex(of: "?") else { return [] }
    var query = address[address.index(after: mark)...]
    if let hash = query.firstIndex(of: "#") { query = query[..<hash] }
    return query.split(separator: "&").map(String.init)
}

/// The inside of the share sheet (the design's `openShare`): the link as it goes out, a note on what was cut from it, and
/// the ways to send it on. It has no window of its own: the page menu and the link sheet show it in theirs, so the sheet
/// does not slide away and back when it changes. Every button closes the sheet and then does its work.
struct ShareSheetBody: View {
    @Environment(\.sid) private var sid
    @Environment(\.sheetDismiss) private var dismiss
    let title: String
    let address: String
    let onCopy: () -> Void
    let onShare: () -> Void
    let onSendToDevice: (() -> Void)?

    var body: some View {
        let cleaned = cleanedLink(address)
        let host = displayHost(address: address)
        let name = title.isEmpty ? host : title
        SheetHeader(title: t("link_share_link"), subtitle: name.isEmpty ? nil : name) {
            SiteFav(host: host, label: name)
        }
        SheetText(cleaned.link, size: 13, color: sid.muted, lineHeight: 1.55, mono: true)
            .padding(.horizontal, 16)
            .padding(.vertical, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(sid.wash, in: RoundedRectangle(cornerRadius: 18))
        if cleaned.removed > 0 {
            HStack(alignment: .top, spacing: 6) {
                SidIcon("shield", size: 24, tint: sid.muted)
                SheetText(note(cleaned), size: 12.5, color: sid.muted, lineHeight: 1.5)
            }
            .padding(EdgeInsets(top: 8, leading: 4, bottom: 0, trailing: 4))
        }
        VStack(spacing: 10) {
            SheetButton(t("common_copy_link"), kind: .primary, icon: "copy") {
                dismiss()
                onCopy()
            }
            SheetButton(t("sheets_share_other_apps"), icon: "share") {
                dismiss()
                onShare()
            }
            if let onSendToDevice {
                SheetButton(t("sheets_share_other_device"), icon: "desktop") {
                    dismiss()
                    onSendToDevice()
                }
            }
        }
        .padding(.top, 16)
    }

    /// "Sharing without 2 tracking parameters. The original had values like utm_source=x." with the sample in a code face.
    private func note(_ cleaned: CleanedLink) -> Text {
        let text = tplural("ios_share_cleaned", cleaned.sample, cleaned.removed)
        guard !cleaned.sample.isEmpty, let range = text.range(of: cleaned.sample) else { return Text(verbatim: text) }
        return Text(verbatim: String(text[..<range.lowerBound]))
            + Text(verbatim: cleaned.sample).font(.system(size: 12.5, design: .monospaced))
            + Text(verbatim: String(text[range.upperBound...]))
    }
}
