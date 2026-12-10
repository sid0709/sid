import Foundation

/// The answers Sid gives with no model behind it: the design's "local mode" (`aiLocalSummary`, `aiLocalAsk`,
/// `aiLocalExplain`), done over the text of the page in front. Sentences are picked, never invented. A live model plugs in
/// behind `SidAnswerProvider` and replaces this.
protocol SidAnswerProvider {
    func summary(title: String, blocks: [SidBlock]) -> SidReply
    func answer(_ question: String, blocks: [SidBlock]) -> SidReply
    func explain(_ text: String, blocks: [SidBlock]) -> SidReply
}

/// What Sid says: a first line and, under it, points (each a bullet) or none.
struct SidReply: Equatable {
    var intro: String
    var points: [String]
}

struct SidLocal: SidAnswerProvider {
    /// 3 points spread over the page's paragraphs (`aiLocalSummary`).
    func summary(title: String, blocks: [SidBlock]) -> SidReply {
        let paras = blocks.map(\.text).filter { $0.count >= 24 }
        guard !paras.isEmpty else { return SidReply(intro: t("sid_no_text"), points: []) }
        var picks: [String] = []
        if paras.count <= 3 {
            picks = paras
        } else {
            for k in 0 ..< 3 { picks.append(paras[Int((Double(k) * Double(paras.count - 1) / 2).rounded())]) }
        }
        let name = title.trimmingCharacters(in: .whitespacesAndNewlines)
        return SidReply(
            intro: name.isEmpty ? t("sid_answer_intro") : t("sid_summary_intro", name),
            points: picks.map { Self.first($0, 96) })
    }

    /// The 2 sentences of the page that share most with the question (`aiLocalAsk`).
    func answer(_ question: String, blocks: [SidBlock]) -> SidReply {
        let hits = Self.retrieve(question, in: blocks.map(\.text), limit: 2)
        guard !hits.isEmpty else { return SidReply(intro: t("sid_no_answer"), points: []) }
        return SidReply(intro: t("sid_answer_intro"), points: hits.map { Self.first($0, 120) })
    }

    /// The gist of a passage, and where else on the page the same words come up (`aiLocalExplain`).
    func explain(_ text: String, blocks: [SidBlock]) -> SidReply {
        let clean = text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        guard !clean.isEmpty else { return SidReply(intro: t("sid_lasso_empty"), points: []) }
        var points: [String] = []
        let others = blocks.map(\.text).filter { $0 != clean && !clean.contains($0) }
        if let rel = Self.retrieve(clean, in: others, limit: 1, minimum: 6).first { points.append(Self.first(rel, 96)) }
        return SidReply(intro: t("sid_explain_intro", Self.first(clean, 100)), points: points)
    }

    // MARK: picking sentences

    static func first(_ text: String, _ limit: Int) -> String {
        let clean = text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        guard clean.count > limit else { return clean }
        var cut = String(clean.prefix(limit))
        if let space = cut.lastIndex(of: " "), cut.distance(from: cut.startIndex, to: space) > limit / 2 { cut = String(cut[..<space]) }
        return cut + "…"
    }

    private static let stop: Set<String> = [
        "the", "and", "for", "with", "that", "this", "from", "are", "was", "you", "your", "have", "has", "not", "but", "what",
        "how", "can", "about", "page", "tell", "who", "when", "where", "which", "does", "there", "their", "they",
    ]

    /// Words of a text; a run of Chinese, Japanese or Korean letters gives its letter pairs, which stand in for words.
    static func tokens(_ text: String) -> [String] {
        var out: [String] = []
        for word in text.lowercased().components(separatedBy: CharacterSet.alphanumerics.inverted) where !word.isEmpty {
            if word.unicodeScalars.contains(where: { $0.value >= 0x1100 }) {
                let letters = Array(word)
                if letters.count == 1 { out.append(word) }
                for i in 0 ..< max(0, letters.count - 1) { out.append(String(letters[i ... i + 1])) }
            } else if word.count >= 3, !stop.contains(word) {
                out.append(word)
            }
        }
        return out
    }

    /// The `limit` sentences with most words in common with `query`, in the order the page has them.
    static func retrieve(_ query: String, in texts: [String], limit: Int, minimum: Int = 1) -> [String] {
        let wanted = Set(tokens(query))
        guard !wanted.isEmpty else { return [] }
        var scored: [(index: Int, score: Double, text: String)] = []
        var index = 0
        for block in texts {
            block.enumerateSubstrings(in: block.startIndex..., options: .bySentences) { sentence, _, _, _ in
                defer { index += 1 }
                guard let sentence, sentence.count >= minimum else { return }
                let have = Set(tokens(sentence))
                let shared = Double(wanted.intersection(have).count)
                guard shared > 0 else { return }
                scored.append((index, shared / sqrt(Double(max(have.count, 1))) + shared, sentence))
            }
        }
        let best = scored.sorted { $0.score > $1.score }.prefix(limit).sorted { $0.index < $1.index }
        var seen = Set<String>()
        return best.map(\.text).filter { seen.insert($0).inserted }
    }
}
