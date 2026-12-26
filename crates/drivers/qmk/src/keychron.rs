//! Keychron direct color.
//!
//! `DeviceUpdateLEDs` sends `KC_KEYCHRON_RGB` / per-key set color with
//! `hid_write`. Report id is `0`. Each report carries up to nine `HSV`
//! triples. Native leaves the unused tail uninitialized; this port writes
//! zeros. Every write is followed by a 1000 ms `hid_read_timeout`.

#![forbid(unsafe_code)]

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter, TimedInputReader};

use crate::hsv::write_hsv;
use crate::{ColorCountError, DirectError, validate_color_count, write_then_read};

/// `hid_write` length: `KEYCHRON_QHE_PACKET_SIZE + 1`.
pub const REPORT_LEN: usize = 33;
/// `hid_read_timeout` length: `sizeof(usb_buf) - 1`.
pub const READ_LEN: usize = 32;
/// `KEYCHRON_QHE_HID_READ_TIMEOUT`.
pub const READ_TIMEOUT_MS: i32 = 1000;
/// Native direct chunk size.
pub const LEDS_PER_PACKET: usize = 9;
/// `KC_KEYCHRON_RGB`.
pub const KC_KEYCHRON_RGB: u8 = 0xA8;
/// `KEYCHRON_RGB_PER_KEY_SET_COLOR`.
pub const KEYCHRON_RGB_PER_KEY_SET_COLOR: u8 = 0x0A;

/// Builds Keychron direct `hid_write` reports.
///
/// # Errors
///
/// Returns [`ColorCountError::Empty`] when `colors` is empty, or
/// [`ColorCountError::TooMany`] when a chunk start would not fit in one byte.
pub fn direct_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, ColorCountError> {
    validate_color_count(colors.len(), LEDS_PER_PACKET, usize::from(u8::MAX))?;
    let mut reports = Vec::new();
    let mut start = 0usize;
    while start < colors.len() {
        let end = (start + LEDS_PER_PACKET).min(colors.len());
        let Ok(start_index) = u8::try_from(start) else {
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

fn packet(start: u8, colors: &[Rgb8]) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0u8; REPORT_LEN];
    bytes[1] = KC_KEYCHRON_RGB;
    bytes[2] = KEYCHRON_RGB_PER_KEY_SET_COLOR;
    bytes[3] = start;
    bytes[4] = u8::try_from(colors.len()).unwrap_or(0);
    for (index, color) in colors.iter().copied().enumerate() {
        write_hsv(&mut bytes, 5 + index * 3, color);
    }
    OutputReport::from_array(bytes)
}

/// Sends Keychron `DeviceUpdateLEDs` and reads each acknowledgement.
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
