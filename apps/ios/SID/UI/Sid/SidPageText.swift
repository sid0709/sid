import UIKit
import WebKit

/// A piece of text on the page: a heading, a paragraph, a list item. `rect` is where it stands in the web view, in points.
struct SidBlock: Equatable, Sendable {
    let text: String
    let rect: CGRect
}

extension PageController {
    /// The readable blocks of the page in front, with where they are on the screen (the design reads them from its own
    /// DOM; here the page's own script does). A block that holds other blocks is left out, so no text is counted twice.
    func sidBlocks() async -> [SidBlock] {
        let script = """
        (() => {
          const sel = 'h1,h2,h3,h4,p,li,blockquote,figcaption,dd,pre,td';
          const out = [];
          for (const e of document.querySelectorAll(sel)) {
            if (e.querySelector(sel)) continue;
            const cs = getComputedStyle(e);
            if (cs.display === 'none' || cs.visibility === 'hidden') continue;
            const t = (e.innerText || '').replace(/\\s+/g, ' ').trim();
            if (t.length < 2) continue;
            const r = e.getBoundingClientRect();
            if (r.width < 8 || r.height < 8) continue;
            out.push({t: t.slice(0, 1200), x: r.left, y: r.top, w: r.width, h: r.height});
            if (out.length >= 600) break;
          }
          return JSON.stringify({vw: innerWidth, b: out});
        })()
        """
        guard let json = try? await webView.evaluateJavaScript(script) as? String,
              let data = json.data(using: .utf8),
              let root = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let items = root["b"] as? [[String: Any]] else { return [] }
        let viewWidth = (root["vw"] as? Double) ?? Double(webView.bounds.width)
        let scale = viewWidth > 0 ? webView.bounds.width / CGFloat(viewWidth) : 1
        return items.compactMap { item in
            guard let text = item["t"] as? String, let x = item["x"] as? Double, let y = item["y"] as? Double,
                  let w = item["w"] as? Double, let h = item["h"] as? Double else { return nil }
            return SidBlock(text: text, rect: CGRect(x: x * scale, y: y * scale, width: w * scale, height: h * scale))
        }
    }

    /// Where the web view is on the screen, to take points of the screen into the page.
    var frameOnScreen: CGRect { webView.convert(webView.bounds, to: nil) }

    /// The page's title for the answers' first line.
    var sidTitle: String { webView.title ?? "" }
}
