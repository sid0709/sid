import SwiftUI

// The card of a question that offers answers, as both of the iPhone's views draw it (docs/full-agent-harness.md §11 W3):
// why the run asks, its answers with the one it recommends first, and a field for the person's own words. The agent home
// and simple Sid put it on their own surface, in their own colours, under the question; what it shows, and in what order,
// is the same in both, and in the Mac's panel and Full Agent (`agent_home::choice_card`).

/// One answer of a card.
struct CardChoice: Identifiable, Equatable {
    var id: String { label }
    let label: String
    /// A line on what it means; empty when there is none.
    let detail: String
    /// The answer the run recommends, and goes on with until the person answers.
    let recommended: Bool

    init(label: String, detail: String = "", recommended: Bool = false) {
        self.label = label
        self.detail = detail
        self.recommended = recommended
    }

    init(_ choice: MobileChoice) {
        self.init(label: choice.label, detail: choice.detail, recommended: choice.recommended)
    }
}

/// The answers in the order a card shows them: the recommended one first, the others as the run wrote them.
func cardOrder(_ choices: [CardChoice]) -> [CardChoice] {
    choices.filter(\.recommended) + choices.filter { !$0.recommended }
}

/// The colours a card is drawn in; each view gives its own.
struct CardLook {
    var ink: Color
    var muted: Color
    var accent: Color
    var line: Color
    /// The size of an answer's words; the rest is sized from it.
    var size: CGFloat = 15
}

struct ChoiceCardView: View {
    let why: String
    let choices: [CardChoice]
    let look: CardLook
    /// One of the answers, or the person's own words.
    let onAnswer: (String) -> Void
    @State private var own = ""
    @FocusState private var typing: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if !why.isEmpty {
                Text(verbatim: why)
                    .font(agFont(look.size - 2))
                    .foregroundStyle(look.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
            ForEach(cardOrder(choices)) { choice in
                Button { onAnswer(choice.label) } label: { row(choice) }
                    .buttonStyle(.plain)
            }
            HStack(spacing: 8) {
                TextField(t("ios_agent_card_own_answer"), text: $own)
                    .font(agFont(look.size - 1))
                    .foregroundStyle(look.ink)
                    .focused($typing)
                    .submitLabel(.send)
                    .onSubmit(send)
                if !own.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    Button(action: send) {
                        Image(systemName: "arrow.up.circle.fill")
                            .font(.system(size: 24))
                            .foregroundStyle(look.accent)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(t("ios_agent_card_send"))
                }
            }
            .padding(.horizontal, 12)
            .frame(minHeight: 44)
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(typing ? look.accent : look.line, lineWidth: 1))
        }
    }

    private func row(_ choice: CardChoice) -> some View {
        let shape = RoundedRectangle(cornerRadius: 12)
        return VStack(alignment: .leading, spacing: 3) {
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                Text(verbatim: choice.label)
                    .font(agFont(look.size, 640))
                    .foregroundStyle(look.ink)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if choice.recommended {
                    Text(verbatim: "★ " + t("ios_agent_card_recommended"))
                        .font(agFont(look.size - 4, 700))
                        .foregroundStyle(look.accent)
                }
            }
            if !choice.detail.isEmpty {
                Text(verbatim: choice.detail)
                    .font(agFont(look.size - 2))
                    .foregroundStyle(look.muted)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(shape.fill(choice.recommended ? look.accent.opacity(0.12) : Color.clear))
        .overlay(shape.strokeBorder(choice.recommended ? look.accent.opacity(0.7) : look.line, lineWidth: 1))
        .contentShape(shape)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isButton)
    }

    private func send() {
        let text = own.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        own = ""
        typing = false
        onAnswer(text)
    }
}
