//! "Can audio reach the speaker?" = a PipeWire node exists whose
//! `api.bluez5.address` is the speaker and whose `media.class` is `Audio/Sink`
//! (decision D8). Answered by running `pw-dump` and reading its JSON.

use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use tokio::process::Command;

const PW_DUMP_TIMEOUT: Duration = Duration::from_secs(5);

// Only the fields we look at; serde skips the rest of the (large) dump.
#[derive(Deserialize)]
struct Object {
    info: Option<Info>,
}

#[derive(Deserialize)]
struct Info {
    props: Option<Props>,
}

#[derive(Deserialize)]
struct Props {
    #[serde(rename = "media.class")]
    media_class: Option<String>,
    #[serde(rename = "api.bluez5.address")]
    address: Option<String>,
}

/// `dump` is the output of `pw-dump`: a JSON array of PipeWire objects.
pub fn sink_in_dump(dump: &[u8], address: &str) -> Result<bool> {
    let objects: Vec<Object> = serde_json::from_slice(dump).context("unexpected pw-dump output")?;
    Ok(objects.into_iter().filter_map(|o| o.info?.props).any(|p| {
        p.media_class.as_deref() == Some("Audio/Sink")
            && p.address.is_some_and(|a| a.eq_ignore_ascii_case(address))
    }))
}

pub async fn sink_present(address: &str) -> Result<bool> {
    let child = Command::new("pw-dump")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(PW_DUMP_TIMEOUT, child)
        .await
        .context("pw-dump did not finish")?
        .context("cannot run pw-dump")?;
    if !output.status.success() {
        bail!("pw-dump failed ({})", output.status);
    }
    sink_in_dump(&output.stdout, address)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Trimmed pw-dump output in the shape PipeWire 1.4 prints on the Pi.
    const DUMP: &str = r#"[
      { "id": 0, "type": "PipeWire:Interface:Core", "version": 4,
        "info": { "cookie": 1, "props": { "core.name": "pipewire-0" } } },
      { "id": 31, "type": "PipeWire:Interface:Metadata", "props": { "metadata.name": "default" },
        "metadata": [ { "subject": 0, "key": "default.audio.sink", "value": { "name": "auto_null" } } ] },
      { "id": 55, "type": "PipeWire:Interface:Device", "info": { "props": {
          "api.bluez5.address": "02:11:22:AA:BB:CC", "media.class": "Audio/Device", "device.name": "bluez_card.02_11_22_AA_BB_CC" } } },
      { "id": 60, "type": "PipeWire:Interface:Node", "info": { "max-input-ports": 65, "state": "suspended", "props": {
          "api.bluez5.address": "02:11:22:AA:BB:CC", "api.bluez5.codec": "sbc", "media.class": "Audio/Sink",
          "node.name": "bluez_output.02_11_22_AA_BB_CC.1", "priority.session": 1010, "node.pause-on-idle": false } } },
      { "id": 70, "type": "PipeWire:Interface:Node", "info": { "props": {
          "media.class": "Stream/Output/Audio", "node.name": "spotify", "application.name": "Spotify" } } },
      { "id": 71, "type": "PipeWire:Interface:Link", "info": { "props": null } }
    ]"#;

    #[test]
    fn finds_the_speaker_sink() {
        assert!(sink_in_dump(DUMP.as_bytes(), "02:11:22:AA:BB:CC").unwrap());
        assert!(sink_in_dump(DUMP.as_bytes(), "02:11:22:aa:bb:cc").unwrap());
    }

    #[test]
    fn other_speakers_and_non_sinks_do_not_count() {
        assert!(!sink_in_dump(DUMP.as_bytes(), "AA:BB:CC:DD:EE:FF").unwrap());
        // Card device only, as right after Connect(): the sink is not there yet.
        let card_only = r#"[ { "id": 55, "type": "PipeWire:Interface:Device", "info": { "props": {
            "api.bluez5.address": "02:11:22:AA:BB:CC", "media.class": "Audio/Device" } } },
          { "id": 40, "type": "PipeWire:Interface:Node", "info": { "props": {
            "media.class": "Audio/Sink", "node.name": "auto_null" } } } ]"#;
        assert!(!sink_in_dump(card_only.as_bytes(), "02:11:22:AA:BB:CC").unwrap());
        assert!(!sink_in_dump(b"[]", "02:11:22:AA:BB:CC").unwrap());
    }

    #[test]
    fn garbage_is_an_error_not_a_missing_sink() {
        assert!(sink_in_dump(b"", "02:11:22:AA:BB:CC").is_err());
        assert!(sink_in_dump(b"{}", "02:11:22:AA:BB:CC").is_err());
    }
}
