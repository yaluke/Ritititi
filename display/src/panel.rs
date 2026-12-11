//! The LED panel behind two calls: show a 64x64 RGB image, or go dark.
//!
//! Hardware setup that works (found in the bring-up, `docs/SPIKE.md`): Adafruit bonnet with the
//! GPIO4-GPIO18 wire, mapping `AdafruitHatPwm`, slowdown 2, `snd_bcm2835` blacklisted.
//!
//! Refresh timing (`docs/SPIKE.md`, "Display: brief dimming"): the LED on-times are timed by
//! hardware, the time between them by the driver's thread. With the driver's defaults (11 bit
//! planes from 130 ns, target 120 Hz) a frame needs 9.6 ms, the target is never met, and every
//! slowdown of the thread stretches the frame and dims the picture. The constants below make a
//! frame short enough to leave about a third of a fixed 8.3 ms period unused, so slowdowns up to
//! that size no longer change the brightness.

use anyhow::Result;

use crate::state::SIDE;

/// Bit planes shown. The driver always computes 11 and drops the shortest ones.
#[cfg(target_os = "linux")]
const PWM_BITS: usize = 10;
/// On-time of the shortest of the 11 planes. Half the driver's default; that plane is the one
/// dropped, so the shortest pulse shown stays about 130 ns and the longest becomes 66 µs.
#[cfg(target_os = "linux")]
const PWM_LSB_NANOSECONDS: u32 = 65;
/// Frames per second. The driver sleeps out the rest of each period, which keeps the period fixed.
#[cfg(target_os = "linux")]
const REFRESH_RATE: usize = 120;

#[cfg(target_os = "linux")]
pub struct Panel {
    matrix: rpi_led_panel::RGBMatrix,
    /// The canvas to draw the next picture on; the driver hands one back for each one shown.
    canvas: Option<rpi_led_panel::Canvas>,
}

#[cfg(target_os = "linux")]
impl Panel {
    /// Starts the driver's refresh thread. Needs root; the driver then drops to user `daemon`.
    pub fn new(brightness: u8) -> Result<Self> {
        let config = rpi_led_panel::RGBMatrixConfig {
            hardware_mapping: rpi_led_panel::HardwareMapping::adafruit_hat_pwm(),
            rows: SIDE,
            cols: SIDE,
            slowdown: Some(2),
            pwm_bits: PWM_BITS,
            pwm_lsb_nanoseconds: PWM_LSB_NANOSECONDS,
            refresh_rate: REFRESH_RATE,
            led_brightness: brightness,
            ..Default::default()
        };
        let (mut matrix, canvas) = rpi_led_panel::RGBMatrix::new(config)?;
        matrix.suspend().map_err(|e| anyhow::anyhow!("{e}"))?;
        Ok(Self { matrix, canvas: Some(canvas) })
    }

    /// Shows `rgb` (`SIDE * SIDE * 3` bytes, row by row) until the next call.
    pub fn show(&mut self, rgb: &[u8]) -> Result<()> {
        let mut canvas = self.canvas.take().ok_or_else(|| anyhow::anyhow!("the panel driver has stopped"))?;
        for (i, pixel) in rgb.chunks_exact(3).take(SIDE * SIDE).enumerate() {
            canvas.set_pixel(i % SIDE, i / SIDE, pixel[0], pixel[1], pixel[2]);
        }
        self.canvas = Some(self.matrix.update_on_vsync(canvas).map_err(|e| anyhow::anyhow!("{e}"))?);
        Ok(())
    }

    /// Switches the LEDs off and stops refreshing, which frees the CPU core.
    pub fn blank(&mut self) -> Result<()> {
        self.matrix.suspend().map_err(|e| anyhow::anyhow!("{e}"))
    }
}

/// Stand-in so the program builds and its tests run on the development Mac.
#[cfg(not(target_os = "linux"))]
pub struct Panel;

#[cfg(not(target_os = "linux"))]
impl Panel {
    pub fn new(_brightness: u8) -> Result<Self> {
        log::warn!("no LED panel on this platform; pictures are only logged");
        Ok(Self)
    }

    pub fn show(&mut self, rgb: &[u8]) -> Result<()> {
        log::info!("would show a picture of {} pixels", rgb.len() / 3);
        Ok(())
    }

    pub fn blank(&mut self) -> Result<()> {
        log::info!("would blank the panel");
        Ok(())
    }
}

const _: () = assert!(SIDE == 64);
