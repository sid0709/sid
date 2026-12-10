import SwiftUI

/// The agent segment counts agent tabs. The app has none yet (the segment opens the agent demo), so it reads 0.
private let AGENT_TABS = 0

/// Glow under the New tab button (`rgba(39,80,214,.32)`): the same blue in every look.
private let GlowBlue = rgba(39, 80, 214, 0.32)

/// The head of the switcher (`.sw-head`): the segments, or the search field, and the round "..." button.
struct SwitcherHead: View {
    @Environment(\.sid) private var sid
    let searching: Bool
    @Binding var query: String
    let privateMode: Bool
    let normalCount: Int
    let privateCount: Int
    /// The private tabs are locked behind Face ID: their segment wears a lock.
    var lockedPrivate = false
    let onSetPrivate: (Bool) -> Void
    let onOpenAgent: () -> Void
    /// Opens the menu, from the rectangle of the "..." button.
    let onMore: (CGRect) -> Void

    @State private var more = SwitcherAnchor()

    var body: some View {
        HStack(spacing: 8) {
            if searching {
                SwitcherSearchField(query: $query)
            } else {
                SwitcherSegments(
                    privateMode: privateMode, normalCount: normalCount, privateCount: privateCount, lockedPrivate: lockedPrivate,
                    onSetPrivate: onSetPrivate, onOpenAgent: onOpenAgent
                )
            }
            moreButton
                .switcherAnchor(more)
                .accessibilityLabel(t("common_more_options"))
        }
        .padding(.horizontal, 14)
        .padding(.top, 12)
        .padding(.bottom, 6)
    }

    /// The round "..." button: a wash under it before iOS 26, a bead of Liquid Glass that gives under the finger on iOS 26.
    @ViewBuilder private var moreButton: some View {
        let button = Button { onMore(more.frame) } label: {
            SidIcon("dots").frame(width: 44, height: 44)
        }
        if SidGlassSystem.isLiquid {
            button.buttonStyle(SwitcherBare()).sidGlass(Circle(), fallback: .clear, interactive: true)
        } else {
            button.buttonStyle(SwitcherPress(shape: Circle(), rest: sid.wash, pressed: sid.pill))
        }
    }
}

/// What a segment draws before its label: a line icon, or the Sid mark.
private enum SegmentIcon {
    case line(String)
    case mark
}

/// Tabs, Private and Agent (`.seg.three`). The chosen one is lifted on a card; Agent opens its own screen and never stays
/// chosen.
private struct SwitcherSegments: View {
    @Environment(\.sid) private var sid
    let privateMode: Bool
    let normalCount: Int
    let privateCount: Int
    let lockedPrivate: Bool
    let onSetPrivate: (Bool) -> Void
    let onOpenAgent: () -> Void
    @Namespace private var lens

    var body: some View {
        SidGlassGroup(spacing: 6) {
            HStack(spacing: 2) {
                SwitcherSegment(icon: .line("grid"), selected: !privateMode, label: t("tabs_switch_regular", normalCount), lens: lens) {
                    onSetPrivate(false)
                }
                SwitcherSegment(icon: .line(lockedPrivate ? "lock" : "mask"), selected: privateMode, label: t("tabs_switch_private", privateCount), lens: lens) {
                    onSetPrivate(true)
                }
                SwitcherSegment(icon: .mark, selected: false, label: t("switcher_agent_count", AGENT_TABS), lens: lens, action: onOpenAgent)
            }
        }
        .padding(3)
        .background(sid.wash, in: RoundedRectangle(cornerRadius: 14))
    }
}

/// One segment (`.seg button` of a `.seg.three`): an icon and a label, whose colours and card fade over 0.2 s.
private struct SwitcherSegment: View {
    @Environment(\.sid) private var sid
    let icon: SegmentIcon
    let selected: Bool
    let label: String
    /// The namespace of the lens of glass that marks the chosen segment (iOS 26).
    let lens: Namespace.ID
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 4) {
                // The icon is drawn in a canvas, which does not fade from one colour to the other: two icons do.
                ZStack {
                    glyph(sid.muted).opacity(selected ? 0 : 1)
                    glyph(sid.ink).opacity(selected ? 1 : 0)
                }
                SwitcherText(label, size: 13, weight: 620, color: selected ? sid.ink : sid.muted, maxLines: 1)
            }
            .padding(.horizontal, 3)
            .frame(maxWidth: .infinity)
            .frame(height: 36)
            .background {
                if SidGlassSystem.isLiquid {
                    // iOS 26: the chosen segment is a lens of glass that flows from one segment to the next
                    if selected {
                        Color.clear
                            .sidGlass(RoundedRectangle(cornerRadius: 11), fallback: .clear, tint: sid.accent.opacity(0.2), interactive: true)
                            .sidGlassID("segment", in: lens)
                    }
                } else {
                    RoundedRectangle(cornerRadius: 11)
                        .fill(selected ? sid.card : sid.card.opacity(0))
                        .shadow(color: Color.black.opacity(selected ? 0.16 : 0), radius: 1.5, x: 0, y: 1)
                }
            }
            .contentShape(RoundedRectangle(cornerRadius: 11))
        }
        .buttonStyle(SwitcherBare())
        .animation(SidGlassSystem.isLiquid ? Animation.sidGlass : Animation.cssEase(0.2), value: selected)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    /// The icon in `tint`, 15 pt. The Sid mark (82.56 x 100) fits the icon's box by its height; it is blue whatever the
    /// segment's colour.
    @ViewBuilder
    private func glyph(_ tint: Color) -> some View {
        switch icon {
        case .line(let name):
            SidIcon(name, size: 15, tint: tint)
        case .mark:
            SidMark(width: 15 * 0.8256, tint: sid.brand).frame(width: 15, height: 15)
        }
    }
}

