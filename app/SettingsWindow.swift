import Cocoa
import SwiftUI

/// Work the settings view cannot do alone, because it needs the hook.
struct SettingsActions {
    var addExcludedApps: () -> Void
    var startRecording: () -> Void
    var cancelRecording: () -> Void
    /// Recording reads keys through the event tap.
    var canRecord: () -> Bool
}

/// Hosts the SwiftUI settings in a plain window. The app has no Settings
/// scene because it starts from NSApplication, not from a SwiftUI App.
final class SettingsWindowController: NSObject, NSWindowDelegate {
    private let prefs: Preferences
    private let actions: SettingsActions
    private var window: NSWindow?

    init(prefs: Preferences, actions: SettingsActions) {
        self.prefs = prefs
        self.actions = actions
    }

    func show() {
        prefs.refreshLaunchAtLogin()
        if window == nil {
            let window = NSWindow(
                contentRect: NSRect(x: 0, y: 0, width: 560, height: 460),
                styleMask: [.titled, .closable], backing: .buffered, defer: false
            )
            window.title = "ViKey Settings"
            window.isReleasedWhenClosed = false
            window.delegate = self
            window.contentView = NSHostingView(rootView: SettingsView(prefs: prefs, actions: actions))
            window.center()
            self.window = window
        }
        activateApp()
        window?.makeKeyAndOrderFront(nil)
    }

    func windowWillClose(_: Notification) {
        actions.cancelRecording()
    }
}

/// The hosting view keeps this root value for the life of the window, so the
/// pane state objects it creates live as long.
struct SettingsView: View {
    @ObservedObject var prefs: Preferences
    let actions: SettingsActions
    private let appsState = AppsPaneState()
    private let macroEditor: MacroEditor

    init(prefs: Preferences, actions: SettingsActions) {
        self.prefs = prefs
        self.actions = actions
        macroEditor = MacroEditor(prefs: prefs)
    }

    var body: some View {
        VStack(spacing: 8) {
            TabView {
                GeneralPane(prefs: prefs, actions: actions).tabItem { Text("General") }
                AppsPane(prefs: prefs, actions: actions, state: appsState).tabItem { Text("Apps") }
                MacrosPane(prefs: prefs, editor: macroEditor).tabItem { Text("Macros") }
            }
            Text(appVersionDescription())
                .font(.footnote)
                .foregroundColor(.secondary)
                .textSelection(.enabled)
        }
        .padding()
        .frame(width: 560, height: 480)
    }
}

private struct GeneralPane: View {
    @ObservedObject var prefs: Preferences
    let actions: SettingsActions

    var body: some View {
        Form {
            Section("Typing") {
                Picker("Input method", selection: $prefs.method) {
                    Text("Telex").tag(VK_METHOD_TELEX)
                    Text("VNI").tag(VK_METHOD_VNI)
                }
                .pickerStyle(.radioGroup)
                Toggle("Modern tone placement (hoà, thuỷ)", isOn: $prefs.modernTone)
                Toggle("Restore English words (“class” stays “class”)", isOn: $prefs.restoreEnglish)
                Toggle("Free marking (“tana” → “tân”)", isOn: $prefs.freeMarking)
                Toggle("Telex brackets: [ → ơ, ] → ư", isOn: $prefs.brackets)
                    .disabled(prefs.method != VK_METHOD_TELEX)
            }
            Section("Switching") {
                LabeledContent("Switch Vietnamese / English") {
                    HStack {
                        Text(prefs.recordingShortcut ? "Type a shortcut…" : prefs.shortcut.display)
                            .monospacedDigit()
                        if prefs.recordingShortcut {
                            Button("Cancel", action: actions.cancelRecording)
                        } else {
                            Button("Record", action: actions.startRecording)
                                .disabled(!actions.canRecord())
                        }
                    }
                }
                if prefs.recordingShortcut {
                    Text("Use ⌃, ⌥ or ⌘ with a key. Press Escape to cancel.")
                        .font(.caption).foregroundColor(.secondary)
                }
                Toggle("Remember mode per app", isOn: $prefs.rememberPerApp)
            }
            Section("System") {
                Toggle("Launch at login", isOn: Binding(
                    get: { prefs.launchAtLogin },
                    set: { prefs.setLaunchAtLogin($0) }
                ))
                if let error = prefs.launchAtLoginError {
                    Text(error).font(.caption).foregroundColor(.red)
                }
            }
        }
        .formStyle(.grouped)
    }
}

