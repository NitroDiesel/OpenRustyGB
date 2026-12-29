//! Native `REGISTER_HID_DETECTOR_PU` rows from `MSIMotherboardControllerDetect.cpp`.
//!
//! `ENABLE_UNTESTED_MYSTIC_LIGHT` is not defined upstream, so those PIDs are absent.
//! Commented `DUMMY_DEVICE_DETECTOR` lines are not detectors.

use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo};

pub const MSI_USB_VID: u16 = 0x1462;
pub const MSI_USB_VID_COMMON: u16 = 0x0db0;
pub const MSI_USB_PID_COMMON: u16 = 0x0076;

/// Usage page and usage for every detector except X870.
pub const USAGE_PAGE_STANDARD: u16 = 0x0001;
pub const USAGE_STANDARD: u16 = 0x0000;
pub const USAGE_PAGE_X870: u16 = 0xff00;
pub const USAGE_X870: u16 = 0x0001;

/// PIDs compiled out by the commented `ENABLE_UNTESTED_MYSTIC_LIGHT` guard.
pub const UNTESTED_PIDS: [u16; 13] = [
    0x3ea4, 0x4459, 0x7b10, 0x7b94, 0x7b96, 0x7c42, 0x7c70, 0x7c85, 0x7c88, 0x7c89, 0x7c96, 0x7c99,
    0x905d,
];

/// Board PIDs mentioned only in `DUMMY_DEVICE_DETECTOR` comments.
pub const DUMMY_PIDS: [u16; 6] = [0x7e12, 0x7e16, 0x7e24, 0x7e26, 0x7e27, 0x7e49];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub vendor_id: u16,
    pub product_id: u16,
    pub usage_page: u16,
    pub usage: u16,
}

impl Detector {
    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        HidDeviceMatch {
            vendor_id: self.vendor_id,
            product_id: self.product_id,
            interface_number: None,
            usage_page: Some(self.usage_page),
            usage: Some(self.usage),
        }
    }
}

const fn det(
    name: &'static str,
    vendor_id: u16,
    product_id: u16,
    usage_page: u16,
    usage: u16,
) -> Detector {
    Detector {
        name,
        vendor_id,
        product_id,
        usage_page,
        usage,
    }
}

