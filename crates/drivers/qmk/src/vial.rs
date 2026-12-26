//! `VialRGB` direct color.
//!
//! `SendLEDs` writes `CMD_LIGHTING_SET_VALUE` / `VIALRGB_DIRECT_FASTSET`
//! with `hid_write`. Report id is `0`. The start index is a little-endian
//! `u16`, then a count, then up to nine `HSV` triples. The unused tail is
//! zero-filled. Every write is followed by a 1000 ms `hid_read_timeout`.

#![forbid(unsafe_code)]

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter, TimedInputReader};

use crate::hsv::write_hsv;
use crate::{ColorCountError, DirectError, validate_color_count, write_then_read};

/// `hid_write` length: `MSG_LEN + 1`.
pub const REPORT_LEN: usize = 33;
/// `hid_read_timeout` length: `sizeof(usb_buf) - 1`.
pub const READ_LEN: usize = 32;
/// Native `hid_read_timeout` argument.
pub const READ_TIMEOUT_MS: i32 = 1000;
/// Native direct chunk size.
pub const LEDS_PER_PACKET: usize = 9;
/// `CMD_LIGHTING_SET_VALUE`.
pub const CMD_LIGHTING_SET_VALUE: u8 = 0x07;
/// `VIALRGB_DIRECT_FASTSET`.
pub const VIALRGB_DIRECT_FASTSET: u8 = 0x42;

/// Builds `VialRGB` direct `hid_write` reports.
///
/// # Errors
///
/// Returns [`ColorCountError::Empty`] when `colors` is empty, or
/// [`ColorCountError::TooMany`] when a chunk start would not fit in `u16`.
pub fn direct_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, ColorCountError> {
    validate_color_count(colors.len(), LEDS_PER_PACKET, usize::from(u16::MAX))?;
    let mut reports = Vec::new();
    let mut start = 0usize;
    while start < colors.len() {
        let end = (start + LEDS_PER_PACKET).min(colors.len());
        let Ok(start_index) = u16::try_from(start) else {
            return Err(ColorCountError::TooMany {
                len: colors.len(),
                max: LEDS_PER_PACKET,
            });
        };
        reports.push(packet(start_index, &colors[start..end]));
        start = end;
    }
    Ok(reports)
}

fn packet(start: u16, colors: &[Rgb8]) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0u8; REPORT_LEN];
    bytes[1] = CMD_LIGHTING_SET_VALUE;
    bytes[2] = VIALRGB_DIRECT_FASTSET;
    let start_bytes = start.to_le_bytes();
    bytes[3] = start_bytes[0];
    bytes[4] = start_bytes[1];
    bytes[5] = u8::try_from(colors.len()).unwrap_or(0);
    for (index, color) in colors.iter().copied().enumerate() {
        write_hsv(&mut bytes, 6 + index * 3, color);
    }
    OutputReport::from_array(bytes)
}

/// Sends `VialRGB` `DeviceUpdateLEDs` and reads each acknowledgement.
///
/// # Errors
///
/// Returns [`DirectError::Report`] before any write when the color count is
/// rejected. Later packets are not sent after a write or timed-read failure.
pub fn apply_direct<T, E>(io: &mut T, colors: &[Rgb8]) -> Result<(), DirectError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + TimedInputReader<READ_LEN, Error = E>,
{
    let reports = direct_reports(colors).map_err(DirectError::Report)?;
    write_then_read(io, &reports, READ_TIMEOUT_MS)
}
