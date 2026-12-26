//! Direct-mode feature reports for the 112, 162, 185, and 761 layouts.
//!
//! Length dispatch follows `DetectMSIMotherboardControllers`: a 200-byte
//! `hid_get_feature_report` of report id `0x52`, then `sizeof(FeaturePacket_*)`
//! windows of 185, 162, and 112 (each inclusive of `+ 1`). Any other length is
//! the 761 candidate. This module does not send the native 761 confirmation
//! write. Direct updates are `hid_send_feature_report` only. `save_data` stays
//! `0`; `DeviceSaveMode` is not implemented.

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{FeatureReader, FeatureWriter, OutputReport, send_feature};

pub const PROBE_REPORT_ID: u8 = 0x52;
pub const PROBE_LEN: usize = 200;

pub const REPORT_ID_ZONE: u8 = 0x52;
pub const REPORT_ID_PER_LED_185: u8 = 0x53;
pub const REPORT_ID_SETUP_761: u8 = 0x50;
pub const REPORT_ID_PER_LED_761: u8 = 0x51;

/// `sizeof(FeaturePacket_112)`.
pub const REPORT_LEN_112: usize = 112;
/// `sizeof(FeaturePacket_162)`.
pub const REPORT_LEN_162: usize = 162;
/// `sizeof(FeaturePacket_185)`, also the per-LED enable report.
pub const REPORT_LEN_185: usize = 185;
/// `sizeof(FeaturePacket_PerLED_185)`: 5-byte header plus 240 RGB colors.
pub const REPORT_LEN_PER_LED_185: usize = 5 + 240 * 3;
/// `sizeof(FeaturePacket_PerLED_761)`: 7-byte header plus 720 color bytes.
///
/// The layout is named 761 because detection sends a 761-byte report. Direct
/// updates use this shorter struct size.
pub const REPORT_LEN_761: usize = 7 + 720;
pub const DETECT_SEND_LEN_761: usize = 761;
pub const SETUP_LEN_761: usize = 290;

pub const COLOR_COUNT_112: usize = 10;
pub const ONBOARD_LEDS_112: usize = 7;

pub const SYNC_JRAINBOW_LEDS: usize = 40;
pub const SYNC_CORSAIR_LEDS: usize = 120;
pub const JRAINBOW1_MAX: usize = 200;
pub const JRAINBOW2_MAX: usize = 240;
pub const JCORSAIR_MAX: usize = 240;
pub const ZONE_BASED_RESIZE_MAX: usize = 30;
pub const PER_LED_COLOR_SLOTS: usize = 240;
pub const J761_MAX_LEDS: usize = 240;

const BRIGHTNESS_100: u8 = 10;
const SPEED_FULL: u8 = BRIGHTNESS_100 << 2;
const SPEED_LED6: u8 = BRIGHTNESS_100 << 2 << 2;
const COLOR_FLAG: u8 = 0x80;
const MODE_STATIC: u8 = 1;
const MODE_DIRECT: u8 = 0x25;
const PER_LED_FULL_SYNC: u8 = 0xbf;
const PER_LED_BASIC_SYNC: u8 = 0xb1;
const MIXED_MODE_PID: u16 = 0x7d03;

