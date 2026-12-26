//! MP750 static color. Direct is one LED in static mode at normal speed (`0x80`).

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::error::{ApplyError, ProtocolError, require_len};
use crate::report::{REPORT_LEN, write_reports};

pub const MOUSEMAT_LED_COUNT: usize = 1;
/// `speed_mode_data[MP750_SPEED_NORMAL]`.
pub const MOUSEMAT_NORMAL_SPEED: u8 = 0x80;

#[must_use]
pub fn mousemat_report(color: Rgb8) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x01;
    bytes[2] = 0x04;
    bytes[3] = color.r;
    bytes[4] = color.g;
    bytes[5] = color.b;
    bytes[6] = MOUSEMAT_NORMAL_SPEED;
    OutputReport::from_array(bytes)
}

/// # Errors
///
/// Returns [`ProtocolError::ColorCount`] when `colors` is not one LED.
pub fn mousemat_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    require_len(colors.len(), MOUSEMAT_LED_COUNT)?;
    Ok(vec![mousemat_report(colors[0])])
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when `colors` is not one LED.
pub fn apply_mousemat<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &mousemat_reports(colors)?)
}
