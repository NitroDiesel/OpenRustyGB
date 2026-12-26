//! Wooting keyboard direct-lighting driver.
//!
//! The matcher, zone map, and packet builders follow the native `OpenRGB`
//! controller. This crate does not open HID devices.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::HidEndpointInfo;

mod matrix;
mod protocol;

pub use matrix::{PWM_MEM_MAP, V1_KEY_CODES};
pub use protocol::{
    COLOR_INIT_COMMAND, COLOR_INIT_DELAY, COMMAND_LEN, FRAMEBUFFER_LEN, PwmOffsetError,
    RAW_COLORS_REPORT, RESET_ALL_COMMAND, RGB_COLUMNS, RGB_ROWS, ReportEncodeError,
    SINGLE_COLOR_COMMAND, SINGLE_RESET_COMMAND, V1_KEY_CODE_LIMIT, V1_ONE_KEY_CODE_LIMIT,
    V1_RAW_BUFFER_LEN, V1_REPORT_LEN, V1_TWO_KEY_CODE_LIMIT, V1EncodeError, V2_REPORT_LEN,
    V2_UNUSED_KEY, V3_REPORT_ID, V3_REPORT_LEN, crc16_ccitt, feature_report, rgb565,
    truncated_v1_led_index, v1_direct_reports, v1_direct_reports_with_limit, v2_direct_report,
    v3_direct_report,
};

pub const OLD_VID: u16 = 0x03EB;
pub const NEW_VID: u16 = 0x31E3;
pub const CONFIG_USAGE_PAGE_V2: u16 = 0x1337;
pub const CONFIG_USAGE_PAGE_V3: u16 = 0xFF55;

pub const ONE_LEGACY_PID: u16 = 0xFF01;
pub const TWO_LEGACY_PID: u16 = 0xFF02;
pub const ONE_PID: u16 = 0x1100;
pub const TWO_PID: u16 = 0x1200;
pub const TWO_LE_PID: u16 = 0x1210;
pub const TWO_HE_PID: u16 = 0x1220;
pub const TWO_HE_ARM_PID: u16 = 0x1230;
pub const SIXTY_HE_PID: u16 = 0x1300;
pub const SIXTY_HE_ARM_PID: u16 = 0x1310;
pub const SIXTY_HE_PLUS_PID: u16 = 0x1320;
pub const SIXTY_HE_V2_PID: u16 = 0x1340;
pub const EIGHTY_HE_PID: u16 = 0x1400;
pub const UWU_RGB_PID: u16 = 0x1510;

pub const ONE_RGB_COLUMNS: usize = 17;
pub const TWO_RGB_COLUMNS: usize = 21;
pub const SIXTY_RGB_COLUMNS: usize = 14;
pub const THREE_PAD_RGB_COLUMNS: usize = 7;
pub const DIRECT_MODE_VALUE: u32 = 0xFFFF;

