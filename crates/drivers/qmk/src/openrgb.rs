//! `OpenRGB` `QMK` protocol version probe and direct packets.
//!
//! The version request is report id `0`, command `GET_PROTOCOL_VERSION`, then
//! `hid_read_timeout`. Rev 9 and Rev B direct packets are RGB chunks. Rev D
//! and Rev E direct packets carry a hardware index with each RGB triple.
//! Bulk direct is write-only, matching `DirectModeSetLEDs`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{
    ExactWriteError, OutputReport, OutputWriter, TimedInputReader, write_exact,
};

use crate::{ColorCountError, DirectError, Kind, validate_color_count, write_reports};

/// `QMK_OPENRGB_PACKET_SIZE` for both `hid_write` and `hid_read_timeout`.
pub const REPORT_LEN: usize = 65;
/// `QMK_OPENRGB_HID_READ_TIMEOUT`.
pub const READ_TIMEOUT_MS: i32 = 50;
/// Bound on the native unbounded version-read retry.
pub const VERSION_READ_ATTEMPTS: usize = 4;
/// `QMK_OPENRGB_GET_PROTOCOL_VERSION`.
pub const GET_PROTOCOL_VERSION: u8 = 0x01;
/// `QMK_OPENRGB_DIRECT_MODE_SET_LEDS`.
pub const DIRECT_MODE_SET_LEDS: u8 = 0x09;
/// Protocol `0x09`.
pub const PROTOCOL_VERSION_9: u8 = 0x09;
/// Protocol `0x0B`.
pub const PROTOCOL_VERSION_B: u8 = 0x0B;
/// Protocol `0x0C`. Direct packets match Rev B.
pub const PROTOCOL_VERSION_C: u8 = 0x0C;
/// Protocol `0x0D`.
pub const PROTOCOL_VERSION_D: u8 = 0x0D;
/// Protocol `0x0E`. Direct framing matches Rev D.
pub const PROTOCOL_VERSION_E: u8 = 0x0E;
/// Rev 9 constructor `max_led_count`, also the default batch size.
pub const REV9_MAX_LEDS_PER_UPDATE: usize = 20;
/// Rev B constructor `max_led_count`.
pub const REVB_MAX_LEDS_PER_UPDATE: usize = 20;
/// Rev D constructor `max_led_count`.
pub const REVD_MAX_LEDS_PER_UPDATE: usize = 15;
/// Rev E uses the Rev D controller, so the same batch cap.
pub const REVE_MAX_LEDS_PER_UPDATE: usize = 15;

const VERSION_BYTE: usize = 1;

/// Version probe. Byte 0 is report id `0` and byte 1 is [`GET_PROTOCOL_VERSION`].
#[must_use]
pub const fn protocol_version_request() -> OutputReport<REPORT_LEN> {
    let mut bytes = [0u8; REPORT_LEN];
    bytes[VERSION_BYTE] = GET_PROTOCOL_VERSION;
    OutputReport::from_array(bytes)
}

/// Maps a protocol byte to a [`Kind`].
///
/// `0x0C` selects Rev B direct packets. `0x0E` selects Rev E, which uses Rev D
/// framing. Other bytes do not select a controller.
#[must_use]
pub const fn kind_for_protocol_version(version: u8) -> Option<Kind> {
    match version {
        PROTOCOL_VERSION_9 => Some(Kind::OpenRgbRev9),
        PROTOCOL_VERSION_B | PROTOCOL_VERSION_C => Some(Kind::OpenRgbRevB),
        PROTOCOL_VERSION_D => Some(Kind::OpenRgbRevD),
        PROTOCOL_VERSION_E => Some(Kind::OpenRgbRevE),
        _ => None,
    }
}

/// Failure while reading the `OpenRGB` protocol version.
#[derive(Debug, Eq, PartialEq)]
pub enum VersionError<E> {
    /// `hid_write` failed or was short.
    Write(ExactWriteError<E>),
    /// `hid_read_timeout` failed.
    Read(E),
    /// Every attempt timed out.
    Timeout,
}

