import CoreGraphics
import Foundation

/// Finds the link or the image under a touch: a script run in the page, and the reading of its answer.
enum LinkHitTest {
    /// `x` and `y` are in the page's own pixels (the view's points divided by the zoom).
    static func script(x: CGFloat, y: CGFloat) -> String {
        """
        (function(x, y) {
          var element = document.elementFromPoint(x, y);
          if (!element) { return null; }
          var anchor = element.closest ? element.closest('a[href]') : null;
          var image = element.tagName === 'IMG' ? element : (element.closest ? element.closest('img') : null);
          if (!image && element.tagName === 'PICTURE') { image = element.querySelector('img'); }
          var link = anchor ? (typeof anchor.href === 'string' ? anchor.href : anchor.getAttribute('href')) : null;
          var source = image ? (image.currentSrc || image.src) : null;
          if (!link && !source) { return null; }
          var text = anchor ? (anchor.innerText || anchor.title || '') : (image ? (image.alt || '') : '');
          return JSON.stringify({link: link, image: source, text: String(text).trim().slice(0, 120)});
        })(\(Int(x)), \(Int(y)))
        """
    }

    /// Only web addresses become targets: a page cannot hand the app a `javascript:` or `file:` link this way.
    static func target(_ json: String, isPrivate: Bool) -> LinkTarget? {
        guard let data = json.data(using: .utf8),
              let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return nil }
        let link = (object["link"] as? String).flatMap { isWebPage(address: $0) ? $0 : nil }
        let image = (object["image"] as? String).flatMap { isWebPage(address: $0) ? $0 : nil }
        guard link != nil || image != nil else { return nil }
        return LinkTarget(link: link, image: image, text: object["text"] as? String ?? "", isPrivate: isPrivate)
    }
}
