//! Client for Soloist's local WebSocket API: turns its JSON events into
//! controller events, sends our commands, and reconnects forever.
//!
//! Protocol facts are in `docs/REFERENCE.md` (WebSocket API). Commands have no
//! ids; `command_result` only means "accepted", the state change arrives as a
//! normal event.

use std::time::Duration;

use anyhow::Result;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;

use crate::controller::{Event, Status};

const RECONNECT_DELAY: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Pause,
    Play,
    Deactivate,
}

impl Command {
    pub fn name(self) -> &'static str {
        match self {
            Command::Pause => "pause",
            Command::Play => "play",
            Command::Deactivate => "deactivate",
        }
    }

    fn frame(self) -> String {
        format!(r#"{{"type":"command","command":"{}"}}"#, self.name())
    }
}

/// The frames we care about; everything else (`queue_changed`, `position_sync`, …) is `Other`.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Frame {
    AuthState { logged_in: bool, is_active: bool },
    DeviceChanged { is_active: bool },
    PlaybackChanged { status: Status },
    PlaybackState { status: Status, is_active: bool },
    Error { message: String },
    #[serde(other)]
    Other,
}

enum Parsed {
    Event(Event),
    /// Soloist rejected a command.
    Error(String),
    Ignored,
}

fn parse(text: &str) -> Result<Parsed, serde_json::Error> {
    Ok(match serde_json::from_str(text)? {
        Frame::AuthState { logged_in, is_active } => Parsed::Event(Event::Auth { logged_in, is_active }),
        Frame::DeviceChanged { is_active } => Parsed::Event(Event::Device { is_active }),
        Frame::PlaybackChanged { status } => Parsed::Event(Event::Playback { status }),
        Frame::PlaybackState { status, is_active } => Parsed::Event(Event::Snapshot { status, is_active }),
        Frame::Error { message } => Parsed::Error(message),
        Frame::Other => Parsed::Ignored,
    })
}

/// Runs until the event receiver is dropped. `Event::SoloistGone` is sent each
/// time an established connection ends.
pub async fn run(addr: String, events: mpsc::Sender<Event>, mut commands: mpsc::Receiver<Command>) {
    let url = format!("ws://{addr}");
    let mut last_error = String::new();
    loop {
        match tokio_tungstenite::connect_async(&url).await {
            Ok((ws, _)) => {
                eprintln!("soloist: connected to {url}");
                last_error.clear();
                // Commands decided against the previous connection's state are stale.
                while commands.try_recv().is_ok() {}
                let end = session(ws, &events, &mut commands).await;
                match end {
                    Ok(()) => eprintln!("soloist: connection closed"),
                    Err(e) => eprintln!("soloist: connection lost: {e}"),
                }
                if events.send(Event::SoloistGone).await.is_err() {
                    return;
                }
            }
            Err(e) => {
                // Soloist may be down for a while (restart, update); say so once.
                let e = e.to_string();
                if e != last_error {
                    eprintln!("soloist: cannot connect to {url}: {e}; retrying");
                    last_error = e;
                }
            }
        }
        tokio::time::sleep(RECONNECT_DELAY).await;
    }
}

async fn session<S>(ws: S, events: &mpsc::Sender<Event>, commands: &mut mpsc::Receiver<Command>) -> Result<()>
where
    S: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
        + futures_util::Sink<Message, Error = tokio_tungstenite::tungstenite::Error>
        + Unpin,
{
    let (mut sink, mut stream) = ws.split();
    loop {
        tokio::select! {
            message = stream.next() => match message {
                Some(Ok(Message::Text(text))) => match parse(text.as_str()) {
                    Ok(Parsed::Event(event)) => {
                        if events.send(event).await.is_err() {
                            return Ok(());
                        }
                    }
                    Ok(Parsed::Error(message)) => eprintln!("soloist: error: {message}"),
                    Ok(Parsed::Ignored) => {}
                    Err(e) => eprintln!("soloist: unreadable frame ({e})"),
                },
                Some(Ok(Message::Close(_))) | None => return Ok(()),
                Some(Ok(_)) => {} // ping/pong are answered by tungstenite
                Some(Err(e)) => return Err(e.into()),
            },
            Some(command) = commands.recv() => sink.send(Message::text(command.frame())).await?,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(text: &str) -> Event {
        match parse(text).unwrap() {
            Parsed::Event(e) => e,
            _ => panic!("not an event: {text}"),
        }
    }

    // Frames below are copied from the trace recorded on the Pi (docs/SPIKE.md).

    #[test]
    fn parses_the_events_the_controller_needs() {
        assert_eq!(
            event(r#"{"type":"auth_state","logged_in":true,"is_active":false,"device_name":"Ritititi"}"#),
            Event::Auth { logged_in: true, is_active: false }
        );
        assert_eq!(
            event(r#"{"type":"device_changed","is_active":true,"device_name":"Ritititi"}"#),
            Event::Device { is_active: true }
        );
        assert_eq!(
            event(r#"{"type":"playback_changed","status":"buffering"}"#),
            Event::Playback { status: Status::Buffering }
        );
    }

    #[test]
    fn parses_a_full_snapshot() {
        let frame = r#"{"type":"playback_state","status":"playing","item":{"uri":"spotify:track:AAAAAAAAAAAAAAAAAAAAAA","entity_type":"track","decorations":{"playback":{"duration_ms":240000,"content_ratings":[]}}},"context":{"uri":"spotify:playlist:BBBBBBBBBBBBBBBBBBBBBB","entity_type":"playlist","decorations":{"identity":{"name":"Example playlist"}}},"position":{"position_ms":1,"timestamp_ms":1796155200000,"speed":1},"volume":40,"is_active":false,"options":{"shuffle":true,"repeat":"off","playback_speed":1,"modes":{"context_enhancement":"NONE"}},"available_actions":{"add_to_queue":{},"pause":{},"seek":{},"seek_backward":{"step_ms":15000},"seek_forward":{"step_ms":15000},"set_repeat":{},"shuffle":{},"skip_next":{},"skip_prev":{}}}"#;
        assert_eq!(event(frame), Event::Snapshot { status: Status::Playing, is_active: false });
    }

    #[test]
    fn other_frames_are_ignored_or_reported() {
        assert!(matches!(parse(r#"{"type":"volume_changed","volume":50}"#), Ok(Parsed::Ignored)));
        assert!(matches!(parse(r#"{"type":"queue_changed","previous":[],"upcoming":[]}"#), Ok(Parsed::Ignored)));
        assert!(matches!(parse(r#"{"type":"command_result","command":"pause"}"#), Ok(Parsed::Ignored)));
        assert!(matches!(
            parse(r#"{"type":"error","message":"command requires authentication"}"#),
            Ok(Parsed::Error(m)) if m == "command requires authentication"
        ));
        assert!(parse("not json").is_err());
    }

    #[test]
    fn a_status_added_by_a_newer_soloist_does_not_break_parsing() {
        assert_eq!(
            event(r#"{"type":"playback_changed","status":"stalled"}"#),
            Event::Playback { status: Status::Unknown }
        );
    }

    #[test]
    fn commands_use_the_documented_envelope() {
        for (command, name) in [(Command::Pause, "pause"), (Command::Play, "play"), (Command::Deactivate, "deactivate")] {
            let value: serde_json::Value = serde_json::from_str(&command.frame()).unwrap();
            assert_eq!(value, serde_json::json!({ "type": "command", "command": name }));
        }
    }
}
