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

### `ritititi.local` stops resolving while Soloist runs

- Symptom: an SSH command to `ritititi.local` hung; the Pi was up and reachable at `192.168.1.122`.
- Test from the Mac with `dns-sd -G v4 ritititi.local`: **no answer while Soloist is running; answers
  again 3 s after Soloist is stopped** (tested once, clean result). avahi's log shows no conflict and it
  still claims `ritititi.local`. Both processes hold UDP 5353. SSH by name worked for the first minutes
  after Soloist started, presumably from the Mac's mDNS cache.
- So the avahi/Soloist conflict is real, but the other way round from the third-party report: Soloist's
  discovery works, avahi's hostname answers are lost.
- Consequence: **address the Pi by IP** (`ritititi@192.168.1.122`); a DHCP reservation in the router keeps
  it stable. Always pass `-o ConnectTimeout=8` to ssh/scp so a dead name cannot hang a command.

### Boot-time service

- `deploy/systemd/soloist.service` installed to `~/.config/systemd/user/` and enabled.
- `/run/systemd/timesync/synchronized` exists on this image, so the `ExecStartPre` wait is valid.
- `systemctl reboot` over SSH fails with "Interactive authentication required"; reboot needs `sudo`.
- rfkill: Bluetooth still "Soft blocked: no" before the reboot (persistence across reboot: see below).

### After reboot with `soloist.service` enabled (one minute after boot, before any login)

- `pipewire`, `wireplumber`, `soloist` user units all active; Soloist started 21:23:25, zero restarts.
- **Soloist restored its session**: `auth_state{logged_in:true}` without re-pairing; advertised on the LAN.
- Bluetooth: not soft-blocked (the `rfkill unblock` persists), powered, "Audio Source" registered;
  the speaker is still paired and trusted.
- The speaker is **not** connected after boot (the HA100 did not reconnect by itself), so the default
  sink is "Dummy Output". Connecting it is the daemon's job.
- `filter-chain.service` was active again: `systemctl --user disable` does not stick. Use
  `systemctl --user mask --now filter-chain.service` (done; `install.sh` must do the same).
- RAM one minute after boot: 247 MB available of 415 MB.

### Listening test

- User reported no dropouts during the first listening period (roughly 10 minutes, phone volume 100 %,
  normal Wi-Fi use). A longer soak under Wi-Fi load has not been done yet (open question 5).

## Current state of the Pi (2026-12-01, end of step 3)

- Address `ritititi@192.168.1.122` (DHCP; the user was advised to reserve it in the router). User `ritititi`.
- Files in the home directory:
  - `~/.config/ritititi/soloist.env` — device name and API key (secret, mode 600)
  - `~/.config/systemd/user/soloist.service` — enabled; `filter-chain.service` masked
  - `~/.config/wireplumber/wireplumber.conf.d/50-ritititi.conf`
  - `~/.local/share/ritititi/bin/soloist` — Soloist 1.4.0.31 (expires about 2027-03-01)
  - `~/.local/bin/ritititi` — the probe binary, to be replaced by the daemon
  - `~/.local/share/soloist/` — Soloist's session (paired with the user's account); `~/.cache/soloist/` — cache
  - `~/soloist-spike.log`, `~/ws-trace.log` — leftovers from the spike, safe to delete
- Soloist logs: `journalctl _SYSTEMD_USER_UNIT=soloist.service` (works as the normal user).
- No update timer yet. The daemon was added in step 4 (see "Daemon on the Pi" below), so picking
  "Ritititi" in Spotify is enough; the speaker no longer needs connecting by hand.

## Provisioning steps that worked (source for `deploy/install.sh`)

As root:

```
apt update && apt install -y pipewire wireplumber libspa-0.2-bluetooth libatomic1
usermod -aG pipewire ritititi
loginctl enable-linger ritititi
nmcli connection modify "<wifi connection name>" 802-11-wireless.powersave 2
rfkill unblock bluetooth
reboot
```

As the user:

```
install -D deploy/wireplumber/50-ritititi.conf ~/.config/wireplumber/wireplumber.conf.d/50-ritititi.conf
systemctl --user mask --now filter-chain.service
# Soloist: download https://soloist-builds.spotifycdn.com/soloist_release_arm64.tar.gz, extract,
#   install -m 755 soloist ~/.local/share/ritititi/bin/soloist
# API key (typed by the user, never echoed):
#   read -rs KEY && printf 'DEVICE_NAME=Ritititi\nSOLOIST_API_KEY=%s\n' "$KEY" > ~/.config/ritititi/soloist.env && chmod 600 ~/.config/ritititi/soloist.env
install -D deploy/systemd/soloist.service ~/.config/systemd/user/soloist.service
systemctl --user daemon-reload && systemctl --user enable --now soloist.service
```

Speaker pairing (speaker freshly powered on, white LED), in an interactive `bluetoothctl`:
`agent KeyboardDisplay`, `default-agent`, `scan on`, wait about 10 s, `pair <MAC>`, `trust <MAC>`, `connect <MAC>`.

First use: pick "Ritititi" in the Spotify app on the same Wi-Fi; this pairs Soloist with the account once.

## Daemon on the Pi (2026-12-01, step 4)

Driven over SSH with `soloist ctl` and `bluetoothctl`; nobody touched the phone or the speaker (HA100
powered on throughout). Times are from the journal of `ritititi.service` and `soloist.service`.

