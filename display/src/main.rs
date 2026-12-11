//! ritititi-display: shows the cover of the track Ritititi is playing on the 64x64 LED panel,
//! and nothing else. The panel is dark when nothing is playing here.
//!
//! It follows Soloist's local WebSocket events, fetches the 64x64 cover with `curl` and hands it
//! to the panel driver. It must start as root (the driver maps `/dev/mem`) and then runs as user
//! `daemon`. Design: `docs/DECISIONS.md` D29.

mod panel;
mod state;

use std::{process::ExitCode, time::Duration};

use anyhow::{Context, Result, bail};
use futures_util::StreamExt;
use tokio::{
    process::Command,
    signal::unix::{SignalKind, signal},
};
use tokio_tungstenite::tungstenite::Message;

use panel::Panel;
use state::State;

const RECONNECT_DELAY: Duration = Duration::from_secs(2);
const DEFAULT_WS: &str = "127.0.0.1:9091";
/// Percent of the driver's lightness scale, which is perceptual, not linear. With the refresh
/// timing in `panel.rs` the LEDs are on for half of each frame; 51 then gives the light that 40
/// gave in the bring-up, when they were on for 88 % of it.
const DEFAULT_BRIGHTNESS: u8 = 51;

/// Lines go to stderr, which systemd puts in the journal.
struct StderrLog;
impl log::Log for StderrLog {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        eprintln!("{}: {}", record.level(), record.args());
    }
    fn flush(&self) {}
}

fn main() -> ExitCode {
    log::set_logger(&StderrLog).ok();
    log::set_max_level(log::LevelFilter::Info);
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let (mut ws, mut brightness) = (DEFAULT_WS.to_owned(), DEFAULT_BRIGHTNESS);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().with_context(|| format!("{arg} needs a value"))?;
        match arg.as_str() {
            "--ws" => ws = value,
            "--brightness" => {
                brightness = value.parse().ok().filter(|b| (1..=100).contains(b)).context("--brightness takes 1-100")?;
            }
            _ => bail!("unknown option {arg}; usage: ritititi-display [--ws ADDR:PORT] [--brightness 1-100]"),
        }
    }

    // Before anything else: this needs root and drops the privileges of the whole process.
    let mut panel = Panel::new(brightness).context("could not start the LED panel driver")?;
    log::info!("panel ready, brightness {brightness} %, following Soloist at ws://{ws}");

    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    runtime.block_on(async {
        let mut terminate = signal(SignalKind::terminate())?;
        let mut interrupt = signal(SignalKind::interrupt())?;
        tokio::select! {
            _ = follow(&ws, &mut panel) => {}
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
        anyhow::Ok(())
    })?;
    panel.blank().ok();
    log::info!("panel dark, stopping");
    Ok(())
}

/// Connects to Soloist again and again; the panel is dark while there is no connection.
async fn follow(ws: &str, panel: &mut Panel) {
    let mut reported = false;
    loop {
        match tokio_tungstenite::connect_async(format!("ws://{ws}")).await {
            Ok((stream, _)) => {
                log::info!("connected to Soloist");
                reported = false;
                session(stream, panel).await;
                log::warn!("connection to Soloist lost");
                panel.blank().ok();
            }
            Err(error) if !reported => {
                log::warn!("cannot reach Soloist ({error}); retrying every {} s", RECONNECT_DELAY.as_secs());
                reported = true;
            }
            Err(_) => {}
        }
        tokio::time::sleep(RECONNECT_DELAY).await;
    }
}

/// One connection: keep the panel in step with what Soloist reports until the stream ends.
async fn session<S>(mut stream: S, panel: &mut Panel)
where
    S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let mut state = State::default();
    // What the panel was last asked to show (`None` = dark). A cover that failed to load is
    // remembered too, so it is not fetched again on every event.
    let mut shown: Option<String> = None;
    while let Some(Ok(message)) = stream.next().await {
        let Message::Text(text) = message else { continue };
        let Ok(event) = serde_json::from_str(&text) else { continue };
        state.apply(&event);
        let wanted = state.wanted().map(str::to_owned);
        if wanted == shown {
            continue;
        }
        let result = match &wanted {
            Some(url) => match cover(url).await {
                Ok(rgb) => panel.show(&rgb),
                Err(error) => {
                    log::warn!("no cover: {error:#}");
                    panel.blank()
                }
            },
            None => panel.blank(),
        };
        if let Err(error) = result {
            log::error!("panel: {error:#}");
        }
        log::info!("{}", if wanted.is_some() { "new cover" } else { "dark" });
        shown = wanted;
    }
}

/// Downloads a cover and returns it as 64x64 RGB.
async fn cover(url: &str) -> Result<Vec<u8>> {
    let output = Command::new("curl")
        .args(["--silent", "--fail", "--max-time", "10", "--proto", "=https", "--max-filesize", "4000000", "--"])
        .arg(url)
        .kill_on_drop(true)
        .output()
        .await
        .context("could not run curl")?;
    if !output.status.success() {
        bail!("curl ended with {}", output.status);
    }
    let mut decoder = jpeg_decoder::Decoder::new(&output.stdout[..]);
    let pixels = decoder.decode().context("the cover is not a JPEG this program can read")?;
    let info = decoder.info().context("JPEG without a header")?;
    let rgb = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => pixels,
        jpeg_decoder::PixelFormat::L8 => pixels.iter().flat_map(|&v| [v, v, v]).collect(),
        other => bail!("unsupported JPEG pixel format {other:?}"),
    };
    state::fit(&rgb, info.width.into(), info.height.into()).context("JPEG with inconsistent size")
}
