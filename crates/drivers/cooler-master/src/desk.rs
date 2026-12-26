//! GD160 direct mode. Two software-control reports, then seven frames per side.
//!
//! Each side's 96 LEDs are packed at the start of a 436-byte block. Discovery
//! reset packets are not part of a color update.

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::error::{ApplyError, ProtocolError, require_len};
use crate::report::{
    FRAMED_COLOR_BYTES, FrameHeader, REPORT_LEN, push_rgb, push_seven, software_mode_packet,
    write_reports,
};

pub const GD160_LEDS_PER_SIDE: usize = 96;
pub const GD160_LED_COUNT: usize = GD160_LEDS_PER_SIDE * 2;

/// # Errors
///
/// Returns [`ProtocolError::ColorCount`] when `colors` is not 192 LEDs.
pub fn gd160_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    require_len(colors.len(), GD160_LED_COUNT)?;
    let mut reports = vec![
        software_mode_packet(0x01, true),
        software_mode_packet(0x02, true),
    ];
    for side in 1..=2_u8 {
        let start = usize::from(side - 1) * GD160_LEDS_PER_SIDE;
        let mut image = [0_u8; FRAMED_COLOR_BYTES];
        let mut packed = Vec::new();
        push_rgb(&mut packed, &colors[start..start + GD160_LEDS_PER_SIDE]);
        image[..packed.len()].copy_from_slice(&packed);
        push_seven(
            &mut reports,
            &image,
            FrameHeader {
                command: 0x07,
                function: 0x02,
                zone: side,
                mode: 0x01,
                extra: 0xFF,
            },
        );
    }
    Ok(reports)
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when `colors` is not 192 LEDs.
pub fn apply_gd160<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &gd160_reports(colors)?)
}
