import WebKit

/// Passkeys, behind the browser entitlement. With it (`SidCapabilities.passkeys`), WebKit answers a page's passkey and
/// security-key requests (WebAuthn: `navigator.credentials.create` and `get` with `publicKey`) itself, with the system's
/// sheet and the Passwords app, and Sid adds nothing. Without it WebKit refuses them for every site, so a page's "Sign in
/// with a passkey" fails with the site's own words; then this script tells Sid that a page asked, and Sid says why, once a
/// while. The script runs in the page's own world (it has to wrap the page's `navigator.credentials`), and only in builds
/// without the entitlement; the passkey autofill a page asks for on load (`mediation: "conditional"`) is not reported.
enum PasskeyNotice {
    static let channel = "sidPasskey"
    /// The least time between two notices.
    static let pause: TimeInterval = 30

    static var scripts: [PageScript] {
        SidCapabilities.passkeys ? [] : [PageScript(
            source: source, injectionTime: .atDocumentStart, mainFrameOnly: false, channel: channel, world: .page)]
    }

    private static let source = """
    (() => {
      const credentials = navigator.credentials;
      const handlers = window.webkit && window.webkit.messageHandlers;
      if (!credentials || !handlers || !handlers.\(channel) || typeof window.PublicKeyCredential === 'undefined') return;
      const post = handlers.\(channel);
      for (const name of ['create', 'get']) {
        const original = credentials[name];
        if (typeof original !== 'function') continue;
        const wrapped = function (options) {
          if (options && options.publicKey && options.mediation !== 'conditional') {
            try { post.postMessage(name); } catch (_) {}
          }
          return original.apply(this, arguments);
        };
        try { Object.defineProperty(credentials, name, { value: wrapped, configurable: true, writable: true }); } catch (_) {}
      }
    })();
    """

    @MainActor private static var lastNotice = Date.distantPast

    /// A page asked for a passkey in a build that cannot answer: a word on why, at most once in `pause`. True when the
    /// message was this feature's.
    @MainActor
    static func receive(_ message: WKScriptMessage, store: BrowserStore) -> Bool {
        guard message.name == channel else { return false }
        guard !SidCapabilities.passkeys, Date.now.timeIntervalSince(lastNotice) >= pause else { return true }
        lastNotice = .now
        store.toast(t("ios_passkeys_toast"))
        return true
    }

    /// The line Settings shows under Passkeys.
    static var summary: String { t(SidCapabilities.passkeys ? "ios_passkeys_on" : "ios_passkeys_off") }
}
