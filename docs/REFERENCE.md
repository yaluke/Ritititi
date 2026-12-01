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
- **Raspberry Pi Imager (2.0.12) must be run
  from an admin account**; from a standard account it fails with "failed to unmount disk". The SD card is
  `disk5` in the built-in SDXC reader (check with `diskutil list` before touching it).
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
