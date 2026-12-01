//! The reconciler: decides when to connect or release the speaker and when to
//! hold playback back. No I/O and no clock in here; `main.rs` feeds it events
//! with a timestamp and carries out the actions it returns.
//!
//! It is level-triggered: every event updates the remembered inputs, then the
//! same rules run over the whole state. Nothing depends on seeing a particular
//! edge, so event order (Soloist reports `playing` before `is_active`) and
//! missed events do not matter.

use std::fmt;

use serde::Deserialize;

/// Milliseconds on a monotonic clock; only differences matter.
pub type Millis = u64;

/// `pause` is re-sent if Soloist still reports playing this long after we asked.
const PAUSE_RESEND_MS: Millis = 2_000;
/// Gap between a finished `Connect()` call and the next one.
const CONNECT_RETRY_MS: Millis = 2_000;
/// The sink must have existed this long before we resume, so WirePlumber has
/// moved the stream from the dummy sink to the speaker.
const SETTLE_MS: Millis = 1_000;
/// A Bluetooth link that has been up this long without its sink is half-open
/// (A2DP never came up) and is dropped so that a fresh `Connect()` can fix it.
/// The sink normally follows the link within a second or two.
const SINK_GRACE_MS: Millis = 8_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Idle,
    Playing,
    Paused,
    Buffering,
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Soloist `auth_state`.
    Auth { logged_in: bool, is_active: bool },
    /// Soloist `device_changed`.
    Device { is_active: bool },
    /// Soloist `playback_changed`.
    Playback { status: Status },
    /// Soloist `playback_state` (full snapshot).
    Snapshot { status: Status, is_active: bool },
    /// The WebSocket to Soloist closed.
    SoloistGone,
    /// Polled speaker state: BlueZ `Device1.Connected` and "its PipeWire sink exists".
    Speaker { connected: bool, sink: bool },
    /// A `Connect()` call returned, successfully or not.
    ConnectDone,
    Tick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Soloist commands.
    Pause,
    Play,
    Deactivate,
    /// BlueZ `Device1.Connect()` / `Disconnect()` on the speaker.
    Connect,
    Disconnect,
}

pub struct Controller {
    connect_timeout: Millis,
    /// 0 = never release the speaker.
    idle_disconnect: Millis,

    // Inputs, as last reported.
    logged_in: bool,
    is_active: bool,
    status: Status,
    /// False until the first `Speaker` event; nothing is decided before that.
    speaker_known: bool,
    bt_connected: bool,
    /// Since when the Bluetooth link has been up.
    link_since: Option<Millis>,
    sink_since: Option<Millis>,

    // Memory.
    /// End of the current connect window, if one is running.
    attempt_deadline: Option<Millis>,
    next_connect_at: Millis,
    connect_in_flight: bool,
    /// We paused playback to wait for the speaker and owe a `play`.
    paused_by_us: bool,
    pause_sent_at: Option<Millis>,
    /// The connect window expired; ignore this playback until it stops.
    gave_up: bool,
    idle_since: Option<Millis>,
}

impl Controller {
    pub fn new(connect_timeout: Millis, idle_disconnect: Millis) -> Self {
        Self {
            connect_timeout,
            idle_disconnect,
            logged_in: false,
            is_active: false,
            status: Status::Idle,
            speaker_known: false,
            bt_connected: false,
            link_since: None,
            sink_since: None,
            attempt_deadline: None,
            next_connect_at: 0,
            connect_in_flight: false,
            paused_by_us: false,
            pause_sent_at: None,
            gave_up: false,
            idle_since: None,
        }
    }

