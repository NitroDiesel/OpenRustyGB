//! Lenovo Legion and Ideapad HID keyboards, plus the Legion M300 and K510.
//!
//! Detectors follow native registration order. Legion Y740 through Legion 5
//! Gen 10 are registered first, then 4-zone Ideapad and Legion 5 laptops, then
//! the M300, then the K510. PID `0xC963` is registered twice; the first
//! detector wins.
//!
//! Legion USB, Gen7/8, and 4-zone updates are HID feature reports. The M300
//! and K510 use HID output reports (`hid_write`). This crate does not open HID
//! devices.

#![forbid(unsafe_code)]

pub mod k500;

/// The Legion K500 uses a 104-key mask and its own feature report.
/// Keep these endpoints out of the standard family writer.
pub const DEDICATED_LIGHTING: &[(HidDeviceMatch, &str)] = &[(
    HidDeviceMatch {
        vendor_id: LENOVO_VID,
        product_id: 0x60D5,
        interface_number: Some(3),
        usage_page: None,
        usage: None,
    },
    "Lenovo Legion K500",
)];

use std::fmt;

use openrustygb_domain::{ModeColorMode, Rgb8};
use openrustygb_driver_api::{
    ExactWriteError, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter,
    send_feature, write_exact,
};

pub const ITE_VID: u16 = 0x048D;
pub const LENOVO_VID: u16 = 0x17EF;

/// Shared usage page for Legion USB laptops and 4-zone boards.
pub const LENOVO_PAGE: u16 = 0xFF89;
/// Legion Y740 through Gen 10 usage. 4-zone boards do not use this.
pub const LENOVO_USAGE: u16 = 0x07;
/// 4-zone Ideapad and Legion 5 usage. Same page as [`LENOVO_USAGE`], different usage.
pub const FOUR_ZONE_USAGE: u16 = 0xCC;

pub const M300_PAGE: u16 = 0xFF01;
pub const M300_USAGE: u16 = 0x01;
pub const K510_INTERFACE: i32 = 0x01;
pub const K510_PAGE: u16 = 0xFF1C;
pub const K510_USAGE: u16 = 0x0092;

pub const PID_LEGION_Y740: u16 = 0xC935;
pub const PID_LEGION_Y750: u16 = 0xC956;
pub const PID_LEGION_Y750S: u16 = 0xC957;
pub const PID_LEGION_Y760: u16 = 0xC968;
pub const PID_LEGION_Y760S: u16 = 0xC967;
pub const PID_LEGION_S7_GEN7: u16 = 0xC977;
pub const PID_LEGION_7_GEN7: u16 = 0xC978;
pub const PID_LEGION_7_GEN8: u16 = 0xC988;
pub const PID_LEGION_S7_GEN8: u16 = 0xC987;
pub const PID_LEGION_7_GEN9: u16 = 0xC997;
pub const PID_LEGION_7_GEN9_H: u16 = 0xC998;
pub const PID_LEGION_7_GEN10: u16 = 0xC197;
pub const PID_LEGION_5_GEN10: u16 = 0xC195;

pub const PID_IDEAPAD_315ACH6: u16 = 0xC963;
pub const PID_LEGION_5_2023: u16 = 0xC985;
pub const PID_LEGION_5_2023_IDEAPAD: u16 = 0xC984;
pub const PID_LEGION_5_2022: u16 = 0xC975;
pub const PID_LEGION_5_2022_IDEAPAD: u16 = 0xC973;
pub const PID_LEGION_5_2021: u16 = 0xC965;
/// Same PID as [`PID_IDEAPAD_315ACH6`]. The Ideapad 3-15ach6 detector is registered first.
pub const PID_LEGION_5_2021_IDEAPAD: u16 = 0xC963;
pub const PID_LEGION_5_2020: u16 = 0xC955;

pub const PID_LEGION_M300: u16 = 0x60E4;
pub const PID_LEGION_K510: u16 = 0x619A;

pub const LEGION_USB_REPORT_LEN: usize = 192;
pub const GEN7_REPORT_LEN: usize = 960;
pub const FOUR_ZONE_REPORT_LEN: usize = 33;
pub const M300_REPORT_LEN: usize = 0x41;
pub const K510_REPORT_LEN: usize = 64;

pub const LEGION_USB_REPORT_ID: u8 = 0x07;
pub const LEGION_USB_ZONE_BASE: u8 = 0xA0;
pub const LEGION_USB_MAX_LEDS_PER_PACKET: usize = 0x2F;
pub const LEGION_USB_SOFTWARE_MODE: u8 = 0xB2;
pub const LEGION_USB_HARDWARE_MODE: u8 = 0xB1;

pub const GEN7_REPORT_ID: u8 = 0x07;
pub const GEN7_DIRECT_MODE: u8 = 0xA1;
pub const GEN7_SET_DIRECT_MODE: u8 = 0xD0;
pub const GEN7_DIRECT_ON: u8 = 0x01;
pub const GEN7_DIRECT_OFF: u8 = 0x02;
/// LEDs that fit in one 960-byte direct report after the 4-byte header.
pub const GEN7_DIRECT_MAX_LEDS: usize = (GEN7_REPORT_LEN - 4) / 5;

pub const FOUR_ZONE_HEADER_0: u8 = 0xCC;
pub const FOUR_ZONE_HEADER_1: u8 = 0x16;
pub const FOUR_ZONE_EFFECT_STATIC: u8 = 1;
pub const FOUR_ZONE_EFFECT_BREATH: u8 = 3;
pub const FOUR_ZONE_EFFECT_WAVE: u8 = 4;
pub const FOUR_ZONE_EFFECT_SMOOTH: u8 = 6;
pub const FOUR_ZONE_BRIGHTNESS_LOW: u8 = 1;
pub const FOUR_ZONE_BRIGHTNESS_HIGH: u8 = 2;
pub const FOUR_ZONE_SPEED_SLOWEST: u8 = 1;
pub const FOUR_ZONE_COLOR_COUNT: usize = 4;

pub const M300_MODE_OFF: u8 = 0x00;
pub const M300_MODE_RAINBOW: u8 = 0x01;
pub const M300_MODE_BREATHING: u8 = 0x02;
pub const M300_MODE_STATIC: u8 = 0x03;
pub const M300_MAX_BRIGHTNESS: u8 = 0x64;
pub const M300_MIN_BRIGHTNESS: u8 = 0x01;

pub const K510_REPORT_ID: u8 = 0x04;
pub const K510_MODE_NORMAL: u8 = 0x06;

