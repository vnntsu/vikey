import ApplicationServices
import Carbon.HIToolbox
import Cocoa
import UniformTypeIdentifiers

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private enum Key {
        static let method = "method"
        static let modernTone = "modernTone"
        static let enabled = "enabled"
        static let excludedApps = "excludedApps"
    }

    /// Keyboard hooks that rewrite text the same way. Two hooks active at the
    /// same time rewrite each other's output and lose characters.
    private static let conflictingApps: Set<String> = ["EVKey", "OpenKey", "GoTiengViet", "PHTV"]

    private let defaults = UserDefaults.standard
    private let engine = VietEngine()
    private lazy var hook = KeyboardHook(engine: engine)

    private var statusItem: NSStatusItem!
    private let conflictItem = NSMenuItem(title: "", action: #selector(quitConflictingApps), keyEquivalent: "")
    private let enabledItem = NSMenuItem(title: "Vietnamese  (⌃Space)", action: #selector(toggleEnabled), keyEquivalent: "")
    private let telexItem = NSMenuItem(title: "Telex", action: #selector(selectMethod(_:)), keyEquivalent: "")
    private let vniItem = NSMenuItem(title: "VNI", action: #selector(selectMethod(_:)), keyEquivalent: "")
    private let modernItem = NSMenuItem(title: "Modern tone placement (hoà, thuỷ)", action: #selector(toggleModernTone), keyEquivalent: "")
    private let excludeCurrentItem = NSMenuItem(title: "", action: #selector(toggleExcludeCurrent), keyEquivalent: "")
    private let excludedListItem = NSMenuItem(title: "Excluded Apps", action: nil, keyEquivalent: "")
    private var permissionTimer: Timer?

    /// Last frontmost app other than ViKey. The menu acts on it.
    private var currentApp: NSRunningApplication?
    /// A system input method (not a plain keyboard layout) is selected.
    private var inputMethodActive = false

    private var excludedApps: [String] {
        get { defaults.stringArray(forKey: Key.excludedApps) ?? [] }
        set { defaults.set(newValue, forKey: Key.excludedApps) }
    }

    func applicationDidFinishLaunching(_: Notification) {
        // A second hook would rewrite the first one's output. The kernel drops
        // the lock the moment the holder exits, so a quick relaunch still works.
        let lockPath = NSTemporaryDirectory() + "dev.vnntsu.vikey.lock"
        let lock = open(lockPath, O_CREAT | O_RDWR, 0o600)
        guard lock >= 0, flock(lock, LOCK_EX | LOCK_NB) == 0 else {
            NSApp.terminate(nil)
            return
        }
        // The descriptor stays open for the life of the process.

        defaults.register(defaults: [Key.method: 0, Key.modernTone: true, Key.enabled: true])
        engine.setMethod(defaults.integer(forKey: Key.method))
        engine.setModernTone(defaults.bool(forKey: Key.modernTone))
        hook.enabled = defaults.bool(forKey: Key.enabled)
        hook.onToggle = { [weak self] in self?.enabledChanged() }

        let workspace = NSWorkspace.shared.notificationCenter
        workspace.addObserver(self, selector: #selector(appActivated(_:)), name: NSWorkspace.didActivateApplicationNotification, object: nil)
        workspace.addObserver(self, selector: #selector(appsChanged), name: NSWorkspace.didLaunchApplicationNotification, object: nil)
        workspace.addObserver(self, selector: #selector(appsChanged), name: NSWorkspace.didTerminateApplicationNotification, object: nil)
        DistributedNotificationCenter.default().addObserver(
            self, selector: #selector(inputSourceChanged),
            name: NSNotification.Name(kTISNotifySelectedKeyboardInputSourceChanged as String), object: nil
        )
        currentApp = NSWorkspace.shared.frontmostApplication.flatMap { $0 == .current ? nil : $0 }

        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        buildMenu()
        startHook()
        inputSourceChanged()
    }

    private func buildMenu() {
        let menu = NSMenu()
        menu.delegate = self
        telexItem.tag = 0
        vniItem.tag = 1
        for item in [conflictItem, enabledItem, .separator(), telexItem, vniItem, .separator(),
                     modernItem, .separator(), excludeCurrentItem, excludedListItem, .separator()] {
            item.target = self
            menu.addItem(item)
        }
        menu.addItem(NSMenuItem(title: "Quit ViKey", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q"))
        statusItem.menu = menu
    }

    /// Prompts for Accessibility once, then retries until the user grants it.
    private func startHook() {
        let options = [kAXTrustedCheckOptionPrompt.takeUnretainedValue(): true] as CFDictionary
        if AXIsProcessTrustedWithOptions(options), hook.start() { return }
        permissionTimer = Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] timer in
            guard let self, AXIsProcessTrusted(), hook.start() else { return }
            timer.invalidate()
            permissionTimer = nil
            refresh()
        }
    }

    // MARK: State

    private var currentAppExcluded: Bool {
        currentApp?.bundleIdentifier.map(excludedApps.contains) ?? false
    }

    private func runningConflicts() -> [NSRunningApplication] {
        NSWorkspace.shared.runningApplications.filter { app in
            app != .current && app.localizedName.map(Self.conflictingApps.contains) == true
        }
    }

    /// Excluded apps and system input methods always get plain keys. The
    /// global V/E mode stays as it is, so the hotkey works everywhere.
    private func updateBypass() {
        hook.bypass = currentAppExcluded || inputMethodActive
        refresh()
    }

    private func refresh() {
        let method = defaults.integer(forKey: Key.method)
        telexItem.state = method == 0 ? .on : .off
        vniItem.state = method == 1 ? .on : .off
        modernItem.state = defaults.bool(forKey: Key.modernTone) ? .on : .off
        enabledItem.state = hook.enabled ? .on : .off

        let conflicts = runningConflicts().compactMap(\.localizedName)
        conflictItem.isHidden = conflicts.isEmpty
        conflictItem.title = "⚠︎ \(conflicts.joined(separator: ", ")) is also running. Quit it"

        guard let button = statusItem.button else { return }
        guard hook.isRunning else {
            button.image = StatusIcon.image(letter: "!", filled: false, dot: false)
            button.toolTip = "ViKey needs Accessibility permission"
            return
        }
        // Filled: typing Vietnamese now. Outlined V: Vietnamese mode, but off
        // in this app. Outlined E: English mode.
        let vietnamese = hook.enabled && !hook.bypass
        button.image = StatusIcon.image(letter: hook.enabled ? "V" : "E", filled: vietnamese, dot: !conflicts.isEmpty)
        var tip = hook.enabled ? "ViKey: Vietnamese" : "ViKey: English"
        if hook.enabled, currentAppExcluded { tip += " (off in \(currentApp?.localizedName ?? "this app"): excluded)" }
        if hook.enabled, inputMethodActive { tip += " (off: a system input method is selected)" }
        if !conflicts.isEmpty { tip += "\nQuit \(conflicts.joined(separator: ", ")) to avoid lost characters" }
        button.toolTip = tip
    }

    func menuNeedsUpdate(_: NSMenu) {
        refresh()
        let name = currentApp?.localizedName ?? "Current App"
        excludeCurrentItem.title = "Exclude “\(name)”"
        excludeCurrentItem.state = currentAppExcluded ? .on : .off
        excludeCurrentItem.isEnabled = currentApp?.bundleIdentifier != nil
        excludedListItem.submenu = excludedAppsMenu()
    }

    private func excludedAppsMenu() -> NSMenu {
        let menu = NSMenu()
        let ids = excludedApps
        let header = NSMenuItem(title: ids.isEmpty ? "No excluded apps" : "Click an app to remove it", action: nil, keyEquivalent: "")
        header.isEnabled = false
        menu.addItem(header)
        for id in ids.sorted(by: { displayName($0).localizedStandardCompare(displayName($1)) == .orderedAscending }) {
            let item = NSMenuItem(title: displayName(id), action: #selector(removeExcluded(_:)), keyEquivalent: "")
            item.target = self
            item.representedObject = id
            if let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: id) {
                let icon = NSWorkspace.shared.icon(forFile: url.path)
                icon.size = NSSize(width: 16, height: 16)
                item.image = icon
            }
            menu.addItem(item)
        }
        menu.addItem(.separator())
        let add = NSMenuItem(title: "Add App…", action: #selector(addExcludedApp), keyEquivalent: "")
        add.target = self
        menu.addItem(add)
        return menu
    }

    private func displayName(_ bundleID: String) -> String {
        guard let url = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleID) else { return bundleID }
        return FileManager.default.displayName(atPath: url.path)
    }

    private func setExcluded(_ bundleID: String, _ excluded: Bool) {
        var ids = excludedApps.filter { $0 != bundleID }
        if excluded { ids.append(bundleID) }
        excludedApps = ids
        updateBypass()
    }

    // MARK: Observers

    @objc private func appActivated(_ note: Notification) {
        guard let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication,
              app != .current else { return }
        currentApp = app
        updateBypass()
    }

    @objc private func appsChanged() {
        refresh()
    }

    @objc private func inputSourceChanged() {
        let source = TISCopyCurrentKeyboardInputSource().takeRetainedValue()
        if let raw = TISGetInputSourceProperty(source, kTISPropertyInputSourceType) {
            let type = Unmanaged<CFString>.fromOpaque(raw).takeUnretainedValue()
            inputMethodActive = (type as String) != (kTISTypeKeyboardLayout as String)
        }
        updateBypass()
    }

    // MARK: Actions

    private func enabledChanged() {
        defaults.set(hook.enabled, forKey: Key.enabled)
        refresh()
    }

    @objc private func toggleEnabled() {
        hook.enabled.toggle()
        enabledChanged()
    }

    @objc private func selectMethod(_ sender: NSMenuItem) {
        defaults.set(sender.tag, forKey: Key.method)
        engine.setMethod(sender.tag)
        refresh()
    }

    @objc private func toggleModernTone() {
        let modern = !defaults.bool(forKey: Key.modernTone)
        defaults.set(modern, forKey: Key.modernTone)
        engine.setModernTone(modern)
        refresh()
    }

    @objc private func toggleExcludeCurrent() {
        guard let id = currentApp?.bundleIdentifier else { return }
        setExcluded(id, !currentAppExcluded)
    }

    @objc private func removeExcluded(_ sender: NSMenuItem) {
        guard let id = sender.representedObject as? String else { return }
        setExcluded(id, false)
    }

    @objc private func addExcludedApp() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.application]
        panel.allowsMultipleSelection = true
        panel.directoryURL = URL(fileURLWithPath: "/Applications")
        panel.prompt = "Exclude"
        NSApp.activate(ignoringOtherApps: true)
        guard panel.runModal() == .OK else { return }
        for url in panel.urls {
            if let id = Bundle(url: url)?.bundleIdentifier { setExcluded(id, true) }
        }
    }

    @objc private func quitConflictingApps() {
        runningConflicts().forEach { $0.terminate() }
    }
}
