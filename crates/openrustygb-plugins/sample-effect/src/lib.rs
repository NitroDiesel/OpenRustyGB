//! Sample `OpenRustyGB` effect: a brightness wave in the chosen color.
//!
//! The contract is in `docs/architecture/effect-plugins.md`. This crate needs no
//! `unsafe` blocks. The `#[unsafe(no_mangle)]` attributes only fix export names.

use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering::Relaxed};

const MAX_LEDS: usize = 4096;

/// The frame the host reads. Relaxed atomics are plain stores on `wasm32`.
static FRAME: [[AtomicU8; 3]; MAX_LEDS] = [const { [const { AtomicU8::new(0) }; 3] }; MAX_LEDS];
static LED_COUNT: AtomicUsize = AtomicUsize::new(0);

#[unsafe(no_mangle)]
pub extern "C" fn orp_abi_version() -> u32 {
    1
}

/// Returns the frame address, or 0 when the LED count is not supported.
#[unsafe(no_mangle)]
pub extern "C" fn orp_init(led_count: u32) -> *const u8 {
    let led_count = led_count as usize;
    if led_count == 0 || led_count > MAX_LEDS {
        return std::ptr::null();
    }
    LED_COUNT.store(led_count, Relaxed);
    FRAME.as_ptr().cast()
}

/// Writes one frame. `color` is `0x00RRGGBB`. Returns 0 for success.
#[unsafe(no_mangle)]
pub extern "C" fn orp_render(time_ms: u64, color: u32) -> u32 {
    let [_, red, green, blue] = color.to_be_bytes();
    let mut phase = (time_ms / 4) as u8;
    for led in FRAME.iter().take(LED_COUNT.load(Relaxed)) {
        let level = brightness(phase);
        for (cell, channel) in led.iter().zip([red, green, blue]) {
            cell.store(scale(channel, level), Relaxed);
        }
        phase = phase.wrapping_add(16);
    }
    0
}

/// A triangle wave from 0 to 254 and back.
fn brightness(phase: u8) -> u8 {
    if phase < 128 {
        phase * 2
    } else {
        (255 - phase) * 2
    }
}

fn scale(channel: u8, level: u8) -> u8 {
    (u16::from(channel) * u16::from(level) / 254) as u8
}

#[cfg(test)]
mod tests {
    use super::{brightness, scale};

    #[test]
    fn wave_spans_the_full_range() {
        assert_eq!([0, 127, 128, 255].map(brightness), [0, 254, 254, 0]);
        assert_eq!(scale(255, 254), 255);
        assert_eq!(scale(255, 0), 0);
    }
}
