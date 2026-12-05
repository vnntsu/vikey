// Draws the ViKey app icon: a red rounded square with a yellow star above a
// white "Vi". Writes an .iconset directory for `iconutil`.
// usage: make-icon <out.iconset>
import AppKit

let outDir = URL(fileURLWithPath: CommandLine.arguments[1])
try FileManager.default.createDirectory(at: outDir, withIntermediateDirectories: true)

func color(_ hex: UInt32) -> NSColor {
    NSColor(srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
}

func star(center: NSPoint, outer: CGFloat) -> NSBezierPath {
    let inner = outer * 0.382
    let path = NSBezierPath()
    for i in 0 ..< 10 {
        let radius = i.isMultiple(of: 2) ? outer : inner
        let angle = CGFloat.pi / 2 + CGFloat(i) * .pi / 5
        let point = NSPoint(x: center.x + radius * cos(angle), y: center.y + radius * sin(angle))
        i == 0 ? path.move(to: point) : path.line(to: point)
    }
    path.close()
    return path
}

/// Draws on a 1024-point canvas, y up.
func drawIcon() {
    // Apple's macOS icon grid: 824-point body, centered, with a soft shadow.
    let body = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 185, yRadius: 185)
    NSGraphicsContext.saveGraphicsState()
    let shadow = NSShadow()
    shadow.shadowOffset = NSSize(width: 0, height: -12)
    shadow.shadowBlurRadius = 24
    shadow.shadowColor = NSColor.black.withAlphaComponent(0.3)
    shadow.set()
    color(0xDA251D).setFill()
    body.fill()
    NSGraphicsContext.restoreGraphicsState()
    NSGradient(starting: color(0xF0442F), ending: color(0xB3121A))!.draw(in: body, angle: -90)

    color(0xFFCD00).setFill()
    star(center: NSPoint(x: 512, y: 648), outer: 168).fill()

    let base = NSFont.systemFont(ofSize: 330, weight: .heavy)
    let font = base.fontDescriptor.withDesign(.rounded).flatMap { NSFont(descriptor: $0, size: 330) } ?? base
    let text = NSAttributedString(string: "Vi", attributes: [.font: font, .foregroundColor: NSColor.white])
    let size = text.size()
    text.draw(at: NSPoint(x: 512 - size.width / 2, y: 150))
}

func png(pixels: Int) -> Data {
    let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8, samplesPerPixel: 4,
        hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0
    )!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let scale = CGFloat(pixels) / 1024
    NSGraphicsContext.current!.cgContext.scaleBy(x: scale, y: scale)
    drawIcon()
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

for points in [16, 32, 128, 256, 512] {
    try png(pixels: points).write(to: outDir.appendingPathComponent("icon_\(points)x\(points).png"))
    try png(pixels: points * 2).write(to: outDir.appendingPathComponent("icon_\(points)x\(points)@2x.png"))
}
