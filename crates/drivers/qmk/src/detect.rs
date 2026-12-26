//! Static detectors for the `QMK` family.
//!
//! Keychron rows follow `REGISTER_HID_DETECTOR_IPU` order in
//! `QMKKeychronControllerDetect.cpp`. Raspberry Pi 500+ and YMDK 84 follow
//! the `REGISTER_HID_DETECTOR_PU` lines in `QMKVialRGBControllerDetect.cpp`.
//! Extra Vial boards and every `OpenRGB` board stay settings matchers.

#![forbid(unsafe_code)]

use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo};

use crate::Kind;

/// Keychron `KEYCHRON_VID`.
pub const KEYCHRON_VID: u16 = 0x3434;
/// Keychron detectors use interface `1`.
pub const KEYCHRON_INTERFACE: i32 = 1;
/// Keychron `KEYCHRON_QMK_USAGE_PAGE`.
pub const KEYCHRON_USAGE_PAGE: u16 = 0xFF60;
/// Keychron `KEYCHRON_QMK_USAGE`.
pub const KEYCHRON_USAGE: u16 = 0x0061;

/// Vial `RASPBERRY_PI_VID`.
pub const RASPBERRY_PI_VID: u16 = 0x2E8A;
/// Vial `RASPBERRY_PI_500_PLUS_PID`.
pub const RASPBERRY_PI_500_PLUS_PID: u16 = 0x0011;
/// Vial `YMDK_84_VID`.
pub const YMDK_84_VID: u16 = 0x20A0;
/// Vial `YMDK_84_PID`.
pub const YMDK_84_PID: u16 = 0x422D;
/// Vial raw `HID` usage page. Interface is not filtered.
pub const VIAL_USAGE_PAGE: u16 = 0xFF60;
/// Vial raw `HID` usage.
pub const VIAL_USAGE: u16 = 0x0061;

/// `OpenRGB` settings detectors use interface `1`.
pub const OPENRGB_INTERFACE: i32 = 1;
/// `OpenRGB` raw `HID` usage page.
pub const OPENRGB_USAGE_PAGE: u16 = 0xFF60;
/// `OpenRGB` raw `HID` usage.
pub const OPENRGB_USAGE: u16 = 0x61;

/// One native static registration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    /// Native detector name.
    pub name: &'static str,
    /// Protocol selected by this registration.
    pub kind: Kind,
    /// `VID`, `PID`, interface, and usage tuple.
    pub matcher: HidDeviceMatch,
}

impl Detector {
    const fn keychron(name: &'static str, product_id: u16) -> Self {
        Self {
            name,
            kind: Kind::Keychron,
            matcher: HidDeviceMatch {
                vendor_id: KEYCHRON_VID,
                product_id,
                interface_number: Some(KEYCHRON_INTERFACE),
                usage_page: Some(KEYCHRON_USAGE_PAGE),
                usage: Some(KEYCHRON_USAGE),
            },
        }
    }

    const fn vial(name: &'static str, vendor_id: u16, product_id: u16) -> Self {
        Self {
            name,
            kind: Kind::Vial,
            matcher: HidDeviceMatch {
                vendor_id,
                product_id,
                interface_number: None,
                usage_page: Some(VIAL_USAGE_PAGE),
                usage: Some(VIAL_USAGE),
            },
        }
    }

    /// Reports whether this registration claims `endpoint`.
    #[must_use]
    pub fn matches(self, endpoint: &HidEndpointInfo) -> bool {
        self.matcher.matches(endpoint)
    }
}

