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

## 2026-12-01 — writing the daemon (step 4; on-device results in `SPIKE.md`)

### D20. Daemon shape: three tasks, polled speaker state, plain logging

- **Choice:** one thread (tokio current-thread). A WebSocket task, a speaker poller and a 1 s tick feed
  events to the pure reconciler in `controller.rs`; `main.rs` carries out the actions.
- **Speaker state is polled once per second**, not subscribed to: `Device1.Connected` is read over D-Bus
  with the proxy's property cache off, and `pw-dump` runs only while the link is up (every tick until the
  sink shows, every 5 s afterwards). A failed `pw-dump` keeps the previous answer.
  **Rejected:** `PropertiesChanged` subscription and `pw-dump -m`. Why: polling has no state to go stale
  when bluetoothd or PipeWire restart, and costs little (daemon RSS 2.7 MB). Price: a lost link is noticed
  up to 1 s late.
- **The device path is fixed** to `/org/bluez/hci0/dev_<MAC>`; no ObjectManager lookup. The Pi has one adapter.
- **Logging is `eprintln!` to the journal**, not `tracing`. A state line is printed whenever the summary
  changes, plus one line per command sent. Two fewer crates; revisit if log levels are ever needed.
- Crates added: `serde`, `serde_json`, `toml` (1.x, features `parse` + `serde`). All pure Rust.

### D21. Reconciler details beyond the five plan rules

- **One connect window** (`connect_timeout_s`) for first connect and for reconnect after a mid-track loss.
  Supersedes "a shorter window" in plan rule 3: switching a speaker off and on takes longer than a short
  window, and playback is already paused, so nothing is lost by waiting.
- **Resume waits 1 s after the sink appears** (`SETTLE_MS`), so WirePlumber has moved the stream off the
  dummy sink. Observed: `play` goes out about 2 s after the sink shows; no measurement yet of whether a
  shorter delay clips audio.
- **`pause` is re-sent** if Soloist still reports playing 2 s later; a `play` pressed by the user during
  the connect window is paused again at once.
- **After the window expires** the daemon sends `deactivate` (and `Disconnect()` if a link or a pending
  `Connect()` exists) and ignores that playback until it stops, so it cannot loop. The next `playing`
  while active starts a fresh window.
- **Nothing is decided until the first speaker poll**, so restarting the daemon never pauses music.
- `Connect()` is called only while the link is down; "connected but no sink yet" just waits for the window.
- **Known limit:** if the user presses pause during the connect window, the daemon cannot tell it from
  its own pause and resumes when the speaker is ready. Accepted for the MVP.
- **Known limit:** the daemon does not remember that it paused across its own restart; the user presses play.

### D22. `soloist ctl activate` is the test hook

- `soloist ctl activate` then `ctl play` on the Pi makes Ritititi the active device with no phone, and
  `bluetoothctl disconnect <MAC>` simulates losing the speaker. This is how the daemon was tested over SSH.

### D23. Updater and provisioning (step 5; refines D12)

- **Check cheaply with `If-Modified-Since`.** The script keeps an empty file `soloist.stamp` whose
  modification time is the server's `Last-Modified` of the installed build (`curl --remote-time`, then
  `touch -r`) and sends it back with `curl --time-cond`, so a check with nothing new is a 304 with no
  body (1 s) instead of a 13 MB download (11 s). The stamp is written only after the build it belongs
  to is installed (or found identical by `--version`).
  **Rejected after trying it on the Pi:** the ETag (`--etag-compare`). The CDN sends an `ETag` but
  ignores `If-None-Match` and returns the whole file.
- **Never interrupt music.** If Soloist reports `playing` or `buffering` (`soloist ctl now --json`) the
  run does nothing, before the download and again before the swap. A paused Soloist is restarted.
