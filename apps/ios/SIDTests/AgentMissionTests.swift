import UIKit
import XCTest
@testable import SID

/// One mission on the agent, from the request to the answer, inside the app (docs/agent-core.md H4.6): the harness in
/// the Rust library, the bridge, and the agent's page (`AgentPage`) on a real WKWebView, which runs the harness's page
/// script. The model server and the page are on this device (`LocalModelServer`), so nothing leaves it.
@MainActor
final class AgentMissionTests: XCTestCase {
    private var folder: URL!

    override func setUpWithError() throws {
        folder = FileManager.default.temporaryDirectory.appendingPathComponent("sid-agent-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    override func tearDownWithError() throws {
        try? FileManager.default.removeItem(at: folder)
    }

    func testAMissionReadsThePageInTheWebViewAndAnswersFromItWithItsSource() throws {
        let server = try LocalModelServer()
        let store = BrowserStore()
        // The tab's page in a window of its own, as on screen, so WebKit lays it out, draws it and takes its picture.
        store.openInActive(server.pageAddress)
        let tab = try XCTUnwrap(store.state.active?.id)
        let web = try XCTUnwrap(store.pages[tab]).webView
        let window = Self.window()
        window.rootViewController?.view.addSubview(web)
        web.frame = window.bounds
        defer {
            web.removeFromSuperview()
            window.isHidden = true
        }
        let page = AgentPage(store: store)
        page.work(in: tab)
        let agent = MobileAgent(
            folder: folder.path,
            settings: MobileAgentSettings(
                provider: .openAi, key: "", server: server.address, drivingModel: "local-model", decisionModel: "",
                language: ""),
            page: page,
            app: NoPageInView())
        let id = agent.open()
        _ = try agent.send(id: id, intent: .type(text: "When is the library open?"))

        // The run asks the page on the main thread, so the main run loop turns while the test waits.
        let deadline = Date().addingTimeInterval(120)
        var mission = try agent.mission(id: id)
        while (mission.ended == nil || agent.running(id: id)) && Date() < deadline {
            RunLoop.main.run(until: Date().addingTimeInterval(0.05))
            mission = try agent.mission(id: id)
        }
        let calls = server.calls
        let ended = try XCTUnwrap(mission.ended, "the run did not end: \(mission.lines)\n\(calls)")
        XCTAssertEqual(ended.how, .done, "\(ended.text)\n\(mission.lines)\n\(calls)")
        XCTAssertTrue(ended.text.contains("9 to 5"), ended.text)
        let sources = mission.lines.flatMap { line -> [MobileSource] in
            if case .sources(let sources) = line { return sources }
            return []
        }
        XCTAssertTrue(sources.contains { $0.url == server.pageAddress }, "the answer names its page: \(mission.lines)")
        // The router, the reading of the request and the step on the page all went to the server, with no key.
        for kind in ["decide", "sheet", "step"] {
            XCTAssertTrue(calls.contains { $0.kind == kind }, "no \(kind) call: \(calls)")
        }
        XCTAssertTrue(calls.allSatisfy { $0.bearer == "Bearer local" }, "\(calls)")
        // What the model was shown of the page came from the page script in WebKit.
        XCTAssertTrue(calls.contains { $0.kind == "step" && $0.sawLine }, "no step was shown the page's line: \(calls)")
    }

    /// A window over the app's scene, the size of a phone's screen.
    private static func window() -> UIWindow {
        let scene = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first
        let window = scene.map { UIWindow(windowScene: $0) } ?? UIWindow()
        window.frame = CGRect(x: 0, y: 0, width: 390, height: 844)
        window.rootViewController = UIViewController()
        window.isHidden = false
        return window
    }
}

/// An app with no page of the person's in view: the mission starts on the page its request names.
private final class NoPageInView: MobileAgentApp {
    func pageInView() -> MobilePageInView? { nil }
    func preview(mission: String, picture: Data) {}
}
