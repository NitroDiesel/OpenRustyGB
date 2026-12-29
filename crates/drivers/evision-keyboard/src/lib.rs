//! `EVision` and Endorfy keyboards.
//!
//! V1 and V2 both send 64-byte HID output reports (`hid_write`, report id `0x04`).
//! This crate does not open HID devices and does not read the responses native
//! code drains with `hid_read`.

#![forbid(unsafe_code)]

pub mod compact;

/// The 75% and WK870 layouts have separate firmware LED maps.
/// Keep these endpoints out of the standard family writer.
pub const DEDICATED_LIGHTING: &[(HidDeviceMatch, &str)] = &[
    (hid_match(EVISION_VID, 0x5055), "EVision Keyboard 320F:5055"),
    (hid_match(EVISION_VID, 0x50F6), "KeebMonkey WK870"),
];

mod layout;
mod protocol;

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, write_exact,
};

pub use layout::{
    ENDORFY_KEY_MAP, ENDORFY_LED_COUNT, ENDORFY_LED_NAMES, ENDORFY_MATRIX, EVISION_KEY_MAP,
    EVISION_LED_COUNT, EVISION_LED_NAMES, EVISION_MATRIX, KEY_MAP_SPAN, V1_COLUMNS, V1_LED_COUNT,
    V1_MATRIX, V1_ROWS, V2_COLUMNS, V2_ROWS,
};
pub use protocol::{
    BRIGHTNESS_MAX, BRIGHTNESS_MIN, CMD_BEGIN, CMD_END, CMD_READ_CAPABILITIES, CMD_READ_CONFIG,
    CMD_SET_PARAMETER, CMD_V1_COLOR, CMD_V2_DYNAMIC, CMD_V2_END_DYNAMIC, Capabilities, MODE_CUSTOM,
    MODE_DIRECT, MODE_SURMOUNT, REPORT_ID, REPORT_LEN, SPEED_FASTEST, SPEED_NORMAL, SPEED_SLOWEST,
    V1_CHUNK, V2_CHUNK, direct_reports, mode_reports, parse_capabilities, v1_direct_reports,
    v2_direct_reports, v2_end_direct_report, v2_refresh_direct_report,
};

pub const SONIX_VID: u16 = 0x0C45;
pub const EVISION_VID: u16 = 0x320F;
pub const SPCGEAR_VID: u16 = 0x3299;
pub const USAGE_PAGE: u16 = 0xFF1C;
pub const INTERFACE: i32 = 1;

pub const PID_SONIX_5004: u16 = 0x5004;
pub const PID_SONIX_5104: u16 = 0x5104;
pub const PID_SONIX_5204: u16 = 0x5204;
pub const PID_SONIX_652F: u16 = 0x652F;
pub const PID_SONIX_7672: u16 = 0x7672;
pub const PID_SONIX_7698: u16 = 0x7698;
pub const PID_SONIX_8520: u16 = 0x8520;
pub const PID_EVISION_5000: u16 = 0x5000;
pub const PID_EVISION_502A: u16 = 0x502A;
pub const PID_EVISION_505B: u16 = 0x505B;
pub const PID_EVISION_5064: u16 = 0x5064;
pub const PID_EVISION_5078: u16 = 0x5078;
pub const PID_EVISION_5084: u16 = 0x5084;
pub const PID_BYGG_CSB_ICL01: u16 = 0x5041;
pub const PID_ENDORFY_OMNIS: u16 = 0x0012;

const fn hid_match(vendor_id: u16, product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id,
        product_id,
        interface_number: Some(INTERFACE),
        usage_page: Some(USAGE_PAGE),
        usage: None,
    }
}

