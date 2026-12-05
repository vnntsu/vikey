import Carbon.HIToolbox
import Cocoa

/// A key plus modifiers that switches Vietnamese / English.
struct Shortcut: Equatable {
    /// Modifiers that take part in a match. Caps Lock, Fn and the keypad flag
    /// do not, so the shortcut works with Caps Lock on.
    static let relevantFlags: CGEventFlags = [.maskControl, .maskAlternate, .maskShift, .maskCommand]
    /// A shortcut must hold one of these. Shift alone would block capitals.
    static let requiredFlags: CGEventFlags = [.maskControl, .maskAlternate, .maskCommand]
    static let controlSpace = Shortcut(keyCode: CGKeyCode(kVK_Space), modifiers: .maskControl)

    let keyCode: CGKeyCode
    let modifiers: CGEventFlags

    init(keyCode: CGKeyCode, modifiers: CGEventFlags) {
        self.keyCode = keyCode
        self.modifiers = modifiers.intersection(Self.relevantFlags)
    }

    /// Nil when the flags hold none of ⌃ ⌥ ⌘.
    init?(event: CGEvent) {
        let modifiers = event.flags.intersection(Self.relevantFlags)
        guard !modifiers.isDisjoint(with: Self.requiredFlags) else { return nil }
        self.init(keyCode: CGKeyCode(event.getIntegerValueField(.keyboardEventKeycode)), modifiers: modifiers)
    }

    func matches(_ event: CGEvent) -> Bool {
        event.getIntegerValueField(.keyboardEventKeycode) == Int64(keyCode)
            && event.flags.intersection(Self.relevantFlags) == modifiers
    }

    /// Menu-style text, for example "⌃Space" or "⌥⌘V".
    var display: String {
        var text = ""
        if modifiers.contains(.maskControl) { text += "⌃" }
        if modifiers.contains(.maskAlternate) { text += "⌥" }
        if modifiers.contains(.maskShift) { text += "⇧" }
        if modifiers.contains(.maskCommand) { text += "⌘" }
        return text + Self.keyName(keyCode)
    }

    private static let namedKeys: [Int: String] = [
        kVK_Space: "Space", kVK_Return: "↩", kVK_ANSI_KeypadEnter: "⌤", kVK_Tab: "⇥",
        kVK_Escape: "⎋", kVK_Delete: "⌫", kVK_ForwardDelete: "⌦",
        kVK_LeftArrow: "←", kVK_RightArrow: "→", kVK_UpArrow: "↑", kVK_DownArrow: "↓",
        kVK_Home: "↖", kVK_End: "↘", kVK_PageUp: "⇞", kVK_PageDown: "⇟",
        kVK_F1: "F1", kVK_F2: "F2", kVK_F3: "F3", kVK_F4: "F4", kVK_F5: "F5", kVK_F6: "F6",
        kVK_F7: "F7", kVK_F8: "F8", kVK_F9: "F9", kVK_F10: "F10", kVK_F11: "F11", kVK_F12: "F12",
        kVK_F13: "F13", kVK_F14: "F14", kVK_F15: "F15", kVK_F16: "F16", kVK_F17: "F17",
        kVK_F18: "F18", kVK_F19: "F19", kVK_F20: "F20",
    ]

    /// The key's character in the current keyboard layout, so "Z" shows as
    /// "Y" on a German layout.
    private static func keyName(_ keyCode: CGKeyCode) -> String {
        if let name = namedKeys[Int(keyCode)] { return name }
        guard let source = TISCopyCurrentKeyboardLayoutInputSource()?.takeRetainedValue(),
              let raw = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData)
        else { return "Key \(keyCode)" }
        let data = Unmanaged<CFData>.fromOpaque(raw).takeUnretainedValue() as Data
        var deadKeys: UInt32 = 0
        var length = 0
        var units = [UniChar](repeating: 0, count: 4)
        let status = data.withUnsafeBytes { bytes in
            UCKeyTranslate(
                bytes.bindMemory(to: UCKeyboardLayout.self).baseAddress, keyCode, UInt16(kUCKeyActionDisplay),
                0, UInt32(LMGetKbdType()), OptionBits(kUCKeyTranslateNoDeadKeysBit),
                &deadKeys, units.count, &length, &units
            )
        }
        guard status == noErr, length > 0 else { return "Key \(keyCode)" }
        return String(utf16CodeUnits: units, count: length).uppercased()
    }
}