const OFF_112: [usize; 11] = [1, 11, 21, 31, 41, 51, 61, 71, 81, 91, 101];
const OFF_162: [usize; 16] = [
    1, 11, 21, 31, 41, 51, 61, 71, 81, 91, 101, 111, 121, 131, 141, 151,
];
const OFF_185: [usize; 18] = [
    1, 11, 21, 31, 42, 53, 64, 74, 84, 94, 104, 114, 124, 134, 144, 154, 164, 174,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layout {
    Len185,
    Len162,
    Len112,
    /// Probe length was outside the 185/162/112 windows.
    Len761,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Zone {
    JRgb1,
    JRgb2,
    JPipe1,
    JPipe2,
    JRainbow1,
    JRainbow2,
    JRainbow3,
    JCorsair,
    Onboard,
    Jaf,
    Jargb1,
    Jargb2,
    Jargb3,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectMode {
    Disabled,
    ZoneBased,
    PerLed,
}

/// First-run sizes of manually resizable 185-byte zones. Native starts these at 0.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResizableLeds {
    pub jrainbow1: usize,
    pub jrainbow2: usize,
    pub jrainbow3: usize,
    pub corsair: usize,
}

impl Default for ResizableLeds {
    fn default() -> Self {
        Self::ZERO
    }
}

impl ResizableLeds {
    pub const ZERO: Self = Self {
        jrainbow1: 0,
        jrainbow2: 0,
        jrainbow3: 0,
        corsair: 0,
    };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Board162 {
    pub product_id: u16,
    pub onboard_leds: u8,
    pub zones: &'static [Zone],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Board185 {
    pub product_id: u16,
    pub onboard_leds: u8,
    pub pipe1_leds: u8,
    pub pipe2_leds: u8,
    pub jrgb_headers: u8,
    pub zones: &'static [Zone],
    pub direct: DirectMode,
}

impl Board185 {
    #[must_use]
    pub const fn mixed_mode(self) -> bool {
        self.product_id >= MIXED_MODE_PID
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PerLed185Reports {
    pub enable: OutputReport<REPORT_LEN_185>,
    pub jrainbow1: Option<OutputReport<REPORT_LEN_PER_LED_185>>,
    pub jrainbow2: Option<OutputReport<REPORT_LEN_PER_LED_185>>,
    pub jcorsair: Option<OutputReport<REPORT_LEN_PER_LED_185>>,
    pub onboard: OutputReport<REPORT_LEN_PER_LED_185>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Direct185 {
    Zone(OutputReport<REPORT_LEN_185>),
    PerLed(Box<PerLed185Reports>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Direct761 {
    pub jaf: OutputReport<REPORT_LEN_761>,
    pub jargb1: OutputReport<REPORT_LEN_761>,
    pub jargb2: OutputReport<REPORT_LEN_761>,
    pub jargb3: OutputReport<REPORT_LEN_761>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    ColorCount {
        expected: usize,
        actual: usize,
    },
    ZoneLength {
        zone: &'static str,
        length: usize,
        max: usize,
    },
    DirectDisabled {
        product_id: u16,
    },
}

impl fmt::Display for ReportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => {
                write!(formatter, "expected {expected} colors, got {actual}")
            }
            Self::ZoneLength { zone, length, max } => {
                write!(formatter, "{zone} length {length} exceeds {max}")
            }
            Self::DirectDisabled { product_id } => {
                write!(formatter, "product {product_id:#06x} has no direct mode")
            }
        }
    }
}

impl std::error::Error for ReportError {}

#[derive(Debug)]
pub enum ApplyError<E> {
    Report(ReportError),
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(formatter, "{error}"),
            Self::Transport(error) => write!(formatter, "MSI feature report failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Report(error) => Some(error),
            Self::Transport(error) => Some(error),
        }
    }
}

const Z162_0: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRgb2,
    Zone::JRainbow1,
    Zone::JCorsair,
    Zone::Onboard,
];
const Z162_1: &[Zone] = &[Zone::JRgb1, Zone::JRgb2, Zone::JRainbow1, Zone::Onboard];
const Z162_2: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRgb2,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::Onboard,
];
const Z162_3: &[Zone] = &[Zone::JRainbow1, Zone::Onboard];
const Z162: [&[Zone]; 4] = [Z162_0, Z162_1, Z162_2, Z162_3];

const BOARDS_162: &[(u16, u8, u8)] = &[
    (0x1720, 10, 0),
    (0x7b12, 10, 0),
    (0x7b17, 10, 0),
    (0x7b18, 6, 1),
    (0x7b50, 6, 2),
    (0x7b85, 7, 0),
    (0x7b92, 10, 0),
    (0xb926, 3, 3),
];

const Z0: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRgb2,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::Onboard,
];
const Z1: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JCorsair,
];
const Z2: &[Zone] = &[Zone::JRgb1, Zone::JRainbow1, Zone::JRainbow2, Zone::Onboard];
const Z3: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JCorsair,
    Zone::JPipe1,
    Zone::Onboard,
];
const Z4: &[Zone] = &[Zone::JRgb1, Zone::JRainbow1, Zone::JRainbow2, Zone::JPipe1];
const Z5: &[Zone] = &[Zone::JRgb1, Zone::JRainbow1];
const Z6: &[Zone] = &[Zone::JRainbow1];
const Z7: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRgb2,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JPipe1,
    Zone::Onboard,
];
const Z8: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JCorsair,
    Zone::JPipe1,
    Zone::JPipe2,
];
const Z9: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JCorsair,
    Zone::JPipe1,
];
const Z10: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JRainbow3,
];
const Z11: &[Zone] = &[Zone::JRgb1, Zone::JRainbow1, Zone::JRainbow2];
const Z12: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JRainbow3,
    Zone::JPipe1,
    Zone::Onboard,
];
const Z13: &[Zone] = &[Zone::JRgb1, Zone::JRgb2, Zone::JRainbow1, Zone::JRainbow2];
const Z14: &[Zone] = &[Zone::JRainbow1, Zone::JRainbow2];
const Z15: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JRainbow3,
    Zone::JPipe1,
    Zone::JPipe2,
    Zone::Onboard,
];
const Z16: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JRainbow3,
    Zone::JPipe1,
    Zone::JPipe2,
];
const Z17: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRgb2,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JPipe1,
];
const Z18: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JRainbow3,
    Zone::JPipe1,
];
const Z19: &[Zone] = &[Zone::JRainbow1, Zone::JRainbow2, Zone::JRainbow3];
const Z20: &[Zone] = &[Zone::JRgb1];
const Z21: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRgb2,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JCorsair,
    Zone::JPipe1,
    Zone::JPipe2,
    Zone::Onboard,
];
const ALL_ZONES: &[Zone] = &[
    Zone::JRgb1,
    Zone::JRgb2,
    Zone::JRainbow1,
    Zone::JRainbow2,
    Zone::JCorsair,
    Zone::JPipe1,
    Zone::JPipe2,
    Zone::Onboard,
];
const ZONE_SETS: [&[Zone]; 22] = [
    Z0, Z1, Z2, Z3, Z4, Z5, Z6, Z7, Z8, Z9, Z10, Z11, Z12, Z13, Z14, Z15, Z16, Z17, Z18, Z19, Z20,
    Z21,
];

