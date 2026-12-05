APP      := build/ViKey.app
CORE_LIB := core/target/release/libvikey_core.a
SOURCES  := $(wildcard app/*.swift)

.PHONY: all core test app icon run install clean

all: app

core:
	cargo build --release --manifest-path core/Cargo.toml

test:
	cargo test --manifest-path core/Cargo.toml

app: core
	mkdir -p $(APP)/Contents/MacOS $(APP)/Contents/Resources
	cp app/Info.plist $(APP)/Contents/Info.plist
	cp app/AppIcon.icns $(APP)/Contents/Resources/AppIcon.icns
	swiftc -O -swift-version 5 -import-objc-header app/Bridging.h \
		$(SOURCES) $(CORE_LIB) -framework Cocoa -framework Carbon \
		-o $(APP)/Contents/MacOS/ViKey
	codesign --force --sign - $(APP)

# Regenerates app/AppIcon.icns from tools/make-icon.swift.
icon:
	mkdir -p build
	swiftc -O tools/make-icon.swift -o build/make-icon
	rm -rf build/AppIcon.iconset
	build/make-icon build/AppIcon.iconset
	iconutil -c icns build/AppIcon.iconset -o app/AppIcon.icns

run: app
	open $(APP)

install: app
	rm -rf /Applications/ViKey.app
	cp -R $(APP) /Applications/

clean:
	rm -rf build core/target
