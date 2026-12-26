//! Explicit, offline effect rendering. No HID enumeration or output.
use std::error::Error;
use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use openrustygb_plugins::{EffectModule, FrameInput, Limits};

pub(super) const USAGE: &str = "  openrustygb render-effect <manifest.orp.json|module.wasm> <LEDs 1–4096> <RRGGBB> <frames 1–75> (offline, 25 fps samples)";

pub(super) fn dispatch(args: &[String]) -> Option<Result<(), Box<dyn Error>>> {
    match args {
        [cmd, file, leds, color, frames] if cmd == "render-effect" => {
            Some(render(Path::new(file), leds, color, frames))
        }
        _ => None,
    }
}

fn render(file: &Path, leds: &str, color: &str, frames: &str) -> Result<(), Box<dyn Error>> {
    let count = frames.parse::<u32>()?;
    if !(1..=75).contains(&count) {
        return Err("Choose between 1 and 75 frames.".into());
    }
    let color = super::parse_rgb(color)?;
    let leds = leds.parse::<usize>()?;
    let module = EffectModule::open(file)?;
    let mut effect = module.instantiate(leds, Limits::default())?;
    let mut out = io::BufWriter::new(io::stdout().lock());
    let deadline = Instant::now() + Duration::from_secs(5);
    for n in 0..count {
        if Instant::now() >= deadline {
            return Err("Effect exceeded the five-second render budget.".into());
        }
        let time = Duration::from_millis(40 * u64::from(n));
        let row = effect.render(FrameInput { time, color })?;
        write!(out, "{}ms", time.as_millis())?;
        for led in row {
            write!(out, " #{:02X}{:02X}{:02X}", led.r, led.g, led.b)?;
        }
        writeln!(out)?;
    }
    out.flush()?;
    Ok(())
}
