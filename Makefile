# Homebrew's rustup is keg-only, so cargo is usually not on PATH.
CARGO  := PATH="/opt/homebrew/opt/rustup/bin:$$PATH" cargo

TARGET := aarch64-unknown-linux-musl
BIN    := target/$(TARGET)/release/ritititi
DISPLAY_BIN := display/target/$(TARGET)/release/ritititi-display
# The Pi, as user@address. Put "HOST := user@address" in local.mk (git-ignored) or pass HOST=… on the
# command line. Use the IP address, not <hostname>.local: the name stops resolving while Soloist runs
# (docs/SPIKE.md).
-include local.mk
HOST   ?=
SSH    := ssh -o ConnectTimeout=8

.PHONY: build test deploy install logs need-host build-display test-display deploy-display

need-host:
	@test -n "$(HOST)" || { echo 'No Pi address. Pass HOST=user@address or put "HOST := user@address" in local.mk.' >&2; exit 1; }

build:            ## cross-compile the static binary for the Pi
	$(CARGO) build --release --target $(TARGET)

test:             ## unit tests on the Mac
	$(CARGO) test

# Copy next to the old binary, then rename: a running executable cannot be overwritten in place.
# try-restart leaves a stopped daemon stopped; it fails if ritititi.service is not installed at all.
deploy: need-host build     ## copy the binary to ~/.local/bin on the Pi and restart the daemon if it runs
	$(SSH) $(HOST) 'mkdir -p ~/.local/bin'
	scp -o ConnectTimeout=8 $(BIN) $(HOST):.local/bin/ritititi.new
	$(SSH) $(HOST) 'mv ~/.local/bin/ritititi.new ~/.local/bin/ritititi && \
		{ systemctl --user try-restart ritititi.service || echo "binary copied; ritititi.service is not installed"; }'

# Run this in your own terminal: install.sh may ask for the sudo password and the Soloist API key.
# On a Pi that is already set up it changes nothing and asks nothing.
# WITH_DISPLAY=1 also builds and installs the cover display for the LED panel.
install: need-host build $(if $(WITH_DISPLAY),build-display)   ## provision the Pi: copy deploy/ and the binary to ~/ritititi-install, run install.sh there
	COPYFILE_DISABLE=1 tar --no-xattrs --no-mac-metadata -cf - -C deploy . -C $(CURDIR)/$(dir $(BIN)) ritititi \
		$(if $(WITH_DISPLAY),-C $(CURDIR)/$(dir $(DISPLAY_BIN)) ritititi-display) | \
		$(SSH) $(HOST) 'rm -rf ritititi-install && mkdir ritititi-install && tar -xf - -C ritititi-install'
	$(SSH) -t $(HOST) 'sh ritititi-install/install.sh'

logs: need-host   ## follow the Soloist and daemon logs on the Pi
	$(SSH) $(HOST) 'journalctl -f -n 50 _SYSTEMD_USER_UNIT=soloist.service + _SYSTEMD_USER_UNIT=ritititi.service'

# ---- ritititi-display: the cover display on the LED panel. Its own package in display/ (GPL-3.0
# binary, docs/DECISIONS.md D29), a system service because the panel driver needs root.

test-display:     ## unit tests of the display program on the Mac
	cd display && $(CARGO) test

build-display:    ## cross-compile the display program for the Pi
	cd display && $(CARGO) build --release --target $(TARGET)

# Asks for the Pi's sudo password in the terminal (-t). Installs or updates the binary and the unit.
deploy-display: need-host build-display   ## install ritititi-display on the Pi and (re)start its service
	scp -o ConnectTimeout=8 $(DISPLAY_BIN) deploy/systemd/ritititi-display.service $(HOST):
	$(SSH) -t $(HOST) 'sudo sh -c "install -m 755 ritititi-display /usr/local/bin/ && \
		install -m 644 ritititi-display.service /etc/systemd/system/ && \
		systemctl daemon-reload && systemctl enable ritititi-display.service && \
		systemctl restart ritititi-display.service" && rm ritititi-display ritititi-display.service'
