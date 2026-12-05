APP      := build/ViKey.app
CORE_LIB := core/target/release/libvikey_core.a
SOURCES  := $(wildcard app/*.swift)
CARGO    ?= cargo

SWIFT_FLAGS := -swift-version 5 -import-objc-header app/Bridging.h
FRAMEWORKS  := -framework Cocoa -framework Carbon -framework SwiftUI -framework ServiceManagement

# Sign with the stable local identity if it exists, else ad hoc.
# tools/make-signing-cert.sh creates the identity. A stable identity keeps
# the Accessibility grant across rebuilds. Override with SIGN_ID=- for CI.
LOCAL_SIGN_ID := ViKey Local Signing
SIGN_ID ?= $(shell security find-identity -p codesigning 2>/dev/null | grep -q '"$(LOCAL_SIGN_ID)"' && echo '$(LOCAL_SIGN_ID)' || echo -)

.PHONY: all core test check app icon run install clean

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
	cp app/AppIcon.icns $(APP)/Contents/Resources/AppIcon.icns
	swiftc -O $(SWIFT_FLAGS) $(SOURCES) $(CORE_LIB) $(FRAMEWORKS) \
		-o $(APP)/Contents/MacOS/ViKey
	codesign --force --sign "$(SIGN_ID)" $(APP)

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