- **Expiry is handled by `OnFailure=soloist-update.service`** in `soloist.service`. Exit code 10 is
  excluded from `Restart=`, so the unit fails and systemd starts the updater. When the unit is failed or
  the binary is missing, the script ignores the stamp and the playing check. If the server's build is the
  one already installed, it does not restart anything, so a build that is expired on the server too
  cannot cause a loop.
- **Swap and rollback.** Download and unpack next to the target (not `/tmp`, which is RAM on the Pi),
  require `soloist --version` to run, keep the old binary as `soloist.old` (hard link), rename the new
  one into place, restart, and after 15 s roll back if the unit is not active and it was before.
- **Timer:** `OnStartupSec=3min` plus `OnCalendar=Mon 04:00`. **No `Persistent=true`** (D12 had it): the
  boot run already covers a weekly run missed while powered off.
- **`install.sh` runs on the Pi** as the login user, from a copy of `deploy/` plus the binary that
  `make install` puts in `~/ritititi-install`. Every step checks before changing; root steps go through
  `sudo` and are skipped when done, so on a provisioned Pi it needs no password. It reads the API key
  without echo, writes `soloist.env` with mode 600, and never restarts a running Soloist.
- **Two passes on a new system:** pass 1 installs and asks for a reboot; the user pairs the speaker with
  `bluetoothctl` (D10 stands); pass 2 writes `config.toml` from the single paired device (or `SPEAKER=`)
  and starts the daemon. Without a paired speaker the daemon is not started.
- **Rejected:** driving provisioning from the Mac over SSH step by step (sudo needs a terminal anyway);
  pairing inside the script (not in the MVP).

### D24. A link without a sink is dropped after 8 s (changes D21)

- **Observed after a reboot** (`SPIKE.md`): the HA100 reconnected by itself, BlueZ reported
  `Connected`, A2DP setup timed out and no sink ever appeared. D21's rule "connected but no sink just
  waits for the window" then holds playback paused until the window expires.
- **Choice:** while playback is wanted, a link that has been up for `SINK_GRACE_MS` = 8 s with no sink
  gets `Disconnect()`; once the poll sees the link down, the usual `Connect()` follows. Not while our own
  `Connect()` is still in flight. A fresh `Connect()` from our side has produced a sink within 0.5 s in
  every test so far.
- **Rejected for now:** calling `Connect()` on the half-open link (may well work and would be faster,
  but is untested; disconnect-then-connect is the path already known to work).
- Status: unit-tested and deployed on 2026-12-01 at 22:48 (daemon restarted while playing, no pause).
  Never yet exercised by a real half-open link. On the evening it was written the HA100 was in a state
  where fresh `Connect()` calls also produced no sink until the receiver was power-cycled, so this rule
  would not have cured that; it only gets more attempts into the 30 s window.

## Open questions after step 5

7. **Give playback back, or stay paused, when the speaker never comes up?** Today the daemon sends
   `deactivate` after `connect_timeout_s` (plan rule 2). During the evening tests this looked to the user
   like "cannot switch to Ritititi" when the HA100 was not answering. The alternative offered on
   2026-12-01, not decided: stay paused on Ritititi and keep trying. Ask the user before changing it.
