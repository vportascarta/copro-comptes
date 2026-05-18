BIN      := copro-comptes
VERSION  := $(shell cargo metadata --no-deps --format-version 1 | python3 -c "import sys,json; print(json.load(sys.stdin)['packages'][0]['version'])")
DIST     := dist

# ── Targets ──────────────────────────────────────────────────────────────────
TARGET_LINUX   := x86_64-unknown-linux-gnu
TARGET_WIN     := x86_64-pc-windows-gnu
TARGET_MAC_X86 := x86_64-apple-darwin
TARGET_MAC_ARM := aarch64-apple-darwin

.PHONY: all linux windows macos macos-arm clean dist setup

all: linux windows macos macos-arm

# ── Setup (run once) ─────────────────────────────────────────────────────────
setup:
# 	@echo "Installing cargo-zigbuild…"
# 	cargo install cargo-zigbuild
# 	@echo "Installing Zig (via pip / already in PATH)…"
# 	pip3 install ziglang --break-system-packages 2>/dev/null || true
	@echo "Adding Rust targets…"
	rustup target add $(TARGET_LINUX) $(TARGET_WIN) $(TARGET_MAC_X86) $(TARGET_MAC_ARM)
	@echo "Setup done. Run 'make all' to build for all platforms."

# ── Per-platform builds ───────────────────────────────────────────────────────
linux:
	cargo build --release --target $(TARGET_LINUX)
	@mkdir -p $(DIST)
	cp target/$(TARGET_LINUX)/release/$(BIN) $(DIST)/$(BIN)-$(VERSION)-linux-x86_64

windows:
	cargo build --release --target $(TARGET_WIN)
	@mkdir -p $(DIST)
	cp target/$(TARGET_WIN)/release/$(BIN).exe $(DIST)/$(BIN)-$(VERSION)-windows-x86_64.exe

# macos:
# 	cargo zigbuild --release --target $(TARGET_MAC_X86)
# 	@mkdir -p $(DIST)
# 	cp target/$(TARGET_MAC_X86)/release/$(BIN) $(DIST)/$(BIN)-$(VERSION)-macos-x86_64

# macos-arm:
# 	cargo zigbuild --release --target $(TARGET_MAC_ARM)
# 	@mkdir -p $(DIST)
# 	cp target/$(TARGET_MAC_ARM)/release/$(BIN) $(DIST)/$(BIN)-$(VERSION)-macos-arm64

# ── Universal macOS binary (fat binary) ──────────────────────────────────────
# macos-universal: macos macos-arm
# 	@mkdir -p $(DIST)
# 	lipo -create -output $(DIST)/$(BIN)-$(VERSION)-macos-universal \
# 		$(DIST)/$(BIN)-$(VERSION)-macos-x86_64 \
# 		$(DIST)/$(BIN)-$(VERSION)-macos-arm64

# ── Cleanup ───────────────────────────────────────────────────────────────────
clean:
	cargo clean
	rm -rf $(DIST)
