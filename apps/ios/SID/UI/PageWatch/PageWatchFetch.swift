import Foundation

/// A watched page as a check reads it: one request for the address, as a browser asks for a page but without its scripts,
/// cookies or cache, through Sid's proxy when one is set. What comes back is the page's squeezed text (`WatchText`).
enum WatchFetch {
    /// A page larger than this is not read (a background check has seconds, not minutes).
    static let maxBytes = 8 * 1024 * 1024

    /// The session for one round of checks: nothing stored, no cookies sent or kept.
    @MainActor
    static func session() -> URLSession {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpCookieAcceptPolicy = .never
        configuration.httpShouldSetCookies = false
        configuration.requestCachePolicy = .reloadIgnoringLocalAndRemoteCacheData
        configuration.timeoutIntervalForRequest = 20
        configuration.timeoutIntervalForResource = 25
        configuration.waitsForConnectivity = false
        return URLSession(configuration: ProxyPrefs.shared.routed(configuration))
    }

    /// The squeezed text of the page at `address`, or nil when it could not be read (no network, an error status, too big).
    /// A page that is not text (an image, a PDF) is read as the hash of its bytes.
    static func pageText(address: String, userAgent: String, session: URLSession) async -> String? {
        guard let url = URL(string: address), let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https" else {
            return nil
        }
        var request = URLRequest(url: url)
        if !userAgent.isEmpty { request.setValue(userAgent, forHTTPHeaderField: "User-Agent") }
        request.setValue("text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8", forHTTPHeaderField: "Accept")
        if let language = Locale.preferredLanguages.first { request.setValue(language, forHTTPHeaderField: "Accept-Language") }
        guard let (data, response) = try? await session.data(for: request), let http = response as? HTTPURLResponse,
              (200 ..< 300).contains(http.statusCode), data.count <= maxBytes else { return nil }
        let type = (http.mimeType ?? "").lowercased()
        let markup = type.contains("html") || type.contains("xml")
        guard markup || type.hasPrefix("text/") else { return WatchText.hash(data) }
        let text = decode(data, encodingName: http.textEncodingName)
        return WatchText.squeeze(markup ? WatchText.text(fromHTML: text) : text)
    }

    /// The page's characters: in the encoding the server names, or the page's own `<meta charset>`, else UTF-8.
    static func decode(_ data: Data, encodingName: String?) -> String {
        if let name = encodingName ?? declaredCharset(data) {
            let encoding = CFStringConvertIANACharSetNameToEncoding(name as CFString)
            if encoding != kCFStringEncodingInvalidId,
               let text = String(data: data, encoding: String.Encoding(rawValue: CFStringConvertEncodingToNSStringEncoding(encoding))) {
                return text
            }
        }
        return String(decoding: data, as: UTF8.self)
    }

    private static let charset = try! NSRegularExpression(pattern: "charset\\s*=\\s*[\"']?([A-Za-z0-9_.:-]+)", options: [.caseInsensitive])

    private static func declaredCharset(_ data: Data) -> String? {
        let head = String(decoding: data.prefix(4096), as: UTF8.self)
        guard let match = charset.firstMatch(in: head, range: NSRange(head.startIndex..., in: head)),
              let range = Range(match.range(at: 1), in: head) else { return nil }
        return String(head[range])
    }
}
