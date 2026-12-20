// The picture behind the disk image's window, which packaging/macos/dmg.py puts in the image as .background.tiff:
// Sid's cream ground, a title, a dotted arrow from Sid to Applications, and a line about where to open Sid from.
// Finder draws the two icons and their names over it, where layout.json puts them.
//
// Run it from anywhere after changing the design or layout.json, then commit both pictures:
//     swift packaging/macos/dmg/background.swift
// It writes background.png (1x) and background@2x.png (2x) beside itself, in Figtree from
// crates/design-tokens/fonts and in the colours of Sid's light theme (crates/design-tokens/src/themes.rs).
// It draws with CoreGraphics, CoreText and ImageIO alone: no window and no app is opened.

import CoreGraphics
import CoreText
import Foundation
import ImageIO

let here = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
let fonts = here.appendingPathComponent("../../../crates/design-tokens/fonts").standardized

struct Point: Decodable {
    let x: Double
    let y: Double
}

struct Size: Decodable {
    let width: Double
    let height: Double
}

struct Layout: Decodable {
    let window: Size
    let icon_size: Double
    let app: Point
    let applications: Point
}

let layout = try! JSONDecoder().decode(
    Layout.self, from: Data(contentsOf: here.appendingPathComponent("layout.json")))
let width = CGFloat(layout.window.width)
let height = CGFloat(layout.window.height)
let app = CGPoint(x: layout.app.x, y: layout.app.y)
let applications = CGPoint(x: layout.applications.x, y: layout.applications.y)
let space = CGColorSpace(name: CGColorSpace.sRGB)!

/// The light theme's colours.
let ink: UInt32 = 0x15110C
let inkSecondary: UInt32 = 0x445564
let inkTertiary: UInt32 = 0x6A7785

func color(_ rgb: UInt32, _ alpha: CGFloat = 1) -> CGColor {
    CGColor(
        srgbRed: CGFloat((rgb >> 16) & 0xff) / 255, green: CGFloat((rgb >> 8) & 0xff) / 255,
        blue: CGFloat(rgb & 0xff) / 255, alpha: alpha)
}

func gradient(_ colors: [CGColor]) -> CGGradient {
    CGGradient(colorsSpace: space, colors: colors as CFArray, locations: nil)!
}

/// Figtree's face in `file` at `size` points.
func font(_ file: String, _ size: CGFloat) -> CTFont {
    let provider = CGDataProvider(url: fonts.appendingPathComponent(file) as CFURL)!
    return CTFontCreateWithGraphicsFont(CGFont(provider)!, size, nil, nil)
}

/// A line of text, its letters `tracking` points closer (negative) or further apart.
func line(_ text: String, _ font: CTFont, _ color: CGColor, tracking: CGFloat = 0) -> CTLine {
    let attributes: [NSAttributedString.Key: Any] = [
        NSAttributedString.Key(kCTFontAttributeName as String): font,
        NSAttributedString.Key(kCTForegroundColorAttributeName as String): color,
        NSAttributedString.Key(kCTKernAttributeName as String): tracking,
    ]
    return CTLineCreateWithAttributedString(NSAttributedString(string: text, attributes: attributes))
}

/// Draws `line` centred across the window with its baseline at `y`.
func centred(_ line: CTLine, baseline y: CGFloat, in context: CGContext) {
    let advance = CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))
    context.textPosition = CGPoint(x: ((width - advance) / 2).rounded(), y: y)
    CTLineDraw(line, context)
}

/// 0 below `low`, 1 above `high`, smooth between.
func smooth(_ low: CGFloat, _ high: CGFloat, _ value: CGFloat) -> CGFloat {
    let t = min(max((value - low) / (high - low), 0), 1)
    return t * t * (3 - 2 * t)
}

