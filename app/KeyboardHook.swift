import Carbon.HIToolbox
import Cocoa

/// Thin Swift owner of the Rust engine.
final class VietEngine {
    private let ptr: OpaquePointer = vk_engine_new()

    deinit { vk_engine_free(ptr) }

    func setMethod(_ method: Int) { vk_engine_set_method(ptr, UInt32(method)) }
    func setModernTone(_ modern: Bool) { vk_engine_set_modern_tone(ptr, modern) }
    func setRestoreEnglish(_ on: Bool) { vk_engine_set_restore_english(ptr, on) }
    func setBrackets(_ on: Bool) { vk_engine_set_brackets(ptr, on) }
    func setFreeMarking(_ on: Bool) { vk_engine_set_free_marking(ptr, on) }
    func reset() { vk_engine_reset(ptr) }

    func setMacros(_ macros: [Macro]) {
        vk_engine_clear_macros(ptr)
        for macro in macros {
            let key = Array(macro.key.utf16)
            let text = Array(macro.text.utf16)
            vk_engine_add_macro(ptr, key, UInt32(key.count), text, UInt32(text.count))
        }
    }

    /// The edit's text points into the engine. Use it before the next call.
    func key(_ unit: UniChar) -> VkEdit? {
        var edit = VkEdit()
        return vk_engine_key(ptr, UInt32(unit), &edit) ? edit : nil
    }

    /// The edit's text points into the engine. Use it before the next call.
    func backspace() -> VkEdit? {
        var edit = VkEdit()
        return vk_engine_backspace(ptr, &edit) ? edit : nil
    }
}

/// Global keyboard hook. Swallows keys that change a Vietnamese word and
/// replays the change as backspaces plus Unicode text, like EVKey/OpenKey.
final class KeyboardHook {
    /// Tags events this hook posts so it never processes them twice.
    private static let marker: Int64 = 0x564B_4559 // "VKEY"
    /// Virtual key code for the synthetic text events. Two rules:
    /// - It must not be a key the user can hold. With `0` (the A key), typing
    ///   "quas" fast keeps A down when `s` arrives, and macOS press-and-hold
    ///   drops the "á" as a repeat of A.
    /// - It must have no meaning of its own. Firefox-based browsers (Firefox,
    ///   Zen) read 0x34 as the PowerBook Enter key: "chans" in an address bar
    ///   searched for "chan".
    /// macOS assigns no key to 0x42, so apps use only the event's text.
    private static let textKeyCode: CGKeyCode = 0x42
    /// Some apps read only the first 20 UTF-16 units of a key event's string.
    private static let chunkLength = 20
    /// Flags of a real arrow key. Apps treat an arrow without them as a
    /// different key.
    private static let selectLeftFlags: CGEventFlags = [.maskShift, .maskNumericPad, .maskSecondaryFn]

    let engine: VietEngine
    /// User mode: Vietnamese (true) or English (false).
    var enabled = true {
        didSet { engine.reset() }
    }
    /// Pass every key through: the front app is excluded or a system input
    /// method is selected.
    var bypass = false {
        didSet { engine.reset() }
    }
    /// Select the old characters with Shift+Left and type over them instead of
    /// deleting them. Browser address bars autocomplete after each Delete,
    /// and the next Delete then removes the suggestion, not a character.
    var selectToReplace = false
    /// Switches V/E in every app, excluded ones too.
    var shortcut = Shortcut.controlSpace
    /// Called after the shortcut flips `enabled`.
    var onToggle: (() -> Void)?
    /// While set, the next key press goes here and never reaches an app. A key
    /// with ⌃, ⌥ or ⌘ gives a shortcut. Escape or a mouse click gives nil.
    /// Other keys beep. The hook clears it before the call.
    var onRecord: ((Shortcut?) -> Void)?

    private var tap: CFMachPort?
    private let source = CGEventSource(stateID: .privateState)

    init(engine: VietEngine) {
        self.engine = engine
    }

    var isRunning: Bool { tap != nil }

    /// Fails when the app has no Accessibility permission.
    func start() -> Bool {
        if tap != nil { return true }
        let types: [CGEventType] = [.keyDown, .leftMouseDown, .rightMouseDown, .otherMouseDown]
        let mask = types.reduce(CGEventMask(0)) { $0 | (1 << $1.rawValue) }
        guard let tap = CGEvent.tapCreate(
            tap: .cgSessionEventTap,
            place: .headInsertEventTap,
            options: .defaultTap,
            eventsOfInterest: mask,
            callback: { proxy, type, event, refcon in
                let hook = Unmanaged<KeyboardHook>.fromOpaque(refcon!).takeUnretainedValue()
                return hook.handle(proxy: proxy, type: type, event: event)
            },
            userInfo: Unmanaged.passUnretained(self).toOpaque()
        ) else { return false }
        self.tap = tap
        let runLoopSource = CFMachPortCreateRunLoopSource(nil, tap, 0)
        CFRunLoopAddSource(CFRunLoopGetMain(), runLoopSource, .commonModes)
        CGEvent.tapEnable(tap: tap, enable: true)
        return true
    }

