//! Radeon RX 6000 / 6900 direct mode.
//!
//! Direct speed is `0xFF` and the random byte is `0`. The 6900 inserts the
//! second-color packet. The main report is `0xFF`-filled, then overwritten.

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::error::{ApplyError, ProtocolError, require_len};
use crate::report::{REPORT_LEN, from_payload, write_reports};

pub const GPU_LED_COUNT: usize = 1;
pub const GPU_DIRECT_MODE: u8 = 0x00;
pub const GPU_DIRECT_SPEED: u8 = 0xFF;
pub const GPU_DIRECT_BRIGHTNESS: u8 = 0xFF;

fn main_packet(color: Rgb8, brightness: u8) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0xFF_u8; REPORT_LEN];
    bytes[0] = 0x00;
    bytes[1] = 0x51;
    bytes[2] = 0x2C;
    bytes[3] = 0x01;
    bytes[4] = 0x00;
    bytes[5] = GPU_DIRECT_MODE;
    bytes[6] = GPU_DIRECT_SPEED;
    bytes[7] = 0x00;
    bytes[8] = 0xFF;
    bytes[9] = 0xFF;
    bytes[10] = brightness;
    bytes[11] = color.r;
    bytes[12] = color.g;
    bytes[13] = color.b;
    bytes[14] = 0x00;
    bytes[15] = 0x00;
    bytes[16] = 0x00;
    OutputReport::from_array(bytes)
}

fn second_colour(color: Rgb8) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x51;
    bytes[2] = 0x9C;
    bytes[3] = 0x01;
    bytes[5] = color.r;
    bytes[6] = color.g;
    bytes[7] = color.b;
    OutputReport::from_array(bytes)
}

fn colour_config() -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x51;
    bytes[2] = 0xA0;
    bytes[3] = 0x01;
    bytes[6] = 0x03;
    bytes[9] = 0x05;
    bytes[10] = 0x06;
    for byte in &mut bytes[0x0B..=0x19] {
        *byte = GPU_DIRECT_MODE;
    }
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn gpu_reports(
    radeon_6900: bool,
    color: Rgb8,
    brightness: u8,
) -> Vec<OutputReport<REPORT_LEN>> {
    let mut reports = vec![from_payload(&[0x41, 0x80])];
    if radeon_6900 {
        reports.push(second_colour(color));
    }
    reports.push(main_packet(color, brightness));
    reports.push(colour_config());
    reports.push(from_payload(&[0x51, 0x28, 0x00, 0x00, 0xE0]));
    reports
}

/// # Errors
///
/// Returns [`ProtocolError::ColorCount`] when `colors` is not one LED.
pub fn gpu_direct_reports(
    radeon_6900: bool,
    colors: &[Rgb8],
    brightness: u8,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    require_len(colors.len(), GPU_LED_COUNT)?;
    Ok(gpu_reports(radeon_6900, colors[0], brightness))
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when `colors` is not one LED.
pub fn apply_gpu<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    radeon_6900: bool,
    colors: &[Rgb8],
    brightness: u8,
) -> Result<(), ApplyError<W::Error>> {
    write_reports(
        writer,
        &gpu_direct_reports(radeon_6900, colors, brightness)?,
    )
}