/// `OpenRGB` direction values used by the K510 mode packet.
pub const MODE_DIRECTION_LEFT: u8 = 0;
pub const MODE_DIRECTION_RIGHT: u8 = 1;
pub const MODE_DIRECTION_UP: u8 = 2;
pub const MODE_DIRECTION_DOWN: u8 = 3;

/// Protocol family selected by the first matching detector.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    LegionUsb,
    LegionGen7_8,
    FourZone,
    M300,
    K510,
}

impl Kind {
    /// Feature reports for the laptop controllers. M300 and K510 are output reports.
    #[must_use]
    pub const fn uses_feature_report(self) -> bool {
        matches!(self, Self::LegionUsb | Self::LegionGen7_8 | Self::FourZone)
    }

    #[must_use]
    pub const fn report_len(self) -> usize {
        match self {
            Self::LegionUsb => LEGION_USB_REPORT_LEN,
            Self::LegionGen7_8 => GEN7_REPORT_LEN,
            Self::FourZone => FOUR_ZONE_REPORT_LEN,
            Self::M300 => M300_REPORT_LEN,
            Self::K510 => K510_REPORT_LEN,
        }
    }

    /// Native `RGBController` exposes Direct for every device of this kind except Legion 5 Gen 10.
    #[must_use]
    pub const fn exposes_direct(self, product_id: u16) -> bool {
        match self {
            Self::LegionUsb | Self::FourZone => true,
            Self::LegionGen7_8 => product_id != PID_LEGION_5_GEN10,
            Self::M300 | Self::K510 => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub matcher: HidDeviceMatch,
    pub kind: Kind,
}

const fn ite_detector(name: &'static str, product_id: u16, usage: u16, kind: Kind) -> Detector {
    Detector {
        name,
        matcher: HidDeviceMatch {
            vendor_id: ITE_VID,
            product_id,
            interface_number: None,
            usage_page: Some(LENOVO_PAGE),
            usage: Some(usage),
        },
        kind,
    }
}

/// Native `REGISTER_HID_*` lines, in source order across the four detector files.
pub const DETECTORS: [Detector; 23] = [
    ite_detector(
        "Lenovo Legion Y740",
        PID_LEGION_Y740,
        LENOVO_USAGE,
        Kind::LegionUsb,
    ),
    ite_detector(
        "Lenovo Legion 7 Gen 5",
        PID_LEGION_Y750,
        LENOVO_USAGE,
        Kind::LegionUsb,
    ),
    ite_detector(
        "Lenovo Legion 7S Gen 5",
        PID_LEGION_Y750S,
        LENOVO_USAGE,
        Kind::LegionUsb,
    ),
    ite_detector(
        "Lenovo Legion 7 Gen 6",
        PID_LEGION_Y760,
        LENOVO_USAGE,
        Kind::LegionUsb,
    ),
    ite_detector(
        "Lenovo Legion 7S Gen 6",
        PID_LEGION_Y760S,
        LENOVO_USAGE,
        Kind::LegionUsb,
    ),
    ite_detector(
        "Lenovo Legion 7S Gen 7",
        PID_LEGION_S7_GEN7,
        LENOVO_USAGE,
        Kind::LegionGen7_8,
    ),
    ite_detector(
        "Lenovo Legion 7 Gen 7",
        PID_LEGION_7_GEN7,
        LENOVO_USAGE,
        Kind::LegionGen7_8,
    ),
    ite_detector(
        "Lenovo Legion 7 Gen 8",
        PID_LEGION_7_GEN8,
        LENOVO_USAGE,
        Kind::LegionGen7_8,
    ),
    ite_detector(
        "Lenovo Legion 7S Gen 8",
        PID_LEGION_S7_GEN8,
        LENOVO_USAGE,
        Kind::LegionGen7_8,
    ),
    ite_detector(
        "Lenovo Legion 7 Gen 9",
        PID_LEGION_7_GEN9,
        LENOVO_USAGE,
        Kind::LegionGen7_8,
    ),
    ite_detector(
        "Lenovo Legion 7 Gen 9",
        PID_LEGION_7_GEN9_H,
        LENOVO_USAGE,
        Kind::LegionGen7_8,
    ),
    ite_detector(
        "Lenovo Legion 7 Gen 10",
        PID_LEGION_7_GEN10,
        LENOVO_USAGE,
        Kind::LegionGen7_8,
    ),
    ite_detector(
        "Lenovo Legion 5 Gen 10",
        PID_LEGION_5_GEN10,
        LENOVO_USAGE,
        Kind::LegionGen7_8,
    ),
    ite_detector(
        "Lenovo Ideapad 3-15ach6",
        PID_IDEAPAD_315ACH6,
        FOUR_ZONE_USAGE,
        Kind::FourZone,
    ),
    ite_detector(
        "Lenovo 5 2023",
        PID_LEGION_5_2023,
        FOUR_ZONE_USAGE,
        Kind::FourZone,
    ),
    ite_detector(
        "Lenovo 5 2023 Ideapad",
        PID_LEGION_5_2023_IDEAPAD,
        FOUR_ZONE_USAGE,
        Kind::FourZone,
    ),
    ite_detector(
        "Lenovo 5 2022",
        PID_LEGION_5_2022,
        FOUR_ZONE_USAGE,
        Kind::FourZone,
    ),
    ite_detector(
        "Lenovo 5 2022 Ideapad",
        PID_LEGION_5_2022_IDEAPAD,
        FOUR_ZONE_USAGE,
        Kind::FourZone,
    ),
    ite_detector(
        "Lenovo 5 2021",
        PID_LEGION_5_2021,
        FOUR_ZONE_USAGE,
        Kind::FourZone,
    ),
    ite_detector(
        "Lenovo 5 2021 Ideapad",
        PID_LEGION_5_2021_IDEAPAD,
        FOUR_ZONE_USAGE,
        Kind::FourZone,
    ),
    ite_detector(
        "Lenovo 5 2020",
        PID_LEGION_5_2020,
        FOUR_ZONE_USAGE,
        Kind::FourZone,
    ),
    Detector {
        name: "Lenovo Legion M300",
        matcher: HidDeviceMatch {
            vendor_id: LENOVO_VID,
            product_id: PID_LEGION_M300,
            interface_number: None,
            usage_page: Some(M300_PAGE),
            usage: Some(M300_USAGE),
        },
        kind: Kind::M300,
    },
    Detector {
        name: "Lenovo Legion K510 Mini Pro",
        matcher: HidDeviceMatch {
            vendor_id: LENOVO_VID,
            product_id: PID_LEGION_K510,
            interface_number: Some(K510_INTERFACE),
            usage_page: Some(K510_PAGE),
            usage: Some(K510_USAGE),
        },
        kind: Kind::K510,
    },
];

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

/// First matching detector. PID `0xC963` resolves to Ideapad 3-15ach6.
#[must_use]
pub fn match_detector(endpoint: &HidEndpointInfo) -> Option<&'static Detector> {
    DETECTORS
        .iter()
        .find(|detector| detector.matcher.matches(endpoint))
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Kind> {
    match_detector(endpoint).map(|detector| detector.kind)
}

/// Legion 7 Gen 10 and Legion 5 Gen 10 store payload length in bytes 2 and 3.
#[must_use]
pub const fn uses_gen10_packet_format(product_id: u16) -> bool {
    product_id == PID_LEGION_7_GEN10 || product_id == PID_LEGION_5_GEN10
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorCount {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for ColorCount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "expected {} colors, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for ColorCount {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BuildError {
    ColorCount(ColorCount),
    TooManyLeds { count: usize, max: usize },
}

impl fmt::Display for BuildError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::TooManyLeds { count, max } => {
                write!(formatter, "{count} LEDs exceed the {max}-LED direct report")
            }
        }
    }
}

