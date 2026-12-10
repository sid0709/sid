import SwiftUI
import UIKit

/// The address being typed, as the design's omnibox draws its input row (`.omni-in`): a 50 pt field with a magnifier, the
/// text, a clear button and a ring in the brand colour, and "Cancel" beside it. The whole address is selected when it opens.
/// Which text is an address and which a search is the bridge's call; this only hands the text over on Go. The Android app
/// has the same (`AddressEditor.kt`).
struct AddressEditRow: View {
    @Environment(\.sid) private var sid
    @EnvironmentObject private var assist: AddressAssist
    @Binding var field: String
    let onSubmit: (String) -> Void
    let onStopEditing: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            row
            AddressQuickKeys()
        }
    }

    private var row: some View {
        HStack(spacing: 6) {
            HStack(spacing: 8) {
                SidIcon("search", size: 20, tint: sid.muted)
                AddressTextField(
                    text: $field, placeholder: t("address_hint"), ink: UIColor(sid.ink), muted: UIColor(sid.muted),
                    tint: UIColor(sid.brand), assist: assist, onSubmit: onSubmit, onEnd: onStopEditing
                )
                .accessibilityLabel(t("ios_address_field_label"))
                if !field.isEmpty {
                    Button { field = "" } label: {
                        SidIcon("x", size: 18, tint: sid.muted)
                            .frame(width: 40, height: 40)
                            .contentShape(Circle())
                    }
                    .buttonStyle(ChromeFlat())
                    .accessibilityLabel(t("address_clear"))
                } else {
                    InputFieldButtons(onSpoken: { onSubmit($0) })
                }
            }
            .padding(.leading, 16)
            .padding(.trailing, 6)
            .frame(height: 50)
            .sidGlass(Capsule(), fallback: sid.pill, interactive: false)
            .overlay(Capsule().strokeBorder(sid.brand.opacity(0.6), lineWidth: 2))
            Button(action: onStopEditing) {
                ChromeText(t("common_cancel"), 14, weight: 650, color: sid.accent, maxLines: 1)
                    .padding(.horizontal, 8)
                    .frame(height: 44)
                    .contentShape(Rectangle())
            }
            .buttonStyle(ChromeFlat())
        }
    }
}

/// A text field that selects everything when it starts, as a browser's address bar does (SwiftUI's cannot), and takes the
/// keyboard as soon as it is on the screen. `onEnd` says the keyboard has left it.
struct AddressTextField: UIViewRepresentable {
    @Binding var text: String
    let placeholder: String
    let ink: UIColor
    let muted: UIColor
    let tint: UIColor
    let assist: AddressAssist
    let onSubmit: (String) -> Void
    let onEnd: () -> Void

    /// The field takes the width it is offered and no more: a long address scrolls inside it instead of widening the row.
    func sizeThatFits(_ proposal: ProposedViewSize, uiView: UITextField, context: Context) -> CGSize? {
        CGSize(width: proposal.width ?? 200, height: max(uiView.intrinsicContentSize.height, 24))
    }

    func makeUIView(context: Context) -> UITextField {
        let field = UITextField()
        field.delegate = context.coordinator
        field.keyboardType = .webSearch
        field.returnKeyType = .go
        field.autocapitalizationType = .none
        field.autocorrectionType = .no
        field.spellCheckingType = .no
        field.smartDashesType = .no
        field.smartQuotesType = .no
        field.clearButtonMode = .never
        field.font = UIFontMetrics(forTextStyle: .callout).scaledFont(for: .systemFont(ofSize: 16.5))
        field.adjustsFontForContentSizeCategory = true
        field.addTarget(context.coordinator, action: #selector(Coordinator.changed(_:)), for: .editingChanged)
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        assist.field = field
        Self.focus(field)
        return field
    }

    func updateUIView(_ field: UITextField, context: Context) {
        context.coordinator.parent = self
        if field.text != text { field.text = text }
        field.textColor = ink
        field.tintColor = tint
        field.attributedPlaceholder = NSAttributedString(
            string: placeholder, attributes: [.foregroundColor: muted, .font: field.font ?? .systemFont(ofSize: 16.5)])
    }

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    /// Asks for the keyboard once the field is on screen (SwiftUI puts it in the window a moment after making it).
    private static func focus(_ field: UITextField, attempts: Int = 8) {
        DispatchQueue.main.async {
            if field.window != nil {
                field.becomeFirstResponder()
            } else if attempts > 0 {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { focus(field, attempts: attempts - 1) }
            }
        }
    }

    final class Coordinator: NSObject, UITextFieldDelegate {
        var parent: AddressTextField

        init(_ parent: AddressTextField) { self.parent = parent }

        private var length = 0

        @objc func changed(_ field: UITextField) {
            var text = field.text ?? ""
            // `autocomplete()`: typing at the end of a bare host offers the rest of a host seen before, selected, so that the
            // next key replaces it.
            if text.count > length, field.markedTextRange == nil, let end = field.selectedTextRange?.end,
               field.offset(from: end, to: field.endOfDocument) == 0, let rest = parent.assist.complete(text) {
                field.text = text + rest
                if let start = field.position(from: field.endOfDocument, offset: -rest.count) {
                    field.selectedTextRange = field.textRange(from: start, to: field.endOfDocument)
                }
                // The words the list is made from are the ones typed, not the offered rest.
            }
            length = text.count
            text = (field.text ?? "")
            parent.text = text
        }

        func textFieldDidBeginEditing(_ field: UITextField) {
            DispatchQueue.main.async { field.selectAll(nil) }
        }

        func textFieldShouldReturn(_ field: UITextField) -> Bool {
            parent.onSubmit(field.text ?? "")
            return true
        }

        func textFieldDidEndEditing(_ field: UITextField) {
            parent.onEnd()
        }
    }
}
