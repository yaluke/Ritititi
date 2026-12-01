# Homebrew's rustup is keg-only, so cargo is usually not on PATH.
CARGO  := PATH="/opt/homebrew/opt/rustup/bin:$$PATH" cargo

TARGET := aarch64-unknown-linux-musl
BIN    := target/$(TARGET)/release/ritititi
HOST   ?= ritititi.local

.PHONY: build test deploy

build:            ## cross-compile the static binary for the Pi
	$(CARGO) build --release --target $(TARGET)

test:             ## unit tests on the Mac
	$(CARGO) test

deploy: build     ## copy the binary to the Pi (asks nothing, changes ~/.local/bin on the Pi)
	ssh $(HOST) 'mkdir -p ~/.local/bin'
	scp $(BIN) $(HOST):.local/bin/ritititi
