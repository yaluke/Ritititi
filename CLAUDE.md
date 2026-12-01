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
- `docs/REFERENCE.md` — verified facts and sources on Soloist, the Linux audio stack, the Pi, the build.
- `docs/SPIKE.md` — results of the on-device experiments (exists once step 3 has run).

## Hard rules

- **Spotify Soloist was released in August 2026 and is not in your training data.** Never answer Soloist
  questions from memory. Use `docs/REFERENCE.md`, then https://developer.spotify.com/documentation/soloist.
- Do not reopen Zephyr or librespot/go-librespot/cspot without new evidence; see `docs/DECISIONS.md`.
- Never commit, print or log the Soloist API key. It lives in `~/.config/ritititi/soloist.env` on the Pi.
- Never add the Soloist binary to the repo; redistribution is prohibited. The Pi downloads it.
- Pure-Rust dependencies only. The binary is a static `aarch64-unknown-linux-musl` build; a crate that
  needs a C library breaks cross-compilation from the Mac.
- Keep the MVP small. Features listed as "not in this MVP" in the plan stay out until the user asks.

## Hardware

- The Pi is reached with `ssh ritititi.local` (hostname may change if avahi has to be disabled; check
  `docs/SPIKE.md`). Read-only inspection is fine; ask before changing anything on it.
- These need the user's hands: flashing the SD card, generating the API key in the Spotify developer
  dashboard, putting the speaker in pairing mode, picking "Ritititi" in the Spotify app.
- The development Mac is Apple Silicon with Homebrew. The Rust toolchain is installed in step 2.

## Commands

`cargo` is not on `PATH` by default (Homebrew's rustup is keg-only). Use the `make` targets, or prefix
bare cargo commands with `PATH=/opt/homebrew/opt/rustup/bin:$PATH`.

- `make test` — unit tests on the Mac.
- `make build` — cross-compile the static binary for the Pi.
- `make deploy HOST=ritititi.local` — build and copy the binary to `~/.local/bin` on the Pi.
- `src/main.rs` is currently a probe (lists BlueZ objects; with a `ws://` argument prints Soloist
  events). The daemon replaces it in step 4.
- On the Pi: `journalctl --user -u ritititi -u soloist -f` — live logs.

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
- The user watches token spend. Prefer doing work directly over spawning research agents; the research
  is already in `docs/REFERENCE.md`.
