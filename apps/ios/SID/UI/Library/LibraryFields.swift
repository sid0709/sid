import SwiftUI

/// The search field under the tabs: the words typed and what it says while it is empty.
struct LibrarySearch {
    let text: Binding<String>
    let placeholder: String
}

/// The design's rounded field (`.lib-search`): 42 pt high, on the wash colour, with an `icon` in front, the text field
/// from `field` and whatever `end` puts after it.
struct LibraryPillFrame<Field: View, End: View>: View {
    @Environment(\.sid) private var sid
    let icon: String
    let field: Field
    let end: End

    init(icon: String, @ViewBuilder field: () -> Field, @ViewBuilder end: () -> End) {
        self.icon = icon
        self.field = field()
        self.end = end()
    }

    var body: some View {
        HStack(spacing: 8) {
            SidIcon(icon, size: 18, tint: sid.muted)
            field
                .padding(.trailing, 10)
                .frame(maxWidth: .infinity, alignment: .leading)
            end
        }
        .padding(.leading, 14)
        .padding(.trailing, 4)
        .frame(maxWidth: .infinity)
        .frame(height: 42)
        .sidGlass(Capsule(), fallback: sid.wash, interactive: false)
    }
}

extension LibraryPillFrame where End == EmptyView {
    init(icon: String, @ViewBuilder field: () -> Field) {
        self.init(icon: icon, field: field, end: { EmptyView() })
    }
}

/// The text of a field: 16 pt in the ink colour, and `placeholder` in the muted colour while it is empty (the design's
/// `.lib-search input`).
struct LibraryTextField: View {
    @Environment(\.sid) private var sid
    let placeholder: String
    @Binding var text: String

    var body: some View {
        TextField("", text: $text, prompt: Text(placeholder).foregroundColor(sid.muted))
            .font(agFont(16))
            .foregroundStyle(sid.ink)
            .tint(sid.ink)
            .accessibilityLabel(placeholder)
    }
}

/// The round button that empties a field.
struct LibraryClearButton: View {
    @Environment(\.sid) private var sid
    let label: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            SidIcon("x", size: 16, tint: sid.muted)
                .frame(width: 34, height: 34)
        }
        .buttonStyle(LibraryPressStyle(rest: .clear, held: sid.pill, shape: Circle()))
        .accessibilityLabel(label)
    }
}

/// The search field of a library page; its keyboard button hides the keyboard.
struct LibrarySearchBar: View {
    let search: LibrarySearch
    @FocusState private var focused: Bool

    var body: some View {
        LibraryPillFrame(icon: "search") {
            LibraryTextField(placeholder: search.placeholder, text: search.text)
                .focused($focused)
                .submitLabel(.search)
                .onSubmit { focused = false }
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
        } end: {
            if !search.text.wrappedValue.isEmpty {
                LibraryClearButton(label: t("library_clear_search")) { search.text.wrappedValue = "" }
            }
        }
    }
}