- **Activate with the speaker disconnected** (`ctl activate`, `ctl play`): `pause` sent 3 ms after
  `buffering` was reported, Soloist paused 100 ms later; `Connect()` returned after 3.9 s, sink present
  0.5 s after that, `play` sent 1.9 s later. 6.4 s from pause to playing; stream linked to `TP-Link_Music`.
- **Daemon restarted while playing:** no pause, no reconnect; music not interrupted (per the logs).
- **Link dropped mid-track** (`bluetoothctl disconnect`): paused, reconnected and resumed in 6 s.
  The loss was noticed about 3 s after the command was issued (the disconnect itself takes 2–3 s).
- **Idle release** (tested with `idle_disconnect_s = 20`, since restored to 600): speaker released after
  20 s paused; `ctl play` afterwards → pause, reconnect, resume in 6.8 s.
- **Connect window expiry** (daemon run by hand with an unknown address): `Connect()` retried every 2 s,
  after 30 s `deactivate`; Soloist logged "no longer active device" and stayed paused.
- **Recovery:** `systemctl --user kill -s KILL soloist.service` → daemon logs the lost connection and is
  reconnected 6 s later (Soloist restores its session, logged in, not active).
  `kill -s KILL ritititi.service` → restarted by systemd after 3 s.
- Daemon RSS 2.7 MB.
- **Volume:** on `play` Soloist logged "volume changed to 100%", the level the user set from the phone
  during the spike. The 40 % WirePlumber default only applies to the very first play; Soloist then
  remembers the user's level. Sink volume was 0.76 at the time.
- WirePlumber also lists the Pi's V4L2 video devices (`bcm2835-isp`, codec). Harmless; could be switched
  off in the drop-in to save a little RAM (not tried).

Files added on the Pi: `~/.config/ritititi/config.toml` (HA100, 30 s / 600 s),
`~/.config/systemd/user/ritititi.service` (enabled), `~/.local/bin/ritititi` (the daemon, replaces the probe).

### Retest with the user listening (2026-12-01, about 22:10)

- **Simulated link drop** (`bluetoothctl disconnect` while playing): paused 80 ms after the loss was seen,
  `play` sent 7 s later. The user heard the music stop and come back **with a small glitch at the resume**.
  Cause not investigated (candidates: the 1 s settle time is too short, or the A2DP stream start itself).
- **HA100 really unplugged and plugged back in:** loss seen at 22:13:17.30, paused 75 ms later,
  `Connect()` succeeded 3.7 s after that, sink 0.4 s later, `play` at 22:13:23.29. The user heard the
  music return 10–15 s after plugging it back in. The time between pulling the plug and the Pi noticing
  is not known; music played during it is lost (Bluetooth link supervision timeout, not ours to shorten
  from the daemon).
- During that reconnect bluetoothd logged `policy.c:reconnect_timeout() Reconnecting services failed:
  Device or resource busy (16)`: its own auto-reconnect ran into our `Connect()`. No visible effect.
- **HA100 unplugged and left off:** the user announced unplugging at about 22:15:05; the Pi saw the loss
  at 22:15:28.30 (so roughly 20 s of music went nowhere), paused 75 ms later, logged one
  `connect failed, retrying: org.bluez.Error.Failed: br-connection-page-timeout` (repeats suppressed, as
  intended), and at 22:15:59.29 sent `deactivate`; Soloist logged "no longer active device" 40 ms later.
  Afterwards `ctl status` showed `active device: no`, while `ctl now` showed
  `buffering | 4:47 / 4:32` (a position past the end of the track). Not understood; the daemon ignores
  playback state while not active, so it has no effect.
  Explained by the next entry: the account had started playing on another device (the phone), which
  Soloist reports as `buffering`/`playing` with `is_active:false`.
- **Ritititi picked on the phone with the HA100 still unplugged:** `became active device` at
  22:16:41.18, `pause` sent 2 ms later and effective after 80 ms, 30 s of failed connects, `deactivate` at
  22:17:11.29, "no longer active device". End state: paused, not active, stream on "Dummy Output".
  The user saw the phone show music as playing at some point during this. No `connect failed` line was
  logged in this window because the error text was the same as in the previous window (fixed in the
  source afterwards: the de-duplication is reset when a window ends; not yet deployed).
