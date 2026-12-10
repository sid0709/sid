import SwiftUI

/// What a sheet holds: `label` names it for screen readers, `content` fills it under the grab handle and is given a
/// function that slides the sheet away.
struct LibrarySheet: Identifiable {
    let id = UUID()
    let label: String
    let content: (_ close: @escaping () -> Void) -> AnyView
}

/// What a sheet says at its top (the design's `confirmSheet`): the `title` at 20 pt and under it the `message`.
struct LibrarySheetHeading: View {
    @Environment(\.sid) private var sid
    let title: String
    var message: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            LibText(title, size: 20, weight: 700, tracking: -0.02, maxLines: 3)
                .accessibilityAddTraits(.isHeader)
            if let message {
                LibText(message, size: 14, color: sid.muted, height: 1.55, maxLines: nil)
                    .padding(.top, 6)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(EdgeInsets(top: 4, leading: 4, bottom: 6, trailing: 4))
    }
}

/// The main button of a sheet with Cancel under it.
struct LibrarySheetButtons: View {
    let ok: String
    let onOk: () -> Void
    let onCancel: () -> Void
    var danger = false
    var okEnabled = true

    var body: some View {
        VStack(spacing: 10) {
            SheetButton(ok, kind: danger ? .danger : .primary, action: onOk)
                .disabled(!okEnabled)
            SheetButton(t("common_cancel"), kind: .plain, action: onCancel)
        }
        .padding(.top, 16)
    }
}

/// One choice of a list of choices (the design's `.row`): its `label`, and a check in the accent colour when it is
/// `selected`. A tap target at least 54 pt high.
struct LibraryRadioRow: View {
    @Environment(\.sid) private var sid
    let label: String
    let selected: Bool
    let onSelect: () -> Void

    var body: some View {
        Button(action: onSelect) {
            HStack(spacing: 14) {
                LibText(label, size: 15.5, maxLines: 2)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if selected { SidIcon("check", size: 22, tint: sid.accent) }
            }
            .padding(.horizontal, 16)
            .frame(maxWidth: .infinity, minHeight: 54, alignment: .leading)
        }
        .buttonStyle(LibraryPressStyle(rest: .clear, held: sid.pill))
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// A list of choices on a rounded panel (the design's `.lst`): `labels`, the `selected` one checked.
struct LibraryChoiceList: View {
    @Environment(\.sid) private var sid
    let labels: [String]
    let selected: Int
    let onSelect: (Int) -> Void

    var body: some View {
        VStack(spacing: 0) {
            ForEach(labels.indices, id: \.self) { index in
                if index > 0 {
                    sid.line
                        .frame(height: 1)
                        .padding(.leading, 16)
                }
                LibraryRadioRow(label: labels[index], selected: index == selected) { onSelect(index) }
            }
        }
        .frame(maxWidth: .infinity)
        .background(sid.wash)
        .clipShape(RoundedRectangle(cornerRadius: 18))
        .padding(.top, 14)
    }
}

extension LibraryOverlays {
    /// Asks before something is done (the design's `confirmSheet`): the `title`, a `message`, the button `ok` (red when
    /// `danger`) and Cancel. `onOk` runs as the sheet slides away.
    func confirm(title: String, message: String?, ok: String, danger: Bool = true, onOk: @escaping () -> Void) {
        open(
            LibrarySheet(label: title) { close in
                AnyView(
                    VStack(spacing: 0) {
                        LibrarySheetHeading(title: title, message: message)
                        LibrarySheetButtons(
                            ok: ok,
                            onOk: {
                                close()
                                onOk()
                            },
                            onCancel: close,
                            danger: danger
                        )
                    }
                )
            }
        )
    }
}
