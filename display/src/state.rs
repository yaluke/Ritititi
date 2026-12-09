//! What Soloist tells us, reduced to the one question this program asks: which cover, if any,
//! should be on the panel right now. Pure code, tested on the Mac.
//!
//! Event shapes are in `docs/REFERENCE.md` (WebSocket API; Metadata).

use serde_json::Value;

/// The side of the panel in pixels. Soloist's `small` cover has exactly this size.
pub const SIDE: usize = 64;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct State {
    active: bool,
    /// `playing`, `paused` or `buffering`: there is a current track.
    has_track: bool,
    cover: Option<String>,
}

impl State {
    /// Applies one JSON event from Soloist. Unknown events and fields are ignored.
    pub fn apply(&mut self, event: &Value) {
        match event["type"].as_str() {
            Some("playback_state") => {
                self.set_active(event);
                self.set_status(event);
                self.cover = cover_url(&event["item"]);
            }
            Some("auth_state") | Some("device_changed") => self.set_active(event),
            Some("playback_changed") => self.set_status(event),
            Some("track_changed") => self.cover = cover_url(&event["item"]),
            _ => {}
        }
    }

    fn set_active(&mut self, event: &Value) {
        if let Some(active) = event["is_active"].as_bool() {
            self.active = active;
        }
    }

    fn set_status(&mut self, event: &Value) {
        if let Some(status) = event["status"].as_str() {
            self.has_track = matches!(status, "playing" | "paused" | "buffering");
        }
    }

    /// The cover to show, or `None` for a dark panel: Ritititi must be the active Spotify device
    /// and have a current track with a cover.
    pub fn wanted(&self) -> Option<&str> {
        if self.active && self.has_track { self.cover.as_deref() } else { None }
    }
}

/// The smallest cover of an item: `small` if present, otherwise the first one listed.
fn cover_url(item: &Value) -> Option<String> {
    let covers = item["decorations"]["visual_identity"]["cover"].as_array()?;
    let pick = covers.iter().find(|c| c["size"] == "small").or_else(|| covers.first())?;
    let url = pick["url"].as_str()?;
    // The URL goes to `curl` as an argument; accept nothing but plain https.
    url.starts_with("https://").then(|| url.to_owned())
}

/// Scales an RGB image to `SIDE` x `SIDE` by averaging the source pixels under each target pixel.
/// A `SIDE` x `SIDE` source comes back unchanged. Returns `None` if `rgb` does not hold
/// `width * height` pixels or the image is empty.
pub fn fit(rgb: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || rgb.len() != width * height * 3 {
        return None;
    }
    let mut out = Vec::with_capacity(SIDE * SIDE * 3);
    for ty in 0..SIDE {
        let (y0, y1) = span(ty, height);
        for tx in 0..SIDE {
            let (x0, x1) = span(tx, width);
            let mut sum = [0u32; 3];
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * width + x) * 3;
                    for c in 0..3 {
                        sum[c] += u32::from(rgb[i + c]);
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(sum.map(|s| (s / n) as u8));
        }
    }
    Some(out)
}

/// The source range `[start, end)` that target index `t` covers, at least one pixel wide.
fn span(t: usize, source: usize) -> (usize, usize) {
    let start = t * source / SIDE;
    let end = ((t + 1) * source / SIDE).max(start + 1).min(source);
    (start.min(source - 1), end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn snapshot(status: &str, active: bool) -> Value {
        json!({
            "type": "playback_state", "status": status, "is_active": active,
            "item": {"uri": "spotify:track:made-up", "decorations": {"visual_identity": {"cover": [
                {"url": "https://img.example/default", "size": "default"},
                {"url": "https://img.example/small", "size": "small"},
            ]}}}
        })
    }

    #[test]
    fn shows_the_small_cover_while_active_with_a_track() {
        let mut s = State::default();
        assert_eq!(s.wanted(), None);
        s.apply(&snapshot("playing", true));
        assert_eq!(s.wanted(), Some("https://img.example/small"));
        s.apply(&json!({"type": "playback_changed", "status": "paused"}));
        assert_eq!(s.wanted(), Some("https://img.example/small"));
    }

    #[test]
    fn dark_when_idle_or_not_the_active_device() {
        let mut s = State::default();
        s.apply(&snapshot("playing", true));
        s.apply(&json!({"type": "playback_changed", "status": "idle"}));
        assert_eq!(s.wanted(), None);
        s.apply(&json!({"type": "playback_changed", "status": "playing"}));
        s.apply(&json!({"type": "device_changed", "is_active": false, "device_name": "x"}));
        assert_eq!(s.wanted(), None);
        s.apply(&json!({"type": "auth_state", "logged_in": true, "is_active": true}));
        assert_eq!(s.wanted(), Some("https://img.example/small"));
    }

    #[test]
    fn track_change_swaps_the_cover_and_a_track_without_one_goes_dark() {
        let mut s = State::default();
        s.apply(&snapshot("playing", true));
        s.apply(&json!({"type": "track_changed", "item": {"decorations": {"visual_identity":
            {"cover": [{"url": "https://img.example/only", "size": "large"}]}}}}));
        assert_eq!(s.wanted(), Some("https://img.example/only"));
        s.apply(&json!({"type": "track_changed", "item": {"uri": "spotify:track:made-up"}}));
        assert_eq!(s.wanted(), None);
    }

    #[test]
    fn refuses_urls_that_are_not_https_and_ignores_other_events() {
        let mut s = State::default();
        s.apply(&snapshot("playing", true));
        s.apply(&json!({"type": "volume_changed", "volume": 40}));
        s.apply(&json!({"type": "position_sync"}));
        assert_eq!(s.wanted(), Some("https://img.example/small"));
        s.apply(&json!({"type": "track_changed", "item": {"decorations": {"visual_identity":
            {"cover": [{"url": "--output=/etc/x", "size": "small"}]}}}}));
        assert_eq!(s.wanted(), None);
    }

    #[test]
    fn fit_keeps_a_64_pixel_image_and_averages_a_larger_one() {
        let same: Vec<u8> = (0..SIDE * SIDE * 3).map(|i| (i % 251) as u8).collect();
        assert_eq!(fit(&same, SIDE, SIDE).as_deref(), Some(&same[..]));

        // 128x128: left half black, right half white, so 2x2 blocks average to pure black or white.
        let mut big = vec![0u8; 128 * 128 * 3];
        for y in 0..128 {
            for x in 64..128 {
                big[(y * 128 + x) * 3..][..3].fill(255);
            }
        }
        let out = fit(&big, 128, 128).unwrap();
        assert_eq!(&out[..3], &[0, 0, 0]);
        assert_eq!(&out[(SIDE - 1) * 3..][..3], &[255, 255, 255]);
    }

    #[test]
    fn fit_enlarges_a_small_image_and_rejects_bad_input() {
        let out = fit(&[10, 20, 30], 1, 1).unwrap();
        assert_eq!(out.len(), SIDE * SIDE * 3);
        assert!(out.chunks(3).all(|p| p == [10, 20, 30]));
        assert_eq!(fit(&[0; 5], 1, 1), None);
        assert_eq!(fit(&[], 0, 0), None);
    }
}