/// The search field that takes the place of the segments (`.lib-search`, 40 high): it filters the cards as one types.
private struct SwitcherSearchField: View {
    @Environment(\.sid) private var sid
    @Binding var query: String
    @FocusState private var focused: Bool

    var body: some View {
        let hint = t("switcher_search_tabs")
        HStack(spacing: 8) {
            SidIcon("search", size: 18, tint: sid.muted)
            TextField(hint, text: $query, prompt: Text(hint).foregroundColor(sid.muted))
                .font(agFont(16))
                .foregroundStyle(sid.ink)
                .tint(sid.ink)
                .focused($focused)
                .submitLabel(.search)
                .onSubmit { focused = false }
                .autocorrectionDisabled()
                .textInputAutocapitalization(.never)
        }
        .padding(.horizontal, 14)
        .frame(height: 40)
        .sidGlass(Capsule(), fallback: sid.wash, interactive: false)
        .onAppear { DispatchQueue.main.async { focused = true } }
    }
}

/// The foot of the switcher (`.sw-foot`): search on the left, New tab in the middle, Done on the right, over a fade into
/// the background so that cards slide under it. It sits on the bottom of the safe area, and the fade goes on to the
/// bottom of the screen. Only its buttons take touches.
struct SwitcherFoot: View {
    @Environment(\.sid) private var sid
    let privateMode: Bool
    let onSearch: () -> Void
    let onNewTab: () -> Void
    let onDone: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            SwitcherFootButton(description: t("switcher_search_tabs"), action: onSearch) {
                SidIcon("search", size: 22, tint: sid.accent)
            }
            Spacer(minLength: 0)
            SwitcherNewTab(privateMode: privateMode, action: onNewTab)
            Spacer(minLength: 0)
            SwitcherFootButton(description: nil, action: onDone) {
                SwitcherText(t("common_done"), size: 14, weight: 680, color: sid.accent, maxLines: 1)
            }
        }
        .padding(.horizontal, 14)
        .frame(maxWidth: 720)
        .padding(.top, SwitcherFootMetrics.top)
        .padding(.bottom, SwitcherFootMetrics.below)
        .frame(maxWidth: .infinity)
        .background {
            LinearGradient(
                stops: [
                    .init(color: sid.bg.opacity(0), location: 0),
                    .init(color: sid.bg, location: 0.42),
                    .init(color: sid.bg, location: 1),
                ],
                startPoint: .top, endPoint: .bottom
            )
            .ignoresSafeArea(.container, edges: .bottom)
            .allowsHitTesting(false)
        }
    }
}

/// A quiet button of the foot (`.sw-txt`): at least 64 wide, 46 high, fills on a press. `description` is what a screen
/// reader says for a button that shows only an icon.
private struct SwitcherFootButton<Label: View>: View {
    @Environment(\.sid) private var sid
    let description: String?
    let action: () -> Void
    @ViewBuilder let label: () -> Label

    var body: some View {
        let button = Button(action: action) {
            label()
                .padding(.horizontal, 14)
                .frame(minWidth: 64, minHeight: 46)
        }
        .buttonStyle(SwitcherPress(shape: Capsule(), pressed: sid.pill.unlessLiquid))
        .sidGlass(Capsule(), fallback: .clear, interactive: true)
        if let description {
            button.accessibilityLabel(description)
        } else {
            button
        }
    }
}

/// The big New tab button (`.fab`): the accent colour with a blue glow, a little smaller while pressed.
private struct SwitcherNewTab: View {
    @Environment(\.sid) private var sid
    let privateMode: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                SidIcon("plus", size: 22, tint: sid.onAccent)
                SwitcherText(
                    t(privateMode ? "common_new_private_tab" : "common_new_tab"),
                    size: 14, weight: 720, color: sid.onAccent, maxLines: 1
                )
            }
            .padding(.leading, 18)
            .padding(.trailing, 24)
            .frame(height: SwitcherFootMetrics.button)
            .background {
                if !SidGlassSystem.isLiquid { Capsule().fill(sid.accent).agShadow(GlowBlue, blur: 24, y: 10) }
            }
            // iOS 26: a button of glass tinted with the accent colour
            .sidGlass(Capsule(), fallback: .clear, tint: sid.accent.opacity(0.9), interactive: true)
            .contentShape(Capsule())
        }
        .buttonStyle(SwitcherLift())
        .accessibilityHint(privateMode ? t("ios_tabs_new_private_hint") : "")
    }
}