/// `REGISTER_HID_DETECTOR_IP` interface 1, usage page `0xFF1C`, usage any.
pub const MATCH_V1_SONIX_5004: HidDeviceMatch = hid_match(SONIX_VID, PID_SONIX_5004);
pub const MATCH_V1_SONIX_5104: HidDeviceMatch = hid_match(SONIX_VID, PID_SONIX_5104);
pub const MATCH_V1_SONIX_5204: HidDeviceMatch = hid_match(SONIX_VID, PID_SONIX_5204);
pub const MATCH_V1_SONIX_652F: HidDeviceMatch = hid_match(SONIX_VID, PID_SONIX_652F);
pub const MATCH_V1_SONIX_7672: HidDeviceMatch = hid_match(SONIX_VID, PID_SONIX_7672);
pub const MATCH_V1_SONIX_7698: HidDeviceMatch = hid_match(SONIX_VID, PID_SONIX_7698);
pub const MATCH_V1_SONIX_8520: HidDeviceMatch = hid_match(SONIX_VID, PID_SONIX_8520);
pub const MATCH_V1_EVISION_5000: HidDeviceMatch = hid_match(EVISION_VID, PID_EVISION_5000);
pub const MATCH_V1_EVISION_502A: HidDeviceMatch = hid_match(EVISION_VID, PID_EVISION_502A);
pub const MATCH_V1_EVISION_505B: HidDeviceMatch = hid_match(EVISION_VID, PID_EVISION_505B);
pub const MATCH_V1_EVISION_5078: HidDeviceMatch = hid_match(EVISION_VID, PID_EVISION_5078);
pub const MATCH_V1_EVISION_5064: HidDeviceMatch = hid_match(EVISION_VID, PID_EVISION_5064);
pub const MATCH_V1_EVISION_5084: HidDeviceMatch = hid_match(EVISION_VID, PID_EVISION_5084);
pub const MATCH_V2_BYGG_CSB_ICL01: HidDeviceMatch = hid_match(EVISION_VID, PID_BYGG_CSB_ICL01);
pub const MATCH_V2_ENDORFY_OMNIS: HidDeviceMatch = hid_match(SPCGEAR_VID, PID_ENDORFY_OMNIS);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    V1,
    V2Evision,
    V2Endorfy,
}

impl Model {
    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::V1 => V1_LED_COUNT,
            Self::V2Evision => EVISION_LED_COUNT,
            Self::V2Endorfy => ENDORFY_LED_COUNT,
        }
    }

    #[must_use]
    pub const fn v2_layout(self) -> Option<V2Layout> {
        match self {
            Self::V1 => None,
            Self::V2Evision => Some(V2Layout::Evision),
            Self::V2Endorfy => Some(V2Layout::Endorfy),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum V2Layout {
    Evision,
    Endorfy,
}

/// Logical controller on one HID endpoint.
///
/// V2 registers extra logo and edge controllers when `AdditionalZones` is
/// missing or true. Endorfy adds an edge part, not a logo.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Zone {
    Keyboard,
    Logo,
    Edge,
    EndorfyEdge,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub matcher: HidDeviceMatch,
    pub model: Model,
}

const fn detector(name: &'static str, matcher: HidDeviceMatch, model: Model) -> Detector {
    Detector {
        name,
        matcher,
        model,
    }
}

/// One entry per native `REGISTER_HID_DETECTOR_IP` line, in source order.
pub const DETECTORS: [Detector; 16] = [
    detector("EVision Keyboard 0C45:5004", MATCH_V1_SONIX_5004, Model::V1),
    detector("EVision Keyboard 0C45:5104", MATCH_V1_SONIX_5104, Model::V1),
    detector("EVision Keyboard 0C45:5204", MATCH_V1_SONIX_5204, Model::V1),
    detector("EVision Keyboard 0C45:652F", MATCH_V1_SONIX_652F, Model::V1),
    detector("EVision Keyboard 0C45:7672", MATCH_V1_SONIX_7672, Model::V1),
    detector("EVision Keyboard 0C45:7698", MATCH_V1_SONIX_7698, Model::V1),
    detector("EVision Keyboard 0C45:8520", MATCH_V1_SONIX_8520, Model::V1),
    detector(
        "EVision Keyboard 320F:5000",
        MATCH_V1_EVISION_5000,
        Model::V1,
    ),
    detector(
        "EVision Keyboard 320F:502A",
        MATCH_V1_EVISION_502A,
        Model::V1,
    ),
    detector(
        "EVision Keyboard 320F:505B",
        MATCH_V1_EVISION_505B,
        Model::V1,
    ),
    detector(
        "EVision Keyboard 320F:5078",
        MATCH_V1_EVISION_5078,
        Model::V1,
    ),
    detector(
        "EVision Keyboard 320F:5064",
        MATCH_V1_EVISION_5064,
        Model::V1,
    ),
    detector(
        "EVision Keyboard 320F:5084",
        MATCH_V1_EVISION_5084,
        Model::V1,
    ),
    detector(
        "EVision Keyboard 320F:5041",
        MATCH_V2_BYGG_CSB_ICL01,
        Model::V2Evision,
    ),
    detector("Endorfy Omnis", MATCH_V2_ENDORFY_OMNIS, Model::V2Endorfy),
    detector(
        "EVision Keyboard 0C45:8513",
        hid_match(SONIX_VID, 0x8513),
        Model::V1,
    ),
];

/// Native settings default. Missing `AdditionalZones` is treated as enabled.
pub const ADDITIONAL_ZONES_DEFAULT: bool = true;

const V1_ZONES: [Zone; 1] = [Zone::Keyboard];
const EVISION_ZONES: [Zone; 3] = [Zone::Keyboard, Zone::Logo, Zone::Edge];
const ENDORFY_ZONES: [Zone; 2] = [Zone::Keyboard, Zone::EndorfyEdge];

#[must_use]
pub const fn exposed_zones(model: Model, additional_zones: bool) -> &'static [Zone] {
    if !additional_zones {
        return &V1_ZONES;
    }
    match model {
        Model::V1 => &V1_ZONES,
        Model::V2Evision => &EVISION_ZONES,
        Model::V2Endorfy => &ENDORFY_ZONES,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeUpdate {
    /// Native `mode.value`. V2 custom stores the color-set in bits 8..16.
    pub mode: u32,
    pub brightness: u8,
    pub speed: u8,
    /// `OpenRGB` direction byte. V2 inverts bit 0 before it hits the wire. V1 does not.
    pub direction: u8,
    pub random: bool,
    pub color: Rgb8,
    /// Profile index `0..=2` from the V2 config read. Ignored for V1 and for V2 direct.
    pub profile: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    ColorCount { expected: usize, actual: usize },
    MapSize { minimum: u8, actual: u8 },
    Profile(u8),
    Zone { model: Model, zone: Zone },
    Length { len: usize },
}

impl fmt::Display for ReportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => {
                write!(formatter, "expected {expected} colors, got {actual}")
            }
            Self::MapSize { minimum, actual } => write!(
                formatter,
                "V2 map size {actual} is below the layout span {minimum}"
            ),
            Self::Profile(profile) => {
                write!(formatter, "V2 profile {profile} is outside 0..=2")
            }
            Self::Zone { model, zone } => {
                write!(formatter, "{zone:?} is not valid for {model:?}")
            }
            Self::Length { len } => write!(formatter, "report field does not fit: {len}"),
        }
    }
}

