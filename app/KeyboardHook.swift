import Carbon.HIToolbox
import Cocoa

/// Thin Swift owner of the Rust engine.
final class VietEngine {
    private let ptr: OpaquePointer = vk_engine_new()

    deinit { vk_engine_free(ptr) }

    func setMethod(_ method: Int) { vk_engine_set_method(ptr, UInt32(method)) }
    func setModernTone(_ modern: Bool) { vk_engine_set_modern_tone(ptr, modern) }
    func reset() { vk_engine_reset(ptr) }

    func key(_ unit: UniChar) -> VkEdit? {
        var edit = VkEdit()
        return vk_engine_key(ptr, UInt32(unit), &edit) ? edit : nil
    }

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
    /// Virtual key code for the synthetic text events. It must not be a key the
    /// user can hold: with `0` (the A key), typing "quas" fast keeps A down
    /// when `s` arrives, and macOS press-and-hold drops the "á" as a repeat of
    /// A. 0x34 has no key on current Mac keyboards.
    private static let textKeyCode: CGKeyCode = 0x34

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
    /// Called after the Control+Space hotkey flips `enabled`.
    var onToggle: (() -> Void)?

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
            return pass
        case .keyDown:
            break
        default:
            return pass
        }

        if event.getIntegerValueField(.eventSourceUserData) == Self.marker { return pass }

        // Control+Space switches V/E in every app, excluded ones too. The key
        // is consumed so the app (and macOS input source switching) never
        // sees it. Holding it does not flip the mode again.
        if isToggleHotkey(event) {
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
        return nil
    }

    private func isToggleHotkey(_ event: CGEvent) -> Bool {
        event.getIntegerValueField(.keyboardEventKeycode) == kVK_Space
            && event.flags.intersection([.maskControl, .maskShift, .maskCommand, .maskAlternate]) == .maskControl
    }

    private func apply(_ edit: VkEdit, proxy: CGEventTapProxy) {
        for _ in 0 ..< edit.backspaces {
            post(keyCode: CGKeyCode(kVK_Delete), proxy: proxy)
        }
        guard edit.len > 0 else { return }
        withUnsafeBytes(of: edit.text) { raw in
            let text = raw.bindMemory(to: UniChar.self).baseAddress!
            post(keyCode: Self.textKeyCode, proxy: proxy) { $0.keyboardSetUnicodeString(stringLength: Int(edit.len), unicodeString: text) }
        }
    }

    private func post(keyCode: CGKeyCode, proxy: CGEventTapProxy, configure: (CGEvent) -> Void = { _ in }) {
        for down in [true, false] {
            guard let event = CGEvent(keyboardEventSource: source, virtualKey: keyCode, keyDown: down) else { continue }
            event.flags = []
            event.setIntegerValueField(.eventSourceUserData, value: Self.marker)
            configure(event)
            event.tapPostEvent(proxy)
        }
    }
}
