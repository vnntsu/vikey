# ViKey

Vietnamese keyboard for macOS, in the style of EVKey and OpenKey. It runs as a menu bar app with a global keyboard hook. It has no input-source switch and does not underline text while you type.

- `core/`: Rust composition engine (Telex, VNI, tone placement) behind a C ABI (`core/include/vikey.h`).
- `app/`: Swift menu bar host. A `CGEventTap` sends each key to the engine and replays its edits as backspaces plus Unicode text.

## Install

ViKey needs macOS 13 or later. One build runs on Apple silicon and Intel Macs.

### Homebrew

```sh
brew install --cask vnntsu/tap/vikey
```

`brew upgrade --cask vikey` installs a new release.

### Download

Download `ViKey-X.Y.Z.dmg` or `ViKey-X.Y.Z.zip` from [Releases](https://github.com/vnntsu/vikey/releases).

- DMG: open it and drag ViKey to Applications.
- Zip: open it and move ViKey.app to /Applications.

To check a download, put `SHA256SUMS` in the same folder and run `shasum -a 256 -c SHA256SUMS --ignore-missing`.

### First launch

ViKey does not have an Apple Developer ID signature and is not notarized. Release builds are signed with a self-signed certificate. macOS blocks the first launch of each downloaded version. On macOS 15 and later, Control-click → Open does not bypass the block. Do these steps:

1. Open ViKey. macOS shows that it did not open ViKey. Click Done.
2. Open System Settings → Privacy & Security, then scroll to Security.
3. Click Open Anyway next to the message about ViKey, then enter your password.
4. Open ViKey again. Click Open Anyway in the dialog.

Or remove the quarantine attribute in Terminal, then open ViKey:

```sh
xattr -dr com.apple.quarantine /Applications/ViKey.app
```

Then grant Accessibility: System Settings → Privacy & Security → Accessibility, turn on ViKey. The menu bar shows an outlined `!` until you do.

### Update

Each new version needs the [first launch](#first-launch) steps again, because macOS checks each download.

From 0.1.1 on, releases are signed with the same certificate. macOS ties the Accessibility grant to that certificate, so the grant stays across updates. Version 0.1.0 was signed ad hoc. After you update from 0.1.0, do these steps one time:

1. Quit ViKey.
2. Open System Settings → Privacy & Security → Accessibility.
3. Select ViKey and click − to remove it.
4. Click +, select /Applications/ViKey.app, then turn it on.
5. Open ViKey.

## Build

Prerequisites:

- Rust from `mise.toml` (edition 2024, Rust 1.85 or later).
- Swift from the Xcode Command Line Tools (`xcode-select --install`).
- macOS 13 or later.

```sh
make test     # engine unit tests
make check    # engine unit tests plus a Swift type check
make app      # build and sign build/ViKey.app
make run      # build build/ViKey.app and open it
make install  # build, quit a running copy, copy to /Applications
```

On first launch, grant Accessibility in System Settings → Privacy & Security → Accessibility. The menu bar shows an outlined `!` until you do.

### Stable signing

Run this once per machine:

```sh
tools/make-signing-cert.sh
```

It creates the self-signed code-signing identity "ViKey Local Signing" in the login keychain. If the script finds the identity, it does nothing.

macOS ties the Accessibility grant to the code signature. An ad hoc signature changes on each rebuild, so macOS drops the grant. With the stable identity, the signature pins the certificate, and the grant survives rebuilds. `make app` uses the identity when it exists and signs ad hoc when it does not. To force ad hoc, run `make app SIGN_ID=-`.

After you change from ad hoc to the stable identity, remove ViKey from the Accessibility list and add it again one time.

## Use

| Action | Key |
| --- | --- |
| Switch Vietnamese / English | ⌃Space (Control+Space). Change it in Settings. |
| Telex | `aa`→â `aw`→ă `ee`→ê `oo`→ô `ow`→ơ `uw`/`w`→ư `dd`→đ; tones `s f r x j`, `z` clears |
| VNI | `6`→â ê ô `7`→ơ ư `8`→ă `9`→đ; tones `1`–`5`, `0` clears |
| Undo a transformation | type the key again (`ass`→`as`) |

The menu bar key is filled with `V` while ViKey types Vietnamese. An outlined `V` means Vietnamese mode is on but ViKey is off in the front app (the app is excluded, or a system input method is selected). An outlined `E` means English mode.

The menu has the quick controls: the Vietnamese switch, Telex or VNI, modern tone placement, app exclusion, clipboard conversion, launch at login, Settings… (⌘,), About ViKey and Quit. About ViKey shows the version and build number. The Settings window shows them at the bottom too.

### Settings

Open Settings… from the menu. ViKey saves each change at once and applies it to typing at once.

General:

- **Input method**: Telex or VNI.
- **Modern tone placement**: puts the tone on the second vowel of open `oa`, `oe`, `uy` (hoà, khoẻ, thuỷ). Off gives hòa, khỏe, thủy.
- **Restore English words**: at the end of a word, ViKey puts back the keys you typed when all of these are true: the word has a vowel, ViKey changed it, you did not undo a mark in it, and it is not Vietnamese. So `wow` (shown `ươ`), `text` (shown `tẽt`) and `facebook` come back as typed. On by default.
  - A word counts as Vietnamese when it is a real syllable, or when it has no tone yet and a toned form is a real syllable. So `viêt` stays, and Backspace then `j` still gives `việt`.
  - An undo means you already chose the text: `ass` gives `as` and `classs` gives `class`. Plain `class` gives `clas` here, as in plain Telex.
  - ViKey checks words against the list of 6,969 Vietnamese syllables in `core/data/syllables.txt`. An English word whose Telex form is a real syllable stays Vietnamese: `test` gives `tét` and `mix` gives `mĩ`. Switch to English (⌃Space) for such words.
  - Words with no vowel stay as shown, so `ddc` keeps `đc`.
- **Free marking**: a mark key can change a letter further back in the word (`tana` → `tân`). Off: `aa`, `aw`, `ee`, `oo`, `ow`, `uw`, `dd` (VNI `6`–`9`) change only the last letter of the word, or a `uo` pair at the end. Otherwise ViKey types the key as a letter: `tana` stays `tana`. Tone keys work anywhere in both modes. On by default.
- **Telex brackets**: `[` types `ơ`, `]` types `ư`, `{` types `Ơ` and `}` types `Ư`. Telex only. Off by default.
- **Switch Vietnamese / English**: click Record, then press the new shortcut. It must use ⌃, ⌥ or ⌘. Escape or a click cancels. The shortcut works in every app, excluded apps too, and the app never sees it.
- **Remember mode per app**: each app keeps its own Vietnamese / English mode. When you switch with the shortcut or the menu, ViKey saves the mode for the front app. An app that you did not switch in gets the last mode you chose. Off by default.
- **Launch at login**: starts ViKey when you log in. macOS starts the copy at the path where you turned this on, so run `make install` and turn it on in /Applications/ViKey.app. If macOS refuses, ViKey shows the reason. You can also change it in System Settings → General → Login Items.

Apps: the list of excluded apps. See [Exclude apps](#exclude-apps).

Macros: abbreviations that expand when you end the word (with a space, punctuation, Return or an arrow key), for example `vn` → `Việt Nam`. The abbreviation must match the keys you typed for one word exactly, case included, so it can contain only letters (and digits in VNI). A macro wins over Restore English words. To add one, fill in both fields and click Add. To edit one, select its row, change the fields and click Save. Remove deletes the selected row.

### Backspace

Backspace deletes one character of the word and keeps the word open, so the next keys keep composing it.

Backspace right after a space or a punctuation mark deletes that character and reopens the word before it: `vieet`, space, Backspace, `j` gives `việt`. Any other key, a click or a cursor move first, and the word stays closed. A word that a macro expanded does not reopen. A word that ViKey restored to English reopens as typed and stays English: `class`, space, Backspace, `es` gives `classes`.

### Exclude apps

"Exclude “App”" in the menu turns Vietnamese typing off in the app that was in front before you opened the menu. Keys in that app always pass through unchanged. The switch shortcut still changes the global mode, and the icon shows the switch. "Excluded Apps" in the menu and the Apps tab in Settings list the excluded apps. Remove an app there, or use "Add App…" to pick one from /Applications.

### Browsers

Address bars in browsers complete the text as you type. A Delete key there removes the suggestion, not a character, so a rewrite with Delete keys loses letters. In Chrome, Safari, Firefox, Zen, Arc, Edge, Brave, Vivaldi and Opera, ViKey selects the old characters with Shift+Left and types the new text over the selection. Other apps get Delete keys.

### Convert clipboard

"Convert Clipboard" in the menu converts the plain text on the clipboard and puts the result back as plain text:

- Remove Accents: `Tiếng Việt` → `Tieng Viet`.
- Unicode → TCVN3 and TCVN3 → Unicode: the TCVN3 (ABC) legacy encoding, for `.Vn` fonts.
- Unicode → VNI Windows and VNI Windows → Unicode: the VNI legacy encoding, for `VNI-` fonts.

Copy the text, choose the conversion, then paste. The conversion drops rich text formatting.

## Lost characters

ViKey rewrites text with synthetic backspaces. A second tool that does the same rewrites ViKey's output, and characters get lost. ViKey protects itself in these ways:

- It runs only one instance. A second launch quits.
- It reads only hardware keys. Keys that other tools post end the current word.
- It pauses while a system input method (for example Apple's Vietnamese Telex) is selected. It works with keyboard layouts such as ABC.
- When EVKey, OpenKey, GoTiengViet or PHTV runs, the menu bar key shows a dot. The first menu item quits the other app.

macOS "Correct spelling automatically" checks words against English. When you press space it can turn a correct Vietnamese word back into English, for example `quà` into `qua`. While this option is on, the menu shows "⚠︎ macOS autocorrect can change Vietnamese words". Click it to open System Settings → Keyboard, then turn the option off under Text Input → Edit.

## Icon

`app/AppIcon.icns` comes from `tools/make-icon.swift`. Run `make icon` after you change the drawing.

## Known limits

- Autocomplete fields outside the listed browsers can fight with the synthetic backspaces. Exclude the app if this happens.
- Terminal apps that turn on the kitty keyboard protocol "report all keys" mode get the synthetic text as a key code plus associated text. Apps that ignore the associated text see a wrong letter. Plain shells (fish, zsh) are not affected.
- A cursor move or click forgets the current word. Only Backspace right after a space or punctuation mark reopens a word.
- Output is Unicode (NFC) only.

## Release

For maintainers.

1. Set `CFBundleShortVersionString` in `app/Info.plist` to the new version `X.Y.Z`. Commit and push to `main`.
2. Tag the commit and push the tag:

   ```sh
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

The tag starts `.github/workflows/release.yml`. The workflow:

1. Stops if the tag does not match `CFBundleShortVersionString`. It ignores a prerelease suffix (`vX.Y.Z-rc.1`).
2. Runs `make test`.
3. Runs `make dist VERSION=X.Y.Z`.
4. Creates the GitHub Release `vX.Y.Z` with `ViKey-X.Y.Z.zip`, `ViKey-X.Y.Z.dmg`, `SHA256SUMS` and generated notes. A tag with a suffix gives a prerelease.
5. Updates `Casks/vikey.rb` in [vnntsu/homebrew-tap](https://github.com/vnntsu/homebrew-tap) to the new version and zip checksum. Prereleases do not change the cask.

The workflow uses these repository secrets:

| Secret | Use |
| --- | --- |
| `RELEASE_CERT_P12` | Base64 of the PKCS#12 file of the self-signed identity "ViKey Release Signing". |
| `RELEASE_CERT_PASSWORD` | Password of that PKCS#12 file. |
| `HOMEBREW_TAP_DEPLOY_KEY` | Private SSH key of a deploy key with write access to vnntsu/homebrew-tap. |

Keep the release certificate. A new certificate changes the designated requirement, and every user then must grant Accessibility again. The maintainer's login keychain holds a copy of the identity. Export it from Keychain Access if you must set the secrets again.

Without `RELEASE_CERT_P12`, the app is signed ad hoc. Without `HOMEBREW_TAP_DEPLOY_KEY`, update the cask on your machine after the release is published:

```sh
tools/update-cask.sh X.Y.Z
```

The script downloads the release zip, renders `packaging/vikey.rb.template` into a temporary clone of the tap, commits "Update vikey to X.Y.Z" and pushes. On your machine it pushes with `gh` credentials. With `TAP_SSH_KEY=path` it pushes over SSH with that key.

To build the release files on your machine, add the Intel target once, then run `make dist`:

```sh
rustup target add x86_64-apple-darwin
make dist VERSION=X.Y.Z
```

`make dist` writes a universal `ViKey.app`, the zip, the DMG and `SHA256SUMS` to `build/dist`. It signs ad hoc unless you pass `DIST_SIGN_ID="ViKey Release Signing"`. It sets the bundle version to `VERSION` and the build number to the commit count. The app bundle and the DMG include `LICENSE` and `THIRD_PARTY_NOTICES.md`.
