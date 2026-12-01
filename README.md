# Ritititi

A Raspberry Pi Zero 2 W that shows up in the Spotify app as the device "Ritititi" and plays to a
Bluetooth speaker, so the phone only acts as a remote control.

- Spotify playback: [Spotify Soloist](https://developer.spotify.com/documentation/soloist), the official
  headless Connect client. It is downloaded onto the Pi and is not part of this repository.
- Audio: PipeWire, WirePlumber and BlueZ on Raspberry Pi OS Lite (64-bit, Debian Trixie).
- Glue: a small Rust daemon that connects the speaker when Ritititi is playing and releases it when idle.

Status: the Pi plays Spotify to the speaker, and the daemon connects and releases the speaker by itself.
Still to come: the Soloist update timer and an install script. See [`docs/PLAN.md`](docs/PLAN.md).

## Documentation

- [`docs/PLAN.md`](docs/PLAN.md) — architecture, steps, status, verification checklist
- [`docs/DECISIONS.md`](docs/DECISIONS.md) — decisions and rejected alternatives
- [`docs/REFERENCE.md`](docs/REFERENCE.md) — verified facts and sources
- [`docs/SPIKE.md`](docs/SPIKE.md) — what was observed on the device, and the provisioning steps that worked

## Requirements

- Raspberry Pi Zero 2 W, microSD card, a Bluetooth (A2DP) speaker
- Spotify Premium account (to generate the Soloist API key)
- A Mac or Linux machine to build and deploy from

The setup guide will be written once the on-device steps are proven.