    pub fn step(&mut self, now: Millis, event: Event) -> Vec<Action> {
        self.apply(now, event);
        let mut out = Vec::new();
        if !self.speaker_known {
            return out;
        }

        // Rule 5: `playing` without `is_active` means the account plays elsewhere.
        let active = self.logged_in && self.is_active;
        let playing = matches!(self.status, Status::Playing | Status::Buffering);
        if !playing {
            self.pause_sent_at = None;
        }
        if !active {
            self.paused_by_us = false;
        }
        if !(active && playing) {
            self.gave_up = false;
        }
        let wanted = active && ((playing && !self.gave_up) || self.paused_by_us);

        if !wanted {
            self.attempt_deadline = None;
            self.release_when_idle(now, &mut out);
            return out;
        }
        self.idle_since = None;

        if let Some(since) = self.sink_since {
            // Speaker is usable. Resume if we were the ones who paused.
            self.attempt_deadline = None;
            if self.paused_by_us {
                if playing {
                    // Either our pause has not landed yet (wait for it), or the
                    // user pressed play in the meantime (nothing left to do).
                    if self.pause_sent_at.is_none_or(|t| now - t >= PAUSE_RESEND_MS) {
                        self.paused_by_us = false;
                    }
                } else if now - since >= SETTLE_MS {
                    self.paused_by_us = false;
                    if self.status == Status::Paused {
                        out.push(Action::Play);
                    }
                }
            }
            return out;
        }

        // Wanted but no sink: Soloist would play into WirePlumber's dummy sink,
        // so hold playback (rule 1) and bring the speaker up.
        if playing && self.pause_sent_at.is_none_or(|t| now - t >= PAUSE_RESEND_MS) {
            out.push(Action::Pause);
            self.pause_sent_at = Some(now);
            self.paused_by_us = true;
        }
        let deadline = *self.attempt_deadline.get_or_insert(now + self.connect_timeout);
        if now >= deadline {
            // Rule 2: give the playback back instead of holding it paused forever.
            out.push(Action::Deactivate);
            if self.bt_connected || self.connect_in_flight {
                out.push(Action::Disconnect); // also cancels a pending Connect()
            }
            self.attempt_deadline = None;
            self.paused_by_us = false;
            self.gave_up = true;
        } else if self.bt_connected {
            // Link up, no sink: A2DP is still coming up, so wait. If that takes too long the
            // link is half-open (seen after a Pi reboot, when the speaker reconnected by
            // itself and A2DP setup timed out); drop it and the branch below starts afresh.
            if !self.connect_in_flight && self.link_since.is_some_and(|t| now - t >= SINK_GRACE_MS) {
                out.push(Action::Disconnect);
                self.link_since = Some(now); // one Disconnect per grace period
            }
        } else if !self.connect_in_flight && now >= self.next_connect_at {
            out.push(Action::Connect);
            self.connect_in_flight = true;
        }
        out
    }

    fn apply(&mut self, now: Millis, event: Event) {
        match event {
            Event::Auth { logged_in, is_active } => {
                self.logged_in = logged_in;
                self.is_active = is_active;
            }
            Event::Device { is_active } => self.is_active = is_active,
            Event::Playback { status } => self.status = status,
            Event::Snapshot { status, is_active } => {
                self.status = status;
                self.is_active = is_active;
            }
            Event::SoloistGone => {
                self.logged_in = false;
                self.is_active = false;
                self.status = Status::Idle;
            }
            Event::Speaker { connected, sink } => {
                self.speaker_known = true;
                self.bt_connected = connected;
                self.link_since = connected.then(|| self.link_since.unwrap_or(now));
                self.sink_since = sink.then(|| self.sink_since.unwrap_or(now));
            }
            Event::ConnectDone => {
                self.connect_in_flight = false;
                self.next_connect_at = now + CONNECT_RETRY_MS;
            }
            Event::Tick => {}
        }
    }

    /// Rule 4: release a connected speaker nobody has played to for a while.
    fn release_when_idle(&mut self, now: Millis, out: &mut Vec<Action>) {
        if !self.bt_connected {
            self.idle_since = None;
            return;
        }
        let since = *self.idle_since.get_or_insert(now);
        if self.idle_disconnect > 0 && now - since >= self.idle_disconnect {
            out.push(Action::Disconnect);
            self.idle_since = Some(now); // if it fails, try again one period later
        }
    }
}

