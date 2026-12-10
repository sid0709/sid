import WebKit

/// Hiding the banners that ask about cookies. A content rule list (compiled once, kept by WebKit under `identifier`) hides the
/// well-known consent banners with `css-display-none`; a small script then lets a page scroll again when the banner had
/// locked it. Nothing is ever pressed for the person: a hidden banner leaves the site with what it does without an answer.
enum CookieBanners {
    /// Changes whenever the selectors change, so that WebKit compiles the new ones.
    static let identifier = "sid-cookie-banners-1"

    /// The containers of the common consent tools, by their own ids and classes. The list is deliberately narrow: a selector
    /// that could match a page's own content (a bare `.cookie` or `.consent`) is not here.
    static let selectors: [String] = [
        // OneTrust, Cookiebot, Quantcast, TrustArc, Didomi, Usercentrics, Osano, Klaro, CookieYes, Termly, iubenda
        "#onetrust-banner-sdk", "#onetrust-consent-sdk .onetrust-pc-dark-filter",
        "#CybotCookiebotDialog", "#CybotCookiebotDialogBodyUnderlay",
        "#qc-cmp2-container", ".qc-cmp2-container",
        "#truste-consent-track", "#consent_blackbar", ".truste_overlay", ".truste_box_overlay",
        "#didomi-host", ".didomi-popup-container", ".didomi-popup-backdrop",
        "#usercentrics-root", "#uc-banner-modal",
        ".osano-cm-window", ".osano-cm-dialog",
        ".klaro .cookie-notice", ".klaro .cn-body",
        ".cky-consent-container", ".cky-overlay", "#cookie-law-info-bar", "#cookie-law-info-again",
        "#termly-code-snippet-support", "#iubenda-cs-banner", ".iubenda-cs-container",
        // Complianz, CookieScript, HubSpot, Borlabs, Cookie Notice, CookieConsent (Insites), EU Cookie Compliance (Drupal)
        "#cmplz-cookiebanner-container", ".cmplz-cookiebanner", "#cookiescript_injected", "#cookiescript_injected_wrapper",
        "#hs-eu-cookie-confirmation", "#BorlabsCookieBox", "#cookie-notice", ".cc-window.cc-banner", ".cc-window.cc-floating",
        "#sliding-popup.sliding-popup-bottom", "#eu-cookie-law", ".eupopup-container",
        // Sourcepoint, Google's consent dialog, Piwik PRO, Transcend, Axeptio, Cookie Information
        "div[id^=\"sp_message_container_\"]", ".fc-consent-root", ".fc-dialog-overlay", "#ppms_cm_popup_overlay",
        "#transcend-consent-manager", "#axeptio_overlay", "#coiOverlay", "#coiConsentBanner",
        // The most common plain ids
        "#cookie-banner", "#cookieBanner", "#cookie-consent-banner", "#cookieconsent", "#cookie-consent", "#gdpr-cookie-message",
        "#gdpr-cookie-notice", "#gdpr-banner",
    ]

    /// The rules WebKit compiles: one `css-display-none` rule per selector, for every address. `#sid-cookie-canary` is the
    /// element the page script makes to learn whether the rules are on.
    static var rulesJSON: String {
        let all = selectors + ["#sid-cookie-canary"]
        let rules: [[String: Any]] = all.map { selector in
            ["trigger": ["url-filter": ".*"], "action": ["type": "css-display-none", "selector": selector]]
        }
        guard let data = try? JSONSerialization.data(withJSONObject: rules), let text = String(data: data, encoding: .utf8) else {
            return "[]"
        }
        return text
    }

    /// The compiled list (WebKit keeps it between launches, so only the first time costs).
    static func compile() async -> WKContentRuleList? {
        guard let store = WKContentRuleListStore.default() else { return nil }
        if let known = try? await store.contentRuleList(forIdentifier: identifier) { return known }
        let compiled = try? await store.compileContentRuleList(forIdentifier: identifier, encodedContentRuleList: rulesJSON)
        // Lists of earlier versions are dropped.
        for name in (await store.availableIdentifiers()) ?? [] where name.hasPrefix("sid-cookie-banners-") && name != identifier {
            try? await store.removeContentRuleList(forIdentifier: name)
        }
        return compiled
    }

    /// The script that runs with the rules: when they are on and a banner of the list stands in the page, the page's own
    /// lock on scrolling (`overflow: hidden` on `html` or `body`) is lifted for as long as the banner is there.
    static var unlockScript: PageScript {
        let list = selectors.joined(separator: ", ")
        let source = """
        (function () {
          if (window.__sidCookieUnlock) return;
          window.__sidCookieUnlock = true;
          function rulesAreOn() {
            var canary = document.createElement('div');
            canary.id = 'sid-cookie-canary';
            (document.documentElement || document).appendChild(canary);
            var on = getComputedStyle(canary).display === 'none';
            canary.remove();
            return on;
          }
          function unlock() {
            if (!rulesAreOn()) return;
            var style = document.createElement('style');
            style.id = 'sid-cookie-unlock';
            var banners = \(javascriptString(list));
            style.textContent = 'html:has(' + banners + '), html:has(' + banners + ') body { overflow: auto !important; }';
            (document.head || document.documentElement).appendChild(style);
          }
          if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', unlock); else unlock();
        })();
        """
        return PageScript(source: source, injectionTime: .atDocumentEnd, mainFrameOnly: true, channel: nil)
    }
}

/// `text` as a JavaScript string literal (quotes, backslashes and line ends escaped).
func javascriptString(_ text: String) -> String {
    guard let data = try? JSONSerialization.data(withJSONObject: [text]), let json = String(data: data, encoding: .utf8) else {
        return "\"\""
    }
    // `["..."]` without the brackets
    return String(json.dropFirst().dropLast())
}