/// `(pid, onboard, pipe1, pipe2, jrgb headers, zone-set index, direct mode)`.
const BOARDS_185: &[(u16, u8, u8, u8, u8, u8, DirectMode)] = &[
    (0x7b93, 6, 1, 0, 1, 3, DirectMode::ZoneBased),
    (0x7c34, 0, 1, 1, 1, 8, DirectMode::ZoneBased),
    (0x7c35, 0, 1, 0, 1, 9, DirectMode::ZoneBased),
    (0x7c36, 6, 1, 0, 1, 3, DirectMode::ZoneBased),
    (0x7c37, 6, 0, 0, 2, 0, DirectMode::ZoneBased),
    (0x7c56, 6, 0, 0, 1, 2, DirectMode::PerLed),
    (0x7c59, 0, 8, 0, 1, 9, DirectMode::Disabled),
    (0x7c60, 6, 0, 0, 1, 1, DirectMode::PerLed),
    (0x7c67, 6, 0, 0, 1, 5, DirectMode::PerLed),
    (0x7c71, 6, 6, 0, 1, 3, DirectMode::PerLed),
    (0x7c73, 6, 4, 0, 1, 3, DirectMode::PerLed),
    (0x7c75, 6, 0, 0, 1, 2, DirectMode::PerLed),
    (0x7c76, 6, 0, 0, 2, 0, DirectMode::Disabled),
    (0x7c77, 0, 0, 0, 0, 14, DirectMode::PerLed),
    (0x7c79, 6, 0, 0, 2, 0, DirectMode::PerLed),
    (0x7c80, 6, 0, 0, 2, 0, DirectMode::PerLed),
    (0x7c02, 6, 0, 0, 2, 0, DirectMode::PerLed),
    (0x7c81, 6, 0, 0, 2, 0, DirectMode::PerLed),
    (0x7c82, 6, 0, 0, 1, 5, DirectMode::PerLed),
    (0x7c83, 6, 0, 0, 1, 5, DirectMode::Disabled),
    (0x7c84, 6, 0, 0, 2, 0, DirectMode::ZoneBased),
    (0x7c86, 6, 0, 0, 1, 5, DirectMode::Disabled),
    (0x7c87, 6, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7c90, 6, 4, 0, 1, 3, DirectMode::PerLed),
    (0x7c91, 6, 0, 0, 2, 0, DirectMode::PerLed),
    (0x7c92, 6, 0, 0, 0, 6, DirectMode::PerLed),
    (0x7c94, 6, 0, 0, 1, 11, DirectMode::PerLed),
    (0x7c95, 6, 0, 0, 2, 0, DirectMode::PerLed),
    (0x7c98, 6, 0, 0, 1, 5, DirectMode::PerLed),
    (0x7d03, 0, 15, 18, 1, 8, DirectMode::PerLed),
    (0x7d06, 4, 4, 0, 1, 3, DirectMode::PerLed),
    (0x7d07, 4, 5, 0, 2, 7, DirectMode::PerLed),
    (0x7d08, 6, 0, 0, 2, 0, DirectMode::PerLed),
    (0x7d09, 6, 0, 0, 2, 11, DirectMode::PerLed),
    (0x7d13, 6, 0, 0, 1, 1, DirectMode::PerLed),
    (0x7d14, 6, 0, 0, 1, 5, DirectMode::PerLed),
    (0x7d15, 6, 0, 0, 2, 0, DirectMode::PerLed),
    (0x7d17, 6, 0, 0, 2, 11, DirectMode::PerLed),
    (0x7d18, 6, 0, 0, 2, 5, DirectMode::PerLed),
    (0x7d19, 6, 0, 0, 2, 5, DirectMode::PerLed),
    (0x7d20, 6, 0, 0, 2, 5, DirectMode::PerLed),
    (0x7d25, 6, 0, 0, 2, 11, DirectMode::PerLed),
    (0x7d27, 6, 0, 0, 2, 1, DirectMode::PerLed),
    (0x7d28, 6, 0, 0, 1, 1, DirectMode::PerLed),
    (0x7d29, 6, 0, 0, 0, 6, DirectMode::PerLed),
    (0x7d30, 6, 6, 0, 2, 3, DirectMode::PerLed),
    (0x7d31, 4, 8, 0, 2, 12, DirectMode::PerLed),
    (0x7d32, 1, 0, 0, 1, 10, DirectMode::PerLed),
    (0x7d33, 6, 0, 0, 2, 5, DirectMode::PerLed),
    (0x7d36, 6, 0, 0, 2, 5, DirectMode::PerLed),
    (0x7d37, 6, 0, 0, 2, 11, DirectMode::PerLed),
    (0x7d38, 0, 0, 0, 1, 1, DirectMode::PerLed),
    (0x7d40, 0, 0, 0, 1, 5, DirectMode::PerLed),
    (0x7d41, 6, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7d42, 6, 0, 0, 2, 11, DirectMode::PerLed),
    (0x7d43, 0, 0, 0, 2, 11, DirectMode::PerLed),
    (0x7d46, 0, 1, 1, 0, 11, DirectMode::PerLed),
    (0x7d50, 6, 12, 0, 1, 3, DirectMode::PerLed),
    (0x7d51, 6, 0, 0, 2, 1, DirectMode::PerLed),
    (0x7d52, 6, 14, 0, 1, 3, DirectMode::PerLed),
    (0x7d53, 6, 0, 0, 2, 0, DirectMode::PerLed),
    (0x7d54, 6, 0, 0, 2, 0, DirectMode::PerLed),
    (0x7d59, 0, 0, 0, 2, 11, DirectMode::PerLed),
    (0x7d67, 0, 0, 0, 1, 11, DirectMode::PerLed),
    (0x7d69, 9, 2, 4, 1, 15, DirectMode::PerLed),
    (0x7d70, 0, 6, 0, 1, 4, DirectMode::PerLed),
    (0x7d73, 1, 0, 0, 0, 6, DirectMode::PerLed),
    (0x7d74, 0, 6, 0, 1, 18, DirectMode::PerLed),
    (0x7d75, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7d76, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7d77, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7d78, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7d86, 0, 18, 4, 1, 16, DirectMode::PerLed),
    (0x7d88, 0, 0, 0, 1, 20, DirectMode::PerLed),
    (0x7d89, 0, 6, 0, 1, 18, DirectMode::PerLed),
    (0x7d90, 0, 0, 0, 1, 11, DirectMode::PerLed),
    (0x7d91, 1, 0, 0, 1, 10, DirectMode::PerLed),
    (0x7d93, 6, 0, 0, 1, 2, DirectMode::PerLed),
    (0x7d96, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7d97, 6, 0, 0, 2, 11, DirectMode::PerLed),
    (0x7d98, 0, 0, 0, 1, 11, DirectMode::PerLed),
    (0x7d99, 6, 0, 0, 1, 11, DirectMode::PerLed),
    (0x7e01, 0, 0, 0, 1, 11, DirectMode::PerLed),
    (0x7e03, 6, 0, 0, 0, 6, DirectMode::PerLed),
    (0x7e06, 0, 0, 0, 2, 11, DirectMode::PerLed),
    (0x7e07, 0, 0, 0, 2, 10, DirectMode::PerLed),
    (0x7e09, 0, 0, 0, 0, 19, DirectMode::PerLed),
    (0x7e10, 0, 6, 0, 2, 17, DirectMode::PerLed),
    (0x7e12, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x0076, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7e16, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7e24, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7e26, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7e27, 0, 0, 0, 2, 13, DirectMode::PerLed),
    (0x7e28, 6, 0, 0, 2, 21, DirectMode::ZoneBased),
];