/// One-line state summary; `main.rs` logs it whenever it changes.
impl fmt::Display for Controller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let status = format!("{:?}", self.status).to_lowercase();
        let speaker = match (self.bt_connected, self.sink_since.is_some()) {
            _ if !self.speaker_known => "unknown",
            (_, true) => "ready",
            (true, false) => "connected, no sink",
            (false, false) => "disconnected",
        };
        write!(f, "active={} status={status} speaker={speaker}", self.logged_in && self.is_active)?;
        if self.attempt_deadline.is_some() {
            write!(f, " connecting")?;
        }
        if self.paused_by_us {
            write!(f, " holding-playback")?;
        }
        if self.gave_up {
            write!(f, " gave-up")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Action::*;
    use super::*;

    const TIMEOUT: Millis = 30_000;
    const IDLE: Millis = 600_000;

    fn controller() -> Controller {
        Controller::new(TIMEOUT, IDLE)
    }

    const NO_SPEAKER: Event = Event::Speaker { connected: false, sink: false };
    const SPEAKER_READY: Event = Event::Speaker { connected: true, sink: true };
    const PLAYING: Event = Event::Playback { status: Status::Playing };
    const PAUSED: Event = Event::Playback { status: Status::Paused };
    const ACTIVE: Event = Event::Device { is_active: true };
    const INACTIVE: Event = Event::Device { is_active: false };
    const LOGGED_IN: Event = Event::Auth { logged_in: true, is_active: false };

    /// Logged in, active and playing with the speaker absent; the daemon has
    /// paused and its first Connect() is in flight.
    fn holding(c: &mut Controller) {
        assert_eq!(c.step(0, NO_SPEAKER), []);
        assert_eq!(c.step(0, LOGGED_IN), []);
        assert_eq!(c.step(0, PLAYING), []);
        assert_eq!(c.step(0, ACTIVE), [Pause, Connect]);
        assert_eq!(c.step(100, PAUSED), []);
    }

    #[test]
    fn nothing_is_decided_before_the_speaker_state_is_known() {
        let mut c = controller();
        assert_eq!(c.step(0, Event::Auth { logged_in: true, is_active: true }), []);
        assert_eq!(c.step(0, PLAYING), []);
        // Daemon restarted while music plays: no pause, no reconnect.
        assert_eq!(c.step(10, SPEAKER_READY), []);
        assert_eq!(c.step(5_000, Event::Tick), []);
    }

    #[test]
    fn playing_elsewhere_does_not_touch_the_speaker() {
        let mut c = controller();
        c.step(0, NO_SPEAKER);
        c.step(0, LOGGED_IN);
        assert_eq!(c.step(0, PLAYING), []);
        assert_eq!(c.step(0, Event::Snapshot { status: Status::Buffering, is_active: false }), []);
        assert_eq!(c.step(60_000, Event::Tick), []);
    }

    #[test]
    fn activation_without_speaker_pauses_connects_and_resumes() {
        let mut c = controller();
        holding(&mut c);
        // Connect() returned and the link is up, but the sink takes a few seconds.
        assert_eq!(c.step(3_000, Event::ConnectDone), []);
        assert_eq!(c.step(3_000, Event::Speaker { connected: true, sink: false }), []);
        assert_eq!(c.step(6_000, Event::Tick), []);
        // Sink appears: wait for it to settle, then resume exactly once.
        assert_eq!(c.step(9_000, SPEAKER_READY), []);
        assert_eq!(c.step(9_500, Event::Tick), []);
        assert_eq!(c.step(10_000, Event::Tick), [Play]);
        assert_eq!(c.step(10_100, PLAYING), []);
        assert_eq!(c.step(11_000, Event::Tick), []);
    }

    #[test]
    fn failed_connect_is_retried_after_a_gap() {
        let mut c = controller();
        holding(&mut c);
        assert_eq!(c.step(1_000, Event::Tick), [], "one Connect() at a time");
        assert_eq!(c.step(5_000, Event::ConnectDone), []);
        assert_eq!(c.step(6_000, Event::Tick), [], "retry gap");
        assert_eq!(c.step(7_000, Event::Tick), [Connect]);
    }

    #[test]
    fn connect_window_expiry_gives_playback_back() {
        let mut c = controller();
        holding(&mut c);
        assert_eq!(c.step(29_000, Event::Tick), []);
        // The first Connect() is still in flight, so it is cancelled too.
        assert_eq!(c.step(30_000, Event::Tick), [Deactivate, Disconnect]);
        assert_eq!(c.step(30_500, Event::ConnectDone), []);
        assert_eq!(c.step(31_000, Event::Tick), []);
        assert_eq!(c.step(31_000, INACTIVE), []);
        // The user picks Ritititi again later: a fresh attempt.
        assert_eq!(c.step(90_000, ACTIVE), []);
        assert_eq!(c.step(90_000, PLAYING), [Pause, Connect]);
    }

    #[test]
    fn giving_up_while_still_playing_does_not_start_over() {
        let mut c = controller();
        c.step(0, NO_SPEAKER);
        c.step(0, LOGGED_IN);
        c.step(0, PLAYING);
        assert_eq!(c.step(0, ACTIVE), [Pause, Connect]);
        // Soloist never confirms the pause; we keep asking, then give up.
        assert_eq!(c.step(2_000, Event::Tick), [Pause]);
        c.step(5_000, Event::ConnectDone);
        assert_eq!(c.step(30_000, Event::Tick), [Pause, Deactivate]);
        assert_eq!(c.step(31_000, Event::Tick), []);
        assert_eq!(c.step(40_000, Event::Tick), []);
        // Once that playback has stopped, pressing play is a new request.
        assert_eq!(c.step(41_000, PAUSED), []);
        assert_eq!(c.step(50_000, PLAYING), [Pause, Connect]);
    }

    #[test]
    fn no_resume_after_playback_moved_away() {
        let mut c = controller();
        holding(&mut c);
        assert_eq!(c.step(2_000, INACTIVE), []);
        c.step(3_000, Event::ConnectDone);
        assert_eq!(c.step(8_000, SPEAKER_READY), []);
        assert_eq!(c.step(20_000, Event::Tick), []);
        // Coming back while paused must not start playback by itself.
        assert_eq!(c.step(21_000, ACTIVE), []);
        assert_eq!(c.step(25_000, Event::Tick), []);
    }

    #[test]
    fn no_resume_after_soloist_restarted() {
        let mut c = controller();
        holding(&mut c);
        assert_eq!(c.step(1_000, Event::SoloistGone), []);
        c.step(3_000, Event::ConnectDone);
        c.step(8_000, SPEAKER_READY);
        c.step(9_000, Event::Auth { logged_in: true, is_active: true });
        assert_eq!(c.step(9_000, Event::Snapshot { status: Status::Paused, is_active: true }), []);
        assert_eq!(c.step(12_000, Event::Tick), []);
    }

    #[test]
    fn play_pressed_while_connecting_is_paused_again() {
        let mut c = controller();
        holding(&mut c);
        assert_eq!(c.step(1_500, PLAYING), [Pause]);
        assert_eq!(c.step(1_600, PAUSED), []);
        c.step(3_000, Event::ConnectDone);
        c.step(8_000, SPEAKER_READY);
        assert_eq!(c.step(9_000, Event::Tick), [Play]);
    }

    #[test]
    fn pause_that_lands_after_the_sink_appears_is_still_undone() {
        let mut c = controller();
        c.step(0, Event::Speaker { connected: true, sink: false });
        c.step(0, LOGGED_IN);
        c.step(0, PLAYING);
        assert_eq!(c.step(0, ACTIVE), [Pause]);
        assert_eq!(c.step(50, SPEAKER_READY), []);
        assert_eq!(c.step(200, PAUSED), []);
        assert_eq!(c.step(1_050, Event::Tick), [Play]);
    }

    #[test]
    fn half_open_link_is_dropped_and_reconnected() {
        const LINK_ONLY: Event = Event::Speaker { connected: true, sink: false };
        // The speaker reconnected by itself long ago but A2DP never came up.
        let mut c = controller();
        c.step(0, LINK_ONLY);
        c.step(0, LOGGED_IN);
        c.step(0, PLAYING);
        assert_eq!(c.step(20_000, ACTIVE), [Pause, Disconnect]);
        assert_eq!(c.step(20_100, PAUSED), []);
        assert_eq!(c.step(20_500, Event::Tick), [], "one Disconnect, not one per tick");
        assert_eq!(c.step(21_000, NO_SPEAKER), [Connect]);
        assert_eq!(c.step(25_000, Event::ConnectDone), []);
        assert_eq!(c.step(25_000, LINK_ONLY), []);
        assert_eq!(c.step(25_500, SPEAKER_READY), []);
        assert_eq!(c.step(26_500, Event::Tick), [Play]);
    }

    #[test]
    fn a_fresh_link_gets_time_to_bring_its_sink_up() {
        const LINK_ONLY: Event = Event::Speaker { connected: true, sink: false };
        let mut c = controller();
        c.step(0, NO_SPEAKER);
        c.step(0, LOGGED_IN);
        c.step(0, PLAYING);
        c.step(10_000, LINK_ONLY);
        assert_eq!(c.step(11_000, ACTIVE), [Pause]);
        assert_eq!(c.step(11_100, PAUSED), []);
        assert_eq!(c.step(17_900, Event::Tick), []);
        assert_eq!(c.step(18_000, Event::Tick), [Disconnect]);
        // Our own Connect() still in flight with the link already up is left alone.
        let mut c = controller();
        holding(&mut c);
        c.step(1_000, LINK_ONLY);
        assert_eq!(c.step(12_000, Event::Tick), []);
    }

    #[test]
    fn speaker_lost_mid_track_pauses_and_resumes_when_back() {
        let mut c = controller();
        c.step(0, SPEAKER_READY);
        c.step(0, LOGGED_IN);
        c.step(0, PLAYING);
        assert_eq!(c.step(0, ACTIVE), []);
        assert_eq!(c.step(60_000, NO_SPEAKER), [Pause, Connect]);
        assert_eq!(c.step(60_200, PAUSED), []);
        assert_eq!(c.step(65_000, Event::ConnectDone), []);
        assert_eq!(c.step(67_000, Event::Tick), [Connect]);
        assert_eq!(c.step(70_000, Event::ConnectDone), []);
        assert_eq!(c.step(76_000, SPEAKER_READY), []);
        assert_eq!(c.step(77_000, Event::Tick), [Play]);
    }

    #[test]
    fn idle_speaker_is_released_and_reconnected_on_play() {
        let mut c = controller();
        c.step(0, SPEAKER_READY);
        c.step(0, LOGGED_IN);
        c.step(0, PLAYING);
        c.step(0, ACTIVE);
        assert_eq!(c.step(10_000, PAUSED), []);
        assert_eq!(c.step(10_000 + IDLE - 1, Event::Tick), []);
        assert_eq!(c.step(10_000 + IDLE, Event::Tick), [Disconnect]);
        assert_eq!(c.step(11_000 + IDLE, NO_SPEAKER), []);
        // Still the active device; pressing play brings the speaker back.
        assert_eq!(c.step(900_000, PLAYING), [Pause, Connect]);
    }

    #[test]
    fn playback_resets_the_idle_timer() {
        let mut c = controller();
        c.step(0, SPEAKER_READY);
        c.step(0, LOGGED_IN);
        c.step(0, ACTIVE);
        c.step(IDLE - 1_000, PLAYING);
        assert_eq!(c.step(IDLE + 5_000, Event::Tick), []);
        c.step(IDLE + 10_000, PAUSED);
        assert_eq!(c.step(2 * IDLE + 9_000, Event::Tick), []);
        assert_eq!(c.step(2 * IDLE + 10_000, Event::Tick), [Disconnect]);
    }

    #[test]
    fn idle_disconnect_zero_keeps_the_speaker() {
        let mut c = Controller::new(TIMEOUT, 0);
        c.step(0, SPEAKER_READY);
        assert_eq!(c.step(86_400_000, Event::Tick), []);
    }

    #[test]
    fn speaker_connected_by_someone_else_is_released_when_unused() {
        let mut c = controller();
        c.step(0, NO_SPEAKER);
        c.step(5_000, SPEAKER_READY);
        assert_eq!(c.step(5_000 + IDLE, Event::Tick), [Disconnect]);
    }

    #[test]
    fn summary_names_the_state() {
        let mut c = controller();
        holding(&mut c);
        assert_eq!(c.to_string(), "active=true status=paused speaker=disconnected connecting holding-playback");
    }
}
