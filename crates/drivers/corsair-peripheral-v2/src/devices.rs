//! Detector table for `REGISTER_HID_DETECTOR_IP` in
//! `CorsairPeripheralV2ControllerDetect.cpp`.
//!
//! Usage is `HID_USAGE_ANY`, so a match checks VID `0x1B1C`, PID, interface 1,
//! and usage page `0xFF42` only. Software versus hardware is which detector
//! function the PID is registered with, not a second usage page.

use openrustygb_domain::DeviceType;
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo};

pub const VID: u16 = 0x1B1C;
pub const INTERFACE: i32 = 1;
pub const USAGE_PAGE: u16 = 0xFF42;

pub const K55_RGB_PRO_PID: u16 = 0x1BA4;
pub const K57_RGB_WIRED_PID: u16 = 0x1B6E;
/// Present in the native header. No `REGISTER_HID_DETECTOR_IP` line uses it.
pub const K57_RGB_WIRELESS_PID: u16 = 0x1B62;
pub const K60_RGB_PRO_PID: u16 = 0x1BA0;
pub const K60_RGB_PRO_LP_PID: u16 = 0x1BAD;
pub const K60_RGB_PRO_TKL_B_PID: u16 = 0x1BC7;
pub const K60_RGB_PRO_TKL_W_PID: u16 = 0x1BED;
pub const K70_CORE_RGB_PID: u16 = 0x1BFD;
pub const K70_CORE_RGB_TKL_PID: u16 = 0x2B01;
pub const K70_RGB_PRO_PID: u16 = 0x1BC4;
pub const K70_RGB_PRO_V2_PID: u16 = 0x1BB3;
pub const K70_RGB_TKL_PID: u16 = 0x1B73;
pub const K70_RGB_TKL_CS_PID: u16 = 0x1BB9;
pub const K95_PLATINUM_XT_PID: u16 = 0x1B89;
pub const K100_OPTICAL_V1_PID: u16 = 0x1B7C;
pub const K100_OPTICAL_V2_PID: u16 = 0x1BC5;
pub const K100_MXRED_PID: u16 = 0x1B7D;

pub const DARK_CORE_RGB_PID: u16 = 0x1B4B;
pub const DARK_CORE_RGB_PRO_PID: u16 = 0x1B7E;
pub const HARPOON_WIRELESS_PID: u16 = 0x1B5E;
pub const IRONCLAW_WIRELESS_PID: u16 = 0x1B4C;
pub const KATAR_PRO_PID: u16 = 0x1B93;
pub const KATAR_PRO_V2_PID: u16 = 0x1BBA;
pub const KATAR_PRO_XT_PID: u16 = 0x1BAC;
pub const M55_RGB_PRO_PID: u16 = 0x1B70;
pub const M65_RGB_ULTRA_WIRED_PID: u16 = 0x1B9E;
pub const M65_RGB_ULTRA_WIRELESS_PID: u16 = 0x1BB5;
pub const M75_GAMING_MOUSE_PID: u16 = 0x1BF0;
pub const SLIPSTREAM_IRONCLAW_SE_PID: u16 = 0x2B00;
pub const SLIPSTREAM_M75_PID: u16 = 0x1BDC;
pub const SLIPSTREAM_WIRELESS_PID1: u16 = 0x1BA6;
pub const SLIPSTREAM_WIRELESS_V2_PID1: u16 = 0x1B66;
pub const SLIPSTREAM_WIRELESS_PID2: u16 = 0x1B65;

