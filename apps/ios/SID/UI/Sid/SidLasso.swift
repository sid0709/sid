import SwiftUI
import UIKit

/// The lasso (`.lasso`): the screen dims, a finger draws a ring round what to ask about, and a frame with a few buttons
/// closes round the page text inside it. A tap on a paragraph picks that paragraph. It sits over the whole browser.
struct SidLassoLayer: View {
    @Environment(\.sid) private var sid
    @EnvironmentObject private var model: SidModel

    private enum Phase { case drawing, framed }

    @State private var points: [CGPoint] = []
    @State private var phase = Phase.drawing
    @State private var box = CGRect.zero
    @State private var selection: SidSelection?
    @State private var message = t("sid_lasso_hint")
    @State private var framed = false

    private let wash = Color(red: 6 / 255, green: 12 / 255, blue: 28 / 255)

    var body: some View {
        GeometryReader { screen in
            ZStack(alignment: .topLeading) {
                wash.opacity(phase == .drawing ? 0.34 : 0)
                    .animation(.cssEase(0.25), value: phase == .drawing)
                    .ignoresSafeArea()
                    .contentShape(Rectangle())
                    .gesture(drawing(in: screen.size), including: phase == .drawing ? .all : .subviews)
                Canvas { context, _ in stroke(context) }
                    .allowsHitTesting(false)
                if phase == .framed { frame(in: screen.size) }
                hint(top: screen.safeAreaInsets.top)
            }
            .frame(width: screen.size.width, height: screen.size.height, alignment: .topLeading)
        }
        .ignoresSafeArea()
        .accessibilityAddTraits(.isModal)
    }

    // MARK: drawing

    private func drawing(in size: CGSize) -> some Gesture {
        DragGesture(minimumDistance: 0, coordinateSpace: .global)
            .onChanged { value in
                if points.isEmpty { points = [value.location]; return }
                if let last = points.last, hypot(value.location.x - last.x, value.location.y - last.y) >= 2 { points.append(value.location) }
            }
            .onEnded { _ in finish(in: size) }
    }

    private func stroke(_ context: GraphicsContext) {
        guard points.count > 1 else { return }
        var path = Path()
        path.move(to: points[0])
        for point in points.dropFirst() { path.addLine(to: point) }
        let gradient = Gradient(colors: [Color(hex: 0x5584FB), Color(hex: 0x53D2F0), Color(hex: 0x8FADFF)])
        var glow = context
        glow.addFilter(.shadow(color: Color(red: 83 / 255, green: 210 / 255, blue: 240 / 255).opacity(0.85), radius: 8))
        glow.stroke(
            path, with: .linearGradient(gradient, startPoint: .zero, endPoint: CGPoint(x: 400, y: 800)),
            style: StrokeStyle(lineWidth: 5, lineCap: .round, lineJoin: .round))
    }

    /// `aiLassoFinish`: a short stroke is a tap that picks the smallest block under it; a long one is the ring's own box.
    private func finish(in size: CGSize) {
        guard let page = model.store?.activePage else { cancel(); return }
        let screenFrame = page.frameOnScreen
        var length: CGFloat = 0
        for i in 1 ..< max(points.count, 1) { length += hypot(points[i].x - points[i - 1].x, points[i].y - points[i - 1].y) }
        let ring = points
        Task { @MainActor in
            let blocks = await page.sidBlocks()
            let onScreen = blocks.map { ($0, $0.rect.offsetBy(dx: screenFrame.minX, dy: screenFrame.minY)) }
            var area: CGRect
            if length < 40, let tap = ring.first {
                guard let hit = onScreen.filter({ $0.1.contains(tap) }).min(by: { $0.1.width * $0.1.height < $1.1.width * $1.1.height }) else {
                    points = []
                    message = t("sid_lasso_bigger")
                    return
                }
                area = hit.1.insetBy(dx: -6, dy: -6)
            } else {
                let xs = ring.map(\.x), ys = ring.map(\.y)
                area = CGRect(x: xs.min() ?? 0, y: ys.min() ?? 0, width: (xs.max() ?? 0) - (xs.min() ?? 0), height: (ys.max() ?? 0) - (ys.min() ?? 0))
                    .insetBy(dx: -8, dy: -8)
            }
            // Clamped to the screen with a floor of 56 pt, as the design does.
            let left = min(max(area.minX, 6), size.width - 60), top = min(max(area.minY, 6), size.height - 60)
            let right = min(max(area.maxX, left + 56), size.width - 6), bottom = min(max(area.maxY, top + 56), size.height - 6)
            box = CGRect(x: left, y: top, width: right - left, height: bottom - top)
            let inside = onScreen.filter { block, rect in
                let overlap = rect.intersection(box)
                return !overlap.isNull && overlap.width * overlap.height >= 0.35 * rect.width * rect.height && !block.text.isEmpty
            }.map(\.0)
            let thumb = await crop(page: page, screen: screenFrame)
            selection = SidSelection(blocks: inside, thumb: thumb)
            message = inside.isEmpty ? t("sid_lasso_empty") : t("sid_lasso_picked")
            points = []
            phase = .framed
            framed = false
            withAnimation(.agSpring(0.42)) { framed = true }
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        }
    }

