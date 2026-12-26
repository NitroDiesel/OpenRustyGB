//! RGB controller (`0x004F`) direct / multiple-color sequence.
//!
//! Eight output reports. Config uses LED 0 as color 1 and black as color 2.
//! Bytes 17..64 of the config report are `0xFF`.

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::error::{ApplyError, ProtocolError, require_len};
use crate::report::{REPORT_LEN, from_payload, write_reports};

pub const RGB_LED_COUNT: usize = 4;

fn put_rgb(bytes: &mut [u8; REPORT_LEN], index: usize, color: Rgb8) {
    bytes[index] = color.r;
    bytes[index + 1] = color.g;
    bytes[index + 2] = color.b;
}

/// # Errors
///
/// Returns [`ProtocolError::ColorCount`] when `colors` is not 4 LEDs.
pub fn rgb_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    require_len(colors.len(), RGB_LED_COUNT)?;
    let mut color_packet = [0_u8; REPORT_LEN];
    color_packet[1] = 0x51;
    color_packet[2] = 0xA8;
    put_rgb(&mut color_packet, 5, colors[0]);
    put_rgb(&mut color_packet, 8, colors[1]);
    put_rgb(&mut color_packet, 11, colors[2]);
    put_rgb(&mut color_packet, 14, colors[3]);

    let mut config = [0_u8; REPORT_LEN];
    config[1] = 0x51;
    config[2] = 0x2C;
    config[5] = 0x04;
    config[8] = 0xFF;
    config[9] = 0xFF;
    config[10] = 0xFF;
    put_rgb(&mut config, 11, colors[0]);
    for byte in &mut config[17..] {
        *byte = 0xFF;
    }

    Ok(vec![
        from_payload(&[0x41, 0x80]),
        from_payload(&[0x51, 0x30]),
        OutputReport::from_array(color_packet),
        from_payload(&[0x51, 0x28, 0x00, 0x00, 0x04]),
        from_payload(&[0x51, 0x30]),
        OutputReport::from_array(config),
        from_payload(&[0x50, 0x55]),
        from_payload(&[0x41, 0x00]),
    ])
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when `colors` is not 4 LEDs.
pub fn apply_rgb<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &rgb_reports(colors)?)
}
