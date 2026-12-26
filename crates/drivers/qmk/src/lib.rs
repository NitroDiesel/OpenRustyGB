//! `QMK` Keychron, `VialRGB`, and `OpenRGB` `HID` lighting.
//!
//! Native code writes output reports with `hid_write` and reads replies with
//! `hid_read_timeout`. This crate does not open `HID` devices.

#![forbid(unsafe_code)]

mod detect;
mod hsv;
mod keychron;
mod openrgb;
mod vial;

use std::fmt;

use openrustygb_driver_api::{
    ExactWriteError, OutputReport, OutputWriter, TimedInputReader, write_exact,
};

pub use detect::{
    DETECTOR_COUNT, DETECTORS, Detector, KEYCHRON_INTERFACE, KEYCHRON_USAGE, KEYCHRON_USAGE_PAGE,
    KEYCHRON_VID, OPENRGB_INTERFACE, OPENRGB_USAGE, OPENRGB_USAGE_PAGE, RASPBERRY_PI_500_PLUS_PID,
    RASPBERRY_PI_VID, VIAL_USAGE, VIAL_USAGE_PAGE, YMDK_84_PID, YMDK_84_VID, match_detector,
    match_openrgb_settings, match_vial_settings,
};
pub use keychron::{
    KC_KEYCHRON_RGB, KEYCHRON_RGB_PER_KEY_SET_COLOR, LEDS_PER_PACKET as KEYCHRON_LEDS_PER_PACKET,
    READ_LEN as KEYCHRON_READ_LEN, READ_TIMEOUT_MS as KEYCHRON_READ_TIMEOUT_MS,
    REPORT_LEN as KEYCHRON_REPORT_LEN, apply_direct as apply_keychron_direct,
    direct_reports as keychron_direct_reports,
};
pub use openrgb::{
    DIRECT_MODE_SET_LEDS, GET_PROTOCOL_VERSION, PROTOCOL_VERSION_9, PROTOCOL_VERSION_B,
    PROTOCOL_VERSION_C, PROTOCOL_VERSION_D, PROTOCOL_VERSION_E,
    READ_TIMEOUT_MS as OPENRGB_READ_TIMEOUT_MS, REPORT_LEN as OPENRGB_REPORT_LEN,
    REV9_MAX_LEDS_PER_UPDATE, REVB_MAX_LEDS_PER_UPDATE, REVD_MAX_LEDS_PER_UPDATE,
    REVE_MAX_LEDS_PER_UPDATE, VERSION_READ_ATTEMPTS, VersionError,
    apply_rev_b_direct as apply_openrgb_rev_b_direct,
    apply_rev_d_direct as apply_openrgb_rev_d_direct,
    apply_rev_e_direct as apply_openrgb_rev_e_direct,
    apply_rev9_direct as apply_openrgb_rev9_direct, kind_for_protocol_version,
    protocol_version_request, read_protocol_version,
    rev_b_direct_reports as openrgb_rev_b_direct_reports,
    rev_d_direct_reports as openrgb_rev_d_direct_reports,
    rev_e_direct_reports as openrgb_rev_e_direct_reports,
    rev9_direct_reports as openrgb_rev9_direct_reports,
};
pub use vial::{
    CMD_LIGHTING_SET_VALUE, LEDS_PER_PACKET as VIAL_LEDS_PER_PACKET, READ_LEN as VIAL_READ_LEN,
    READ_TIMEOUT_MS as VIAL_READ_TIMEOUT_MS, REPORT_LEN as VIAL_REPORT_LEN, VIALRGB_DIRECT_FASTSET,
    apply_direct as apply_vial_direct, direct_reports as vial_direct_reports,
};