    /// A small picture of what is inside the frame, for the question that goes with it.
    private func crop(page: PageController, screen: CGRect) async -> UIImage? {
        guard let image = await page.snapshot() else { return nil }
        let scale = image.size.width > 0 ? image.scale * image.size.width / page.webView.bounds.width : 1
        let area = box.offsetBy(dx: -screen.minX, dy: -screen.minY)
        let rect = CGRect(x: area.minX * scale, y: area.minY * scale, width: area.width * scale, height: area.height * scale)
            .intersection(CGRect(origin: .zero, size: CGSize(width: image.size.width * image.scale, height: image.size.height * image.scale)))
        guard !rect.isNull, let cg = image.cgImage?.cropping(to: rect) else { return nil }
        return UIImage(cgImage: cg, scale: 1, orientation: .up)
    }

    // MARK: pieces

    private func hint(top: CGFloat) -> some View {
        HStack(spacing: 10) {
            Text(verbatim: message).font(agFont(14, 650)).foregroundStyle(sid.paper).lineLimit(1)
            Button(action: cancel) {
                Text(verbatim: t("common_cancel"))
                    .font(agFont(13, 700))
                    .foregroundStyle(sid.paper)
                    .padding(.horizontal, 12)
                    .frame(height: 34)
                    .background(Capsule().fill(sid.paper.opacity(0.18)))
            }
            .buttonStyle(.plain)
        }
        .padding(.leading, 16)
        .padding(.trailing, 6)
        .frame(height: 44)
        .background(Capsule().fill(sid.ink))
        .shadow(color: .black.opacity(0.3), radius: 12, y: 8)
        .opacity(points.count > 1 ? 0 : 1)
        .animation(.cssEase(0.2), value: points.count > 1)
        .frame(maxWidth: .infinity)
        .padding(.top, top + 14)
    }

    private func frame(in size: CGSize) -> some View {
        ZStack(alignment: .topLeading) {
            // The dim outside the frame: a hole the shape of the frame.
            Path { path in
                path.addRect(CGRect(origin: .zero, size: size))
                path.addRoundedRect(in: box, cornerSize: CGSize(width: 16, height: 16))
            }
            .fill(wash.opacity(0.52), style: FillStyle(eoFill: true))
            .allowsHitTesting(false)
            RoundedRectangle(cornerRadius: 18, style: .continuous)
                .strokeBorder(.white, lineWidth: 2.5)
                .background(
                    RoundedRectangle(cornerRadius: 18, style: .continuous)
                        .strokeBorder(Color(red: 85 / 255, green: 132 / 255, blue: 251 / 255).opacity(0.9), lineWidth: 4.5)
                        .shadow(color: Color(red: 83 / 255, green: 210 / 255, blue: 240 / 255).opacity(0.7), radius: 11)
                )
                .frame(width: box.width + 4, height: box.height + 4)
                .scaleEffect(framed ? 1 : 1.12)
                .opacity(framed ? 1 : 0)
                .offset(x: box.minX - 2, y: box.minY - 2)
                .allowsHitTesting(false)
            actions(in: size)
        }
    }

    private func actions(in size: CGSize) -> some View {
        let below = box.maxY + 70 < size.height - 40
        let hasText = !(selection?.blocks.isEmpty ?? true)
        return HStack(spacing: 8) {
            if hasText {
                action(t("sid_lasso_explain"), mark: true) { run(explain: true) }
                action(t("sid_chip_summary")) { run(summary: true) }
                action(t("sid_lasso_ask"), mark: true) { ask() }
            }
            action(t("sid_lasso_redo"), ghost: true) { redo() }
        }
        .frame(width: size.width - 24)
        .offset(x: 12, y: below ? box.maxY + 12 : max(70, box.minY - 58))
    }

    private func action(_ title: String, mark: Bool = false, ghost: Bool = false, run: @escaping () -> Void) -> some View {
        Button(action: run) {
            HStack(spacing: 6) {
                if mark { SidMark(width: 12, tint: sid.brand) }
                Text(verbatim: title).font(agFont(14, 700)).foregroundStyle(ghost ? Color.white : sid.ink).lineLimit(1)
            }
            .padding(.horizontal, 16)
            .frame(height: 44)
            .background(
                Capsule().fill(ghost ? AnyShapeStyle(sid.paper.opacity(0.28)) : AnyShapeStyle(sid.paper))
            )
            .shadow(color: .black.opacity(ghost ? 0 : 0.3), radius: 11, y: 8)
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
    }

    // MARK: what the buttons do

    private func cancel() {
        model.lasso = false
    }

    private func redo() {
        phase = .drawing
        points = []
        selection = nil
        message = t("sid_lasso_hint")
    }

    private func run(explain: Bool = false, summary: Bool = false) {
        guard let selection else { return }
        model.lasso = false
        model.show()
        model.ask(explain ? t("sid_explain_q") : t("sid_summary_q"), summary: summary, explain: explain, selection: selection)
    }

    private func ask() {
        model.pending = selection
        model.lasso = false
        model.show(focus: true)
    }
}