/// Pane state lives in plain observable objects, not in `@State`: in the
/// current SDK `@State` is a macro, and the Command Line Tools do not ship
/// its compiler plugin.
private final class AppsPaneState: ObservableObject {
    @Published var selection = Set<String>()
}

private struct AppsPane: View {
    @ObservedObject var prefs: Preferences
    let actions: SettingsActions
    @ObservedObject var state: AppsPaneState

    var body: some View {
        VStack(alignment: .leading) {
            Text("ViKey never types Vietnamese in these apps. The switch shortcut still works in them.")
                .fixedSize(horizontal: false, vertical: true)
            List(AppInfo.sortedByName(prefs.excludedApps), id: \.self, selection: $state.selection) { id in
                HStack {
                    if let icon = AppInfo.icon(id) { Image(nsImage: icon) }
                    Text(AppInfo.name(id))
                }
            }
            .listStyle(.bordered(alternatesRowBackgrounds: true))
            HStack {
                Button("Add App…", action: actions.addExcludedApps)
                Button("Remove") {
                    prefs.excludedApps.removeAll(where: state.selection.contains)
                    state.selection.removeAll()
                }
                .disabled(state.selection.isEmpty)
            }
        }
    }
}

/// The macro being added or edited.
private final class MacroEditor: ObservableObject {
    private let prefs: Preferences
    @Published var key = ""
    @Published var text = ""
    /// Selecting a row loads it into the fields for editing.
    @Published var selection: Macro.ID? {
        didSet {
            let macro = prefs.macros.first { $0.id == selection }
            key = macro?.key ?? ""
            text = macro?.text ?? ""
        }
    }

    init(prefs: Preferences) {
        self.prefs = prefs
    }

    private var trimmedKey: String { key.trimmingCharacters(in: .whitespaces) }

    /// A macro key is one word: a word break ends it.
    var canSave: Bool {
        !trimmedKey.isEmpty && !text.isEmpty && trimmedKey.rangeOfCharacter(from: .whitespacesAndNewlines) == nil
    }

    /// One macro per abbreviation: saving drops any other row with the same key.
    func save() {
        let key = trimmedKey
        var macros = prefs.macros.filter { $0.key != key || $0.id == selection }
        if let index = macros.firstIndex(where: { $0.id == selection }) {
            macros[index].key = key
            macros[index].text = text
        } else {
            macros.append(Macro(key: key, text: text))
        }
        prefs.macros = macros
        selection = nil
    }

    func remove() {
        prefs.macros.removeAll { $0.id == selection }
        selection = nil
    }
}

private struct MacrosPane: View {
    @ObservedObject var prefs: Preferences
    @ObservedObject var editor: MacroEditor

    var body: some View {
        VStack(alignment: .leading) {
            Text("Type an abbreviation, then a space or punctuation, to get its text. Case matters.")
                .fixedSize(horizontal: false, vertical: true)
            Table(prefs.macros, selection: $editor.selection) {
                TableColumn("Abbreviation", value: \.key).width(min: 80, ideal: 120, max: 200)
                TableColumn("Text", value: \.text)
            }
            HStack {
                TextField("Abbreviation", text: $editor.key).frame(width: 120)
                TextField("Text", text: $editor.text)
            }
            HStack {
                Button(editor.selection == nil ? "Add" : "Save", action: editor.save).disabled(!editor.canSave)
                Button("New") { editor.selection = nil }
                    .disabled(editor.selection == nil)
                Spacer()
                Button("Remove", action: editor.remove).disabled(editor.selection == nil)
            }
        }
    }
}