8. **Was another device holding the HA100** on the evening of 2026-12-01 (`SPIKE.md` "After the power
   cycle")? Asked twice, not answered. If yes, any device paired with the HA100 can take it whenever
   the Pi lets go, including after the idle release.

## 2026-12-02 — display

### D25. Display: Waveshare 64×64 HUB75 panel on an Adafruit RGB Matrix Bonnet, driven from the Pi's GPIO

- **Request (user):** "low res (64x64 pixels) display with big RGB leds (from 2x2 mm to 4x4 mm)".
- **Choice:** Waveshare RGB-Matrix-P3-64x64 (SKU 22100; 3 mm pitch, 192×192 mm) on an Adafruit RGB
  Matrix Bonnet (product 3211) plugged onto the Pi Zero 2 W. **Ordered by the user on 2026-12-02.**
  Facts and sources: `REFERENCE.md` section 7.
- **Why this set:** it is what the user found purchasable. Claude had recommended a companion
  microcontroller (Pimoroni Interstate 75 W) to keep the refresh timing off the Pi; the user reported
  that board deprecated and not purchasable.
- **Power:** planned as one 5 V supply of 4 A or more in the bonnet's DC jack, feeding the panel and,
  through the bonnet's 1 A diode, the Pi. The Pi's existing USB supply is the fallback.
  **No supply was ordered:** the user powers the panel from a lab power supply until the real
  parameters are confirmed (question 14), then picks a fixed one. The Zero 2 W already has its 40-pin
  header soldered (user, 2026-12-02).
- **Costs accepted, all untested here:** the driver must start as root (`/dev/mem`), so the display
  will be a second, root-started service next to the unprivileged `ritititi.service`; a refresh thread
  busy-waits at real-time priority on one core; the bonnet needs a solder bridge for address E and,
  for flicker-free output, a GPIO4–GPIO18 wire plus `dtparam=audio=off`.
- **Software is not chosen yet.** Candidates: the pure-Rust crate `rpi-led-panel` (fits the musl build;
  GPL-3.0; "mostly untested"), or hzeller's C++ library built on the Pi as a separate process.
- **Rejected or parked:**
  - Companion MCU: board not purchasable. Stays the fallback if display refresh and Bluetooth audio
    cannot share the Pi; other boards were not researched. D1's "Zephyr may return as a companion
    microcontroller for a display" is not ruled out by this.
  - Adafruit Triple LED Matrix Bonnet (6358): uses every GPIO and has no power input.
  - Divoom Pixoo-64: frames would travel over the Pi's shared 2.4 GHz radio; closed firmware.
  - Other pitches: P2 and P2.5 exist at Kamami; no single 4 mm 64×64 panel was found.
- **Nothing is implemented.** The user's words: "don't implement anything yet - let's wait for
  delivery". Next is `PLAN.md` step 6.

## Open questions for the display (step 6)

9. **Address E jumper** on the bonnet: pad "8" or "16" for the Waveshare panel? **Answered from the
   documents on 2026-12-09: "8".** Waveshare's pinout shows E on pin 8 and ground on pin 16, and the
   bonnet's schematic shows what each pad does (`REFERENCE.md` section 7). **Confirmed on the
   hardware on 2026-12-09:** all address lines work with the jumper on "8" (`SPIKE.md`).
10. Does the panel need an `FM6126`/`FM6127` init sequence? [I] Probably not: Waveshare's own example
    uses the plain HUB75 type for its 64×64 panels (2026-12-09). The driver chips are still unknown.
    **Answered on 2026-12-09: no.** The panel shows a correct picture without one.
11. Does `rpi-led-panel` work on the Zero 2 W? At what slowdown and refresh rate? **2026-12-09: the
    driver starts and runs** (97–99 Hz with the defaults, `SPIKE.md`) **and the picture is
    correct.** Open: single LEDs blink in a gradient; the refresh rate is at the flicker limit.
12. Is the GPIO4–GPIO18 wire needed? The user judges flicker by eye. **Answered on 2026-12-09: yes.**
    With software pulses single LEDs blinked at every setting, also with `isolcpus=3`; with the wire,
    `AdafruitHatPwm`, slowdown 2 and `snd_bcm2835` blacklisted the user sees no blinking (`SPIKE.md`).
13. **Do display refresh and Bluetooth audio disturb each other?** Is `isolcpus=3` needed?
    **Answered on 2026-12-09: no and no.** Two-minute runs with music, with and without the reserved
    core: no dropouts heard, panel steady, nothing in the logs (`SPIKE.md`). Short runs only; a long
    soak is still open. **Revised on 2026-12-10:** they do disturb the picture after all, see
    question 21; the short runs were judged by eye and missed it. Audio is not affected.
14. Does one 5 V supply through the bonnet keep the Pi out of undervoltage (`vcgencmd get_throttled`)?
    What does the panel draw at the chosen brightness? Known since 2026-12-09 from the schematic: the
    Pi is fed through a Schottky diode (about 0.3 V lower than the jack), and jack and Pi micro-USB
    may be connected at the same time. Whether 4.7 V is enough is still for the bench.
    **Answered on 2026-12-09:** yes, no undervoltage up to full white at 100 % on one 5.0 V supply.
    Draw (lab supply, user's readings): about 0.2 A dark, 0.4 A with a picture at 30 %, **about 4 A
    at full white, 100 %**. [I] A fixed 5 V supply should be rated above 4 A if full brightness is
    ever used; at the display's default of 40 % (51 % since D30, the same light) with cover art the draw stays around 1 A or less
    (estimated, not measured). The supply has not been chosen.
15. Is GPL-3.0 acceptable for the daemon, or should the display be a separate binary? The repo is MIT
    since 2026-12-05 (D27). [I] Linking the GPL-3.0 crate `rpi-led-panel` into the daemon would put
    the distributed binary under GPL-3.0; a separate display binary keeps the daemon MIT. Ask the user.
16. **What does the display show first:** cover art, track text, a visualisation, the speaker picker
    (D3)? Asked on 2026-12-02, not answered.
17. Does `play` with a URI work while Soloist is not the active device, or must `activate` be sent
    first? Not documented. Test on the Pi (it makes sound: ask first).
18. How are buttons and a rotary encoder read? Candidates, recalled from memory and not verified: the
    kernel's `gpio-key` and `rotary-encoder` overlays (debounced input events; a root edit of
    `config.txt`), or the GPIO character device. Either must be readable from pure Rust, and must not
    clash with the display driver, which writes the GPIO registers directly through `/dev/mem`.
19. Playlist list: the daemon's own history plus presets in the config file (Claude's suggestion), or
    the Spotify Web API with its browser authorisation every six months? The user has not chosen.
