import Cocoa

/// Menu bar glyph: a rounded key with a letter. Filled means Vietnamese.
/// A dot at the top right flags a problem (for example, EVKey also running).
enum StatusIcon {
    static func image(letter: String, filled: Bool, dot: Bool) -> NSImage {
        let image = NSImage(size: NSSize(width: 22, height: 16), flipped: false) { _ in
            guard let ctx = NSGraphicsContext.current?.cgContext else { return false }
            let box = NSRect(x: 1, y: 1, width: 17, height: 14)
            let key = NSBezierPath(roundedRect: box, xRadius: 3.5, yRadius: 3.5)
            let text = NSAttributedString(string: letter, attributes: [
                .font: NSFont.systemFont(ofSize: 11, weight: .bold),
                .foregroundColor: NSColor.black,
            ])
            let size = text.size()
            let origin = NSPoint(x: box.midX - size.width / 2, y: box.midY - size.height / 2)
            NSColor.black.set()
            if filled {
                key.fill()
                ctx.setBlendMode(.destinationOut)
                text.draw(at: origin)
                ctx.setBlendMode(.normal)
            } else {
                key.lineWidth = 1.2
                key.stroke()
                text.draw(at: origin)
            }
            if dot {
                NSBezierPath(ovalIn: NSRect(x: 17, y: 10, width: 5, height: 5)).fill()
            }
            return true
        }
        image.isTemplate = true
        return image
    }
}