impl<E: fmt::Display> fmt::Display for VersionError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Write(error) => write!(formatter, "QMK version write failed: {error}"),
            Self::Read(error) => write!(formatter, "QMK version read failed: {error}"),
            Self::Timeout => formatter.write_str("QMK version read timed out"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for VersionError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Write(error) => Some(error),
            Self::Read(error) => Some(error),
            Self::Timeout => None,
        }
    }
}

/// Writes the version request and returns response byte 1.
///
/// The request is sent again after a timeout. Native retries forever; this
/// stops after [`VERSION_READ_ATTEMPTS`].
///
/// # Errors
///
/// Returns [`VersionError::Timeout`] when every read times out, or the
/// transport error from the write or timed read.
pub fn read_protocol_version<T, E>(io: &mut T) -> Result<u8, VersionError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + TimedInputReader<REPORT_LEN, Error = E>,
{
    let request = protocol_version_request();
    for _ in 0..VERSION_READ_ATTEMPTS {
        write_exact(io, &request).map_err(VersionError::Write)?;
        let mut response = [0u8; REPORT_LEN];
        let read = io
            .read_input_timeout(&mut response, READ_TIMEOUT_MS)
            .map_err(VersionError::Read)?;
        if read > 0 {
            return Ok(response.get(VERSION_BYTE).copied().unwrap_or(0));
        }
    }
    Err(VersionError::Timeout)
}