20. Lyrics: does the user want them given the 64×64 limit (about ten characters per row, estimated)?
    If yes, confirm LRCLIB's terms and whether it needs a key before building on it.
21. **How to remove the brief dimming of the picture** (user, 2026-12-10). Cause and numbers:
    `SPIKE.md`, "Display: brief dimming". Options, in Claude's order of preference. (a) is
    installed; **the user stopped the work there on 2026-12-11 (D31)**, so the others are ideas,
    not plans:
    - (a) **Fixed refresh rate with slack**, in `display/src/panel.rs` only. **Installed on
      2026-12-10 with the user's go-ahead: decision D30.** The fallback, not tried: 11 bits at a
      fixed 85 Hz (18 % slack).
    - (b) **Stop starting `pw-dump` every 5 s** in the daemon: recheck the sink far less often, or
      use the long-running `pw-dump -m` that D20 rejected, or ask BlueZ over D-Bus for the
      audio transport instead (no process; whether that tracks the PipeWire sink is unverified).
      Changes how fast a sink that vanishes under a live link is noticed, so it changes D20 and
      needs a test with sound. **Since D30 this is the main rest:** 50 of the 53 late frame
      starts in five minutes came from `pw-dump` (`SPIKE.md`). **Tried on 2026-12-10, 23:10
      (60 s, with one early look after 5 s; user: "go ahead") and taken back at 23:14 at the
      user's request**, because the music stopped: the Pi's Bluetooth controller hung about a
      minute later. Whether the change had any part in that is not established (`SPIKE.md`). The
      code is kept as `spike/sink-recheck-60s.patch` (`git apply`), with its five unit tests.
    - (e) **More slack** (after D30): 100 Hz instead of 120 gives 4.7 ms instead of 3.0 ms of
      slack and would have hidden about 44 of those 53 events (36 under 1 ms and most of the 10
      of 1–2 ms); full brightness then gives 47 % of the original light (calculated). Or 9 bit
      planes (plane time 32 ns): work about 3.2 ms per frame (calculated), full brightness 28 %.
    - (f) **A companion microcontroller drives the panel** (user's idea, 2026-12-10: "for example
      RPi Pico"; it is the fallback already named in D25, and D1 left Zephyr open for it). The Pi
      would only send the 12 kB picture, over USB serial or UART/SPI. Removes the cause for good:
      no Linux in the refresh timing; also frees core 3 (the refresh thread uses 64 % of it) and
      the Pi side needs no root, no GPL driver, no sound blacklist and no GPIO4–GPIO18 wire.
      Costs: a Pico, wiring to the HUB75 ribbon, and firmware to write and maintain. Waveshare
      documents this panel wired straight to a Pico (`docs/vendor/waveshare-22100/wiki.md`,
      "Working With Pico") and has a Pico-SDK example with a 64×64 profile. [I], recalled and not
      verified: the RP2040's PIO can time the panel in hardware; 3.3 V signals without level
      shifters are enough for this panel. Not decided.
    - (c) `isolcpus=3` (with `nohz_full`, `rcu_nocbs`, `irqaffinity`). Expected to help little,
      because the dips come also when nothing else runs on core 3; cheap to measure now that the
      sampler exists.
    - (d) hzeller's patched kernel that keeps peripheral interrupts off cores 2 and 3. A custom
      kernel to maintain; last resort.

## 2026-12-09 — display hardware arrived

### D28. Vendor documentation is kept in `docs/vendor/`, outside git

- **Request (user):** links to the Adafruit bonnet guide and the Waveshare panel page, "check the
  internet for more documentation and download it to the local doc folder".
- **Choice:** the copies are in `docs/vendor/`, one folder per source. `.gitignore` excludes the
  folder except `docs/vendor/README.md`, the index with every file's source URL.
- **Why not tracked:** the repo is public (D26) and MIT (D27). The guides, datasheets, photos and
  page texts belong to Adafruit, Waveshare and the chip makers; only some of them carry a licence
  that allows redistribution (Adafruit's PCB files are CC BY-SA, hzeller's files GPL-2.0).
  **Claude chose this; the user did not ask for it and may decide to track the files.**
- **Consequence for "self-contained" (D14):** a fresh clone has the index but not the files. What
  matters from them is written into `REFERENCE.md` section 7, and any file can be fetched again.
- Nothing was changed on the Pi and no code was written.

### D29. The display is a separate program, `ritititi-display`, and shows the cover and nothing more

- **Decided by the user on 2026-12-09:** "let's go into separate display program; first, let's show
  cover art and nothing more". This answers questions 15 and 16.
- **Shape (Claude's design):** its own Cargo package in `display/`, not part of the daemon and not
  a workspace member. The daemon in the repository root keeps its MIT licence and its dependency
  list.
- **Licence (user, 2026-12-09: "go with option 1"):** the folders `display/` and
  `spike/display-test/` are under GPL-3.0-or-later, each with the GPL text as `LICENSE`; everything
  else stays MIT (D27). Reason: both link the GPL-3.0 crate `rpi-led-panel`, so their binaries are
  GPL-3.0 anyway, and marking the source the same way leaves no doubt. The alternative, MIT source
  with a note about the binary, was offered and not taken. The obligations only start when a
  binary is distributed; the repo holds source only. The two programs do not talk to each other; each follows Soloist's WebSocket.
- **Behaviour:** the cover of the current track is shown while Ritititi is the active Spotify device
  and the status is `playing`, `paused` or `buffering`. Otherwise, and while Soloist cannot be
  reached, the panel is dark and the driver is suspended (no CPU use).
- **Cover source:** the `small` entry of `item.decorations.visual_identity.cover[]`. On 2026-12-09
  it was a 64×64 baseline JPEG of about 3 kB from `i.scdn.co`, the panel's exact size, so nothing
  is scaled in practice; other sizes are averaged down as a fallback.
- **Download with the `curl` program,** not a Rust HTTPS client: a pure-Rust TLS stack that
  cross-compiles to musl was not looked for, `curl` is on the Pi, and the daemon already calls
  `pw-dump` the same way. JPEG decoding: crate `jpeg-decoder` without its default features.
- **Driver settings** from the bring-up: `AdafruitHatPwm`, slowdown 2; brightness 40 % by default
  (51 % and a fixed refresh rate since D30)
  (`--brightness`). It starts as root and the driver drops to user `daemon`.
- **Service and provisioning (same day):** a system unit, `ritititi-display.service`, not a user
  unit like the others, because the driver needs root. The display stays optional: `install.sh`
  installs it only when the binary is supplied (`make install WITH_DISPLAY=1`).
- **Policy note:** Spotify's Developer Policy asks for attribution and a link back with cover art
  (`REFERENCE.md` section 8). Not assessed for a private single-user device showing a bare cover.

## 2026-12-10 — brief dimming of the picture

### D30. The display refreshes at a fixed 120 Hz with a third of each frame as slack

- **Why:** the whole picture dimmed for a fraction of a second whenever the Pi was busy, every 5 s
  at least (question 21; `SPIKE.md`, "Display: brief dimming"). With the driver's defaults a frame
  takes as long as its work takes, so every slowdown shows.
- **Choice (Claude's proposal; user, 2026-12-10: "yes, go ahead"):** `pwm_bits` 10,
  `pwm_lsb_nanoseconds` 65, `refresh_rate` 120 in `display/src/panel.rs`. A frame's work is then
  5.3 ms of an 8.3 ms period; the driver sleeps out the rest. Measured: dips 40 → 1 in three
  minutes, time lost 0.63 % → 0.02 %.
- **Default brightness 51 instead of 40**, for the same light: the LEDs are now on for half of a
  frame instead of 87.5 %, and the driver's brightness scale is perceptual (`REFERENCE.md`).
- **Price:** full brightness gives 57 % of the former light (calculated); one bit plane less, so
  about 200 instead of 230 brightness steps at the default setting (calculated); the refresh
  thread still uses most of core 3.
- **Result:** the user, the same evening: "now it's much better, however I can still notice
  some dims, but they are smaller". What is left comes mostly from the daemon's `pw-dump` every
  5 s, which costs one frame just more than the slack, and from stalls longer than the slack
  (Wi-Fi bursts, process starts); numbers in `SPIKE.md`. Options (b)–(f) of question 21 are for
  that; none is planned (D31).

## 2026-12-11 — the dimming work stops

### D31. The small dims that are left are accepted for now; the daemon keeps its 5 s sink check

- **User, 2026-12-11:** "It's enough with optimizing and removing glitches for now."
- **State kept:** the display as in D30; the daemon as before (D20: `pw-dump` every 5 s while
  the sink is present). Both are what runs on the Pi.
- **Not done, and not to be reopened unasked:** options (b)–(f) of question 21. Option (b), the
  sink recheck every 60 s, was tried on 2026-12-10 and taken back within minutes, because the
  Pi's Bluetooth controller hung a minute after it started; the cause is not established
  (`SPIKE.md`, "Sink recheck every 60 s tried"). Its code is kept as
  `spike/sink-recheck-60s.patch`. A retry needs the user listening.
- **Known rest:** small dims, mostly every 5 s; larger ones while the Pi is busy.

## Feature wishes for the set with the display (user, 2026-12-02; nothing decided)

The user asked what is possible. Answers, with the evidence in `REFERENCE.md` sections 1, 7 and 8:

- **Buttons on GPIO for play/pause, next, previous:** possible. Soloist's WebSocket commands cover it
  and the daemon already holds that connection. With the bonnet, GPIO 2, 3, 7–11, 14, 15, 19 and 25
  stay free. How the buttons are read (kernel `gpio-key` overlay or the GPIO character device) is not
  chosen or verified.
- **Recently played playlists, shown and switchable on the Pi:** switching is possible (`play` with a
  playlist URI). Soloist cannot list anything. Either the daemon keeps its own history of contexts
  played through Ritititi plus presets in the config file, or the Spotify Web API is added (developer
  app, browser authorisation repeated every six months). Claude suggested the first.
- **Clips or video from Spotify:** not possible; neither Soloist nor the Web API exposes video or Canvas.
- **Lyrics from Spotify:** not possible; neither exposes lyrics. A third-party source (LRCLIB) could be
  matched by title, artist, album and duration and timed with Soloist's position events. Unverified.
- **Suggested by Claude:** now-playing screen (cover, title, progress); speaker and system status on
  the display; volume knob; preset buttons; speaker picker (D3); idle clock with night dimming; next-up
  preview; sleep timer or alarm; audio visualiser (needs the audio tapped from PipeWire).

## 2026-12-05 — repository

### D26. The repo lives on the user's personal GitHub account, private, with a personal commit identity

- **Request (user):** "I'd like to store project in the remote repo on my github".
- **Choice:** `origin` is https://github.com/yaluke/Ritititi, **private**, branch `main`. Pushes use the
  `gh` login of the account `yaluke`.
- **Commit identity:** the Mac's global git config holds an address that must not be used here. This
  repo has its own identity in `.git/config`: `user.name` = `yaluke`, `user.email` =
  `17337511+yaluke@users.noreply.github.com` (GitHub's noreply address for the account; the user asked
  for no real e-mail address in the commits). That setting is per clone: **in a fresh clone, set it
  again before the first commit** and check it with `git config user.email`.
- **The repo is meant to become public later.** Before that the user had it checked for personal
  details and chose what to remove (2026-12-05):
  - Removed from every file and from all history: the speaker's Bluetooth address (tests now use the
    made-up `02:11:22:AA:BB:CC`, docs write `<speaker-address>`; the real one is in
    `~/.config/ritititi/config.toml` on the Pi), a captured playback event with real track and
    playlist data in the `src/soloist.rs` test (now invented values), a note describing the
    development Mac, and every real e-mail address in the commit metadata.
  - The Pi's address left the `Makefile`: `HOST` comes from the git-ignored `local.mk` or the command
    line. The LAN address `192.168.1.122` stays in the docs by the user's choice (not reachable from
    outside), as do the notes about the user, the shop research and the test times.
  - Rule from now on: `CLAUDE.md`, "Hard rules".
- **History was rewritten twice** on 2026-12-05 (identity, then the removals above) and force-pushed
  while the repo was private and had no other clone. Content is otherwise unchanged and dates are kept;
  hashes quoted in any earlier chat no longer exist. Do not rewrite it again without the user asking.
- No API key, password, Wi-Fi detail or Soloist binary is in the history (checked before pushing).
- **The GitHub repo was deleted and recreated** on 2026-12-05 (the user deleted it, then asked for a
  fresh one). Reason, verified: after the force-push GitHub still served the replaced commits by their
  old hashes, with the old e-mail address. The new repo has only received the cleaned history.
- **Made public on 2026-12-05** at the user's request ("make it public"), after the checks above.
  The `private` in the choice above was the starting state.

### D27. MIT licence

- **Request (user, 2026-12-05):** "add MIT license", after being told that a public repo without a
  licence gives nobody the right to reuse the code.
- **Choice:** `LICENSE` (MIT), `license = "MIT"` in `Cargo.toml`, a section in the README.
- The copyright line names `yaluke`, the GitHub account, because the user's real name is kept out of
  the repo (D26). Claude chose that; the user may replace it with their name.
- It covers this repository only. Soloist stays Spotify's and is never added (hard rule).
- Consequence for the display: open question 15.
