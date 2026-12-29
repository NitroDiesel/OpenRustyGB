//! Detector table for `CorsairPeripheralControllerDetect.cpp`.
//!
//! Keyboards and mice are `REGISTER_HID_DETECTOR_IP` interface 1 usage page
//! `0xFFC2`. MM800 and ST100 are `REGISTER_HID_DETECTOR_P` usage page `0xFFC2`.
//! K65 Mini is `REGISTER_HID_DETECTOR_I` interface 1. K55 RGB PRO XT is
//! `REGISTER_HID_DETECTOR_IP` interface 1 usage page `0xFF42`.

use openrustygb_domain::DeviceType;
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo};

pub const VID: u16 = 0x1B1C;
pub const INTERFACE: i32 = 1;
pub const USAGE_PAGE: u16 = 0xFFC2;
pub const K55_PRO_XT_USAGE_PAGE: u16 = 0xFF42;

pub const K55_RGB_PID: u16 = 0x1B3D;
pub const K65_RGB_PID: u16 = 0x1B17;
pub const K65_LUX_RGB_PID: u16 = 0x1B37;
pub const K65_RGB_RAPIDFIRE_PID: u16 = 0x1B39;
pub const K68_RGB_PID: u16 = 0x1B4F;
pub const K68_RED_PID: u16 = 0x1B3F;
pub const K68_RED_SHADOW_PID: u16 = 0x1BA5;
pub const K70_RGB_PID: u16 = 0x1B13;
pub const K70_LUX_PID: u16 = 0x1B36;
pub const K70_LUX_RGB_PID: u16 = 0x1B33;
pub const K70_RGB_RAPIDFIRE_PID: u16 = 0x1B38;
pub const K70_RGB_MK2_PID: u16 = 0x1B49;
pub const K70_RGB_MK2_SE_PID: u16 = 0x1B6B;
pub const K70_RGB_MK2_LP_PID: u16 = 0x1B55;
pub const K95_RGB_PID: u16 = 0x1B11;
pub const K95_PLATINUM_PID: u16 = 0x1B2D;
pub const K95_PLATINUM_SE_PID: u16 = 0x1B82;
pub const STRAFE_PID: u16 = 0x1B20;
pub const STRAFE_RED_PID: u16 = 0x1B44;
pub const STRAFE_MK2_PID: u16 = 0x1B48;
pub const K65_MINI_PID: u16 = 0x1BAF;
pub const K55_RGB_PRO_XT_PID: u16 = 0x1BA1;

pub const GLAIVE_RGB_PID: u16 = 0x1B34;
pub const GLAIVE_RGB_PRO_PID: u16 = 0x1B74;
pub const HARPOON_RGB_PID: u16 = 0x1B3C;
pub const HARPOON_RGB_PRO_PID: u16 = 0x1B75;
pub const IRONCLAW_RGB_PID: u16 = 0x1B5D;
pub const M65_PID: u16 = 0x1B12;
pub const M65_PRO_PID: u16 = 0x1B2E;
pub const M65_RGB_ELITE_PID: u16 = 0x1B5A;
pub const NIGHTSWORD_PID: u16 = 0x1B5C;
pub const SCIMITAR_RGB_PID: u16 = 0x1B1E;
pub const SCIMITAR_PRO_RGB_PID: u16 = 0x1B3E;
pub const SCIMITAR_ELITE_RGB_PID: u16 = 0x1B8B;
pub const SABRE_RGB_PID: u16 = 0x1B2F;
pub const MM800_RGB_POLARIS_PID: u16 = 0x1B3B;
pub const ST100_PID: u16 = 0x0A34;

/// Native `CORSAIR_TYPE_*` used by `SetLEDs` and constructor init.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyboardLayout {
    Normal,
    K95Plat,
    K95,
    K55,
    K70Mk2,
    K68,
    K70LuxRgb,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Keyboard(KeyboardLayout),
    Mouse,
    MouseMat,
    HeadsetStand,
    K65Mini,
    K55ProXt,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Device {
    pub name: &'static str,
    pub product_id: u16,
    pub kind: Kind,
    pub device_type: DeviceType,
}

