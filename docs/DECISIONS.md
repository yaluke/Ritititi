# Decisions

Dated log. Each entry: the choice, what was rejected, why. Evidence and links are in `REFERENCE.md`.
Add new entries at the end; when a decision changes, add a new entry that supersedes the old one.

## 2026-12-01 — planning session

### D1. Linux on the Pi Zero 2 W, not Zephyr RTOS

- **Choice:** Raspberry Pi OS Lite 64-bit, Debian 13 "Trixie".
- **Rejected:** Zephyr on the Pi Zero 2 W (the user's original idea); Zephyr on other hardware.
- **Why:** Zephyr's Zero 2 W port has no Wi-Fi, Bluetooth, USB or audio drivers and is single-core.
  More fundamentally, no Spotify client can run on Zephyr (see D2). Trixie specifically because the
  Soloist aarch64 build needs glibc ≥ 2.38 and is tested on Trixie.
- **Later:** Zephyr may return as a companion microcontroller for a display, LEDs or buttons.

### D2. Spotify Soloist, not an open-source Connect client

- **Choice:** Spotify's official closed-source headless client, Soloist.
- **Rejected:** librespot, go-librespot, cspot.
- **Why:** Spotify refuses audio decryption keys to these clients ("audio key error"). librespot's
  README says no workaround exists; by 2026-11-28 even a ten-year-old account was reported failing and
  a maintainer expects the rest to follow. go-librespot closed its issue as "not planned, spotify-side".
  cspot has had no commits since July 2024.
- **Cost accepted:** closed binary, API key from a Premium account, builds expire after 90 days, no
  redistribution, Linux/macOS/Windows only.

### D3. One Spotify device, one pre-configured speaker

- **Choice:** a single device named "Ritititi"; the speaker comes from the config file. The config holds
  a `[[speaker]]` list but the MVP uses the first entry.
- **Rejected for now:** one Spotify device per speaker (one Soloist process each; undocumented whether
  one API key allows it); a web or CLI speaker picker.
- **Why:** the user's words: "At the beginning I want to have pre-configured speaker in the device and
  spotify should see Ritititi as an output (later we will add some configuration on the display)."

### D4. Rust for the glue daemon

- **Rejected:** Python (heavier at runtime, weaker for later real-time visualisation), Go (weaker
  multimedia ecosystem), C/C++ (most code for the same result).
- **Why:** single static binary, low RAM on a 512 MB board, good async/D-Bus/audio libraries. User's choice.

### D5. Soloist runs as its own systemd user unit

- **Rejected:** the daemon spawning and supervising Soloist as a child process.
- **Why:** systemd already does restart and backoff; the daemon can be redeployed without stopping
  music; less Rust code. The daemon needs WebSocket reconnect logic either way.
- **Consequence:** device name and API key go in `~/.config/ritititi/soloist.env`, not in `config.toml`.

### D6. Audio stack as user services with lingering

- **Choice:** PipeWire + WirePlumber + BlueZ under the normal login user, `loginctl enable-linger`.
  WirePlumber drop-in: seat monitoring disabled (mandatory when headless), ALSA monitor disabled,
  `bluez5.roles = [ a2dp_source ]`, `bluez5.codecs = [ sbc ]`.
- **Rejected:** system-wide PipeWire; disabling HDMI audio in `config.txt` (kept only as optional backup,
  since `monitor.alsa = disabled` needs no reboot and survives adding an HDMI display).
- **Why:** Soloist needs PipeWire or PulseAudio; its native PipeWire backend is preferred because the
  PulseAudio backend has an open "next track silent" bug. `a2dp_source` only, so phones cannot use the
  Pi as a speaker or headset. SBC only, for the least airtime on the shared radio.

### D7. Bluetooth control through zbus, not `bluer`

- **Why:** `bluer` pulls in libdbus (C), which complicates cross-compiling. zbus is pure Rust. Only the
  `org.bluez.Device1` proxy needs writing.

### D8. "Speaker ready" means the PipeWire sink node exists

- **Choice:** poll `pw-dump` for a node with `api.bluez5.address` = speaker MAC and
  `media.class` = `Audio/Sink`. Use `Device1.Connected` changes to detect disconnects.
- **Rejected:** watching BlueZ `MediaTransport1`; `Device1.ServicesResolved`; `Connect()` returning.
- **Why:** the transport object appears before WirePlumber has created the sink, and `Connect()`
  succeeds if any one profile connects, so neither proves audio can flow.

### D9. Level-triggered reconciler

- **Choice:** rules re-evaluated on every input, all gated on `is_active`; the controller is a pure
  function `(state, event) → (state, actions)`.
- **Rejected:** edge-triggered "connect when the device becomes active".
- **Why:** after an idle disconnect the device is still active, so pressing play would otherwise play
  into nothing. `playing` with `is_active: false` means the account is playing somewhere else.

### D10. Pair the speaker once with `bluetoothctl`

- **Rejected for the MVP:** our own `scan` / `pair` subcommands and a BlueZ pairing agent.
- **Why:** pairing happens once; `bluetoothctl` (pair, **trust**, connect) is enough. Trust matters so
  speakers that reconnect on power-on are accepted.

### D11. Static musl build, linked with rust-lld

- **Choice:** target `aarch64-unknown-linux-musl`, pure-Rust crates, `linker = "rust-lld"`.
- **Fallback:** `zig` + `cargo-zigbuild` if linking fails or a C dependency appears.
- **Why:** no glibc coupling, no cross toolchain to install on the Mac.

### D12. Soloist updates by timer

- **Choice:** `soloist-update.sh` (curl + tar) run weekly with `Persistent=true` and at boot; the old
  binary is kept for rollback; `soloist.service` uses `RestartPreventExitStatus=10`.
- **Rejected:** the daemon handling exit code 10 itself; HTTP/TLS code in the Rust binary.
- **Why:** builds expire 90 days after their build date. No checksums are published, so HTTPS from
  Spotify's CDN is the only trust anchor.

### D13. Spike on the Pi before writing the daemon

- **Why:** several design points depend on undocumented Soloist behaviour (see open questions).
  `deploy/install.sh` is written afterwards, from the commands that worked.

### D14. Self-contained project folder

- **Choice:** plan, decisions and reference facts live in the repo (`CLAUDE.md`, `docs/`), so a fresh
  Claude session can continue without chat history. User's explicit requirement.

## Open questions (to be settled in the step 3 spike)

Record the answers here as new dated entries, with the evidence in `SPIKE.md`.

1. **Routing when no sink exists.** A brand-new stream with zero sinks gets WirePlumber error
   "no target node available"; Soloist's reaction is undocumented. Try in order, keep the first that works:
   plain default sink → `PIPEWIRE_PROPS={ node.linger = true }` on the Soloist unit → a static
   `libpipewire-module-loopback` sink passed as `--pipewire-device`.
2. **Pause/play gating.** Is audio lost while the speaker connects? If an unlinked stream simply waits,
   no gating is needed. If added: resume only if we paused, and it is still paused and active.
3. **avahi.** Does "Ritititi" appear in Spotify while `avahi-daemon` holds UDP 5353? If avahi must go,
   `ritititi.local` stops resolving and the Pi needs a reserved DHCP address.
4. **Volume.** Does `node.stream.default-playback-volume` keep first play away from 100 %? Fallback:
   `set_volume` over the WebSocket after activation (reported to be overridden ~90 ms after `playing`).
5. **Radio coexistence.** Is A2DP clean over 30–60 minutes with Wi-Fi traffic on the shared 2.4 GHz
   radio? Mitigations in order: Wi-Fi power save off, 20 MHz channel, USB Bluetooth dongle.
6. **Footprint.** RAM per process on the 512 MB board.

## 2026-12-01 — results of the Pi spike (evidence in `SPIKE.md`)

### D15. Routing: plain default sink

- **Choice:** Soloist started without `--pipewire-device`; the speaker is the only real sink.
- **Why:** observed that the stream follows the default sink in both directions. When the speaker is
  absent WirePlumber provides a "Dummy Output" sink, so the "no target node" error never occurs.
- **Closes** open question 1. `node.linger` and the loopback sink are not needed.

### D16. Pause/play gating is required

- **Choice:** when Ritititi is active and playing but the speaker sink is absent, the daemon sends
  `pause`, connects the speaker, and sends `play` once the sink exists. It resumes only if it paused
  itself and the state is still paused and active.
- **Why:** observed that Soloist keeps playing into the dummy sink with no event; audio is lost silently.
- **Closes** open question 2 and supersedes the "gating only if needed" note in D9.

### D17. avahi stays; volume via WirePlumber

- avahi and Soloist's own mDNS coexist; discovery works. `ritititi.local` keeps resolving. Closes question 3.
- `node.stream.default-playback-volume = 0.064` gave a 40 % first-play volume. No `set_volume` needed.
  Closes question 4.

### D18. `rfkill unblock bluetooth` is part of provisioning

- The stock image soft-blocks Bluetooth. `install.sh` must unblock it (root).

Still open: question 5 (radio coexistence over a long session) and reboot persistence.

### D19. Address the Pi by IP, not by `ritititi.local` (corrects D17)

- **Observed:** while Soloist runs, `ritititi.local` does not resolve from the Mac; it resolves again when
  Soloist stops. Spotify discovery itself is unaffected, and avahi stays installed.
- **Choice:** use `ritititi@192.168.1.122` for SSH and in the `Makefile`; the user should reserve that
  address in the router. Not pursued: stopping avahi (would not bring the name back) or working around
  Soloist's mDNS responder.
