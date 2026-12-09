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
        // Every visible piece of text, grouped by the block that holds it (a link or a span belongs to its paragraph), with
        // the box the text covers. Pages built of divs and spans read as well as pages built of paragraphs.
        let script = """
        (() => {
          const groups = new Map();
          const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
          while (walker.nextNode()) {
            const node = walker.currentNode;
            const text = node.nodeValue.replace(/\\s+/g, ' ').trim();
            if (text.length < 2) continue;
            const parent = node.parentElement;
            if (!parent || parent.closest('script,style,noscript,template,svg')) continue;
            const style = getComputedStyle(parent);
            if (style.display === 'none' || style.visibility === 'hidden') continue;
            const range = document.createRange();
            range.selectNodeContents(node);
            const r = range.getBoundingClientRect();
            if (r.width < 2 || r.height < 2) continue;
            let block = parent;
            while (block && block !== document.body && getComputedStyle(block).display.startsWith('inline')) block = block.parentElement;
            if (!block) block = document.body;
            let g = groups.get(block);
            if (!g) { g = {t: [], l: r.left, y: r.top, r: r.right, b: r.bottom}; groups.set(block, g); }
            g.t.push(text);
            g.l = Math.min(g.l, r.left); g.y = Math.min(g.y, r.top); g.r = Math.max(g.r, r.right); g.b = Math.max(g.b, r.bottom);
          }
          const out = [];
          for (const g of groups.values()) {
            out.push({t: g.t.join(' ').slice(0, 1200), x: g.l, y: g.y, w: g.r - g.l, h: g.b - g.y});
            if (out.length >= 800) break;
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