/// The cream ground: a little lighter at the top, a soft light behind the icons, and a faint grid of dots that fades
/// out towards the edges, as the design canvas draws its boards.
func ground(_ context: CGContext) {
    context.drawLinearGradient(
        gradient([color(0xFDFBF8), color(0xF3EEE5)]), start: .zero, end: CGPoint(x: 0, y: height),
        options: [])
    let centre = CGPoint(x: width / 2, y: app.y)
    context.drawRadialGradient(
        gradient([color(0xFFFFFF, 0.9), color(0xFFFFFF, 0)]), startCenter: centre, startRadius: 0,
        endCenter: centre, endRadius: width * 0.52, options: [])
    let step: CGFloat = 18
    for y in stride(from: step / 2, to: height, by: step) {
        for x in stride(from: step / 2, to: width, by: step) {
            let distance = hypot(x - centre.x, (y - centre.y) * 1.4)
            let alpha = 0.085 * (1 - smooth(150, 360, distance))
            guard alpha > 0.004 else { continue }
            context.setFillColor(color(ink, alpha))
            context.fillEllipse(in: CGRect(x: x - 0.9, y: y - 0.9, width: 1.8, height: 1.8))
        }
    }
}

/// A dotted arc from Sid to Applications, ending in a chevron: where to drag.
func arrow(_ context: CGContext) {
    let reach = CGFloat(layout.icon_size) / 2 + 18
    let start = CGPoint(x: app.x + reach, y: app.y)
    let end = CGPoint(x: applications.x - reach, y: applications.y)
    let control = CGPoint(x: (start.x + end.x) / 2, y: app.y - 18)
    let stroke = color(ink, 0.38)
    context.setStrokeColor(stroke)
    context.setLineCap(.round)
    context.setLineJoin(.round)
    context.setLineWidth(3.2)
    context.setLineDash(phase: 0, lengths: [0.01, 8.5])
    context.move(to: start)
    context.addQuadCurve(to: end, control: control)
    context.strokePath()

    let along = CGVector(dx: end.x - control.x, dy: end.y - control.y)
    let length = hypot(along.dx, along.dy)
    let (dx, dy) = (along.dx / length, along.dy / length)
    let arm: CGFloat = 10
    let angle: CGFloat = .pi * 0.22
    context.setLineDash(phase: 0, lengths: [])
    context.setStrokeColor(stroke)
    for side: CGFloat in [-1, 1] {
        let (c, s) = (cos(angle), side * sin(angle))
        let back = CGPoint(
            x: end.x - arm * (dx * c - dy * s), y: end.y - arm * (dx * s + dy * c))
        context.move(to: back)
        context.addLine(to: end)
    }
    context.strokePath()
}

func words(_ context: CGContext) {
    // Drawn from the top left, so the glyphs are flipped back up.
    context.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
    let title = font("Figtree-SemiBold.ttf", 26)
    centred(line("Install Sid", title, color(ink), tracking: -0.4), baseline: 66, in: context)
    centred(
        line("Drag Sid onto the Applications folder.", font("Figtree-Regular.ttf", 15), color(inkSecondary)),
        baseline: 94, in: context)
    centred(
        line(
            "Then open Sid from Applications, not from this window.", font("Figtree-Medium.ttf", 12),
            color(inkTertiary)),
        baseline: height - 30, in: context)
}

/// The picture at `scale` pixels a point.
func draw(scale: CGFloat) -> CGImage {
    let context = CGContext(
        data: nil, width: Int(width * scale), height: Int(height * scale), bitsPerComponent: 8,
        bytesPerRow: 0, space: space, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    context.scaleBy(x: scale, y: scale)
    // From the top left, as layout.json counts.
    context.translateBy(x: 0, y: height)
    context.scaleBy(x: 1, y: -1)
    ground(context)
    arrow(context)
    words(context)
    return context.makeImage()!
}

func save(_ image: CGImage, _ name: String, dpi: Double) {
    let url = here.appendingPathComponent(name) as CFURL
    let destination = CGImageDestinationCreateWithURL(url, "public.png" as CFString, 1, nil)!
    let properties = [kCGImagePropertyDPIWidth: dpi, kCGImagePropertyDPIHeight: dpi] as CFDictionary
    CGImageDestinationAddImage(destination, image, properties)
    guard CGImageDestinationFinalize(destination) else { fatalError("could not write \(name)") }
    print("wrote \(here.appendingPathComponent(name).path)")
}

save(draw(scale: 1), "background.png", dpi: 72)
save(draw(scale: 2), "background@2x.png", dpi: 144)
