//! First-light test for the 64x64 LED panel on the Adafruit bonnet (docs/PLAN.md, step 6).
//! Throwaway bring-up code, not part of the daemon. Must run as root: the driver maps /dev/mem.
//!
//!   sudo ./display-test                      all patterns once, 8 s each, brightness 30 %
//!   sudo ./display-test --pattern grid --seconds 60
//!   sudo ./display-test --mapping hat-pwm --slowdown 2 --brightness 50 --loop
//!   sudo ./display-test --pattern gradient --tag 2     (2 white blocks top-left mark the run)

use std::{
    env,
    process::ExitCode,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use rpi_led_panel::{Canvas, HardwareMapping, LedSequence, RGBMatrix, RGBMatrixConfig};

const PATTERNS: [(&str, &str); 7] = [
    ("red", "the whole panel red, evenly lit"),
    ("green", "the whole panel green"),
    ("blue", "the whole panel blue"),
    ("white", "the whole panel white: the highest current the panel can draw at this brightness"),
    (
        "corners",
        "white frame; 8x8 blocks: top-left RED, top-right GREEN, bottom-left BLUE, \
         bottom-right YELLOW; a white diagonal from top-left to bottom-right",
    ),
    (
        "grid",
        "8 horizontal and 8 vertical white lines at 0,1,2,4,8,16,32,63 (packed in the top-left, \
         wider apart towards bottom-right). A missing or doubled line means an address line is wrong",
    ),
    (
        "gradient",
        "four bands, top to bottom: red, green, blue, white, each fading from dark (left) to \
         bright (right), smooth and without flicker",
    ),
];

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, Ordering::Relaxed);
}

/// Shows the driver's own warnings and hints, which would otherwise be dropped.
struct StderrLog;
impl log::Log for StderrLog {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        eprintln!("[driver {}] {}", record.level(), record.args());
    }
    fn flush(&self) {}
}

fn draw(pattern: &str, c: &mut Canvas) {
    let (w, h) = (c.width(), c.height());
    match pattern {
        "red" => c.fill(255, 0, 0),
        "green" => c.fill(0, 255, 0),
        "blue" => c.fill(0, 0, 255),
        "white" => c.fill(255, 255, 255),
        "corners" => {
            for i in 0..w.min(h) {
                c.set_pixel(i, i, 255, 255, 255);
            }
            for x in 0..w {
                c.set_pixel(x, 0, 255, 255, 255);
                c.set_pixel(x, h - 1, 255, 255, 255);
            }
            for y in 0..h {
                c.set_pixel(0, y, 255, 255, 255);
                c.set_pixel(w - 1, y, 255, 255, 255);
            }
            for dy in 2..10 {
                for dx in 2..10 {
                    c.set_pixel(dx, dy, 255, 0, 0);
                    c.set_pixel(w - 1 - dx, dy, 0, 255, 0);
                    c.set_pixel(dx, h - 1 - dy, 0, 0, 255);
                    c.set_pixel(w - 1 - dx, h - 1 - dy, 255, 255, 0);
                }
            }
        }
        "grid" => {
            for &n in &[0usize, 1, 2, 4, 8, 16, 32, 63] {
                for i in 0..w.max(h) {
                    if n < h && i < w {
                        c.set_pixel(i, n, 255, 255, 255);
                    }
                    if n < w && i < h {
                        c.set_pixel(n, i, 255, 255, 255);
                    }
                }
            }
        }
        "gradient" => {
            for y in 0..h {
                for x in 0..w {
                    let v = (x * 255 / (w - 1)) as u8;
                    match y * 4 / h {
                        0 => c.set_pixel(x, y, v, 0, 0),
                        1 => c.set_pixel(x, y, 0, v, 0),
                        2 => c.set_pixel(x, y, 0, 0, v),
                        _ => c.set_pixel(x, y, v, v, v),
                    }
                }
            }
        }
        _ => unreachable!("pattern names are checked in main"),
    }
}

