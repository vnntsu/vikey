import Cocoa
import ServiceManagement
import UniformTypeIdentifiers

/// An abbreviation that expands to `text` on a word break.
struct Macro: Identifiable, Equatable {
    let id = UUID()
    var key: String
    var text: String
}

/// User options. Each change goes to UserDefaults at once, then to `onChange`
/// so the owner can apply it to the engine, the hook and the menu.
final class Preferences: ObservableObject {
    enum Key {
        static let method = "method"
        static let modernTone = "modernTone"
        static let restoreEnglish = "restoreEnglish"
        static let freeMarking = "freeMarking"
        static let brackets = "brackets"
        static let rememberPerApp = "rememberModePerApp"
        static let excludedApps = "excludedApps"
        static let macros = "macros"
        static let shortcutKeyCode = "shortcutKeyCode"
        static let shortcutModifiers = "shortcutModifiers"
        /// Global V/E mode. Not in this model: the hook owns the live value.
        static let enabled = "enabled"
        /// [bundle ID: V/E] for "remember mode per app".
        static let appModes = "appModes"
    }

    enum Option {
        case method, modernTone, restoreEnglish, freeMarking, brackets
        case rememberPerApp, excludedApps, macros, shortcut
    }

    private let defaults = UserDefaults.standard
    var onChange: ((Option) -> Void)?

    @Published var method: Int { didSet { save(method, Key.method, .method) } }
    @Published var modernTone: Bool { didSet { save(modernTone, Key.modernTone, .modernTone) } }
    @Published var restoreEnglish: Bool { didSet { save(restoreEnglish, Key.restoreEnglish, .restoreEnglish) } }
    @Published var freeMarking: Bool { didSet { save(freeMarking, Key.freeMarking, .freeMarking) } }
    @Published var brackets: Bool { didSet { save(brackets, Key.brackets, .brackets) } }
    @Published var rememberPerApp: Bool { didSet { save(rememberPerApp, Key.rememberPerApp, .rememberPerApp) } }
    @Published var excludedApps: [String] { didSet { save(excludedApps, Key.excludedApps, .excludedApps) } }
    @Published var macros: [Macro] {
        didSet { save(macros.map { ["key": $0.key, "text": $0.text] }, Key.macros, .macros) }
    }

    @Published var shortcut: Shortcut {
        didSet {
            defaults.set(Int(shortcut.keyCode), forKey: Key.shortcutKeyCode)
            defaults.set(Int(shortcut.modifiers.rawValue), forKey: Key.shortcutModifiers)
            onChange?(.shortcut)
        }
    }

    /// The hook waits for a new shortcut.
    @Published var recordingShortcut = false
    /// Mirrors SMAppService. Change it with `setLaunchAtLogin`.
    @Published private(set) var launchAtLogin = false
    @Published private(set) var launchAtLoginError: String?

    init() {
        defaults.register(defaults: [
            Key.method: 0, Key.modernTone: true, Key.enabled: true,
            Key.restoreEnglish: true, Key.freeMarking: true, Key.brackets: false,
            Key.rememberPerApp: false,
            Key.shortcutKeyCode: Int(Shortcut.controlSpace.keyCode),
            Key.shortcutModifiers: Int(Shortcut.controlSpace.modifiers.rawValue),
        ])
        method = defaults.integer(forKey: Key.method)
        modernTone = defaults.bool(forKey: Key.modernTone)
        restoreEnglish = defaults.bool(forKey: Key.restoreEnglish)
        freeMarking = defaults.bool(forKey: Key.freeMarking)
        brackets = defaults.bool(forKey: Key.brackets)
        rememberPerApp = defaults.bool(forKey: Key.rememberPerApp)
        excludedApps = defaults.stringArray(forKey: Key.excludedApps) ?? []
        let stored = defaults.array(forKey: Key.macros) as? [[String: String]] ?? []
        macros = stored.compactMap { entry in
            guard let key = entry["key"], let text = entry["text"] else { return nil }
            return Macro(key: key, text: text)
        }
        shortcut = Shortcut(
            keyCode: CGKeyCode(clamping: defaults.integer(forKey: Key.shortcutKeyCode)),
            modifiers: CGEventFlags(rawValue: UInt64(clamping: defaults.integer(forKey: Key.shortcutModifiers)))
        )
        refreshLaunchAtLogin()
    }

    private func save(_ value: Any, _ key: String, _ option: Option) {
        defaults.set(value, forKey: key)
        onChange?(option)
    }

    // MARK: Launch at login

    /// The user can also change the login item in System Settings.
    func refreshLaunchAtLogin() {
        launchAtLogin = SMAppService.mainApp.status == .enabled
    }

    /// Returns the error text when macOS refuses, for example when the app
    /// does not run from /Applications.
    @discardableResult
    func setLaunchAtLogin(_ on: Bool) -> String? {
        do {
            if on {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
            launchAtLoginError = nil
        } catch {
            launchAtLoginError = error.localizedDescription
            // A login item must point at a stable copy of the app.
            if !Bundle.main.bundlePath.hasPrefix("/Applications/") {
                launchAtLoginError! += " Move ViKey to /Applications and try again."
            }
        }
        refreshLaunchAtLogin()
        // macOS can hold the item until the user approves it.
        if launchAtLoginError == nil, on, SMAppService.mainApp.status == .requiresApproval {
            launchAtLoginError = "Allow ViKey in System Settings → General → Login Items."
        }
        return launchAtLoginError
    }
}

/// Name and icon of an installed app, from its bundle ID.
enum AppInfo {
    static func name(_ bundleID: String) -> String {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleID) else { return bundleID }
        return FileManager.default.displayName(atPath: url.path)
    }

    static func icon(_ bundleID: String) -> NSImage? {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleID) else { return nil }
        let icon = NSWorkspace.shared.icon(forFile: url.path)
        icon.size = NSSize(width: 16, height: 16)
        return icon
    }

    static func sortedByName(_ ids: [String]) -> [String] {
        ids.sorted { name($0).localizedStandardCompare(name($1)) == .orderedAscending }
    }

    /// Asks for apps in /Applications. Returns their bundle IDs.
    static func choose(prompt: String) -> [String] {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.application]
        panel.allowsMultipleSelection = true
        panel.directoryURL = URL(fileURLWithPath: "/Applications")
        panel.prompt = prompt
        activateApp()
        guard panel.runModal() == .OK else { return [] }
        return panel.urls.compactMap { Bundle(url: $0)?.bundleIdentifier }
    }
}

/// ViKey is an accessory app: it must come to the front itself before it
/// shows a window or panel.
func activateApp() {
    if #available(macOS 14, *) {
        NSApp.activate()
    } else {
        NSApp.activate(ignoringOtherApps: true)
    }
}

/// "ViKey 0.1.1 (52)": the marketing version and the build number (the
/// commit count) from the bundle's Info.plist.
func appVersionDescription() -> String {
    let info = Bundle.main.infoDictionary ?? [:]
    let version = info["CFBundleShortVersionString"] as? String ?? "?"
    let build = info["CFBundleVersion"] as? String ?? "?"
    return "ViKey \(version) (\(build))"
}