#[must_use]
pub const fn classify_feature_length(packet_length: usize) -> Layout {
    if packet_length >= REPORT_LEN_185 && packet_length <= REPORT_LEN_185 + 1 {
        Layout::Len185
    } else if packet_length >= REPORT_LEN_162 && packet_length <= REPORT_LEN_162 + 1 {
        Layout::Len162
    } else if packet_length >= REPORT_LEN_112 && packet_length <= REPORT_LEN_112 + 1 {
        Layout::Len112
    } else {
        Layout::Len761
    }
}

/// Reads report id `0x52` and classifies the returned length.
///
/// # Errors
///
/// Returns the reader error when the feature report cannot be read.
pub fn probe_layout<R: FeatureReader<PROBE_LEN>>(reader: &mut R) -> Result<Layout, R::Error> {
    let mut report = [0; PROBE_LEN];
    report[0] = PROBE_REPORT_ID;
    let length = reader.get_feature_report(&mut report)?;
    Ok(classify_feature_length(length))
}

#[must_use]
pub fn board_162(product_id: u16) -> Board162 {
    let (onboard_leds, set) = BOARDS_162
        .iter()
        .find(|row| row.0 == product_id)
        .map_or((10, 0), |row| (row.1, row.2));
    Board162 {
        product_id,
        onboard_leds,
        zones: Z162[usize::from(set)],
    }
}

#[must_use]
pub const fn direct_color_count_162(board: Board162) -> usize {
    let mut total = 0;
    let mut index = 0;
    while index < board.zones.len() {
        total += if matches!(board.zones[index], Zone::Onboard) {
            board.onboard_leds as usize
        } else {
            1
        };
        index += 1;
    }
    total
}

#[must_use]
pub fn board_185(product_id: u16) -> Board185 {
    let unknown = Board185 {
        product_id,
        onboard_leds: 6,
        pipe1_leds: 1,
        pipe2_leds: 1,
        jrgb_headers: 2,
        zones: ALL_ZONES,
        direct: DirectMode::Disabled,
    };
    BOARDS_185
        .iter()
        .find(|row| row.0 == product_id)
        .map_or(unknown, |row| Board185 {
            product_id: row.0,
            onboard_leds: row.1,
            pipe1_leds: row.2,
            pipe2_leds: row.3,
            jrgb_headers: row.4,
            zones: ZONE_SETS[usize::from(row.5)],
            direct: row.6,
        })
}

/// # Errors
///
/// Returns [`ReportError::ZoneLength`] when a present resizable zone exceeds the
/// native maximum for that direct mode.
pub fn direct_color_count_185(board: Board185, size: ResizableLeds) -> Result<usize, ReportError> {
    validate_185(board, size)?;
    let per_led = board.direct == DirectMode::PerLed;
    Ok(board
        .zones
        .iter()
        .map(|zone| slots(*zone, board, size, per_led))
        .sum())
}

/// # Errors
///
/// Returns [`ReportError::ColorCount`] before any bytes are meaningful to a writer
/// when `colors` is not the fixed 10-LED 112-byte zone list.
pub fn direct_report_112(colors: &[Rgb8]) -> Result<OutputReport<REPORT_LEN_112>, ReportError> {
    expect_count(COLOR_COUNT_112, colors.len())?;
    let mut packet = template_112();
    paint_primary(&mut packet, 1, colors[0]);
    paint_primary(&mut packet, 11, colors[1]);
    paint_primary(&mut packet, 21, colors[2]);
    for (index, color) in colors[3..9].iter().enumerate() {
        paint_primary(&mut packet, 51 + index * 10, *color);
    }
    Ok(OutputReport::from_array(packet))
}

/// # Errors
///
/// Returns [`ReportError::ColorCount`] when `colors` does not match the board's
/// zone plan. Unknown PIDs use 10 onboard LEDs and zone set 0.
pub fn direct_report_162(
    product_id: u16,
    colors: &[Rgb8],
) -> Result<OutputReport<REPORT_LEN_162>, ReportError> {
    let board = board_162(product_id);
    let expected = direct_color_count_162(board);
    expect_count(expected, colors.len())?;
    Ok(OutputReport::from_array(build_162(board, colors)))
}

/// # Errors
///
/// Returns [`ReportError::DirectDisabled`] for boards whose native direct mode is
/// disabled, [`ReportError::ZoneLength`] for an oversized resizable zone, or
/// [`ReportError::ColorCount`] when the flat color list does not match the zone plan.
pub fn direct_report_185(
    product_id: u16,
    size: ResizableLeds,
    colors: &[Rgb8],
) -> Result<Direct185, ReportError> {
    let board = board_185(product_id);
    if board.direct == DirectMode::Disabled {
        return Err(ReportError::DirectDisabled { product_id });
    }
    let expected = direct_color_count_185(board, size)?;
    expect_count(expected, colors.len())?;
    match board.direct {
        DirectMode::ZoneBased => Ok(Direct185::Zone(OutputReport::from_array(build_185_zone(
            board, size, colors,
        )))),
        DirectMode::PerLed => Ok(Direct185::PerLed(Box::new(build_185_per_led(
            board, size, colors,
        )))),
        DirectMode::Disabled => Err(ReportError::DirectDisabled { product_id }),
    }
}