impl Device {
    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        match self.kind {
            Kind::K65Mini => HidDeviceMatch {
                vendor_id: VID,
                product_id: self.product_id,
                interface_number: Some(INTERFACE),
                usage_page: None,
                usage: None,
            },
            Kind::K55ProXt => HidDeviceMatch {
                vendor_id: VID,
                product_id: self.product_id,
                interface_number: Some(INTERFACE),
                usage_page: Some(K55_PRO_XT_USAGE_PAGE),
                usage: None,
            },
            Kind::MouseMat | Kind::HeadsetStand => HidDeviceMatch {
                vendor_id: VID,
                product_id: self.product_id,
                interface_number: None,
                usage_page: Some(USAGE_PAGE),
                usage: None,
            },
            Kind::Keyboard(_) | Kind::Mouse => HidDeviceMatch {
                vendor_id: VID,
                product_id: self.product_id,
                interface_number: Some(INTERFACE),
                usage_page: Some(USAGE_PAGE),
                usage: None,
            },
        }
    }

    #[must_use]
    pub const fn led_count(self) -> usize {
        match self.kind {
            Kind::Keyboard(KeyboardLayout::K55) => 3,
            Kind::Keyboard(KeyboardLayout::K95Plat) => 139,
            Kind::Keyboard(KeyboardLayout::K95) => 135,
            Kind::Keyboard(KeyboardLayout::K70Mk2 | KeyboardLayout::K70LuxRgb) => 116,
            Kind::Keyboard(_) => 113,
            Kind::Mouse | Kind::MouseMat => 15,
            Kind::HeadsetStand => 9,
            Kind::K65Mini => 64,
            Kind::K55ProXt => 111,
        }
    }

    #[must_use]
    pub const fn report_len(self) -> usize {
        match self.kind {
            Kind::K65Mini => crate::K65_MINI_REPORT_LEN,
            _ => crate::REPORT_LEN,
        }
    }

    #[must_use]
    pub const fn uses_special_function(self) -> bool {
        matches!(
            self.kind,
            Kind::Keyboard(
                KeyboardLayout::K55
                    | KeyboardLayout::K95Plat
                    | KeyboardLayout::K70Mk2
                    | KeyboardLayout::K68
            ) | Kind::Mouse
                | Kind::MouseMat
                | Kind::HeadsetStand
        )
    }

    #[must_use]
    pub const fn uses_k55_k95_setup(self) -> bool {
        matches!(
            self.kind,
            Kind::Keyboard(
                KeyboardLayout::K55
                    | KeyboardLayout::K95Plat
                    | KeyboardLayout::K70Mk2
                    | KeyboardLayout::K68
            )
        )
    }
}

const fn keyboard(name: &'static str, product_id: u16, layout: KeyboardLayout) -> Device {
    Device {
        name,
        product_id,
        kind: Kind::Keyboard(layout),
        device_type: DeviceType::Keyboard,
    }
}

const fn mouse(name: &'static str, product_id: u16) -> Device {
    Device {
        name,
        product_id,
        kind: Kind::Mouse,
        device_type: DeviceType::Mouse,
    }
}

/// Firmware `ReadFirmwareInfo` switch, applied to the USB PID for Direct.
const fn layout_for_keyboard_pid(product_id: u16) -> KeyboardLayout {
    match product_id {
        K95_PLATINUM_PID => KeyboardLayout::K95Plat,
        K95_RGB_PID => KeyboardLayout::K95,
        K55_RGB_PID => KeyboardLayout::K55,
        K70_LUX_RGB_PID => KeyboardLayout::K70LuxRgb,
        K70_RGB_RAPIDFIRE_PID
        | K70_RGB_MK2_PID
        | K70_RGB_MK2_SE_PID
        | K70_RGB_MK2_LP_PID
        | STRAFE_MK2_PID => KeyboardLayout::K70Mk2,
        K68_RGB_PID => KeyboardLayout::K68,
        _ => KeyboardLayout::Normal,
    }
}