/// Static Keychron `IPU` detectors, then the two Vial `PU` detectors.
pub const DETECTORS: [Detector; 260] = [
    Detector::keychron("Keychron C1 Pro", 0x0510),
    Detector::keychron("Keychron C1 Pro 8K", 0x0521),
    Detector::keychron("Keychron C1 Pro 8K", 0x051D),
    Detector::keychron("Keychron C1 Pro 8K", 0x051E),
    Detector::keychron("Keychron C1 Pro V2", 0x0516),
    Detector::keychron("Keychron C2 Pro", 0x0520),
    Detector::keychron("Keychron C2 Pro 8K", 0x0522),
    Detector::keychron("Keychron C2 Pro 8K", 0x052D),
    Detector::keychron("Keychron C2 Pro V2", 0x0526),
    Detector::keychron("Keychron C3 Pro", 0x0433),
    Detector::keychron("Keychron C3 Pro 8K", 0x0530),
    Detector::keychron("Keychron C3 Pro 8K", 0x0531),
    Detector::keychron("Keychron C3 Pro 8K", 0x0532),
    Detector::keychron("Keychron J2 HE 8K", 0x0416),
    Detector::keychron("Keychron K0 Max", 0x0A06),
    Detector::keychron("Keychron K1 Max", 0x0A10),
    Detector::keychron("Keychron K1 Max", 0x0A11),
    Detector::keychron("Keychron K1 Max", 0x0A12),
    Detector::keychron("Keychron K1 V6", 0x0D10),
    Detector::keychron("Keychron K1 V6", 0x0D11),
    Detector::keychron("Keychron K1 V6", 0x0D12),
    Detector::keychron("Keychron K2 HE", 0x0E20),
    Detector::keychron("Keychron K2 HE", 0x0E21),
    Detector::keychron("Keychron K2 HE", 0x0E22),
    Detector::keychron("Keychron K2 Max", 0x0A20),
    Detector::keychron("Keychron K2 Max", 0x0A21),
    Detector::keychron("Keychron K2 Max", 0x0A22),
    Detector::keychron("Keychron K2 V3", 0x0D20),
    Detector::keychron("Keychron K2 V3", 0x0D21),
    Detector::keychron("Keychron K2 V3", 0x0D22),
    Detector::keychron("Keychron K3 Max", 0x0A30),
    Detector::keychron("Keychron K3 Max", 0x0A31),
    Detector::keychron("Keychron K3 Max", 0x0A32),
    Detector::keychron("Keychron K3 V3", 0x0D30),
    Detector::keychron("Keychron K3 V3", 0x0D31),
    Detector::keychron("Keychron K3 V3", 0x0D32),
    Detector::keychron("Keychron K4 HE", 0x0E40),
    Detector::keychron("Keychron K4 HE", 0x0E41),
    Detector::keychron("Keychron K4 HE", 0x0E42),
    Detector::keychron("Keychron K4 Max", 0x0A40),
    Detector::keychron("Keychron K4 Max", 0x0A41),
    Detector::keychron("Keychron K4 Max", 0x0A42),
    Detector::keychron("Keychron K4 V3", 0x0D40),
    Detector::keychron("Keychron K4 V3", 0x0D41),
    Detector::keychron("Keychron K4 V3", 0x0D42),
    Detector::keychron("Keychron K5 Max", 0x0A50),
    Detector::keychron("Keychron K5 Max", 0x0A51),
    Detector::keychron("Keychron K5 Max", 0x0A52),
    Detector::keychron("Keychron K5 Max", 0x0A58),
    Detector::keychron("Keychron K5 V2", 0x0D50),
    Detector::keychron("Keychron K5 V2", 0x0D51),
    Detector::keychron("Keychron K5 V2", 0x0D52),
    Detector::keychron("Keychron K6 HE", 0x0E60),
    Detector::keychron("Keychron K7 Max", 0x0A70),
    Detector::keychron("Keychron K7 Max", 0x0A71),
    Detector::keychron("Keychron K7 Max", 0x0A72),
    Detector::keychron("Keychron K7 Max", 0x0A76),
    Detector::keychron("Keychron K8 HE", 0x0E80),
    Detector::keychron("Keychron K8 HE", 0x0E81),
    Detector::keychron("Keychron K8 HE", 0x0E82),
    Detector::keychron("Keychron K8 Max", 0x0A80),
    Detector::keychron("Keychron K8 Max", 0x0A81),
    Detector::keychron("Keychron K8 Max", 0x0A82),
    Detector::keychron("Keychron K8 Pro", 0x0280),
    Detector::keychron("Keychron K8 Pro", 0x0281),
    Detector::keychron("Keychron K8 Pro", 0x0282),
    Detector::keychron("Keychron K8 V2", 0x0D80),
    Detector::keychron("Keychron K8 V2", 0x0D81),
    Detector::keychron("Keychron K8 V2", 0x0D82),
    Detector::keychron("Keychron K9 Max", 0x0A90),
    Detector::keychron("Keychron K10 HE", 0x0EA0),
    Detector::keychron("Keychron K10 HE", 0x0EA1),
    Detector::keychron("Keychron K10 Max", 0x0AA0),
    Detector::keychron("Keychron K10 Max", 0x0AA1),
    Detector::keychron("Keychron K10 Max", 0x0AA2),
    Detector::keychron("Keychron K10 V2", 0x0DA0),
    Detector::keychron("Keychron K10 V2", 0x0DA1),
    Detector::keychron("Keychron K10 V2", 0x0DA2),
    Detector::keychron("Keychron K11 Max", 0x0AB3),
    Detector::keychron("Keychron K11 Max", 0x0AB4),
    Detector::keychron("Keychron K11 Max", 0x0AB5),
    Detector::keychron("Keychron K13 Max", 0x0AD0),
    Detector::keychron("Keychron K13 Max", 0x0AD1),
    Detector::keychron("Keychron K13 Max", 0x0AD2),
    Detector::keychron("Keychron K15 Max", 0x0AF0),
    Detector::keychron("Keychron K15 Max", 0x0AF1),
    Detector::keychron("Keychron K17 Max", 0x0A00),
    Detector::keychron("Keychron K17 Max", 0x0A01),
    Detector::keychron("Keychron K17 Max", 0x0A02),
    Detector::keychron("Keychron Q0", 0x0130),
    Detector::keychron("Keychron Q0 HE", 0x0B00),
    Detector::keychron("Keychron Q0 Plus", 0x0131),
    Detector::keychron("Keychron Q0 Max", 0x0800),
    Detector::keychron("Keychron Q1 HE", 0x0B10),
    Detector::keychron("Keychron Q1 HE", 0x0B11),
    Detector::keychron("Keychron Q1 HE", 0x0B12),
    Detector::keychron("Keychron Q1 Max", 0x0810),
    Detector::keychron("Keychron Q1 Max", 0x0811),
    Detector::keychron("Keychron Q1 Max", 0x0812),
    Detector::keychron("Keychron Q1 Ultra 8K", 0x1210),
    Detector::keychron("Keychron Q1 V1", 0x0100),
    Detector::keychron("Keychron Q1 V1", 0x0101),
    Detector::keychron("Keychron Q1 V1", 0x0102),
    Detector::keychron("Keychron Q1 V1", 0x0103),
    Detector::keychron("Keychron Q1 V2", 0x0106),
    Detector::keychron("Keychron Q1 V2", 0x0107),
    Detector::keychron("Keychron Q1 V2", 0x0108),
    Detector::keychron("Keychron Q1 V2", 0x0109),
    Detector::keychron("Keychron Q1 V2", 0x010A),
    Detector::keychron("Keychron Q1 V2", 0x010B),
    Detector::keychron("Keychron Q2", 0x0110),
    Detector::keychron("Keychron Q2", 0x0111),
    Detector::keychron("Keychron Q2", 0x0112),
    Detector::keychron("Keychron Q2", 0x0113),
    Detector::keychron("Keychron Q2", 0x0114),
    Detector::keychron("Keychron Q2", 0x0115),
    Detector::keychron("Keychron Q2 HE", 0x0B20),
    Detector::keychron("Keychron Q2 Max", 0x0820),
    Detector::keychron("Keychron Q2 Max", 0x0821),
    Detector::keychron("Keychron Q3", 0x0120),
    Detector::keychron("Keychron Q3", 0x0121),
    Detector::keychron("Keychron Q3", 0x0122),
    Detector::keychron("Keychron Q3", 0x0123),
    Detector::keychron("Keychron Q3", 0x0124),
    Detector::keychron("Keychron Q3", 0x0125),
    Detector::keychron("Keychron Q3 HE", 0x0B30),
    Detector::keychron("Keychron Q3 HE", 0x0B31),
    Detector::keychron("Keychron Q3 HE", 0x0B32),
    Detector::keychron("Keychron Q3 Max", 0x0830),
    Detector::keychron("Keychron Q3 Max", 0x0831),
    Detector::keychron("Keychron Q3 Ultra 8K", 0x1230),
    Detector::keychron("Keychron Q4", 0x0140),
    Detector::keychron("Keychron Q4", 0x0142),
    Detector::keychron("Keychron Q4 HE", 0x0B40),
    Detector::keychron("Keychron Q5", 0x0150),
    Detector::keychron("Keychron Q5", 0x0151),
    Detector::keychron("Keychron Q5", 0x0152),
    Detector::keychron("Keychron Q5", 0x0153),
    Detector::keychron("Keychron Q5 HE", 0x0B50),
    Detector::keychron("Keychron Q5 HE", 0x0B51),
    Detector::keychron("Keychron Q5 HE", 0x0B52),
    Detector::keychron("Keychron Q5 Max", 0x0850),
    Detector::keychron("Keychron Q5 Max", 0x0851),
    Detector::keychron("Keychron Q5 Max", 0x0852),
    Detector::keychron("Keychron Q6", 0x0160),
    Detector::keychron("Keychron Q6", 0x0161),
    Detector::keychron("Keychron Q6", 0x0162),
    Detector::keychron("Keychron Q6", 0x0163),
    Detector::keychron("Keychron Q6 HE", 0x0B60),
    Detector::keychron("Keychron Q6 HE", 0x0B61),
    Detector::keychron("Keychron Q6 HE", 0x0B62),
    Detector::keychron("Keychron Q6 Max", 0x0860),
    Detector::keychron("Keychron Q6 Max", 0x0861),
    Detector::keychron("Keychron Q6 Ultra 8K", 0x1260),
    Detector::keychron("Keychron Q7", 0x0170),
    Detector::keychron("Keychron Q7", 0x0172),
    Detector::keychron("Keychron Q8", 0x0180),
    Detector::keychron("Keychron Q8", 0x0181),
    Detector::keychron("Keychron Q8", 0x0182),
    Detector::keychron("Keychron Q8", 0x0183),
    Detector::keychron("Keychron Q8 Max", 0x0880),
    Detector::keychron("Keychron Q9", 0x0190),
    Detector::keychron("Keychron Q9", 0x0191),
    Detector::keychron("Keychron Q9", 0x0192),
    Detector::keychron("Keychron Q9", 0x0193),
    Detector::keychron("Keychron Q9 Plus", 0x0194),
    Detector::keychron("Keychron Q10", 0x01A1),
    Detector::keychron("Keychron Q10", 0x01A3),
    Detector::keychron("Keychron Q10 Max", 0x08A0),
    Detector::keychron("Keychron Q10 Max", 0x08A1),
    Detector::keychron("Keychron Q11", 0x01E0),
    Detector::keychron("Keychron Q11", 0x01E1),
    Detector::keychron("Keychron Q12", 0x01D1),
    Detector::keychron("Keychron Q12", 0x01D3),
    Detector::keychron("Keychron Q12 HE", 0x0BC0),
    Detector::keychron("Keychron Q12 HE", 0x0BC1),
    Detector::keychron("Keychron Q12 Max", 0x08C3),
    Detector::keychron("Keychron Q12 Max", 0x08C4),
    Detector::keychron("Keychron Q13 Max", 0x08D0),
    Detector::keychron("Keychron Q13 Max", 0x08D2),
    Detector::keychron("Keychron Q14 Max", 0x08E0),
    Detector::keychron("Keychron Q15 Max", 0x08F0),
    Detector::keychron("Keychron Q60 Max", 0x08C0),
    Detector::keychron("Keychron Q65 Max", 0x08B0),
    Detector::keychron("Keychron S1", 0x0410),
    Detector::keychron("Keychron V0 Ultra 8K", 0x0C00),
    Detector::keychron("Keychron V1", 0x0317),
    Detector::keychron("Keychron V1", 0x0310),
    Detector::keychron("Keychron V1", 0x0311),
    Detector::keychron("Keychron V1", 0x0312),
    Detector::keychron("Keychron V1", 0x0313),
    Detector::keychron("Keychron V1", 0x0314),
    Detector::keychron("Keychron V1", 0x0315),
    Detector::keychron("Keychron V1 Max", 0x0F10),
    Detector::keychron("Keychron V1 Max", 0x0913),
    Detector::keychron("Keychron V1 Max", 0x0914),
    Detector::keychron("Keychron V1 Max", 0x0915),
    Detector::keychron("Keychron V1 Ultra 8K", 0x0C10),
    Detector::keychron("Keychron V1 Ultra 8K", 0x0C11),
    Detector::keychron("Keychron V1 Ultra 8K", 0x0C12),
    Detector::keychron("Keychron V2", 0x0327),
    Detector::keychron("Keychron V2", 0x0320),
    Detector::keychron("Keychron V2", 0x0321),
    Detector::keychron("Keychron V2", 0x0322),
    Detector::keychron("Keychron V2", 0x0323),
    Detector::keychron("Keychron V2", 0x0324),
    Detector::keychron("Keychron V2", 0x0325),
    Detector::keychron("Keychron V2 Max", 0x0920),
    Detector::keychron("Keychron V2 Max", 0x0921),
    Detector::keychron("Keychron V2 Max", 0x0922),
    Detector::keychron("Keychron V2 Ultra 8K", 0x0C20),
    Detector::keychron("Keychron V3", 0x0337),
    Detector::keychron("Keychron V3", 0x0330),
    Detector::keychron("Keychron V3", 0x0331),
    Detector::keychron("Keychron V3", 0x0332),
    Detector::keychron("Keychron V3", 0x0333),
    Detector::keychron("Keychron V3", 0x0334),
    Detector::keychron("Keychron V3", 0x0335),
    Detector::keychron("Keychron V3 Max", 0x0933),
    Detector::keychron("Keychron V3 Max", 0x0934),
    Detector::keychron("Keychron V3 Max", 0x0935),
    Detector::keychron("Keychron V3 Ultra 8K", 0x0C30),
    Detector::keychron("Keychron V4", 0x0340),
    Detector::keychron("Keychron V4", 0x0342),
    Detector::keychron("Keychron V4 Max", 0x0940),
    Detector::keychron("Keychron V4 Max", 0x0941),
    Detector::keychron("Keychron V5", 0x0350),
    Detector::keychron("Keychron V5", 0x0351),
    Detector::keychron("Keychron V5", 0x0352),
    Detector::keychron("Keychron V5", 0x0353),
    Detector::keychron("Keychron V5 Max", 0x0950),
    Detector::keychron("Keychron V5 Max", 0x0951),
    Detector::keychron("Keychron V5 Max", 0x0952),
    Detector::keychron("Keychron V5 Ultra 8K", 0x0C50),
    Detector::keychron("Keychron V6", 0x0367),
    Detector::keychron("Keychron V6", 0x0360),
    Detector::keychron("Keychron V6", 0x0361),
    Detector::keychron("Keychron V6", 0x0362),
    Detector::keychron("Keychron V6", 0x0363),
    Detector::keychron("Keychron V6 Max", 0x0960),
    Detector::keychron("Keychron V6 Max", 0x0961),
    Detector::keychron("Keychron V6 Max", 0x0962),
    Detector::keychron("Keychron V6 Ultra 8K", 0x0C60),
    Detector::keychron("Keychron V6 V2", 0x0368),
    Detector::keychron("Keychron V7", 0x0370),
    Detector::keychron("Keychron V7", 0x0372),
    Detector::keychron("Keychron V8", 0x0380),
    Detector::keychron("Keychron V8", 0x0381),
    Detector::keychron("Keychron V8", 0x0382),
    Detector::keychron("Keychron V8", 0x0383),
    Detector::keychron("Keychron V8 Max", 0x0980),
    Detector::keychron("Keychron V8 Max", 0x0981),
    Detector::keychron("Keychron V10", 0x03A1),
    Detector::keychron("Keychron V10", 0x03A3),
    Detector::keychron("Keychron V10 Max", 0x09A0),
    Detector::keychron("Keychron V10 Max", 0x09A1),
    Detector::keychron("Keychron V10 Ultra 8K", 0x0CA0),
    Detector::keychron("Keychron Z2-70 Ultra 8K", 0x0D20),
    Detector::vial("Raspberry Pi 500+", 0x2E8A, 0x0011),
    Detector::vial("YMDK 84", 0x20A0, 0x422D),
];