/// One entry per compiled `REGISTER_HID_DETECTOR_PU` line, in source order.
pub const DETECTORS: [Detector; 111] = [
    det(
        "MSI Mystic Light MS_1720",
        MSI_USB_VID,
        0x1720,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7B12",
        MSI_USB_VID,
        0x7b12,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7B16",
        MSI_USB_VID,
        0x7b16,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7B17",
        MSI_USB_VID,
        0x7b17,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7B18",
        MSI_USB_VID,
        0x7b18,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7B50",
        MSI_USB_VID,
        0x7b50,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7B85",
        MSI_USB_VID,
        0x7b85,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7B92",
        MSI_USB_VID,
        0x7b92,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7B93",
        MSI_USB_VID,
        0x7b93,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C02",
        MSI_USB_VID,
        0x7c02,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C34",
        MSI_USB_VID,
        0x7c34,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C35",
        MSI_USB_VID,
        0x7c35,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C36",
        MSI_USB_VID,
        0x7c36,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C37",
        MSI_USB_VID,
        0x7c37,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C56",
        MSI_USB_VID,
        0x7c56,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C59",
        MSI_USB_VID,
        0x7c59,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C60",
        MSI_USB_VID,
        0x7c60,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C67",
        MSI_USB_VID,
        0x7c67,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C71",
        MSI_USB_VID,
        0x7c71,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C73",
        MSI_USB_VID,
        0x7c73,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C75",
        MSI_USB_VID,
        0x7c75,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C76",
        MSI_USB_VID,
        0x7c76,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C77",
        MSI_USB_VID,
        0x7c77,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C79",
        MSI_USB_VID,
        0x7c79,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C80",
        MSI_USB_VID,
        0x7c80,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C81",
        MSI_USB_VID,
        0x7c81,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C82",
        MSI_USB_VID,
        0x7c82,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C83",
        MSI_USB_VID,
        0x7c83,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C84",
        MSI_USB_VID,
        0x7c84,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C86",
        MSI_USB_VID,
        0x7c86,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C87",
        MSI_USB_VID,
        0x7c87,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C90",
        MSI_USB_VID,
        0x7c90,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C91",
        MSI_USB_VID,
        0x7c91,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C92",
        MSI_USB_VID,
        0x7c92,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C94",
        MSI_USB_VID,
        0x7c94,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C95",
        MSI_USB_VID,
        0x7c95,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7C98",
        MSI_USB_VID,
        0x7c98,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D03",
        MSI_USB_VID,
        0x7d03,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D04",
        MSI_USB_VID,
        0x7d04,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D06",
        MSI_USB_VID,
        0x7d06,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D07",
        MSI_USB_VID,
        0x7d07,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D08",
        MSI_USB_VID,
        0x7d08,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D09",
        MSI_USB_VID,
        0x7d09,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D13",
        MSI_USB_VID,
        0x7d13,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D14",
        MSI_USB_VID,
        0x7d14,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D15",
        MSI_USB_VID,
        0x7d15,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D17",
        MSI_USB_VID,
        0x7d17,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D18",
        MSI_USB_VID,
        0x7d18,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D19",
        MSI_USB_VID,
        0x7d19,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D20",
        MSI_USB_VID,
        0x7d20,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D25",
        MSI_USB_VID,
        0x7d25,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D27",
        MSI_USB_VID,
        0x7d27,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D28",
        MSI_USB_VID,
        0x7d28,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D29",
        MSI_USB_VID,
        0x7d29,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D30",
        MSI_USB_VID,
        0x7d30,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D31",
        MSI_USB_VID,
        0x7d31,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D32",
        MSI_USB_VID,
        0x7d32,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D33",
        MSI_USB_VID,
        0x7d33,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D36",
        MSI_USB_VID,
        0x7d36,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D37",
        MSI_USB_VID,
        0x7d37,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D38",
        MSI_USB_VID,
        0x7d38,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D40",
        MSI_USB_VID,
        0x7d40,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D41",
        MSI_USB_VID,
        0x7d41,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D42",
        MSI_USB_VID,
        0x7d42,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D43",
        MSI_USB_VID,
        0x7d43,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D46",
        MSI_USB_VID,
        0x7d46,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D50",
        MSI_USB_VID,
        0x7d50,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D51",
        MSI_USB_VID,
        0x7d51,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D52",
        MSI_USB_VID,
        0x7d52,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D53",
        MSI_USB_VID,
        0x7d53,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D54",
        MSI_USB_VID,
        0x7d54,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D59",
        MSI_USB_VID,
        0x7d59,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D67",
        MSI_USB_VID,
        0x7d67,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D69",
        MSI_USB_VID,
        0x7d69,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D70",
        MSI_USB_VID,
        0x7d70,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D73",
        MSI_USB_VID,
        0x7d73,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D74",
        MSI_USB_VID,
        0x7d74,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D75",
        MSI_USB_VID,
        0x7d75,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D76",
        MSI_USB_VID,
        0x7d76,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D77",
        MSI_USB_VID,
        0x7d77,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D78",
        MSI_USB_VID,
        0x7d78,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D86",
        MSI_USB_VID,
        0x7d86,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D88",
        MSI_USB_VID,
        0x7d88,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D89",
        MSI_USB_VID,
        0x7d89,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D90",
        MSI_USB_VID,
        0x7d90,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D91",
        MSI_USB_VID,
        0x7d91,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D93",
        MSI_USB_VID,
        0x7d93,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D96",
        MSI_USB_VID,
        0x7d96,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D97",
        MSI_USB_VID,
        0x7d97,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D98",
        MSI_USB_VID,
        0x7d98,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7D99",
        MSI_USB_VID,
        0x7d99,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E01",
        MSI_USB_VID,
        0x7e01,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E03",
        MSI_USB_VID,
        0x7e03,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E06",
        MSI_USB_VID,
        0x7e06,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E07",
        MSI_USB_VID,
        0x7e07,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E09",
        MSI_USB_VID,
        0x7e09,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E10",
        MSI_USB_VID,
        0x7e10,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_B926",
        MSI_USB_VID,
        0xb926,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E70",
        MSI_USB_VID,
        0x7e70,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E59",
        MSI_USB_VID,
        0x7e59,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E80",
        MSI_USB_VID,
        0x7e80,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E81",
        MSI_USB_VID,
        0x7e81,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E34",
        MSI_USB_VID,
        0x7e34,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E32",
        MSI_USB_VID,
        0x7e32,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light MS_7E20",
        MSI_USB_VID,
        0x7e20,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light Common",
        MSI_USB_VID_COMMON,
        MSI_USB_PID_COMMON,
        0x0001,
        0x00,
    ),
    det(
        "MSI Mystic Light X870",
        MSI_USB_VID_COMMON,
        MSI_USB_PID_COMMON,
        0xff00,
        0x01,
    ),
    det("MSI Mystic Light MS_7E30", MSI_USB_VID, 0x7E30, 1, 0),
    det("MSI Mystic Light MS_7E66", MSI_USB_VID, 0x7E66, 1, 0),
    det("MSI Mystic Light MS_7E76", MSI_USB_VID, 0x7E76, 1, 0),
    det("MSI Mystic Light MS_7E86", MSI_USB_VID, 0x7E86, 1, 0),
];

const _: () = assert!(DETECTORS.len() == 111);

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<&'static Detector> {
    DETECTORS
        .iter()
        .find(|detector| detector.matcher().matches(endpoint))
}
