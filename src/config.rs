//! `~/.config/ritititi/config.toml` → [`Config`], with defaults and validation.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub soloist: Soloist,
    /// The MVP uses the first entry; the list is there for a picker later.
    #[serde(default)]
    pub speaker: Vec<Speaker>,
    #[serde(default)]
    pub timing: Timing,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Soloist {
    pub ws_addr: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Speaker {
    pub name: String,
    /// Bluetooth address, `AA:BB:CC:DD:EE:FF`.
    pub address: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Timing {
    /// How long to try to bring the speaker up before giving the playback back.
    pub connect_timeout_s: u64,
    /// Release the speaker after this long without playback. 0 = stay connected.
    pub idle_disconnect_s: u64,
}

impl Default for Soloist {
    fn default() -> Self {
        Self { ws_addr: "127.0.0.1:9091".into() }
    }
}

impl Default for Timing {
    fn default() -> Self {
        Self { connect_timeout_s: 30, idle_disconnect_s: 600 }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("cannot read {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("invalid config {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut config: Config = toml::from_str(text)?;
        if config.speaker.is_empty() {
            bail!("no [[speaker]] entry");
        }
        for speaker in &mut config.speaker {
            speaker.address = speaker.address.to_ascii_uppercase();
            if !is_bluetooth_address(&speaker.address) {
                bail!("speaker \"{}\": \"{}\" is not a Bluetooth address", speaker.name, speaker.address);
            }
        }
        if !(5..=300).contains(&config.timing.connect_timeout_s) {
            bail!("timing.connect_timeout_s must be between 5 and 300");
        }
        Ok(config)
    }

    /// `$XDG_CONFIG_HOME/ritititi/config.toml`, falling back to `~/.config`.
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
        base.join("ritititi/config.toml")
    }
}

fn is_bluetooth_address(s: &str) -> bool {
    let parts: Vec<&str> = s.split(':').collect();
    parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_config_gets_defaults() {
        let c = Config::parse("[[speaker]]\nname = \"Kitchen\"\naddress = \"02:11:22:aa:bb:cc\"\n").unwrap();
        assert_eq!(c.soloist.ws_addr, "127.0.0.1:9091");
        assert_eq!(c.speaker[0].address, "02:11:22:AA:BB:CC");
        assert_eq!(c.timing.connect_timeout_s, 30);
        assert_eq!(c.timing.idle_disconnect_s, 600);
    }

    #[test]
    fn example_file_parses() {
        let c = Config::parse(include_str!("../deploy/config.example.toml")).unwrap();
        assert_eq!(c.speaker.len(), 1);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(Config::parse("").is_err(), "no speaker");
        assert!(Config::parse("[[speaker]]\nname = \"x\"\naddress = \"02:11:22\"\n").is_err());
        assert!(Config::parse("[[speaker]]\nname = \"x\"\naddress = \"02:11:22:AA:BB:CC\"\nvolume = 3\n").is_err());
        let short = "[[speaker]]\nname = \"x\"\naddress = \"02:11:22:AA:BB:CC\"\n[timing]\nconnect_timeout_s = 1\n";
        assert!(Config::parse(short).is_err());
    }
}
