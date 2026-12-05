import ApplicationServices
import Carbon.HIToolbox
import Cocoa

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    /// Keyboard hooks that rewrite text the same way. Two hooks active at the
    /// same time rewrite each other's output and lose characters.
    private static let conflictingApps: Set<String> = ["EVKey", "OpenKey", "GoTiengViet", "PHTV"]

    /// Browsers whose address bar autocompletes. The hook selects and types
    /// over old text in them instead of deleting it.
    private static let browserApps: Set<String> = [
        "com.google.Chrome", "com.apple.Safari", "org.mozilla.firefox", "app.zen-browser.zen",
        "company.thebrowser.Browser", "com.microsoft.edgemac", "com.brave.Browser",
        "com.vivaldi.Vivaldi", "com.operasoftware.Opera",
    ]

    private static let keyboardSettingsURL = URL(string: "x-apple.systempreferences:com.apple.Keyboard-Settings.extension")!

    private let defaults = UserDefaults.standard
    private let prefs = Preferences()
    private let engine = VietEngine()
    private lazy var hook = KeyboardHook(engine: engine)
    private lazy var settingsWindow = SettingsWindowController(prefs: prefs, actions: SettingsActions(
        addExcludedApps: { [weak self] in self?.addExcludedApp() },
        startRecording: { [weak self] in self?.startRecordingShortcut() },
        cancelRecording: { [weak self] in self?.cancelRecordingShortcut() },
        canRecord: { [weak self] in self?.hook.isRunning ?? false }
    ))

    private var statusItem: NSStatusItem!
    private let conflictItem = NSMenuItem(title: "", action: #selector(quitConflictingApps), keyEquivalent: "")
    private let autocorrectItem = NSMenuItem(
        title: "⚠︎ macOS autocorrect can change Vietnamese words", action: #selector(openKeyboardSettings), keyEquivalent: ""
    )
    private let enabledItem = NSMenuItem(title: "", action: #selector(toggleEnabled), keyEquivalent: "")
    private let telexItem = NSMenuItem(title: "Telex", action: #selector(selectMethod(_:)), keyEquivalent: "")
    private let vniItem = NSMenuItem(title: "VNI", action: #selector(selectMethod(_:)), keyEquivalent: "")
    private let modernItem = NSMenuItem(title: "Modern tone placement (hoà, thuỷ)", action: #selector(toggleModernTone), keyEquivalent: "")
    private let excludeCurrentItem = NSMenuItem(title: "", action: #selector(toggleExcludeCurrent), keyEquivalent: "")
    private let excludedListItem = NSMenuItem(title: "Excluded Apps", action: nil, keyEquivalent: "")
    private let convertItem = NSMenuItem(title: "Convert Clipboard", action: nil, keyEquivalent: "")
    private let loginItem = NSMenuItem(title: "Launch at Login", action: #selector(toggleLaunchAtLogin), keyEquivalent: "")
    private let settingsItem = NSMenuItem(title: "Settings…", action: #selector(showSettings), keyEquivalent: ",")
    private let aboutItem = NSMenuItem(title: "About ViKey", action: #selector(showAbout), keyEquivalent: "")
    private var permissionTimer: Timer?

    /// Last frontmost app other than ViKey. The menu acts on it.
    private var currentApp: NSRunningApplication?
    /// ViKey itself is in front (Settings window, open panel). Its own text
    /// fields always get Vietnamese, whatever the last app was.
    private var selfActive = false
    /// A system input method (not a plain keyboard layout) is selected.
    private var inputMethodActive = false

    private var appModes: [String: Bool] {
        get { defaults.dictionary(forKey: Preferences.Key.appModes) as? [String: Bool] ?? [:] }
        set { defaults.set(newValue, forKey: Preferences.Key.appModes) }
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

        installMainMenu()
        for option in [Preferences.Option.method, .modernTone, .restoreEnglish, .freeMarking, .brackets, .macros, .shortcut] {
            apply(option)
        }
        prefs.onChange = { [weak self] in self?.prefsChanged($0) }
        hook.enabled = defaults.bool(forKey: Preferences.Key.enabled)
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
        restoreAppMode()

        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        buildMenu()
        startHook()
        inputSourceChanged()
    }

    /// An accessory app shows no menu bar, but text fields in the Settings
    /// window need the Edit key equivalents (⌘C, ⌘V, ⌘Z) and ⌘W.
    private func installMainMenu() {
        let main = NSMenu()
        let appMenu = NSMenu()
        let about = NSMenuItem(title: "About ViKey", action: #selector(showAbout), keyEquivalent: "")
        about.target = self
        appMenu.addItem(about)
        appMenu.addItem(NSMenuItem(title: "Quit ViKey", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q"))
        let settings = NSMenuItem(title: "Settings…", action: #selector(showSettings), keyEquivalent: ",")
        settings.target = self
        appMenu.addItem(settings)
        let edit = NSMenu(title: "Edit")
        edit.addItem(NSMenuItem(title: "Undo", action: Selector(("undo:")), keyEquivalent: "z"))
        edit.addItem(NSMenuItem(title: "Redo", action: Selector(("redo:")), keyEquivalent: "Z"))
        edit.addItem(.separator())
        edit.addItem(NSMenuItem(title: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x"))
        edit.addItem(NSMenuItem(title: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c"))
        edit.addItem(NSMenuItem(title: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v"))
        edit.addItem(NSMenuItem(title: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a"))
        let window = NSMenu(title: "Window")
        window.addItem(NSMenuItem(title: "Close", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w"))
        for submenu in [appMenu, edit, window] {
            let item = NSMenuItem()
            item.submenu = submenu
            main.addItem(item)
        }
        NSApp.mainMenu = main
    }

    private func buildMenu() {
        let menu = NSMenu()
        menu.delegate = self
        telexItem.tag = VK_METHOD_TELEX
        vniItem.tag = VK_METHOD_VNI
        convertItem.submenu = convertMenu()
        for item in [conflictItem, autocorrectItem, enabledItem, .separator(), telexItem, vniItem, .separator(),
                     modernItem, .separator(), excludeCurrentItem, excludedListItem, .separator(),
                     convertItem, .separator(), loginItem, settingsItem, .separator(), aboutItem] {
            item.target = self
            menu.addItem(item)
        }
        menu.addItem(NSMenuItem(title: "Quit ViKey", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q"))
        statusItem.menu = menu
    }

    private func convertMenu() -> NSMenu {
        let menu = NSMenu()
        let kinds: [(String, Int)] = [
            ("Remove Accents", VK_CONV_REMOVE_ACCENTS),
            ("Unicode → TCVN3", VK_CONV_UNICODE_TO_TCVN3),
            ("TCVN3 → Unicode", VK_CONV_TCVN3_TO_UNICODE),
            ("Unicode → VNI Windows", VK_CONV_UNICODE_TO_VNI),
            ("VNI Windows → Unicode", VK_CONV_VNI_TO_UNICODE),
        ]
        for (title, kind) in kinds {
            let item = NSMenuItem(title: title, action: #selector(convertClipboard(_:)), keyEquivalent: "")
            item.target = self
            item.tag = kind
            menu.addItem(item)
        }
        return menu
    }

    /// The standard About panel shows the icon, CFBundleShortVersionString,
    /// CFBundleVersion and NSHumanReadableCopyright from Info.plist.
    @objc private func showAbout() {
        let link = "https://github.com/vnntsu/vikey"
        let credits = NSAttributedString(string: link, attributes: [
            .link: URL(string: link)!,
            .font: NSFont.systemFont(ofSize: NSFont.smallSystemFontSize),
        ])
        activateApp()
        NSApp.orderFrontStandardAboutPanel(options: [.credits: credits])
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

    // MARK: Preferences

    private func prefsChanged(_ option: Preferences.Option) {
        apply(option)
        refresh()
    }

    private func apply(_ option: Preferences.Option) {
        switch option {
        case .method: engine.setMethod(prefs.method)
        case .modernTone: engine.setModernTone(prefs.modernTone)
        case .restoreEnglish: engine.setRestoreEnglish(prefs.restoreEnglish)
        case .freeMarking: engine.setFreeMarking(prefs.freeMarking)
        case .brackets: engine.setBrackets(prefs.brackets)
        case .macros: engine.setMacros(prefs.macros)
        case .shortcut: hook.shortcut = prefs.shortcut
        case .excludedApps: updateBypass()
        case .rememberPerApp: break
        }
    }

    // MARK: State

    private var currentAppExcluded: Bool {
        currentApp?.bundleIdentifier.map(prefs.excludedApps.contains) ?? false
    }

    private func runningConflicts() -> [NSRunningApplication] {
        NSWorkspace.shared.runningApplications.filter { app in
            app != .current && app.localizedName.map(Self.conflictingApps.contains) == true
        }
    }

    /// Key absent means on: that is the macOS default.
    private var autocorrectEnabled: Bool {
        CFPreferencesAppSynchronize(kCFPreferencesAnyApplication)
        let value = CFPreferencesCopyAppValue("NSAutomaticSpellingCorrectionEnabled" as CFString, kCFPreferencesAnyApplication)
        return value as? Bool ?? true
    }

    /// Excluded apps and system input methods always get plain keys. The
    /// global V/E mode stays as it is, so the shortcut works everywhere.
    private func updateBypass() {
        hook.bypass = (!selfActive && currentAppExcluded) || inputMethodActive
        hook.selectToReplace = !selfActive && currentApp?.bundleIdentifier.map(Self.browserApps.contains) == true
        refresh()
    }

    /// With "remember mode per app", the front app gets its own last mode.
    /// Apps without one get the global mode.
    private func restoreAppMode() {
        guard prefs.rememberPerApp, let id = currentApp?.bundleIdentifier else { return }
        let mode = appModes[id] ?? defaults.bool(forKey: Preferences.Key.enabled)
        if hook.enabled != mode { hook.enabled = mode }
    }

    private func refresh() {
        telexItem.state = prefs.method == VK_METHOD_TELEX ? .on : .off
        vniItem.state = prefs.method == VK_METHOD_VNI ? .on : .off
        modernItem.state = prefs.modernTone ? .on : .off
        enabledItem.state = hook.enabled ? .on : .off
        enabledItem.title = "Vietnamese  (\(prefs.shortcut.display))"

        let conflicts = runningConflicts().compactMap(\.localizedName)
        conflictItem.isHidden = conflicts.isEmpty
        conflictItem.title = "⚠︎ \(conflicts.joined(separator: ", ")) is also running. Quit it"

        guard let button = statusItem?.button else { return }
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
        if hook.enabled, hook.bypass, currentAppExcluded, !selfActive {
            tip += " (off in \(currentApp?.localizedName ?? "this app"): excluded)"
        }
        if hook.enabled, inputMethodActive { tip += " (off: a system input method is selected)" }
        if !conflicts.isEmpty { tip += "\nQuit \(conflicts.joined(separator: ", ")) to avoid lost characters" }
        button.toolTip = tip
    }

    func menuNeedsUpdate(_: NSMenu) {
        refresh()
        autocorrectItem.isHidden = !autocorrectEnabled
        let name = currentApp?.localizedName ?? "Current App"
        excludeCurrentItem.title = "Exclude “\(name)”"
        excludeCurrentItem.state = currentAppExcluded ? .on : .off
        excludeCurrentItem.isEnabled = currentApp?.bundleIdentifier != nil
        excludedListItem.submenu = excludedAppsMenu()
        prefs.refreshLaunchAtLogin()
        loginItem.state = prefs.launchAtLogin ? .on : .off
    }

    private func excludedAppsMenu() -> NSMenu {
        let menu = NSMenu()
        let ids = prefs.excludedApps
        let header = NSMenuItem(title: ids.isEmpty ? "No excluded apps" : "Click an app to remove it", action: nil, keyEquivalent: "")
        header.isEnabled = false
        menu.addItem(header)
        for id in AppInfo.sortedByName(ids) {
            let item = NSMenuItem(title: AppInfo.name(id), action: #selector(removeExcluded(_:)), keyEquivalent: "")
            item.target = self
            item.representedObject = id
            item.image = AppInfo.icon(id)
            menu.addItem(item)
        }
        menu.addItem(.separator())
        let add = NSMenuItem(title: "Add App…", action: #selector(addExcludedApp), keyEquivalent: "")
        add.target = self
        menu.addItem(add)
        return menu
    }

    private func setExcluded(_ bundleID: String, _ excluded: Bool) {
        var ids = prefs.excludedApps.filter { $0 != bundleID }
        if excluded { ids.append(bundleID) }
        prefs.excludedApps = ids
    }

    // MARK: Observers

    @objc private func appActivated(_ note: Notification) {
        guard let app = note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication else { return }
        selfActive = app == .current
        if !selfActive {
            currentApp = app
            restoreAppMode()
        }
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

    /// Saves the new mode as the global mode and, with "remember mode per
    /// app", as the front app's mode.
    private func enabledChanged() {
        defaults.set(hook.enabled, forKey: Preferences.Key.enabled)
        if prefs.rememberPerApp, !selfActive, let id = currentApp?.bundleIdentifier {
            appModes[id] = hook.enabled
        }
        refresh()
    }

    @objc private func toggleEnabled() {
        hook.enabled.toggle()
        enabledChanged()
    }

    @objc private func selectMethod(_ sender: NSMenuItem) {
        prefs.method = sender.tag
    }

    @objc private func toggleModernTone() {
        prefs.modernTone.toggle()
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
        for id in AppInfo.choose(prompt: "Exclude") { setExcluded(id, true) }
    }

    @objc private func quitConflictingApps() {
        runningConflicts().forEach { $0.terminate() }
    }

    @objc private func openKeyboardSettings() {
        NSWorkspace.shared.open(Self.keyboardSettingsURL)
    }

    @objc private func toggleLaunchAtLogin() {
        guard let error = prefs.setLaunchAtLogin(!prefs.launchAtLogin) else { return }
        let alert = NSAlert()
        alert.messageText = "ViKey cannot change its login item"
        alert.informativeText = error
        activateApp()
        alert.runModal()
    }

    @objc private func showSettings() {
        settingsWindow.show()
    }

    private func startRecordingShortcut() {
        prefs.recordingShortcut = true
        hook.onRecord = { [weak self] shortcut in
            guard let self else { return }
            prefs.recordingShortcut = false
            if let shortcut { prefs.shortcut = shortcut }
        }
    }

    private func cancelRecordingShortcut() {
        hook.onRecord = nil
        prefs.recordingShortcut = false
    }

    /// Converts the clipboard's plain text in place. Rich content on the
    /// clipboard is replaced by the plain result.
    @objc private func convertClipboard(_ sender: NSMenuItem) {
        let pasteboard = NSPasteboard.general
        guard let string = pasteboard.string(forType: .string), !string.isEmpty else {
            NSSound.beep()
            return
        }
        let units = Array(string.utf16)
        var length: UInt32 = 0
        guard let converted = vk_convert(UInt32(sender.tag), units, UInt32(units.count), &length) else {
            NSSound.beep()
            return
        }
        let result = String(utf16CodeUnits: converted, count: Int(length))
        vk_string_free(converted, length)
        pasteboard.clearContents()
        pasteboard.setString(result, forType: .string)
    }
}