pub const DEVICES: [Device; 39] = [
    keyboard(
        "Corsair K70 RGB PRO Optomechanical",
        0x1BC6,
        layout_for_keyboard_pid(0x1BC6),
    ),
    mouse("Corsair Sabre RGB Optical", 0x1B32),
    keyboard(
        "Corsair K55 RGB",
        K55_RGB_PID,
        layout_for_keyboard_pid(K55_RGB_PID),
    ),
    keyboard(
        "Corsair K65 RGB",
        K65_RGB_PID,
        layout_for_keyboard_pid(K65_RGB_PID),
    ),
    keyboard(
        "Corsair K65 LUX RGB",
        K65_LUX_RGB_PID,
        layout_for_keyboard_pid(K65_LUX_RGB_PID),
    ),
    keyboard(
        "Corsair K65 RGB RAPIDFIRE",
        K65_RGB_RAPIDFIRE_PID,
        layout_for_keyboard_pid(K65_RGB_RAPIDFIRE_PID),
    ),
    keyboard(
        "Corsair K68 RGB",
        K68_RGB_PID,
        layout_for_keyboard_pid(K68_RGB_PID),
    ),
    keyboard(
        "Corsair K68 RED",
        K68_RED_PID,
        layout_for_keyboard_pid(K68_RED_PID),
    ),
    keyboard(
        "Corsair K68 RED SHADOW",
        K68_RED_SHADOW_PID,
        layout_for_keyboard_pid(K68_RED_SHADOW_PID),
    ),
    keyboard(
        "Corsair K70 RGB",
        K70_RGB_PID,
        layout_for_keyboard_pid(K70_RGB_PID),
    ),
    keyboard(
        "Corsair K70 LUX",
        K70_LUX_PID,
        layout_for_keyboard_pid(K70_LUX_PID),
    ),
    keyboard(
        "Corsair K70 LUX RGB",
        K70_LUX_RGB_PID,
        layout_for_keyboard_pid(K70_LUX_RGB_PID),
    ),
    keyboard(
        "Corsair K70 RGB RAPIDFIRE",
        K70_RGB_RAPIDFIRE_PID,
        layout_for_keyboard_pid(K70_RGB_RAPIDFIRE_PID),
    ),
    keyboard(
        "Corsair K70 RGB MK.2",
        K70_RGB_MK2_PID,
        layout_for_keyboard_pid(K70_RGB_MK2_PID),
    ),
    keyboard(
        "Corsair K70 RGB MK.2 SE",
        K70_RGB_MK2_SE_PID,
        layout_for_keyboard_pid(K70_RGB_MK2_SE_PID),
    ),
    keyboard(
        "Corsair K70 RGB MK.2 Low Profile",
        K70_RGB_MK2_LP_PID,
        layout_for_keyboard_pid(K70_RGB_MK2_LP_PID),
    ),
    keyboard(
        "Corsair K95 RGB",
        K95_RGB_PID,
        layout_for_keyboard_pid(K95_RGB_PID),
    ),
    keyboard(
        "Corsair K95 RGB PLATINUM",
        K95_PLATINUM_PID,
        layout_for_keyboard_pid(K95_PLATINUM_PID),
    ),
    keyboard(
        "Corsair K95 RGB PLATINUM SE",
        K95_PLATINUM_SE_PID,
        layout_for_keyboard_pid(K95_PLATINUM_SE_PID),
    ),
    keyboard(
        "Corsair Strafe",
        STRAFE_PID,
        layout_for_keyboard_pid(STRAFE_PID),
    ),
    keyboard(
        "Corsair Strafe Red",
        STRAFE_RED_PID,
        layout_for_keyboard_pid(STRAFE_RED_PID),
    ),
    keyboard(
        "Corsair Strafe MK.2",
        STRAFE_MK2_PID,
        layout_for_keyboard_pid(STRAFE_MK2_PID),
    ),
    mouse("Corsair Glaive RGB", GLAIVE_RGB_PID),
    mouse("Corsair Glaive RGB PRO", GLAIVE_RGB_PRO_PID),
    mouse("Corsair Harpoon RGB", HARPOON_RGB_PID),
    mouse("Corsair Harpoon RGB PRO", HARPOON_RGB_PRO_PID),
    mouse("Corsair Ironclaw RGB", IRONCLAW_RGB_PID),
    mouse("Corsair M65", M65_PID),
    mouse("Corsair M65 PRO", M65_PRO_PID),
    mouse("Corsair M65 RGB Elite", M65_RGB_ELITE_PID),
    mouse("Corsair Nightsword", NIGHTSWORD_PID),
    mouse("Corsair Scimitar RGB", SCIMITAR_RGB_PID),
    mouse("Corsair Scimitar PRO RGB", SCIMITAR_PRO_RGB_PID),
    mouse("Corsair Scimitar Elite RGB", SCIMITAR_ELITE_RGB_PID),
    mouse("Corsair Sabre RGB", SABRE_RGB_PID),
    Device {
        name: "Corsair MM800 RGB Polaris",
        product_id: MM800_RGB_POLARIS_PID,
        kind: Kind::MouseMat,
        device_type: DeviceType::MouseMat,
    },
    Device {
        name: "Corsair ST100 RGB",
        product_id: ST100_PID,
        kind: Kind::HeadsetStand,
        device_type: DeviceType::HeadsetStand,
    },
    Device {
        name: "Corsair K65 Mini",
        product_id: K65_MINI_PID,
        kind: Kind::K65Mini,
        device_type: DeviceType::Keyboard,
    },
    Device {
        name: "Corsair K55 RGB PRO XT",
        product_id: K55_RGB_PRO_XT_PID,
        kind: Kind::K55ProXt,
        device_type: DeviceType::Keyboard,
    },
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
    // The December V2 driver owns this collection. Do not let the older
    // interface-only registration claim the V2 command channel as well.
    if endpoint.product_id == K65_MINI_PID && endpoint.usage_page == 0xFF42 {
        return None;
    }
    DEVICES
        .iter()
        .find(|device| device.matcher().matches(endpoint))
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}