/// # Errors
///
/// Returns [`ReportError::ZoneLength`] when a zone exceeds 240 LEDs, or
/// [`ReportError::ColorCount`] when `colors` is not the sum of `lengths`.
/// Lengths are JAF, JARGB1, JARGB2, JARGB3. Native drops LED indexes whose
/// `index * 3 + 2` is greater than 240; those colors are still required.
pub fn direct_reports_761(lengths: [usize; 4], colors: &[Rgb8]) -> Result<Direct761, ReportError> {
    for (name, length) in [
        ("JAF", lengths[0]),
        ("JARGB1", lengths[1]),
        ("JARGB2", lengths[2]),
        ("JARGB3", lengths[3]),
    ] {
        if length > J761_MAX_LEDS {
            return Err(ReportError::ZoneLength {
                zone: name,
                length,
                max: J761_MAX_LEDS,
            });
        }
    }
    let expected = lengths.iter().sum();
    expect_count(expected, colors.len())?;
    let mut cursor = 0;
    let mut paint_zone = |hdr0: u8, hdr1: u8, count: usize| {
        let mut packet = blank_761(hdr0, hdr1);
        for index in 0..count {
            paint_761(&mut packet, index, colors[cursor]);
            cursor += 1;
        }
        OutputReport::from_array(packet)
    };
    Ok(Direct761 {
        jaf: paint_zone(0x08, 0x00, lengths[0]),
        jargb1: paint_zone(0x04, 0x00, lengths[1]),
        jargb2: paint_zone(0x04, 0x01, lengths[2]),
        jargb3: paint_zone(0x04, 0x02, lengths[3]),
    })
}

/// # Errors
///
/// Returns [`ApplyError::Report`] before any feature write when the color count is wrong.
pub fn apply_direct_112<W: FeatureWriter<REPORT_LEN_112>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    let report = direct_report_112(colors).map_err(ApplyError::Report)?;
    send_feature(writer, &report).map_err(ApplyError::Transport)
}

/// # Errors
///
/// Returns [`ApplyError::Report`] before any feature write when the color count is wrong.
pub fn apply_direct_162<W: FeatureWriter<REPORT_LEN_162>>(
    writer: &mut W,
    product_id: u16,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    let report = direct_report_162(product_id, colors).map_err(ApplyError::Report)?;
    send_feature(writer, &report).map_err(ApplyError::Transport)
}

/// Sends zone-based direct, or the per-LED enable report plus color reports.
///
/// `per_led` is not touched for zone-based boards. Native sleeps 13 ms between
/// non-synced per-LED reports; this function does not sleep.
///
/// # Errors
///
/// Returns [`ApplyError::Report`] before any feature write when direct mode is
/// disabled or the color count or zone length is rejected.
pub fn apply_direct_185<Z, P>(
    zone_or_enable: &mut Z,
    per_led: &mut P,
    product_id: u16,
    size: ResizableLeds,
    colors: &[Rgb8],
) -> Result<(), ApplyError<Z::Error>>
where
    Z: FeatureWriter<REPORT_LEN_185>,
    P: FeatureWriter<REPORT_LEN_PER_LED_185, Error = Z::Error>,
{
    match direct_report_185(product_id, size, colors).map_err(ApplyError::Report)? {
        Direct185::Zone(report) => {
            send_feature(zone_or_enable, &report).map_err(ApplyError::Transport)
        }
        Direct185::PerLed(reports) => send_per_led_185(zone_or_enable, per_led, *reports),
    }
}

/// # Errors
///
/// Returns [`ApplyError::Report`] before any feature write when a zone length or
/// the flat color count is rejected.
pub fn apply_direct_761<W: FeatureWriter<REPORT_LEN_761>>(
    writer: &mut W,
    lengths: [usize; 4],
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    let reports = direct_reports_761(lengths, colors).map_err(ApplyError::Report)?;
    for report in [reports.jaf, reports.jargb1, reports.jargb2, reports.jargb3] {
        send_feature(writer, &report).map_err(ApplyError::Transport)?;
    }
    Ok(())
}

fn send_per_led_185<Z, P>(
    enable_writer: &mut Z,
    per_led: &mut P,
    reports: PerLed185Reports,
) -> Result<(), ApplyError<Z::Error>>
where
    Z: FeatureWriter<REPORT_LEN_185>,
    P: FeatureWriter<REPORT_LEN_PER_LED_185, Error = Z::Error>,
{
    send_feature(enable_writer, &reports.enable).map_err(ApplyError::Transport)?;
    for report in [reports.jrainbow1, reports.jrainbow2, reports.jcorsair]
        .into_iter()
        .flatten()
    {
        send_feature(per_led, &report).map_err(ApplyError::Transport)?;
    }
    send_feature(per_led, &reports.onboard).map_err(ApplyError::Transport)
}

fn expect_count(expected: usize, actual: usize) -> Result<(), ReportError> {
    if expected == actual {
        Ok(())
    } else {
        Err(ReportError::ColorCount { expected, actual })
    }
}

fn paint(packet: &mut [u8], offset: usize, color: Rgb8) {
    paint_primary(packet, offset, color);
    packet[offset + 5] = color.r;
    packet[offset + 6] = color.g;
    packet[offset + 7] = color.b;
}

/// Direct `SetLedColor` writes only the first color. The second color stays 0.
fn paint_primary(packet: &mut [u8], offset: usize, color: Rgb8) {
    packet[offset + 1] = color.r;
    packet[offset + 2] = color.g;
    packet[offset + 3] = color.b;
}

fn set_speed_flags(packet: &mut [u8], offset: usize, speed: u8, flags: u8) {
    packet[offset + 4] = speed;
    packet[offset + 8] = flags;
}

fn template_112() -> [u8; REPORT_LEN_112] {
    let mut packet = [0; REPORT_LEN_112];
    packet[0] = REPORT_ID_ZONE;
    for offset in OFF_112 {
        packet[offset] = MODE_STATIC;
    }
    for offset in [1, 11, 41, 51, 61, 71, 81, 91] {
        set_speed_flags(&mut packet, offset, SPEED_FULL, COLOR_FLAG);
    }
    set_speed_flags(&mut packet, 101, SPEED_LED6, COLOR_FLAG);
    packet
}

fn build_162(board: Board162, colors: &[Rgb8]) -> [u8; REPORT_LEN_162] {
    let mut packet = [0; REPORT_LEN_162];
    packet[0] = REPORT_ID_ZONE;
    for offset in OFF_162 {
        packet[offset] = MODE_STATIC;
    }
    packet[49] = 0x81;
    let mut cursor = 0;
    for zone in board.zones {
        let count = if *zone == Zone::Onboard {
            usize::from(board.onboard_leds)
        } else {
            1
        };
        for index in 0..count {
            let id = zone_id(*zone, index);
            apply_162_static(&mut packet, id);
            apply_162_color(&mut packet, id, colors[cursor]);
            cursor += 1;
        }
    }
    packet
}