fn usage() -> ExitCode {
    eprintln!(
        "usage: sudo display-test [--pattern NAME] [--seconds N] [--brightness 1-100] [--loop] [--tag 0-8]\n\
         \x20      [--mapping hat|hat-pwm] [--slowdown N] [--pwm-bits 1-11] [--rgb-sequence RGB|RBG|GRB|GBR|BRG|BGR]\n\
         patterns: {}",
        PATTERNS.map(|p| p.0).join(", ")
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let mut config = RGBMatrixConfig {
        hardware_mapping: HardwareMapping::adafruit_hat(),
        rows: 64,
        cols: 64,
        led_brightness: 30,
        ..Default::default()
    };
    let mut only: Option<String> = None;
    let mut seconds = 8u64;
    let mut repeat = false;
    let mut tag = 0usize;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--loop" {
            repeat = true;
            continue;
        }
        let Some(value) = args.next() else { return usage() };
        let number = value.parse::<u64>().ok();
        match (arg.as_str(), number) {
            ("--pattern", _) if PATTERNS.iter().any(|p| p.0 == value) => only = Some(value),
            ("--seconds", Some(n)) if n > 0 => seconds = n,
            ("--tag", Some(n)) if n <= 8 => tag = n as usize,
            ("--brightness", Some(n)) if (1..=100).contains(&n) => config.led_brightness = n as u8,
            ("--slowdown", Some(n)) if n <= 10 => config.slowdown = Some(n as u32),
            ("--pwm-bits", Some(n)) if (1..=11).contains(&n) => config.pwm_bits = n as usize,
            ("--mapping", _) if value == "hat" => config.hardware_mapping = HardwareMapping::adafruit_hat(),
            ("--mapping", _) if value == "hat-pwm" => {
                config.hardware_mapping = HardwareMapping::adafruit_hat_pwm();
            }
            ("--rgb-sequence", _) => match value.parse::<LedSequence>() {
                Ok(sequence) => config.led_sequence = sequence,
                Err(_) => return usage(),
            },
            _ => return usage(),
        }
    }

    log::set_logger(&StderrLog).ok();
    log::set_max_level(log::LevelFilter::Info);
    // SAFETY: the handler only stores to an atomic, which is async-signal-safe.
    unsafe {
        libc::signal(libc::SIGINT, on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t);
        libc::signal(libc::SIGTERM, on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t);
    }

    println!(
        "brightness {} %, pwm bits {}, slowdown {}",
        config.led_brightness,
        config.pwm_bits,
        config.slowdown.map_or("auto".to_string(), |s| s.to_string())
    );
    let (mut matrix, mut canvas) = match RGBMatrix::new(config) {
        Ok(pair) => pair,
        Err(error) => {
            eprintln!("could not start the panel driver: {error}");
            let mut source = std::error::Error::source(&error);
            while let Some(cause) = source {
                eprintln!("  caused by: {cause}");
                source = cause.source();
            }
            return ExitCode::FAILURE;
        }
    };
    println!("driver started, canvas {}x{}. Ctrl-C blanks the panel and exits.", canvas.width(), canvas.height());

    'outer: loop {
        for (name, expect) in PATTERNS {
            if only.as_deref().is_some_and(|o| o != name) {
                continue;
            }
            println!("\n== {name}: {expect}");
            let end = Instant::now() + Duration::from_secs(seconds);
            while Instant::now() < end {
                if STOP.load(Ordering::Relaxed) {
                    break 'outer;
                }
                draw(name, &mut canvas);
                // Run marker: `tag` white 3x3 blocks in the top-left corner.
                for k in 0..tag {
                    for dy in 1..4 {
                        for dx in 1..4 {
                            canvas.set_pixel(k * 5 + dx, dy, 255, 255, 255);
                        }
                    }
                }
                canvas = match matrix.update_on_vsync(canvas) {
                    Ok(next) => next,
                    Err(error) => {
                        eprintln!("the refresh thread stopped: {error}");
                        return ExitCode::FAILURE;
                    }
                };
            }
            println!("   refresh rate: {} Hz", matrix.framerate());
        }
        if !repeat {
            break;
        }
    }

    if let Err(error) = matrix.suspend() {
        eprintln!("could not blank the panel: {error}");
    }
    println!("\npanel blanked, done.");
    ExitCode::SUCCESS
}