impl std::error::Error for BuildError {}

#[derive(Debug)]
pub enum ApplyError<E> {
    ColorCount(ColorCount),
    TooManyLeds { count: usize, max: usize },
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::TooManyLeds { count, max } => {
                write!(formatter, "{count} LEDs exceed the {max}-LED direct report")
            }
            Self::Transport(error) => write!(formatter, "Lenovo HID write failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for ApplyError<E> {}

impl<E> From<ColorCount> for ApplyError<E> {
    fn from(value: ColorCount) -> Self {
        Self::ColorCount(value)
    }
}

impl<E> From<BuildError> for ApplyError<E> {
    fn from(value: BuildError) -> Self {
        match value {
            BuildError::ColorCount(error) => Self::ColorCount(error),
            BuildError::TooManyLeds { count, max } => Self::TooManyLeds { count, max },
        }
    }
}

fn expect_count(actual: usize, expected: usize) -> Result<(), ColorCount> {
    if actual == expected {
        Ok(())
    } else {
        Err(ColorCount { expected, actual })
    }
}

/// One Legion USB LED. `zone` is the native zone id, not the `0xA0` wire base.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ZoneLed {
    pub zone: u8,
    pub id: u8,
}

/// Software (`0xB2`) or hardware (`0xB1`) feature report. Not part of a color update.
#[must_use]
pub fn legion_usb_basic_report(instruction: u8) -> OutputReport<LEGION_USB_REPORT_LEN> {
    let mut bytes = [0; LEGION_USB_REPORT_LEN];
    bytes[0] = LEGION_USB_REPORT_ID;
    bytes[1] = instruction;
    OutputReport::from_array(bytes)
}

fn legion_usb_zone_report(
    zone: u8,
    leds: &[ZoneLed],
    colors: &[Rgb8],
) -> OutputReport<LEGION_USB_REPORT_LEN> {
    let mut bytes = [0; LEGION_USB_REPORT_LEN];
    bytes[0] = LEGION_USB_REPORT_ID;
    bytes[1] = LEGION_USB_ZONE_BASE.wrapping_add(zone);
    bytes[2] = u8::try_from(leds.len()).unwrap_or(0);
    for (index, (led, color)) in leds.iter().zip(colors).enumerate() {
        let offset = index * 4 + 4;
        bytes[offset] = led.id;
        bytes[offset + 1] = color.r;
        bytes[offset + 2] = color.g;
        bytes[offset + 3] = color.b;
    }
    OutputReport::from_array(bytes)
}

/// Direct zone packets from `setZoneLeds`. At most 47 LEDs share one 192-byte feature report.
///
/// # Errors
///
/// Returns [`ColorCount`] when `leds` and `colors` differ in length. Nothing is built in that case.
pub fn legion_usb_direct_reports(
    leds: &[ZoneLed],
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<LEGION_USB_REPORT_LEN>>, ColorCount> {
    expect_count(colors.len(), leds.len())?;
    let mut reports = Vec::new();
    let mut index = 0;
    while index < leds.len() {
        let zone = leds[index].zone;
        let mut zone_end = index + 1;
        while zone_end < leds.len() && leds[zone_end].zone == zone {
            zone_end += 1;
        }
        let mut chunk = index;
        while chunk < zone_end {
            let end = (chunk + LEGION_USB_MAX_LEDS_PER_PACKET).min(zone_end);
            reports.push(legion_usb_zone_report(
                zone,
                &leds[chunk..end],
                &colors[chunk..end],
            ));
            chunk = end;
        }
        index = zone_end;
    }
    Ok(reports)
}

/// Sends Direct zone feature reports. A color-count mismatch writes nothing.
///
/// # Errors
///
/// Returns [`ApplyError::ColorCount`] before any write, or the feature-report transport error.
pub fn apply_legion_usb<W: FeatureWriter<LEGION_USB_REPORT_LEN>>(
    writer: &mut W,
    leds: &[ZoneLed],
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    let reports = legion_usb_direct_reports(leds, colors)?;
    for report in &reports {
        send_feature(writer, report).map_err(ApplyError::Transport)?;
    }
    Ok(())
}

fn blank_gen7() -> [u8; GEN7_REPORT_LEN] {
    [0; GEN7_REPORT_LEN]
}

fn set_gen10_length(bytes: &mut [u8; GEN7_REPORT_LEN], product_id: u16, payload_len: u16) {
    if uses_gen10_packet_format(product_id) {
        let encoded = payload_len.to_le_bytes();
        bytes[2] = encoded[0];
        bytes[3] = encoded[1];
    }
}

/// `setLedsDirectOn` / `setLedsDirectOff`. Gen10 overwrites bytes 2-3 with payload length 2.
#[must_use]
pub fn legion_gen7_8_direct_switch_report(
    product_id: u16,
    profile_id: u8,
    enabled: bool,
) -> OutputReport<GEN7_REPORT_LEN> {
    let mut bytes = blank_gen7();
    bytes[0] = GEN7_REPORT_ID;
    bytes[1] = GEN7_SET_DIRECT_MODE;
    bytes[2] = 0xC0;
    bytes[3] = 0x03;
    bytes[4] = if enabled {
        GEN7_DIRECT_ON
    } else {
        GEN7_DIRECT_OFF
    };
    bytes[5] = profile_id;
    set_gen10_length(&mut bytes, product_id, 2);
    OutputReport::from_array(bytes)
}

/// Direct-on plus the `0xA1` color report from `DeviceUpdateLEDs`.
///
/// # Errors
///
/// Returns [`BuildError::ColorCount`] when the slices differ, or [`BuildError::TooManyLeds`]
/// when more than [`GEN7_DIRECT_MAX_LEDS`] LEDs are supplied. Native non-Gen10 code can write
/// past the 960-byte buffer; this refuses that update instead.
pub fn legion_gen7_8_direct_reports(
    product_id: u16,
    profile_id: u8,
    leds: &[u16],
    colors: &[Rgb8],
) -> Result<Gen7DirectReports, BuildError> {
    if leds.len() != colors.len() {
        return Err(BuildError::ColorCount(ColorCount {
            expected: leds.len(),
            actual: colors.len(),
        }));
    }
    if leds.len() > GEN7_DIRECT_MAX_LEDS {
        return Err(BuildError::TooManyLeds {
            count: leds.len(),
            max: GEN7_DIRECT_MAX_LEDS,
        });
    }
    let mut bytes = blank_gen7();
    bytes[0] = GEN7_REPORT_ID;
    bytes[1] = GEN7_DIRECT_MODE;
    bytes[2] = 0xC0;
    bytes[3] = 0x03;
    for (index, (led, color)) in leds.iter().zip(colors).enumerate() {
        let offset = 4 + index * 5;
        let encoded = led.to_le_bytes();
        bytes[offset] = encoded[0];
        bytes[offset + 1] = encoded[1];
        bytes[offset + 2] = color.r;
        bytes[offset + 3] = color.g;
        bytes[offset + 4] = color.b;
    }
    let payload = u16::try_from(leds.len().saturating_mul(5)).unwrap_or(u16::MAX);
    set_gen10_length(&mut bytes, product_id, payload);
    Ok(Gen7DirectReports {
        enable: legion_gen7_8_direct_switch_report(product_id, profile_id, true),
        colors: OutputReport::from_array(bytes),
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Gen7DirectReports {
    pub enable: OutputReport<GEN7_REPORT_LEN>,
    pub colors: OutputReport<GEN7_REPORT_LEN>,
}

/// Sends direct-on, then the color feature report. A bad color count writes neither.
///
/// # Errors
///
/// Returns [`ApplyError::ColorCount`] or [`ApplyError::TooManyLeds`] before any write,
/// or the feature-report transport error. The color report is not sent if direct-on fails.
pub fn apply_legion_gen7_8<W: FeatureWriter<GEN7_REPORT_LEN>>(
    writer: &mut W,
    product_id: u16,
    profile_id: u8,
    leds: &[u16],
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    let reports = legion_gen7_8_direct_reports(product_id, profile_id, leds, colors)?;
    send_feature(writer, &reports.enable).map_err(ApplyError::Transport)?;
    send_feature(writer, &reports.colors).map_err(ApplyError::Transport)?;
    Ok(())
}

/// Bytes that `KeyboardState` contributes besides the four zone colors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FourZoneParams {
    pub effect: u8,
    pub speed: u8,
    pub brightness: u8,
    pub wave_left_to_right: u8,
    pub wave_right_to_left: u8,
}

impl FourZoneParams {
    /// Direct mode: static effect, slowest speed, wave flags clear.
    #[must_use]
    pub const fn direct(brightness: u8) -> Self {
        Self {
            effect: FOUR_ZONE_EFFECT_STATIC,
            speed: FOUR_ZONE_SPEED_SLOWEST,
            brightness,
            wave_left_to_right: 0,
            wave_right_to_left: 0,
        }
    }
}

impl Default for FourZoneParams {
    fn default() -> Self {
        Self::direct(FOUR_ZONE_BRIGHTNESS_LOW)
    }
}

/// One 33-byte 4-zone feature report.
///
/// # Errors
///
/// Returns [`ColorCount`] unless `colors` has four zone colors.
pub fn four_zone_report(
    params: FourZoneParams,
    colors: &[Rgb8],
) -> Result<OutputReport<FOUR_ZONE_REPORT_LEN>, ColorCount> {
    expect_count(colors.len(), FOUR_ZONE_COLOR_COUNT)?;
    let mut bytes = [0; FOUR_ZONE_REPORT_LEN];
    bytes[0] = FOUR_ZONE_HEADER_0;
    bytes[1] = FOUR_ZONE_HEADER_1;
    bytes[2] = params.effect;
    bytes[3] = params.speed;
    bytes[4] = params.brightness;
    for (index, color) in colors.iter().enumerate() {
        let offset = 5 + index * 3;
        bytes[offset] = color.r;
        bytes[offset + 1] = color.g;
        bytes[offset + 2] = color.b;
    }
    bytes[18] = params.wave_left_to_right;
    bytes[19] = params.wave_right_to_left;
    Ok(OutputReport::from_array(bytes))
}

/// Direct static packet. Brightness is the mode value placed at byte 4.
///
/// # Errors
///
/// Returns [`ColorCount`] unless `colors` has four zone colors.
pub fn four_zone_direct_report(
    brightness: u8,
    colors: &[Rgb8],
) -> Result<OutputReport<FOUR_ZONE_REPORT_LEN>, ColorCount> {
    four_zone_report(FourZoneParams::direct(brightness), colors)
}

/// Sends the 4-zone Direct feature report. The wrong color count writes nothing.
///
/// # Errors
///
/// Returns [`ApplyError::ColorCount`] before any write, or the feature-report transport error.
pub fn apply_four_zone<W: FeatureWriter<FOUR_ZONE_REPORT_LEN>>(
    writer: &mut W,
    brightness: u8,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    let report = four_zone_direct_report(brightness, colors)?;
    send_feature(writer, &report).map_err(ApplyError::Transport)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum M300Mode {
    Off = M300_MODE_OFF,
    Rainbow = M300_MODE_RAINBOW,
    Breathing = M300_MODE_BREATHING,
    Static = M300_MODE_STATIC,
}

impl M300Mode {
    #[must_use]
    pub const fn color_count(self) -> usize {
        match self {
            Self::Off | Self::Rainbow => 0,
            Self::Static => 1,
            Self::Breathing => 2,
        }
    }
}

fn m300_checksum(bytes: &[u8], count: usize) -> u8 {
    bytes[..count]
        .iter()
        .fold(0_u8, |sum, byte| sum.wrapping_add(*byte))
}

/// M300 output report from `SetMode`. Rainbow and breathing ignore `brightness`.
///
/// # Errors
///
/// Returns [`ColorCount`] unless `colors` matches [`M300Mode::color_count`].
pub fn m300_mode_report(
    mode: M300Mode,
    brightness: u8,
    colors: &[Rgb8],
) -> Result<OutputReport<M300_REPORT_LEN>, ColorCount> {
    expect_count(colors.len(), mode.color_count())?;
    let mut bytes = [0; M300_REPORT_LEN];
    bytes[0x01] = 0x25;
    bytes[0x03] = 0x01;
    bytes[0x04] = 0x01;
    bytes[0x05] = 0x0C;
    match mode {
        M300Mode::Rainbow => {
            bytes[0x06] = 0x01;
            bytes[0x07] = 0x64;
            bytes[0x09] = 0x0A;
            bytes[0x40] = m300_checksum(&bytes, 0x0A);
        }
        M300Mode::Breathing => {
            bytes[0x06] = 0x02;
            bytes[0x07] = 0x64;
            bytes[0x09] = 0x02;
            bytes[0x0A] = 0x03;
            bytes[0x0C] = colors[0].r;
            bytes[0x0D] = colors[0].g;
            bytes[0x0E] = colors[0].b;
            bytes[0x0F] = colors[1].r;
            bytes[0x10] = colors[1].g;
            bytes[0x11] = colors[1].b;
            bytes[0x40] = m300_checksum(&bytes, 0x12);
        }
        M300Mode::Static => {
            bytes[0x06] = 0x03;
            bytes[0x07] = brightness;
            bytes[0x09] = colors[0].r;
            bytes[0x0A] = colors[0].g;
            bytes[0x0B] = colors[0].b;
            bytes[0x40] = m300_checksum(&bytes, 0x0C);
        }
        M300Mode::Off => {
            bytes[0x06] = 0x03;
            bytes[0x40] = 0x36;
        }
    }
    Ok(OutputReport::from_array(bytes))
}

/// Sends the M300 output report. The wrong color count writes nothing.
///
/// # Errors
///
/// Returns [`ApplyError::ColorCount`] before any write, or the output transport error.
pub fn apply_m300<W: OutputWriter<M300_REPORT_LEN>>(
    writer: &mut W,
    mode: M300Mode,
    brightness: u8,
    colors: &[Rgb8],
) -> Result<(), ApplyError<ExactWriteError<W::Error>>> {
    let report = m300_mode_report(mode, brightness, colors)?;
    write_exact(writer, &report).map_err(ApplyError::Transport)
}

/// K510 mode output report. `DeviceUpdateLEDs` itself writes nothing.
///
/// Mode-specific color requires one color. Every other color mode is automatic and requires none.
/// Left and up set the reverse-direction byte.
///
/// # Errors
///
/// Returns [`ColorCount`] when `colors` does not match the color mode.
pub fn k510_mode_report(
    mode_value: u8,
    color_mode: ModeColorMode,
    colors: &[Rgb8],
    brightness: u8,
    speed: u8,
    direction: u8,
) -> Result<OutputReport<K510_REPORT_LEN>, ColorCount> {
    let specific = color_mode == ModeColorMode::ModeSpecific;
    let expected = usize::from(specific);
    expect_count(colors.len(), expected)?;
    let mut bytes = [0; K510_REPORT_LEN];
    bytes[0x00] = K510_REPORT_ID;
    bytes[0x03] = 0x06;
    bytes[0x04] = 0x38;
    bytes[0x09] = mode_value;
    bytes[0x0A] = brightness;
    bytes[0x0B] = speed;
    if direction == MODE_DIRECTION_UP || direction == MODE_DIRECTION_LEFT {
        bytes[0x0C] = 0x01;
    }
    if specific {
        bytes[0x0D] = 0x00;
        bytes[0x0E] = colors[0].r;
        bytes[0x0F] = colors[0].g;
        bytes[0x10] = colors[0].b;
    } else {
        bytes[0x0D] = 0x01;
    }
    Ok(OutputReport::from_array(bytes))
}

/// Sends the K510 mode output report. The wrong color count writes nothing.
///
/// # Errors
///
/// Returns [`ApplyError::ColorCount`] before any write, or the output transport error.
pub fn apply_k510<W: OutputWriter<K510_REPORT_LEN>>(
    writer: &mut W,
    mode_value: u8,
    color_mode: ModeColorMode,
    colors: &[Rgb8],
    brightness: u8,
    speed: u8,
    direction: u8,
) -> Result<(), ApplyError<ExactWriteError<W::Error>>> {
    let report = k510_mode_report(mode_value, color_mode, colors, brightness, speed, direction)?;
    write_exact(writer, &report).map_err(ApplyError::Transport)
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use super::*;

    struct Capture<const N: usize> {
        reports: Vec<[u8; N]>,
    }

    impl<const N: usize> Default for Capture<N> {
        fn default() -> Self {
            Self {
                reports: Vec::new(),
            }
        }
    }

    impl<const N: usize> FeatureWriter<N> for Capture<N> {
        type Error = io::Error;

        fn send_feature_report(&mut self, report: &OutputReport<N>) -> Result<(), Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }

    impl<const N: usize> OutputWriter<N> for Capture<N> {
        type Error = io::Error;

        fn write_output(&mut self, report: &OutputReport<N>) -> Result<usize, Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(N)
        }
    }

    struct Closed;

    impl<const N: usize> FeatureWriter<N> for Closed {
        type Error = io::Error;

        fn send_feature_report(&mut self, _report: &OutputReport<N>) -> Result<(), Self::Error> {
            panic!("must not write");
        }
    }

    impl<const N: usize> OutputWriter<N> for Closed {
        type Error = io::Error;

        fn write_output(&mut self, _report: &OutputReport<N>) -> Result<usize, Self::Error> {
            panic!("must not write");
        }
    }

    fn endpoint(
        vendor_id: u16,
        product_id: u16,
        interface_number: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"lenovo-usb-test"[..]),
            vendor_id,
            product_id,
            interface_number,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    fn ite(product_id: u16, usage: u16) -> HidEndpointInfo {
        endpoint(ITE_VID, product_id, 0, LENOVO_PAGE, usage)
    }

    #[test]
    fn detectors_follow_native_registration_order() {
        assert_eq!(DETECTORS.len(), 23);
        let kinds = [
            Kind::LegionUsb,
            Kind::LegionUsb,
            Kind::LegionUsb,
            Kind::LegionUsb,
            Kind::LegionUsb,
            Kind::LegionGen7_8,
            Kind::LegionGen7_8,
            Kind::LegionGen7_8,
            Kind::LegionGen7_8,
            Kind::LegionGen7_8,
            Kind::LegionGen7_8,
            Kind::LegionGen7_8,
            Kind::LegionGen7_8,
            Kind::FourZone,
            Kind::FourZone,
            Kind::FourZone,
            Kind::FourZone,
            Kind::FourZone,
            Kind::FourZone,
            Kind::FourZone,
            Kind::FourZone,
            Kind::M300,
            Kind::K510,
        ];
        assert_eq!(DETECTORS.map(|detector| detector.kind), kinds);
        assert_eq!(DETECTORS[0].name, "Lenovo Legion Y740");
        assert_eq!(DETECTORS[12].name, "Lenovo Legion 5 Gen 10");
        assert_eq!(DETECTORS[13].name, "Lenovo Ideapad 3-15ach6");
        assert_eq!(DETECTORS[20].name, "Lenovo 5 2020");
        assert_eq!(DETECTORS[21].name, "Lenovo Legion M300");
        assert_eq!(DETECTORS[22].name, "Lenovo Legion K510 Mini Pro");
        assert_eq!(Kind::LegionUsb.report_len(), 192);
        assert_eq!(Kind::LegionGen7_8.report_len(), 960);
        assert_eq!(Kind::FourZone.report_len(), 33);
        assert_eq!(Kind::M300.report_len(), 0x41);
        assert_eq!(Kind::K510.report_len(), 64);
        assert!(Kind::LegionUsb.uses_feature_report());
        assert!(!Kind::M300.uses_feature_report());
        assert!(!Kind::K510.uses_feature_report());
        assert!(!Kind::LegionGen7_8.exposes_direct(PID_LEGION_5_GEN10));
        assert!(Kind::LegionGen7_8.exposes_direct(PID_LEGION_7_GEN10));
    }

    #[test]
    fn matcher_positives_cover_each_kind() {
        assert_eq!(
            match_model(&ite(PID_LEGION_Y740, LENOVO_USAGE)),
            Some(Kind::LegionUsb)
        );
        assert_eq!(
            match_model(&ite(PID_LEGION_Y750, LENOVO_USAGE)),
            Some(Kind::LegionUsb)
        );
        assert_eq!(
            match_model(&ite(PID_LEGION_Y750S, LENOVO_USAGE)),
            Some(Kind::LegionUsb)
        );
        assert_eq!(
            match_model(&ite(PID_LEGION_Y760, LENOVO_USAGE)),
            Some(Kind::LegionUsb)
        );
        assert_eq!(
            match_model(&ite(PID_LEGION_Y760S, LENOVO_USAGE)),
            Some(Kind::LegionUsb)
        );
        assert_eq!(
            match_model(&ite(PID_LEGION_S7_GEN7, LENOVO_USAGE)),
            Some(Kind::LegionGen7_8)
        );
        assert_eq!(
            match_model(&ite(PID_LEGION_7_GEN9_H, LENOVO_USAGE)),
            Some(Kind::LegionGen7_8)
        );
        assert_eq!(
            match_model(&ite(PID_LEGION_7_GEN10, LENOVO_USAGE)),
            Some(Kind::LegionGen7_8)
        );
        assert_eq!(
            match_model(&ite(PID_LEGION_5_2020, FOUR_ZONE_USAGE)),
            Some(Kind::FourZone)
        );
        let y740_other_interface = endpoint(ITE_VID, PID_LEGION_Y740, 3, LENOVO_PAGE, LENOVO_USAGE);
        assert_eq!(match_model(&y740_other_interface), Some(Kind::LegionUsb));
        let m300 = endpoint(LENOVO_VID, PID_LEGION_M300, 2, M300_PAGE, M300_USAGE);
        assert_eq!(match_model(&m300), Some(Kind::M300));
        let k510 = endpoint(
            LENOVO_VID,
            PID_LEGION_K510,
            K510_INTERFACE,
            K510_PAGE,
            K510_USAGE,
        );
        assert_eq!(match_model(&k510), Some(Kind::K510));
        assert!(matches(&k510));
    }

    #[test]
    fn matcher_negatives_reject_wrong_usage_interface_and_vendor() {
        assert!(!matches(&ite(PID_LEGION_Y740, FOUR_ZONE_USAGE)));
        assert!(!matches(&ite(PID_LEGION_5_2020, LENOVO_USAGE)));
        assert!(!matches(&ite(0xC900, LENOVO_USAGE)));
        assert!(!matches(&endpoint(
            LENOVO_VID,
            PID_LEGION_Y740,
            0,
            LENOVO_PAGE,
            LENOVO_USAGE
        )));
        assert!(!matches(&endpoint(
            ITE_VID,
            PID_LEGION_M300,
            0,
            M300_PAGE,
            M300_USAGE
        )));
        assert!(!matches(&endpoint(
            LENOVO_VID,
            PID_LEGION_M300,
            0,
            M300_PAGE,
            0x02
        )));
        assert!(!matches(&endpoint(
            LENOVO_VID,
            PID_LEGION_M300,
            0,
            0xFF00,
            M300_USAGE
        )));
        assert!(!matches(&endpoint(
            LENOVO_VID,
            PID_LEGION_K510,
            0,
            K510_PAGE,
            K510_USAGE
        )));
        assert!(!matches(&endpoint(
            LENOVO_VID,
            PID_LEGION_K510,
            K510_INTERFACE,
            K510_PAGE,
            0x0091
        )));
        assert!(!matches(&ite(PID_IDEAPAD_315ACH6, LENOVO_USAGE)));
    }

    #[test]
    fn pid_0xc963_first_detector_wins() {
        let endpoint = ite(PID_IDEAPAD_315ACH6, FOUR_ZONE_USAGE);
        let hits: Vec<_> = DETECTORS
            .iter()
            .filter(|detector| detector.matcher.matches(&endpoint))
            .collect();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].name, "Lenovo Ideapad 3-15ach6");
        assert_eq!(hits[1].name, "Lenovo 5 2021 Ideapad");
        assert_eq!(PID_IDEAPAD_315ACH6, PID_LEGION_5_2021_IDEAPAD);
        let winner = match_detector(&endpoint).expect("pid should match");
        assert_eq!(winner.name, "Lenovo Ideapad 3-15ach6");
        assert_eq!(match_model(&endpoint), Some(Kind::FourZone));
    }

    #[test]
    fn legion_usb_direct_packet_groups_zones_and_chunks() {
        let leds = [
            ZoneLed { zone: 1, id: 0x01 },
            ZoneLed { zone: 1, id: 0x02 },
            ZoneLed { zone: 4, id: 0x10 },
        ];
        let colors = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6), Rgb8::new(7, 8, 9)];
        let reports = legion_usb_direct_reports(&leds, &colors).expect("colors match");
        assert_eq!(reports.len(), 2);
        let first = reports[0].as_bytes();
        assert_eq!(first.len(), 192);
        assert_eq!(first[0], 0x07);
        assert_eq!(first[1], 0xA1);
        assert_eq!(first[2], 0x02);
        assert_eq!(first[3], 0x00);
        assert_eq!(&first[4..12], &[0x01, 1, 2, 3, 0x02, 4, 5, 6]);
        assert!(first[12..].iter().all(|byte| *byte == 0));
        let second = reports[1].as_bytes();
        assert_eq!(second[1], 0xA4);
        assert_eq!(second[2], 0x01);
        assert_eq!(&second[4..8], &[0x10, 7, 8, 9]);

        let many: Vec<ZoneLed> = (0..48)
            .map(|id| ZoneLed {
                zone: 1,
                id: u8::try_from(id).expect("id fits"),
            })
            .collect();
        let many_colors = vec![Rgb8::new(9, 8, 7); 48];
        let chunked = legion_usb_direct_reports(&many, &many_colors).expect("48 colors");
        assert_eq!(chunked.len(), 2);
        assert_eq!(chunked[0].as_bytes()[2], 0x2F);
        assert_eq!(chunked[1].as_bytes()[2], 0x01);
        assert_eq!(chunked[1].as_bytes()[4], 47);

        let mut writer = Capture::<LEGION_USB_REPORT_LEN>::default();
        apply_legion_usb(&mut writer, &leds, &colors).expect("write");
        assert_eq!(writer.reports.len(), 2);
        assert_eq!(writer.reports[0], *first);

        let basic = legion_usb_basic_report(LEGION_USB_SOFTWARE_MODE);
        assert_eq!(basic.as_bytes()[0], 0x07);
        assert_eq!(basic.as_bytes()[1], 0xB2);
        assert_eq!(
            legion_usb_basic_report(LEGION_USB_HARDWARE_MODE).as_bytes()[1],
            0xB1
        );
    }