fn zone_id(zone: Zone, index: usize) -> u8 {
    match zone {
        Zone::JRgb1 => 1,
        Zone::JRgb2 => 2,
        Zone::JRainbow1 => 8,
        Zone::JRainbow2 => 9,
        Zone::JCorsair => 11,
        Zone::Onboard => 13 + u8::try_from(index).unwrap_or(u8::MAX),
        Zone::JPipe1 => 3,
        Zone::JPipe2 => 4,
        Zone::JRainbow3 => 10,
        Zone::Jaf => 24,
        Zone::Jargb1 => 25,
        Zone::Jargb2 => 26,
        Zone::Jargb3 => 27,
    }
}

fn offset_162(id: u8) -> Option<usize> {
    match id {
        1 => Some(1),
        2 => Some(151),
        8 => Some(11),
        9 | 23 => Some(141),
        11 => Some(21),
        13 => Some(41),
        14..=22 => Some(51 + usize::from(id - 14) * 10),
        _ => None,
    }
}

fn apply_162_static(packet: &mut [u8; REPORT_LEN_162], id: u8) {
    if id <= 13
        && let Some(offset) = offset_162(id)
    {
        write_static(packet, offset);
    }
    if id >= 13
        && let Some(offset) = offset_162(id.saturating_add(1))
    {
        write_static(packet, offset);
    }
}

fn write_static(packet: &mut [u8], offset: usize) {
    packet[offset] = MODE_STATIC;
    packet[offset + 4] = SPEED_FULL;
    packet[offset + 8] = (packet[offset + 8] | COLOR_FLAG) & !0x01;
    packet[offset + 9] = 0;
}

fn apply_162_color(packet: &mut [u8; REPORT_LEN_162], id: u8, color: Rgb8) {
    if id <= 13
        && let Some(offset) = offset_162(id)
    {
        paint(packet, offset, color);
    }
    if id >= 13
        && let Some(offset) = offset_162(id.saturating_add(1))
    {
        paint(packet, offset, color);
    }
}

fn validate_185(board: Board185, size: ResizableLeds) -> Result<(), ReportError> {
    let per_led = board.direct == DirectMode::PerLed;
    let checks = [
        ("JRAINBOW1", Zone::JRainbow1, size.jrainbow1, JRAINBOW1_MAX),
        ("JRAINBOW2", Zone::JRainbow2, size.jrainbow2, JRAINBOW2_MAX),
        ("JRAINBOW3", Zone::JRainbow3, size.jrainbow3, JRAINBOW2_MAX),
        ("JCORSAIR", Zone::JCorsair, size.corsair, JCORSAIR_MAX),
    ];
    for (name, zone, length, per_led_max) in checks {
        if !board.zones.contains(&zone) || length == 0 {
            continue;
        }
        let max = if per_led {
            per_led_max
        } else {
            ZONE_BASED_RESIZE_MAX
        };
        if length > max {
            return Err(ReportError::ZoneLength {
                zone: name,
                length,
                max,
            });
        }
    }
    Ok(())
}

fn slots(zone: Zone, board: Board185, size: ResizableLeds, per_led: bool) -> usize {
    let resized = |length: usize| {
        if per_led {
            length
        } else {
            usize::from(length != 0)
        }
    };
    match zone {
        Zone::JRainbow1 => resized(size.jrainbow1),
        Zone::JRainbow2 => resized(size.jrainbow2),
        Zone::JRainbow3 => resized(size.jrainbow3),
        Zone::JCorsair => resized(size.corsair),
        Zone::JPipe1 => usize::from(board.pipe1_leds),
        Zone::JPipe2 => usize::from(board.pipe2_leds),
        Zone::Onboard => usize::from(board.onboard_leds),
        Zone::JRgb1 | Zone::JRgb2 => 1,
        Zone::Jaf | Zone::Jargb1 | Zone::Jargb2 | Zone::Jargb3 => 0,
    }
}

fn blank_185() -> [u8; REPORT_LEN_185] {
    let mut packet = [0; REPORT_LEN_185];
    packet[0] = REPORT_ID_ZONE;
    for offset in OFF_185 {
        packet[offset] = MODE_STATIC;
    }
    packet[41] = 100;
    packet[52] = 100;
    packet[57] = 40;
    packet
}

fn template_zone_185() -> [u8; REPORT_LEN_185] {
    let mut packet = blank_185();
    for offset in [1, 11, 21, 31, 42, 74, 84, 94, 104, 114, 124, 154, 164, 174] {
        set_speed_flags(&mut packet, offset, SPEED_FULL, COLOR_FLAG);
    }
    set_speed_flags(&mut packet, 134, SPEED_LED6, COLOR_FLAG);
    set_speed_flags(&mut packet, 144, BRIGHTNESS_100, COLOR_FLAG);
    packet
}