- **HA100 plugged back in while Ritititi was idle:** at 22:19:52 the link came up with no `Connect()`
  from the daemon (the HA100 or BlueZ's own reconnect policy did it; the device is trusted), and the sink
  followed 1 s later. So the HA100 does reconnect by itself after a link loss, unlike after a Pi reboot.
- **Transfers phone ↔ Ritititi** (three activations, two hand-offs to the phone, 22:20–22:22): the daemon
  sent no command and touched nothing. On hand-off Soloist reports `is_active:false` and keeps `playing`;
  the speaker stays connected (the idle timer would release it after 10 minutes). Coming back, playback
  starts at once because the sink is there. The activation sequence is again
  `idle → buffering → playing` with `is_active:false`, then `device_changed{true}` about 0.3 s later.
- **Switching off only the amplifier/speakers behind the HA100 is invisible to the Pi**: the receiver
  stays powered, the link stays up, Soloist keeps playing. Nothing the daemon can detect.

## Step 5 on the Pi (2026-12-01)

- The user ran `make install` from the Mac (through a shell without a terminal). On the already
  provisioned Pi `install.sh` asked nothing, needed no sudo, and changed only: `soloist-update.sh`
  (new), `soloist.service` (now with `OnFailure=`), `soloist-update.service` and `.timer` (new, timer
  enabled). Music was playing throughout; `soloist.service` and `ritititi.service` were not restarted
  (their start times stayed at 21:41).
- The timer fired at once (its 3-minute startup delay had long passed) and the updater logged
  "music is playing, not checking now", exit 0. Next run scheduled Mon 2026-12-07 04:12.
- `systemctl --user show soloist.service -p OnFailure` → `soloist-update.service`.
- **Real updater runs** (music paused with `ctl pause` first). With the first version of the script
  (ETag) both runs downloaded the full file: the CDN ignores `If-None-Match`. After switching to
  `If-Modified-Since`: run 1 downloaded (11 s) and logged "already installed: soloist 1.4.0.31 …",
  writing `soloist.stamp` with the server's date; run 2 took 1 s and logged "no new build on the
  server". Soloist was not restarted by either.
- **Expired-build path (verification item 9):** `soloist` replaced by a script that exits 10, then
  `systemctl --user restart soloist.service`. systemd: "Main process exited, status=10", "Failed with
  result 'exit-code'", "Triggering OnFailure= dependencies". The updater downloaded and installed the
  real build 21 s later, restarted the unit, and after its 15 s check logged "soloist.service is running
  with the new build". 36 s from failure to done. Soloist restored its session (logged in, not active);
  the daemon reconnected to the WebSocket by itself. Test leftovers removed.
- The daemon's log fix (de-duplication reset per connect window) was deployed at 22:24 with
  `make deploy`; the daemon restarted while music played and playback was not paused.
- Not observed: a swap to a genuinely newer build, the rollback, a fresh image.

Files added on the Pi: `~/.local/share/ritititi/soloist.stamp`, `~/.local/share/ritititi/bin/soloist-update.sh`,
`~/.config/systemd/user/soloist-update.{service,timer}`, `~/ritititi-install/` (copy of `deploy/` plus
the binary, left by `make install`; safe to delete).

## Reboot with everything enabled (2026-12-01, about 22:29)

The user ran `sudo reboot` and picked "Ritititi" on the phone soon after.

- `pipewire`, `wireplumber`, `soloist-update.timer` active 40 s after boot; no failed units;
  Wi-Fi power save off; Bluetooth powered; RAM 258 MB available.
- **Soloist started only when the clock synchronised**, at 22:31:34, 1 s after timesyncd's "Initial clock
  synchronization" (the third NTP pool server answered). Wi-Fi had been up since 22:29:22 by the
  pre-sync clock; the clock was stepped at sync, so the real wait is not known exactly but was more
  than a minute. `ritititi.service` is ordered `After=soloist.service`, so it also started at 22:31:35.
  Soloist restored its session and was logged in 1.5 s after starting.
- The first updater run after boot was scheduled 20 min out: `RandomizedDelaySec=30min` also applies
  to the `OnStartupSec=3min` trigger.
- **Bug found: half-open Bluetooth link.** At 22:31:40 the HA100 reconnected by itself
  (`Device1.Connected` true, no `Connect()` from us), but no sink appeared; bluetoothd logged
  `avdtp.c:cancel_request() Discover: Connection timed out (110)` 6 s later. The daemon, as written
  then, only waits when the link is up without a sink. The user became active at 22:31:41 and pressed
  play three times; each time the daemon paused again ("speaker not ready"). At 22:32:10 the state was
  still `connected, no sink`, stream on "Dummy Output", paused. (At 22:19:52 the same self-reconnect had
  produced a sink within 1 s, so this is intermittent.)
- Fix in the source (decision D24, unit-tested, **not yet deployed or tried on the device**): a link
  that is up for 8 s without a sink is disconnected, and the normal `Connect()` path then brings it up.
- **Right after that the Pi stopped answering** ping and SSH at 192.168.1.122 (22:33 onwards; the Mac
  still had its ARP entry). The user power-cycled it at about 22:34.
- **The cause cannot be determined: the journal is volatile.** Raspberry Pi OS ships
  `/usr/lib/systemd/journald.conf.d/40-rpi-volatile-storage.conf` with `Storage=volatile`, so
  `journalctl -b -1` has nothing and the logs of the hung boot are gone. Seen once; it followed the
  half-open Bluetooth link by a minute or two, which may or may not be related (shared radio).
- **Boot after the power cycle (22:34:20):** all units active, none failed, `vcgencmd get_throttled` =
  `0x0`, Soloist logged in, daemon connected to it, speaker not connected (the HA100 did not reconnect
  by itself this time), nothing wrong in the kernel log. Again Soloist started 1 s after the clock
  synchronised, and again it was the third pool server (`2.debian.pool.ntp.org`) that answered, about
  1.5–2 minutes after boot. So after a boot, Ritititi takes roughly 2 minutes to appear in Spotify.

### After the power cycle: the HA100's audio channel does not come up (22:37–22:39; cured by restarting the HA100)

- The user reported "cannot switch to Ritititi". The Pi was up and Soloist did become the active device
  (22:37:49 and 22:38:16); each time the daemon paused, could not get a sink within 30 s, and
  deactivated. From the phone that looks like the switch failing.
- Every attempt, including the daemon's own fresh `Connect()` calls, ended with the link up
  (`Connected: yes`) and no sink. bluetoothd: `avdtp.c:cancel_request() Discover: Connection timed out
  (110)` five times, `avdtp_connect_cb() connect to <speaker-address>: Connection reset by peer (104)`
  twice, and one `Connect()` error `org.bluez.Error.Failed: br-connection-unknown`.
  **So a fresh `Connect()` does not always cure the half-open state; D24's premise is unproven.**
- Ruled out: the Pi's Bluetooth address (controller is `B8:27:EB:…`, the real one; the kernel line
  "Using default device address (43:43:a1:12:1f:ac)" is printed at every boot before the address is
  set), the bond (`Paired`, `Bonded`, `Trusted` all yes), the WirePlumber endpoint (`A2DPSource/sbc`
  registered at 22:34:50), Wi-Fi (−46 dBm, 65 Mbit/s), memory (236 MB available).
