//! HID detectors in native `CoolerMasterControllerDetect.cpp` order.
//!
//! Commented MM531 is not registered. GPU rows are interface-only
//! (`REGISTER_HID_DETECTOR_I`). Mousemats are usage-only (`REGISTER_HID_DETECTOR_PU`).

use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo};

pub const VID: u16 = 0x2516;

pub const PID_KEYBOARD_PRO_S: u16 = 0x003C;
pub const PID_KEYBOARD_PRO_L: u16 = 0x003B;
pub const PID_KEYBOARD_PRO_L_WHITE: u16 = 0x0047;
pub const PID_KEYBOARD_MK850: u16 = 0x0069;
pub const PID_KEYBOARD_SK620_W: u16 = 0x0159;
pub const PID_KEYBOARD_SK620_B: u16 = 0x0157;
pub const PID_KEYBOARD_SK622_W: u16 = 0x014B;
pub const PID_KEYBOARD_SK622_B: u16 = 0x0149;
pub const PID_KEYBOARD_SK630: u16 = 0x0089;
pub const PID_KEYBOARD_SK650: u16 = 0x008D;
pub const PID_KEYBOARD_SK652: u16 = 0x015D;
pub const PID_KEYBOARD_SK653: u16 = 0x01AB;
pub const PID_KEYBOARD_MK730: u16 = 0x008F;
pub const PID_KEYBOARD_MK750: u16 = 0x0067;
pub const PID_KEYBOARD_CK530: u16 = 0x009F;
pub const PID_KEYBOARD_CK530_V2: u16 = 0x0147;
pub const PID_KEYBOARD_CK550_V2: u16 = 0x0145;
pub const PID_KEYBOARD_CK552: u16 = 0x007F;

pub const PID_ARGB: u16 = 0x1011;
pub const PID_ARGB_GEN2_A1: u16 = 0x0173;
pub const PID_ARGB_GEN2_A1_V2: u16 = 0x01C9;
pub const PID_ARGB_GEN2_A1_MINI: u16 = 0x01CB;
pub const PID_RGB: u16 = 0x004F;
pub const PID_SMALL_ARGB: u16 = 0x1000;

pub const PID_MM530: u16 = 0x0065;
/// Present in the detect file and commented out. Must not match.
pub const PID_MM531: u16 = 0x0097;
pub const PID_MM711: u16 = 0x0101;
pub const PID_MM712: u16 = 0x0169;
pub const PID_MM720: u16 = 0x0141;
pub const PID_MM730: u16 = 0x0165;

pub const PID_MP750_XL: u16 = 0x0109;
pub const PID_MP750_L: u16 = 0x0107;
pub const PID_MP750_MEDIUM: u16 = 0x0105;

pub const PID_GPU_6000: u16 = 0x014D;
pub const PID_GPU_6900: u16 = 0x015B;

pub const PID_GM27_FQS: u16 = 0x01BB;
pub const PID_GD160: u16 = 0x01A9;

pub const USAGE_PAGE_FF00: u16 = 0xFF00;
pub const USAGE_PAGE_FF01: u16 = 0xFF01;
pub const USAGE_PAGE_FF0A: u16 = 0xFF0A;
pub const USAGE_1: u16 = 1;
pub const USAGE_2: u16 = 2;

pub const IFACE_0: i32 = 0;
pub const IFACE_1: i32 = 1;
pub const IFACE_3: i32 = 3;

/// Wire protocol selected by a detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    KeyboardV1,
    KeyboardV2,
    Argb,
    ArgbGen2A1,
    Rgb,
    SmallArgb,
    /// MM530: wheel, buttons, logo.
    Mouse530,
    /// MM720 and MM730: wheel, logo. Button bytes stay black.
    Mouse7xx,
    Mouse711,
    Mouse712,
    Mousemat,
    Gpu6000,
    Gpu6900,
    Monitor,
    Gd160,
}

impl Kind {
    #[must_use]
    pub const fn report_len(self) -> usize {
        crate::report::REPORT_LEN
    }

