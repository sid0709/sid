import SwiftUI
import UIKit

/// The address bar: a compact capsule with the host and the lock while a page is shown, a text field while the
/// person types.
struct AddressBar: View {
    let host: String
    let security: MobileSecurity
    let isPrivate: Bool
    let loading: Bool
    @Binding var editing: Bool
    @Binding var field: String
    let onStartEditing: () -> Void
    let onSubmit: (String) -> Void
    let onReloadOrStop: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            if editing {
                editor
            } else {
                capsule
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(fill))
    }

    private var fill: Color {
        isPrivate ? Color.purple.opacity(0.18) : Color(.secondarySystemBackground)
    }

    private var capsule: some View {
        HStack(spacing: 8) {
            Button(action: onStartEditing) {
                HStack(spacing: 6) {
                    if isPrivate {
                        Image(systemName: "eyeglasses").foregroundStyle(.purple).accessibilityLabel(t("ios_tab_card_private"))
                    }
                    securityIcon
                    Text(host.isEmpty ? t("address_hint") : host)
                        .font(.callout)
                        .foregroundStyle(host.isEmpty ? .secondary : .primary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 28)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(t("ios_address_field_label"))
            .accessibilityValue(host)
            .accessibilityHint(t("address_edit"))
            if !host.isEmpty {
                Button(action: onReloadOrStop) {
                    Image(systemName: loading ? "xmark" : "arrow.clockwise").frame(width: 28, height: 28)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(loading ? t("browser_stop") : t("browser_reload"))
            }
        }
    }

    @ViewBuilder
    private var securityIcon: some View {
        switch security {
        case .secure:
            Image(systemName: "lock.fill").font(.caption).foregroundStyle(.secondary)
                .accessibilityLabel(t("address_secure"))
        case .notSecure:
            Image(systemName: "exclamationmark.triangle.fill").font(.caption).foregroundStyle(.orange)
                .accessibilityLabel(t("address_not_secure"))
        case .none:
            EmptyView()
        }
    }

    private var editor: some View {
        HStack(spacing: 8) {
            AddressTextField(text: $field, placeholder: t("address_hint"), focused: $editing, onSubmit: onSubmit)
                .frame(minHeight: 28)
                .accessibilityLabel(t("ios_address_field_label"))
            if !field.isEmpty {
                Button { field = "" } label: { Image(systemName: "xmark.circle.fill").foregroundStyle(.secondary) }
                    .buttonStyle(.plain)
                    .accessibilityLabel(t("address_clear"))
            }
            Button(t("common_cancel")) { editing = false }
                .font(.callout)
        }
    }
}

/// A text field that selects everything when it starts, as a browser's address bar does (SwiftUI's cannot).
struct AddressTextField: UIViewRepresentable {
    @Binding var text: String
    let placeholder: String
    @Binding var focused: Bool
    let onSubmit: (String) -> Void

    func makeUIView(context: Context) -> UITextField {
        let field = UITextField()
        field.delegate = context.coordinator
        field.placeholder = placeholder
        field.keyboardType = .webSearch
        field.returnKeyType = .go
        field.autocapitalizationType = .none
        field.autocorrectionType = .no
        field.spellCheckingType = .no
        field.smartDashesType = .no
        field.smartQuotesType = .no
        field.clearButtonMode = .never
        field.font = UIFont.preferredFont(forTextStyle: .callout)
        field.adjustsFontForContentSizeCategory = true
        field.addTarget(context.coordinator, action: #selector(Coordinator.changed(_:)), for: .editingChanged)
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        return field
    }

    func updateUIView(_ field: UITextField, context: Context) {
        context.coordinator.parent = self
        if field.text != text { field.text = text }
        if focused && !field.isFirstResponder {
            Self.focus(field)
        } else if !focused && field.isFirstResponder {
            DispatchQueue.main.async { field.resignFirstResponder() }
        }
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

        @objc func changed(_ field: UITextField) {
            parent.text = field.text ?? ""
        }

        func textFieldDidBeginEditing(_ field: UITextField) {
            DispatchQueue.main.async { field.selectAll(nil) }
        }

        func textFieldShouldReturn(_ field: UITextField) -> Bool {
            parent.onSubmit(field.text ?? "")
            return true
        }

        func textFieldDidEndEditing(_ field: UITextField) {
            if parent.focused { parent.focused = false }
        }
    }
}
