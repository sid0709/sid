import SwiftUI

// Tab groups in the switcher: the tag a card wears, the row of chips that filters the cards, and the sheets that put a tab in
// a group and name one. The chips and the tags are Liquid Glass tinted with the group's colour (a tinted blur before iOS 26).

/// What a card shows of its group.
struct TabGroupBadge: Equatable {
    let name: String
    let color: TabGroupColor
}

/// A small capsule of glass in the group's colour, with its name: it sits on the picture of a card.
struct TabGroupTag: View {
    @Environment(\.sid) private var sid
    let badge: TabGroupBadge

    var body: some View {
        HStack(spacing: 5) {
            Circle().fill(badge.color.color).frame(width: 8, height: 8)
            SwitcherText(badge.name, size: 11.5, weight: 650, color: sid.ink, maxLines: 1)
        }
        .padding(.horizontal, 9)
        .frame(height: 24)
        .sidPane(
            Capsule(), tint: badge.color.color.opacity(0.35),
            fallback: SidGlassFallback(wash: sid.card.opacity(0.78), line: sid.line))
        // A screen reader hears the group with the card.
        .accessibilityHidden(true)
    }
}

// MARK: - the chips

/// The row of chips over the cards: all tabs, and one chip for each group. A tap on a chip shows that group's cards; a press
/// on one opens its menu. The chosen chip is a pane of glass that flows from one chip to the next.
struct TabGroupBar: View {
    @Environment(\.sid) private var sid
    @ObservedObject var extras: TabExtras
    @Binding var selection: UUID?
    let total: Int
    let onEdit: (TabGroup) -> Void
    @Namespace private var glass

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            SidGlassGroup(spacing: 14) {
                HStack(spacing: 8) {
                    chip(name: t("ios_tx_all_tabs"), color: nil, count: total, on: selection == nil) { choose(nil) }
                    ForEach(extras.groups) { group in
                        chip(
                            name: group.name, color: group.color.color, count: extras.count(in: group.id),
                            on: selection == group.id
                        ) { choose(group.id) }
                        .contextMenu { menu(group) }
                    }
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 4)
            }
        }
        .frame(height: 46)
    }

    private func choose(_ id: UUID?) {
        withAnimation(.sidGlass) { selection = id }
        sidHaptic(.light)
    }

    private func chip(name: String, color: Color?, count: Int, on: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 6) {
                if let color { Circle().fill(color).frame(width: 9, height: 9) }
                SwitcherText(name, size: 13.5, weight: on ? 700 : 600, color: on ? sid.ink : sid.muted, maxLines: 1)
                SwitcherText(String(count), size: 12, weight: 600, color: sid.muted, maxLines: 1)
            }
            .padding(.horizontal, 12)
            .frame(height: 36)
            .modifier(TabChipSurface(on: on, tint: color ?? sid.brand, space: glass))
            .contentShape(Capsule())
        }
        .sidGlassTouch(scale: 0.96)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    @ViewBuilder
    private func menu(_ group: TabGroup) -> some View {
        Button { onEdit(group) } label: { Label(t("ios_tx_group_edit"), systemImage: "pencil") }
        Button { extras.deleteGroup(group.id) } label: { Label(t("ios_tx_group_ungroup"), systemImage: "rectangle.stack.badge.minus") }
        Button(role: .destructive) { extras.closeGroup(group.id) } label: { Label(t("ios_tx_group_close"), systemImage: "xmark") }
    }
}

/// What a chip stands on: a wash while it is not chosen, glass tinted with its colour while it is.
private struct TabChipSurface: ViewModifier {
    @Environment(\.sid) private var sid
    let on: Bool
    let tint: Color
    let space: Namespace.ID

    @ViewBuilder
    func body(content: Content) -> some View {
        if on {
            content
                .sidPane(
                    Capsule(), tint: tint.opacity(0.45), interactive: true,
                    fallback: SidGlassFallback(wash: tint.opacity(0.2), line: tint.opacity(0.55)))
                .sidGlassID("tab-group-chip", in: space)
        } else {
            content.background(sid.wash, in: Capsule())
        }
    }
}

// MARK: - the colours

/// The eight colours of a group in a row, the chosen one ringed.
struct TabColorSwatches: View {
    @Environment(\.sid) private var sid
    @Binding var selection: TabGroupColor

