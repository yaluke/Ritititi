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

## Not done yet

- With the daemon: reboot with `ritititi.service` enabled; the cause of the small glitch at resume.

- 30–60 minute soak under Wi-Fi load (open question 5).
- Activation with the speaker disconnected from the start (expected to behave like the mid-playback loss).
- Pause for a few minutes, then play.
