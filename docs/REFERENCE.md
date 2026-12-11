# Reference

External facts gathered on 2026-12-01 before touching the hardware. `SPIKE.md` holds what was observed
on the device; **where the two disagree, `SPIKE.md` wins.** Known corrections are marked "Observed" below.

Tags: **[V]** verified against official docs, source code or package contents. **[3P]** reported by third
parties in issue trackers. **[I]** inference, untested.

## 1. Spotify Soloist

Official headless Spotify Connect client, announced 2026-08-13; macOS and Windows builds added October 2026.
Closed source. Docs: https://developer.spotify.com/documentation/soloist ·
Issues: https://github.com/spotify/soloist/issues (the repo holds only a README) ·
Announcement: https://developer.spotify.com/blog/2026-08-13-introducing-spotify-soloist

### Platforms and requirements [V]

- Linux `aarch64`, `armv7l`, `x86_64`; macOS 13+ on Apple Silicon; Windows x86_64.
- The aarch64 build is "primarily tested on Raspberry Pi 3 Model A+" on Trixie-based Raspberry Pi OS
  (glibc 2.41). It fails on Bookworm with "GLIBC_2.38 not found" [3P, soloist#27].
- Needs `libatomic.so.1` on arm64 [3P, soloist#16] → `apt install libatomic1`.
- Audio: PipeWire or PulseAudio on Linux; uses the system default output unless told otherwise.
- No RAM or CPU requirement is published.
- A Premium account is needed to generate the API key; afterwards Free and Premium users can connect.
- Features: lossless up to 24-bit/44.1 kHz (Premium), music, podcasts, audiobooks, crossfade, autoplay.

### Download and update [V]

- Linux arm64: `https://soloist-builds.spotifycdn.com/soloist_release_arm64.tar.gz`
- Linux arm32: `…/soloist_release_arm32.tar.gz` · Linux x86_64: `…/soloist_release_x86_64.tar.gz`
- macOS arm64: `…/soloist_release_osx_arm64.tar.gz` (useful for testing the WebSocket client on the Mac)
- Unversioned URLs; no manifest, checksum or signature is published [V, soloist#31].
- Observed 2026-12-01 [V]: the CDN answers `HEAD` with `etag`, `last-modified` and `content-length`
  (arm64 tarball 13.4 MB; the binary inside is 33 MB), `cache-control: private, max-age=0`.
  **`If-Modified-Since` with the `Last-Modified` value gets a 304; `If-None-Match` with the ETag is
  ignored and gets a 200 with the full body** (tested from the Mac and from the Pi).
- Observed [V]: Soloist logs `client expires in 89 days` at start (build of the same day), stops
  cleanly on SIGTERM ("shutting down" … "stopped"), and after a restart logs `restoring session` and is
  logged in again 1 s later, not active. The binary in the tarball carries the date 2000-01-01.
- Observed [V]: `soloist ctl now --json` prints one `playback_state` frame, e.g.
  `{"type":"playback_state","status":"playing",…}`; usable from shell to ask "is music playing".
- Install, as documented:
  ```
  curl --fail --location -o soloist.tar.gz https://soloist-builds.spotifycdn.com/soloist_release_arm64.tar.gz
  tar -xzf soloist.tar.gz
  test -x soloist
  sudo install -m 755 soloist /usr/local/bin/soloist
  ```
- "Builds expire 90 days after their build date." An expired build exits with code `10`.
- `soloist --version` prints version, build timestamp, platform and architecture.
- Updating = download the same build again, replace the executable, restart.
- Redistribution is prohibited: "Do not redistribute Spotify Soloist archives or binaries directly."

### API key and pairing [V]

- Generate at Spotify for Developers dashboard → "Spotify Soloist API Key" (`/dashboard/soloist`).
- One key per person; do not share. Whether one key may run several instances at once is not documented.
- The key is passed only as `--api-key`; there is no environment variable or config file [V, soloist#24].
  It is therefore visible in `ps` to local users.
- Pairing: start Soloist, open the Spotify app on the same LAN, pick the device in the device picker.
  The session is stored in the data directory. No browser login, no password.
- `--pair` clears the stored session, pairs, stores the new session and exits.

### Command line [V]

```
soloist -n NAME -k KEY [options]
  -n, --device-name NAME      Spotify Connect device name (required)
  -k, --api-key KEY           required on every start
  -D, --data-dir PATH         default ~/.local/share/soloist  ($STATE_DIRECTORY, $XDG_DATA_HOME/soloist)
  -C, --cache-dir PATH        default ~/.cache/soloist        ($CACHE_DIRECTORY, $XDG_CACHE_HOME/soloist)
  -z, --cache-size MB         0 = no limit, otherwise ≥ 100
  -d, --pipewire-device DEV   PipeWire node name or ID; PipeWire backend only
  -i, --initial-volume N      0–100
  -s, --single-track URI      play one URI and exit
  -p, --pair                  pair and exit
  -w, --ws ADDR:PORT          enable the WebSocket API (port 0 = ephemeral)
  -v, --verbose   -V, --version   -h, --help
```

- Exit codes: `0` success; `1` general failure (bad arguments, unwritable directories, another process
  using the data directory, startup failure); `10` build expired.
- While running, the data directory holds `soloist.pid`, `ws.addr`, `ws.port`.
- One process per data directory.
- **Observed 2026-12-01:** `soloist ctl activate` takes the active-device role with no phone involved, and
  `ctl play` then resumes the account's last context. After the `deactivate` command Soloist logs
  "no longer active device", stays `paused`, and `ctl status` shows `active device: no`.
- `soloist ctl` is a shell client for the WebSocket: `status`, `now [--json]`, `queue`, `trace`, `play [uri]`,
  `pause`, `next`, `prev`, `seek MS`, `volume 0-100`, `shuffle`, `repeat`, `activate`, `deactivate`.
  Exit codes: `0` ok, `1` bad arguments, `2` connection failed, `3` server error.
- No systemd unit example and no device-type option are documented.

### WebSocket API [V]

`ws://ADDR:PORT`, JSON text frames, **no authentication, TLS or origin checks** — bind to loopback only.

Events:

```json
{"type":"auth_state","logged_in":true,"is_active":true,"device_name":"Kitchen speaker"}
{"type":"device_changed","is_active":true,"device_name":"Kitchen speaker"}
{"type":"playback_changed","status":"paused"}
{"type":"volume_changed","volume":42}
{"type":"track_changed","item":{ "uri":"…","entity_type":"…","decorations":{…} }}
```

- `playback_state` is the full snapshot: `status` (`idle` | `playing` | `paused` | `buffering`), `item`,
  `context`, `position{position_ms,timestamp_ms,speed}`, `volume` 0–100, `is_active`,
  `options{shuffle,repeat,…}`, `available_actions`.
- `auth_state` is sent on connect; `playback_state` is sent on connect when logged in.
- Also: `context_changed`, `options_changed`, `position_sync`, `queue_changed`, `command_result`, `error`.
- `is_active` = "whether Spotify Soloist is the active Spotify Connect device".
- Metadata includes cover image URLs in several sizes and up to 80 upcoming queue tracks.

Commands: `get_auth_state`, `get_state`, `get_queue`, `play` (optional `uri`), `pause`, `skip_next`,
`skip_prev`, `seek`, `set_volume`, `set_shuffle`, `set_repeat_context`, `set_repeat_track`, `add_to_queue`,
`activate`, `deactivate`.

Command envelope, read from the WebSocket reference page on 2026-12-01 [V]
(https://developer.spotify.com/documentation/soloist/reference/websocket-api):

```json
{ "type": "command", "command": "pause" }
{ "type": "command", "command": "play", "uri": "spotify:playlist:…" }
{ "type": "command", "command": "set_volume", "volume": 50 }
{ "type": "command_result", "command": "pause" }
{ "type": "error", "message": "command requires authentication" }
```

- `type` and `command` are required; arguments sit at the top level (no `args` wrapper):
  `seek` `position_ms`, `set_volume` `volume`, `set_shuffle`/`set_repeat_*` `enabled`, `add_to_queue` `uri`,
  `get_queue` optional `limit`. `pause`, `activate`, `deactivate` take none.
- **There is no request id.** `command_result` can only be matched by command name, `error` not at all.
  Query commands (`get_*`) answer with their event and send no `command_result`.
- Errors go only to the client that sent the command; the connection stays open.
- All commands except `get_auth_state` need a logged-in session.
- No subscription step: events are broadcast to every connected client. `queue_changed` broadcasts are
  capped at 10 entries per list.
- Ping/pong, keepalive, rate limits and close behaviour are not documented.
- `command_result` means accepted and dispatched, not that state has changed.
- `activate` / `deactivate` take or give up active-device status.
- There is no "audio output ready" event.

### Metadata, contexts, and what Soloist does not offer [V, docs read 2026-12-02]

- One "entity" shape is used for `item`, `context`, queue items, parents and creators: `uri`,
  `entity_type` (`track`, `episode`, `artist`, `album`, `playlist`, `show`, `ad`, `unknown`) and
  `decorations`:
  - `identity.name`: "Display name when known" (the title).
  - `visual_identity.cover[]`: each `url` + `size`; "Current sizes are `small`, `default`, `large`, and
    `xlarge` when source images are available." Pixel dimensions are not documented.
  - `parent.entity`: the album of a track, the show of an episode. `creators[]`: the artists.
  - `playback.duration_ms`, `playback.content_ratings[]` (labels such as `explicit`).
- `context` is such an entity. The documented example is a playlist with `uri` and `identity.name`
  ("Today's Top Hits") and no cover; whether contexts carry a cover is not documented.
- Queue: `queue_changed` has `previous[]` (most recent first) and `upcoming[]`, entries with `uid`,
  `source` (`context` | `queue` | `autoplay`) and `item`. `get_queue` without `limit` (or 0) asks for all.
- "`play.uri` accepts a playable Spotify URI such as a track, album, playlist, or episode URI."
  "`add_to_queue.uri` accepts only a Spotify track URI." Whether `play` with a URI works while Soloist
  is not the active device is not documented.
- **Not offered:** lyrics (plain or synced), video, Canvas clips, podcast video; any listing of the
  user's playlists, recently played items or saved albums; search. The command table is the fifteen
  commands above and nothing else. Features page: "Spotify Soloist does not provide its own local UI."
- The docs do not mention the Spotify Web API as a companion, nor Free/Premium limits on commands.
- No GitHub issue title asks for lyrics, video, library access or search (open page 1 and closed).
  Related open ones: #37 jump to a queue item, #38 incomplete metadata in `queue_changed` after
  playing a single track URI, #21 device type icon.
- Sources: …/soloist/reference/websocket-api · …/soloist/features · …/soloist/concepts/overview.
  Not read that day: the Developer Terms.

### Known issues

- **#1** [3P] Soloist fails silently when UDP 5353 is taken; `avahi-daemon` is preinstalled on Lite.
  **Observed:** not on our Pi. Discovery works with avahi running; instead `ritititi.local` stops
  resolving while Soloist runs (use the IP address).
- **#5** [3P] Silent mid-track stalls.
- **#8** [3P] `--cache-size` not respected; watch SD card usage.
- **#15** [3P] PulseAudio backend: next track silent. Use the native PipeWire backend.
- **#17** [3P] Soloist probes `~/.config/pipewire/client.conf`, `/etc/pipewire/client.conf`,
  `/usr/share/pipewire/client.conf`.
- **#23** [3P] `--initial-volume` ignored with PipeWire; first play can start at 100 %. `set_volume` sent
  before activation is dropped, and Soloist restores its own level about 90 ms after `playing`.
  `node.stream.default-playback-volume` in WirePlumber fixed the first-play level for one reporter.
- **#41** [3P] Pairing failing with `session_access_denied` on a Pi 5.
- Third-party traces show Soloist's audio stream is created before `device_changed{is_active:true}`.
- Soloist starts without the WebSocket if the bind fails [V].

Prior art: https://github.com/noahbachmann/buddy does Soloist → on-demand Bluetooth with a static
PipeWire loopback sink (using Soloist's PulseAudio backend).

## 2. Platform: Raspberry Pi OS Lite (Trixie) audio stack

### Packages [V]

- Lite ships `bluez`, `bluez-firmware`, `firmware-brcm80211`, `avahi-daemon`, `network-manager`;
  no PipeWire or WirePlumber.
- Install: `pipewire wireplumber libspa-0.2-bluetooth libatomic1` (`pipewire-bin` with `pw-dump`,
  `pw-cli`, `pw-top` comes as a dependency). `pipewire-audio` adds `pipewire-pulse` and `pipewire-alsa`,
  not needed here.
- Debian Trixie versions: PipeWire 1.4.2, WirePlumber 0.5.8, BlueZ 5.82. Record the versions actually
  on the device; Raspberry Pi OS may carry rebuilds.
- User units `pipewire.socket`, `pipewire.service`, `wireplumber.service` are enabled at install.
  `filter-chain.service` is also enabled; disable it to save RAM.

### Headless WirePlumber [V]

- Drop-ins go in `~/.config/wireplumber/wireplumber.conf.d/*.conf` (the `.conf` extension is required).
- `monitor.bluez.seat-monitoring = disabled` is mandatory. WirePlumber 0.5.8 starts the BlueZ monitor
  only for a user on an active logind seat; an SSH-only or lingering user never qualifies.
  Symptom without it [I]: `Connect()` fails with `br-connection-profile-unavailable`.
- The `bluetooth` group is not needed on Trixie; Debian's BlueZ D-Bus policy lets any user talk to
  `org.bluez`. Confirmed on the Pi.
- Realtime priority: add the user to group `pipewire` (`/etc/security/limits.d/25-pw-rlimits.conf`), reboot.
- `XDG_RUNTIME_DIR` is set in SSH sessions and for the lingering user manager, not under `sudo -u` [I].
- User units cannot order against `bluetooth.service` or time sync [I]: the daemon must tolerate
  `org.bluez` being absent at start, and `soloist.service` should wait for
  `/run/systemd/timesync/synchronized`.
- The setting name on 0.5.8 is `node.stream.default-playback-volume` (newer docs say `stream.*`).
  The `wireplumber.settings` section name is confirmed: first play came up at 40 % on the Pi.
  The value is linear: 0.064 ≈ 40 % on the cubic volume scale.

### `bluez5.roles` [V]

- Roles name the **Pi's own** roles. To send audio to a speaker the Pi needs `a2dp_source`.
- Leaving out `a2dp_sink`, `hfp_hf`, `hsp_hs` stops phones using the Pi as a speaker or headset;
  leaving out `hfp_ag`, `hsp_ag` keeps a speakerphone out of headset profiles.
- Naming trap: the card profile for a speaker is called `a2dp-sink`.
- Check [I]: `bluetoothctl show` should list "Audio Source" and not "Audio Sink", "Handsfree", "Headset".
- Trixie's plugin has SBC, aptX, LDAC, LC3, Opus but no AAC. No SBC bitpool option is documented.

### Sink node and routing [V]

- The speaker's sink is named `bluez_output.AA_BB_CC_DD_EE_FF.1`. Identify it by
  `api.bluez5.address` + `media.class = Audio/Sink` rather than by name. `priority.session` is 1010.
- Default sink = configured default if any, otherwise highest session priority. As the only sink, the
  speaker becomes the default automatically.
- **Observed, contradicts the source reading below:** with no real sink, WirePlumber on the Pi provides
  "Dummy Output" (`auto_null`). Streams link to it and keep playing; it vanishes when the speaker sink
  appears and the stream moves over automatically. The "no target node" case below did not occur.
- From source reading: there is no dummy sink. With no sink:
  - a stream that was linked and loses its sink waits and is relinked when a sink returns;
  - a never-linked stream gets error -2 "no target node available"; `node.linger = true` suppresses it.
- `pw_stream` hands that error to the application as a state change without tearing the stream down,
  and honours the `PIPEWIRE_PROPS` environment variable.
- An unlinked stream is not scheduled, so no audio is consumed while it waits [I].
- A missing `--pipewire-device` target falls back to the default sink and hits the same error path.
- A loopback playback side with a missing target and `node.dont-fallback` is destroyed unless
  `node.linger` is set.

### BlueZ behaviour [V]

- `Device1.Connect()` succeeds if any one profile connects; it does not prove A2DP is up.
- Each failed page takes about 5 s. Treat `InProgress` and `AlreadyConnected` as benign.
  `Disconnect()` cancels a pending connect.
- BlueZ already retries A2DP sinks after link loss by default (7 attempts), which can overlap with
  the daemon's own retries.
- `MediaTransport1` states are `idle`, `pending`, `active`; the object appears before the PipeWire sink.
- spa-bluez5 has 2 s and 6 s profile timers in the connect path.

### Pi Zero 2 W [V unless tagged]

- Wi-Fi and Bluetooth share one 2.4 GHz radio (no 5 GHz). Trixie firmware already carries
  coexistence parameters (`btc_mode=1`, `btc_params8=0x4e20`, `btc_params1=0x7530`).
- [3P] Wi-Fi throughput drops while Bluetooth streams; results vary by user; a USB Bluetooth dongle
  with `dtoverlay=disable-bt` gave clean audio (RPi-Distro/firmware-nonfree#33).
- Wi-Fi power save: `nmcli connection modify <con> 802-11-wireless.powersave 2`; check with
  `iw dev wlan0 get power_save`. Observed: `nmcli -g 802-11-wireless.powersave connection show <con>`
  then prints `disable`, not `2`. The image's Wi-Fi connection is named `netplan-wlan0-<SSID>`.
- Observed on the Pi: **the systemd journal is volatile** (`Storage=volatile` in
  `/usr/lib/systemd/journald.conf.d/40-rpi-volatile-storage.conf`): logs do not survive a reboot or
  power cycle, and `journalctl --user` finds nothing. To keep them, root must add a drop-in in
  `/etc/systemd/journald.conf.d/` with `Storage=persistent` (and a size cap such as `SystemMaxUse=50M`).
- Observed on the Pi: `/tmp` is a 208 MB tmpfs (RAM); `curl` 8.14.1 (has `--etag-compare`,
  `--retry-all-errors`); GNU tar 1.35; systemd 257; `bluetoothctl devices Paired` prints
  `Device <MAC> <name>`; a normal user's `PATH` has no `/usr/sbin` (rfkill state is read from
  `/sys/class/rfkill/*/{type,soft}` instead).
- `dtoverlay=vc4-kms-v3d,noaudio` disables HDMI audio while keeping KMS; stock `config.txt` has
  `dtparam=audio=on`. Optional, since `monitor.alsa = disabled` already hides ALSA sinks.
- The first user is not in the `bluetooth` or `pipewire` groups.

## 3. Build

- zbus: 6.x is current (6.0 released October 2026); last 5.x is 5.19.0. No C dependency. [V]
  - v6: `default-features = false, features = ["tokio", "proxy"]`.
  - v5: `default-features = false, features = ["tokio"]`.
  - Check docs.rs for the v6 proxy macro before coding; it post-dates model training.
- Confirmed on 2026-12-01 with zbus 6.6.0, tokio 1.54, tokio-tungstenite 0.30, rustc 1.100.1 [V]:
  - Features in use: `tokio`, `proxy`, `object-manager` (the last one provides `fdo::ObjectManagerProxy`).
  - **v6 API change:** proxy builder methods `.destination(…)` and `.path(…)` return `Self`, not
    `Result`; only `.build().await` is fallible. Do not put `?` after them.
  - `linker = "rust-lld"` works; zig is not needed. Release binary is about 4 MB, statically linked.
- Step 4 (2026-12-01) [V]: `toml` 1.2.3 with `default-features = false, features = ["parse", "serde"]`
  provides `toml::from_str`. zbus 6.6 `#[proxy(interface = …, default_service = …)]` on a trait generates
  `Device1Proxy`; `proxy::CacheProperties::No` on the builder makes property getters real D-Bus reads.
  `zbus::Error`'s `Display` and `source()` carry the same text, so anyhow's `{:#}` prints it twice.
  The `object-manager` feature is no longer used. Release binary 4.5 MB.
- `bluer` depends on libdbus through the `dbus` crate [I]; avoided.
- `aarch64-unknown-linux-musl` gives a static binary. With pure-Rust crates,
  `[target.aarch64-unknown-linux-musl] linker = "rust-lld"` in `.cargo/config.toml` should suffice [I];
  fallback `brew install zig` + `cargo-zigbuild`.
- tokio current-thread runtime; wrap D-Bus calls in `tokio::time::timeout`.
- For later visualisations, a `pw-record` child process keeps the binary pure Rust.

## 4. Development Mac (as found 2026-12-01)

- Apple Silicon, macOS 26.7. Homebrew, git, make, ssh present. Raspberry Pi Imager installed.
- **Raspberry Pi Imager (2.0.12) must be run from an admin account**; from a standard account it fails
  with "failed to unmount disk". The SD card is `disk5` in the built-in SDXC reader (check with
  `diskutil list` before touching it).
- Not installed: zig, cargo-zigbuild, just, Docker.
- Rust installed in step 2 with `brew install rustup` (stable 1.100.1 + target
  `aarch64-unknown-linux-musl`). Homebrew's rustup is **keg-only**: `cargo` is at
  `/opt/homebrew/opt/rustup/bin` and is not on `PATH` unless the user adds it to `~/.zshrc`.
  The `Makefile` prepends that directory itself; for bare `cargo` commands prefix
  `PATH=/opt/homebrew/opt/rustup/bin:$PATH`.

## 5. Why not Zephyr or an open-source client (evidence for D1, D2)

- Zephyr `rpi_zero_2w` board: single-core, 256 MiB configured, UART/GPIO/I2C/SD host/framebuffer;
  no Wi-Fi, Bluetooth, USB or audio; "not actively maintained".
  https://docs.zephyrproject.org/latest/boards/raspberrypi/rpi_zero_2w/doc/index.html
- Zephyr Bluetooth Classic A2DP samples recommend NXP `mimxrt1170_evk`.
  https://docs.zephyrproject.org/latest/samples/bluetooth/classic/index.html
- librespot: README warning "Accounts created after an apparent cutoff date can no longer obtain the
  audio decryption keys… No workaround is currently known."
  https://github.com/librespot-org/librespot/issues/1649 · …/issues/1876 (2026-11-28: ten-year-old
  account failing; maintainer: "it is just a matter of time")
- go-librespot: same failure, closed "not planned", label `spotify-side`.
  https://github.com/devgianlu/go-librespot/issues/279
- cspot: last commit 2024-07-12. https://github.com/feelfreelinux/cspot

## 6. Sources for the platform facts

- WirePlumber Bluetooth config: https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/bluetooth.html
- WirePlumber features and file locations: …/daemon/configuration/features.html · …/daemon/locations.html
- WirePlumber linking policy: https://pipewire.pages.freedesktop.org/wireplumber/policies/linking.html
- WirePlumber 0.5.8 source (`module-logind.c`, `bluez.lua`, `prepare-link.lua`): https://github.com/PipeWire/wireplumber/tree/0.5.8
- PipeWire 1.4 source (`bluez5-dbus.c`, `bluez5-device.c`, `stream.c`): https://github.com/PipeWire/pipewire/tree/1.4
- PipeWire loopback module: https://docs.pipewire.org/page_module_loopback.html
- BlueZ man pages: https://manpages.debian.org/trixie/bluez/org.bluez.Device.5.en.html · …/org.bluez.MediaTransport.5.en.html
- Raspberry Pi OS image contents: https://github.com/RPi-Distro/pi-gen/tree/arm64/stage2
- Zero 2 W firmware NVRAM: https://github.com/RPi-Distro/firmware-nonfree/blob/trixie/debian/added-firmware/brcm/brcmfmac43436-sdio.txt
- Coexistence discussion: https://github.com/RPi-Distro/firmware-nonfree/issues/33
- `config.txt`: https://www.raspberrypi.com/documentation/computers/config_txt.html
- cargo-zigbuild: https://github.com/rust-cross/cargo-zigbuild

## 7. Display: 64×64 HUB75 LED matrix (researched 2026-12-02, documents re-read 2026-12-09)

Nothing in this section has been tried on our hardware yet. Bench results go to `SPIKE.md`.
Decision and open questions: `DECISIONS.md` D25. Tags as above; **[M]** marks a fact recalled from
memory and not checked.

The hardware arrived on 2026-12-09. That day the vendor documents were downloaded to `docs/vendor/`
(git-ignored, index in `docs/vendor/README.md`, decision D28) and the schematics and pinout images
were read for the first time. Facts marked "2026-12-09" below come from those files.

### Panel: Waveshare RGB-Matrix-P3-64x64 (SKU 22100) [V unless tagged]

- 64×64 = 4096 pixels, 3 mm pitch, 192×192 mm, viewing angle ≥160°, pixel 1R1G1B, "1/32 scan",
  "synchronous control", interface "HUB75" (input and output headers, chainable).
- Supply 5 V / 4 A through a VH4 socket, power ≤20 W. "Do not connect any other voltage."
- Not stated by Waveshare: LED package, driver IC, brightness, refresh rate, logic level. No datasheet
  for the panel was found (searched 2026-12-09).
- **Input header pinout** (2026-12-09, read from two Waveshare images that agree: the pinout diagram
  on the docs page and the rear-view photo on the wiki; the wiki calls the header "HUB75E"). The two
  columns as printed on the panel, top to bottom:

  | left | right |
  |---|---|
  | R1 | G1 |
  | B1 | GND |
  | R2 | G2 |
  | B2 | **E** |
  | A | B |
  | C | D |
  | CLK | LAT |
  | OE | GND |

  This is the standard HUB75 order (pin 1 R1 … pin 16 GND), so **address E is on standard pin 8** and
  pin 16 is ground. Waveshare's diagram numbers the pins the other way round (its "9" is E, its "1"
  is GND); do not mix the two numberings. The output header has the same layout.
- Power header: 4-pin VH4, pins VCC, VCC, GND, GND (2026-12-09, wiki photo).
- In the box according to Waveshare's shop page (2026-12-09, text and photo): the panel with a 16-pin
  ribbon, a power cable (VH4 plugs to fork lugs) and four magnetic mounting screws; a DC-jack to
  screw-terminal adapter; a 16-wire jumper cable ("16P wire ~30cm"). No power supply.
- Waveshare's precaution: measure the output of that terminal adapter before connecting; "if the
  measured voltage is -5V, the terminal polarity may be abnormal". [I] Not relevant when the panel is
  fed from the bonnet's terminal block, but the same check applies there: red to +.
- Thickness 14 mm (shop drawing). A 2D drawing exists as DWG only.
- Waveshare's rear-view photo shows the PCB marking "P3(2020)64X64-32S-M6" and rows of driver chips
  (UR/UG/UB per section, U3–U11 in the middle) whose markings cannot be read. Our panel may differ.
  **To identify the driver chips, read the markings on the real panel.**
- [I] No init sequence is expected (question 10): Waveshare's Pico example builds its 64×64 profile
  with the plain `HUB75` panel type, although the same code has `FM6126A` and `RUL6024` variants
  (`example/Raspberry-Pi-Pico/Pico-SDK-2.2.0/CMakeLists.txt` in its GitHub repository, 2026-12-09).
- [3P] A DFRobot 3 mm 64×64 panel lists "2121" LEDs (2.1 mm). [I] Expect a lit dot of about 2 mm in a
  3 mm cell; a diffuser sheet in front is what would make a pixel fill its cell.
- Waveshare's Pi page covers the Pi 4B and Pi 5 only, wired with jumper cables (2 × 8-pin cables in
  the box), Raspberry Pi OS Bullseye, a build of hzeller's library. The Zero 2 W is not mentioned.
  Their Pi 4 demo flags: `--led-rows=64 --led-cols=64 --led-chain=1 --led-slowdown-gpio=4
  --led-no-hardware-pulse`. Their page names "RGB-Matrix-P4-64x64" as the included part, which looks
  like a copy error.
- The same page on 2026-12-09: still Pi 4B and Pi 5 only. It now clones Waveshare's own repository
  (`waveshareteam/RGB-Matrix-Px-xx`; its `example/Raspberry-Pi` is a copy of hzeller's library with
  the Pi 5 back ends) and gives Pi 5 flags with `--led-slowdown-gpio=2`. It says "It is recommended
  to set --led-slowdown-gpio to 4 or higher" for the Pi 4B. Nothing new for a Zero 2 W or a bonnet.
- Waveshare hints: swapped red/blue → `--led-rgb-sequence`; flicker → `--led-pwm-dither-bits=0`;
  "for long-term use, start brightness at 30–60".
- Siblings: P2 (128 mm, 5 V / 3 A, SKU 23706; GOB-coated 33838), P2.5 (160 mm, 23708), flexible P3
  (23710). Waveshare has no 4 mm 64×64; its P4 is 64×32 (256×128 mm, 1/16 scan).

### HUB75 interface

- 16-pin 2×8 header: R1 G1 B1 (upper half), R2 G2 B2 (lower half), row address A B C D E, CLK,
  LAT (strobe), OE (active low), GND. [V, hzeller `wiring.md`]
- "64x64 matrixes typically come in two kinds: with 5 address lines (A, B, C, D, E), or (A, B)". The
  five-line kind is the default row address type. [V, hzeller README]
- [I] The panel is shift registers with no frame memory: the host shifts in 64 bits per colour line
  for a row pair, latches, pulses OE, and repeats for 32 row pairs, hundreds of times a second. Colour
  depth comes from the OE pulse lengths, so timing jitter in the host shows as flicker.
- Level: "The RPi only has 3.3V logic output level, but many displays operated at 5V interprets these
  logic levels fine"; panels whose input buffers read 74HC245 (not HCT/AHCT) need a level shifter;
  "it is always a good idea to use the level shifters". [V, hzeller]
- Some panels show nothing until a chip init sequence is sent: panel type `FM6126A` or `FM6127`. [V]
- Power: "plan for ~3.5 Ampere per 32x32 panel"; "the quality of the output quickly gets erratic when
  voltage drops below 4.5V". [V, hzeller `wiring.md`]

### Adapter: Adafruit RGB Matrix Bonnet (product 3211) [V, Adafruit learn guide]

- Plugs onto the 2×20 header; on Zero-class boards "you may need to solder a header on the Pi board".
  One panel chain. "All these pins go thru a 74AHCT245 level shifter."
- Pins (library mapping `adafruit-hat`):

  | Signal | OE | CLK | LAT | A | B | C | D | E | R1 | G1 | B1 | R2 | G2 | B2 |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
  | BCM GPIO | 4 | 17 | 21 | 22 | 26 | 27 | 20 | 24 | 5 | 13 | 6 | 12 | 16 | 23 |

  `adafruit-hat-pwm` is the same with OE on GPIO18.
- Free pins: "SCL, SDA, RX, TX, #25, MOSI, MISO, SCLK, CE0, CE1, #19"; GPIO18 is free only without the
  PWM mod; GPIO24 is taken by E on a 64-row panel.
- **Address E (needed for 64 rows):** solder a blob on the bottom jumper so the middle pad is
  "shorted to **8**" for Adafruit's panels; for others "you might need to use 16 instead, check the
  datasheet".
  - Schematic (2026-12-09): the bonnet's HUB75 socket is 1 R1, 2 G1, 3 B1, 4 GND, 5 R2, 6 G2, 7 B2,
    8 E′, 9 A, 10 B, 11 C, 12 D, 13 CLK, 14 LAT, 15 OE, 16 E″. The solder jumper SJ1 connects E
    (GPIO24 through the level shifter) to pin 8 or to pin 16. **With the jumper open, pins 8 and 16
    are connected to nothing**, not even ground; only pin 4 grounds the ribbon.
  - **For our panel: bridge to "8".** The Waveshare header has E on pin 8 and ground on pin 16 (see
    the panel section). [I] Bridging to "16" would drive E into the panel's ground pin: a short on a
    level-shifter output whenever E is high, and no picture on the lower half.
- **"Quality" mod:** a jumper wire between GPIO4 and GPIO18, then mapping `adafruit-hat-pwm`. It uses
  the hardware pulse; on-board sound must be off (`snd_bcm2835` blacklisted). Without it
  ("convenience"): "There's an occasional bit of flicker."
- **Power.** DC jack → MAX4866 protection ("makes sure the voltage is not higher than 5.8V"; a 9 V,
  12 V or reverse-polarity plug "will not damage the bonnet, Pi and panels"; "does not protect against
  extreme damage") → terminal block "for the power output" to the panel. Green LED = 5 V good.
  - The guide's pinouts page says in one paragraph: "The driving Raspberry Pi must be powered
    separately, from the Pi's microUSB port, but we do have a 1A diode on board that will automatically
    power the Pi if/when the voltage drops. So if you want, just plug in the 5V wall adapter into the
    bonnet and it will automagically power up the Pi too!" The setup page adds: "its best to have it
    powered seperately".
  - **Schematic** ("Matrix Bonnet rev B", 2018-02-02, image and EagleCAD file read 2026-12-09):
    jack `5VIN` → Q2 (AON7401, P-channel) → Q1 (AON3414, N-channel) → rail `5.0V` → terminal block
    and green LED. IC3 (MAX4866) drives both gates. D1 (MBR120 Schottky) has its **anode on `5.0V`
    and its cathode on the Pi's 5 V pins**.
  - So the jack feeds the Pi through D1, and the Pi's own supply can never feed the panel. Jack and
    Pi micro-USB may both be connected: the diode keeps them apart, and the Pi runs from whichever
    is higher. This replaces the earlier guess.
  - [I] On the single supply the Pi gets the jack voltage minus the diode drop. An MBR120VLSFT1 drops
    at most 0.34 V at 1 A (onsemi datasheet); which MBR120 variant is fitted is not stated. With 5.0 V
    at the jack the Pi sees roughly 4.7 V, close to its undervoltage warning (question 14). Setting
    the lab supply a little above 5 V (below the 5.8 V cut-off) gives margin.
  - MAX4866 datasheet: over-voltage cut-off 5.8 V; **under-voltage lockout 4.15 V** for the MAX4866
    (2.85 V for the "L" parts; the schematic says "MAX4866T"). [I] If the voltage at the jack sags
    below about 4.15 V under load, the bonnet switches the panel off. A current limit set too low on
    the lab supply would look like that.
  - Both 74AHCT245 are supplied from the **Pi side** of the diode, with their enable tied to ground
    and the direction fixed. They drive the panel inputs whenever the Pi has power, also with the
    jack unplugged. Input high threshold 2 V (TI datasheet), so 3.3 V GPIO levels are in spec.
  - Also on the board: pads for +5 V, 3.3 V and GND (JP1) and a row of 25 pads with the GPIOs.
  - Sizing: "5V 2A at a minimum"; "pick up a 5V 4A power supply"; worst case "multiply the width of
    all the chained matrices * 0.12 Amps" (= 7.68 A for 64 wide, all white, full brightness; Waveshare
    rates the panel at 4 A).
  - Jack: the schematic labels it "2.1mm DC" (2026-12-09). [M] Centre positive, as on Adafruit's own
    5 V 4 A supply. The matrix power cable goes "red wire into the + side, and the black wire into
    the - side" of the terminal block.
- Adafruit names the Zero, Zero W/WH, A+, B+, Pi 2, 3 and 4 (not the Zero 2 W) and says the examples
  must run with `sudo`.
- "The 1-Wire interface as enabled by raspi-config will interfere with the operation of the matrix!
  By default it uses pin 4."
- The guide changed between the shop's PDF (2021-03-07, 26 pages) and the current one (2026-12-09,
  34 pages). The hardware pages are the same. New in the current one:
  - The installer is `rgb-matrix.py` (was `rgb-matrix.sh`), run inside a Python virtual environment
    on Bookworm or later. It downloads a pinned hzeller commit (`4e326c1`, "the first commit with
    Pi 5 (RP1) support") and can add `isolcpus=<last core>` to `cmdline.txt`. **We do not run it on
    our Pi**; it is kept in `docs/vendor/` to see what it changes.
  - A manual install section: `make` in the hzeller tree, then either blacklist `snd_bcm2835` in
    `/etc/modprobe.d/blacklist-rgb-matrix.conf` ("quality") or run with `--led-no-hardware-pulse`,
    or build with `make USER_DEFINES="-DDISABLE_HARDWARE_PULSES"` ("convenience").
  - Test command: `sudo ./demo --led-rows=32 --led-cols=32 --led-gpio-mapping=adafruit-hat -D 0`.
- Product page (2026-12-09): 66.4 × 30.7 × 13.1 mm, 14.6 g. Since 2025-09-12 the board has a new
  silkscreen and an 11.5 mm terminal block, so ours may look different from the rev B drawings.
  [I] The circuit is assumed unchanged; check the jumper labels "8" and "16" on the real board.
- Not chosen: the Triple LED Matrix Bonnet (product 6358). Slide switch for E, no soldering, the
  library's `regular` pinout with hardware pulse, but it uses every GPIO 2–27 and has no power input.

### Driver library: hzeller/rpi-rgb-led-matrix (C++) [V unless tagged]

- Supports "the Pi Zero, Raspberry Pi 2,3,4 and 5 with 40 pins"; "Rpi3 / Rpi3a / Rpi0 2wl will work
  for most displays". Bindings: C, Python, C#; a third-party Rust binding (`rpi-led-matrix`, wraps the
  C++ library, so not usable in our musl build).
- Must start as root ("it needs to access some low-level hardware at initialization time"), then
  drops privileges.
- On-board sound must be off: `dtparam=audio=off` in `/boot/firmware/config.txt` and
  `blacklist snd_bcm2835`; "The library actually exits if it finds this module to be loaded." Sound
  and the library share "the same internal hardware sub-system". "External USB sound adapters work";
  Bluetooth audio is not mentioned.
- "By default, refresh rate limiting uses busy waiting, which is CPU intensive". Flicker below about
  100 Hz; typical refresh is "in the hundreds of Hertz".
- Its tuning list includes `apt-get remove bluez bluez-firmware pi-bluetooth …`. **Do not follow
  that here**; it is why coexistence with our Bluetooth audio is an open question.
- Core isolation (README, read 2026-12-09): "the constant CPU use on an RPi is roughly 30-40% of one
  core"; on a loaded four-core Pi "you can reserve one core just for the refresh of the display" with
  `isolcpus=domain,managed_irq,3 nohz_full=3 rcu_nocbs=3 irqaffinity=0,1,2` at the end of
  `cmdline.txt`.
- `optimized-kernel/README.md` (read 2026-12-09): a prebuilt kernel (6.18.24) and a Trixie Lite image
  "for Raspberry Pi 4 / 3 / Zero 2W - 64-bit" against flicker, and a stronger `cmdline.txt` line that
  isolates cores 2 and 3. It also says "Low voltage on either the Raspberry Pi or Display can be a
  common cause of flicker." Not tried. [I] Both take CPU away from Soloist and the audio stack, so
  they are a last resort here (question 13).
- `regular` mapping, for reference (also the Triple Bonnet's): OE 18, CLK 17, LAT 4, A 22, B 23, C 24,
  D 25, E 15, R1 11, G1 27, B1 7, R2 8, G2 9, B2 10.
- [3P] A forum user needed `--led-slowdown-gpio` 3–4 on a Zero 2 W. [3P] Another reports the Zero 2 W
  real-time-kernel image crashing with a 64×64 demo while the sound driver was still loaded.

### Pure-Rust driver: crate `rpi-led-panel` 0.10.0 [V, source on `main` read 2026-12-02]

- A Rust rewrite of the hzeller library. README: "Use this if you want something that is easy to
  integrate into your Rust project but don't mind it being mostly untested." Released 2026-11-07, last
  commit 2026-11-14, 49 stars, no open issues. **Licence GPL-3.0.**
- Dependencies: `argh`, `memmap2`, `thread-priority`, `libc`, `strum`, `log`, optional
  `embedded-graphics` (default feature `drawing`). No build script. [I] Fits the static musl build;
  transitive dependencies were not audited.
- Chips: `BCM2708` (Pi 0/1), `BCM2709` (Pi 2/3), `BCM2711` (Pi 4). Detected from `/proc/cpuinfo`,
  then `/proc/device-tree/compatible`; `brcm,bcm2710` maps to `BCM2709`, so [I] the Zero 2 W is
  covered. Nobody reports running it on one. No Pi 5.
- Mappings: `AdafruitHat`, `AdafruitHatPwm`, `Regular`, `RegularPi1`, `Classic`, `ClassicPi1`, with the
  same pins as the tables above. Row setter `Direct` (default) drives A–E. Panel types `FM6126`,
  `FM6127` (default none).
- Opens `/dev/mem`, so it needs root; then drops to `daemon:daemon` unless `no_drop_privs`.
- OE on GPIO18 or 12 uses the hardware PWM and clock manager, and then start-up fails with
  `SoundModuleLoaded` while `snd_bcm2835` is loaded. OE on GPIO4 (`AdafruitHat`) uses a software pulse
  and has no such check. It also refuses GPIO4 while `w1_gpio` is loaded.
- The refresh thread is pinned to the last core (core 3), asks for `SCHED_FIFO` at maximum priority,
  writes `sched_rt_runtime_us` = 999000, sets that core's governor to `performance`, and busy-waits
  for short delays. It only suggests `isolcpus=3` in a log line.
- Refresh loop (source of 0.10.0, read 2026-12-10): per row pair and bit plane it clocks the data
  in, waits for the previous pulse to end, latches, then starts the next OE pulse. With the PWM
  mapping the pulse length is hardware; while waiting for a pulse longer than
  `min_sys_sleep_microseconds` (default 100) it sleeps in the kernel, which with 11 bits and 130 ns
  is once per row pair (only the top bit plane, 133 µs). After each frame it sleeps for what is
  left of `1 / refresh_rate`. **The default `refresh_rate` of 120 is above what our settings
  reach (104 Hz), so nothing is left and the frame period follows the load:** a slowed thread
  means longer frames and a dimmer picture. A `refresh_rate` below the natural rate gives a fixed
  frame period with slack. hzeller describes the same for its `--led-limit-refresh`: it mitigates
  "a faint flicker, which can happen due to hardware events (network access) or other situations
  such as other IO or heavy memory access by other processes", and "You trade a slightly slower
  refresh rate and display brightness for less visible flicker situations."
- Bit planes and brightness (source of 0.10.0, read 2026-12-10): the driver always computes 11
  plane times, `pwm_lsb_nanoseconds << plane`, and `pwm_bits` below 11 drops the **shortest**
  planes. So fewer bits alone hardly shorten a frame; halving `pwm_lsb_nanoseconds` does (allowed
  range 4–10,000). The PWM clock is 500 MHz divided by `(lsb / 2) / 2`, so 130 gives a real base
  of 128 ns and 65 gives 64 ns. `led_brightness` scales the pixel value on the CIE lightness
  scale before the cubic curve: light is proportional to `((L + 16) / 116)³` for a white pixel
  at setting `L` (above 8), so 40 gives 11 % and 51 gives 20 % of full scale.
- hzeller's `optimized-kernel/README.md` has an extra step for "Pi 3 / Zero 2W": it patches
  `drivers/irqchip/irq-bcm2836.c` so that peripheral interrupts stay on cores 0 and 1, and builds
  with full dynticks. On our stock kernel they are spread over all four cores (`SPIKE.md`).
- `RGBMatrixConfig` defaults: `rows` 64, `cols` 64, `refresh_rate` 120, `pwm_bits` 11,
  `pwm_lsb_nanoseconds` 130, `slowdown` auto (1 on BCM2709), `led_brightness` 100, `hardware_mapping`
  `Regular` (ours must be set to `AdafruitHat` or `AdafruitHatPwm`).
- Use: `let (mut matrix, mut canvas) = RGBMatrix::new(config)?;` then draw with `canvas.set_pixel(x, y,
  r, g, b)` and swap with `canvas = matrix.update_on_vsync(canvas)?;`.

### Options looked at and not taken

- Pimoroni Interstate 75 W (RP2350): a HUB75 driver board (PIO and DMA, USB-C, supports 64×64) that
  would let a microcontroller do the refresh. The user reports it deprecated and not purchasable
  (2026-12-02).
- No upstream Zephyr HUB75 driver turned up in a search; [I] Zephyr on a companion MCU would mean
  writing one.
- Divoom Pixoo-64: finished 64×64 product, 262×261 mm, Wi-Fi 2.4 GHz only, community-documented local
  HTTP API (`Draw/SendHttpGif`), about €142.

### Where to buy (Poland, as seen 2026-12-02)

Prices come from search-result snapshots; Kamami refuses automated page reads, so stock was not read.

- Kamami: panel 22100 149.00–151.02 zł gross; bonnet 3211 74.42 zł net (about 91.50 zł gross);
  P2.5 64×64 98–139 zł (snapshots disagree); P2 64×64 about 131.70 zł.
- Botland: its 64×64 panel and Interstate 75 pages lead to "withdrawn products".
- Elsewhere: panel 22100 €30.50 (Opencircuit), £28.80 (The Pi Hut); Waveshare direct P2.5 $25.99.

### Sources

- **Local copies of most of the documents below: `docs/vendor/`** (git-ignored; its `README.md` lists
  each file with its URL).
- Waveshare: https://docs.waveshare.com/RGB-Matrix-Px-64x64 · …/RGB-Matrix-Px-64x64/Raspberry-Pi ·
  …/Resources-And-Documents · …/FAQ · wiki https://www.waveshare.com/wiki/RGB-Matrix-P3-64x64 · shop
  https://www.waveshare.com/product/rgb-matrix-p3-64x64.htm · https://github.com/waveshareteam/RGB-Matrix-Px-xx
- Adafruit bonnet: https://learn.adafruit.com/adafruit-rgb-matrix-bonnet-for-raspberry-pi (pages
  `overview`, `pinouts`, `downloads`; whole guide as `.pdf` or `.md?view=all` on the same address) ·
  the shop's 2021 copy https://download.kamami.pl/p587206-adafruit-rgb-matrix-bonnet-for-raspberry-pi.pdf ·
  https://www.adafruit.com/product/3211 · PCB files (read 2026-12-09):
  https://github.com/adafruit/Adafruit-RGB-Matrix-Bonnet-PCB · installer:
  https://github.com/adafruit/Raspberry-Pi-Installer-Scripts (`rgb-matrix.py`)
- Datasheets for the bonnet's parts (MAX4866, SN74AHCT245, MBR120, AON7401): URLs in
  `docs/vendor/README.md`.
- Adafruit Triple bonnet: https://learn.adafruit.com/adafruit-triple-led-matrix-bonnet-for-raspberry-pi-with-hub75
- hzeller: https://github.com/hzeller/rpi-rgb-led-matrix (`README.md`, `wiring.md`, `adapter/README.md`,
  `optimized-kernel/README.md`, `lib/hardware-mapping.c`)
- Forum reports: https://rpi-rgb-led-matrix.discourse.group/t/works-on-zero-but-not-on-zero-2-w/871 ·
  …/t/crashing-rt-kernel-for-pizero2w-confirmation-help-requested/1218
- `rpi-led-panel`: https://github.com/EmbersArc/rpi_led_panel · https://lib.rs/crates/rpi-led-panel
- Kamami: https://kamami.pl/en/matrix/1180620-rgb-matrix-p3-64x64-rgb-64x64-led-matrix-display-3mm.html ·
  https://kamami.pl/en/matryce-led/587206-rgb-matrix-bonnet-matrix-display-extension-module-for-raspberry-pi-adafruit-3211-5906623430079.html
- Interstate 75 W: https://www.cnx-software.com/2025/02/06/pimoroni-interstate-75-w-rp2350-board-is-designed-for-hub75-led-matrix-panels/
- Pixoo-64: https://divoom.com/products/pixoo-64 · https://divoom.com/blogs/app-guide/pixoo-64-api-beginner-guide
- For the next lookup: `www.waveshare.com` (wiki and shop) and `kamami.pl` answered automated reads
  with HTTP 403 on 2026-12-02; `docs.waveshare.com`, `learn.adafruit.com`, raw GitHub files and
  `developer.spotify.com` could be read. Botland's old product pages redirect to "withdrawn products".
  On 2026-12-09 `www.waveshare.com` answered `curl` when it sent a browser `User-Agent`, and
  `download.kamami.pl`, `ti.com`, `onsemi.com` and `aosmd.com` served their PDFs directly.

## 8. Spotify Web API, for what Soloist does not offer (state read 2026-12-02) [V unless tagged]

Not used by the project today. It is the only official way to list the account's playlists or
listening history. Newest changelog entry on the site that day: July 2026.

- **Still available** (on the February 2026 "still available" list):
  - `GET /me/player/recently-played`, scope `user-read-recently-played`: up to 50 tracks, each with a
    `context` (`type`, `uri`; types artist, playlist, album, show). "Currently doesn't support podcast
    episodes." There is no endpoint for recently played playlists; [I] group the tracks by `context.uri`.
    The context has no name or image, so those need another lookup.
  - `GET /me/playlists`, scope `playlist-read-private`: `name`, `uri`, `images`, `owner`, … Image URLs
    "will expire in less than a day".
  - `PUT /me/player/play`, scope `user-modify-playback-state`: `context_uri` ("albums, artists &
    playlists"), optional `device_id`. "This API only works for users who have Spotify Premium."
  - `GET /me/player/devices`, `GET /me/player/currently-playing`.
- **Not in the reference index:** lyrics, music video, Canvas.
- **App access.** A new app is in development mode: the owner needs Premium, at most 5 allowlisted
  users, and since 2026-02-11 "a smaller set of supported endpoints". Development mode is meant "for
  personal projects for non-commercial use by individual developers". Extended quota is for
  organisations only (since 2025-05-15).
- **Authorisation.** Flows: authorization code, authorization code with PKCE, client credentials (no
  user data). **No device-code flow**: the user authorises once in a browser. Redirect URI must be
  HTTPS or a loopback IP literal (`http://127.0.0.1:PORT`); "localhost is not allowed".
- **Tokens.** Access token 1 hour. "Refresh tokens issued to apps registered in the Developer
  Dashboard have a lifetime of 6 months." "Refreshing an access token does not extend the refresh
  token's lifetime." [I] So an appliance needs a browser re-authorisation every six months.
- **Developer Policy** (effective 2025-05-15), lines that touch a display: III.6 "Do not synchronize
  any sound recordings with any visual media"; III.13 "Do not analyze the Spotify Content or the
  Spotify Service for any purpose"; II.4.1 displayed Spotify content must be attributed; II.4.2
  metadata and cover art "must be accompanied by a link back". No rule on lyrics was found. How these
  apply to a private single-user device was not assessed.
- **Lyrics from a third party** [3P, search results only]: LRCLIB has `/api/get` taking track, artist,
  album and duration and returning `syncedLyrics` (time-stamped lines). Whether it needs a key, and
  its terms, were not confirmed.
- Sources: https://developer.spotify.com/documentation/web-api (reference pages for the endpoints
  above; `concepts/quota-modes`, `concepts/authorization`, `concepts/redirect_uri`,
  `tutorials/refreshing-tokens`, `references/changes/february-2026` … `july-2026`) ·
  https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security ·
  https://developer.spotify.com/policy
