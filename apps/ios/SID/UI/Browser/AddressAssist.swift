import SwiftUI
import UIKit

/// What the address field and the keys under it share: the field itself, so that a key can type into it, and the host the
/// text so far could finish into (the design's `autocomplete()`).
@MainActor
final class AddressAssist: ObservableObject {
    weak var field: UITextField?
    /// The rest of a host that starts with what was typed, from the pages visited and the bookmarks; nil when there is none.
    var complete: (String) -> String? = { _ in nil }

    /// Types `text` where the caret is.
    func insert(_ text: String) {
        field?.insertText(text)
    }

    /// Replaces the whole text (the paste key) and tells whoever listens to the field.
    func replaceAll(_ text: String) {
        guard let field else { return }
        field.text = text
        field.sendActions(for: .editingChanged)
    }

    /// `autocomplete()`: a host that begins with the typed word and is longer, found among the visited pages.
    func hostCompletion(typed: String, store: BrowserStore) -> String? {
        let word = typed.lowercased()
        guard !word.isEmpty, !word.contains(where: \.isWhitespace) else { return nil }
        var base = word
        for prefix in ["https://", "http://"] where base.hasPrefix(prefix) { base.removeFirst(prefix.count) }
        if base.hasPrefix("www.") { base.removeFirst(4) }
        guard !base.isEmpty, !base.contains("/") else { return nil }
        for visit in store.library.history(query: base, offset: 0, limit: 40) {
            var host = displayHost(address: visit.address).lowercased()
            if host.hasPrefix("www.") { host.removeFirst(4) }
            if host.hasPrefix(base), host.count > base.count { return String(host.dropFirst(base.count)) }
        }
        return nil
    }
}

/// `.qk`: the keys an address needs and a phone's keyboard does not put in reach (`www.`, `.com`, `.kr`, `/`), and the
/// system's own paste button, under the field.
struct AddressQuickKeys: View {
    @Environment(\.sid) private var sid
    @EnvironmentObject private var assist: AddressAssist

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            // On iOS 26 each key is a small piece of Liquid Glass; before that, a wash with a hairline.
            SidGlassGroup(spacing: 7) {
                HStack(spacing: 7) {
                    ForEach(["www.", ".com", ".kr", "/"], id: \.self) { key in
                        Button { assist.insert(key) } label: {
                            Text(verbatim: key)
                                .font(agFont(14.5, 620))
                                .foregroundStyle(sid.ink)
                                .padding(.horizontal, 13)
                                .frame(minWidth: 48)
                                .frame(height: 38)
                                .background { if !SidGlassSystem.isLiquid { RoundedRectangle(cornerRadius: 11, style: .continuous).fill(sid.wash) } }
                                .overlay { if !SidGlassSystem.isLiquid { RoundedRectangle(cornerRadius: 11, style: .continuous).strokeBorder(sid.line, lineWidth: 1) } }
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .sidGlass(RoundedRectangle(cornerRadius: 11, style: .continuous), fallback: .clear, interactive: true)
                        .accessibilityLabel(key)
                    }
                    PasteButton(payloadType: String.self) { strings in
                        if let text = strings.first { assist.replaceAll(text) }
                    }
                    .labelStyle(.titleOnly)
                    .buttonBorderShape(.roundedRectangle(radius: 11))
                    .tint(sid.accent)
                    .frame(height: 38)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
        }
    }
}
