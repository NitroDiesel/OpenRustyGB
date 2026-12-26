//! Small ARGB direct stream. Zone byte is `0xFF` (`0 - 1` stored in `uint8_t`).

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::error::{ApplyError, ProtocolError};
use crate::report::{REPORT_LEN, append_led_stream, write_reports};

pub const SMALL_ARGB_MAX_LEDS: usize = 48;
pub const SMALL_ARGB_DIRECT_FIRMWARE: &str = "A202104052336";

/// Native `serial >= CM_SMALL_ARGB_FW0012` lexicographic compare.
#[must_use]
pub fn small_argb_direct_supported(serial: &str) -> bool {
    serial >= SMALL_ARGB_DIRECT_FIRMWARE
}

/// # Errors
///
/// Returns [`ProtocolError::LedCount`] when the LED count is outside `1..=48`.
pub fn small_argb_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    if colors.is_empty() || colors.len() > SMALL_ARGB_MAX_LEDS {
        return Err(ProtocolError::LedCount {
            max: SMALL_ARGB_MAX_LEDS,
            actual: colors.len(),
        });
    }
    let mut template = [0_u8; REPORT_LEN];
    template[2] = 0x10;
    template[3] = 0x02;
    template[4] = 0xFF;
    template[5] = u8::try_from(colors.len()).unwrap_or(0);
    let mut reports = Vec::new();
    append_led_stream(&mut reports, template, 6, colors);
    Ok(reports)
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when the LED count is outside `1..=48`.
pub fn apply_small_argb<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &small_argb_reports(colors)?)
}