/// Rev 9 `DirectModeSetLEDs` packets.
///
/// # Errors
///
/// Returns [`ColorCountError`] when `colors` is empty, `leds_per_update` is
/// outside `1..=20`, or a chunk start would not fit in one byte.
pub fn rev9_direct_reports(
    colors: &[Rgb8],
    leds_per_update: usize,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ColorCountError> {
    rgb_direct_reports(colors, leds_per_update, REV9_MAX_LEDS_PER_UPDATE)
}

/// Rev B and Rev C `DirectModeSetLEDs` packets.
///
/// # Errors
///
/// Returns [`ColorCountError`] when `colors` is empty, `leds_per_update` is
/// outside `1..=20`, or a chunk start would not fit in one byte.
pub fn rev_b_direct_reports(
    colors: &[Rgb8],
    leds_per_update: usize,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ColorCountError> {
    rgb_direct_reports(colors, leds_per_update, REVB_MAX_LEDS_PER_UPDATE)
}

/// Rev D `DirectModeSetLEDs` packets.
///
/// `led_values` are the one-byte hardware indices native stores in `led_values`.
///
/// # Errors
///
/// Returns [`ColorCountError`] when the batch size, color count, or index
/// slice is rejected.
pub fn rev_d_direct_reports(
    colors: &[Rgb8],
    led_values: &[u8],
    leds_per_update: usize,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ColorCountError> {
    indexed_direct_reports(
        colors,
        led_values,
        leds_per_update,
        REVD_MAX_LEDS_PER_UPDATE,
    )
}

/// Rev E `DirectModeSetLEDs` packets. Framing matches Rev D.
///
/// # Errors
///
/// Returns [`ColorCountError`] when the batch size, color count, or index
/// slice is rejected.
pub fn rev_e_direct_reports(
    colors: &[Rgb8],
    led_values: &[u8],
    leds_per_update: usize,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ColorCountError> {
    indexed_direct_reports(
        colors,
        led_values,
        leds_per_update,
        REVE_MAX_LEDS_PER_UPDATE,
    )
}

/// Sends Rev 9 direct colors. No timed read.
///
/// # Errors
///
/// Returns [`DirectError::Report`] before any write when the color count or
/// batch size is rejected.
pub fn apply_rev9_direct<T, E>(
    io: &mut T,
    colors: &[Rgb8],
    leds_per_update: usize,
) -> Result<(), DirectError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E>,
{
    let reports = rev9_direct_reports(colors, leds_per_update).map_err(DirectError::Report)?;
    write_reports(io, &reports)
}

/// Sends Rev B direct colors. No timed read.
///
/// # Errors
///
/// Returns [`DirectError::Report`] before any write when the color count or
/// batch size is rejected.
pub fn apply_rev_b_direct<T, E>(
    io: &mut T,
    colors: &[Rgb8],
    leds_per_update: usize,
) -> Result<(), DirectError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E>,
{
    let reports = rev_b_direct_reports(colors, leds_per_update).map_err(DirectError::Report)?;
    write_reports(io, &reports)
}

/// Sends Rev D direct colors. No timed read.
///
/// # Errors
///
/// Returns [`DirectError::Report`] before any write when the color count,
/// indices, or batch size is rejected.
pub fn apply_rev_d_direct<T, E>(
    io: &mut T,
    colors: &[Rgb8],
    led_values: &[u8],
    leds_per_update: usize,
) -> Result<(), DirectError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E>,
{
    let reports =
        rev_d_direct_reports(colors, led_values, leds_per_update).map_err(DirectError::Report)?;
    write_reports(io, &reports)
}

/// Sends Rev E direct colors. No timed read.
///
/// # Errors
///
/// Returns [`DirectError::Report`] before any write when the color count,
/// indices, or batch size is rejected.
pub fn apply_rev_e_direct<T, E>(
    io: &mut T,
    colors: &[Rgb8],
    led_values: &[u8],
    leds_per_update: usize,
) -> Result<(), DirectError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E>,
{
    let reports =
        rev_e_direct_reports(colors, led_values, leds_per_update).map_err(DirectError::Report)?;
    write_reports(io, &reports)
}

fn rgb_direct_reports(
    colors: &[Rgb8],
    leds_per_update: usize,
    max_per_update: usize,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ColorCountError> {
    check_batch(leds_per_update, max_per_update)?;
    validate_color_count(colors.len(), leds_per_update, usize::from(u8::MAX))?;
    let mut reports = Vec::new();
    let mut start = 0usize;
    while start < colors.len() {
        let end = (start + leds_per_update).min(colors.len());
        let Ok(start_index) = u8::try_from(start) else {
            return Err(ColorCountError::TooMany {
                len: colors.len(),
                max: max_per_update,
            });
        };
        reports.push(rgb_packet(start_index, &colors[start..end]));
        start = end;
    }
    Ok(reports)
}

fn indexed_direct_reports(
    colors: &[Rgb8],
    led_values: &[u8],
    leds_per_update: usize,
    max_per_update: usize,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ColorCountError> {
    check_batch(leds_per_update, max_per_update)?;
    validate_color_count(colors.len(), leds_per_update, usize::from(u8::MAX))?;
    if led_values.len() != colors.len() {
        return Err(ColorCountError::MismatchedValues {
            colors: colors.len(),
            values: led_values.len(),
        });
    }
    let mut reports = Vec::new();
    let mut start = 0usize;
    while start < colors.len() {
        let end = (start + leds_per_update).min(colors.len());
        reports.push(indexed_packet(&colors[start..end], &led_values[start..end]));
        start = end;
    }
    Ok(reports)
}

fn check_batch(leds_per_update: usize, max_per_update: usize) -> Result<(), ColorCountError> {
    if leds_per_update == 0 || leds_per_update > max_per_update {
        return Err(ColorCountError::LedsPerUpdate {
            leds_per_update,
            max: max_per_update,
        });
    }
    Ok(())
}

fn rgb_packet(start: u8, colors: &[Rgb8]) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0u8; REPORT_LEN];
    bytes[1] = DIRECT_MODE_SET_LEDS;
    bytes[2] = start;
    bytes[3] = u8::try_from(colors.len()).unwrap_or(0);
    for (index, color) in colors.iter().copied().enumerate() {
        let base = 4 + index * 3;
        bytes[base] = color.r;
        bytes[base + 1] = color.g;
        bytes[base + 2] = color.b;
    }
    OutputReport::from_array(bytes)
}

fn indexed_packet(colors: &[Rgb8], values: &[u8]) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0u8; REPORT_LEN];
    bytes[1] = DIRECT_MODE_SET_LEDS;
    bytes[2] = u8::try_from(colors.len()).unwrap_or(0);
    for (index, (color, value)) in colors.iter().zip(values).enumerate() {
        let base = 3 + index * 4;
        bytes[base] = *value;
        bytes[base + 1] = color.r;
        bytes[base + 2] = color.g;
        bytes[base + 3] = color.b;
    }
    OutputReport::from_array(bytes)
}