fn template_enable_185(sync: bool, board: Board185) -> [u8; REPORT_LEN_185] {
    let mut packet = blank_185();
    set_speed_flags(&mut packet, 1, 0x08, COLOR_FLAG);
    set_speed_flags(&mut packet, 11, 0x2a, COLOR_FLAG);
    set_speed_flags(&mut packet, 21, 0x2a, COLOR_FLAG);
    set_speed_flags(&mut packet, 31, 0x29, COLOR_FLAG);
    packet[41] = 0x28;
    set_speed_flags(&mut packet, 42, 0x29, COLOR_FLAG);
    packet[52] = 0x28;
    packet[57] = 0x29;
    packet[58] = 0x00;
    packet[61] = 0x82;
    packet[63] = 0x78;
    set_speed_flags(&mut packet, 64, SPEED_FULL, COLOR_FLAG);
    packet[74] = MODE_DIRECT;
    packet[78] = 0xa9;
    packet[82] = PER_LED_FULL_SYNC;
    for offset in [84, 94, 104, 114, 124, 134, 144, 154, 164] {
        set_speed_flags(&mut packet, offset, SPEED_FULL, COLOR_FLAG);
    }
    set_speed_flags(&mut packet, 174, 0x2a, COLOR_FLAG);
    if sync {
        packet[31] = MODE_STATIC;
        packet[41] = u8::try_from(SYNC_JRAINBOW_LEDS).unwrap_or(40);
        packet[42] = MODE_STATIC;
        packet[52] = u8::try_from(SYNC_JRAINBOW_LEDS).unwrap_or(40);
        packet[53] = MODE_STATIC;
        packet[63] = u8::try_from(SYNC_CORSAIR_LEDS).unwrap_or(120);
        packet[82] = PER_LED_FULL_SYNC;
    } else {
        if board.zones.contains(&Zone::JRainbow1) {
            packet[31] = MODE_DIRECT;
            packet[41] = u8::try_from(JRAINBOW1_MAX).unwrap_or(200);
        }
        if board.zones.contains(&Zone::JRainbow2) {
            packet[42] = MODE_DIRECT;
            packet[52] = u8::try_from(JRAINBOW2_MAX).unwrap_or(240);
        }
        if !no_corsair(board) {
            packet[53] = MODE_DIRECT;
            packet[63] = u8::try_from(JCORSAIR_MAX).unwrap_or(240);
        }
        packet[82] = PER_LED_BASIC_SYNC;
    }
    packet
}

fn no_corsair(board: Board185) -> bool {
    !board.zones.contains(&Zone::JCorsair) && !board.zones.contains(&Zone::JRainbow3)
}

fn rainbow_cycles(board: Board185, size: ResizableLeds) -> (u8, u8, u8) {
    let narrow = |value: usize| u8::try_from(value & 0xff).unwrap_or(0);
    let jr1 = if board.zones.contains(&Zone::JRainbow1) {
        narrow(size.jrainbow1)
    } else {
        100
    };
    let jr2 = if board.zones.contains(&Zone::JRainbow2) {
        narrow(size.jrainbow2)
    } else {
        100
    };
    let jr3 = if board.zones.contains(&Zone::JRainbow3) {
        narrow(size.jrainbow3)
    } else {
        0
    };
    (jr1, jr2, jr3)
}

fn sync_direct(cycles: (u8, u8, u8)) -> bool {
    usize::from(cycles.0) <= SYNC_JRAINBOW_LEDS
        && usize::from(cycles.1) <= SYNC_JRAINBOW_LEDS
        && usize::from(cycles.2) <= SYNC_CORSAIR_LEDS
}

#[derive(Clone, Copy)]
enum Field185 {
    JRgb1,
    JPipe1,
    JPipe2,
    JRainbow1,
    JRainbow2,
    JCorsair,
    Outer,
    Onboard(u8),
    JRgb2,
}

fn field_offset(field: Field185) -> usize {
    match field {
        Field185::JRgb1 => 1,
        Field185::JPipe1 => 11,
        Field185::JPipe2 => 21,
        Field185::JRainbow1 => 31,
        Field185::JRainbow2 => 42,
        Field185::JCorsair => 53,
        Field185::Outer => 64,
        Field185::Onboard(0) => 74,
        Field185::Onboard(led) => 84 + usize::from(led - 1) * 10,
        Field185::JRgb2 => 174,
    }
}

fn zone_based_field(zone: Zone, index: usize, mixed: bool) -> Option<Field185> {
    if matches!(
        zone,
        Zone::JRainbow1 | Zone::JRainbow2 | Zone::JPipe1 | Zone::JPipe2
    ) && index != 0
    {
        return None;
    }
    match zone {
        Zone::JRgb1 => Some(Field185::JRgb1),
        Zone::JRgb2 => Some(if mixed {
            Field185::Onboard(6)
        } else {
            Field185::JRgb2
        }),
        Zone::JRainbow1 => Some(Field185::JRainbow1),
        Zone::JRainbow2 => Some(Field185::JRainbow2),
        Zone::JRainbow3 | Zone::JCorsair => Some(Field185::JCorsair),
        Zone::JPipe1 => Some(Field185::JPipe1),
        Zone::JPipe2 => Some(Field185::JPipe2),
        Zone::Onboard => {
            let led = index + 1;
            if led == 6 && mixed {
                Some(Field185::Outer)
            } else if (1..=9).contains(&led) {
                Some(Field185::Onboard(u8::try_from(led).unwrap_or(1)))
            } else {
                None
            }
        }
        Zone::Jaf | Zone::Jargb1 | Zone::Jargb2 | Zone::Jargb3 => None,
    }
}

fn build_185_zone(board: Board185, size: ResizableLeds, colors: &[Rgb8]) -> [u8; REPORT_LEN_185] {
    let mut packet = template_zone_185();
    let mut cursor = 0;
    let mixed = board.mixed_mode();
    for zone in board.zones {
        let count = slots(*zone, board, size, false);
        for index in 0..count {
            if let Some(field) = zone_based_field(*zone, index, mixed) {
                paint(&mut packet, field_offset(field), colors[cursor]);
            }
            cursor += 1;
        }
    }
    packet
}

#[derive(Clone, Copy)]
struct Bases {
    jrgb: usize,
    jr1: usize,
    jr2: usize,
    corsair: usize,
}

fn bases(board: Board185) -> Bases {
    let jrgb = usize::from(board.onboard_leds)
        + usize::from(board.pipe1_leds)
        + usize::from(board.pipe2_leds);
    let jr1 = jrgb + usize::from(board.jrgb_headers);
    let jr2 = jr1 + SYNC_JRAINBOW_LEDS;
    let corsair = jr2 + SYNC_JRAINBOW_LEDS;
    Bases {
        jrgb,
        jr1,
        jr2,
        corsair,
    }
}

fn per_led_packet(hdr1: u8, hdr2: u8) -> [u8; REPORT_LEN_PER_LED_185] {
    let mut packet = [0; REPORT_LEN_PER_LED_185];
    packet[0] = REPORT_ID_PER_LED_185;
    packet[1] = MODE_DIRECT;
    packet[2] = hdr1;
    packet[3] = hdr2;
    packet
}

