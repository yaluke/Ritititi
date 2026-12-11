# Ritititi — Spotify Connect → Bluetooth speaker bridge (MVP)

## Status

Tick a step when it is complete and note the date. The first unticked step is the next thing to do.

- [x] Step 1 — Project bootstrap (2026-12-01)
- [x] Step 2 — Mac toolchain (2026-12-01; `make build` produces a 4 MB static aarch64 binary, not yet run on the Pi)
- [x] Step 3 — Manual spike on the Pi (2026-12-01; results in `docs/SPIKE.md`, decisions D15–D19).
      Not yet done: 30–60 minute soak under Wi-Fi load.
- [x] Step 4 — Rust daemon (2026-12-01; deployed and running as `ritititi.service`; results in
      `docs/SPIKE.md` "Daemon on the Pi", decisions D20–D22).
      Hands-on checks with the user done the same evening (speaker unplugged mid-track, left off,
      picked while off, transfers to the phone and back): all behaved as designed.
      Open: a small audible glitch at resume.
- [x] Step 5 — Units, updater, provisioning (2026-12-01). `deploy/soloist-update.sh`,
      `soloist-update.service`/`.timer`, `OnFailure=` in `soloist.service`, `deploy/install.sh`,
      `make install`, README setup guide; decision D23; results in `docs/SPIKE.md` "Step 5 on the Pi".
      Verified on the Pi: `make install` on the provisioned system, a real updater run, the 304 path,
      and verification item 9 (stub exiting 10 → updater restores the service in 36 s).
      Not verified: item 11 (fresh SD image + `install.sh`; needs a re-flash), so the root steps and the
      API-key prompt of `install.sh` have never run; and a swap to a genuinely newer build with rollback
      (only exercised on the Mac against fake builds).
- [x] Step 6 — Display spike and cover display (2026-12-09). The panel works on the Zero 2 W with
      the crate `rpi-led-panel`; `ritititi-display` shows the cover of the playing track and runs as
      a system service (decisions D25, D28, D29; bring-up log in `docs/SPIKE.md` "Display bring-up";
      facts in `docs/REFERENCE.md` section 7). Open questions 9–16 are answered.
      Not verified: `make install WITH_DISPLAY=1` and `make deploy-display` have never run; a long
      soak with music.

**Where things stand (end of 2026-12-01):** all five steps are done and committed (last commit
`81bc778` plus the notes written afterwards). The device works: pick "Ritititi" in Spotify and it plays
to the HA100. Nothing is blocking. Open items, most useful first:

1. **Persistent journal.** The Pi hung once a few minutes after the reboot test and the volatile journal
   left no evidence (`docs/SPIKE.md` "Reboot with everything enabled"). The user was given these commands
   and has not said whether they were run; if they are, add the same to `deploy/install.sh`:
   ```
   sudo mkdir -p /etc/systemd/journald.conf.d
   printf '[Journal]\nStorage=persistent\nSystemMaxUse=50M\n' | sudo tee /etc/systemd/journald.conf.d/50-ritititi.conf
   sudo systemctl restart systemd-journald
   ```
2. **Half-open link rule (D24)** is deployed but has not met a real case. Watch the daemon log at the
   next reboot with the HA100 powered.
3. **Glitch at resume.** The user heard a small glitch when playback resumes after a reconnect and chose
   to leave it for now. First thing to try: raise `SETTLE_MS` in `src/controller.rs` from 1 s to 2–3 s
   and have the user listen.
4. **Slow start after boot:** about 2 minutes, because `soloist.service` waits for clock sync and only
   the third NTP pool server answered on both boots. Not investigated.
5. **What to do when the speaker never comes up** (open question 7 in `DECISIONS.md`).
6. Not done: the 30–60 minute soak under Wi-Fi load; verification item 11 (fresh SD image).

**Display, where things stand (written 2026-12-09, updated 2026-12-11):** the open items above are
unchanged. The whole display bring-up happened on 2026-12-09; the log with times is in
`docs/SPIKE.md`, "Display bring-up".

