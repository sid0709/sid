import SwiftUI

// The cards of the new tab page: a card with a tip, the saved pages in a row, and what private browsing does. The Android
// app has the same (`NewTabCards.kt`).

/// The width of a reading-list card, and the gap between two (`.ntp-rl a`, `.ntp-rl`).
private let readingCardWidth: CGFloat = 210
private let readingGap: CGFloat = 12

/// A card of the new tab page (`.ntp-card`): an accent icon, a bold line and a muted one, and with `onClose` a round X in
/// the corner that puts the card away.
struct NtpCard: View {
    @Environment(\.sid) private var sid
    let icon: String
    let title: String
    let message: String
    var mark = false
    var onClose: (() -> Void)?

    var body: some View {
        HStack(alignment: .top, spacing: 14) {
            if mark {
                // `.ntp-card` with the Sid mark, 24 x 30 and 2 pt down, instead of an icon.
                SidMark(width: 24, tint: sid.brand).padding(.top, 2)
            } else {
                SidIcon(icon, size: 26, tint: sid.accent)
                    .padding(.top, 1)
            }
            VStack(alignment: .leading, spacing: 2) {
                ChromeText(title, 15.5, weight: 700, line: 1.5)
                ChromeText(message, 13.5, color: sid.muted, line: 1.5)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if let onClose {
                // The X sticks out 8 pt to the right and 6 pt above the card's padding, as its negative margins do.
                Button(action: onClose) {
                    SidIcon("x", size: 16, tint: sid.muted)
                        .frame(width: 34, height: 34)
                        .contentShape(Circle())
                }
                .buttonStyle(ChromeFlat())
                .accessibilityLabel(t("common_close"))
                .frame(width: 26, alignment: .leading)
                .offset(y: -6)
            }
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 16)
        .frame(maxWidth: .infinity)
        .sidGlass(RoundedRectangle(cornerRadius: 22, style: .continuous), fallback: sid.wash, interactive: false)
    }
}

/// The saved pages as a row of cards under a heading with a link to the whole list (`.ntp-h`, `.ntp-rl`). The row runs to
/// both edges of the screen and settles with a card at its start after a swipe.
struct ReadingList: View {
    @Environment(\.sid) private var sid
    let sites: [MobileSite]
    let onOpen: (MobileSite) -> Void
    let onSeeAll: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            HStack {
                ChromeText(t("newtab_reading_list"), 13, weight: 700, color: sid.muted, spacing: 0.03)
                Spacer(minLength: 0)
                Button(action: onSeeAll) {
                    ChromeText(t("newtab_see_all"), 13, weight: 650, color: sid.accent)
                        .contentShape(Rectangle())
                }
                .buttonStyle(ChromeFlat())
            }
            .padding(EdgeInsets(top: 0, leading: 20, bottom: 10, trailing: 20))
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(alignment: .top, spacing: readingGap) {
                    ForEach(sites, id: \.address) { site in
                        ReadingCard(site: site) { onOpen(site) }
                    }
                }
                .fixedSize(horizontal: false, vertical: true)
                .scrollTargetLayout()
            }
            .contentMargins(.horizontal, 18, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned)
        }
    }
}

/// One saved page: a picture on top, its title and its host under it.
private struct ReadingCard: View {
    @Environment(\.sid) private var sid
    let site: MobileSite
    let onClick: () -> Void

    var body: some View {
        let host = displayHost(address: site.address)
        let shape = RoundedRectangle(cornerRadius: 20, style: .continuous)
        Button(action: onClick) {
            VStack(alignment: .leading, spacing: 0) {
                SidArt(hue: siteHue(host.isEmpty ? site.address : host))
                    .aspectRatio(16.0 / 9.0, contentMode: .fit)
                VStack(alignment: .leading, spacing: 2) {
                    ChromeText(site.title.isEmpty ? site.address : site.title, 14, weight: 620, line: 1.4, maxLines: 2)
                    ChromeText(host, 12, weight: 450, color: sid.muted, maxLines: 1)
                }
                .padding(EdgeInsets(top: 10, leading: 14, bottom: 14, trailing: 14))
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(width: readingCardWidth)
            .frame(maxHeight: .infinity, alignment: .top)
            .background { if !SidGlassSystem.isLiquid { shape.fill(sid.wash) } }
            .clipShape(shape)
            .sidGlass(shape, fallback: .clear, interactive: false)
            .contentShape(shape)
        }
        .buttonStyle(ChromeFlat())
    }
}

/// What private browsing does, in place of the tiles (`.ntp-priv`).
struct PrivateNotes: View {
    @Environment(\.sid) private var sid

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            SidIcon("mask", size: 34, tint: sid.accent)
                .frame(width: 64, height: 64)
                .sidGlass(RoundedRectangle(cornerRadius: 22, style: .continuous), fallback: sid.wash, interactive: false)
            ChromeText(t("newtab_private_title"), 30, weight: 700, spacing: -0.03, line: 1.2)
                .accessibilityAddTraits(.isHeader)
            VStack(alignment: .leading, spacing: 12) {
                PrivateNote(icon: "check", text: t("newtab_private_not_saved"))
                PrivateNote(icon: "check", text: t("newtab_private_kept"))
                PrivateNote(icon: "warn", text: t("newtab_private_visible"))
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, 46)
    }
}

private struct PrivateNote: View {
    @Environment(\.sid) private var sid
    let icon: String
    let text: String

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            SidIcon(icon, size: 20, tint: sid.accent)
                .padding(.top, 2)
                .frame(width: 22, alignment: .leading)
            ChromeText(text, 14.5, color: sid.muted, line: 1.55)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
