//! ARGB controller (`0x1011`) direct stream plus the RGB header static packet.
//!
//! Port index is the zone index `0..=3`, not the protocol port bitmask.
//! Empty ports send nothing. The RGB header is always the static-mode pair.

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::error::{ApplyError, ProtocolError};
use crate::report::{REPORT_LEN, append_led_stream, write_reports};

pub const ARGB_PORT_COUNT: usize = 4;
pub const ARGB_PORT_MAX_LEDS: usize = 48;

/// Serial strings native `GetVersion` accepts. Anything else is "Unsupported".
pub const ARGB_FW0023: &str = "A202011171238";
pub const ARGB_FW0028: &str = "A202105291658";

#[must_use]
pub fn argb_firmware_supported(serial: &str) -> bool {
    serial == ARGB_FW0023 || serial == ARGB_FW0028
}

/// `SetPortMode` direct arm. Not part of `DeviceUpdateLEDs`.
#[must_use]
pub fn argb_enter_direct_report() -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x80;
    bytes[2] = 0x01;
    bytes[3] = 0x01;
    bytes[4] = 0x02;
    OutputReport::from_array(bytes)
}

fn rgb_header_reports(color: Rgb8) -> [OutputReport<REPORT_LEN>; 2] {
    let mut arm = [0_u8; REPORT_LEN];
    arm[1] = 0x80;
    arm[2] = 0x01;
    arm[3] = 0x03;
    let mut mode = [0_u8; REPORT_LEN];
    mode[1] = 0x80;
    mode[2] = 0x04;
    mode[3] = 0x05;
    mode[4] = 0x10;
    mode[6] = 0xFF;
    mode[7] = color.r;
    mode[8] = color.g;
    mode[9] = color.b;
    [
        OutputReport::from_array(arm),
        OutputReport::from_array(mode),
    ]
}

/// # Errors
///
/// Returns [`ProtocolError::PortLedCount`] when any port has more than 48 LEDs.
pub fn argb_reports(
    ports: [&[Rgb8]; ARGB_PORT_COUNT],
    header: Rgb8,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    for (port, colors) in ports.iter().enumerate() {
        if colors.len() > ARGB_PORT_MAX_LEDS {
            return Err(ProtocolError::PortLedCount {
                port,
                max: ARGB_PORT_MAX_LEDS,
                actual: colors.len(),
            });
        }
    }
    let mut reports = Vec::new();
    for (port, colors) in ports.iter().enumerate() {
        let mut template = [0_u8; REPORT_LEN];
        template[2] = 0x07;
        template[3] = u8::try_from(port).unwrap_or(0);
        template[4] = u8::try_from(colors.len()).unwrap_or(0);
        append_led_stream(&mut reports, template, 5, colors);
    }
    reports.extend(rgb_header_reports(header));
    Ok(reports)
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when a port has more than 48 LEDs.
pub fn apply_argb<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    ports: [&[Rgb8]; ARGB_PORT_COUNT],
    header: Rgb8,
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &argb_reports(ports, header)?)
}