    #[test]
    fn legion_usb_wrong_color_count_does_not_write() {
        let leds = [ZoneLed { zone: 1, id: 1 }];
        let error = apply_legion_usb::<Closed>(&mut Closed, &leds, &[]).expect_err("mismatch");
        assert!(matches!(error, ApplyError::ColorCount(_)));
        assert!(legion_usb_direct_reports(&[], &[Rgb8::BLACK]).is_err());
        assert_eq!(legion_usb_direct_reports(&[], &[]).expect("empty"), []);
    }

    #[test]
    fn gen7_direct_packets_keep_marker_and_gen10_rewrites_length() {
        let leds = [0x0001_u16, 0x01F5];
        let colors = [Rgb8::new(0xAA, 0xBB, 0xCC), Rgb8::new(1, 2, 3)];
        let reports = legion_gen7_8_direct_reports(PID_LEGION_7_GEN7, 0x0A, &leds, &colors)
            .expect("two leds");
        let enable = reports.enable.as_bytes();
        assert_eq!(enable.len(), 960);
        assert_eq!(&enable[..6], &[0x07, 0xD0, 0xC0, 0x03, 0x01, 0x0A]);
        assert!(enable[6..].iter().all(|byte| *byte == 0));
        let packet = reports.colors.as_bytes();
        assert_eq!(&packet[..4], &[0x07, 0xA1, 0xC0, 0x03]);
        assert_eq!(
            &packet[4..14],
            &[0x01, 0x00, 0xAA, 0xBB, 0xCC, 0xF5, 0x01, 1, 2, 3]
        );
        assert!(packet[14..].iter().all(|byte| *byte == 0));

        let gen10 =
            legion_gen7_8_direct_reports(PID_LEGION_7_GEN10, 0x01, &leds[..1], &colors[..1])
                .expect("gen10");
        assert_eq!(
            &gen10.enable.as_bytes()[..6],
            &[0x07, 0xD0, 0x02, 0x00, 0x01, 0x01]
        );
        assert_eq!(
            &gen10.colors.as_bytes()[..9],
            &[0x07, 0xA1, 0x05, 0x00, 0x01, 0x00, 0xAA, 0xBB, 0xCC]
        );
        let slim = legion_gen7_8_direct_switch_report(PID_LEGION_5_GEN10, 0x02, false);
        assert_eq!(&slim.as_bytes()[..6], &[0x07, 0xD0, 0x02, 0x00, 0x02, 0x02]);

        let mut writer = Capture::<GEN7_REPORT_LEN>::default();
        apply_legion_gen7_8(&mut writer, PID_LEGION_7_GEN7, 0x0A, &leds, &colors).expect("write");
        assert_eq!(writer.reports.len(), 2);
        assert_eq!(writer.reports[0], *enable);
        assert_eq!(writer.reports[1], *packet);
    }

