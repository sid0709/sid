import AVFoundation
import CoreImage
import SwiftUI
import UIKit

/// What a scanned code says, and what is worth a warning before it is opened.
struct ScannedCode: Equatable {
    let text: String

    /// What a link in the code would look like to a person who has to decide whether to open it.
    enum Warning: Equatable {
        /// The link is not encrypted (`http`).
        case plain
        /// The name of the site is written in letters that can imitate others (`xn--`).
        case lookalike
        /// The address is a number and not a name.
        case numeric
        /// The address has a user name in front of the site's name, a trick that hides where the link goes.
        case userInfo
    }

    private var trimmed: String { text.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// The page the code points to: a web address, nothing else (a Wi-Fi code, a contact or a phone number is only text).
    var url: URL? {
        guard let url = URL(string: trimmed), let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https",
              let host = url.host, !host.isEmpty else { return nil }
        return url
    }

    var host: String? { url?.host }

    var warnings: [Warning] {
        guard let url, let host = url.host?.lowercased() else { return [] }
        var found: [Warning] = []
        if url.scheme?.lowercased() == "http" { found.append(.plain) }
        if host.contains("xn--") { found.append(.lookalike) }
        if host.allSatisfy({ $0.isNumber || $0 == "." || $0 == ":" }) || host.hasPrefix("[") { found.append(.numeric) }
        if url.user != nil { found.append(.userInfo) }
        return found
    }

    /// The first QR code in a picture, if there is one.
    static func code(in image: UIImage) -> ScannedCode? {
        guard let picture = CIImage(image: image) else { return nil }
        let detector = CIDetector(ofType: CIDetectorTypeQRCode, context: nil, options: [CIDetectorAccuracy: CIDetectorAccuracyHigh])
        let text = (detector?.features(in: picture) as? [CIQRCodeFeature])?.compactMap(\.messageString).first
        return text.map(ScannedCode.init(text:))
    }
}

/// The camera and what it has found. It looks for QR codes and the common bar codes, and stops looking when it has one: the
/// code stays up (with the frame that closes on it) until the person scans again.
@MainActor
final class CodeScanModel: ObservableObject {
    enum Access { case asking, allowed, denied, unavailable }

    @Published private(set) var access = Access.asking
    @Published private(set) var found: ScannedCode?
    /// Where the code is, in the space of the preview (which fills the screen).
    @Published private(set) var frame: CGRect?
    @Published private(set) var torchOn = false
    @Published private(set) var hasTorch = false

    let session = AVCaptureSession()
    /// Set by the camera view that shows the picture; used to turn a code's place into the screen's.
    var previewLayer: AVCaptureVideoPreviewLayer?

    private let queue = DispatchQueue(label: "org.sid.browser.scanner")
    private var device: AVCaptureDevice?
    private var configured = false
    private lazy var receiver = Receiver { [weak self] objects in self?.received(objects) }

    private static let kinds: [AVMetadataObject.ObjectType] = [
        .qr, .ean13, .ean8, .upce, .code128, .code39, .code93, .pdf417, .aztec, .dataMatrix, .itf14, .interleaved2of5,
    ]

    func start() {
        Task { await begin() }
    }

    func stop() {
        setTorch(false)
        let session = session
        queue.async { if session.isRunning { session.stopRunning() } }
    }

    /// Looks for the next code.
    func scanAgain() {
        found = nil
        frame = nil
    }

    /// A code found in a picture from the photo library stands in for one the camera found.
    func accept(_ code: ScannedCode) {
        frame = nil
        found = code
        sidHaptic(.rigid)
    }

    func toggleTorch() {
        setTorch(!torchOn)
    }

    // MARK: The camera

    private func begin() async {
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized:
            break
        case .notDetermined:
            guard await AVCaptureDevice.requestAccess(for: .video) else {
                access = .denied
                return
            }
        default:
            access = .denied
            return
        }
        guard configure() else {
            access = .unavailable
            return
        }
        access = .allowed
        let session = session
        queue.async { if !session.isRunning { session.startRunning() } }
    }

    private func configure() -> Bool {
        if configured { return true }
        guard let camera = AVCaptureDevice.default(for: .video), let input = try? AVCaptureDeviceInput(device: camera) else {
            return false
        }
        session.beginConfiguration()
        defer { session.commitConfiguration() }
        guard session.canAddInput(input) else { return false }
        session.addInput(input)
        let output = AVCaptureMetadataOutput()
        guard session.canAddOutput(output) else { return false }
        session.addOutput(output)
        output.setMetadataObjectsDelegate(receiver, queue: .main)
        // The kinds can only be named once the output is in the session.
        output.metadataObjectTypes = output.availableMetadataObjectTypes.filter { Self.kinds.contains($0) }
        device = camera
        hasTorch = camera.hasTorch
        configured = true
        return true
    }

    private func setTorch(_ on: Bool) {
        guard let device, device.hasTorch else { return }
        do {
            try device.lockForConfiguration()
            device.torchMode = on ? .on : .off
            device.unlockForConfiguration()
            torchOn = on
        } catch {
            torchOn = false
        }
    }

    private func received(_ objects: [AVMetadataObject]) {
        guard found == nil else { return }
        for object in objects {
            guard let code = object as? AVMetadataMachineReadableCodeObject, let text = code.stringValue, !text.isEmpty else { continue }
            frame = previewLayer?.transformedMetadataObject(for: code)?.bounds
            found = ScannedCode(text: text)
            sidHaptic(.rigid)
            return
        }
    }

    /// The system calls the delegate on the main queue (it was asked to); this class stands between it and the main actor.
    private final class Receiver: NSObject, AVCaptureMetadataOutputObjectsDelegate {
        private let handler: @MainActor ([AVMetadataObject]) -> Void

        init(handler: @escaping @MainActor ([AVMetadataObject]) -> Void) {
            self.handler = handler
        }

        func metadataOutput(
            _ output: AVCaptureMetadataOutput, didOutput metadataObjects: [AVMetadataObject], from connection: AVCaptureConnection
        ) {
            MainActor.assumeIsolated { handler(metadataObjects) }
        }
    }
}

/// The camera's picture, edge to edge.
struct ScannerCameraView: UIViewRepresentable {
    let model: CodeScanModel

    func makeUIView(context: Context) -> ScannerPreview {
        let view = ScannerPreview()
        view.previewLayer.session = model.session
        view.previewLayer.videoGravity = .resizeAspectFill
        model.previewLayer = view.previewLayer
        return view
    }

    func updateUIView(_ view: ScannerPreview, context: Context) {}
}

final class ScannerPreview: UIView {
    override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }

    var previewLayer: AVCaptureVideoPreviewLayer {
        // The layer class is the line above.
        layer as! AVCaptureVideoPreviewLayer
    }
}