/// Lighting family selected by a static detector or an `OpenRGB` protocol byte.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Keychron `VIA` extension.
    Keychron,
    /// `VialRGB`.
    Vial,
    /// `OpenRGB` protocol `0x09`.
    OpenRgbRev9,
    /// `OpenRGB` protocol `0x0B` and `0x0C`.
    OpenRgbRevB,
    /// `OpenRGB` protocol `0x0D`.
    OpenRgbRevD,
    /// `OpenRGB` protocol `0x0E`.
    OpenRgbRevE,
}

/// Rejected direct color buffer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorCountError {
    /// No colors to send.
    Empty,
    /// Chunk starts would not fit in the protocol index.
    TooMany {
        /// Supplied color count.
        len: usize,
        /// Largest count that still fits.
        max: usize,
    },
    /// Rev D/E hardware indices do not match the color count.
    MismatchedValues {
        /// Color count.
        colors: usize,
        /// Hardware-index count.
        values: usize,
    },
    /// `OpenRGB` `leds_per_update` is outside the revision cap.
    LedsPerUpdate {
        /// Requested batch size.
        leds_per_update: usize,
        /// Native `max_led_count` for the revision.
        max: usize,
    },
}

impl fmt::Display for ColorCountError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("QMK direct update needs at least one color"),
            Self::TooMany { len, max } => {
                write!(formatter, "QMK color count {len} exceeds {max}")
            }
            Self::MismatchedValues { colors, values } => {
                write!(
                    formatter,
                    "QMK direct colors {colors} do not match {values} LED indices"
                )
            }
            Self::LedsPerUpdate {
                leds_per_update,
                max,
            } => write!(
                formatter,
                "QMK LEDs per update {leds_per_update} is outside 1..={max}"
            ),
        }
    }
}

impl std::error::Error for ColorCountError {}

/// Direct apply failed before or during `hid_write`.
#[derive(Debug, Eq, PartialEq)]
pub enum DirectError<E> {
    /// Color count was rejected. Nothing was written.
    Report(ColorCountError),
    /// An output report was not accepted.
    Write(ExactWriteError<E>),
    /// The timed acknowledgement read failed.
    Read(E),
}

impl<E: fmt::Display> fmt::Display for DirectError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(formatter, "{error}"),
            Self::Write(error) => write!(formatter, "QMK output report failed: {error}"),
            Self::Read(error) => write!(formatter, "QMK timed read failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for DirectError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Report(error) => Some(error),
            Self::Write(error) => Some(error),
            Self::Read(error) => Some(error),
        }
    }
}

pub(crate) fn max_colors(chunk: usize, start_max: usize) -> usize {
    let Some(groups) = start_max.checked_div(chunk) else {
        return 0;
    };
    groups.saturating_mul(chunk).saturating_add(chunk)
}

pub(crate) fn validate_color_count(
    len: usize,
    chunk: usize,
    start_max: usize,
) -> Result<(), ColorCountError> {
    if len == 0 {
        return Err(ColorCountError::Empty);
    }
    let max = max_colors(chunk, start_max);
    if chunk == 0 || len > max {
        return Err(ColorCountError::TooMany { len, max });
    }
    Ok(())
}

pub(crate) fn write_reports<T, E, const N: usize>(
    io: &mut T,
    reports: &[OutputReport<N>],
) -> Result<(), DirectError<E>>
where
    T: OutputWriter<N, Error = E>,
{
    for report in reports {
        write_exact(io, report).map_err(DirectError::Write)?;
    }
    Ok(())
}

pub(crate) fn write_then_read<T, E, const WRITE: usize, const READ: usize>(
    io: &mut T,
    reports: &[OutputReport<WRITE>],
    timeout_ms: i32,
) -> Result<(), DirectError<E>>
where
    T: OutputWriter<WRITE, Error = E> + TimedInputReader<READ, Error = E>,
{
    for report in reports {
        write_exact(io, report).map_err(DirectError::Write)?;
        let mut response = [0u8; READ];
        io.read_input_timeout(&mut response, timeout_ms)
            .map_err(DirectError::Read)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