- **Hardware:** Waveshare RGB-Matrix-P3-64x64 on an Adafruit RGB Matrix Bonnet (D25), jumper E on
  "8", a wire between GPIO4 and GPIO18. One 5.0 V supply (still the user's lab supply) in the
  bonnet's jack feeds panel and Pi; no undervoltage up to full white, which draws about 4 A.
- **Driver setup that works:** crate `rpi-led-panel`, mapping `AdafruitHatPwm`, slowdown 2, about
  103 Hz, `snd_bcm2835` blacklisted. No flicker, no audio dropouts, no reserved core needed.
- **Software:** `display/` builds `ritititi-display` (D29), which shows the cover of the playing
  track and is dark otherwise. On the Pi it runs as the system service `ritititi-display.service`
  and comes up by itself after a reboot; the user confirmed the covers.
- **On the Pi beyond the service:** `/etc/modprobe.d/blacklist-rgb-matrix.conf`,
  `dtparam=audio=off` in `config.txt`, and backups `cmdline.txt.bak` and `config.txt.bak` in
  `/boot/firmware`. The test binaries were removed from the home directory.
- **In the repo for reference:** `spike/display-test/`, the bring-up test patterns (kept at the
  user's wish), and `docs/vendor/README.md`, the index of the vendor documents (D28).
- **Written but never run:** the "LED panel" part of `deploy/install.sh`, `make install
  WITH_DISPLAY=1` and `make deploy-display`. On the current Pi the install should change nothing.
- **Brief dimming (2026-12-10):** the whole picture dimmed for a fraction of a second, every 5 s
  by 10–18 % and more at track changes and Wi-Fi bursts, because the frame period followed the
  system load (`SPIKE.md`, "Display: brief dimming"). **Fixed for the most part the same evening
  (D30):** fixed 120 Hz with slack, installed on the Pi at 22:29; measured dips went from 40 to 1
  in three minutes. The user: much better, smaller dims are still noticeable. **On 2026-12-11
  the user stopped the work there (D31)**; the further options are in question 21 of
  `DECISIONS.md`. Measure with
  `ssh <pi> 'python3 -I - 180 120' < spike/display-test/refresh-sampler.py`.
- **Incident (2026-12-10, 23:12):** the Pi's Bluetooth controller hung and the music stopped,
  about a minute after a daemon change (sink recheck every 60 s). The change was taken back and
  a reboot cured it; the cause is not established (`SPIKE.md`, "Sink recheck every 60 s tried").
  The change is kept as `spike/sink-recheck-60s.patch`, not applied. No hang since (three hours
  connected on 2026-12-11). If it happens again with the daemon as it is, the display's new
  timing (D30) is the suspect: read the journal before the reboot.
- **Next:** (1) the user runs `make install WITH_DISPLAY=1` once to verify the install path;
  (2) choose a fixed 5 V supply, above 4 A if full brightness is ever wanted; (3) a long soak
  with music (the user: "not now"); (4) more display features only when the user asks: the list
  with feasibility is in `DECISIONS.md` under "Feature wishes", and questions 17–20 there are
  still open.
- Unexplained: at the very first power-up the lab supply showed 0 A and the Pi did not start from
  the jack; it has worked ever since.

## Context

Goal: a Raspberry Pi Zero 2 W shows up in the Spotify app as the device **"Ritititi"** and plays to a
pre-configured Bluetooth speaker, so the phone is only a remote control and its battery is spared.

The original idea was Zephyr RTOS. Research on 2026-12-01 ruled that out:

- Zephyr's Pi Zero 2 W port (added 2026, "not actively maintained") is single-core and has no Wi-Fi,
  Bluetooth, USB or audio support.
- Spotify now refuses audio keys to open-source Connect clients (librespot, go-librespot, cspot); the
  only embedded-capable one (cspot) has been unmaintained since July 2024.
- The supported route is **Spotify Soloist** (official headless Connect client, released 2026-08-13):
  a closed-source binary for Linux/macOS/Windows, tested mainly on a Pi 3 Model A+ (same SoC family and
  512 MB RAM as the Zero 2 W). It outputs via PipeWire and has a local WebSocket API.

Decisions agreed with the user:

| Topic | Decision |
|---|---|
| Platform | Raspberry Pi OS Lite 64-bit (Debian 13 "Trixie") on the Pi Zero 2 W |
| Spotify client | Spotify Soloist, one instance, device name "Ritititi" |
| Speaker | One pre-configured speaker from a config file; a picker on a display comes later |
| Glue daemon | Rust, single static binary, cross-compiled on the Mac |
| Pi state | Not set up yet — the plan includes flashing |
| Project folder | Self-contained: a fresh Claude instance must be able to continue from the repo alone |

Prerequisite: a Spotify **Premium** account to generate the Soloist API key.

Not in this MVP: display, speaker picker, visualisations, video, pairing from our own CLI, optional
Zephyr companion MCU for LEDs/buttons. (The MVP is done. Since 2026-12-02 the display is planned as
step 6; the other items stay out until the user asks.)

## Architecture

```
Phone (Spotify app) ──Spotify Connect over Wi-Fi──► soloist.service   (systemd user unit)
                                                      │  audio ─► PipeWire ─► WirePlumber/BlueZ A2DP ─► BT speaker
                                                      │  WebSocket ws://127.0.0.1:9091 (events + commands)
                                                   ritititi.service  (our Rust daemon, systemd user unit)
                                                      │  D-Bus system bus ─► bluetoothd  (Device1 connect/disconnect)
                                                      │  `pw-dump`        ─► is the speaker's sink present?
                                                   ~/.config/ritititi/config.toml
```

- **Soloist** does everything Spotify: discovery, account pairing, streaming, decoding. It runs as its
  own unit, so systemd handles restart and the daemon can be redeployed without stopping music.
- **PipeWire + WirePlumber + BlueZ** carry audio over A2DP. They run as user services of the login user
  with lingering enabled (no desktop session).
- **ritititi** (ours) connects the speaker exactly when Ritititi is the active, playing Spotify device,
  and releases it when idle.

## Daemon behaviour (level-triggered reconciler)

Inputs: Soloist `auth_state`, `device_changed{is_active}`, `playback_state` / `playback_changed{status}`
(the initial snapshot is treated like any event); BlueZ `Device1.Connected`; sink presence from `pw-dump`
(node with `api.bluez5.address` = speaker MAC and `media.class` = `Audio/Sink`).

Rules, re-evaluated on every input:

1. `is_active` and status is `playing`/`buffering` and no speaker sink → send `pause` (Soloist would
   otherwise play into the dummy sink), `Device1.Connect()`, retrying until `connect_timeout_s`, polling
   `pw-dump` until the sink exists; then send `play` if we paused and it is still paused and active.
2. Connect window expires → send `pause`, then `deactivate`; log why.
3. Speaker drops while wanted → same as rule 1 with a shorter window, then rule 2.
4. Speaker connected but not (active and playing) for `idle_disconnect_s` → `Device1.Disconnect()`.
5. Every rule is gated on `is_active`: `playing` with `is_active: false` means the account is playing elsewhere.

The reconciler is a pure function `(state, event) → (state, actions)`, unit-tested on the Mac.
The spike showed audio is lost without the pause/play gating in rule 1 (decision D16).

## Files to create

Project memory for Claude and humans (step 1):

```
CLAUDE.md                 project brief loaded every session (outline below)
.claude/settings.json     shared permissions: cargo/make allowed, secret files unreadable; SSH stays on ask
docs/PLAN.md              this plan plus a Status checklist kept current
docs/DECISIONS.md         dated decision log: choice, rejected alternatives, evidence, open questions
docs/REFERENCE.md         verified external facts with sources and dates (see below)
docs/SPIKE.md             Pi spike results (created during step 3)
README.md                 short human intro; grows into the setup guide
.gitignore                target/, *.env, *.key
```

Code and deployment (steps 2–5):

```
Cargo.toml, .cargo/config.toml     target aarch64-unknown-linux-musl, linker rust-lld
src/main.rs                        entry point, config path argument, logging
src/config.rs                      TOML → Config, defaults, validation
src/controller.rs                  reconciler + unit tests
src/soloist.rs                     WebSocket client (reconnects) + serde types for events/commands
src/bluez.rs                       zbus proxy for org.bluez.Device1 (Connect, Disconnect, Connected)
src/pipewire.rs                    `pw-dump` JSON → "is the sink for this MAC present"
deploy/wireplumber/50-ritititi.conf
deploy/systemd/soloist.service, ritititi.service, soloist-update.service, soloist-update.timer
deploy/soloist-update.sh           curl + tar from Spotify's CDN, sanity check, swap, try-restart
deploy/install.sh                  idempotent provisioning, written after the spike from what worked
deploy/config.example.toml, deploy/soloist.env.example
Makefile                           build | deploy HOST=… | logs
```

Crates (all pure Rust): `tokio` (current-thread), `zbus` (current 6.x, `tokio` + `proxy` features, no
defaults), `tokio-tungstenite` (plain `ws://`), `futures-util`, `serde`, `serde_json`, `toml`, `tracing`,
`tracing-subscriber`, `anyhow`.

Config, `~/.config/ritititi/config.toml`:

```toml
[soloist]
ws_addr = "127.0.0.1:9091"

[[speaker]]                # MVP uses the first entry; the list is ready for a picker later
name    = "Kitchen JBL"
address = "AA:BB:CC:DD:EE:FF"

[timing]
connect_timeout_s = 30
idle_disconnect_s = 600    # 0 = stay connected
```

Device name and API key live in `~/.config/ritititi/soloist.env` (mode 0600, never committed), read by
`soloist.service`.

WirePlumber drop-in (`~/.config/wireplumber/wireplumber.conf.d/50-ritititi.conf`):

```
wireplumber.profiles = {
  main = {
    monitor.bluez.seat-monitoring = disabled   # required: no logind seat on a headless Pi
    monitor.alsa = disabled                    # Bluetooth is the only sink, so it is the default
    monitor.bluez-midi = disabled
  }
}
monitor.bluez.properties = {
  bluez5.roles  = [ a2dp_source ]              # Pi sends audio; phones cannot use the Pi as a speaker
  bluez5.codecs = [ sbc ]                      # least airtime on the shared 2.4 GHz radio
}
wireplumber.settings = {
  node.stream.default-playback-volume = 0.064  # ~40 %; Soloist otherwise can start at 100 %
}
```

## Implementation steps

### Step 1 — Project bootstrap (first, before any hardware or code work)

Makes the folder self-contained. Everything learned in the planning session goes into the repo; nothing
needed later stays only in chat history or in Claude's per-machine memory.

- `git init`; add the files from the first list above; initial commit.
- **`CLAUDE.md`** (short, since it loads every session):
  - What Ritititi is, in two sentences, and the architecture diagram.
  - "Read first": `docs/PLAN.md` (status + next step), `docs/DECISIONS.md`, `docs/REFERENCE.md`.
  - Hard rules: Soloist post-dates model training — use `docs/REFERENCE.md` or the official docs, never
    memory; no Zephyr and no librespot without new evidence; never commit or print the API key; never add
    the Soloist binary to the repo; pure-Rust dependencies only.
  - Hardware rules: the Pi is reached with `ssh ritititi.local`; ask before changing it; list of actions
    that need the user's hands (flashing, API key, speaker pairing mode, picking the device in the app).
  - Commands (`make build`, `make deploy`, `cargo test`, log viewing) — filled in as they come to exist.
  - Upkeep: tick the Status checklist in `docs/PLAN.md` when a step completes; add a dated entry to
    `docs/DECISIONS.md` when a decision is made or changed; record spike results in `docs/SPIKE.md`.
- **`docs/PLAN.md`**: this plan, with a Status checklist of the steps at the top.
- **`docs/DECISIONS.md`**: one dated entry per decision with the alternatives rejected and why —
  Linux over Zephyr; Soloist over librespot/go-librespot/cspot; single "Ritititi" device with one
  pre-configured speaker; Rust over Python/Go/C++; Soloist as its own systemd unit; zbus over `bluer`;
  sink presence via `pw-dump` over `MediaTransport1`; level-triggered reconciler; pairing with
  `bluetoothctl`; static musl build; update timer; secrets handling. Ends with the open questions the Pi
  spike must settle (routing variant, pause/play gating, avahi, volume, radio coexistence).
- **`docs/REFERENCE.md`**: facts verified on 2026-12-01, each marked verified / third-party report /
  inference, with source links:
  - Soloist: CLI options, data and cache directories, exit codes, WebSocket events and commands with
    JSON shapes, download URLs, 90-day expiry, pairing flow, known issues (#1, #5, #8, #15, #16, #23, #24, #31).
  - Platform: Trixie package set and versions, WirePlumber headless requirement, `bluez5.roles` semantics,
    sink node naming, default-sink and no-sink behaviour, Zero 2 W coexistence parameters.
  - Build: zbus versions and features, musl + rust-lld, zigbuild fallback.
  - Development Mac as found: Apple Silicon, Homebrew and Raspberry Pi Imager present, no Rust toolchain.
- **`.claude/settings.json`**: allow `cargo build/check/test/clippy/fmt` and `make build`; deny reading
  `*.env` and `*.key`. SSH to the Pi is left to prompt each time.

### Step 2 — Mac toolchain (can overlap with flashing the SD card)

- `brew install rustup`, `rustup default stable`, `rustup target add aarch64-unknown-linux-musl`.
- Cross-compile a hello-world using tokio + zbus + tungstenite with `rust-lld`.
  Fallback if linking fails: `brew install zig` + `cargo-zigbuild`.

### Step 3 — Manual spike on the Pi (no daemon code)

Needs your hands:

1. Raspberry Pi Imager (already on the Mac): **Raspberry Pi OS Lite (64-bit)**; set hostname `ritititi`,
   username, Wi-Fi, SSH public key.
2. Spotify for Developers dashboard → "Spotify Soloist API Key" → generate.
3. Speaker into pairing mode when asked; pick "Ritititi" in the Spotify app.

Over SSH (I can run these from the Mac once `ssh ritititi.local` works):

4. `apt install pipewire wireplumber libspa-0.2-bluetooth libatomic1`; add the user to group `pipewire`;
   `loginctl enable-linger`; install the drop-in; disable `filter-chain.service`; Wi-Fi power save off
   via `nmcli`; reboot. Run the hello-world from step 2 and list BlueZ objects.
5. `bluetoothctl`: scan, pair, **trust**, connect. Confirm `bluetoothctl show` lists "Audio Source",
   the sink appears in `wpctl status`, and `pw-play` produces sound.
6. Install Soloist:
   `curl --fail --location -o soloist.tar.gz https://soloist-builds.spotifycdn.com/soloist_release_arm64.tar.gz`,
   run with `--ws 127.0.0.1:9091 -v`, watch `soloist ctl trace`. If "Ritititi" does not appear in Spotify,
   retest with `avahi-daemon` stopped (reported UDP 5353 conflict).
7. Experiments that settle the open design points — results go into `docs/SPIKE.md`:
   - Speaker connected first (baseline; first-play volume).
   - No sink at activation, then connect; repeat with `PIPEWIRE_PROPS={ node.linger = true }`.
   - Speaker switched off mid-track, then on again.
   - Pause two minutes, then play.
   - RAM per process; 30-minute soak with a parallel Wi-Fi download.

Outcome, recorded in `docs/DECISIONS.md`: routing variant (plain default sink → `node.linger` → static
loopback sink), whether pause/play gating is needed, volume approach, whether avahi can stay.

### Step 4 — Rust daemon

- `soloist.rs` (connect, reconnect, log events) → `bluez.rs` → `pipewire.rs` → `controller.rs` with tests
  → `main.rs`, `config.rs`.
- `make deploy` (build, `scp`, restart the user unit). The Pi is `ritititi@192.168.1.122`.
- Before coding the WebSocket commands, fetch the exact command envelope from
  https://developer.spotify.com/documentation/soloist/reference/websocket-api (not yet verified).
  `soloist ctl pause|play|deactivate` on the Pi is a working fallback and a way to test by hand.

### Step 5 — Units, updater, provisioning

- `soloist.service`: `EnvironmentFile`, wait for time sync in `ExecStartPre`, `Restart=on-failure`,
  `RestartPreventExitStatus=10`. Soloist binary in a user-writable directory.
- `soloist-update.timer`: weekly, `Persistent=true`, plus a run at boot (builds expire after 90 days).
- `install.sh` transcribed from the step 3 commands; `README.md` becomes the setup guide.

### Step 6 — Display spike (after the hardware arrives; no display code before it)

Hardware: Waveshare RGB-Matrix-P3-64x64 (SKU 22100) on an Adafruit RGB Matrix Bonnet (3211), decision
D25. Read `docs/REFERENCE.md` section 7 first. The goal is to answer open questions 9–16 in
`DECISIONS.md` with a throwaway test program, record the results in `SPIKE.md`, and only then decide
how the display is built into the project (a new decision).

Needs the user's hands:

- The Pi Zero 2 W's 40-pin header is already soldered. Soldering is no obstacle for the user.
- On the bonnet, bridge the address E jumper: middle pad to **"8"**. The panel's header has E on
  pin 8 and ground on pin 16 (`docs/REFERENCE.md` section 7), so "16" is wrong for this panel.
- Connect the ribbon to the panel's input header (marked as data input; the arrows on the back point
  from input to output) and the fork lugs of the panel's power cable to the bonnet's terminal block,
  red to +. The DC-jack terminal adapter from the panel's box is not needed.
- Power: no fixed supply was bought. The user feeds the bonnet's 2.1 mm jack from a **lab power
  supply** with a current limit, which also gives the panel's real draw (question 14). A fixed supply
  is chosen afterwards. The bonnet cuts the panel off above 5.8 V and [I] below about 4.15 V, so a
  current limit set too low shows as a dark panel. Start at 5.0 V with a limit of about 2 A and a
  dim pattern.
- Keep the Pi's own USB supply for the first power-up; test the single supply afterwards.

Order of work:

1. **First light.** A test pattern from a small separate binary, not the daemon. Try the pure-Rust
   crate `rpi-led-panel` first with the `AdafruitHat` mapping: it needs no `config.txt` change. It
   must run as root, so the user starts it (`sudo` on the Pi needs their password). If it does not
   work on the Zero 2 W, fall back to hzeller's C++ demo built on the Pi (ask before installing a
   compiler there). Answers questions 9, 10, 11.
2. **Flicker.** The user looks at the panel. If it flickers, the GPIO4–GPIO18 wire on the bonnet, the
   `AdafruitHatPwm` mapping and `dtparam=audio=off` (root, reboot; read the journal first). Question 12.
3. **Together with audio.** Play through Ritititi with the pattern running, the user listening, then
   read the logs. Try `isolcpus=3` only if needed. Question 13.
4. **Power.** Single supply through the bonnet, `vcgencmd get_throttled`, brightness cap. Question 14.
5. Ask the user about the licence (question 15) and what the display shows first (question 16).
6. Write the results to `SPIKE.md`, the design to `DECISIONS.md`, and plan the implementation.
   What to build on top (now-playing screen, buttons, playlists, lyrics) is listed with its
   feasibility in `DECISIONS.md` under "Feature wishes"; the user picks.

Every change on the Pi is asked for first, as in the hardware rules of `CLAUDE.md`.

## Risks and fallbacks

| Risk | Handling |
|---|---|
| Wi-Fi and Bluetooth share one 2.4 GHz radio; A2DP stutter is a known Zero 2 W issue | Trixie firmware already carries coexistence parameters. Measure in step 3; then SBC only, Wi-Fi power save off, 20 MHz channel; last resort a USB Bluetooth dongle with `dtoverlay=disable-bt` |
| A new stream with no sink gets a "no target node" error; Soloist's reaction is undocumented | Step 3 experiment picks the simplest routing variant that works |
| Soloist may not be discoverable while `avahi-daemon` holds UDP 5353 | Test in step 3. If avahi must go, `ritititi.local` stops resolving — reserve a DHCP address |
| Soloist builds expire after 90 days; no checksums published | Update timer; HTTPS from Spotify's CDN is the only trust anchor; old binary kept for rollback |
| API key is only accepted on Soloist's command line (visible in `ps`) | Single-user appliance; key in a 0600 file outside git |
| Soloist must not be redistributed | The repo never contains the binary; the Pi downloads it |

## Verification

Step 1 (bootstrap): open a fresh Claude session in the folder and ask "what is this project, what was
decided and what is the next step?" — it must answer correctly from the repo alone.

On the Mac: `cargo test` (config parsing, WebSocket message shapes, every reconciler rule above);
the cross-compiled binary starts on the Pi.

On the Pi (`journalctl -f _SYSTEMD_USER_UNIT=soloist.service + _SYSTEMD_USER_UNIT=ritititi.service`;
`journalctl --user` does not work there):

1. Cold boot, nobody logged in → "Ritititi" appears in Spotify within about a minute.
2. Speaker on → pick Ritititi → audio within about 10 s, at the safe volume, never 100 %.
3. Speaker off → pick Ritititi → daemon gives up after `connect_timeout_s`, pauses, deactivates.
4. Speaker switched off mid-track → pause; back on within the window → resumes.
5. Idle disconnect while still the active device → press play → reconnects and plays.
6. Transfer playback to the phone → speaker released after `idle_disconnect_s`.
7. A phone cannot discover or use the Pi as an audio device.
8. `systemctl --user kill soloist`, and killing `ritititi`, each recover on their own.
9. Stub binary exiting 10 → updater restores service.
10. 60-minute session under Wi-Fi load without audible dropouts.
11. Fresh SD image + `install.sh` reproduces items 1 and 2.