impl std::error::Error for ReportError {}

#[derive(Debug)]
pub enum WriteError<E> {
    Report(ReportError),
    Transport(ExactWriteError<E>),
}

impl<E: fmt::Display> fmt::Display for WriteError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(formatter, "{error}"),
            Self::Transport(error) => write!(formatter, "EVision output report failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for WriteError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Report(error) => Some(error),
            Self::Transport(error) => Some(error),
        }
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    DETECTORS
        .iter()
        .find(|detector| detector.matcher.matches(endpoint))
        .map(|detector| detector.model)
}

fn write_reports<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    reports: &[OutputReport<REPORT_LEN>],
) -> Result<(), WriteError<W::Error>> {
    for report in reports {
        write_exact(writer, report).map_err(WriteError::Transport)?;
    }
    Ok(())
}

/// Sends `DeviceUpdateLEDs`.
///
/// V1 chunks 126 RGB triples at 54 bytes. V2 scatters the layout's LEDs through
/// the key map into a span-sized buffer and chunks at 56 bytes. Neither path
/// sends a mode packet. Logo and edge zones are not direct.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the color count is wrong.
pub fn apply_direct<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    model: Model,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let reports = direct_reports(model, colors).map_err(WriteError::Report)?;
    write_reports(writer, &reports)
}

/// V2 direct with an explicit capabilities `map_size` (byte 5).
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the color count or map
/// size is rejected.
pub fn apply_direct_mapped<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    v2_layout: V2Layout,
    colors: &[Rgb8],
    map_size: u8,
) -> Result<(), WriteError<W::Error>> {
    let reports =
        v2_direct_reports(v2_layout, colors, Some(map_size)).map_err(WriteError::Report)?;
    write_reports(writer, &reports)
}

/// Sends `DeviceUpdateMode`.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the zone or profile is rejected.
pub fn apply_mode<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    model: Model,
    zone: Zone,
    update: ModeUpdate,
) -> Result<(), WriteError<W::Error>> {
    let reports = mode_reports(model, zone, update).map_err(WriteError::Report)?;
    write_reports(writer, &reports)
}

