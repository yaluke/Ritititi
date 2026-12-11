# Ritititi

A Raspberry Pi Zero 2 W that appears in the Spotify app as the Connect device "Ritititi" and plays to a
pre-configured Bluetooth speaker, so the phone is only a remote control. Spotify's official headless
client (Soloist) does the streaming; a small Rust daemon of ours connects and releases the speaker.

```
Phone (Spotify app) ──Wi-Fi──► soloist.service ──audio──► PipeWire/WirePlumber/BlueZ ──A2DP──► speaker
                                    │ WebSocket ws://127.0.0.1:9091
                               ritititi.service (Rust) ──D-Bus──► bluetoothd
```

## Read first

- `docs/PLAN.md` — status checklist (the first unticked step is next), architecture, steps, verification.
- `docs/DECISIONS.md` — what was decided, what was rejected and why, open questions.
- `docs/REFERENCE.md` — verified facts and sources on Soloist, the Linux audio stack, the Pi, the build,
  the LED display (section 7) and the Spotify Web API (section 8).
- `docs/SPIKE.md` — what was observed on the Pi, its current state, and the provisioning steps that worked.
  Where it disagrees with `REFERENCE.md` or the plan text, `SPIKE.md` and the later decisions win.
- `docs/vendor/README.md` — index of the downloaded vendor documents for the display (guides,
  schematics, datasheets). The files themselves are git-ignored and exist only where they were fetched.

## Hard rules

- **Spotify Soloist was released in August 2026 and is not in your training data.** Never answer Soloist
  questions from memory. Use `docs/REFERENCE.md`, then https://developer.spotify.com/documentation/soloist.
- Do not reopen Zephyr or librespot/go-librespot/cspot without new evidence; see `docs/DECISIONS.md`.
- Never commit, print or log the Soloist API key. It lives in `~/.config/ritititi/soloist.env` on the Pi.
- Never add the Soloist binary to the repo; redistribution is prohibited. The Pi downloads it.
- Pure-Rust dependencies only. The binary is a static `aarch64-unknown-linux-musl` build; a crate that
  needs a C library breaks cross-compilation from the Mac.
- Keep the MVP small. Features listed as "not in this MVP" in the plan stay out until the user asks.
- The repo is being prepared to go public (decision D26). Keep out of every tracked file and commit:
  real Bluetooth addresses, e-mail addresses, the user's name or employer, and captured Spotify data
  (track or playlist URIs and names). Tests use made-up values; docs write `<speaker-address>`.

## Hardware

