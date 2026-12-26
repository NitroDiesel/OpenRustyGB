//! GM27-FQS direct mode. Arms software mode, then seven 65-byte frames.
//!
//! The 47 LED colors occupy the start of a 436-byte image. The rest is zero
//! and is still copied into the frames.

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::error::{ApplyError, ProtocolError, require_len};
use crate::report::{
    FRAMED_COLOR_BYTES, FrameHeader, REPORT_LEN, push_rgb, push_seven, software_mode_packet,
    write_reports,
};

pub const MONITOR_LED_COUNT: usize = 47;

/// # Errors
///
/// Returns [`ProtocolError::ColorCount`] when `colors` is not 47 LEDs.
pub fn monitor_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    require_len(colors.len(), MONITOR_LED_COUNT)?;
    let mut image = [0_u8; FRAMED_COLOR_BYTES];
    let mut packed = Vec::new();
    push_rgb(&mut packed, colors);
    image[..packed.len()].copy_from_slice(&packed);
    let mut reports = vec![software_mode_packet(0x02, true)];
    push_seven(
        &mut reports,
        &image,
        FrameHeader {
            command: 0x07,
            function: 0x02,
            zone: 0x02,
            mode: 0x01,
            extra: 0x80,
        },
    );
    Ok(reports)
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when `colors` is not 47 LEDs.
pub fn apply_monitor<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &monitor_reports(colors)?)
}
