# Ritititi

A Raspberry Pi Zero 2 W that shows up in the Spotify app as the device "Ritititi" and plays to a
Bluetooth speaker, so the phone only acts as a remote control.

- Spotify playback: [Spotify Soloist](https://developer.spotify.com/documentation/soloist), the official
  headless Connect client. It is downloaded onto the Pi and is not part of this repository.
- Audio: PipeWire, WirePlumber and BlueZ on Raspberry Pi OS Lite (64-bit, Debian Trixie).
- Glue: a small Rust daemon that connects the speaker when Ritititi is playing and releases it when idle.

Status: working. The Pi plays Spotify to the speaker, and the daemon connects and releases the speaker
by itself. Progress and open checks are in [`docs/PLAN.md`](docs/PLAN.md).

## What you need

- Raspberry Pi Zero 2 W, microSD card, a Bluetooth (A2DP) speaker
- A Spotify Premium account, to generate the Soloist API key (listening then works for any account)
- A Mac (or Linux machine) with `make`, `ssh` and a Rust toolchain with the
  `aarch64-unknown-linux-musl` target: `brew install rustup && rustup default stable &&
  rustup target add aarch64-unknown-linux-musl`

## Setup

1. **Flash** Raspberry Pi OS Lite (64-bit, Debian 13 "Trixie") with Raspberry Pi Imager. In its settings
   set a user name, your Wi-Fi, and your SSH public key. Boot the Pi and find its IP address; reserve it
   in the router. Use the address, not `<hostname>.local`: the name stops resolving while Soloist runs.
2. **Generate an API key** at <https://developer.spotify.com/dashboard/soloist>. Keep it to yourself; it
   is typed into the Pi once and never goes into this repository.
3. **Install**, from this folder on the Mac, in your own terminal:

   ```
   make install HOST=user@192.168.1.50
   ```

   This cross-compiles the daemon, copies it with `deploy/` to the Pi and runs `deploy/install.sh` there.
   It asks for the sudo password and the API key, installs PipeWire, WirePlumber and the Bluetooth
   plugin, downloads Soloist from Spotify, and sets up the services. Then reboot the Pi: `sudo reboot`.
   To stop typing `HOST=…`, put the line `HOST := user@192.168.1.50` in a file `local.mk` next to the
   `Makefile`; git ignores it.
4. **Pair the speaker** once. Put it in pairing mode and, on the Pi, run `bluetoothctl`:

   ```
   agent KeyboardDisplay
   default-agent
   scan on                    (wait about 10 s for the speaker to show up)
   pair  AA:BB:CC:DD:EE:FF
   trust AA:BB:CC:DD:EE:FF
   quit
   ```
5. **Run `make install HOST=…` again.** It finds the paired speaker, writes
   `~/.config/ritititi/config.toml` and starts the daemon. With several paired speakers, pick one:
   `ssh user@address SPEAKER=AA:BB:CC:DD:EE:FF sh ritititi-install/install.sh`.
6. **Play.** Open Spotify on a phone on the same Wi-Fi and pick "Ritititi" as the device. The first time,
   this also links Soloist to your account. The speaker only needs to be switched on.

`make install` is safe to repeat; it changes only what is missing and never restarts a playing Soloist.

## How it behaves

- Pick Ritititi and press play: the daemon holds playback for the few seconds the speaker needs to
  connect, then starts it. If the speaker does not come up within 30 s, Ritititi gives the playback back.
- Speaker lost mid-track: playback pauses, and resumes if the speaker returns within 30 s.
- Nothing played for 10 minutes: the speaker is released (it can then be used by another device).
- Both times are in `~/.config/ritititi/config.toml` ([example](deploy/config.example.toml)).
- Soloist builds expire after 90 days. A timer checks for a new build weekly and after boot, and
  installs it when no music is playing. If a build does expire, Soloist's service fails and the
  updater runs at once.

## If it does not play

- Ritititi takes about two minutes to appear in Spotify after the Pi is powered on.
- If you pick Ritititi, it pauses, and after 30 s playback drops back to the phone: the speaker did
  not come up. Check that it is on. If it is and this keeps happening, power-cycle the speaker (or
  Bluetooth receiver); it can get into a state where it accepts the link but no audio.
- `make logs` shows what the daemon is doing, one line per state change.

## Day to day

The `make` commands that reach the Pi need its address: `HOST=…` or `local.mk`, as in step 3.

| | |
|---|---|
| `make test` | unit tests on the Mac |
| `make deploy` | rebuild the daemon, copy it to the Pi, restart it (does not interrupt music) |
| `make logs` | follow the Soloist and daemon logs |
| `~/.local/share/ritititi/bin/soloist ctl status` (on the Pi) | is Soloist logged in and active |
| `systemctl --user start soloist-update.service` (on the Pi) | check for a new Soloist build now |

## Optional: cover display

A 64×64 LED panel can show the cover of the playing track. It is dark when nothing plays on
Ritititi. The display is a separate program, `ritititi-display`, in [`display/`](display).

What it was built and tested with:

- Waveshare RGB-Matrix-P3-64x64 (a 64×64 HUB75 panel, 192 mm square) and an Adafruit RGB Matrix
  Bonnet (product 3211) on the Pi's 40-pin header.
- Two solder jobs on the bonnet: bridge the address-E jumper to **"8"**, and add a wire between
  **GPIO4 and GPIO18**. Without the wire single LEDs flicker.
- One 5 V supply in the bonnet's jack powers the panel and the Pi. The panel's power cable goes to
  the bonnet's terminal block, red to +.

Install it together with the rest, or later on a Pi that is already set up:

```
make install WITH_DISPLAY=1
```

Run it in your own terminal; it asks for the sudo password. It switches off the Pi's on-board
sound module (not needed for Bluetooth audio; the panel driver cannot run beside it), installs
`/usr/local/bin/ritititi-display` and the system service `ritititi-display.service`, and asks for
a reboot the first time.

| | |
|---|---|
| `make test-display` | unit tests of the display program on the Mac |
| `make deploy-display` | rebuild the display program, install it on the Pi, restart its service |
| `journalctl -u ritititi-display.service` (on the Pi) | its log |

Brightness is 51 % by default; add `--brightness 1-100` to `ExecStart` in
`deploy/systemd/ritititi-display.service` to change it.

## Documentation

- [`docs/PLAN.md`](docs/PLAN.md) — architecture, steps, status, verification checklist
- [`docs/DECISIONS.md`](docs/DECISIONS.md) — decisions and rejected alternatives
- [`docs/REFERENCE.md`](docs/REFERENCE.md) — verified facts and sources
- [`docs/SPIKE.md`](docs/SPIKE.md) — what was observed on the device

## Licence

This project is under the [MIT licence](LICENSE), with two exceptions: the folders
[`display/`](display) and [`spike/display-test/`](spike/display-test) are under the
[GNU General Public License, version 3 or later](display/LICENSE). Those two programs link the
GPL-3.0 crate [`rpi-led-panel`](https://github.com/EmbersArc/rpi_led_panel), so their binaries are
GPL-3.0 in any case. The daemon does not use that crate and stays MIT.

The licences cover the code and documents in this repository only. Spotify Soloist is closed source and may not be redistributed; the Pi downloads it
from Spotify.