    private func handle(proxy: CGEventTapProxy, type: CGEventType, event: CGEvent) -> Unmanaged<CGEvent>? {
        let pass = Unmanaged.passUnretained(event)
        switch type {
        case .tapDisabledByTimeout, .tapDisabledByUserInput:
            if let tap { CGEvent.tapEnable(tap: tap, enable: true) }
            return pass
        case .leftMouseDown, .rightMouseDown, .otherMouseDown:
            engine.reset()
            finishRecording(nil)
            return pass
        case .keyDown:
            break
        default:
            return pass
        }

        if event.getIntegerValueField(.eventSourceUserData) == Self.marker { return pass }

        if onRecord != nil {
            record(event)
            return nil
        }

        // The shortcut is consumed so the app (and macOS input source
        // switching for ⌃Space) never sees it. Holding it does not flip the
        // mode again.
        if shortcut.matches(event) {
            if event.getIntegerValueField(.keyboardEventAutorepeat) == 0 {
                enabled.toggle()
                onToggle?()
            }
            return nil
        }
        guard enabled, !bypass else { return pass }

        // Only hardware keys drive the engine. Keys that other tools post
        // (EVKey, text expanders, remote control) change the text without the
        // engine knowing, so they end the word instead.
        if event.getIntegerValueField(.eventSourceStateID) != Int64(CGEventSourceStateID.hidSystemState.rawValue) {
            engine.reset()
            return pass
        }

        // Shortcuts and Option characters end the word.
        if !event.flags.isDisjoint(with: [.maskCommand, .maskControl, .maskAlternate]) {
            engine.reset()
            return pass
        }

        let edit: VkEdit?
        if event.getIntegerValueField(.keyboardEventKeycode) == kVK_Delete {
            edit = engine.backspace()
        } else {
            var length = 0
            var units = [UniChar](repeating: 0, count: 4)
            event.keyboardGetUnicodeString(maxStringLength: units.count, actualStringLength: &length, unicodeString: &units)
            // Arrows, Return, Tab, Escape etc. are not word characters: the
            // engine resets on them.
            edit = length == 1 ? engine.key(units[0]) : { engine.reset(); return nil }()
        }
        guard let edit else { return pass }
        apply(edit, proxy: proxy)
        // The original key goes after the edit, so a word break lands after
        // the rewritten word. The tapped event itself must be dropped: once
        // returned, it would arrive before the posted edit.
        if edit.replay, let copy = event.copy() {
            copy.setIntegerValueField(.eventSourceUserData, value: Self.marker)
            copy.tapPostEvent(proxy)
        }
        return nil
    }

    private func record(_ event: CGEvent) {
        if event.getIntegerValueField(.keyboardEventAutorepeat) != 0 { return }
        if let shortcut = Shortcut(event: event) {
            finishRecording(shortcut)
        } else if event.getIntegerValueField(.keyboardEventKeycode) == kVK_Escape {
            finishRecording(nil)
        } else {
            NSSound.beep()
        }
    }

    private func finishRecording(_ shortcut: Shortcut?) {
        guard let onRecord else { return }
        self.onRecord = nil
        onRecord(shortcut)
    }

    private func apply(_ edit: VkEdit, proxy: CGEventTapProxy) {
        let length = Int(edit.len)
        if selectToReplace, edit.backspaces > 0 {
            for _ in 0 ..< edit.backspaces {
                post(keyCode: CGKeyCode(kVK_LeftArrow), flags: Self.selectLeftFlags, proxy: proxy)
            }
            // Typed text replaces the selection. With no text, delete it.
            if length == 0 { post(keyCode: CGKeyCode(kVK_Delete), proxy: proxy) }
        } else {
            for _ in 0 ..< edit.backspaces {
                post(keyCode: CGKeyCode(kVK_Delete), proxy: proxy)
            }
        }
        guard length > 0, let text = edit.text else { return }
        var start = 0
        while start < length {
            var end = min(start + Self.chunkLength, length)
            // Keep a surrogate pair in one event.
            if end < length, UTF16.isLeadSurrogate(text[end - 1]) { end -= 1 }
            post(keyCode: Self.textKeyCode, proxy: proxy) {
                $0.keyboardSetUnicodeString(stringLength: end - start, unicodeString: text + start)
            }
            start = end
        }
    }

    private func post(keyCode: CGKeyCode, flags: CGEventFlags = [], proxy: CGEventTapProxy,
                      configure: (CGEvent) -> Void = { _ in }) {
        for down in [true, false] {
            guard let event = CGEvent(keyboardEventSource: source, virtualKey: keyCode, keyDown: down) else { continue }
            event.flags = flags
            event.setIntegerValueField(.eventSourceUserData, value: Self.marker)
            configure(event)
            event.tapPostEvent(proxy)
        }
    }
}
