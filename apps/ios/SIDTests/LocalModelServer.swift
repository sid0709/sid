import Foundation
import Network

/// A model server on this device that speaks OpenAI's chat API, as a person's own server (Ollama, LM Studio) does, and
/// that also serves the page the run works on. It answers each call as a model would: the decisions in words (the router
/// takes the browser, every yes/no question is no), the reading of the request into its sheet, and the step on the
/// page, which answers with the page's line. It keeps what it was asked. The rules are those of the bridge's test of
/// the same mission (`crates/mobile-bridge/src/agent/own_server.rs`).
final class LocalModelServer: @unchecked Sendable {
    /// The line of the page the answer stands on.
    static let line = "Open 9 to 5"
    static let answer = "The library is open from 9 to 5."

    /// One call: what it was (`decide`, `sheet`, `step`, `words`), the key it carried, and, for a step, whether the page's
    /// line was in what the model was shown.
    struct Call: CustomStringConvertible {
        let kind: String
        let bearer: String
        let sawLine: Bool
        var description: String { "\(kind) \(bearer)\(sawLine ? " (saw the line)" : "")" }
    }

    private let listener: NWListener
    private let queue = DispatchQueue(label: "sid.tests.model-server")
    private let lock = NSLock()
    private var kept: [Call] = []
    private var port: UInt16 = 0

    init() throws {
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = .hostPort(host: .ipv4(.loopback), port: .any)
        listener = try NWListener(using: parameters)
        let ready = DispatchSemaphore(value: 0)
        listener.stateUpdateHandler = { state in
            switch state {
            case .ready, .failed, .cancelled: ready.signal()
            default: break
            }
        }
        listener.newConnectionHandler = { [weak self] connection in self?.serve(connection) }
        listener.start(queue: queue)
        _ = ready.wait(timeout: .now() + 5)
        port = listener.port?.rawValue ?? 0
        if port == 0 { throw URLError(.cannotConnectToHost) }
    }

    deinit {
        listener.cancel()
    }

    /// Where the calls go: the base of OpenAI's API on this server.
    var address: String { "http://127.0.0.1:\(port)/v1" }
    /// The page the run works on.
    var pageAddress: String { "http://127.0.0.1:\(port)/hours" }

    var calls: [Call] {
        lock.lock()
        defer { lock.unlock() }
        return kept
    }

    // MARK: HTTP

    private func serve(_ connection: NWConnection) {
        connection.start(queue: queue)
        read(connection, Data())
    }

