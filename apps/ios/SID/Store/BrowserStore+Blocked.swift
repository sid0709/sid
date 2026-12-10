import Foundation

/// What the page in front was kept from loading. WebKit blocks with the compiled rules without a word, so the count is
/// made the other way round: the page is asked what it referenced and did not load (its scripts, frames, pictures, styles,
/// media and plug-ins: what is in its document, so a request a script made and dropped is not seen), and the blocking
/// engine, with the same lists as the rules, judges each address. It is the number the site info shows.
extension BrowserStore {
    /// How many requests of `page` the blocker stopped, as far as can be told: 0 where blocking is off for it, nil when it
    /// cannot be told (no lists yet, or the page did not answer).
    func blockedRequests(on page: PageController) async -> Int? {
        let address = page.webView.url?.absoluteString ?? ""
        guard isWebPage(address: address) else { return nil }
        guard shields.blockingFor(address: address) else { return 0 }
        guard await blockingEngineReady() else { return nil }
        guard let found = await page.call(BlockedScript.collect) as? [[String]] else { return nil }
        let shields = shields
        return await Task.detached(priority: .userInitiated) {
            found.filter { $0.count == 2 && shields.shouldBlock(address: $0[0], page: address, kind: $0[1]) }.count
        }.value
    }
}

/// The script that lists what the page referenced and did not load, each address once with the kind of request the
/// lists know it by. What the page did load (it has a resource timing entry, or a picture that has its size) is left out,
/// so that only what was kept from it is counted.
enum BlockedScript {
    static let collect = """
        const loaded = new Set(performance.getEntriesByType('resource').map((entry) => entry.name));
        const seen = new Set();
        const found = [];
        const add = (address, kind) => {
          if (!address || seen.has(address) || found.length >= 1000) return;
          seen.add(address);
          if (!/^https?:/i.test(address) || loaded.has(address)) return;
          found.push([address, kind]);
        };
        document.querySelectorAll('script[src]').forEach((el) => add(el.src, 'script'));
        document.querySelectorAll('img').forEach((el) => {
          if (!(el.complete && el.naturalWidth > 0)) add(el.currentSrc || el.src, 'image');
        });
        document.querySelectorAll('iframe[src], frame[src]').forEach((el) => add(el.src, 'sub_frame'));
        document.querySelectorAll('link[rel~="stylesheet"][href]').forEach((el) => add(el.href, 'stylesheet'));
        document.querySelectorAll('video[src], audio[src], source[src]').forEach((el) => add(el.src, 'media'));
        document.querySelectorAll('embed[src], object[data]').forEach((el) => add(el.src || el.data, 'object'));
        return found;
        """
}
