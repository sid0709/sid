import Foundation
import UniformTypeIdentifiers
import WebKit

/// Files that a page makes itself and offers by a link with a name (`<a download href="blob:...">`, or a `data:` link): WebKit
/// cannot fetch them, so the page's own script (`BlobScript`) reads the file in the page and sends it here in pieces. The
/// pieces are written to the downloads folder as they come, and the file is in the Downloads list like any other.
@MainActor
final class BlobReceiver {
    static let channel = "sidBlob"

    private struct Incoming {
        let record: String
        let file: URL
        let handle: FileHandle
        let size: Int
        var received = 0
    }

    private unowned let store: BrowserStore
    private var incoming: [String: Incoming] = [:]

    init(store: BrowserStore) {
        self.store = store
    }

    /// One message of the script: `begin` (name, type, size), `chunk` (a piece in base64), `end` or `fail`.
    func receive(_ body: Any, from page: PageController) {
        guard let body = body as? [String: Any], let kind = body["kind"] as? String, let id = body["id"] as? String else { return }
        switch kind {
        case "begin": begin(id, body, page: page)
        case "chunk": chunk(id, body)
        case "end": finish(id, ok: true)
        default: finish(id, ok: false)
        }
    }

    private func begin(_ id: String, _ body: [String: Any], page: PageController) {
        let size = (body["size"] as? NSNumber)?.intValue ?? 0
        let name = fileName(suggested: body["name"] as? String ?? "", type: body["type"] as? String ?? "")
        let address = body["page"] as? String ?? page.webView.url?.absoluteString ?? ""
        guard incoming[id] == nil, let started = store.downloads.beginOwnFile(suggestedName: name, address: address),
              let handle = try? FileHandle(forWritingTo: started.file) else {
            store.toast(t("ios_pt_failed"))
            return
        }
        incoming[id] = Incoming(record: started.id, file: started.file, handle: handle, size: size)
        store.toast(t("browser_download_started", started.file.lastPathComponent))
        store.tools.report(job: PageToolJob(kind: .blob, text: started.file.lastPathComponent, progress: size > 0 ? 0 : nil))
    }

    private func chunk(_ id: String, _ body: [String: Any]) {
        guard var entry = incoming[id], let text = body["data"] as? String, let data = Data(base64Encoded: text) else {
            if incoming[id] != nil { finish(id, ok: false) }
            return
        }
        do {
            try entry.handle.write(contentsOf: data)
        } catch {
            finish(id, ok: false)
            return
        }
        entry.received += data.count
        incoming[id] = entry
        if entry.size > 0 {
            store.tools.report(job: PageToolJob(
                kind: .blob, text: entry.file.lastPathComponent, progress: min(1, Double(entry.received) / Double(entry.size))))
        }
    }

    private func finish(_ id: String, ok: Bool) {
        guard let entry = incoming.removeValue(forKey: id) else { return }
        try? entry.handle.close()
        store.downloads.finishOwnFile(id: entry.record, file: entry.file, ok: ok)
        store.tools.report(job: nil)
        if !ok { store.toast(t("ios_pt_failed")) }
    }

    /// The name the person sees: what the link said, else `download`, with an ending that matches the file's type when it
    /// has none.
    private func fileName(suggested: String, type: String) -> String {
        var name = suggested.components(separatedBy: CharacterSet(charactersIn: "/\\:")).last ?? ""
        name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        if name.isEmpty { name = "download" }
        if (name as NSString).pathExtension.isEmpty, let ext = UTType(mimeType: type)?.preferredFilenameExtension {
            name += ".\(ext)"
        }
        return name
    }
}

/// The page script that hands such files over.
enum BlobScript {
    static var script: PageScript {
        let source = """
        (function () {
          if (window.__sidBlob) return;
          window.__sidBlob = true;
          var PIECE = 192 * 1024;
          var counter = 0;
          function post(message) {
            try { window.webkit.messageHandlers.sidBlob.postMessage(message); } catch (e) {}
          }
          function send(url, name) {
            var id = Date.now() + '-' + (++counter);
            fetch(url).then(function (response) { return response.blob(); }).then(function (blob) {
              post({ kind: 'begin', id: id, name: name, type: blob.type || '', size: blob.size, page: location.href });
              var offset = 0, seq = 0;
              function next() {
                if (offset >= blob.size) { post({ kind: 'end', id: id }); return; }
                var reader = new FileReader();
                reader.onload = function () {
                  var text = String(reader.result);
                  post({ kind: 'chunk', id: id, seq: seq++, data: text.slice(text.indexOf(',') + 1) });
                  offset += PIECE;
                  next();
                };
                reader.onerror = function () { post({ kind: 'fail', id: id }); };
                reader.readAsDataURL(blob.slice(offset, offset + PIECE));
              }
              next();
            }).catch(function () { post({ kind: 'fail', id: id }); });
          }
          document.addEventListener('click', function (event) {
            if (event.defaultPrevented) return;
            var link = event.target && event.target.closest ? event.target.closest('a[download]') : null;
            if (!link) return;
            var href = link.href || '';
            if (href.indexOf('blob:') !== 0 && href.indexOf('data:') !== 0) return;
            event.preventDefault();
            send(href, (link.getAttribute('download') || '').trim());
          }, true);
        })();
        """
        return PageScript(source: source, injectionTime: .atDocumentEnd, mainFrameOnly: true, channel: BlobReceiver.channel)
    }
}