fn put_rgb(packet: &mut [u8], index: usize, color: Rgb8) {
    if index >= PER_LED_COLOR_SLOTS {
        return;
    }
    let at = 5 + index * 3;
    packet[at] = color.r;
    packet[at + 1] = color.g;
    packet[at + 2] = color.b;
}

fn per_led_limit(zone: Zone, board: Board185, sync: bool) -> usize {
    if sync {
        return match zone {
            Zone::JRainbow1 | Zone::JRainbow2 => SYNC_JRAINBOW_LEDS,
            Zone::JRainbow3 | Zone::JCorsair => SYNC_CORSAIR_LEDS,
            Zone::JPipe1 => usize::from(board.pipe1_leds),
            Zone::JPipe2 => usize::from(board.pipe2_leds),
            Zone::Onboard => usize::from(board.onboard_leds),
            Zone::JRgb1 | Zone::JRgb2 => 1,
            Zone::Jaf | Zone::Jargb1 | Zone::Jargb2 | Zone::Jargb3 => 0,
        };
    }
    match zone {
        Zone::JRainbow1 => JRAINBOW1_MAX,
        Zone::JRainbow2 | Zone::JRainbow3 => JRAINBOW2_MAX,
        Zone::JCorsair => JCORSAIR_MAX,
        Zone::JPipe1 => usize::from(board.pipe1_leds),
        Zone::JPipe2 => usize::from(board.pipe2_leds),
        Zone::Onboard => usize::from(board.onboard_leds),
        Zone::JRgb1 | Zone::JRgb2 => 1,
        Zone::Jaf | Zone::Jargb1 | Zone::Jargb2 | Zone::Jargb3 => 0,
    }
}

fn build_185_per_led(board: Board185, size: ResizableLeds, colors: &[Rgb8]) -> PerLed185Reports {
    let sync = sync_direct(rainbow_cycles(board, size));
    let layout = bases(board);
    let mut onboard = per_led_packet(0x06, 0x00);
    let mut jrainbow1 = per_led_packet(0x04, 0x00);
    let mut jrainbow2 = per_led_packet(0x04, 0x01);
    let mut jcorsair = per_led_packet(0x05, 0x00);
    let mut cursor = 0;
    for zone in board.zones {
        let count = slots(*zone, board, size, true);
        for index in 0..count {
            write_per_led_color(
                board,
                &layout,
                sync,
                *zone,
                index,
                colors[cursor],
                &mut PerLedBufs {
                    onboard: &mut onboard,
                    jrainbow1: &mut jrainbow1,
                    jrainbow2: &mut jrainbow2,
                    jcorsair: &mut jcorsair,
                },
            );
            cursor += 1;
        }
    }
    let optional = |present: bool, bytes: [u8; REPORT_LEN_PER_LED_185]| {
        if sync || !present {
            None
        } else {
            Some(OutputReport::from_array(bytes))
        }
    };
    PerLed185Reports {
        enable: OutputReport::from_array(template_enable_185(sync, board)),
        jrainbow1: optional(board.zones.contains(&Zone::JRainbow1), jrainbow1),
        jrainbow2: optional(board.zones.contains(&Zone::JRainbow2), jrainbow2),
        jcorsair: optional(!no_corsair(board), jcorsair),
        onboard: OutputReport::from_array(onboard),
    }
}

struct PerLedBufs<'a> {
    onboard: &'a mut [u8; REPORT_LEN_PER_LED_185],
    jrainbow1: &'a mut [u8; REPORT_LEN_PER_LED_185],
    jrainbow2: &'a mut [u8; REPORT_LEN_PER_LED_185],
    jcorsair: &'a mut [u8; REPORT_LEN_PER_LED_185],
}

fn write_per_led_color(
    board: Board185,
    layout: &Bases,
    sync: bool,
    zone: Zone,
    index: usize,
    color: Rgb8,
    bufs: &mut PerLedBufs<'_>,
) {
    if index >= per_led_limit(zone, board, sync) {
        return;
    }
    match zone {
        Zone::JRainbow1 if !sync => put_rgb(bufs.jrainbow1, index, color),
        Zone::JRainbow2 if !sync => put_rgb(bufs.jrainbow2, index, color),
        Zone::JRainbow3 | Zone::JCorsair if !sync => put_rgb(bufs.jcorsair, index, color),
        Zone::JRainbow1 => put_rgb(bufs.onboard, layout.jr1 + index, color),
        Zone::JRainbow2 => put_rgb(bufs.onboard, layout.jr2 + index, color),
        Zone::JRainbow3 | Zone::JCorsair => put_rgb(bufs.onboard, layout.corsair + index, color),
        Zone::Onboard => put_rgb(bufs.onboard, index, color),
        Zone::JPipe1 => put_rgb(bufs.onboard, usize::from(board.onboard_leds) + index, color),
        Zone::JPipe2 => put_rgb(
            bufs.onboard,
            usize::from(board.onboard_leds) + usize::from(board.pipe1_leds) + index,
            color,
        ),
        Zone::JRgb1 => put_rgb(bufs.onboard, layout.jrgb + index, color),
        Zone::JRgb2 => put_rgb(bufs.onboard, layout.jrgb + 1 + index, color),
        Zone::Jaf | Zone::Jargb1 | Zone::Jargb2 | Zone::Jargb3 => {}
    }
}

fn blank_761(hdr0: u8, hdr1: u8) -> [u8; REPORT_LEN_761] {
    let mut packet = [0; REPORT_LEN_761];
    packet[0] = REPORT_ID_PER_LED_761;
    packet[1] = 0x09;
    packet[2] = hdr0;
    packet[3] = hdr1;
    packet[6] = 240;
    packet
}

fn paint_761(packet: &mut [u8; REPORT_LEN_761], index: usize, color: Rgb8) {
    let at = index * 3;
    if at + 2 <= J761_MAX_LEDS {
        let base = 7 + at;
        packet[base] = color.r;
        packet[base + 1] = color.g;
        packet[base + 2] = color.b;
    }
}