    var body: some View {
        HStack(spacing: 0) {
            ForEach(TabGroupColor.allCases) { color in
                Button {
                    withAnimation(.sidGlassQuick) { selection = color }
                    sidHaptic(.light)
                } label: {
                    Circle()
                        .fill(color.color)
                        .frame(width: 26, height: 26)
                        .overlay {
                            if selection == color {
                                Circle().strokeBorder(sid.ink, lineWidth: 2.5).padding(-5).transition(.scale.combined(with: .opacity))
                            }
                        }
                        .frame(maxWidth: .infinity, minHeight: 40)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(color.name)
                .accessibilityAddTraits(selection == color ? [.isButton, .isSelected] : .isButton)
            }
        }
    }
}

// MARK: - the sheets

/// "Add to group": the groups that exist, with the one the tab is in marked, and a way to make a new one.
struct TabGroupSheet: View {
    @Environment(\.sid) private var sid
    @Environment(\.sheetDismiss) private var dismiss
    @ObservedObject var extras: TabExtras
    let tab: MobileTab
    @State private var creating = false
    @State private var name = ""
    @State private var color = TabGroupColor.blue

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SwitcherText(t("ios_tx_group_sheet_title"), size: 20, weight: 700, color: sid.ink, spacing: -0.02)
                .padding(EdgeInsets(top: 4, leading: 4, bottom: 14, trailing: 4))
            if creating { newGroup } else { choices }
        }
        .animation(.sidGlassQuick, value: creating)
    }

    private var current: UUID? { extras.membership[tab.id] }

    private var choices: some View {
        VStack(spacing: 12) {
            SheetList {
                ForEach(extras.groups) { group in
                    SheetRow(
                        group.name, small: tplural("ios_tx_group_count", extras.count(in: group.id)),
                        selected: current == group.id, action: { pick(group.id) }
                    ) {
                        if current == group.id {
                            SidIcon("check", size: 22, tint: sid.accent)
                        } else {
                            Circle().fill(group.color.color).frame(width: 14, height: 14)
                        }
                    }
                }
                SheetRow(t("ios_tx_group_new"), icon: "plus", action: { creating = true })
            }
            if current != nil {
                SheetButton(t("ios_tx_group_remove"), icon: "x") {
                    extras.assign(tab.id, to: nil)
                    dismiss()
                }
            }
        }
    }

    private var newGroup: some View {
        VStack(alignment: .leading, spacing: 14) {
            SheetField(text: $name, label: t("ios_tx_group_name"), icon: "folder", autofocus: true, onSubmit: create)
            TabColorSwatches(selection: $color)
            HStack(spacing: 10) {
                SheetButton(t("common_cancel")) { creating = false }
                SheetButton(t("ios_tx_group_create"), kind: .primary, action: create)
            }
        }
    }

    private func pick(_ group: UUID) {
        extras.assign(tab.id, to: group)
        dismiss()
    }

    private func create() {
        extras.createGroup(name: name, color: color, adding: tab.id)
        dismiss()
    }
}

/// Rename a group, change its colour, dissolve it, or close its tabs.
struct TabGroupEditSheet: View {
    @Environment(\.sid) private var sid
    @Environment(\.sheetDismiss) private var dismiss
    @ObservedObject var extras: TabExtras
    let group: TabGroup
    @State private var name: String
    @State private var color: TabGroupColor

    init(extras: TabExtras, group: TabGroup) {
        self.extras = extras
        self.group = group
        _name = State(initialValue: group.name)
        _color = State(initialValue: group.color)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            SwitcherText(t("ios_tx_group_edit"), size: 20, weight: 700, color: sid.ink, spacing: -0.02)
                .padding(EdgeInsets(top: 4, leading: 4, bottom: 2, trailing: 4))
            SheetField(text: $name, label: t("ios_tx_group_name"), icon: "folder", onSubmit: save)
            TabColorSwatches(selection: $color)
            HStack(spacing: 10) {
                SheetButton(t("ios_tx_group_ungroup")) {
                    extras.deleteGroup(group.id)
                    dismiss()
                }
                SheetButton(t("common_ok"), kind: .primary, action: save)
            }
            SheetButton(t("ios_tx_group_close"), kind: .danger) {
                dismiss(then: { extras.closeGroup(group.id) })
            }
        }
    }

    private func save() {
        extras.rename(group.id, to: name)
        extras.recolor(group.id, to: color)
        dismiss()
    }
}