/// Native `NA` matrix sentinel before it is remapped to an LED-vector index.
pub const MATRIX_UNUSED: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum GamepadEmulation {
    /// Native `XINP_PID`: `pid | 0x0000`.
    XboxInput = 0x0000,
    /// Native `DINP_PID`: `pid | 0x0001`.
    DirectInput = 0x0001,
    /// Native `NONE_PID`: `pid | 0x0002`.
    Disabled = 0x0002,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum WootingLayout {
    Tkl = 0,
    Full = 1,
    SixtyPercent = 2,
    ThreePad = 3,
    EightyPercent = 4,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WootingProtocol {
    /// Legacy Atmel VID on usage page `0x1337`.
    V1,
    /// Usage page `0x1337` on every other accepted device.
    V2,
    /// Usage page `0xFF55`.
    V3,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegisteredDetector {
    pub name: &'static str,
    pub vendor_id: u16,
    pub product_id: u16,
    /// `None` is native `HID_USAGE_PAGE_ANY`. Interface and usage are never filtered.
    pub usage_page: Option<u16>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Claim {
    pub name: &'static str,
    pub protocol: WootingProtocol,
    pub layout: WootingLayout,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Led {
    pub name: &'static str,
    /// Native `led.value`: index into the 6×21 direct framebuffer.
    pub value: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HardwareMatrix {
    pub rows: usize,
    pub columns: usize,
    /// `None` is native `NA` (`0xFFFFFFFF`). `Some` is the full-layout hardware index.
    pub cells: &'static [Option<u16>],
    pub names: &'static [&'static str],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZoneMap {
    pub rows: usize,
    pub columns: usize,
    /// `None` is native `NA`. `Some` indexes [`ZoneMap::leds`].
    pub cells: Vec<Option<u16>>,
    pub leds: Vec<Led>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorCountError {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for ColorCountError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "expected {} LED colors, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for ColorCountError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FramebufferError {
    ColorCount(ColorCountError),
    HardwareIndex(u16),
}

impl fmt::Display for FramebufferError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::HardwareIndex(index) => {
                write!(
                    formatter,
                    "hardware index {index} is outside the {FRAMEBUFFER_LEN}-color framebuffer"
                )
            }
        }
    }
}

impl std::error::Error for FramebufferError {}

const MODERN_MODELS: [(&str, u16); 11] = [
    ("Wooting One", ONE_PID),
    ("Wooting Two", TWO_PID),
    ("Wooting Two Lekker Edition", TWO_LE_PID),
    ("Wooting Two HE", TWO_HE_PID),
    ("Wooting Two HE (ARM)", TWO_HE_ARM_PID),
    ("Wooting 60HE", SIXTY_HE_PID),
    ("Wooting 60HE (ARM)", SIXTY_HE_ARM_PID),
    ("Wooting 60HE+", SIXTY_HE_PLUS_PID),
    ("Wooting 60HEv2", SIXTY_HE_V2_PID),
    ("Wooting 80HE", EIGHTY_HE_PID),
    ("Wooting UwU RGB", UWU_RGB_PID),
];

const DETECTOR_COUNT: usize = 2 + MODERN_MODELS.len() * 3;

/// Native registration order: legacy pages, then each model as none, Xbox, `DirectInput`.
#[must_use]
pub const fn registered_detectors() -> [RegisteredDetector; DETECTOR_COUNT] {
    let mut detectors = [RegisteredDetector {
        name: "",
        vendor_id: 0,
        product_id: 0,
        usage_page: None,
    }; DETECTOR_COUNT];
    detectors[0] = RegisteredDetector {
        name: "Wooting One (Legacy)",
        vendor_id: OLD_VID,
        product_id: ONE_LEGACY_PID,
        usage_page: Some(CONFIG_USAGE_PAGE_V2),
    };
    detectors[1] = RegisteredDetector {
        name: "Wooting Two (Legacy)",
        vendor_id: OLD_VID,
        product_id: TWO_LEGACY_PID,
        usage_page: Some(CONFIG_USAGE_PAGE_V2),
    };
    let mut slot = 2;
    let mut model = 0;
    while model < MODERN_MODELS.len() {
        let (name, base) = MODERN_MODELS[model];
        detectors[slot] = modern_detector(name, base, GamepadEmulation::Disabled);
        slot += 1;
        detectors[slot] = modern_detector(name, base, GamepadEmulation::XboxInput);
        slot += 1;
        detectors[slot] = modern_detector(name, base, GamepadEmulation::DirectInput);
        slot += 1;
        model += 1;
    }
    detectors
}

const fn modern_detector(
    name: &'static str,
    base: u16,
    emulation: GamepadEmulation,
) -> RegisteredDetector {
    RegisteredDetector {
        name,
        vendor_id: NEW_VID,
        product_id: emulation_pid(base, emulation),
        usage_page: None,
    }
}

/// Native `XINP_PID` / `DINP_PID` / `NONE_PID` bitwise OR.
#[must_use]
pub const fn emulation_pid(base: u16, emulation: GamepadEmulation) -> u16 {
    base | emulation_bits(emulation)
}

const fn emulation_bits(emulation: GamepadEmulation) -> u16 {
    match emulation {
        GamepadEmulation::XboxInput => 0x0000,
        GamepadEmulation::DirectInput => 0x0001,
        GamepadEmulation::Disabled => 0x0002,
    }
}

/// Layout chosen by `DetectWootingControllers` from the product id alone.
///
/// The native `switch (pid & 0xFFF0)` also lists `0xFF01` and `0xFF02`, but a
/// masked id cannot equal either value. Those legacy ids are handled above.
#[must_use]
#[allow(clippy::match_same_arms)] // Named full-size PIDs share the native default arm.
pub const fn layout_from_pid(product_id: u16) -> WootingLayout {
    if product_id == ONE_LEGACY_PID {
        WootingLayout::Tkl
    } else if product_id == TWO_LEGACY_PID {
        WootingLayout::Full
    } else {
        match product_id & 0xFFF0 {
            ONE_PID => WootingLayout::Tkl,
            TWO_PID | TWO_LE_PID | TWO_HE_PID | TWO_HE_ARM_PID => WootingLayout::Full,
            SIXTY_HE_PID | SIXTY_HE_ARM_PID | SIXTY_HE_PLUS_PID | SIXTY_HE_V2_PID => {
                WootingLayout::SixtyPercent
            }
            EIGHTY_HE_PID => WootingLayout::EightyPercent,
            UWU_RGB_PID => WootingLayout::ThreePad,
            _ => WootingLayout::Full,
        }
    }
}

/// Protocol chosen after `hid_open_path` succeeds.
#[must_use]
pub const fn protocol_after_open(vendor_id: u16, usage_page: u16) -> Option<WootingProtocol> {
    if vendor_id == OLD_VID && usage_page == CONFIG_USAGE_PAGE_V2 {
        Some(WootingProtocol::V1)
    } else if usage_page == CONFIG_USAGE_PAGE_V2 {
        Some(WootingProtocol::V2)
    } else if usage_page == CONFIG_USAGE_PAGE_V3 {
        Some(WootingProtocol::V3)
    } else {
        None
    }
}

/// Endpoint that a registered detector would accept and the callback would keep.
#[must_use]
pub fn claim(endpoint: &HidEndpointInfo) -> Option<Claim> {
    let detector = registered_detectors().into_iter().find(|candidate| {
        endpoint.vendor_id == candidate.vendor_id
            && endpoint.product_id == candidate.product_id
            && candidate
                .usage_page
                .is_none_or(|page| endpoint.usage_page == page)
    })?;
    Some(Claim {
        name: detector.name,
        protocol: protocol_after_open(endpoint.vendor_id, endpoint.usage_page)?,
        layout: layout_from_pid(endpoint.product_id),
    })
}

/// Public HID matcher. Interface number and usage are unconstrained.
#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    claim(endpoint).is_some()
}

#[must_use]
pub fn hardware_matrix(layout: WootingLayout) -> HardwareMatrix {
    let (rows, columns, cells, names) = layout_tables(layout);
    HardwareMatrix {
        rows,
        columns,
        cells,
        names,
    }
}

/// Zone matrix after the native compaction pass.
///
/// Unused cells stay empty. Present cells become indexes into `leds`, and each
/// LED keeps the original hardware index in [`Led::value`].
#[must_use]
pub fn zone_map(layout: WootingLayout) -> ZoneMap {
    let matrix = hardware_matrix(layout);
    let mut leds = Vec::new();
    let mut cells = Vec::with_capacity(matrix.cells.len());
    for (cell, name) in matrix.cells.iter().zip(matrix.names.iter()) {
        if let Some(value) = *cell {
            let Some(index) = u16::try_from(leds.len()).ok() else {
                cells.push(None);
                continue;
            };
            leds.push(Led { name, value });
            cells.push(Some(index));
        } else {
            cells.push(None);
        }
    }
    ZoneMap {
        rows: matrix.rows,
        columns: matrix.columns,
        cells,
        leds,
    }
}

/// 126-color framebuffer filled the way `DeviceUpdateLEDs` fills it.
///
/// # Errors
///
/// Returns [`FramebufferError::ColorCount`] when `colors` is not the layout's
/// LED count, or [`FramebufferError::HardwareIndex`] when a hardware index
/// does not fit the 6×21 framebuffer.
pub fn direct_framebuffer(
    layout: WootingLayout,
    colors: &[Rgb8],
) -> Result<[Rgb8; FRAMEBUFFER_LEN], FramebufferError> {
    let zone = zone_map(layout);
    if colors.len() != zone.leds.len() {
        return Err(FramebufferError::ColorCount(ColorCountError {
            expected: zone.leds.len(),
            actual: colors.len(),
        }));
    }
    let mut framebuffer = [Rgb8::BLACK; FRAMEBUFFER_LEN];
    for (led, color) in zone.leds.iter().zip(colors.iter()) {
        let Some(slot) = framebuffer.get_mut(usize::from(led.value)) else {
            return Err(FramebufferError::HardwareIndex(led.value));
        };
        *slot = *color;
    }
    Ok(framebuffer)
}

/// Controller description after native setup.
///
/// Native `SetupZones` appends `" zone"` to the detector name and uses that
/// same string for the single matrix zone. `vendor` is the HID manufacturer
/// string and `product` is the HID product string; both can be empty.
#[must_use]
pub fn description(
    device_name: &str,
    vendor: &str,
    product: &str,
    layout: WootingLayout,
) -> ControllerDescription {
    let presented_name = format!("{device_name} zone");
    let zone = zone_map(layout);
    ControllerDescription {
        name: presented_name.clone(),
        vendor: vendor.to_owned(),
        description: product.to_owned(),
        device_type: DeviceType::Keyboard,
        modes: vec![ModeDescription {
            name: "Direct".to_owned(),
            value: DIRECT_MODE_VALUE,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec![presented_name],
        led_names: zone.leds.iter().map(|led| (*led.name).to_owned()).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

const fn layout_tables(
    layout: WootingLayout,
) -> (
    usize,
    usize,
    &'static [Option<u16>],
    &'static [&'static str],
) {
    match layout {
        WootingLayout::Full => (
            matrix::FULL_ROWS,
            matrix::FULL_COLUMNS,
            &matrix::FULL_CELLS,
            &matrix::FULL_NAMES,
        ),
        WootingLayout::Tkl => (
            matrix::TKL_ROWS,
            matrix::TKL_COLUMNS,
            &matrix::TKL_CELLS,
            &matrix::TKL_NAMES,
        ),
        WootingLayout::EightyPercent => (
            matrix::EIGHTY_ROWS,
            matrix::EIGHTY_COLUMNS,
            &matrix::EIGHTY_CELLS,
            &matrix::EIGHTY_NAMES,
        ),
        WootingLayout::SixtyPercent => (
            matrix::SIXTY_ROWS,
            matrix::SIXTY_COLUMNS,
            &matrix::SIXTY_CELLS,
            &matrix::SIXTY_NAMES,
        ),
        WootingLayout::ThreePad => (
            matrix::THREE_PAD_ROWS,
            matrix::THREE_PAD_COLUMNS,
            &matrix::THREE_PAD_CELLS,
            &matrix::THREE_PAD_NAMES,
        ),
    }
}

/// Re-export the init delay under the name callers see next to [`description`].
#[must_use]
pub const fn color_init_delay() -> Duration {
    COLOR_INIT_DELAY
}

#[must_use]
pub const fn color_init_report() -> openrustygb_driver_api::OutputReport<COMMAND_LEN> {
    protocol::color_init_report()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use openrustygb_domain::{ControllerCapabilities, DeviceType, ModeColorMode};
    use openrustygb_driver_api::{HidEndpointInfo, OutputReport};

    use super::{
        COLOR_INIT_COMMAND, COLOR_INIT_DELAY, CONFIG_USAGE_PAGE_V2, CONFIG_USAGE_PAGE_V3,
        DIRECT_MODE_VALUE, EIGHTY_HE_PID, FRAMEBUFFER_LEN, GamepadEmulation, NEW_VID, OLD_VID,
        ONE_LEGACY_PID, ONE_PID, ONE_RGB_COLUMNS, PWM_MEM_MAP, RAW_COLORS_REPORT,
        RESET_ALL_COMMAND, SINGLE_COLOR_COMMAND, SINGLE_RESET_COMMAND, SIXTY_HE_PID,
        SIXTY_HE_PLUS_PID, SIXTY_HE_V2_PID, SIXTY_RGB_COLUMNS, THREE_PAD_RGB_COLUMNS,
        TWO_HE_ARM_PID, TWO_LEGACY_PID, TWO_PID, TWO_RGB_COLUMNS, UWU_RGB_PID, V1_KEY_CODES,
        V1_REPORT_LEN, V2_REPORT_LEN, V2_UNUSED_KEY, V3_REPORT_LEN, WootingLayout, WootingProtocol,
        claim, color_init_report, crc16_ccitt, description, direct_framebuffer, emulation_pid,
        feature_report, hardware_matrix, layout_from_pid, matches, protocol_after_open,
        registered_detectors, rgb565, truncated_v1_led_index, v1_direct_reports_with_limit,
        v2_direct_report, v3_direct_report, zone_map,
    };
    use openrustygb_domain::Rgb8;

    fn endpoint(vendor_id: u16, product_id: u16, usage_page: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::<[u8]>::from(&b"wooting"[..]),
            vendor_id,
            product_id,
            7,
            usage_page,
            0x1234,
            None,
            Some(Arc::from("Wooting")),
            None,
        )
    }

    fn solid(count: usize, color: Rgb8) -> Vec<Rgb8> {
        vec![color; count]
    }

    fn report_v2(frame: &[Rgb8; FRAMEBUFFER_LEN]) -> OutputReport<V2_REPORT_LEN> {
        match v2_direct_report(frame) {
            Ok(report) => report,
            Err(error) => panic!("257-byte V2 report must fit 126 colors: {error}"),
        }
    }

    fn report_v3(frame: &[Rgb8; FRAMEBUFFER_LEN]) -> OutputReport<V3_REPORT_LEN> {
        match v3_direct_report(frame) {
            Ok(report) => report,
            Err(error) => panic!("2046-byte V3 report must fit 126 colors: {error}"),
        }
    }

    fn require_claim(vendor_id: u16, product_id: u16, usage_page: u16) -> super::Claim {
        match claim(&endpoint(vendor_id, product_id, usage_page)) {
            Some(found) => found,
            None => panic!(
                "registered config endpoint {vendor_id:04X}:{product_id:04X} page {usage_page:04X} must be claimed"
            ),
        }
    }

    fn require_v1_banks(
        frame: &[Rgb8; FRAMEBUFFER_LEN],
        key_code_limit: u8,
    ) -> Vec<OutputReport<V1_REPORT_LEN>> {
        match v1_direct_reports_with_limit(frame, key_code_limit) {
            Ok(reports) => reports,
            Err(error) => panic!("native V1 map must encode the 126-color frame: {error}"),
        }
    }

    #[test]
    fn detectors_cover_legacy_pages_and_three_emulation_ids() {
        let detectors = registered_detectors();
        assert_eq!(detectors.len(), 35);
        assert!(detectors.iter().all(|detector| !detector.name.is_empty()));
        assert_eq!(detectors[0].name, "Wooting One (Legacy)");
        assert_eq!(detectors[0].vendor_id, OLD_VID);
        assert_eq!(detectors[0].product_id, ONE_LEGACY_PID);
        assert_eq!(detectors[0].usage_page, Some(CONFIG_USAGE_PAGE_V2));
        assert_eq!(detectors[1].name, "Wooting Two (Legacy)");
        assert_eq!(detectors[1].product_id, TWO_LEGACY_PID);

        let one = &detectors[2..5];
        assert_eq!(
            one[0].product_id,
            emulation_pid(ONE_PID, GamepadEmulation::Disabled)
        );
        assert_eq!(
            one[1].product_id,
            emulation_pid(ONE_PID, GamepadEmulation::XboxInput)
        );
        assert_eq!(
            one[2].product_id,
            emulation_pid(ONE_PID, GamepadEmulation::DirectInput)
        );
        assert!(one.iter().all(|detector| detector.usage_page.is_none()));
        assert!(one.iter().all(|detector| detector.name == "Wooting One"));
        assert_eq!(
            emulation_pid(0x00F1, GamepadEmulation::Disabled),
            0x00F3,
            "emulation mode is a bitwise OR, not an add"
        );
    }

    #[test]
    fn matcher_keeps_only_opened_config_pages() {
        let legacy = require_claim(OLD_VID, ONE_LEGACY_PID, CONFIG_USAGE_PAGE_V2);
        assert_eq!(legacy.protocol, WootingProtocol::V1);
        assert_eq!(legacy.layout, WootingLayout::Tkl);
        assert!(matches(&endpoint(
            OLD_VID,
            ONE_LEGACY_PID,
            CONFIG_USAGE_PAGE_V2
        )));
        assert!(!matches(&endpoint(
            OLD_VID,
            ONE_LEGACY_PID,
            CONFIG_USAGE_PAGE_V3
        )));
        assert!(!matches(&endpoint(
            NEW_VID,
            ONE_LEGACY_PID,
            CONFIG_USAGE_PAGE_V2
        )));

        let page_v2 = require_claim(NEW_VID, 0x1101, CONFIG_USAGE_PAGE_V2);
        assert_eq!(page_v2.name, "Wooting One");
        assert_eq!(page_v2.protocol, WootingProtocol::V2);
        assert_eq!(page_v2.layout, WootingLayout::Tkl);

        let page_v3 = require_claim(NEW_VID, 0x1512, CONFIG_USAGE_PAGE_V3);
        assert_eq!(page_v3.name, "Wooting UwU RGB");
        assert_eq!(page_v3.protocol, WootingProtocol::V3);
        assert_eq!(page_v3.layout, WootingLayout::ThreePad);

        assert!(claim(&endpoint(NEW_VID, ONE_PID, 0x0001)).is_none());
        assert!(claim(&endpoint(NEW_VID, 0x1103, CONFIG_USAGE_PAGE_V3)).is_none());
        assert!(claim(&endpoint(0x1234, ONE_PID, CONFIG_USAGE_PAGE_V2)).is_none());
        assert_eq!(
            protocol_after_open(OLD_VID, CONFIG_USAGE_PAGE_V2),
            Some(WootingProtocol::V1)
        );
        assert_eq!(
            protocol_after_open(NEW_VID, CONFIG_USAGE_PAGE_V2),
            Some(WootingProtocol::V2)
        );
        assert_eq!(
            protocol_after_open(NEW_VID, CONFIG_USAGE_PAGE_V3),
            Some(WootingProtocol::V3)
        );
    }

    #[test]
    fn every_registered_detector_claims_only_its_config_page() {
        for detector in registered_detectors() {
            let layout = layout_from_pid(detector.product_id);
            if let Some(page) = detector.usage_page {
                let found = require_claim(detector.vendor_id, detector.product_id, page);
                assert_eq!(found.name, detector.name);
                assert_eq!(found.layout, layout);
                assert_eq!(found.protocol, WootingProtocol::V1);
                assert!(
                    claim(&endpoint(
                        detector.vendor_id,
                        detector.product_id,
                        CONFIG_USAGE_PAGE_V3
                    ))
                    .is_none()
                );
            } else {
                let on_v2 = require_claim(
                    detector.vendor_id,
                    detector.product_id,
                    CONFIG_USAGE_PAGE_V2,
                );
                assert_eq!(on_v2.name, detector.name);
                assert_eq!(on_v2.layout, layout);
                assert_eq!(on_v2.protocol, WootingProtocol::V2);
                let on_v3 = require_claim(
                    detector.vendor_id,
                    detector.product_id,
                    CONFIG_USAGE_PAGE_V3,
                );
                assert_eq!(on_v3.name, detector.name);
                assert_eq!(on_v3.layout, layout);
                assert_eq!(on_v3.protocol, WootingProtocol::V3);
                assert!(
                    claim(&endpoint(detector.vendor_id, detector.product_id, 0x0001)).is_none()
                );
            }
        }
    }

    #[test]
    fn layout_from_pid_matches_the_callback_including_dead_mask_cases() {
        assert_eq!(layout_from_pid(ONE_LEGACY_PID), WootingLayout::Tkl);
        assert_eq!(layout_from_pid(TWO_LEGACY_PID), WootingLayout::Full);
        assert_eq!(layout_from_pid(0xFF00), WootingLayout::Full);
        assert_eq!(layout_from_pid(0xFF03), WootingLayout::Full);
        assert_eq!(layout_from_pid(0x1102), WootingLayout::Tkl);
        assert_eq!(layout_from_pid(TWO_PID), WootingLayout::Full);
        assert_eq!(
            layout_from_pid(TWO_HE_ARM_PID | 0x0002),
            WootingLayout::Full
        );
        assert_eq!(layout_from_pid(SIXTY_HE_PID), WootingLayout::SixtyPercent);
        assert_eq!(
            layout_from_pid(SIXTY_HE_PLUS_PID | 0x0001),
            WootingLayout::SixtyPercent
        );
        assert_eq!(
            layout_from_pid(SIXTY_HE_V2_PID),
            WootingLayout::SixtyPercent
        );
        assert_eq!(
            layout_from_pid(EIGHTY_HE_PID | 0x0001),
            WootingLayout::EightyPercent
        );
        assert_eq!(layout_from_pid(UWU_RGB_PID), WootingLayout::ThreePad);
        assert_eq!(layout_from_pid(0x1500), WootingLayout::Full);
        assert_eq!(layout_from_pid(0x9990), WootingLayout::Full);
        assert_eq!(WootingLayout::Tkl as u8, 0);
        assert_eq!(WootingLayout::EightyPercent as u8, 4);
    }

    #[test]
    fn zones_compact_native_matrices_and_preserve_the_name_mutation() {
        let counts = [
            (WootingLayout::Full, 110, TWO_RGB_COLUMNS, 6),
            (WootingLayout::Tkl, 89, ONE_RGB_COLUMNS, 6),
            (WootingLayout::EightyPercent, 94, ONE_RGB_COLUMNS, 6),
            (WootingLayout::SixtyPercent, 67, SIXTY_RGB_COLUMNS, 5),
            (WootingLayout::ThreePad, 17, THREE_PAD_RGB_COLUMNS, 5),
        ];
        for (layout, leds, columns, rows) in counts {
            let zone = zone_map(layout);
            assert_eq!(zone.leds.len(), leds);
            assert_eq!(zone.columns, columns);
            assert_eq!(zone.rows, rows);
            assert_eq!(zone.cells.len(), rows * columns);
        }

        let full = zone_map(WootingLayout::Full);
        assert_eq!(full.cells.first().copied(), Some(Some(0)));
        assert_eq!(full.cells.get(1).copied(), Some(None));
        assert_eq!(full.cells.get(2).copied(), Some(Some(1)));
        assert_eq!(full.leds.first().map(|led| led.value), Some(0));
        assert_eq!(full.leds.get(1).map(|led| led.name), Some("Key: F1"));
        assert_eq!(full.leds.last().map(|led| led.value), Some(124));
        assert_eq!(
            full.leds.last().map(|led| led.name),
            Some("Key: Number Pad .")
        );

        let hardware = hardware_matrix(WootingLayout::Full);
        assert_eq!(hardware.cells.first().copied(), Some(Some(0)));
        assert_eq!(hardware.cells.get(1).copied(), Some(None));
        assert_eq!(hardware.names.get(1).copied(), Some(""));

        let eighty = zone_map(WootingLayout::EightyPercent);
        assert!(
            eighty
                .leds
                .iter()
                .any(|led| led.name == "Key: JIS Specific TODO")
        );
        assert!(eighty.leds.iter().any(|led| led.name == "Spacebar LED 1"));
        let sixty = zone_map(WootingLayout::SixtyPercent);
        assert_eq!(sixty.leds.first().map(|led| led.value), Some(21));
        assert!(sixty.leds.iter().any(|led| led.name == "Key: Menu"));
        let tkl = zone_map(WootingLayout::Tkl);
        assert!(tkl.leds.iter().any(|led| led.name == "Key: Custom1"));
        assert!(tkl.leds.iter().all(|led| led.name != "Key: Scroll Lock"));
        for layout in [
            WootingLayout::Full,
            WootingLayout::Tkl,
            WootingLayout::EightyPercent,
            WootingLayout::SixtyPercent,
            WootingLayout::ThreePad,
        ] {
            assert!(zone_map(layout).leds.iter().all(|led| !led.name.is_empty()));
        }

        let pad = description("Wooting UwU RGB", "Wooting", "UwU", WootingLayout::ThreePad);
        assert_eq!(pad.name, "Wooting UwU RGB zone");
        assert_eq!(pad.zone_names.as_slice(), ["Wooting UwU RGB zone"]);
        assert_eq!(pad.vendor, "Wooting");
        assert_eq!(pad.description, "UwU");
        assert_eq!(pad.device_type, DeviceType::Keyboard);
        assert_eq!(pad.led_names.len(), 17);
        assert_eq!(
            pad.led_names.first().map(String::as_str),
            Some("Lightbar 14")
        );
        assert_eq!(pad.led_names.get(4).map(String::as_str), Some("Lighbar 1"));
        assert_eq!(pad.modes.len(), 1);
        assert_eq!(pad.modes[0].name, "Direct");
        assert_eq!(pad.modes[0].value, DIRECT_MODE_VALUE);
        assert_eq!(pad.modes[0].color_mode, ModeColorMode::PerLed);
        assert!(pad.modes[0].speed.is_none());
        assert!(pad.modes[0].brightness.is_none());
        assert!(
            pad.capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        assert!(
            pad.capabilities
                .contains(ControllerCapabilities::PER_LED_COLOR)
        );
        assert!(!pad.capabilities.contains(ControllerCapabilities::EFFECTS));

        let unnamed = description("", "", "", WootingLayout::Tkl);
        assert_eq!(unnamed.name, " zone");
        assert_eq!(unnamed.led_names.len(), 89);
        assert_eq!(
            unnamed.led_names.first().map(String::as_str),
            Some("Key: Escape")
        );
    }

    #[test]
    fn feature_report_reverses_parameters_and_init_is_command_33() {
        assert_eq!(COLOR_INIT_DELAY, Duration::from_millis(50));
        assert_eq!(
            color_init_report().as_bytes(),
            &[0x00, 0xD0, 0xDA, COLOR_INIT_COMMAND, 0, 0, 0, 0]
        );
        assert_eq!(COLOR_INIT_COMMAND, 33);
        assert_eq!(
            feature_report(SINGLE_COLOR_COMMAND, [0x10, 0x20, 0x30, 0x40]).as_bytes(),
            &[0x00, 0xD0, 0xDA, 30, 0x40, 0x30, 0x20, 0x10]
        );
        assert_eq!(SINGLE_RESET_COMMAND, 31);
        assert_eq!(RESET_ALL_COMMAND, 32);
        assert_eq!(RAW_COLORS_REPORT, 11);
        assert_eq!(V2_UNUSED_KEY, 0x7D);
    }

    #[test]
    fn rgb565_matches_the_packed_bgr_conversion() {
        assert_eq!(rgb565(Rgb8::new(0xFF, 0x00, 0x00)), 0xF800);
        assert_eq!(rgb565(Rgb8::new(0x00, 0xFF, 0x00)), 0x07E0);
        assert_eq!(rgb565(Rgb8::new(0x00, 0x00, 0xFF)), 0x001F);
        assert_eq!(rgb565(Rgb8::new(0x12, 0x34, 0x56)), 0x11AA);
        assert_eq!(crc16_ccitt(&[0x01]), 0x1021);
        assert_eq!(crc16_ccitt(&[0; 127]), 0);
    }

    #[test]
    fn v1_led_index_truncates_before_the_limit_check() {
        assert_eq!(truncated_v1_led_index(u32::MAX, 116), None);
        assert_eq!(truncated_v1_led_index(116, 116), Some(116));
        assert_eq!(truncated_v1_led_index(117, 116), None);
        assert_eq!(truncated_v1_led_index(0x0100, 116), Some(0));
        assert_eq!(truncated_v1_led_index(0, 0), Some(0));
        assert_eq!(V1_KEY_CODES[0], 0);
        assert_eq!(V1_KEY_CODES[1], u32::MAX);
        assert_eq!(V1_KEY_CODES[17], 113);
        assert_eq!(V1_KEY_CODES[20], 116);
        assert_eq!(PWM_MEM_MAP.len(), 48);
        assert_eq!(PWM_MEM_MAP[17], 0x35);
        assert_eq!(PWM_MEM_MAP[20], 0x3A);
        assert_eq!(PWM_MEM_MAP[24], 0x60);
    }

    #[test]
    fn direct_reports_use_native_v1_v2_and_v3_bytes() {
        let mut frame = [Rgb8::BLACK; FRAMEBUFFER_LEN];
        frame[0] = Rgb8::new(0x11, 0x22, 0x33);
        frame[1] = Rgb8::new(0xAA, 0xBB, 0xCC);
        frame[17] = Rgb8::new(0x40, 0x80, 0xC0);
        frame[20] = Rgb8::new(0x7E, 0x00, 0x00);
        frame[21] = Rgb8::new(0x00, 0xFF, 0x00);
        frame[125] = Rgb8::new(0x00, 0x00, 0xFF);

        let version_two = report_v2(&frame);
        assert_eq!(version_two.as_bytes().len(), 257);
        assert_eq!(
            &version_two.as_bytes()[..8],
            &[0x00, 0xD0, 0xDA, 0x0B, 0x06, 0x11, 0xD9, 0xAD]
        );
        assert_eq!(
            &version_two.as_bytes()[4 + 17 * 2..4 + 18 * 2],
            &[0x18, 0x44]
        );
        assert_eq!(
            &version_two.as_bytes()[4 + 21 * 2..4 + 22 * 2],
            &[0xE0, 0x07]
        );
        assert_eq!(
            &version_two.as_bytes()[4 + 125 * 2..4 + 126 * 2],
            &[0x1F, 0x00]
        );
        assert_eq!(version_two.as_bytes()[256], 0);

        let version_three = report_v3(&frame);
        assert_eq!(version_three.as_bytes().len(), 2046);
        assert_eq!(
            &version_three.as_bytes()[..8],
            &[0x04, 0xD1, 0xDA, 0x0B, 0x06, 0x11, 0xD9, 0xAD]
        );
        assert_eq!(
            &version_three.as_bytes()[4 + 21 * 2..4 + 22 * 2],
            &[0xE0, 0x07]
        );
        assert_eq!(&version_three.as_bytes()[254..256], &[0x1F, 0x00]);
        assert!(
            version_three.as_bytes()[256..]
                .iter()
                .all(|byte| *byte == 0)
        );

        let reports = require_v1_banks(&frame, 116);
        assert_eq!(reports.len(), 5);
        assert_eq!(reports[0].as_bytes().len(), V1_REPORT_LEN);
        assert_eq!(
            &reports[0].as_bytes()[..6],
            &[0x00, 0xD0, 0xDA, 0x0B, 0x00, 0x00]
        );
        assert_eq!(reports[0].as_bytes()[6], 0x11);
        assert_eq!(reports[0].as_bytes()[6 + 0x10], 0x22);
        assert_eq!(reports[0].as_bytes()[6 + 0x20], 0x33);
        assert!(!reports[0].as_bytes().contains(&0xAA));
        assert_eq!(reports[0].as_bytes()[6 + 0x12], 0xFF);
        assert_eq!(&reports[0].as_bytes()[127..], &[0x13, 0xEB]);
        assert_eq!(
            &reports[4].as_bytes()[..6],
            &[0x00, 0xD0, 0xDA, 0x0B, 0x02, 0x00]
        );
        assert_eq!(reports[4].as_bytes()[6 + 0x35], 0x40);
        assert_eq!(reports[4].as_bytes()[6 + 0x35 + 0x10], 0x80);
        assert_eq!(reports[4].as_bytes()[6 + 0x35 + 0x20], 0xC0);
        assert_eq!(reports[4].as_bytes()[6 + 0x3A], 0x7E);
        assert_eq!(&reports[4].as_bytes()[127..], &[0x6B, 0xBF]);

        let limited = require_v1_banks(&frame, 95);
        assert_eq!(limited.len(), 4);
        assert!(
            limited
                .iter()
                .all(|report| !report.as_bytes().contains(&0x40))
        );
        assert_eq!(limited[0].as_bytes()[6], 0x11);

        let black = [Rgb8::BLACK; FRAMEBUFFER_LEN];
        let empty = require_v1_banks(&black, 116);
        assert_eq!(&empty[0].as_bytes()[127..], &[0xA5, 0xC4]);
        assert_eq!(
            &empty[1].as_bytes()[..6],
            &[0x00, 0xD0, 0xDA, 0x0B, 0x00, 0x60]
        );
        assert_eq!(&empty[1].as_bytes()[127..], &[0x7C, 0xE8]);
        assert_eq!(
            &empty[2].as_bytes()[..6],
            &[0x00, 0xD0, 0xDA, 0x0B, 0x01, 0x00]
        );
        assert_eq!(&empty[2].as_bytes()[127..], &[0x02, 0xE9]);
        assert_eq!(
            &empty[3].as_bytes()[..6],
            &[0x00, 0xD0, 0xDA, 0x0B, 0x01, 0x60]
        );
        assert_eq!(&empty[3].as_bytes()[127..], &[0xDB, 0xC5]);
        assert_eq!(
            &empty[4].as_bytes()[..6],
            &[0x00, 0xD0, 0xDA, 0x0B, 0x02, 0x00]
        );
        assert_eq!(&empty[4].as_bytes()[127..], &[0xEB, 0x9F]);
    }

    #[test]
    fn framebuffer_places_layout_colors_on_hardware_indexes() {
        let tkl = direct_framebuffer(WootingLayout::Tkl, &solid(89, Rgb8::new(0, 0, 0)));
        assert!(tkl.is_ok());
        let mut colors = solid(89, Rgb8::BLACK);
        colors[0] = Rgb8::new(0xFF, 0, 0);
        colors[1] = Rgb8::new(0, 0xFF, 0);
        let frame = match direct_framebuffer(WootingLayout::Tkl, &colors) {
            Ok(frame) => frame,
            Err(error) => panic!("TKL color count must fill the framebuffer: {error}"),
        };
        assert_eq!(frame[0], Rgb8::new(0xFF, 0, 0));
        assert_eq!(frame[1], Rgb8::BLACK);
        assert_eq!(frame[2], Rgb8::new(0, 0xFF, 0));
        let encoded = report_v2(&frame);
        assert_eq!(&encoded.as_bytes()[4..6], &[0x00, 0xF8]);
        assert_eq!(&encoded.as_bytes()[6..8], &[0x00, 0x00]);
        assert_eq!(&encoded.as_bytes()[8..10], &[0xE0, 0x07]);

        let sixty_count = zone_map(WootingLayout::SixtyPercent).leds.len();
        let mut sixty_colors = solid(sixty_count, Rgb8::BLACK);
        sixty_colors[0] = Rgb8::new(0, 0, 0xFF);
        let sixty = match direct_framebuffer(WootingLayout::SixtyPercent, &sixty_colors) {
            Ok(frame) => frame,
            Err(error) => panic!("60% color count must fill the framebuffer: {error}"),
        };
        assert_eq!(sixty[21], Rgb8::new(0, 0, 0xFF));
        assert!(
            direct_framebuffer(
                WootingLayout::SixtyPercent,
                &sixty_colors[..sixty_count - 1]
            )
            .is_err()
        );
    }
}
