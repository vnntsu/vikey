APP      := build/ViKey.app
CORE_LIB := core/target/release/libvikey_core.a
SOURCES  := $(wildcard app/*.swift)
CARGO    ?= cargo

# Every copy of the app carries the license notices. The syllable list in
# the engine has its own license.
NOTICES   := LICENSE THIRD_PARTY_NOTICES.md
RESOURCES := app/AppIcon.icns $(NOTICES)

SWIFT_FLAGS := -swift-version 5 -import-objc-header app/Bridging.h
FRAMEWORKS  := -framework Cocoa -framework Carbon -framework SwiftUI -framework ServiceManagement

# Sign with the stable local identity if it exists, else ad hoc.
# tools/make-signing-cert.sh creates the identity. A stable identity keeps
# the Accessibility grant across rebuilds. Override with SIGN_ID=- for CI.
LOCAL_SIGN_ID := ViKey Local Signing
SIGN_ID ?= $(shell security find-identity -p codesigning 2>/dev/null | grep -q '"$(LOCAL_SIGN_ID)"' && echo '$(LOCAL_SIGN_ID)' || echo -)

.PHONY: all core test check app dist icon run install clean

all: app

core:
	$(CARGO) build --release --manifest-path core/Cargo.toml

test:
	$(CARGO) test --manifest-path core/Cargo.toml

# Engine tests plus a Swift type check. It does not link, so it does not
# need the release library.
check: test
	swiftc -typecheck $(SWIFT_FLAGS) $(SOURCES)

app: core
	mkdir -p $(APP)/Contents/MacOS $(APP)/Contents/Resources
	cp app/Info.plist $(APP)/Contents/Info.plist
	/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $(BUILD_NUMBER)" $(APP)/Contents/Info.plist
	cp $(RESOURCES) $(APP)/Contents/Resources/
	swiftc -O $(SWIFT_FLAGS) $(SOURCES) $(CORE_LIB) $(FRAMEWORKS) \
		-o $(APP)/Contents/MacOS/ViKey
	codesign --force --sign "$(SIGN_ID)" $(APP)

# Release build: a universal (arm64 + x86_64) app, packed as a zip and a DMG
# with SHA-256 sums. Usage: make dist VERSION=x.y.z [DIST_SIGN_ID=identity]
# The release workflow signs with the stable "ViKey Release Signing"
# certificate, so the users' Accessibility grant survives updates. Without
# DIST_SIGN_ID the app is signed ad hoc.
# The bundle gets VERSION and the commit count as its versions. The source
# app/Info.plist does not change. The zip leaves out extended attributes:
# unzip (Homebrew uses it) writes them as ._ files into the bundle, and these
# files break the signature seal.
DIST        := build/dist
DIST_STAGE  := $(DIST)/ViKey
DIST_APP    := $(DIST_STAGE)/ViKey.app
DIST_OBJ    := build/universal
DIST_PLIST  := $(DIST_APP)/Contents/Info.plist
BUILD_NUMBER ?= $(shell git rev-list --count HEAD 2>/dev/null || echo 1)
DIST_SIGN_ID ?= -

dist:
	@test -n "$(VERSION)" || { echo "Usage: make dist VERSION=x.y.z" >&2; exit 1; }
	$(CARGO) build --release --manifest-path core/Cargo.toml \
		--target aarch64-apple-darwin --target x86_64-apple-darwin
	rm -rf $(DIST) $(DIST_OBJ)
	mkdir -p $(DIST_OBJ) $(DIST_APP)/Contents/MacOS $(DIST_APP)/Contents/Resources
	swiftc -O -target arm64-apple-macos13 $(SWIFT_FLAGS) $(SOURCES) \
		core/target/aarch64-apple-darwin/release/libvikey_core.a $(FRAMEWORKS) \
		-o $(DIST_OBJ)/ViKey-arm64
	swiftc -O -target x86_64-apple-macos13 $(SWIFT_FLAGS) $(SOURCES) \
		core/target/x86_64-apple-darwin/release/libvikey_core.a $(FRAMEWORKS) \
		-o $(DIST_OBJ)/ViKey-x86_64
	lipo -create -output $(DIST_APP)/Contents/MacOS/ViKey \
		$(DIST_OBJ)/ViKey-arm64 $(DIST_OBJ)/ViKey-x86_64
	cp app/Info.plist $(DIST_PLIST)
	/usr/libexec/PlistBuddy \
		-c "Set :CFBundleShortVersionString $(VERSION)" \
		-c "Set :CFBundleVersion $(BUILD_NUMBER)" $(DIST_PLIST)
	cp $(RESOURCES) $(DIST_APP)/Contents/Resources/
	codesign --force --deep --sign "$(DIST_SIGN_ID)" $(DIST_APP)
	codesign --verify --strict $(DIST_APP)
	ditto -c -k --norsrc --noextattr --keepParent $(DIST_APP) $(DIST)/ViKey-$(VERSION).zip
	cp $(NOTICES) $(DIST_STAGE)/
	ln -s /Applications $(DIST_STAGE)/Applications
	hdiutil create -volname ViKey -srcfolder $(DIST_STAGE) -fs HFS+ \
		-format UDZO -ov $(DIST)/ViKey-$(VERSION).dmg
	cd $(DIST) && shasum -a 256 ViKey-$(VERSION).zip ViKey-$(VERSION).dmg > SHA256SUMS

# Regenerates app/AppIcon.icns from tools/make-icon.swift.
icon:
	mkdir -p build
	swiftc -O tools/make-icon.swift -o build/make-icon
	rm -rf build/AppIcon.iconset
	build/make-icon build/AppIcon.iconset
	iconutil -c icns build/AppIcon.iconset -o app/AppIcon.icns

run: app
	open $(APP)

# Quits a running copy first. A running process keeps the old binary
# mapped, and the event tap stays live until the process exits. The first
# quit Apple Event can show an Automation prompt. SIGTERM is the fallback.
install: app
	@if pgrep -xq ViKey; then \
		osascript -e 'tell application id "dev.vnntsu.vikey" to quit' || pkill -x ViKey || true; \
		for i in 1 2 3 4 5 6 7 8 9 10; do pgrep -xq ViKey || break; sleep 0.5; done; \
		if pgrep -xq ViKey; then echo "ViKey did not quit. Quit it and run make install again." >&2; exit 1; fi; \
	fi
	rm -rf /Applications/ViKey.app
	cp -R $(APP) /Applications/

clean:
	rm -rf build core/target
