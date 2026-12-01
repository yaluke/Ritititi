# Pi spike log (step 3)

What was actually observed on the device. Newest entries at the end.

## Device

- Host `ritititi.local`, user `ritititi`, SSH with the Mac's `~/.ssh/id_ed25519` key.
- `sudo` needs the user's password, so root commands are run by the user (or via a tool the user sets up).
- Image: Raspberry Pi OS Lite 64-bit, Debian 13 (trixie), release 2026-12-01. glibc 2.41. BlueZ 5.82-1.1+rpt2.
- RAM: 415 MB total, about 160 MB free on a fresh boot before the audio stack is installed.

## 2026-12-01

- **Cross-compiled binary runs.** The static musl build from `make build` runs on the Pi and lists
  BlueZ objects over the system bus as the normal user. `/org/bluez/hci0` exposes `Adapter1` and `Media1`.
  This confirms the `bluetooth` group is not needed.
- `bluetooth`, `avahi-daemon` and `NetworkManager` are active on the stock image; time is NTP-synchronised.
- Installed by Claude (no root needed): `~/.config/wireplumber/wireplumber.conf.d/50-ritititi.conf`
  (from `deploy/wireplumber/`), `~/.local/bin/ritititi` (probe).
- Root steps done by the user: `apt install pipewire wireplumber libspa-0.2-bluetooth libatomic1`,
  `usermod -aG pipewire ritititi`, `loginctl enable-linger ritititi`, Wi-Fi power save off via `nmcli`, reboot.

### After reboot (audio stack check)

- Versions: PipeWire 1.4.2-1+rpt5, WirePlumber 0.5.8-2, libspa-0.2-bluetooth 1.4.2-1+rpt5.
- `Linger=yes`; `pipewire`, `wireplumber` user units active with nobody logged in. `pipewire-pulse` is
  also installed and active (pulled in as a recommended package).
- `filter-chain.service` was enabled and active; disabled with `systemctl --user disable --now`.
- **Drop-in works:** `bluetoothctl show` lists "Audio Source" and no "Audio Sink", "Handsfree" or
  "Headset". So seat monitoring is off and `bluez5.roles = [ a2dp_source ]` took effect.
- **A dummy sink exists.** `wpctl status` shows sink "Dummy Output" (`node.name = auto_null`,
  factory `support.null-audio-sink`) as the default when no real sink is present. This contradicts
  `REFERENCE.md` ("there is no dummy sink"). Consequence to test: a stream started before the speaker
  connects probably plays into the dummy sink and its audio is discarded, so pause/play gating may be
  needed (open question 2), and we must check the stream moves to the speaker when it appears.
- **Bluetooth is soft-blocked by rfkill on the stock image** (`PowerState: off-blocked`;
  `bluetoothctl power on` fails with `org.bluez.Error.Failed`). `rfkill unblock bluetooth` needs root.
  `install.sh` must include it.
- Wi-Fi power save: off. RAM free with the audio stack idle: about 175 MB of 415 MB.
- `journalctl --user` shows "No journal files were found" for the normal user; logs may need `sudo`.

### Speaker pairing

- Root step by the user: `sudo rfkill unblock bluetooth`. After it, `bluetoothctl power on` works as the normal user.
- Speaker: **TP-Link HA100 Bluetooth Music Receiver**, name `TP-Link_Music`, address `<speaker-address>`.
  No buttons; it is in pairing mode (white LED) only after power-on while nothing is connected. Default PIN
  per TP-Link's FAQ is `0000`, rarely asked for.
- **First pairing attempts failed** with `org.bluez.Error.AuthenticationFailed` (and
  `avdtp_connect_cb … Permission denied (13)` in the bluetoothd log). The receiver had left pairing mode.
  After a power cycle, pairing succeeded on the first try.
- What worked: an interactive `bluetoothctl` session fed over stdin — `agent KeyboardDisplay`,
  `default-agent`, `scan on`, wait 10 s, `pair <MAC>`, `trust <MAC>`. No PIN prompt appeared. Plain
  `bluetoothctl pair <MAC>` without an agent was only tried while the receiver was out of pairing mode,
  so it is unknown whether the agent is required.
