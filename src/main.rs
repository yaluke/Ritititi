//! Ritititi daemon: connects the Bluetooth speaker when Soloist is the active,
//! playing Spotify Connect device, holds playback until the speaker can take
//! audio, and releases the speaker when idle.
//!
//!   ritititi [CONFIG]      default: ~/.config/ritititi/config.toml
//!
//! Three tasks on one thread feed events to the reconciler in `controller.rs`:
//! the Soloist WebSocket client, the speaker poller, and a one-second tick.
//! Logs go to stderr, which systemd puts in the journal.

mod bluez;
mod config;
mod controller;
mod pipewire;
mod soloist;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Result;
use tokio::sync::mpsc;
use tokio::time::{MissedTickBehavior, interval};

use crate::config::Config;
use crate::controller::{Action, Controller, Event};
use crate::soloist::Command;

const TICK: Duration = Duration::from_secs(1);
/// While the sink is known to exist, look again only every this many ticks.
const SINK_RECHECK_TICKS: u32 = 5;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).map(PathBuf::from).unwrap_or_else(Config::default_path);
    let config = Config::load(&path)?;
    let target = config.speaker[0].clone();
    eprintln!(
        "ritititi {} starting: speaker \"{}\" ({}), connect window {} s, idle release {} s",
        env!("CARGO_PKG_VERSION"),
        target.name,
        target.address,
        config.timing.connect_timeout_s,
        config.timing.idle_disconnect_s,
    );

    let speaker = bluez::Speaker::new(&target.address).await?;
    let (events_tx, mut events) = mpsc::channel(64);
    let (commands_tx, commands) = mpsc::channel(16);
    tokio::spawn(soloist::run(config.soloist.ws_addr.clone(), events_tx.clone(), commands));
    tokio::spawn(watch_speaker(speaker.clone(), target.address.clone(), events_tx.clone()));

    let mut controller = Controller::new(
        config.timing.connect_timeout_s * 1000,
        config.timing.idle_disconnect_s * 1000,
    );
    let started = Instant::now();
    let mut tick = interval(TICK);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut last_summary = String::new();
    let connect_error = Arc::new(Mutex::new(String::new()));

    loop {
        let event = tokio::select! {
            Some(event) = events.recv() => event,
            _ = tick.tick() => Event::Tick,
        };
        let now = started.elapsed().as_millis() as u64;
        let actions = controller.step(now, event);

        let summary = controller.to_string();
        if summary != last_summary {
            eprintln!("state: {summary}");
            last_summary = summary;
        }
        for action in actions {
            match action {
                Action::Pause => send(&commands_tx, Command::Pause, "speaker not ready"),
                Action::Play => send(&commands_tx, Command::Play, "speaker ready"),
                Action::Deactivate => {
                    let window = config.timing.connect_timeout_s;
                    send(&commands_tx, Command::Deactivate, &format!("speaker did not come up within {window} s"));
                    // The next connect window should log its first failure again.
                    connect_error.lock().unwrap().clear();
                }
                Action::Connect => {
                    let (speaker, events_tx) = (speaker.clone(), events_tx.clone());
                    let last_error = connect_error.clone();
                    tokio::spawn(async move {
                        let result = speaker.connect().await.map_err(|e| format!("{e:#}"));
                        // Retries while the speaker is off fail the same way every few seconds: log once.
                        {
                            let mut last_error = last_error.lock().unwrap();
                            match result {
                                Ok(()) => {
                                    eprintln!("speaker: link up, waiting for the audio sink");
                                    last_error.clear();
                                }
                                Err(e) if e != *last_error => {
                                    eprintln!("speaker: connect failed, retrying: {e}");
                                    *last_error = e;
                                }
                                Err(_) => {}
                            }
                        }
                        let _ = events_tx.send(Event::ConnectDone).await;
                    });
                }
                Action::Disconnect => {
                    eprintln!("speaker: releasing");
                    let speaker = speaker.clone();
                    tokio::spawn(async move {
                        if let Err(e) = speaker.disconnect().await {
                            eprintln!("speaker: disconnect failed: {e:#}");
                        }
                    });
                }
            }
        }
    }
}

fn send(commands: &mpsc::Sender<Command>, command: Command, why: &str) {
    eprintln!("soloist: sending {} ({why})", command.name());
    if commands.try_send(command).is_err() {
        eprintln!("soloist: {} dropped, command queue full", command.name());
    }
}

/// Polls the speaker once per tick and reports changes. `Device1.Connected` is
/// a cheap D-Bus read; `pw-dump` starts a process, so it only runs while the
/// link is up, every tick until the sink shows and less often afterwards.
async fn watch_speaker(speaker: bluez::Speaker, address: String, events: mpsc::Sender<Event>) {
    let mut tick = interval(TICK);
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut reported = None;
    let mut sink = false;
    let mut ticks_since_check = 0;
    let mut last_error = String::new();
    loop {
        tick.tick().await;
        let mut error = String::new();
        let connected = speaker.connected().await.unwrap_or_else(|e| {
            error = format!("cannot read the speaker's state from BlueZ: {e:#}");
            false
        });
        ticks_since_check += 1;
        if !connected {
            sink = false;
        } else if !sink || ticks_since_check >= SINK_RECHECK_TICKS {
            ticks_since_check = 0;
            match pipewire::sink_present(&address).await {
                Ok(present) => sink = present,
                // Keep the last answer: one slow pw-dump must not pause the music.
                Err(e) => error = format!("cannot check the PipeWire sink: {e:#}"),
            }
        }
        if error != last_error {
            if !error.is_empty() {
                eprintln!("speaker: {error}");
            }
            last_error = error;
        }
        let state = (connected, sink);
        if reported != Some(state) {
            reported = Some(state);
            if events.send(Event::Speaker { connected, sink }).await.is_err() {
                return;
            }
        }
    }
}
