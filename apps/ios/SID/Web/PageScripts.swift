import WebKit

// How the app's own JavaScript gets into pages and talks back. A script is a `PageScript`; the lists of the features that
// have scripts are put together in `ScriptRegistry` and installed by `WebConfiguration.make` on every web view. What a page
// posts to a channel (`window.webkit.messageHandlers.<channel>.postMessage(value)`) arrives at `PageScriptRouter`, and the
// store hands it to the feature that owns the channel (`BrowserStore.receive(_:)`).
//
// The scripts run in the app's own content world (`WKContentWorld.defaultClient`): they see the page's document and can
// listen to its events, but the page's own scripts cannot see their variables or the channels, so a page cannot read a
// password the vault fills or call the app. To run something in a page from Swift in that world use `PageController.call`.

/// One script of the app.
struct PageScript {
    let source: String
    var injectionTime: WKUserScriptInjectionTime = .atDocumentEnd
    var mainFrameOnly = true
    /// The channel the script posts to (`window.webkit.messageHandlers.<channel>`), or nil when it only changes the page.
    var channel: String?
    /// The world it runs in. The app's own world unless a script has to share variables with the page.
    var world: WKContentWorld = .defaultClient
}

/// Every script of the app: what the page tools and the vault bring. Each feature lists its own in its own file.
enum ScriptRegistry {
    static var all: [PageScript] {
        ReadingToolsScripts.all + PageToolsScripts.all + AutofillScripts.all + PasskeyNotice.scripts
    }
}

/// Receives what the page scripts post and passes it on. One router serves every web view of the store; the message names
/// the web view it came from (`message.webView`).
@MainActor
final class PageScriptRouter: NSObject, WKScriptMessageHandler {
    var onMessage: ((WKScriptMessage) -> Void)?

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        onMessage?(message)
    }
}

extension WKUserContentController {
    /// Puts the app's scripts (and their channels, each once) on a web view's content controller.
    @MainActor
    func install(_ scripts: [PageScript], router: PageScriptRouter?) {
        var channels = Set<String>()
        for script in scripts {
            addUserScript(WKUserScript(
                source: script.source, injectionTime: script.injectionTime, forMainFrameOnly: script.mainFrameOnly,
                in: script.world))
            if let channel = script.channel, let router, channels.insert(channel).inserted {
                add(router, contentWorld: script.world, name: channel)
            }
        }
    }
}

extension PageController {
    /// Runs the body of a function in the page's document, in the app's world, and returns what it returns (nil when the page
    /// has none to run it, or it threw). `arguments` become the function's variables, so text never has to be escaped into
    /// the source. Use `return` in `body` to give a value back.
    @discardableResult
    func call(_ body: String, _ arguments: [String: Any] = [:], world: WKContentWorld = .defaultClient) async -> Any? {
        do {
            return try await webView.callAsyncJavaScript(body, arguments: arguments, in: nil, contentWorld: world)
        } catch {
            return nil
        }
    }
}

extension BrowserStore {
    /// A page script posted to a channel: the feature that owns the channel takes it.
    func receive(_ message: WKScriptMessage) {
        guard let page = pages.values.first(where: { $0.webView === message.webView }) else { return }
        if reading.receive(message, from: page) { return }
        if tools.receive(message, from: page) { return }
        if PasskeyNotice.receive(message, store: self) { return }
        _ = vault.receive(message, from: page)
    }
}