- `bluetoothctl connect` → "Connection successful"; about 6 s later the sink exists:
  node `bluez_output.<speaker_address>.1`, `media.class = Audio/Sink`, codec `sbc`, `priority.session = 1010`.
- **The dummy sink disappears when the speaker sink appears**, and the speaker becomes the default sink.
- `pw-play` of a generated test tone exits 0 with the speaker as default sink, and **the user confirmed
  hearing it**. PipeWire → BlueZ → A2DP → HA100 works end to end.

### Soloist install

- Downloaded on the Pi from the official URL into `~/.local/share/ritititi/bin/soloist` (33 MB, no root).
  The tarball contains `soloist`, `CHANGELOG.md`, `THIRD_PARTY_LICENSES.txt`.
- `soloist --version` → `soloist 1.4.0.31 build 1796148121 (20261201) (gcedbef4d51) (linux/aarch64)`.
  Build date 2026-12-01, so this build expires around 2027-03-01.
- `ldd` shows nothing missing; only `libatomic.so.1` matched the audio-library filter, so Soloist does not
  link PipeWire or PulseAudio at load time (it must load them at runtime).

### Soloist first run and pairing with the account

- API key placed by the user in `~/.config/ritititi/soloist.env` (`DEVICE_NAME`, `SOLOIST_API_KEY`, mode 600).
- Started for the spike as a transient unit (key never on the SSH command line):
  `systemd-run --user --unit=soloist-spike -p EnvironmentFile=… -p StandardOutput=file:$HOME/soloist-spike.log
  /bin/sh -c 'exec soloist -n "$DEVICE_NAME" -k "$SOLOIST_API_KEY" -w 127.0.0.1:9091 -v'`.
  Event recording: `systemd-run --user --unit=ws-trace … ~/.local/bin/ritititi ws://127.0.0.1:9091` → `~/ws-trace.log`.
- Log on start: `websocket server listening on 127.0.0.1:9091`, `ready, device_name=Ritititi`,
  `waiting for login — connect to "Ritititi" from your Spotify app`, `Started ZeroConf service on port 55009 path /zc`.
- **avahi is not a problem.** With `avahi-daemon` running, the Mac sees the `_spotify-connect._tcp`
  advertisement (instance name = Soloist's device id) and the phone found "Ritititi". Open question 3: avahi stays.
- User picked "Ritititi" in the Spotify app: login and playback worked on the first try; music audible.
- **First-play volume was 40 %**, so `node.stream.default-playback-volume = 0.064` works (open question 4).
  The user then raised it to 100 % from the phone (`volume_changed` 50 → 100).
- The stream appears in PipeWire as node `spotify` / application `Spotify`, linked to the speaker sink.

Event order observed when the device is selected (matters for the reconciler):

1. `auth_state{logged_in:true, is_active:false}`
2. `track_changed`, `playback_changed{playing}`, several `playback_state` snapshots going
   `playing → idle → playing → buffering → playing`, **all with `is_active:false`**
3. only then `device_changed{is_active:true}`
4. `volume_changed` events when the phone's volume slider moves

So `playing` arrives before `is_active:true`. The reconciler must keep the latest `status` and `is_active`
separately and act when both hold; `device_changed` is the reliable activation signal.

### Speaker lost during playback (simulated with `bluetoothctl disconnect`)

- Within 4 s the "Dummy Output" sink reappears and the Spotify stream is relinked to it.
- **Soloist keeps playing into the dummy sink**: position advanced 4:08 → 4:16 and the next track started.
  No WebSocket event signals the loss of the speaker. Music is silently discarded.
- After `bluetoothctl connect`, the speaker sink returns (new node id) and **the stream moves back to it
  automatically** within 8 s. Playback continues at the then-current position.

Conclusions:

- Open question 1 (routing): the plain default-sink setup works. No `node.linger`, no loopback sink,
  no `--pipewire-device`.
- Open question 2 (gating): **needed.** The daemon must `pause` whenever Ritititi is active and playing
  but the speaker sink is absent, and resume once it is present.

### Footprint while playing

- RSS: soloist 55 MB, wireplumber 16 MB, pipewire 11 MB, bluetoothd 7 MB.
- `free -m`: 415 total, 227 used, 187 available. Load average 0.31.
