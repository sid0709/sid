import PhotosUI
import SwiftUI

/// The scanner: the camera edge to edge, glass buttons over it, a frame that closes on the code it finds, and a card that
/// says what the code is before anything is opened.
struct CodeScannerScreen: View {
    @EnvironmentObject private var store: BrowserStore
    @Environment(\.sid) private var sid
    @ObservedObject var model: CodeScanModel
    let onClose: () -> Void
    @State private var picked: PhotosPickerItem?
    @State private var photoMessage = false
    @State private var copied = false

    var body: some View {
        ZStack {
            Color.black.ignoresSafeArea()
            camera
            ScanFrame(target: model.frame, found: model.found != nil).ignoresSafeArea()
            VStack(spacing: 0) {
                topBar
                Spacer(minLength: 0)
                bottom
            }
        }
        .onAppear { model.start() }
        .onDisappear { model.stop() }
        .onChange(of: picked) { _, item in
            if let item { Task { await read(item) } }
        }
        .animation(.sidGlass, value: model.found)
        .animation(.sidGlassQuick, value: photoMessage)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, onClose)
    }

    // MARK: The picture

    @ViewBuilder
    private var camera: some View {
        switch model.access {
        case .allowed:
            ScannerCameraView(model: model).ignoresSafeArea().accessibilityHidden(true)
        case .asking:
            SheetSpinner(size: 30, tint: .white)
        case .denied:
            notice(t("ios_in_scan_denied"), settings: true)
        case .unavailable:
            notice(t("ios_in_scan_unavailable"), settings: false)
        }
    }

    private func notice(_ message: String, settings: Bool) -> some View {
        VStack(spacing: 16) {
            SidIcon("qr", size: 40, tint: .white.opacity(0.85))
            SheetText(message, size: 15.5, color: .white.opacity(0.9), lineHeight: 1.5, align: .center)
            if settings {
                Button {
                    if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
                } label: {
                    SheetText(t("ios_in_open_settings"), size: 15.5, color: sid.onAccent, weight: 700, maxLines: 1)
                        .padding(.horizontal, 22)
                        .frame(height: 48)
                        .sidPane(Capsule(), tint: sid.accent, interactive: true, fallback: SidGlassFallback(wash: sid.accent))
                        .contentShape(Capsule())
                }
                .sidGlassTouch()
            }
        }
        .padding(.horizontal, 36)
    }

    // MARK: The buttons

    private var topBar: some View {
        SidGlassGroup(spacing: 14) {
            HStack(spacing: 12) {
                SidGlassIconButton(icon: "x", description: t("common_close"), action: onClose)
                Spacer(minLength: 0)
                if model.hasTorch {
                    SidGlassIconButton(
                        icon: "bolt", description: t("ios_in_scan_torch"), prominent: model.torchOn, action: { model.toggleTorch() })
                }
                PhotosPicker(selection: $picked, matching: .images) {
                    SidIcon("image", size: 22, tint: sid.ink)
                        .frame(width: 44, height: 44)
                        .contentShape(Circle())
                }
                .sidPane(Circle(), interactive: true, fallback: SidGlassFallback(wash: sid.chrome, line: sid.line))
                .accessibilityLabel(t("ios_in_scan_photos"))
            }
        }
        .padding(.horizontal, 16)
        .padding(.top, 8)
    }

    @ViewBuilder
    private var bottom: some View {
        if let code = model.found {
            ScanResultCard(
                code: code, copied: copied,
                onOpen: { open(code) }, onSearch: { search(code) }, onCopy: { copy(code) },
                onShare: { Presenter.share([code.url ?? code.text]) }, onAgain: { model.scanAgain() }
            )
            .transition(.move(edge: .bottom).combined(with: .opacity))
        } else if photoMessage {
            hint(icon: "warn", text: t("ios_in_scan_none_in_photo"))
        } else if model.access == .allowed {
            hint(icon: "qr", text: t("ios_in_scan_hint"))
        }
    }

    private func hint(icon: String, text: String) -> some View {
        SidGlassGroup {
            SidGlassPill(height: 44) {
                SidIcon(icon, size: 20, tint: sid.ink)
                SheetText(text, size: 14, weight: 620, maxLines: 1)
            }
            .sidGlassMaterialize()
        }
        .padding(.bottom, 28)
        .transition(.opacity)
    }

    // MARK: What a code can do

    private func open(_ code: ScannedCode) {
        guard let url = code.url else { return }
        onClose()
        store.openTab(url.absoluteString, inPrivate: store.state.privateMode)
    }

    private func search(_ code: ScannedCode) {
        let address = store.library.addressFor(input: code.text, private: store.state.privateMode)
        onClose()
        store.openTab(address, inPrivate: store.state.privateMode)
    }

    private func copy(_ code: ScannedCode) {
        UIPasteboard.general.string = code.text
        copied = true
        sidHaptic(.light)
        Task {
            try? await Task.sleep(nanoseconds: 1_600_000_000)
            copied = false
        }
    }

    private func read(_ item: PhotosPickerItem) async {
        defer { picked = nil }
        guard let data = try? await item.loadTransferable(type: Data.self), let image = UIImage(data: data),
              let code = ScannedCode.code(in: image)
        else {
            photoMessage = true
            try? await Task.sleep(nanoseconds: 2_400_000_000)
            photoMessage = false
            return
        }
        model.accept(code)
    }
}

// MARK: - the frame

/// Four corners that stand round the middle of the picture while nothing is found, and close on the code when there is one.
private struct ScanFrame: View {
    @Environment(\.sid) private var sid
    let target: CGRect?
    let found: Bool