    #[test]
    fn gen7_wrong_color_count_and_overflow_do_not_write() {
        let error = apply_legion_gen7_8::<Closed>(&mut Closed, PID_LEGION_7_GEN8, 1, &[1], &[])
            .expect_err("count");
        assert!(matches!(error, ApplyError::ColorCount(_)));
        let too_many = vec![0_u16; GEN7_DIRECT_MAX_LEDS + 1];
        let colors = vec![Rgb8::BLACK; GEN7_DIRECT_MAX_LEDS + 1];
        let error =
            apply_legion_gen7_8::<Closed>(&mut Closed, PID_LEGION_7_GEN8, 1, &too_many, &colors)
                .expect_err("overflow");
        assert!(matches!(
            error,
            ApplyError::TooManyLeds {
                count: 192,
                max: 191
            }
        ));
    }

    #[test]
    fn four_zone_direct_packet_is_33_byte_static() {
        let colors = [
            Rgb8::new(1, 2, 3),
            Rgb8::new(4, 5, 6),
            Rgb8::new(7, 8, 9),
            Rgb8::new(10, 11, 12),
        ];
        let report = four_zone_direct_report(FOUR_ZONE_BRIGHTNESS_HIGH, &colors).expect("four");
        let bytes = report.as_bytes();
        assert_eq!(bytes.len(), 33);
        assert_eq!(
            &bytes[..20],
            &[
                0xCC, 0x16, 0x01, 0x01, 0x02, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 0x00, 0x00,
                0x00
            ]
        );
        assert!(bytes[20..].iter().all(|byte| *byte == 0));
        let mut writer = Capture::<FOUR_ZONE_REPORT_LEN>::default();
        apply_four_zone(&mut writer, FOUR_ZONE_BRIGHTNESS_HIGH, &colors).expect("write");
        assert_eq!(writer.reports, vec![*bytes]);
    }

