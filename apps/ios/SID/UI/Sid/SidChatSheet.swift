import SwiftUI

/// Sid's page chat (`#ai`): a system sheet that rests half way up with the page still in reach behind it and opens to the
/// full height when pulled. A header with where the question is about, the conversation, quick actions, and the field.
struct SidChatSheet: View {
    @Environment(\.sid) private var sid
    @EnvironmentObject private var model: SidModel
    @EnvironmentObject private var store: BrowserStore
    @State private var draft = ""
    @FocusState private var focused: Bool

    static let half = PresentationDetent.fraction(0.52)

    var body: some View {
        VStack(spacing: 0) {
            header
            conversation
            quickActions
            composer
        }
        .padding(.top, 14)
        .presentationDetents([Self.half, .large])
        .presentationDragIndicator(.visible)
        .presentationBackgroundInteraction(.enabled(upThrough: Self.half))
        .onChange(of: model.focusTick) { _, _ in focused = true }
        .onAppear { if model.focusTick > 0 { focused = true } }
        .accessibilityLabel(t("sid_title"))
    }

    // MARK: header

    private var header: some View {
        HStack(spacing: 8) {
            HStack(spacing: 8) {
                if model.onStartPage {
                    SidMark(width: 14, tint: sid.brand)
                } else {
                    SiteFav(host: displayHost(address: store.state.active?.address ?? ""), size: 22, radius: 7)
                }
                Text(verbatim: model.onStartPage ? t("sid_scope_new_tab") : t("sid_scope_page"))
                    .font(agFont(13.5, 650))
                    .foregroundStyle(sid.ink)
            }
            .padding(.leading, 8)
            .padding(.trailing, 14)
            .frame(height: 38)
            .sidGlass(Capsule(), fallback: sid.wash, interactive: false)
            Spacer(minLength: 0)
            Button { model.open = false } label: {
                SidIcon("x", size: 18, tint: sid.ink)
                    .frame(width: 38, height: 38)
                    .contentShape(Circle())
            }
            .buttonStyle(.plain)
            .sidGlass(Circle(), fallback: sid.wash, interactive: true)
            .accessibilityLabel(t("sid_close"))
        }
        .padding(.leading, 14)
        .padding(.trailing, 12)
        .padding(.bottom, 8)
    }

    // MARK: conversation