    private func read(_ connection: NWConnection, _ buffer: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 1 << 20) { [weak self] data, _, done, error in
            guard let self else { return }
            var buffer = buffer
            if let data { buffer.append(data) }
            if let request = Request(buffer) {
                self.answer(request, on: connection)
            } else if done || error != nil {
                connection.cancel()
            } else {
                self.read(connection, buffer)
            }
        }
    }

    private func answer(_ request: Request, on connection: NWConnection) {
        switch (request.method, request.path) {
        case ("GET", "/hours"):
            let page = """
            <!doctype html><html><head><meta name="viewport" content="width=device-width"><title>Town library</title></head>
            <body><h1>Town library</h1><p>\(Self.line)</p><p>Closed on public holidays.</p></body></html>
            """
            send(connection, type: "text/html; charset=utf-8", body: Data(page.utf8))
        case ("POST", "/v1/chat/completions"):
            let asked = (try? JSONSerialization.jsonObject(with: request.body)) as? [String: Any] ?? [:]
            let (kind, content, sawLine) = reply(asked)
            lock.lock()
            kept.append(Call(kind: kind, bearer: request.bearer, sawLine: sawLine))
            lock.unlock()
            if asked["stream"] as? Bool == true {
                let chunk = json(["choices": [["index": 0, "delta": ["content": content]]]])
                let last = json([
                    "choices": [["index": 0, "delta": [String: Any](), "finish_reason": "stop"]],
                    "usage": ["prompt_tokens": 1, "completion_tokens": 1],
                ])
                send(connection, type: "text/event-stream", body: Data("data: \(chunk)\n\ndata: \(last)\n\ndata: [DONE]\n\n".utf8))
            } else {
                let answer = json([
                    "model": asked["model"] ?? "",
                    "choices": [["index": 0, "message": ["role": "assistant", "content": content], "finish_reason": "stop"]],
                    "usage": ["prompt_tokens": 1, "completion_tokens": 1],
                ])
                send(connection, type: "application/json", body: Data(answer.utf8))
            }
        default:
            send(connection, type: "text/plain", body: Data("not here".utf8), status: "404 Not Found")
        }
    }

    private func send(_ connection: NWConnection, type: String, body: Data, status: String = "200 OK") {
        let head = "HTTP/1.1 \(status)\r\nContent-Type: \(type)\r\nContent-Length: \(body.count)\r\nConnection: close\r\n\r\n"
        connection.send(content: Data(head.utf8) + body, completion: .contentProcessed { _ in connection.cancel() })
    }

    // MARK: What a model answers

    /// The answer to a call, told apart by what it asks: the decisions in words, the step on the page (its reply's
    /// schema), the reading of the request into its sheet, and words for anything else.
    private func reply(_ request: [String: Any]) -> (String, String, Bool) {
        let messages = request["messages"] as? [[String: Any]] ?? []
        let text = messages.map { message -> String in
            if let text = message["content"] as? String { return text }
            let parts = message["content"] as? [[String: Any]] ?? []
            return parts.compactMap { $0["text"] as? String }.joined(separator: "\n")
        }.joined(separator: "\n")
        let format = request["response_format"] as? [String: Any]
        let schema = (format?["json_schema"] as? [String: Any])?["name"] as? String
        if text.contains("You are a decision model.") {
            return ("decide", decisions(text), false)
        }
        if schema == "step" {
            let done = json([
                "status": "done", "message": "Found it.", "answer": Self.answer,
                "source": [["node": NSNull(), "text": Self.line]], "actions": [Any](),
            ])
            return ("step", done, text.contains(Self.line))
        }
        if text.contains("done_when") && text.contains("start_url") {
            let sheet = json([
                "start_url": pageAddress, "done_when": "the opening hours are read", "approach": [Any](),
                "watch_out": [Any](), "allow": [String: Any](), "relentless": false, "show_screen": false,
                "summary": "Find the library's opening hours",
            ])
            return ("sheet", sheet, false)
        }
        return ("words", "Done.", false)
    }

    /// The router takes the browser (`act`, else the first option of a choice), and every yes/no question is no.
    private func decisions(_ text: String) -> String {
        var answers: [String: Any] = [:]
        var choice: (key: String, options: [String])?
        func settle() {
            guard let open = choice else { return }
            let pick = open.options.contains("act") ? "act" : (open.options.first ?? "")
            answers[open.key] = ["choice": pick, "probabilities": [pick: 1.0]]
            choice = nil
        }
        for line in text.components(separatedBy: "\n") {
            if line.hasPrefix("- ") {
                settle()
                let asked = line.dropFirst(2)
                if let mark = asked.range(of: " (yes/no):") {
                    answers[String(asked[..<mark.lowerBound])] = ["probability": 0.0]
                } else if let mark = asked.range(of: " (choice):") {
                    choice = (String(asked[..<mark.lowerBound]), [])
                }
            } else if choice != nil {
                let trimmed = line.trimmingCharacters(in: .whitespaces)
                if trimmed.hasPrefix("option "), let colon = trimmed.firstIndex(of: ":") {
                    let name = trimmed[trimmed.index(trimmed.startIndex, offsetBy: 7)..<colon]
                    choice?.options.append(name.trimmingCharacters(in: .whitespaces))
                }
            }
        }
        settle()
        return json(["answers": answers])
    }

    private func json(_ value: Any) -> String {
        guard let data = try? JSONSerialization.data(withJSONObject: value) else { return "{}" }
        return String(decoding: data, as: UTF8.self)
    }
}

/// An HTTP request read whole: its line, the key it carried, and its body.
private struct Request {
    let method: String
    let path: String
    let bearer: String
    let body: Data

    /// Nil until the head and the whole body have come.
    init?(_ data: Data) {
        guard let end = data.range(of: Data("\r\n\r\n".utf8)) else { return nil }
        var lines = String(decoding: data[data.startIndex..<end.lowerBound], as: UTF8.self).components(separatedBy: "\r\n")
        let first = lines.removeFirst().split(separator: " ")
        guard first.count >= 2 else { return nil }
        var length = 0
        var bearer = ""
        for line in lines {
            guard let colon = line.firstIndex(of: ":") else { continue }
            let name = line[..<colon].trimmingCharacters(in: .whitespaces).lowercased()
            let value = line[line.index(after: colon)...].trimmingCharacters(in: .whitespaces)
            if name == "content-length" { length = Int(value) ?? 0 }
            if name == "authorization" { bearer = value }
        }
        let body = data[end.upperBound...]
        guard body.count >= length else { return nil }
        method = String(first[0])
        path = String(first[1])
        self.bearer = bearer
        self.body = Data(body.prefix(length))
    }
}