    var body: some View {
        GeometryReader { box in
            let side = min(box.size.width, box.size.height) * 0.62
            let rest = CGRect(x: (box.size.width - side) / 2, y: (box.size.height - side) / 2 - 30, width: side, height: side)
            let rect = target?.insetBy(dx: -14, dy: -14) ?? rest
            ScanCorners()
                .stroke(found ? sid.ok : Color.white, style: StrokeStyle(lineWidth: 4, lineCap: .round, lineJoin: .round))
                .frame(width: rect.width, height: rect.height)
                .position(x: rect.midX, y: rect.midY)
                .shadow(color: .black.opacity(0.35), radius: 6)
        }
        .allowsHitTesting(false)
        .animation(.sidGlass, value: target)
        .animation(.sidGlassQuick, value: found)
        .accessibilityHidden(true)
    }
}

private struct ScanCorners: Shape {
    func path(in rect: CGRect) -> Path {
        let arm = min(32, rect.width / 3, rect.height / 3)
        let round = min(16, arm)
        var path = Path()
        // Top left, top right, bottom right, bottom left: an arm, a rounded corner, an arm.
        path.move(to: CGPoint(x: rect.minX, y: rect.minY + arm))
        path.addLine(to: CGPoint(x: rect.minX, y: rect.minY + round))
        path.addQuadCurve(to: CGPoint(x: rect.minX + round, y: rect.minY), control: CGPoint(x: rect.minX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.minX + arm, y: rect.minY))

        path.move(to: CGPoint(x: rect.maxX - arm, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX - round, y: rect.minY))
        path.addQuadCurve(to: CGPoint(x: rect.maxX, y: rect.minY + round), control: CGPoint(x: rect.maxX, y: rect.minY))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.minY + arm))

        path.move(to: CGPoint(x: rect.maxX, y: rect.maxY - arm))
        path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY - round))
        path.addQuadCurve(to: CGPoint(x: rect.maxX - round, y: rect.maxY), control: CGPoint(x: rect.maxX, y: rect.maxY))
        path.addLine(to: CGPoint(x: rect.maxX - arm, y: rect.maxY))

        path.move(to: CGPoint(x: rect.minX + arm, y: rect.maxY))
        path.addLine(to: CGPoint(x: rect.minX + round, y: rect.maxY))
        path.addQuadCurve(to: CGPoint(x: rect.minX, y: rect.maxY - round), control: CGPoint(x: rect.minX, y: rect.maxY))
        path.addLine(to: CGPoint(x: rect.minX, y: rect.maxY - arm))
        return path
    }
}

// MARK: - the card

/// What the code is, in a pane of glass: for a link its site and the whole address with whatever is odd about it, for other
/// text the text; and what can be done with it. Nothing is opened until the person presses the button.
private struct ScanResultCard: View {
    @Environment(\.sid) private var sid
    let code: ScannedCode
    let copied: Bool
    let onOpen: () -> Void
    let onSearch: () -> Void
    let onCopy: () -> Void
    let onShare: () -> Void
    let onAgain: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack(spacing: 12) {
                SheetIconTile(code.url == nil ? "qr" : "globe")
                VStack(alignment: .leading, spacing: 2) {
                    SheetText(code.host ?? t("ios_in_scan_text"), size: 17, weight: 700, maxLines: 1)
                    SheetText(t(code.url == nil ? "ios_in_scan_text_hint" : "ios_in_scan_link_hint"), size: 12.5, color: sid.muted, maxLines: 1)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            SheetText(code.text, size: 13, color: sid.ink.opacity(0.85), lineHeight: 1.4, maxLines: 5, mono: true)
                .textSelection(.enabled)
            ForEach(code.warnings, id: \.self) { warning in
                HStack(alignment: .top, spacing: 8) {
                    SidIcon("warn", size: 18, tint: sid.warn)
                    SheetText(message(of: warning), size: 13, color: sid.warn, weight: 600, lineHeight: 1.4)
                }
            }
            HStack(spacing: 10) {
                Button(action: code.url == nil ? onSearch : onOpen) {
                    SheetText(
                        t(code.url == nil ? "ios_in_search" : "ios_in_open"), size: 15.5, color: sid.onAccent, weight: 700,
                        maxLines: 1
                    )
                    .frame(maxWidth: .infinity)
                    .frame(height: 50)
                    .sidPane(Capsule(), tint: sid.accent, interactive: true, fallback: SidGlassFallback(wash: sid.accent))
                    .contentShape(Capsule())
                }
                .sidGlassTouch()
                SidGlassGroup(spacing: 10) {
                    HStack(spacing: 10) {
                        SidGlassIconButton(icon: copied ? "check" : "copy", description: t("ios_in_copy"), size: 50, action: onCopy)
                        SidGlassIconButton(icon: "share", description: t("common_share"), size: 50, action: onShare)
                        SidGlassIconButton(icon: "reload", description: t("ios_in_scan_again"), size: 50, action: onAgain)
                    }
                }
            }
        }
        .padding(EdgeInsets(top: 18, leading: 18, bottom: 16, trailing: 18))
        .frame(maxWidth: 520)
        .sidPane(
            RoundedRectangle(cornerRadius: 34, style: .continuous),
            fallback: SidGlassFallback(wash: sid.chrome, line: sid.line)
        )
        .shadow(color: .black.opacity(0.3), radius: 26, x: 0, y: 12)
        .padding(.horizontal, 12)
        .padding(.bottom, 8)
        .accessibilityElement(children: .contain)
    }

    private func message(of warning: ScannedCode.Warning) -> String {
        switch warning {
        case .plain: return t("ios_in_warn_plain")
        case .lookalike: return t("ios_in_warn_lookalike")
        case .numeric: return t("ios_in_warn_numeric")
        case .userInfo: return t("ios_in_warn_userinfo")
        }
    }
}
