import UIKit
import WebKit

/// The page in front as something to keep: a PDF, one tall picture of the whole page, a print job.
extension PageController {
    /// The whole page as a single PDF page as long as the page is (the text stays text, so it can be searched and copied).
    func pdfData() async -> Data? {
        let size = webView.scrollView.contentSize
        let configuration = WKPDFConfiguration()
        if size.width > 1, size.height > 1 {
            configuration.rect = CGRect(origin: .zero, size: size)
        }
        return await withCheckedContinuation { continuation in
            webView.createPDF(configuration: configuration) { result in
                continuation.resume(returning: try? result.get())
            }
        }
    }

    /// The whole page as one picture: its PDF, drawn at the screen's scale, or smaller where the page is so long that the
    /// picture would not fit in memory (12 million pixels at most).
    func fullPageImage() async -> UIImage? {
        guard let data = await pdfData(), let provider = CGDataProvider(data: data as CFData),
              let document = CGPDFDocument(provider), let page = document.page(at: 1) else { return nil }
        let box = page.getBoxRect(.mediaBox)
        guard box.width > 0, box.height > 0 else { return nil }
        let wanted = webView.window?.windowScene?.screen.scale ?? 3
        let limit: CGFloat = 12_000_000
        let scale = min(wanted, (limit / (box.width * box.height)).squareRoot())
        let format = UIGraphicsImageRendererFormat()
        format.scale = max(scale, 0.1)
        format.opaque = true
        let size = CGSize(width: box.width, height: box.height)
        return UIGraphicsImageRenderer(size: size, format: format).image { context in
            UIColor.white.setFill()
            context.fill(CGRect(origin: .zero, size: size))
            let drawing = context.cgContext
            // A PDF page has its origin at the bottom left.
            drawing.translateBy(x: 0, y: size.height)
            drawing.scaleBy(x: 1, y: -1)
            drawing.translateBy(x: -box.minX, y: -box.minY)
            drawing.drawPDFPage(page)
        }
    }

    /// Opens the system's print sheet for the page (it can print, and it can save a PDF to Files).
    func printPage(jobName: String) {
        let controller = UIPrintInteractionController.shared
        let info = UIPrintInfo(dictionary: nil)
        info.outputType = .general
        info.jobName = jobName
        controller.printInfo = info
        controller.printFormatter = webView.viewPrintFormatter()
        controller.present(animated: true, completionHandler: nil)
    }
}

/// The name of a file made from a page: its title (or its host) without what a file name cannot hold.
func pageFileName(title: String, address: String, extension ext: String) -> String {
    let forbidden = CharacterSet(charactersIn: "/\\:*?\"<>|").union(.controlCharacters)
    var base = title.components(separatedBy: forbidden).joined(separator: " ")
        .trimmingCharacters(in: .whitespacesAndNewlines.union(CharacterSet(charactersIn: ".")))
    if base.isEmpty { base = displayHost(address: address) }
    if base.isEmpty { base = "page" }
    return "\(String(base.prefix(80))).\(ext)"
}
