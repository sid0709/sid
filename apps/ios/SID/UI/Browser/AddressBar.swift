import SwiftUI

// The closed address pill of the design (`.addr`). The Android app has the same (`AddressBar.kt`).

/// The pill while a swipe moves between tabs: how far the finger has gone, and the name of the tab coming in.
struct PillSlide {
    let x: CGFloat
    let ghost: String
    let ghostIsNew: Bool
}

/// The icon of the pill's left button, as the design picks it (`pillText`): a magnifier on the new tab page, a warning for a
/// page that is not secure, a shield when the blocker is on for the page, else a lock.
func pillIcon(_ security: MobileSecurity, shielded: Bool) -> String {
    switch security {
    case .none: return "search"
    case .notSecure: return "warn"
    case .secure: return shielded ? "shield" : "lock"
    }
}

/// The closed address pill: the security button at one end, reload or stop at the other and the host between them,
/// centred. A tap opens it for typing. With `gestures` the middle also takes the swipes of a phone (sideways for tabs, up for
/// the tab grid, a long press for the menu); `slide` shows a swipe in progress; `page` draws the line along the bottom that
/// shows how far it has loaded.
struct AddressBar: View {
    @Environment(\.sid) private var sid
    let host: String
    let security: MobileSecurity
    let shielded: Bool
    let loading: Bool
    let isPrivate: Bool
    let page: PageController?
    let gestures: PillGestureHandlers?
    let slide: PillSlide?
    let onStartEditing: () -> Void
    let onReloadOrStop: () -> Void
    /// How wide the middle of the pill is, for how far a swipe has gone.
    @State private var width: CGFloat = 1

    var body: some View {
        ZStack(alignment: .bottomLeading) {
            HStack(spacing: 0) {
                SecurityButton(security: security, shielded: shielded, onClick: onStartEditing)
                touchable
                if !host.isEmpty || loading { ReloadButton(loading: loading, onClick: onReloadOrStop) }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            if let page { PageProgressLine(page: page).id(page.tabID) }
        }
        .frame(height: 48)
        .sidGlass(Capsule(), fallback: sid.pillSolid, interactive: false)
        .clipShape(Capsule())
    }

    /// The middle with what answers a touch there: the phone's gestures, or a plain tap.
    @ViewBuilder
    private var touchable: some View {
        let value = isPrivate ? "\(t("ios_tab_card_private")), \(host)" : host
        Group {
            if let gestures {
                middle.pillGestures(gestures)
            } else {
                Button(action: onStartEditing) { middle }.buttonStyle(ChromeFlat())
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(t("ios_address_field_label"))
        .accessibilityValue(value)
        .accessibilityHint(t("address_edit"))
        .accessibilityAddTraits(.isButton)
        .accessibilityAction(.default, onStartEditing)
    }

    private var middle: some View {
        let insecure = security == .notSecure
        let reached = slide.map { min(max(abs($0.x) / (width * 0.55), 0), 1) } ?? 0
        return ZStack {
            HStack(spacing: 6) {
                if insecure { NotSecureTag() }
                ChromeText(
                    host.isEmpty ? t("address_hint") : host, 15.5, weight: host.isEmpty ? 450 : 620,
                    color: insecure ? sid.warn : (host.isEmpty ? sid.muted : sid.ink), spacing: -0.012, maxLines: 1)
            }
            .offset(x: slide?.x ?? 0)
            .opacity(1 - reached * 0.9)
            if let slide, !slide.ghost.isEmpty {
                ChromeText(slide.ghost, 15.5, weight: 620, color: slide.ghostIsNew ? sid.accent : sid.ink, maxLines: 1)
                    .offset(x: slide.x + (slide.x < 0 ? width : -width) * 0.78)
                    .opacity(reached)
            }
        }
        .padding(.horizontal, 2)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .clipped()
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = max(1, $0) }
        .contentShape(Rectangle())
    }
}

/// The button at the pill's left end (`.addr-sec`): what is known about the page's connection. On a web page a tap opens
/// its connection security (secure or not, and the certificate); on the new tab page, where it is a magnifier, a tap
/// starts typing.
private struct SecurityButton: View {
    @Environment(\.sid) private var sid
    @Environment(\.openConnectionInfo) private var openConnectionInfo
    let security: MobileSecurity
    let shielded: Bool
    let onClick: () -> Void

    var body: some View {
        let icon = pillIcon(security, shielded: shielded)
        let tint = icon == "warn" ? sid.warn : (icon == "shield" ? sid.accent : sid.muted)
        let connectionInfo = security != .none ? openConnectionInfo : nil
        Button {
            if let connectionInfo {
                sidHaptic(.light)
                connectionInfo()
            } else {
                onClick()
            }
        } label: {
            SidIcon(icon, size: 20, tint: tint)
                .frame(width: 46, height: 48)
                .contentShape(Rectangle())
        }
        .buttonStyle(ChromeFlat())
        .accessibilityLabel(connectionInfo != nil ? t("ios_conn_title") : "")
        .accessibilityValue(security == .secure ? t("address_secure") : (security == .notSecure ? t("sheets_site_not_secure") : ""))
        .accessibilityHidden(connectionInfo == nil)
    }
}

/// The button at the pill's right end (`.addr-act`): reload, or stop while the page loads.
private struct ReloadButton: View {
    @Environment(\.sid) private var sid
    let loading: Bool
    let onClick: () -> Void

    var body: some View {
        Button(action: onClick) {
            SidIcon(loading ? "x" : "reload", size: 20, tint: sid.muted)
                .frame(width: 46, height: 48)
                .contentShape(Rectangle())
        }
        .buttonStyle(ChromeFlat())
        .accessibilityLabel(loading ? t("browser_stop") : t("browser_reload"))
    }
}

/// The small "not secure" label in front of a page's host (`.tag`).
private struct NotSecureTag: View {
    @Environment(\.sid) private var sid

    var body: some View {
        ChromeText(t("address_not_secure"), 11, weight: 700, color: sid.warn, maxLines: 1)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .background(RoundedRectangle(cornerRadius: 6, style: .continuous).fill(sid.warn.opacity(0.16)))
    }
}