- Working theory, **not confirmed**: the HA100 does not answer A2DP signalling because it is held by
  another source. It worked all evening until the Pi's first reboot; while the Pi was down the HA100 was
  free, and a phone or computer that was paired with it earlier may have connected to it. To check:
  that device's Bluetooth settings, or power-cycle the HA100 with other paired devices' Bluetooth off.
- **Resolved by power-cycling the HA100** (the user, about 22:42). It reconnected to the Pi by itself at
  22:42:42 and the sink was there 1 s later; the user picked Ritititi at 22:43:42 and it played at once,
  stream linked to `TP-Link_Music`. Nothing was changed on the Pi. So the fault was in the HA100's
  state, starting around the Pi's first reboot; whether another device was holding it is not known.
  Practical rule: **link up but no sink, repeatedly → power-cycle the receiver.** The daemon cannot fix
  this state; it ends each attempt by giving playback back after 30 s.

## Display bring-up (2026-12-09, step 6)

Hardware as connected by the user: jumper E bridged to "8", bonnet on the Pi's header, ribbon to the
panel's input, panel power cable in the bonnet's terminal block, lab supply on the bonnet's jack.

- **First power-up, lab supply only (about 20:25):** the supply showed 0 A. The Pi did not answer
  ping or SSH for 90 s and was not on the network under another address. So no power reached the
  Pi through the bonnet. Cause not found yet (to check: the bonnet's green LED, the plug's polarity,
  the voltage against the 4.15–5.8 V window; `REFERENCE.md` section 7).
- **Second power-up, Pi also on its own USB supply (20:35):** the Pi booted normally with the bonnet
  mounted. One minute after boot: `vcgencmd get_throttled` = `0x0`, `soloist.service` and
  `ritititi.service` active.
- Idle state of the bonnet's pins, read with `pinctrl get`: all fifteen are inputs. GPIO4 (OE), 5
  and 6 read high, the others low. OE high means the LEDs are off, so a dark panel that draws
  almost nothing is the expected idle state before any driver runs.
- `snd_bcm2835` is loaded (`dtparam=audio=on` in `config.txt`); `w1_gpio` is not.
- Test program: `spike/display-test/` (crate `rpi-led-panel` 0.10.0, mapping `AdafruitHat`,
  brightness 30 %). It cross-compiles to a static `aarch64-unknown-linux-musl` binary of about
  1 MB with `cargo build --release --target aarch64-unknown-linux-musl` in that folder, which
  settles that the crate fits the build (pure Rust, no C library).