    /// Fixed direct color count. `None` when the zone length is configurable.
    #[must_use]
    pub const fn fixed_led_count(self) -> Option<usize> {
        match self {
            Self::KeyboardV1 => Some(crate::keyboard::KEYBOARD_V1_LED_COUNT),
            Self::KeyboardV2 => Some(crate::keyboard::KEYBOARD_V2_LED_COUNT),
            Self::Rgb => Some(crate::rgb::RGB_LED_COUNT),
            Self::Mouse530 => Some(3),
            Self::Mouse7xx | Self::Mouse711 => Some(2),
            Self::Mouse712 | Self::Mousemat | Self::Gpu6000 | Self::Gpu6900 => Some(1),
            Self::Monitor => Some(crate::monitor::MONITOR_LED_COUNT),
            Self::Gd160 => Some(crate::desk::GD160_LED_COUNT),
            Self::Argb | Self::SmallArgb | Self::ArgbGen2A1 => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub matcher: HidDeviceMatch,
    pub kind: Kind,
}

const fn detector(name: &'static str, matcher: HidDeviceMatch, kind: Kind) -> Detector {
    Detector {
        name,
        matcher,
        kind,
    }
}

const fn ipu(
    product_id: u16,
    interface_number: i32,
    usage_page: u16,
    usage: u16,
) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VID,
        product_id,
        interface_number: Some(interface_number),
        usage_page: Some(usage_page),
        usage: Some(usage),
    }
}

const fn usage_only(product_id: u16, usage_page: u16, usage: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VID,
        product_id,
        interface_number: None,
        usage_page: Some(usage_page),
        usage: Some(usage),
    }
}

/// `REGISTER_HID_DETECTOR_I`: interface only, usage page and usage ignored.
const fn interface_only(product_id: u16, interface_number: i32) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VID,
        product_id,
        interface_number: Some(interface_number),
        usage_page: None,
        usage: None,
    }
}

const fn keyboard(product_id: u16) -> HidDeviceMatch {
    ipu(product_id, IFACE_1, USAGE_PAGE_FF00, USAGE_1)
}

/// V3 devices have a different LED map from V1/V2. Keep them outside direct dispatch.
pub const DEDICATED_LIGHTING: &[(HidDeviceMatch, &str)] = &[
    (
        ipu(0x014F, IFACE_3, USAGE_PAGE_FF00, USAGE_2),
        "Cooler Master CK351",
    ),
    (
        ipu(0x016D, IFACE_3, USAGE_PAGE_FF00, USAGE_2),
        "Cooler Master CK721",
    ),
    (
        ipu(0x0183, IFACE_3, USAGE_PAGE_FF0A, USAGE_1),
        "Cooler Master CK721",
    ),
    (
        ipu(0x01EE, IFACE_3, USAGE_PAGE_FF00, USAGE_2),
        "Cooler Master CK721 LINE",
    ),
    (
        ipu(0x01F2, IFACE_3, USAGE_PAGE_FF0A, USAGE_1),
        "Cooler Master CK721 LINE",
    ),
    (
        ipu(0x016F, IFACE_3, USAGE_PAGE_FF00, USAGE_2),
        "Cooler Master MK721",
    ),
    (
        ipu(0x01C3, IFACE_3, USAGE_PAGE_FF0A, USAGE_1),
        "Cooler Master MK721",
    ),
];