/// [`DETECTORS`] length.
pub const DETECTOR_COUNT: usize = DETECTORS.len();

/// First static detector that claims `endpoint`.
#[must_use]
pub fn match_detector(endpoint: &HidEndpointInfo) -> Option<&'static Detector> {
    DETECTORS.iter().find(|detector| detector.matches(endpoint))
}

/// `QMKOpenRGBDevices` dynamic `IPU` matcher.
///
/// `devices` is the settings `(usb_vid, usb_pid)` list. Interface `1` and
/// usage `FF60:61` are required. This is not a static [`DETECTORS`] row.
#[must_use]
pub fn match_openrgb_settings(endpoint: &HidEndpointInfo, devices: &[(u16, u16)]) -> bool {
    devices.iter().any(|&(vendor_id, product_id)| {
        endpoint.vendor_id == vendor_id
            && endpoint.product_id == product_id
            && endpoint.interface_number == OPENRGB_INTERFACE
            && endpoint.usage_page == OPENRGB_USAGE_PAGE
            && endpoint.usage == OPENRGB_USAGE
    })
}

/// `QMKVialRGBDevices` dynamic `PU` matcher.
///
/// Interface number is ignored, matching `REGISTER_DYNAMIC_HID_DETECTOR_PU`.
#[must_use]
pub fn match_vial_settings(endpoint: &HidEndpointInfo, devices: &[(u16, u16)]) -> bool {
    devices.iter().any(|&(vendor_id, product_id)| {
        endpoint.vendor_id == vendor_id
            && endpoint.product_id == product_id
            && endpoint.usage_page == VIAL_USAGE_PAGE
            && endpoint.usage == VIAL_USAGE
    })
}
