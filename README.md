# ViKey

Vietnamese keyboard for macOS, in the style of EVKey and OpenKey. It runs as a menu bar app with a global keyboard hook. It has no input-source switch and does not underline text while you type.

- `core/`: Rust composition engine (Telex, VNI, tone placement) behind a C ABI (`core/include/vikey.h`).
- `app/`: Swift menu bar host. A `CGEventTap` sends each key to the engine and replays its edits as backspaces plus Unicode text.

## Build

Rust comes from `mise.toml`. Swift comes from the Xcode Command Line Tools.

```sh
make test     # engine unit tests
make run      # build build/ViKey.app and open it
make install  # copy to /Applications
```

On first launch, grant Accessibility in System Settings → Privacy & Security → Accessibility. The menu bar shows `V⚠︎` until you do.

The build signs the app ad hoc. Each rebuild changes the signature, so macOS can drop the permission. Remove ViKey from the Accessibility list and add it again after a rebuild.

## Use

| Action | Key |
| --- | --- |
| Switch Vietnamese / English | ⌃Space (Control+Space) |
| Telex | `aa`→â `aw`→ă `ee`→ê `oo`→ô `ow`→ơ `uw`/`w`→ư `dd`→đ; tones `s f r x j`, `z` clears |
| VNI | `6`→â ê ô `7`→ơ ư `8`→ă `9`→đ; tones `1`–`5`, `0` clears |
| Undo a transformation | type the key again (`ass`→`as`) |

The menu bar key is filled with `V` while ViKey types Vietnamese. An outlined `V` means Vietnamese mode is on but ViKey is off in the front app (the app is excluded, or a system input method is selected). An outlined `E` means English mode. "Modern tone placement" puts the tone on the second vowel of open `oa`, `oe`, `uy` (hoà, khoẻ, thuỷ). Off gives hòa, khỏe, thủy.

### Exclude apps

"Exclude “App”" in the menu turns Vietnamese typing off in the app that was in front before you opened the menu. Keys in that app always pass through unchanged. ⌃Space still switches the global mode, and the icon shows the switch. "Excluded Apps" lists the excluded apps. Click an app to remove it, or use "Add App…" to pick one from /Applications.

## Lost characters

ViKey rewrites text with synthetic backspaces. A second tool that does the same rewrites ViKey's output, and characters get lost. ViKey protects itself in these ways:

- It runs only one instance. A second launch quits.
- It reads only hardware keys. Keys that other tools post end the current word.
- It pauses while a system input method (for example Apple's Vietnamese Telex) is selected. It works with keyboard layouts such as ABC.
- When EVKey, OpenKey, GoTiengViet or PHTV runs, the menu bar key shows a dot. The first menu item quits the other app.

macOS "Correct spelling automatically" checks words against English. When you press space it can turn a correct Vietnamese word back into English, for example `quà` into `qua`. Turn it off in System Settings → Keyboard → Text Input → Edit.

## Icon

`app/AppIcon.icns` comes from `tools/make-icon.swift`. Run `make icon` after you change the drawing.

## Known limits

- Browser address bars and other autocomplete fields can fight with the synthetic backspaces. Exclude the app if this happens.
- Terminal apps that turn on the kitty keyboard protocol "report all keys" mode get the synthetic text as a key code plus associated text. Apps that ignore the associated text see a wrong letter. Plain shells (fish, zsh) are not affected.
- A cursor move or click forgets the current word. Going back into a word does not restore it.
- Output is Unicode (NFC) only.