- **First run of the test program (20:49:22–20:50:10), as root, Pi on USB power, Soloist idle:**
  the driver started on the Zero 2 W (chip detection worked, no error), ran all six patterns and
  exited 0. Measured refresh rate **97–99 Hz** with the defaults (11 PWM bits, slowdown auto,
  target 120 Hz), so the Pi does not reach the target; hzeller names about 100 Hz as the flicker
  limit. `get_throttled` = `0x0` afterwards, 40.8 °C, nothing from `soloist.service`,
  `ritititi.service` or the kernel in the journal during the run. The driver's only message was
  its `isolcpus=3` suggestion.
  - **What the user saw:** the panel lit up; the fills were red, green, blue in that order; the
    corner blocks and the diagonal were where the program says; the grid showed all lines, none
    missing or doubled. So the jumper on "8" is right (all five address lines work), the colour
    order is RGB, the picture is not mirrored or rotated, and **the panel needs no init sequence**.
  - Flicker: in the gradient the user "could see blinking leds here and there". Not characterised
    yet (which brightness range, same LEDs or random).
  - Power (user's reading of the lab supply, panel only, Pi on USB): about **1 W with the panel
    dark, about 2 W during the patterns** at 30 % brightness. [I] Roughly 0.2 A idle and 0.4 A
    with a third-brightness picture, far below the 4 A rating.
  - The lab supply does feed the panel through the jack. Why the very first power-up showed 0 A is
    still not explained.
- **Gradient with four settings (20:54:02–20:54:50),** 12 s each, marked on the panel with 1–4
  white blocks (`--tag`). Refresh rates measured by the driver:

  | Run | Settings | Refresh |
  |---|---|---|
  | 1 | defaults (11 PWM bits, slowdown auto) | 98 Hz |
  | 2 | `--slowdown 2` | 93 Hz |
  | 3 | `--pwm-bits 8` | 103 Hz |
  | 4 | `--slowdown 2 --pwm-bits 8` | 100 Hz |

  `get_throttled` = `0x0`. [I] Fewer PWM bits barely raise the rate, so the frame time is set by
  the long pulses of the high bits (`pwm_lsb_nanoseconds`, default 130), not by the data clocking.
  To get well above 100 Hz, lower that value or use the driver's `dither_bits`; the test program
  has no option for either yet.
- The same four runs were repeated at 20:56:57 and 20:59:41 with the same rates. **What the user saw:**
  runs 1 and 3 (slowdown auto): blinking over the whole panel, also in the left columns that
  should be black; runs 2 and 4 (`--slowdown 2`): blinking over the lit area, none in the black
  columns. One dark column on the left with 11 bits and eight with 8 bits is expected (the
  gradient starts at black). [I] Two causes: data errors at slowdown 1, cured by **slowdown 2**;
  and brightness jitter that remains, probably the software-timed OE pulse on GPIO4.
- **Three more runs (21:02:58–21:03:28),** 10 s each: red fill at slowdown 2 (92 Hz), gradient at
  slowdown 3 (89 Hz), gradient at slowdown 2 with 5 PWM bits (109 Hz). `get_throttled` = `0x0`.
  Repeated at 21:04:46 with the same rates. **What the user saw:** red fill "quite good, but still
  some blinking"; gradient at slowdown 3 blinks; gradient with 5 bits blinks less, and only the
  right quarter is lit (expected: the dark steps round down to off). [I] Fewer short pulses help
  but even a full-brightness fill is not steady, so the jitter is in the frame timing as a whole,
  not only in the shortest pulses. Next candidates: `isolcpus=3`, then hardware pulses.
- **`isolcpus=3` added (about 21:06, with the user's OK):** appended to
  `/boot/firmware/cmdline.txt` on the Pi, original saved as `cmdline.txt.bak` beside it, Pi
  rebooted. At 21:08 `/sys/devices/system/cpu/isolated` reads `3`, `get_throttled` = `0x0`, both
  services active. To undo: copy the backup over the file and reboot. **The three patterns have
  not been rerun yet** (two attempts got no sudo password: the Touch ID prompt was not answered).
- **Rerun with `isolcpus=3` (21:31:32–21:32:02):** same rates (92, 89, 109 Hz), `get_throttled` =
  `0x0`. The user: "I can not see difference - still blinking". So reserving the core does not cure
  it. `isolcpus=3` is still in `cmdline.txt`; decide later whether it stays.
- **Hardware pulses, prepared (about 21:35, user: "let's check hw way"):** `dtparam=audio=on`
  changed to `dtparam=audio=off` in `/boot/firmware/config.txt` (original saved as
  `config.txt.bak`), so `snd_bcm2835` is not loaded at the next boot, then the Pi was shut down
  with `systemctl poweroff`. **The user solders a wire between GPIO4 and GPIO18 on the bonnet**
  with both supplies off. After power-up: check `lsmod` for `snd_bcm2835`, then run
  `display-test --mapping hat-pwm --slowdown 2`. Not done yet.
- **Wire soldered, Pi powered up (21:42):** GPIO18 reads high like GPIO4, so the wire is in place.
  **`dtparam=audio=off` alone does not keep `snd_bcm2835` out**: the module was still loaded (with
  no sound card of its own; only `vc4-hdmi` exists). Fixed with `modprobe -r snd_bcm2835` and a new
  file `/etc/modprobe.d/blacklist-rgb-matrix.conf` containing `blacklist snd_bcm2835` (the method
  from Adafruit's guide). Whether the blacklist holds over a reboot is not checked yet.
- **First run with hardware pulses (21:43:15–21:43:45),** `--mapping hat-pwm --slowdown 2`: the
  driver started without complaint. Refresh: red fill 104 Hz, gradient 107 Hz, gradient with 5 bits
  119 Hz (before, with software pulses: 92, 93, 109). `get_throttled` = `0x0`. **The user: "now
  looks much better - I cannot see blinking."** So the cure is the GPIO4–GPIO18 wire with the
  `AdafruitHatPwm` mapping and slowdown 2 (question 12). `isolcpus=3` was also set during this run;
  whether it is still needed with hardware pulses is not tested.
- **Single supply (about 21:45):** the user unplugged the Pi's USB supply while it was running. The
  Pi kept running from the bonnet's jack without a reboot (uptime continuous since 21:42), and at
  21:46 `get_throttled` = `0x0`, which also means no undervoltage since boot; both services active.
  Panel dark at that time. Not tested yet: a bright picture on the single supply. The user does
  not know why the first power-up of the day (lab supply only, 0 A) failed; it is unexplained.
- **Bright pictures on the single supply (21:48:15–21:48:50),** lab supply at 5.0 V, hardware
  pulses, slowdown 2: red, green and blue fills at 60 % and at 100 % brightness, then the gradient
  at 100 %, 5 s each. `get_throttled` = `0x0` after every one, 104–106 Hz, no reboot. Not shown: a
  full white screen, the worst case. The lab supply's current readings: not reported yet.
- **Reboot on the single supply (about 21:49):** the Pi came back by itself; at 21:50
  `snd_bcm2835` is not loaded, so **the blacklist file holds**; `isolated` = `3`, `get_throttled` =
  `0x0`, both services active.
- **Display together with music (21:51:33–21:53:33):** the user played a track through Ritititi
  at volume 75 %; the test program looped all six patterns for 120 s (hardware pulses, slowdown 2,
  30 % brightness, single supply, `isolcpus=3`). Refresh 103–106 Hz in all eleven pattern rounds,
  `get_throttled` = `0x0`. Soloist's log shows the playback position advancing exactly 10 s every
  10 s through the whole run, with no reconnect, pause or error from Soloist, the daemon, PipeWire
  or the kernel. So the logs show no disturbance in either direction. **The user: "no dropouts,
  panel steady".** Question 13 answered for this setup.
- **`isolcpus=3` removed again (about 21:54)** from `cmdline.txt` and the Pi rebooted, to test
  whether hardware pulses are enough without it. At 21:55: no isolated core, `snd_bcm2835` not
  loaded, `get_throttled` = `0x0`, both services active.
- **Music test without `isolcpus` (21:59:51–22:01:51):** same 120 s loop while a track played.
  Refresh 102–106 Hz (with the core reserved: 103–106), `get_throttled` = `0x0`. Soloist logged
  "playing" every 10 s without a gap and nothing else; no lines from the daemon, PipeWire,
  WirePlumber or the kernel. **The user: "no dropouts, panel steady".** So `isolcpus=3` is not
  needed with hardware pulses and stays out of `cmdline.txt` (`cmdline.txt.bak` is still there).
- **Full white on the single supply (22:02:28–22:02:46),** lab supply at 5.0 V: the test program
  got a `white` pattern; shown at 30 %, 60 % and 100 % brightness, 6 s each. `get_throttled` =
  `0x0` after each step, 101–103 Hz, no reboot. So one 5 V supply through the bonnet carries the
  Pi and the panel at its highest load, as far as the Pi's undervoltage flag tells. **The lab
  supply showed about 4 A at full white** (user's reading, 100 % brightness, Pi included).
- **What Soloist delivers for covers (22:04, `soloist ctl trace`):** the `playback_state` snapshot
  has four cover entries, `small`, `default`, `large`, `xlarge`, all on `https://i.scdn.co/image/…`.
  The `small` one downloaded with `curl` in 0.18 s: `image/jpeg`, about 3 kB, **64×64 pixels**.
- **First run of `ritititi-display` (22:07:53–22:09:23),** started by hand as root from
  `~/ritititi-display` for 90 s while music played: driver started, connected to Soloist, logged
  ten cover changes, went dark and stopped on SIGTERM. `get_throttled` = `0x0`. Repeated at
  22:10:21 (14 changes). **The user: "covers ok, I was skipping tracks".**
- **Installed as a service (22:13:28, user: "install the service"):** binary in
  `/usr/local/bin/ritititi-display`, unit `/etc/systemd/system/ritititi-display.service` (from
  `deploy/systemd/`), enabled and started. It runs as user `daemon`, connected to Soloist and
  showed a cover at once; its CPU use with a still picture was below what `top` shows.
  `get_throttled` = `0x0`.
- **Reboot with the service enabled (about 22:16):** `ritititi-display.service` started by itself
  at 22:16:41, found Soloist not yet listening ("Connection refused", one warning), kept retrying
  and connected at 22:17:05, 24 s later, when Soloist was up. At 22:17:10 all three services were
  active and `get_throttled` = `0x0`. No cover yet at that point because nothing was playing
  after the reboot; a cover after a reboot is still to be seen by the user.
  Logs: `journalctl -u ritititi-display.service`. To remove: `sudo systemctl disable --now
  ritititi-display.service`, then delete the two files.
  - State left behind until the next reboot: the bonnet pins stay outputs with OE high (LEDs
    off), `sched_rt_runtime_us` = 999000, and the frequency governor is `performance` on **all**
    cores, not only core 3 (the cores share one policy).
- Root commands were run from the Mac with `ssh-sudo` (see `CLAUDE.md`, "Hardware"). The first
  attempt failed with "sudo: no password was provided" because the tool's helper scripts were not
  installed on the Mac yet; after its install step it worked.

## Display: brief dimming (2026-12-10)

The user: "sometimes there is a glitch - whole picture dims for a fraction of a second". Analysed
read-only between 21:54 and 22:17 with music playing and a cover on the panel (kernel
`6.18.60+rpt-rpi-v8`, `PREEMPT`, `HZ` 250; the Pi had been up for 7 minutes at the start).

**How it was measured.** The LED on-times are timed by the PWM hardware; the time between them is
set by the driver's refresh thread. If that thread is slowed, a frame takes longer and the panel is
dark for the extra time, so the whole picture is dimmer. The thread sleeps once per row pair (32
times per frame with our settings), so the count of its timeslices in
`/proc/<pid>/task/<tid>/schedstat` counts the rows drawn. `spike/display-test/refresh-sampler.py`
samples that count every 2 ms and prints frame times, the dips and what the system did during
them. It needs no root: `ssh <pi> 'python3 -I - 180' < spike/display-test/refresh-sampler.py`.
(With the fixed rate of D30 the thread sleeps once per frame instead; the script then takes the
rate as a second argument, `180 120`, and works from the wake-up times.)

**Ruled out [V]:**
- The display program: it touches the panel only at a new cover; no "dark" line, no restart
  (`NRestarts=0`), no reconnect in its journal.
- Power and heat: `get_throttled` = `0x0`, 44.5 °C, governor `performance`, 1000 MHz.
- Preemption: the refresh thread is `SCHED_FIFO` 99 on core 3. In four minutes it had 0
  involuntary context switches (3 since its start) and waited for the CPU for 20 ms in total, at
  most 0.13 ms in any 50 ms.
- Memory: 232 MB available, swap unused, 0 major page faults in the refresh thread.

**Found [V]:**
- Undisturbed frame 9.58 ms (104.4 Hz). In a quiet three minutes (22:12:41–22:15:41, no track
  change): 90 % of frames under 9.92 ms, 99 % under 10.79, 99.9 % under 14.13, longest 18.96;
  0.63 % of the time lost.
- **Every 5 s the picture is 10–18 % darker for about 0.12 s.** 36 of the 40 dips in those three
  minutes sat on the 5-second grid. The cause is our own daemon: `ritititi.service` starts
  `pw-dump` every 5 s while the speaker is connected (`SINK_RECHECK_TICKS` in `src/main.rs`); the
  process starts were caught at 22:10:00.0, :05.0, :10.0, :15.0, :20.0.
- **Any burst of work on the other cores does the same**, stronger the heavier it is:
  - track change (21:59:25–21:59:36, new track at 21:59:28.4, new cover at 21:59:28.7): many
    50 ms windows 6–36 % darker over about 11 s;
  - a Wi-Fi download burst by Soloist (22:04:56–22:04:57, 2.5–3 MB/s): 6–16 % darker for over a
    second;
  - about 250 process starts per second (a shell loop of ours over SSH, 22:04:20–22:04:21):
    15–35 % darker for 1.7 s. **So SSH commands on the Pi dim the panel too**, which matters when
    the user judges the picture while Claude inspects the Pi.
- The slowdown happens while the thread is running: in a dip its CPU time per 50 ms goes up (48.5
  of 51 ms instead of 46.5) and its progress goes down. There are few discrete stalls (10 of
  1.5 ms or more in 200 s, the longest 11 ms); mostly every row takes a little longer.
- It is not a neighbour on core 3: three of four `pw-dump` runs never ran on core 3 and the dip
  came all the same; no long-lived task was preempted more than 132 times in 21 s.
- Peripheral interrupts are spread evenly over all four cores on this chip (Bluetooth UART
  945,132 / 945,241 / 945,187 / 945,172 after 13 minutes), so core 3 handles about 1,400 UART
  interrupts per second, plus a quarter of the Wi-Fi (`mmc1`), DMA and SD-card ones.
  `smp_affinity_list` is `0-3` for all of them. `uart-pl011` on core 3 does not rise during a dip;
  `mmc1` and tasklets do during Wi-Fi bursts.

**Not established [I]:** why work on other cores slows a thread that keeps its own core. Candidates:
contention for what the four cores share (L2 cache, the bus to memory and peripherals; the thread
writes GPIO registers a few hundred thousand times per frame), and for Wi-Fi bursts the interrupt
and tasklet work that lands on core 3. Kernel tracing would tell; it needs root and was not done.
Consequence for the fixes: reserving core 3 (`isolcpus=3`) alone is unlikely to remove the dips.

**Options:** open question 21 in `DECISIONS.md`. Option (a) was installed the same evening, below.

### Fixed refresh rate installed (2026-12-10, 22:29; decision D30)

With the user's go-ahead a new `ritititi-display` went to `/usr/local/bin` and the service was
restarted at 22:29:25 (`ssh-sudo`): 10 bit planes, shortest plane time 65 ns, `refresh_rate` 120,
default brightness 51 (`display/src/panel.rs`, `main.rs`). Journal: "panel ready, brightness
51 %", connected, "new cover" within 0.3 s.

Measured 22:40:36–22:43:36 with `refresh-sampler.py 180 120`, music playing, one track change
inside (22:43:04.8, new cover 22:43:05.1) [V]:

| | before (22:12:41, quiet) | after |
|---|---|---|
| frame | 9.58 ms, follows the load | fixed 8.335 ms (119.97 Hz) |
| work per frame | the whole frame | median 5.32 ms = 64 % of the period; 99 % under 6.64 ms; 99.9 % under 7.68 ms |
| frames that overran | – | 53 of 21,590 (0.25 %), 1 late wake-up |
| time lost (darker on average) | 0.63 % | 0.02 % (32 ms) |
| dips (50 ms under 95 %) in 3 minutes | 40 | 1 |

- The 5-second `pw-dump` dips are gone: they still slow the thread, but inside the slack. The
  track change caused no dip either.
- The one dip left: 22:43:09.9, 74 % in its darkest 50 ms, about 77 ms long, during a Wi-Fi
  burst (97 kB, `mmc1` interrupts and tasklets on core 3). So a stall longer than the slack still
  shows; how often over a longer time is not measured.
- `get_throttled` = `0x0`, `NRestarts=0` afterwards.
- **Not yet judged by the user's eyes:** whether the picture is as bright as before, whether dark
  shades look right with 10 planes, and whether the glitch is gone for them.
- Light, calculated from the driver's formulas, not measured: the LEDs are on for 50 % of a frame
  at full scale (32 row pairs × 131 µs in 8.33 ms) instead of 87.5 % (32 × 262 µs in 9.58 ms),
  so full brightness now gives 57 % of the former light. Setting 51 gives the light of the old 40.

**The user's judgement (about 22:50):** "now it's much better, however I can still notice some
dims, but they are smaller".

**What is left, measured 22:53:38–22:58:38 (300 s, same script, which now lists every late frame
start) [V]:** 89 of 35,983 frames overran, 53 events when those within 150 ms are taken together.
- **50 of the 53 events came with a process start, the large ones exactly on the 5-second grid**
  (22:58:20.0 with 17.9 ms lost, 22:58:35.0 with 6.8 ms, 22:54:20.0, 22:54:45.0, …): the
  daemon's `pw-dump` again. 50 of its 60 runs in that time made a frame start late.
- By time lost: 36 events under 1 ms, 10 of 1–2 ms, 5 of 2–5 ms, one of 6.8 ms, one of 17.9 ms.
- The rest is small: 5 events with SD-card activity (4 ms in total), 2 with Wi-Fi, 1 unexplained.
- So each `pw-dump` run costs one frame about 3 ms on top of the general slowdown, just more
  than the slack of 3.0 ms. Next steps: question 21 in `DECISIONS.md`, (b) first.

### Sink recheck every 60 s tried, Bluetooth controller hung, change taken back (23:10–23:15)

- 23:10:16: a daemon with the sink recheck at 60 s (one early look after 5 s) was deployed with
  the user's go-ahead; `ritititi.service` restarted, `speaker=ready` 0.1 s later, music went on.
  That daemon sent no command to Soloist or BlueZ until 23:12:11; its only difference was fewer
  `pw-dump` runs (23:10:16, 23:10:21, 23:11:21).
- The user: "can't hear the music now". Journal [V]: pause/play/pause/play from the app at
  23:11:43–23:11:49; "no longer active device" at 23:12:03; kernel at 23:12:08.8 `Bluetooth: hci0:
  link tx timeout` and `killing stalled connection <speaker-address>` (the kernel does that when
  the controller has confirmed no sent packet for 45 s, `HCI_ACL_TX_TIMEOUT`, recalled and not
  checked [I]; then the stall began at 23:11:24 at the latest); from 23:12:10
  `hci0: command 0x041f tx timeout` at every connect attempt; bluetoothd `No reply to Suspend
  request`, later `avdtp_connect_cb() ... Connection refused (111)` and `Connection reset by peer
  (104)`; the daemon: "connect failed, retrying: no answer from bluetoothd within 20 s", "link up,
  waiting for the audio sink", then gave up after 30 s, twice.
- No Bluetooth, PipeWire or WirePlumber warning in the journal between 22:25 and 23:12:08.
- 23:14:42: the previous daemon (built from the committed source) was put back at the user's
  request. The change is kept as `spike/sink-recheck-60s.patch` (`git apply`), not applied.
- 23:17: **the Pi's Bluetooth controller does not answer at all**: `hciconfig hci0 name` gives
  "Connection timed out (110)", the event counter of `hci0` stands still, BlueZ shows the speaker
  not connected, PipeWire has only "Dummy Output". `get_throttled` = `0x0`. So the previous daemon
  cannot bring the music back either; the controller needs a reset.
- **Cured by rebooting the Pi** (23:19:04, with the user's go-ahead; back at 23:19:57). At
  23:20:29: all four services active, `hciconfig hci0 name` answers, no `tx timeout` in the
  kernel log, `snd_bcm2835` not loaded, `get_throttled` = `0x0`. The daemon saw the link at
  23:20:09.8, the sink 0.2 s later, sent `play` at 23:20:11.8; the display showed a cover at
  23:20:12.1. Running since then: the previous daemon and the fixed-rate display (D30).
- **Cause not established.** Candidates: (1) chance, a hang of the controller or of the HA100
  (which has hung before, see "After the power cycle"); (2) the display's new timing since 22:29:
  the refresh thread now holds core 3 for 5.3 ms at a stretch instead of 0.3 ms, which delays
  kernel work queued on that core, Bluetooth UART work included; it had run for 42 minutes without
  trouble; (3) the daemon change, for which no mechanism is seen, but the hang came about a minute
  after its start, and its third `pw-dump` run (23:11:21 by the code's schedule; the runs are not
  logged) falls 3 s before the latest moment the stall can have begun.
- **The day after (2026-12-11, read at 15:35) [V]:** the Pi had been started at 10:38, so the
  night's journal is gone. Since then, with the previous daemon and the D30 display: the speaker
  connected at 10:39 and 13:01 (music resumed about 4 s after the daemon began connecting, both
  times), one idle release at 11:08, about three hours connected in all, no `tx timeout` in the kernel log, no failed
  connect. Too little to clear candidate (2) or (3). The binaries on the Pi have the SHA-256 of
  the local builds: the daemon of the committed source, the display of D30.
- **2026-12-11, the user: "It's enough with optimizing and removing glitches for now."** The work
  on the dimming stops here (decision D31).

Three mistakes of Claude on the way, all corrected before these numbers:
- "10 bits" alone does not shorten the frame: the driver drops the *shortest* planes
  (`REFERENCE.md`). The shorter frame needs the plane time halved as well; the planes shown are
  then the old ones without the longest, the shortest pulse stays about 130 ns.
- The brightness figure given to the user beforehand (70) assumed a linear scale. The driver's
  scale is perceptual, so the setting for equal light is 51.
- The first run of the script's fixed-rate mode (22:29:35) was thrown away: it took the display's
  CPU time for exact while the thread runs, but that figure moves only at scheduler ticks (every
  4 ms); it is exact only while the thread sleeps. The script now reads it then.

## Not done yet

- With the daemon: reboot with `ritititi.service` enabled; the cause of the small glitch at resume.

- 30–60 minute soak under Wi-Fi load (open question 5).
- Activation with the speaker disconnected from the start (expected to behave like the mid-playback loss).
- Pause for a few minutes, then play.