    private var conversation: some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(spacing: 14) {
                    if model.messages.isEmpty { empty }
                    ForEach(model.messages) { message in
                        row(message).id(message.id)
                    }
                    Color.clear.frame(height: 1).id("end")
                }
                .padding(.horizontal, 16)
                .padding(.top, 2)
                .padding(.bottom, 12)
            }
            .scrollDismissesKeyboard(.interactively)
            .onChange(of: model.messages.last?.shownCount) { _, _ in proxy.scrollTo("end") }
            .onChange(of: model.messages.count) { _, _ in withAnimation(.cssEase(0.25)) { proxy.scrollTo("end") } }
        }
    }

    private var empty: some View {
        VStack(spacing: 6) {
            SidMark(width: 26, tint: sid.brand).padding(.bottom, 6)
            Text(verbatim: model.onStartPage ? t("sid_empty_title_ntp") : t("sid_empty_title"))
                .font(agFont(17, 700)).foregroundStyle(sid.ink)
            Text(verbatim: t("sid_empty_body")).font(agFont(13.5)).foregroundStyle(sid.muted)
        }
        .multilineTextAlignment(.center)
        .padding(.horizontal, 24)
        .padding(.vertical, 24)
        .frame(maxWidth: .infinity)
    }

    @ViewBuilder
    private func row(_ message: SidMessage) -> some View {
        switch message.role {
        case .user:
            VStack(alignment: .leading, spacing: 8) {
                if let attached = message.attached {
                    HStack(spacing: 8) {
                        if let thumb = message.thumb {
                            Image(uiImage: thumb).resizable().scaledToFill().frame(width: 44, height: 44)
                                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                        }
                        Text(verbatim: attached).font(agFont(12.5, 650)).foregroundStyle(sid.muted)
                    }
                }
                Text(verbatim: message.text).font(agFont(15)).foregroundStyle(sid.ink).lineSpacing(4)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .background(
                UnevenRoundedRectangle(topLeadingRadius: 20, bottomLeadingRadius: 20, bottomTrailingRadius: 6, topTrailingRadius: 20)
                    .fill(sid.wash)
            )
            .frame(maxWidth: .infinity, alignment: .trailing)
            .padding(.leading, 40)
        case .sid:
            answer(message)
        }
    }

    private func answer(_ message: SidMessage) -> some View {
        let shown = String(message.full.prefix(message.shownCount))
        let lines = shown.components(separatedBy: "\n")
        return VStack(alignment: .leading, spacing: 8) {
            SidMark(width: 15, tint: sid.brand)
            VStack(alignment: .leading, spacing: 6) {
                if message.live && message.shownCount == 0 {
                    ProgressView().controlSize(.small).tint(sid.brand)
                }
                ForEach(Array(lines.enumerated()), id: \.offset) { index, line in
                    if !line.isEmpty || index == 0 {
                        HStack(alignment: .firstTextBaseline, spacing: 8) {
                            if index > 0 { Text(verbatim: "•").foregroundStyle(sid.muted) }
                            lineText(index, line, last: index == lines.count - 1 && message.live)
                        }
                    }
                }
            }
            .font(agFont(15.5))
            .foregroundStyle(sid.ink)
            .lineSpacing(5)
            if !message.card.isEmpty, let ask = message.ask {
                ChoiceCardView(
                    why: message.why, choices: message.card,
                    look: CardLook(ink: sid.ink, muted: sid.muted, accent: sid.accent, line: sid.line),
                    onAnswer: { model.answer(ask, $0) })
            } else if !message.choices.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(message.choices) { choice in
                            chip(choice.label, primary: choice.id == message.choices.first?.id) { model.choose(choice) }
                        }
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(message.full)
    }

    private func lineText(_ index: Int, _ text: String, last: Bool) -> some View {
        (Text(verbatim: text) + (last ? Text(verbatim: " ▍").foregroundColor(sid.brand) : Text(verbatim: "")))
    }

    // MARK: quick actions and composer

    @ViewBuilder
    private var quickActions: some View {
        if model.onPage || model.agentRunning {
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    if model.agentRunning {
                        chip(t("sid_agent_stop"), primary: true) { model.stopAgent() }
                    }
                    if model.onPage {
                        chip(t("sid_chip_summary"), mark: true, primary: !model.agentRunning) { model.summarize() }
                        chip(t("sid_chip_lasso"), icon: "lasso") { model.startLasso() }
                    }
                }
                .padding(.horizontal, 12)
                .padding(.top, 2)
                .padding(.bottom, 8)
            }
        }
    }

    private func chip(_ title: String, mark: Bool = false, icon: String? = nil, primary: Bool = false, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 6) {
                if mark { SidMark(width: 12, tint: sid.accent) }
                if let icon { SidIcon(icon, size: 16, tint: sid.muted) }
                Text(verbatim: title).font(agFont(13.5, 640)).foregroundStyle(primary ? sid.accent : sid.ink).lineLimit(1)
            }
            .padding(.horizontal, 14)
            .frame(height: 38)
            .overlay { if !SidGlassSystem.isLiquid { Capsule().strokeBorder(primary ? sid.brand.opacity(0.4) : sid.line, lineWidth: 1) } }
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .sidGlass(
            Capsule(), fallback: primary ? sid.brand.opacity(0.16) : sid.wash, tint: primary ? sid.brand.opacity(0.4) : nil,
            interactive: true)
    }

    @ViewBuilder
    private var pendingArea: some View {
        if let pending = model.pending {
            HStack(spacing: 8) {
                if let thumb = pending.thumb {
                    Image(uiImage: thumb).resizable().scaledToFill().frame(width: 36, height: 36)
                        .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
                }
                Text(verbatim: t("sid_selected_area")).font(agFont(13, 650)).foregroundStyle(sid.ink)
                Spacer(minLength: 0)
                Button { model.pending = nil } label: {
                    SidIcon("x", size: 16, tint: sid.muted).frame(width: 32, height: 32).contentShape(Circle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(t("common_cancel"))
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 4)
            .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(sid.wash))
            .padding(.horizontal, 12)
        }
    }

    private var composer: some View {
        VStack(spacing: 6) {
            pendingArea
            composerRow
        }
    }

    private var composerRow: some View {
        HStack(spacing: 6) {
            Menu {
                Button { model.startLasso() } label: { Label(t("sid_attach_lasso"), systemImage: "lasso") }
                Button { draft = ""; model.summarize() } label: { Label(t("sid_attach_page"), systemImage: "doc.text") }
            } label: {
                SidIcon("plus", size: 21, tint: sid.muted).frame(width: 44, height: 44).contentShape(Circle())
            }
            .accessibilityLabel(t("sid_attach"))
            TextField("", text: $draft, prompt: Text(verbatim: model.onStartPage ? t("sid_placeholder_ntp") : t("sid_placeholder")).foregroundColor(sid.muted))
                .font(agFont(16))
                .foregroundStyle(sid.ink)
                .tint(sid.brand)
                .focused($focused)
                .submitLabel(.send)
                .onSubmit(send)
                .padding(.horizontal, 16)
                .frame(height: 48)
                .sidGlass(Capsule(), fallback: sid.pill, interactive: false)
                .overlay(Capsule().strokeBorder(sid.brand.opacity(focused ? 0.65 : 0), lineWidth: 2))
                .accessibilityLabel(t("sid_title"))
            Button(action: send) {
                SidIcon("send", size: 21, tint: sid.onAccent)
                    .frame(width: 48, height: 48)
                    .background { if !SidGlassSystem.isLiquid { Circle().fill(sid.accent) } }
                    .contentShape(Circle())
            }
            .buttonStyle(.plain)
            .sidGlass(Circle(), fallback: .clear, tint: sid.accent.opacity(0.9), interactive: true)
            .disabled(draft.trimmingCharacters(in: .whitespaces).isEmpty)
            .opacity(draft.trimmingCharacters(in: .whitespaces).isEmpty ? 0.5 : 1)
            .accessibilityLabel(t("sid_send"))
        }
        .padding(.horizontal, 12)
        .padding(.top, 4)
        .padding(.bottom, 8)
    }

    private func send() {
        let question = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !question.isEmpty else { return }
        draft = ""
        let selection = model.pending
        model.pending = nil
        model.ask(question, selection: selection)
    }
}
