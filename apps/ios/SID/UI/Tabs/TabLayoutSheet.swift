import SwiftUI

/// "Choose how to view your open tabs": the four layouts as small pictures with a radio under each, and Cancel and OK. The
/// choice is kept (`ChromePrefs.tabLayout`) when OK is pressed.
struct TabLayoutSheet: View {
    @Environment(\.sid) private var sid
    @Environment(\.sheetDismiss) private var dismiss
    @ObservedObject private var prefs = ChromePrefs.shared
    @State private var picked = ChromePrefs.shared.tabLayout

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SwitcherText(t("tabs_view_title"), size: 20, weight: 700, color: sid.ink, spacing: -0.02)
                .padding(EdgeInsets(top: 4, leading: 4, bottom: 16, trailing: 4))
            HStack(alignment: .top, spacing: 8) {
                ForEach(TabLayout.allCases, id: \.self) { layout in
                    option(layout)
                }
            }
            HStack(spacing: 10) {
                SheetButton(t("common_cancel")) { dismiss() }
                SheetButton(t("common_ok"), kind: .primary) { dismiss(then: { prefs.tabLayout = picked }) }
            }
            .padding(.top, 20)
        }
    }

    private func option(_ layout: TabLayout) -> some View {
        let on = picked == layout
        return Button { picked = layout } label: {
            VStack(spacing: 10) {
                picture(layout)
                    .frame(maxWidth: .infinity)
                    .aspectRatio(0.62, contentMode: .fit)
                    .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(sid.wash))
                    .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(sid.brand, lineWidth: on ? 2 : 0))
                SwitcherText(name(layout), size: 13.5, weight: on ? 700 : 500, color: on ? sid.accent : sid.ink, maxLines: 1)
                ZStack {
                    Circle().strokeBorder(on ? sid.brand : sid.muted.opacity(0.6), lineWidth: 2)
                    if on { Circle().fill(sid.brand).padding(5) }
                }
                .frame(width: 22, height: 22)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name(layout))
        .accessibilityAddTraits(on ? [.isButton, .isSelected] : .isButton)
    }

    private func name(_ layout: TabLayout) -> String {
        switch layout {
        case .grid: return t("tabs_view_grid")
        case .list: return t("tabs_view_list")
        case .stack: return t("tabs_view_stack")
        case .carousel: return t("tabs_view_carousel")
        }
    }

    /// A picture of the layout: what it looks like with a few tabs open.
    @ViewBuilder
    private func picture(_ layout: TabLayout) -> some View {
        let card = sid.card
        switch layout {
        case .grid:
            VStack(spacing: 5) {
                ForEach(0 ..< 3, id: \.self) { _ in
                    HStack(spacing: 5) {
                        ForEach(0 ..< 2, id: \.self) { _ in RoundedRectangle(cornerRadius: 4).fill(card) }
                    }
                }
            }
            .padding(8)
        case .list:
            VStack(spacing: 4) {
                ForEach(0 ..< 5, id: \.self) { _ in
                    HStack(spacing: 4) {
                        RoundedRectangle(cornerRadius: 2).fill(sid.muted.opacity(0.5)).frame(width: 8, height: 8)
                        Spacer(minLength: 0)
                    }
                    .padding(.horizontal, 5)
                    .frame(maxHeight: .infinity)
                    .background(RoundedRectangle(cornerRadius: 4).fill(card))
                }
            }
            .padding(8)
        case .stack:
            GeometryReader { box in
                ZStack(alignment: .bottom) {
                    ForEach(0 ..< 5, id: \.self) { i in
                        let depth = CGFloat(4 - i)
                        RoundedRectangle(cornerRadius: 5)
                            .fill(sid.brand.opacity(0.25 + 0.75 * CGFloat(i) / 4))
                            .frame(width: box.size.width - 16 - depth * 4, height: box.size.height * 0.5)
                            .offset(y: -(depth * 0.12 * box.size.height) - 8 + (i == 4 ? 0 : 0))
                    }
                }
                .frame(width: box.size.width, height: box.size.height, alignment: .bottom)
            }
        case .carousel:
            VStack(spacing: 8) {
                HStack(spacing: 3) {
                    RoundedRectangle(cornerRadius: 3).fill(card.opacity(0.7)).frame(width: 6)
                    RoundedRectangle(cornerRadius: 5).fill(card)
                    RoundedRectangle(cornerRadius: 3).fill(card.opacity(0.7)).frame(width: 6)
                }
                .padding(.top, 14)
                HStack(spacing: 3) {
                    ForEach(0 ..< 4, id: \.self) { i in
                        RoundedRectangle(cornerRadius: 2).fill(i == 1 ? sid.brand : card).frame(width: 7, height: 10)
                    }
                }
                .padding(.bottom, 12)
            }
            .padding(.horizontal, 6)
        }
    }
}