pub const DETECTORS: [Detector; 37] = [
    detector(
        "Cooler Master MasterKeys Pro S",
        keyboard(PID_KEYBOARD_PRO_S),
        Kind::KeyboardV1,
    ),
    detector(
        "Cooler Master MasterKeys Pro L",
        keyboard(PID_KEYBOARD_PRO_L),
        Kind::KeyboardV1,
    ),
    detector(
        "Cooler Master MasterKeys Pro L White",
        keyboard(PID_KEYBOARD_PRO_L_WHITE),
        Kind::KeyboardV1,
    ),
    detector(
        "Cooler Master MK850",
        keyboard(PID_KEYBOARD_MK850),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master SK620 White",
        keyboard(PID_KEYBOARD_SK620_W),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master SK620 Black",
        keyboard(PID_KEYBOARD_SK620_B),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master SK622 White",
        keyboard(PID_KEYBOARD_SK622_W),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master SK622 Black",
        keyboard(PID_KEYBOARD_SK622_B),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master SK630",
        keyboard(PID_KEYBOARD_SK630),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master SK650",
        keyboard(PID_KEYBOARD_SK650),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master SK652",
        keyboard(PID_KEYBOARD_SK652),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master SK653",
        keyboard(PID_KEYBOARD_SK653),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master MK730",
        keyboard(PID_KEYBOARD_MK730),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master MK750",
        keyboard(PID_KEYBOARD_MK750),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master CK530",
        keyboard(PID_KEYBOARD_CK530),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master CK530 V2",
        keyboard(PID_KEYBOARD_CK530_V2),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master CK550 V2",
        keyboard(PID_KEYBOARD_CK550_V2),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master CK550 V1 / CK552",
        keyboard(PID_KEYBOARD_CK552),
        Kind::KeyboardV2,
    ),
    detector(
        "Cooler Master ARGB",
        ipu(PID_ARGB, IFACE_0, USAGE_PAGE_FF00, USAGE_1),
        Kind::Argb,
    ),
    detector(
        "Cooler Master ARGB Gen 2 A1",
        ipu(PID_ARGB_GEN2_A1, IFACE_1, USAGE_PAGE_FF01, USAGE_1),
        Kind::ArgbGen2A1,
    ),
    detector(
        "Cooler Master ARGB Gen 2 A1 V2",
        ipu(PID_ARGB_GEN2_A1_V2, IFACE_1, USAGE_PAGE_FF01, USAGE_1),
        Kind::ArgbGen2A1,
    ),
    detector(
        "Cooler Master ARGB Gen 2 A1 Mini",
        ipu(PID_ARGB_GEN2_A1_MINI, IFACE_1, USAGE_PAGE_FF01, USAGE_1),
        Kind::ArgbGen2A1,
    ),
    detector(
        "Cooler Master RGB",
        ipu(PID_RGB, IFACE_1, USAGE_PAGE_FF00, USAGE_1),
        Kind::Rgb,
    ),
    detector(
        "Cooler Master Small ARGB",
        ipu(PID_SMALL_ARGB, IFACE_0, USAGE_PAGE_FF00, USAGE_1),
        Kind::SmallArgb,
    ),
    detector(
        "Cooler Master MM530",
        ipu(PID_MM530, IFACE_1, USAGE_PAGE_FF00, USAGE_1),
        Kind::Mouse530,
    ),
    detector(
        "Cooler Master MM711",
        ipu(PID_MM711, IFACE_1, USAGE_PAGE_FF00, USAGE_1),
        Kind::Mouse711,
    ),
    detector(
        "Cooler Master MM712",
        ipu(PID_MM712, IFACE_3, USAGE_PAGE_FF0A, USAGE_2),
        Kind::Mouse712,
    ),
    detector(
        "Cooler Master MM720",
        ipu(PID_MM720, IFACE_1, USAGE_PAGE_FF00, USAGE_1),
        Kind::Mouse7xx,
    ),
    detector(
        "Cooler Master MM730",
        ipu(PID_MM730, IFACE_1, USAGE_PAGE_FF00, USAGE_1),
        Kind::Mouse7xx,
    ),
    detector(
        "Cooler Master MP750 XL",
        usage_only(PID_MP750_XL, USAGE_PAGE_FF00, USAGE_1),
        Kind::Mousemat,
    ),
    detector(
        "Cooler Master MP750 Large",
        usage_only(PID_MP750_L, USAGE_PAGE_FF00, USAGE_1),
        Kind::Mousemat,
    ),
    detector(
        "Cooler Master MP750 Medium",
        usage_only(PID_MP750_MEDIUM, USAGE_PAGE_FF00, USAGE_1),
        Kind::Mousemat,
    ),
    detector(
        "Cooler Master Radeon RX 6000 GPU",
        interface_only(PID_GPU_6000, IFACE_1),
        Kind::Gpu6000,
    ),
    detector(
        "Cooler Master Radeon RX 6900 GPU",
        interface_only(PID_GPU_6900, IFACE_1),
        Kind::Gpu6900,
    ),
    detector(
        "Cooler Master GM34-CWQ ARGB Monitor",
        ipu(0x01BF, IFACE_0, USAGE_PAGE_FF00, USAGE_1),
        Kind::Monitor,
    ),
    detector(
        "Cooler Master GM27-FQS ARGB Monitor",
        ipu(PID_GM27_FQS, IFACE_0, USAGE_PAGE_FF00, USAGE_1),
        Kind::Monitor,
    ),
    detector(
        "Cooler Master GD160 ARGB Gaming Desk",
        ipu(PID_GD160, IFACE_0, USAGE_PAGE_FF00, USAGE_1),
        Kind::Gd160,
    ),
];

pub const DETECTOR_COUNT: usize = DETECTORS.len();

#[must_use]
pub fn match_detector(endpoint: &HidEndpointInfo) -> Option<&'static Detector> {
    DETECTORS
        .iter()
        .find(|detector| detector.matcher.matches(endpoint))
}

#[must_use]
pub fn match_kind(endpoint: &HidEndpointInfo) -> Option<Kind> {
    match_detector(endpoint).map(|detector| detector.kind)
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_detector(endpoint).is_some()
}