pub const MM700_PID: u16 = 0x1B9B;
pub const MM700_3XL_PID: u16 = 0x1BC9;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ControllerFamily {
    /// `DetectCorsairV2SoftwareControllers`. Direct colours are always planes.
    Software,
    /// `DetectCorsairV2HardwareControllers`. Direct colours follow `light_ctrl`.
    Hardware,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Zone {
    Linear {
        name: &'static str,
        leds: u16,
    },
    /// Matrix length comes from `KeyboardLayoutManager`, not `rows * cols`.
    Matrix {
        name: &'static str,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Device {
    pub name: &'static str,
    pub product_id: u16,
    pub family: ControllerFamily,
    pub device_type: DeviceType,
    pub zones: &'static [Zone],
}

impl Device {
    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        HidDeviceMatch {
            vendor_id: VID,
            product_id: self.product_id,
            interface_number: Some(INTERFACE),
            usage_page: Some(USAGE_PAGE),
            usage: None,
        }
    }

    /// Sum of linear zone LEDs. `None` for matrix keyboards and for Slipstream
    /// receivers, which are not in `corsair_v2_device_list`.
    #[must_use]
    pub const fn protocol_led_count(self) -> Option<u16> {
        if self.zones.is_empty() {
            return None;
        }
        let mut total = 0u16;
        let mut index = 0;
        while index < self.zones.len() {
            match self.zones[index] {
                Zone::Matrix { .. } => return None,
                Zone::Linear { leds, .. } => match total.checked_add(leds) {
                    Some(sum) => total = sum,
                    None => return None,
                },
            }
            index += 1;
        }
        Some(total)
    }
}

const KEYBOARD_ZONES: [Zone; 1] = [Zone::Matrix { name: "Keyboard" }];
const K55_ZONES: [Zone; 1] = [Zone::Linear {
    name: "Keyboard",
    leds: 6,
}];
const HARPOON_ZONES: [Zone; 2] = [
    Zone::Linear {
        name: "Indicator",
        leds: 1,
    },
    Zone::Linear {
        name: "Logo",
        leds: 1,
    },
];
const IRONCLAW_ZONES: [Zone; 4] = [
    Zone::Linear {
        name: "Logo",
        leds: 1,
    },
    Zone::Linear {
        name: "Scroll Wheel",
        leds: 1,
    },
    Zone::Linear {
        name: "Buttons",
        leds: 1,
    },
    Zone::Linear {
        name: "Side Zone",
        leds: 3,
    },
];
const M55_ZONES: [Zone; 2] = [
    Zone::Linear {
        name: "Middle Button",
        leds: 1,
    },
    Zone::Linear {
        name: "Logo",
        leds: 1,
    },
];
const M65_WIRED_ZONES: [Zone; 3] = [
    Zone::Linear {
        name: "Logo",
        leds: 1,
    },
    Zone::Linear {
        name: "Scroll Wheel",
        leds: 1,
    },
    Zone::Linear {
        name: "Indicator",
        leds: 1,
    },
];
const KATAR_ZONES: [Zone; 2] = [
    Zone::Linear {
        name: "Scroll Wheel",
        leds: 1,
    },
    Zone::Linear {
        name: "DPI",
        leds: 1,
    },
];
const M65_WIRELESS_ZONES: [Zone; 2] = [
    Zone::Linear {
        name: "Logo",
        leds: 1,
    },
    Zone::Linear {
        name: "DPI",
        leds: 1,
    },
];
const M75_WIRELESS_ZONES: [Zone; 2] = [
    Zone::Linear {
        name: "Logo",
        leds: 1,
    },
    Zone::Linear {
        name: "Bottom",
        leds: 1,
    },
];
const SCIMITAR_ELITE_ZONES: [Zone; 5] = [
    Zone::Linear {
        name: "Logo",
        leds: 1,
    },
    Zone::Linear {
        name: "Scroll Wheel",
        leds: 1,
    },
    Zone::Linear {
        name: "Front Right",
        leds: 1,
    },
    Zone::Linear {
        name: "Side Buttons",
        leds: 1,
    },
    Zone::Linear {
        name: "Front Left",
        leds: 1,
    },
];
const M75_ZONES: [Zone; 2] = [
    Zone::Linear {
        name: "Logo",
        leds: 1,
    },
    Zone::Linear {
        name: "Scroll Wheel",
        leds: 1,
    },
];
const DARK_CORE_ZONES: [Zone; 6] = [
    Zone::Linear {
        name: "Scroll Wheel",
        leds: 1,
    },
    Zone::Linear {
        name: "Side Buttons",
        leds: 4,
    },
    Zone::Linear {
        name: "Rear Left",
        leds: 1,
    },
    Zone::Linear {
        name: "Logo",
        leds: 1,
    },
    Zone::Linear {
        name: "Rear Right",
        leds: 1,
    },
    Zone::Linear {
        name: "DPI & Indicator Zone",
        leds: 4,
    },
];
const MM700_ZONES: [Zone; 3] = [
    Zone::Linear {
        name: "Left",
        leds: 1,
    },
    Zone::Linear {
        name: "Right",
        leds: 1,
    },
    Zone::Linear {
        name: "Logo",
        leds: 1,
    },
];

const fn keyboard(name: &'static str, product_id: u16, family: ControllerFamily) -> Device {
    Device {
        name,
        product_id,
        family,
        device_type: DeviceType::Keyboard,
        zones: &KEYBOARD_ZONES,
    }
}

const fn mouse(
    name: &'static str,
    product_id: u16,
    family: ControllerFamily,
    zones: &'static [Zone],
) -> Device {
    Device {
        name,
        product_id,
        family,
        device_type: DeviceType::Mouse,
        zones,
    }
}

const fn mat(name: &'static str, product_id: u16) -> Device {
    Device {
        name,
        product_id,
        family: ControllerFamily::Software,
        device_type: DeviceType::MouseMat,
        zones: &MM700_ZONES,
    }
}

const fn receiver(name: &'static str, product_id: u16, family: ControllerFamily) -> Device {
    Device {
        name,
        product_id,
        family,
        device_type: DeviceType::Unknown,
        zones: &[],
    }
}

pub const DEVICES: [Device; 42] = [
    keyboard("Corsair K60 RGB PRO SE", 0x1B8D, ControllerFamily::Software),
    keyboard("Corsair K65 Mini", 0x1BAF, ControllerFamily::Hardware),
    keyboard(
        "Corsair K70 PRO MINI WIRELESS Black",
        0x1BB6,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K70 PRO MINI WIRELESS White",
        0x1BD3,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K70 PRO OPX White",
        0x1BD4,
        ControllerFamily::Hardware,
    ),
    mouse(
        "Corsair Ironclaw Wireless SE (Wired)",
        0x2B32,
        ControllerFamily::Software,
        &IRONCLAW_ZONES,
    ),
    mouse(
        "Corsair M75 Wireless (Wired)",
        0x1BF1,
        ControllerFamily::Hardware,
        &M75_WIRELESS_ZONES,
    ),
    mouse(
        "Corsair Scimitar Elite RGB",
        0x1BE3,
        ControllerFamily::Hardware,
        &SCIMITAR_ELITE_ZONES,
    ),
    receiver(
        "Corsair Ironclaw Wireless SE",
        SLIPSTREAM_IRONCLAW_SE_PID,
        ControllerFamily::Software,
    ),
    receiver(
        "Corsair M75 Wireless",
        SLIPSTREAM_M75_PID,
        ControllerFamily::Hardware,
    ),
    Device {
        name: "Corsair K55 RGB PRO",
        product_id: K55_RGB_PRO_PID,
        family: ControllerFamily::Software,
        device_type: DeviceType::Keyboard,
        zones: &K55_ZONES,
    },
    keyboard(
        "Corsair K57 RGB (Wired)",
        K57_RGB_WIRED_PID,
        ControllerFamily::Software,
    ),
    keyboard(
        "Corsair K60 RGB PRO",
        K60_RGB_PRO_PID,
        ControllerFamily::Software,
    ),
    keyboard(
        "Corsair K60 RGB PRO Low Profile",
        K60_RGB_PRO_LP_PID,
        ControllerFamily::Software,
    ),
    keyboard(
        "Corsair K60 RGB PRO TKL Black",
        K60_RGB_PRO_TKL_B_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K60 RGB PRO TKL White",
        K60_RGB_PRO_TKL_W_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K70 Core RGB",
        K70_CORE_RGB_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K70 Core RGB TKL",
        K70_CORE_RGB_TKL_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K70 RGB PRO",
        K70_RGB_PRO_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K70 RGB PRO V2",
        K70_RGB_PRO_V2_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K70 RGB TKL",
        K70_RGB_TKL_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K70 RGB TKL Champion Series",
        K70_RGB_TKL_CS_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K95 RGB PLATINUM XT",
        K95_PLATINUM_XT_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K100 RGB Optical",
        K100_OPTICAL_V1_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K100 RGB Optical",
        K100_OPTICAL_V2_PID,
        ControllerFamily::Hardware,
    ),
    keyboard(
        "Corsair K100 MX Red",
        K100_MXRED_PID,
        ControllerFamily::Hardware,
    ),
    mouse(
        "Corsair Dark Core RGB SE (Wired)",
        DARK_CORE_RGB_PID,
        ControllerFamily::Hardware,
        &DARK_CORE_ZONES,
    ),
    mouse(
        "Corsair Dark Core RGB Pro SE (Wired)",
        DARK_CORE_RGB_PRO_PID,
        ControllerFamily::Hardware,
        &DARK_CORE_ZONES,
    ),
    mouse(
        "Corsair Harpoon Wireless (Wired)",
        HARPOON_WIRELESS_PID,
        ControllerFamily::Software,
        &HARPOON_ZONES,
    ),
    mouse(
        "Corsair Ironclaw Wireless (Wired)",
        IRONCLAW_WIRELESS_PID,
        ControllerFamily::Software,
        &IRONCLAW_ZONES,
    ),
    mouse(
        "Corsair Katar Pro",
        KATAR_PRO_PID,
        ControllerFamily::Hardware,
        &KATAR_ZONES,
    ),
    mouse(
        "Corsair Katar Pro V2",
        KATAR_PRO_V2_PID,
        ControllerFamily::Hardware,
        &KATAR_ZONES,
    ),
    mouse(
        "Corsair Katar Pro XT",
        KATAR_PRO_XT_PID,
        ControllerFamily::Hardware,
        &KATAR_ZONES,
    ),
    mouse(
        "Corsair M55 RGB PRO",
        M55_RGB_PRO_PID,
        ControllerFamily::Software,
        &M55_ZONES,
    ),
    mouse(
        "Corsair M65 RGB Ultra Wired",
        M65_RGB_ULTRA_WIRED_PID,
        ControllerFamily::Software,
        &M65_WIRED_ZONES,
    ),
    mouse(
        "Corsair M65 RGB Ultra Wireless (Wired)",
        M65_RGB_ULTRA_WIRELESS_PID,
        ControllerFamily::Hardware,
        &M65_WIRELESS_ZONES,
    ),
    mouse(
        "Corsair M75 Gaming Mouse",
        M75_GAMING_MOUSE_PID,
        ControllerFamily::Hardware,
        &M75_ZONES,
    ),
    receiver(
        "Corsair Slipstream Wireless Receiver HW",
        SLIPSTREAM_WIRELESS_PID1,
        ControllerFamily::Hardware,
    ),
    receiver(
        "Corsair Slipstream Wireless Receiver SW",
        SLIPSTREAM_WIRELESS_PID2,
        ControllerFamily::Software,
    ),
    receiver(
        "Corsair Slipstream Wireless Receiver HW",
        SLIPSTREAM_WIRELESS_V2_PID1,
        ControllerFamily::Software,
    ),
    mat("Corsair MM700", MM700_PID),
    mat("Corsair MM700 3XL", MM700_3XL_PID),
];

pub const MATCHES: [HidDeviceMatch; DEVICES.len()] = {
    let mut matches = [DEVICES[0].matcher(); DEVICES.len()];
    let mut index = 0;
    while index < DEVICES.len() {
        matches[index] = DEVICES[index].matcher();
        index += 1;
    }
    matches
};

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<&'static Device> {
    DEVICES
        .iter()
        .find(|device| device.matcher().matches(endpoint))
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}