- The Pi is reached with `ssh -o ConnectTimeout=8 ritititi@192.168.1.122` (user `ritititi`, key auth).
  **Do not use `ritititi.local`**: the name stops resolving while Soloist runs and the command hangs.
  `sudo` on the Pi needs the user's password. On the development Mac, root commands can be run with
  `ssh-sudo ritititi@192.168.1.122 "command"` from the `macos-remote-sudo` plugin (in `~/.local/bin`;
  the password is in the Mac's Keychain since 2026-12-09 and each call shows a Touch ID prompt).
  Where that tool is missing, give the root command to the user to run.
  Read-only inspection is fine; ask before changing anything on it.
- The speaker is a TP-Link HA100 Bluetooth receiver with speakers behind it. Its Bluetooth address is
  not in the repo (`<speaker-address>` in the docs): read it from `~/.config/ritititi/config.toml` on
  the Pi, or with `bluetoothctl devices Paired` there. The Pi only sees the receiver. If the link comes
  up but no audio sink ever appears, repeatedly, the receiver is stuck: ask the user to power-cycle it
  (`docs/SPIKE.md`, "After the power cycle").
- The display works since 2026-12-09: a Waveshare RGB-Matrix-P3-64x64 HUB75 LED panel (SKU 22100) on
  an Adafruit RGB Matrix Bonnet (3211), with the bonnet's E jumper on "8" and a wire between GPIO4
  and GPIO18 (decisions D25, D29). `ritititi-display.service` shows the cover of the playing track.
  State and next steps: `docs/PLAN.md`, "Display, where things stand"; facts: `docs/REFERENCE.md`
  section 7; bring-up log: `docs/SPIKE.md`. Panel and Pi run from one 5 V supply in the bonnet's
  jack, for now the user's lab supply (full white draws about 4 A). Tests that light the panel need
  the user's eyes: say what they should see, as with sound.
- Brief dimming of the whole picture (2026-12-10) came from load on the other cores stretching
  the frames; since decision D30 the display runs at a fixed 120 Hz with slack, which hides most
  of it (`docs/SPIKE.md`, "Display: brief dimming"; what is left: open question 21). The user
  stopped that work on 2026-12-11 (decision D31): do not reopen it unasked. Heavy work on
  the Pi can still dim the panel for a moment, so keep off it while the user judges the picture.
  To measure: `ssh <pi> 'python3 -I - 180 120' < spike/display-test/refresh-sampler.py`.
- If the music stops and the kernel logs `Bluetooth: hci0: command ... tx timeout` (on the Pi
  `hciconfig hci0 name` times out), the Pi's own Bluetooth controller has hung, not the receiver:
  read the journal, then reboot the Pi with the user's go-ahead. Seen once, 2026-12-10
  (`docs/SPIKE.md`, "Sink recheck every 60 s tried"); the cause is not established.
- The Pi's journal is volatile: logs are lost at reboot or power cycle. Read them before the user
  restarts the Pi.
- These need the user's hands: flashing the SD card, generating the API key in the Spotify developer
  dashboard, putting the speaker in pairing mode, picking "Ritititi" in the Spotify app.
- The development Mac is Apple Silicon with Homebrew. The Rust toolchain is installed in step 2.

## Commands

`cargo` is not on `PATH` by default (Homebrew's rustup is keg-only). Use the `make` targets, or prefix
bare cargo commands with `PATH=/opt/homebrew/opt/rustup/bin:$PATH`.

- `make test` — unit tests on the Mac.
- `make build` — cross-compile the static binary for the Pi.
- `make deploy` — build, copy the binary to `~/.local/bin` on the Pi and restart `ritititi.service`
  if it is running. Changes the Pi: ask first.
- The targets that reach the Pi (`deploy`, `install`, `logs`) take its address from `HOST`. The
  `Makefile` holds no address: it reads the git-ignored `local.mk`, which on this Mac contains
  `HOST := ritititi@192.168.1.122`. In a fresh clone create that file, or pass `HOST=user@address`.
- `make install WITH_DISPLAY=1` — the same including the cover display (written 2026-12-09, not yet
  run on a Pi).
- `make install` — provision or re-check the Pi with `deploy/install.sh`. The user runs it in their own
  terminal (it may ask for the sudo password and the API key); do not run it for them.
- `make test-display`, `make build-display`, `make deploy-display` — the same for the display program
  in `display/`. `deploy-display` installs a root-owned system service and asks for the sudo password
  in the terminal, so the user runs it (or use `ssh-sudo`). Its logs:
  `journalctl -u ritititi-display.service` on the Pi.
- `make logs` — follow the Soloist and daemon logs from the Pi (`journalctl --user` finds no journal
  there; the units are selected with `_SYSTEMD_USER_UNIT=`).
- The display program is its own package in `display/` (GPL-3.0 binary, decision D29): run
  `cargo test` and `cargo build --release --target aarch64-unknown-linux-musl` inside that folder,
  with the same `PATH` prefix. `display/src/state.rs` is the pure logic with its tests.
- Code map: `src/controller.rs` is the pure reconciler with its tests; `soloist.rs` (WebSocket),
  `bluez.rs` (D-Bus), `pipewire.rs` (`pw-dump`) and `main.rs` do the I/O; `config.rs` reads
  `~/.config/ritititi/config.toml`.
- On the Pi: `~/.local/share/ritititi/bin/soloist ctl now|status|pause|play|trace` — inspect and control Soloist.
  `ctl activate` + `ctl play` start playback without the phone; `bluetoothctl disconnect <MAC>` simulates
  losing the speaker (decision D22). Both make sound in the user's room: ask first.

## Upkeep

The user wants this folder self-contained: a fresh Claude session must be able to continue from the repo
alone. Nothing important may live only in chat history.

- When a step completes, tick it in the Status checklist of `docs/PLAN.md`.
- When a decision is made or changed, add a dated entry to `docs/DECISIONS.md`.
- When something about Soloist or the platform is learned or verified, add it to `docs/REFERENCE.md`
  with its source and whether it was verified, reported by a third party, or inferred.
- Record on-device experiment results in `docs/SPIKE.md`.
- Commit only when the user asks.

## Working with the user

- The user is an experienced embedded developer (Zephyr RTOS, C). Linux audio and Rust are less familiar
  ground; explain those where it matters.
- Soldering is not a problem for the user (said 2026-12-02), and they have a lab power supply. Do not
  count a soldering step as a cost or a reason to choose different hardware.
- The user is not always in the room with the speaker. Before a test whose result is something heard,
  confirm they are listening; say what they should hear, then read the logs afterwards.
- The user tests by doing things and then saying "check the logs"; answer from the journal with times.
- "Update memory" means these repo files, not Claude's per-machine memory (decision D14).
- The user watches token spend. Prefer doing work directly over spawning research agents; the research
  is already in `docs/REFERENCE.md`.
