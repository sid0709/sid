import CryptoKit
import Foundation

/// Where a watched part of a page is: the text right before it and right after it (anchors to find it again), and what it
/// said at the last check. All of it is squeezed text (`WatchText.squeeze`).
struct WatchedPart: Codable, Equatable, Sendable {
    var before: String
    var text: String
    var after: String
    /// The words the person chose, as they read them, for Settings.
    var label: String
}

/// The text of a page as a watch compares it from one check to the next: what can be read in the page's own HTML, without
/// running its scripts, without its head, scripts, styles, comments and drawings, and with every space taken out (`squeeze`),
/// so a page that only moved its line breaks or its layout has not changed. Pure functions, no state.
enum WatchText {
    /// How much text before and after a part is kept to find it again.
    static let anchorLength = 32

    /// Elements whose content is not read: the head (and a title outside it), scripts, styles, `noscript`, templates, SVG.
    private static let dropped = try! NSRegularExpression(
        pattern: "<!--[\\s\\S]*?-->|<(head|title|script|style|noscript|template|svg)\\b[^>]*>[\\s\\S]*?</\\1\\s*>",
        options: [.caseInsensitive])
    private static let tags = try! NSRegularExpression(pattern: "<[^>]*>")
    private static let references = try! NSRegularExpression(pattern: "&(#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[a-zA-Z][a-zA-Z0-9]{1,31});")
    private static let named: [String: String] = [
        "amp": "&", "lt": "<", "gt": ">", "quot": "\"", "apos": "'", "nbsp": "\u{00A0}", "copy": "©", "reg": "®",
        "trade": "™", "hellip": "…", "mdash": "—", "ndash": "–", "lsquo": "‘", "rsquo": "’", "ldquo": "“", "rdquo": "”",
        "sbquo": "‚", "bdquo": "„", "bull": "•", "middot": "·", "laquo": "«", "raquo": "»", "euro": "€", "pound": "£",
        "yen": "¥", "cent": "¢", "won": "₩", "times": "×", "divide": "÷", "deg": "°", "plusmn": "±", "sect": "§",
        "para": "¶", "shy": "\u{00AD}", "zwj": "\u{200D}", "zwnj": "\u{200C}", "thinsp": "\u{2009}", "ensp": "\u{2002}",
        "emsp": "\u{2003}", "hearts": "♥", "larr": "←", "rarr": "→", "uarr": "↑", "darr": "↓", "check": "✓",
    ]
    /// Characters that take no room: never a difference.
    private static let invisible: Set<UInt32> = [0x00AD, 0x200B, 0x200C, 0x200D, 0x2060, 0xFEFF]

    /// The readable text of `html`, its character references decoded. Tags become spaces; spaces are kept as they come.
    static func text(fromHTML html: String) -> String {
        var text = replace(dropped, in: html) { _ in " " }
        text = replace(tags, in: text) { _ in " " }
        return replace(references, in: text) { reference in decode(reference) }
    }

    /// `text` without white space or characters that take no room: what a watch compares, finds a part in and hashes.
    static func squeeze(_ text: String) -> String {
        var scalars = String.UnicodeScalarView()
        for scalar in text.unicodeScalars
        where !CharacterSet.whitespacesAndNewlines.contains(scalar) && !invisible.contains(scalar.value) {
            scalars.append(scalar)
        }
        return String(scalars)
    }

    /// The SHA-256 of `text`, as hex.
    static func hash(_ text: String) -> String { hash(Data(text.utf8)) }

    static func hash(_ data: Data) -> String {
        SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
    }

    // MARK: A part of the page

    /// The part of `page` (squeezed text) that the person's `selection` stands for. `context` is what came before the
    /// selection on the page they were reading: where the words appear more than once, the place whose text before it
    /// agrees with it longest is taken. Nil when the words are not in the page's own HTML (the site draws them by script).
    static func part(selection: String, context: String, in page: String) -> WatchedPart? {
        let target = squeeze(selection)
        guard !target.isEmpty else { return nil }
        let lead = squeeze(context)
        var best: Range<String.Index>?
        var bestScore = -1
        var start = page.startIndex
        var seen = 0
        while seen < 200, start < page.endIndex, let found = page.range(of: target, range: start ..< page.endIndex) {
            let score = commonSuffix(page[..<found.lowerBound], lead, limit: 64)
            if score > bestScore {
                best = found
                bestScore = score
            }
            start = page.index(after: found.lowerBound)
            seen += 1
        }
        guard let best else { return nil }
        let label = selection.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        return WatchedPart(
            before: String(page[..<best.lowerBound].suffix(anchorLength)), text: target,
            after: String(page[best.upperBound...].prefix(anchorLength)), label: String(label.prefix(120)))
    }

    /// What the part says in `page` now: the text between its anchors, or, where only one anchor is left, as much text as
    /// the part had next to it. Nil when neither anchor is in the page any more.
    static func region(of part: WatchedPart, in page: String) -> String? {
        if page.contains(part.before + part.text + part.after) { return part.text }
        let reach = part.text.count * 4 + 400
        // After each place the text before the part is found (the start of the page if there was none), the first place
        // the text after it follows within reach.
        var starts: [String.Index] = []
        if part.before.isEmpty {
            starts = [page.startIndex]
        } else {
            var from = page.startIndex
            while starts.count < 50, from < page.endIndex, let found = page.range(of: part.before, range: from ..< page.endIndex) {
                starts.append(found.upperBound)
                from = page.index(after: found.lowerBound)
            }
        }
        for start in starts {
            let tail = page[start...]
            if part.after.isEmpty { return String(tail.prefix(reach)) }
            if let end = tail.prefix(reach).range(of: part.after) { return String(tail[..<end.lowerBound]) }
        }
        if let start = starts.first { return String(page[start...].prefix(part.text.count)) }
        if !part.after.isEmpty, let end = page.range(of: part.after) {
            return String(page[..<end.lowerBound].suffix(part.text.count))
        }
        return nil
    }

    // MARK: Helpers

    /// How many characters `text` and `other` have in common at their ends, up to `limit`.
    private static func commonSuffix(_ text: Substring, _ other: String, limit: Int) -> Int {
        var count = 0
        var a = text.endIndex
        var b = other.endIndex
        while count < limit, a > text.startIndex, b > other.startIndex {
            a = text.index(before: a)
            b = other.index(before: b)
            guard text[a] == other[b] else { break }
            count += 1
        }
        return count
    }

    private static func decode(_ reference: String) -> String? {
        let body = reference.dropFirst().dropLast()
        if body.hasPrefix("#x") || body.hasPrefix("#X") {
            return UInt32(body.dropFirst(2), radix: 16).flatMap(Unicode.Scalar.init).map { String(Character($0)) }
        }
        if body.hasPrefix("#") {
            return UInt32(body.dropFirst()).flatMap(Unicode.Scalar.init).map { String(Character($0)) }
        }
        return named[String(body)]
    }

    /// `text` with each match of `pattern` replaced by what `transform` makes of it (kept as it is where that is nil).
    private static func replace(_ pattern: NSRegularExpression, in text: String, _ transform: (String) -> String?) -> String {
        let source = text as NSString
        var out = ""
        var last = 0
        for match in pattern.matches(in: text, range: NSRange(location: 0, length: source.length)) {
            out += source.substring(with: NSRange(location: last, length: match.range.location - last))
            let found = source.substring(with: match.range)
            out += transform(found) ?? found
            last = match.range.location + match.range.length
        }
        out += source.substring(from: last)
        return out
    }
}
