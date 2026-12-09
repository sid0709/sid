import SwiftUI

/// `title` with the first place `query` appears in it (ignoring case) in heavier type: `mark` in the design.
private func highlighted(_ title: String, _ query: String) -> Text {
    guard !query.isEmpty, let range = title.range(of: query, options: .caseInsensitive) else { return Text(verbatim: title) }
    return Text(verbatim: String(title[..<range.lowerBound]))
        + Text(verbatim: String(title[range])).font(agFont(15.5, 780))
        + Text(verbatim: String(title[range.upperBound...]))
}

/// One row of the list (`.sg`): a round icon, the title with what was typed in heavier type, a smaller line under it and,
/// when `onFill` is there, the arrow that copies the row's words into the address field. The `best` row has the brand tint
/// and keeps it while pressed; another row takes the pill colour while pressed. `description` is what VoiceOver says for
/// the whole row, when the words on it are not enough.
struct SuggestionLine: View {
    @Environment(\.sid) private var sid
    let icon: String
    let title: String
    let query: String
    let sub: String?
    let best: Bool
    var accent = false
    var description: String?
    let onClick: () -> Void
    var onFill: (() -> Void)?
    @State private var down = false

    init(
        icon: String, title: String, query: String, sub: String?, best: Bool, accent: Bool = false, description: String? = nil,
        onClick: @escaping () -> Void, onFill: (() -> Void)? = nil
    ) {
        self.icon = icon
        self.title = title
        self.query = query
        self.sub = sub
        self.best = best
        self.accent = accent
        self.description = description
        self.onClick = onClick
        self.onFill = onFill
    }

    var body: some View {
        HStack(spacing: 0) {
            Button(action: onClick) { face }
                .buttonStyle(SuggestionPress(down: $down))
                .accessibilityLabel(description ?? [title, sub].compactMap { $0 }.joined(separator: ", "))
            if let onFill {
                Button(action: onFill) {
                    SidIcon("fill", size: 18, tint: sid.muted)
                        .frame(width: 44, height: 44)
                }
                .buttonStyle(SheetTapStyle(shape: Circle()))
                .accessibilityLabel(t("sheets_suggest_fill"))
            }
        }
        .padding(.trailing, 8)
        .frame(maxWidth: .infinity)
        .background(best ? sid.brand.opacity(0.11) : (down ? sid.pill : Color.clear))
    }

    private var face: some View {
        HStack(spacing: 12) {
            SidIcon(icon, size: 19, tint: accent ? sid.accent : sid.muted)
                .frame(width: 36, height: 36)
                .background(sid.wash, in: Circle())
            VStack(alignment: .leading, spacing: 0) {
                SheetText(highlighted(title, query), size: 15.5, weight: 560, maxLines: 1)
                if let sub { SheetText(sub, size: 12.5, color: sid.muted, maxLines: 1) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(EdgeInsets(top: 6, leading: 16, bottom: 6, trailing: 8))
        .frame(minHeight: 58)
        .frame(maxWidth: .infinity)
        .contentShape(Rectangle())
    }
}

/// Tells its row whether the main button is down, so that the whole row (the arrow too) takes the pill colour.
private struct SuggestionPress: ButtonStyle {
    @Binding var down: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .onChange(of: configuration.isPressed) { _, pressed in down = pressed }
    }
}

/// The answer to a sum or a conversion (`.ans`): the sum, the answer big under it, and what a tap does.
struct AnswerSuggestion: View {
    @Environment(\.sid) private var sid
    let sum: String
    let result: String
    let onClick: () -> Void

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 22)
        Button(action: onClick) {
            VStack(alignment: .leading, spacing: 1) {
                SheetText(question, size: 13, color: sid.muted, maxLines: 1)
                SheetText(result, size: 32, weight: 720, lineHeight: 1.2, spacing: -0.025, maxLines: 1, tabular: true)
                SheetText(t("address_copy_answer"), size: 12.5, color: sid.accent, weight: 700)
                    .padding(.top, 4)
            }
            .padding(EdgeInsets(top: 14, leading: 18, bottom: 12, trailing: 18))
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(sid.card, in: shape)
            .overlay(shape.strokeBorder(sid.dark ? Color.white.opacity(0.07) : rgba(14, 22, 36, 0.06), lineWidth: 1))
            .agShadow(sid.dark ? Color.black.opacity(0.5) : rgba(10, 20, 40, 0.16), blur: 30, y: 10)
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .padding(.horizontal, 12)
        .padding(.vertical, 6)
    }

    /// The sum without its answer, "2+2 =", the line above the answer.
    private var question: String {
        var text = sum
        if text.hasSuffix(result) { text.removeLast(result.count) }
        return text.trimmingCharacters(in: .whitespaces)
    }
}