type ModeSpec = (&'static str, u32, ModeColorMode, bool, bool);

const V1_MODES: [ModeSpec; 17] = [
    ("Custom", 0x14, ModeColorMode::PerLed, false, true),
    ("Color Wave", 0x02, ModeColorMode::ModeSpecific, true, true),
    (
        "Color Wave (Short)",
        0x01,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    ("Color Wheel", 0x03, ModeColorMode::ModeSpecific, true, true),
    ("Spectrum Cycle", 0x04, ModeColorMode::None, true, true),
    ("Breathing", 0x05, ModeColorMode::ModeSpecific, true, true),
    ("Hurricane", 0x0D, ModeColorMode::ModeSpecific, true, true),
    ("Accumulate", 0x0E, ModeColorMode::ModeSpecific, true, true),
    ("Starlight", 0x0A, ModeColorMode::ModeSpecific, true, true),
    ("Visor", 0x10, ModeColorMode::ModeSpecific, false, true),
    ("Static", 0x06, ModeColorMode::ModeSpecific, false, true),
    ("Rainbow Circle", 0x12, ModeColorMode::Random, false, true),
    (
        "Vertical Rainbow",
        0x0C,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    ("Blooming", 0x0B, ModeColorMode::Random, true, true),
    ("Reactive", 0x07, ModeColorMode::ModeSpecific, true, true),
    (
        "Reactive Ripple",
        0x08,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Reactive Line",
        0x09,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
];

const V2_KEYBOARD_MODES: [ModeSpec; 19] = [
    ("Direct", 0xFF, ModeColorMode::PerLed, false, false),
    ("Color Wave short", 0x01, ModeColorMode::Random, true, true),
    ("Color Wave long", 0x02, ModeColorMode::Random, true, true),
    ("Color Wheel", 0x03, ModeColorMode::Random, true, true),
    ("Spectrum Cycle", 0x04, ModeColorMode::None, true, true),
    ("Breathing", 0x05, ModeColorMode::Random, true, true),
    ("Static", 0x06, ModeColorMode::Random, false, true),
    ("Reactive", 0x07, ModeColorMode::Random, true, true),
    ("Reactive Ripple", 0x08, ModeColorMode::Random, true, true),
    ("Reactive Line", 0x09, ModeColorMode::Random, true, true),
    ("Starlight", 0x0A, ModeColorMode::Random, true, true),
    ("Blooming", 0x0B, ModeColorMode::None, true, true),
    (
        "Rainbow Wave vertical",
        0x0C,
        ModeColorMode::None,
        true,
        true,
    ),
    ("Hurricane", 0x0D, ModeColorMode::Random, true, true),
    ("Accumulate", 0x0E, ModeColorMode::Random, true, true),
    ("Starlight slow", 0x0F, ModeColorMode::Random, true, true),
    ("Visor", 0x10, ModeColorMode::Random, true, true),
    ("Surmount", 0x11, ModeColorMode::ModeSpecific, false, true),
    ("Rainbow Circle", 0x12, ModeColorMode::None, false, true),
];

const LOGO_MODES: [ModeSpec; 6] = [
    ("Color Wave", 0x00, ModeColorMode::Random, true, true),
    ("Breathing", 0x01, ModeColorMode::Random, true, true),
    ("Yoyo", 0x02, ModeColorMode::Random, true, true),
    ("Blink", 0x03, ModeColorMode::Random, true, true),
    ("Static", 0x04, ModeColorMode::Random, false, true),
    ("Off", 0x05, ModeColorMode::None, false, false),
];

const ENDORFY_EDGE_MODES: [ModeSpec; 6] = [
    ("Freeze", 0x00, ModeColorMode::None, false, false),
    ("Color Wave", 0x01, ModeColorMode::None, false, false),
    ("Spectrum Cycle", 0x02, ModeColorMode::None, false, false),
    ("Breathing", 0x03, ModeColorMode::None, false, false),
    ("Static", 0x04, ModeColorMode::None, false, false),
    ("Off", 0x05, ModeColorMode::None, false, false),
];

fn speed_range() -> SpeedRange {
    SpeedRange {
        min: u32::from(SPEED_SLOWEST),
        max: u32::from(SPEED_FASTEST),
        current: u32::from(SPEED_NORMAL),
    }
}

fn brightness_range() -> BrightnessRange {
    BrightnessRange {
        min: BRIGHTNESS_MIN,
        max: BRIGHTNESS_MAX,
        current: BRIGHTNESS_MAX,
    }
}

fn mode_from_spec(spec: ModeSpec) -> ModeDescription {
    let (name, value, color_mode, has_speed, has_brightness) = spec;
    ModeDescription {
        name: name.to_owned(),
        value,
        color_mode,
        speed: has_speed.then(speed_range),
        brightness: has_brightness.then(brightness_range),
    }
}

fn modes_from(specs: &[ModeSpec]) -> Vec<ModeDescription> {
    specs.iter().copied().map(mode_from_spec).collect()
}

fn v2_keyboard_modes() -> Vec<ModeDescription> {
    let mut modes = modes_from(&V2_KEYBOARD_MODES);
    for slot in 0..10u32 {
        let mut mode = mode_from_spec((
            "Custom",
            u32::from(MODE_CUSTOM) | (slot << 8),
            ModeColorMode::PerLed,
            false,
            true,
        ));
        mode.name = format!("Custom {}", slot + 1);
        modes.push(mode);
    }
    modes
}

fn zone_modes(model: Model, zone: Zone) -> Vec<ModeDescription> {
    match zone {
        Zone::Keyboard if model == Model::V1 => modes_from(&V1_MODES),
        Zone::Keyboard => v2_keyboard_modes(),
        Zone::Logo | Zone::Edge => modes_from(&LOGO_MODES),
        Zone::EndorfyEdge => modes_from(&ENDORFY_EDGE_MODES),
    }
}

fn zone_capabilities(model: Model, zone: Zone) -> ControllerCapabilities {
    let effects = ControllerCapabilities::EFFECTS;
    let bright = ControllerCapabilities::BRIGHTNESS;
    let per_led = ControllerCapabilities::PER_LED_COLOR;
    let direct = ControllerCapabilities::DIRECT_COLOR;
    match (model, zone) {
        (Model::V1, Zone::Keyboard) => per_led.union(effects).union(bright),
        (_, Zone::Keyboard) => direct.union(per_led).union(effects).union(bright),
        (_, Zone::EndorfyEdge) => effects,
        (_, Zone::Logo | Zone::Edge) => effects.union(bright),
    }
}

fn controller_name(detector: &Detector, zone: Zone) -> String {
    match zone {
        Zone::Logo => format!("{} Logo", detector.name),
        Zone::Edge => format!("{} Edge", detector.name),
        Zone::Keyboard | Zone::EndorfyEdge => detector.name.to_owned(),
    }
}

fn led_names_for(model: Model) -> Vec<String> {
    match model.v2_layout() {
        Some(v2_layout) => layout::led_names(v2_layout)
            .iter()
            .map(|name| (*name).to_owned())
            .collect(),
        None => (0..V1_LED_COUNT)
            .map(|index| format!("Keyboard LED {index}"))
            .collect(),
    }
}

#[must_use]
pub fn description(detector: &Detector, zone: Zone) -> Option<ControllerDescription> {
    if !exposed_zones(detector.model, true).contains(&zone) {
        return None;
    }
    Some(ControllerDescription {
        name: controller_name(detector, zone),
        vendor: "Evision".to_owned(),
        description: "EVision Keyboard Device".to_owned(),
        device_type: DeviceType::Keyboard,
        modes: zone_modes(detector.model, zone),
        zone_names: vec!["Keyboard".to_owned()],
        led_names: led_names_for(detector.model),
        capabilities: zone_capabilities(detector.model, zone),
    })
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct Capture {
        reports: Vec<[u8; REPORT_LEN]>,
    }

    impl OutputWriter<REPORT_LEN> for Capture {
        type Error = Infallible;

        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(REPORT_LEN)
        }
    }

    fn endpoint(
        vendor: u16,
        product: u16,
        interface: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"evision-test"[..]),
            vendor,
            product,
            interface,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    fn colors(count: usize, first: Rgb8) -> Vec<Rgb8> {
        let mut leds = vec![Rgb8::BLACK; count];
        if let Some(slot) = leds.first_mut() {
            *slot = first;
        }
        leds
    }

    fn sample_mode(mode: u32) -> ModeUpdate {
        ModeUpdate {
            mode,
            brightness: BRIGHTNESS_MAX,
            speed: SPEED_NORMAL,
            direction: 0,
            random: false,
            color: Rgb8::new(0x10, 0x20, 0x30),
            profile: 0,
        }
    }

    #[test]
    fn matchers_cover_every_registered_id_and_reject_near_misses() {
        assert_eq!(DETECTORS.len(), 16);
        assert!(exposed_zones(Model::V2Evision, ADDITIONAL_ZONES_DEFAULT).len() > 1);
        for detector in &DETECTORS {
            let hit = endpoint(
                detector.matcher.vendor_id,
                detector.matcher.product_id,
                INTERFACE,
                USAGE_PAGE,
                0x1234,
            );
            assert_eq!(match_model(&hit), Some(detector.model));
            assert!(matches(&hit));
            assert_eq!(
                match_model(&endpoint(
                    detector.matcher.vendor_id,
                    detector.matcher.product_id,
                    0,
                    USAGE_PAGE,
                    0,
                )),
                None
            );
            assert_eq!(
                match_model(&endpoint(
                    detector.matcher.vendor_id,
                    detector.matcher.product_id,
                    INTERFACE,
                    0xFF00,
                    0,
                )),
                None
            );
        }
        assert_eq!(
            match_model(&endpoint(
                EVISION_VID,
                PID_SONIX_5004,
                INTERFACE,
                USAGE_PAGE,
                0
            )),
            None
        );
        assert_eq!(
            match_model(&endpoint(
                SONIX_VID,
                PID_BYGG_CSB_ICL01,
                INTERFACE,
                USAGE_PAGE,
                0
            )),
            None
        );
        assert_eq!(
            match_model(&endpoint(
                EVISION_VID,
                PID_ENDORFY_OMNIS,
                INTERFACE,
                USAGE_PAGE,
                0
            )),
            None
        );
        assert_eq!(
            match_model(&endpoint(
                SPCGEAR_VID,
                PID_ENDORFY_OMNIS,
                INTERFACE,
                USAGE_PAGE,
                0
            )),
            Some(Model::V2Endorfy)
        );
        assert_eq!(
            match_model(&endpoint(
                EVISION_VID,
                PID_BYGG_CSB_ICL01,
                INTERFACE,
                USAGE_PAGE,
                0
            )),
            Some(Model::V2Evision)
        );
        assert_eq!(
            exposed_zones(Model::V2Evision, true),
            &[Zone::Keyboard, Zone::Logo, Zone::Edge]
        );
        assert_eq!(exposed_zones(Model::V2Evision, false), &[Zone::Keyboard]);
        assert_eq!(
            exposed_zones(Model::V2Endorfy, true),
            &[Zone::Keyboard, Zone::EndorfyEdge]
        );
        assert_eq!(exposed_zones(Model::V1, true), &[Zone::Keyboard]);
    }

    #[test]
    fn v1_direct_packets_match_native_chunks_and_signed_checksum() {
        let mut writer = Capture::default();
        apply_direct(
            &mut writer,
            Model::V1,
            &colors(V1_LED_COUNT, Rgb8::new(0xFF, 0, 0)),
        )
        .unwrap();
        assert_eq!(writer.reports.len(), 7);
        let first = writer.reports[0];
        assert_eq!(
            &first[..11],
            &[
                0x04, 0x46, 0x00, 0x11, 0x36, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00
            ]
        );
        let last = writer.reports[6];
        assert_eq!(
            &last[..8],
            &[0x04, 0x8C, 0x00, 0x11, 0x36, 0x44, 0x01, 0x00]
        );
        for (index, report) in writer.reports.iter().enumerate() {
            let offset = u16::from_le_bytes([report[5], report[6]]);
            assert_eq!(offset, u16::try_from(index * V1_CHUNK).unwrap());
            assert_eq!(report[4], u8::try_from(V1_CHUNK).unwrap());
        }

        let black = v1_direct_reports(&vec![Rgb8::BLACK; V1_LED_COUNT]).unwrap();
        assert_eq!(
            &black[0].as_bytes()[..8],
            &[0x04, 0x47, 0x00, 0x11, 0x36, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn v1_rejects_a_short_color_list_before_write() {
        let mut writer = Capture::default();
        let error = apply_direct(&mut writer, Model::V1, &colors(125, Rgb8::BLACK)).unwrap_err();
        assert!(matches!(
            error,
            WriteError::Report(ReportError::ColorCount {
                expected: V1_LED_COUNT,
                actual: 125
            })
        ));
        assert_eq!(writer.reports.len(), 0);
    }

    #[test]
    fn v1_mode_packet_matches_send_keyboard_mode_ex() {
        let mut writer = Capture::default();
        apply_mode(
            &mut writer,
            Model::V1,
            Zone::Keyboard,
            sample_mode(u32::from(MODE_CUSTOM)),
        )
        .unwrap();
        assert_eq!(writer.reports.len(), 1);
        assert_eq!(
            &writer.reports[0][..16],
            &[
                0x04, 0x89, 0x00, 0x06, 0x08, 0x00, 0x00, 0x00, 0x14, 0x04, 0x03, 0x00, 0x00, 0x10,
                0x20, 0x30
            ]
        );
    }

    #[test]
    fn v2_direct_places_colors_through_the_key_map() {
        let mut evision = colors(EVISION_LED_COUNT, Rgb8::new(1, 2, 3));
        evision[1] = Rgb8::new(4, 5, 6);
        let mut writer = Capture::default();
        apply_direct(&mut writer, Model::V2Evision, &evision).unwrap();
        assert_eq!(writer.reports.len(), 7);
        let first = writer.reports[0];
        assert_eq!(
            &first[..11],
            &[
                0x04, 0x5F, 0x00, 0x12, 0x38, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03
            ]
        );
        assert_eq!(&first[44..47], &[4, 5, 6]);
        let last = writer.reports[6];
        assert_eq!(
            &last[..8],
            &[0x04, 0x8A, 0x00, 0x12, 0x27, 0x50, 0x01, 0x00]
        );

        let mut endorfy = colors(ENDORFY_LED_COUNT, Rgb8::new(1, 2, 3));
        endorfy[1] = Rgb8::new(4, 5, 6);
        let reports = v2_direct_reports(V2Layout::Endorfy, &endorfy, None).unwrap();
        assert_eq!(&reports[0].as_bytes()[14..17], &[4, 5, 6]);
        assert_eq!(&reports[0].as_bytes()[44..47], &[0, 0, 0]);
    }

    #[test]
    fn v2_rejects_bad_color_counts_and_short_maps_before_write() {
        let mut writer = Capture::default();
        let error = apply_direct(
            &mut writer,
            Model::V2Evision,
            &colors(ENDORFY_LED_COUNT, Rgb8::BLACK),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            WriteError::Report(ReportError::ColorCount {
                expected: EVISION_LED_COUNT,
                actual: ENDORFY_LED_COUNT
            })
        ));
        assert_eq!(writer.reports.len(), 0);

        let error = apply_direct_mapped(
            &mut writer,
            V2Layout::Evision,
            &colors(EVISION_LED_COUNT, Rgb8::BLACK),
            KEY_MAP_SPAN - 1,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            WriteError::Report(ReportError::MapSize {
                minimum: KEY_MAP_SPAN,
                actual: 124
            })
        ));
        assert_eq!(writer.reports.len(), 0);
    }

    #[test]
    fn v2_mode_packets_differ_by_zone_and_direct_is_silent() {
        let mut writer = Capture::default();
        apply_mode(
            &mut writer,
            Model::V2Evision,
            Zone::Keyboard,
            sample_mode(u32::from(MODE_DIRECT)),
        )
        .unwrap();
        assert_eq!(writer.reports.len(), 0);

        apply_mode(
            &mut writer,
            Model::V2Evision,
            Zone::Keyboard,
            sample_mode(0x06),
        )
        .unwrap();
        assert_eq!(writer.reports.len(), 3);
        assert_eq!(
            &writer.reports[0][..8],
            &[0x04, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            &writer.reports[1][..16],
            &[
                0x04, 0x87, 0x00, 0x06, 0x12, 0x01, 0x00, 0x00, 0x06, 0x04, 0x03, 0x01, 0x00, 0x10,
                0x20, 0x30
            ]
        );
        assert_eq!(&writer.reports[2][..4], &[0x04, 0x02, 0x00, 0x02]);

        writer.reports.clear();
        apply_mode(&mut writer, Model::V2Evision, Zone::Edge, sample_mode(0x04)).unwrap();
        assert_eq!(writer.reports[1][4], 7);
        assert_eq!(writer.reports[1][5], 0x25);
        assert_eq!(
            &writer.reports[1][8..15],
            &[0x04, 0x04, 0x03, 0x01, 0x00, 0x10, 0x20]
        );
        assert_eq!(writer.reports[1][1], 0x6E);

        writer.reports.clear();
        apply_mode(&mut writer, Model::V2Evision, Zone::Logo, sample_mode(0x04)).unwrap();
        assert_eq!(writer.reports[1][4], 10);
        assert_eq!(writer.reports[1][5], 0x1B);
        assert_eq!(writer.reports[1][1], 0x97);
        assert_eq!(writer.reports[1][15], 0x30);

        writer.reports.clear();
        let mut custom = sample_mode(u32::from(MODE_CUSTOM) | (3 << 8));
        custom.profile = 1;
        apply_mode(&mut writer, Model::V2Endorfy, Zone::Keyboard, custom).unwrap();
        assert_eq!(writer.reports.len(), 4);
        assert_eq!(writer.reports[1][5], 0x41);
        assert_eq!(
            &writer.reports[2][..9],
            &[0x04, 0x64, 0x00, 0x06, 0x01, 0x5A, 0x00, 0x00, 0x03]
        );
    }

    #[test]
    fn v2_surmount_ledmode_follows_hue_buckets() {
        let mut red = sample_mode(u32::from(MODE_SURMOUNT));
        red.color = Rgb8::new(255, 0, 0);
        let reports = mode_reports(Model::V2Evision, Zone::Keyboard, red).unwrap();
        assert_eq!(reports[1].as_bytes()[25], 0);

        let mut cyan = sample_mode(u32::from(MODE_SURMOUNT));
        cyan.color = Rgb8::new(0, 255, 255);
        let reports = mode_reports(Model::V2Evision, Zone::Keyboard, cyan).unwrap();
        assert_eq!(reports[1].as_bytes()[25], 3);

        let mut black = sample_mode(u32::from(MODE_SURMOUNT));
        black.color = Rgb8::BLACK;
        let reports = mode_reports(Model::V2Evision, Zone::Keyboard, black).unwrap();
        assert_eq!(reports[1].as_bytes()[25], 0);
    }

    #[test]
    fn invalid_zone_and_profile_are_rejected_before_write() {
        let mut writer = Capture::default();
        let error = apply_mode(&mut writer, Model::V1, Zone::Logo, sample_mode(0x06)).unwrap_err();
        assert!(matches!(
            error,
            WriteError::Report(ReportError::Zone { .. })
        ));
        assert_eq!(writer.reports.len(), 0);

        let mut update = sample_mode(0x06);
        update.profile = 3;
        let error = apply_mode(&mut writer, Model::V2Evision, Zone::Logo, update).unwrap_err();
        assert!(matches!(error, WriteError::Report(ReportError::Profile(3))));
        assert_eq!(writer.reports.len(), 0);

        apply_mode(
            &mut writer,
            Model::V2Evision,
            Zone::Keyboard,
            sample_mode(u32::from(MODE_DIRECT)),
        )
        .unwrap();
        assert_eq!(writer.reports.len(), 0);
    }

    #[test]
    fn refresh_and_end_direct_packets_match_native_bytes() {
        let refresh = v2_refresh_direct_report().unwrap();
        assert_eq!(
            &refresh.as_bytes()[..8],
            &[0x04, 0x25, 0x00, 0x12, 0x01, 0x12, 0x00, 0x00]
        );
        let end = v2_end_direct_report().unwrap();
        assert_eq!(
            &end.as_bytes()[..8],
            &[0x04, 0x13, 0x00, 0x13, 0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn descriptions_follow_native_mode_lists_and_zone_names() {
        let v1 = description(&DETECTORS[0], Zone::Keyboard).unwrap();
        assert_eq!(v1.modes.len(), 17);
        assert_eq!(v1.led_names.len(), V1_LED_COUNT);
        assert_eq!(v1.led_names[0], "Keyboard LED 0");
        assert!(
            !v1.capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        assert_eq!(v1.vendor, "Evision");

        let v2 = DETECTORS
            .iter()
            .find(|detector| detector.model == Model::V2Evision)
            .unwrap();
        let keyboard = description(v2, Zone::Keyboard).unwrap();
        assert_eq!(keyboard.modes.len(), 29);
        assert_eq!(keyboard.modes[0].value, u32::from(MODE_DIRECT));
        assert_eq!(keyboard.modes[28].name, "Custom 10");
        assert_eq!(keyboard.modes[28].value, u32::from(MODE_CUSTOM) | (9 << 8));
        assert!(
            keyboard
                .capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        assert_eq!(keyboard.led_names[0], "Key: Escape");
        assert_eq!(keyboard.led_names.len(), EVISION_LED_COUNT);

        let logo = description(v2, Zone::Logo).unwrap();
        assert_eq!(logo.name, "EVision Keyboard 320F:5041 Logo");
        assert_eq!(logo.modes.len(), 6);
        assert!(
            logo.capabilities
                .contains(ControllerCapabilities::BRIGHTNESS)
        );
        assert!(
            !logo
                .capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );

        let endorfy = DETECTORS
            .iter()
            .find(|d| d.model == Model::V2Endorfy)
            .unwrap();
        let edge = description(endorfy, Zone::EndorfyEdge).unwrap();
        assert_eq!(edge.name, "Endorfy Omnis");
        assert_eq!(edge.modes.len(), 6);
        assert!(
            !edge
                .capabilities
                .contains(ControllerCapabilities::BRIGHTNESS)
        );
        assert_eq!(edge.led_names.len(), ENDORFY_LED_COUNT);
        assert!(description(endorfy, Zone::Logo).is_none());
        assert!(description(&DETECTORS[0], Zone::Edge).is_none());
    }
}
