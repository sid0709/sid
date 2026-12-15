import Combine
import SwiftUI
import UIKit

/// One line of a conversation with Sid.
struct SidMessage: Identifiable {
    enum Role { case user, sid }

    var id = UUID()
    let role: Role
    /// What was asked, or the first line of the answer.
    var text: String
    /// The points of an answer, each shown as a bullet.
    var points: [String] = []
    /// How much of an answer has been typed out so far (`aiStreamLocal`); the whole of it when `live` is false.
    var shownCount = 0
    var live = false
    /// A picked area of the page the question is about, and its picture.
    var attached: String?
    var thumb: UIImage?
    /// What the person may answer a question of the agent's with (`SidAgent.swift`).
    var choices: [SidChoice] = []
    /// A question that offers answers, drawn as their card (`AgentChoiceCard.swift`): the answers, why it asks, and the
    /// question they answer.
    var card: [CardChoice] = []
    var why = ""
    var ask: MobileAskId?

    /// The answer in one string, as it is typed out.
    var full: String { ([text] + points).joined(separator: "\n") }
}

/// What a lasso picked: the page's blocks inside the drawn region and a picture of the region.
struct SidSelection {
    var blocks: [SidBlock]
    var thumb: UIImage?
    var text: String { blocks.map(\.text).joined(separator: " ") }
}

/// The state of Sid's layer: whether the sheet and the lasso are up, and a conversation for each tab. The answers come
/// from `provider` (the local one, until a model is plugged in).
@MainActor
final class SidModel: ObservableObject {
    @Published var open = false
    @Published var lasso = false
    /// A picked area waiting for the question that goes with it ("Ask…" on the lasso's buttons).
    @Published var pending: SidSelection?
    @Published private(set) var threads: [UInt64: [SidMessage]] = [:]
    /// Bumped to ask the sheet's field for the keyboard.
    @Published var focusTick = 0
    weak var store: BrowserStore?
    var onAgentHome: () -> Void = {}
    var provider: SidAnswerProvider = SidLocal()
    private var typing: [UUID: Task<Void, Never>] = [:]
    /// The agent's mission of each tab's conversation, once one was asked with a model key (`SidAgent.swift`).
    var missionOf: [UInt64: String] = [:]
    /// The watch on the agent's missions, which redraws the sheet.
    var agentWatch: AnyCancellable?

    var tabId: UInt64? { store?.state.active?.id }
    var messages: [SidMessage] {
        guard let tab = tabId else { return [] }
        if let mission = agentMission(tab) { return conversation(mission) }
        return threads[tab] ?? []
    }
    var onStartPage: Bool { store?.state.active?.isStartPage ?? true }
    var onPage: Bool { store?.activePage != nil && !onStartPage }

    func toggle() {
        if open { open = false } else { show() }
    }

    func show(focus: Bool = false) {
        lasso = false
        open = true
        if focus { focusTick += 1 }
    }

    func startLasso() {
        open = false
        lasso = true
    }

    // MARK: asking

    func summarize() {
        show()
        ask(t("sid_summary_q"), summary: true)
    }

    /// Adds the question and an answer that types itself out. A picked area, when there is one, is what is asked about.
    func ask(_ question: String, summary: Bool = false, explain: Bool = false, selection: SidSelection? = nil) {
        guard let id = tabId else { return }
        let question = question.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !question.isEmpty else { return }
        // With a model key the agent answers, working on the page (`SidAgent.swift`).
        if askAgent(question, tab: id, selection: selection) { return }
        var asked = SidMessage(role: .user, text: question)
        if let selection {
            asked.attached = t("sid_selected_area")
            asked.thumb = selection.thumb
        }
        let reply = SidMessage(role: .sid, text: "", live: true)
        threads[id, default: []] += [asked, reply]
        let mine = reply.id
        let page = store?.activePage
        let provider = provider
        typing[mine] = Task { [weak self] in
            let pageBlocks = await page?.sidBlocks() ?? []
            let blocks = selection?.blocks ?? pageBlocks
            let title = page?.sidTitle ?? ""
            let result: SidReply
            if explain, let selection {
                result = provider.explain(selection.text, blocks: pageBlocks)
            } else if summary {
                result = provider.summary(title: title, blocks: blocks)
            } else {
                result = provider.answer(question, blocks: blocks)
            }
            await self?.type(result, into: mine, tab: id)
        }
    }

    /// `aiStreamLocal`: the answer appears a few letters at a time.
    private func type(_ reply: SidReply, into messageId: UUID, tab: UInt64) async {
        guard var thread = threads[tab], let at = thread.firstIndex(where: { $0.id == messageId }) else { return }
        thread[at].text = reply.intro
        thread[at].points = reply.points
        threads[tab] = thread
        let total = thread[at].full.count
        var shown = 0
        while shown < total, !Task.isCancelled {
            shown = min(total, shown + 3)
            update(messageId, tab: tab) { $0.shownCount = shown }
            try? await Task.sleep(for: .milliseconds(16))
        }
        update(messageId, tab: tab) {
            $0.shownCount = total
            $0.live = false
        }
        typing[messageId] = nil
    }

    private func update(_ id: UUID, tab: UInt64, _ change: (inout SidMessage) -> Void) {
        guard var thread = threads[tab], let at = thread.firstIndex(where: { $0.id == id }) else { return }
        change(&thread[at])
        threads[tab] = thread
    }

    func forget(tab: UInt64) {
        threads[tab] = nil
        missionOf[tab] = nil
    }
}