    #[test]
    fn four_zone_wrong_color_count_does_not_write() {
        for count in [0, 3, 5] {
            let colors = vec![Rgb8::BLACK; count];
            let error = apply_four_zone::<Closed>(&mut Closed, 1, &colors).expect_err("count");
            assert!(matches!(error, ApplyError::ColorCount(_)));
        }
    }

    #[test]
    fn m300_packets_match_mode_layouts_and_checksum() {
        let static_color = [Rgb8::new(0x11, 0x22, 0x33)];
        let report =
            m300_mode_report(M300Mode::Static, M300_MAX_BRIGHTNESS, &static_color).expect("static");
        let bytes = report.as_bytes();
        assert_eq!(bytes.len(), 0x41);
        assert_eq!(bytes[0x00], 0x00);
        assert_eq!(bytes[0x01], 0x25);
        assert_eq!(bytes[0x06], 0x03);
        assert_eq!(bytes[0x07], 0x64);
        assert_eq!(&bytes[0x09..=0x0B], &[0x11, 0x22, 0x33]);
        let sum = bytes[..0x0C]
            .iter()
            .fold(0_u8, |acc, byte| acc.wrapping_add(*byte));
        assert_eq!(bytes[0x40], sum);

        let breathing = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)];
        let breath = m300_mode_report(M300Mode::Breathing, 0x10, &breathing).expect("breath");
        let breath_bytes = breath.as_bytes();
        assert_eq!(breath_bytes[0x06], 0x02);
        assert_eq!(breath_bytes[0x07], 0x64);
        assert_eq!(&breath_bytes[0x0C..=0x11], &[1, 2, 3, 4, 5, 6]);
        assert_eq!(
            breath_bytes[0x40],
            breath_bytes[..0x12]
                .iter()
                .fold(0_u8, |acc, byte| acc.wrapping_add(*byte))
        );

        let off = m300_mode_report(M300Mode::Off, 1, &[]).expect("off");
        assert_eq!(off.as_bytes()[0x06], 0x03);
        assert_eq!(off.as_bytes()[0x40], 0x36);
        let rainbow = m300_mode_report(M300Mode::Rainbow, 1, &[]).expect("rainbow");
        assert_eq!(rainbow.as_bytes()[0x06], 0x01);
        assert_eq!(rainbow.as_bytes()[0x09], 0x0A);

        let mut writer = Capture::<M300_REPORT_LEN>::default();
        apply_m300(
            &mut writer,
            M300Mode::Static,
            M300_MAX_BRIGHTNESS,
            &static_color,
        )
        .expect("write");
        assert_eq!(writer.reports, vec![*bytes]);
    }

    #[test]
    fn m300_wrong_color_count_does_not_write() {
        let error =
            apply_m300::<Closed>(&mut Closed, M300Mode::Static, 1, &[]).expect_err("static");
        assert!(matches!(error, ApplyError::ColorCount(_)));
        let error = apply_m300::<Closed>(&mut Closed, M300Mode::Breathing, 1, &[Rgb8::BLACK])
            .expect_err("breath");
        assert!(matches!(error, ApplyError::ColorCount(_)));
        let error =
            apply_m300::<Closed>(&mut Closed, M300Mode::Off, 1, &[Rgb8::BLACK]).expect_err("off");
        assert!(matches!(error, ApplyError::ColorCount(_)));
    }

    #[test]
    fn k510_mode_packet_is_64_byte_output_report() {
        let color = [Rgb8::new(0x10, 0x20, 0x30)];
        let report = k510_mode_report(
            K510_MODE_NORMAL,
            ModeColorMode::ModeSpecific,
            &color,
            2,
            2,
            MODE_DIRECTION_LEFT,
        )
        .expect("specific");
        let bytes = report.as_bytes();
        assert_eq!(bytes.len(), 64);
        assert_eq!(bytes[0x00], 0x04);
        assert_eq!(bytes[0x03], 0x06);
        assert_eq!(bytes[0x04], 0x38);
        assert_eq!(bytes[0x09], 0x06);
        assert_eq!(bytes[0x0A], 2);
        assert_eq!(bytes[0x0B], 2);
        assert_eq!(bytes[0x0C], 0x01);
        assert_eq!(&bytes[0x0D..=0x10], &[0x00, 0x10, 0x20, 0x30]);
        assert!(bytes[0x11..].iter().all(|byte| *byte == 0));

        let random = k510_mode_report(
            K510_MODE_NORMAL,
            ModeColorMode::Random,
            &[],
            1,
            4,
            MODE_DIRECTION_RIGHT,
        )
        .expect("random");
        assert_eq!(random.as_bytes()[0x0C], 0x00);
        assert_eq!(random.as_bytes()[0x0D], 0x01);
        assert_eq!(random.as_bytes()[0x0E], 0x00);
        let upward =
            k510_mode_report(0x0D, ModeColorMode::None, &[], 0, 0, MODE_DIRECTION_UP).expect("up");
        assert_eq!(upward.as_bytes()[0x0C], 0x01);

        let mut writer = Capture::<K510_REPORT_LEN>::default();
        apply_k510(
            &mut writer,
            K510_MODE_NORMAL,
            ModeColorMode::ModeSpecific,
            &color,
            2,
            2,
            MODE_DIRECTION_LEFT,
        )
        .expect("write");
        assert_eq!(writer.reports, vec![*bytes]);
    }

    #[test]
    fn k510_wrong_color_count_does_not_write() {
        let error = apply_k510::<Closed>(
            &mut Closed,
            K510_MODE_NORMAL,
            ModeColorMode::ModeSpecific,
            &[],
            2,
            2,
            MODE_DIRECTION_LEFT,
        )
        .expect_err("missing");
        assert!(matches!(error, ApplyError::ColorCount(_)));
        let error = apply_k510::<Closed>(
            &mut Closed,
            K510_MODE_NORMAL,
            ModeColorMode::Random,
            &[Rgb8::BLACK],
            2,
            2,
            MODE_DIRECTION_RIGHT,
        )
        .expect_err("extra");
        assert!(matches!(error, ApplyError::ColorCount(_)));
    }
}
