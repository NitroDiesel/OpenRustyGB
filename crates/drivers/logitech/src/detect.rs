//! File-scope `HID` detector rows from `LogitechControllerDetect.cpp`.
//!
//! A field left unset is not compared. Rows with no vendor and no product are generic.
//! Specific rows run first. One specific vendor and product hit skips every generic row
//! for that endpoint, including a specific row whose interface does not match.

use openrustygb_driver_api::HidEndpointInfo;

/// Logitech vendor id `046D`.
pub const LOGITECH_VID: u16 = 0x046D;
/// X56 vendor id `0738`.
pub const X56_VID: u16 = 0x0738;

/// Native detect function for a row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// `DetectLogitechHIDPP20`.
    Hidpp,
    /// `DetectLogitechKeyboardG213`.
    G213,
    /// `DetectLogitechKeyboardG810`.
    G810,
    /// `DetectLogitechKeyboardG815`.
    G815,
    /// `DetectLogitechKeyboardG910`.
    G910,
    /// `DetectLogitechKeyboardGPro`.
    GPro,
    /// `DetectLogitechKeyboardG915`.
    G915,
    /// `DetectLogitechKeyboardG915Receiver2`.
    G915Receiver2,
    /// `DetectLogitechKeyboardG915Wired`.
    G915Wired,
    /// `DetectLogitechMouseG203`.
    G203,
    /// `DetectLogitechMouseG203L`.
    G203L,
    /// `DetectLogitechMouseG303`.
    G303,
    /// `DetectLogitechMouseG403`.
    G403,
    /// `DetectLogitechMouseG600`.
    G600,
    /// `DetectLogitechMouseGPRO`.
    GProMouse,
    /// `DetectLogitechG933`.
    G933,
    /// `DetectLogitechX56`.
    X56,
    /// `DetectLogitechLightspeedReceiver`.
    Lightspeed,
    /// `DetectLogitechWireless`.
    Wireless,
    /// `DetectLogitechWired`.
    Wired,
}

/// One compiled detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    /// Detector name.
    pub name: &'static str,
    /// `USB` vendor. Unset means any vendor.
    pub vendor: Option<u16>,
    /// `USB` product. Unset means any product.
    pub product: Option<u16>,
    /// Interface. Unset means any interface.
    pub interface: Option<i32>,
    /// Usage page. Unset means any page.
    pub usage_page: Option<u16>,
    /// Usage. Unset means any usage.
    pub usage: Option<u16>,
    /// Native detect function.
    pub kind: Kind,
}

const fn row(
    name: &'static str,
    vendor: Option<u16>,
    product: Option<u16>,
    interface: Option<i32>,
    usage_page: Option<u16>,
    usage: Option<u16>,
    kind: Kind,
) -> Detector {
    Detector {
        name,
        vendor,
        product,
        interface,
        usage_page,
        usage,
        kind,
    }
}

/// Compiled rows in source order.
pub static DETECTORS: &[Detector] = &[
    row(
        "Logitech HID++ 2.0",
        None,
        None,
        None,
        Some(0xFF00),
        Some(0x0002),
        Kind::Hidpp,
    ),
    row(
        "Logitech HID++ 2.0",
        None,
        None,
        None,
        Some(0xFF43),
        None,
        Kind::Hidpp,
    ),
    row(
        "Logitech HID++ 2.0",
        None,
        None,
        Some(1),
        Some(0xFF00),
        None,
        Kind::Hidpp,
    ),
    row(
        "Logitech HID++ 2.0",
        None,
        None,
        None,
        Some(0xFFA0),
        Some(0x0001),
        Kind::Hidpp,
    ),
    row(
        "Logitech G213",
        Some(0x046D),
        Some(0xC336),
        Some(1),
        Some(0xFF43),
        Some(0x0602),
        Kind::G213,
    ),
    row(
        "Logitech G512",
        Some(0x046D),
        Some(0xC342),
        Some(1),
        Some(0xFF43),
        None,
        Kind::G810,
    ),
    row(
        "Logitech G512 RGB",
        Some(0x046D),
        Some(0xC33C),
        Some(1),
        Some(0xFF43),
        None,
        Kind::G810,
    ),
    row(
        "Logitech G610 Orion",
        Some(0x046D),
        Some(0xC333),
        Some(1),
        Some(0xFF43),
        None,
        Kind::G810,
    ),
    row(
        "Logitech G610 Orion",
        Some(0x046D),
        Some(0xC338),
        Some(1),
        Some(0xFF43),
        None,
        Kind::G810,
    ),
    row(
        "Logitech G810 Orion Spectrum",
        Some(0x046D),
        Some(0xC331),
        Some(1),
        Some(0xFF43),
        None,
        Kind::G810,
    ),
    row(
        "Logitech G810 Orion Spectrum",
        Some(0x046D),
        Some(0xC337),
        Some(1),
        Some(0xFF43),
        None,
        Kind::G810,
    ),
    row(
        "Logitech G813 RGB Mechanical Gaming Keyboard",
        Some(0x046D),
        Some(0xC232),
        Some(1),
        Some(0xFF43),
        None,
        Kind::G815,
    ),
    row(
        "Logitech G815 RGB Mechanical Gaming Keyboard",
        Some(0x046D),
        Some(0xC33F),
        Some(1),
        Some(0xFF43),
        None,
        Kind::G815,
    ),
    row(
        "Logitech G910 Orion Spark",
        Some(0x046D),
        Some(0xC32B),
        Some(1),
        Some(0xFF43),
        None,
        Kind::G910,
    ),
    row(
        "Logitech G910 Orion Spectrum",
        Some(0x046D),
        Some(0xC335),
        Some(1),
        Some(0xFF43),
        None,
        Kind::G910,
    ),
    row(
        "Logitech G Pro RGB Mechanical Gaming Keyboard",
        Some(0x046D),
        Some(0xC339),
        Some(1),
        Some(0xFF43),
        None,
        Kind::GPro,
    ),
    row(
        "Logitech G915 Wireless RGB Mechanical Gaming Keyboard",
        Some(0x046D),
        Some(0xC541),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::G915,
    ),
    row(
        "Logitech G915 Wireless RGB Mechanical Gaming Keyboard (Receiver 2)",
        Some(0x046D),
        Some(0xC547),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::G915Receiver2,
    ),
    row(
        "Logitech G915 Wireless RGB Mechanical Gaming Keyboard (Wired)",
        Some(0x046D),
        Some(0xC33E),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::G915Wired,
    ),
    row(
        "Logitech G915TKL Wireless RGB Mechanical Gaming Keyboard",
        Some(0x046D),
        Some(0xC545),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::G915,
    ),
    row(
        "Logitech G915TKL Wireless RGB Mechanical Gaming Keyboard (Wired)",
        Some(0x046D),
        Some(0xC343),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::G915Wired,
    ),
    row(
        "Logitech HID++ 2.0 (C547 receiver)",
        Some(0x046D),
        Some(0xC547),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Hidpp,
    ),
    row(
        "Logitech G203 Prodigy",
        Some(0x046D),
        Some(0xC084),
        Some(1),
        Some(0xFF00),
        None,
        Kind::G203,
    ),
    row(
        "Logitech G203 Lightsync",
        Some(0x046D),
        Some(0xC092),
        Some(1),
        Some(0xFF00),
        Some(0x0002),
        Kind::G203L,
    ),
    row(
        "Logitech G203 Lightsync",
        Some(0x046D),
        Some(0xC09D),
        Some(1),
        Some(0xFF00),
        Some(0x0002),
        Kind::G203L,
    ),
    row(
        "Logitech G303 Daedalus Apex",
        Some(0x046D),
        Some(0xC080),
        Some(1),
        Some(0xFF00),
        None,
        Kind::G303,
    ),
    row(
        "Logitech G403 HERO",
        Some(0x046D),
        Some(0xC08F),
        Some(1),
        Some(0xFF00),
        None,
        Kind::G403,
    ),
    row(
        "Logitech G600 Gaming Mouse",
        Some(0x046D),
        Some(0xC24A),
        Some(1),
        Some(0xFF80),
        None,
        Kind::G600,
    ),
    row(
        "Logitech G Pro Gaming Mouse",
        Some(0x046D),
        Some(0xC085),
        Some(1),
        Some(0xFF00),
        None,
        Kind::GProMouse,
    ),
    row(
        "Logitech G Pro HERO Gaming Mouse",
        Some(0x046D),
        Some(0xC08C),
        Some(1),
        Some(0xFF00),
        None,
        Kind::GProMouse,
    ),
    row(
        "Logitech G933 Lightsync Headset",
        Some(0x046D),
        Some(0x0A5B),
        Some(3),
        Some(0xFF43),
        Some(0x0202),
        Kind::G933,
    ),
    row(
        "Logitech X56 Rhino Hotas Joystick",
        Some(0x0738),
        Some(0x2221),
        Some(2),
        Some(0xFF00),
        Some(0x0001),
        Kind::X56,
    ),
    row(
        "Logitech X56 Rhino Hotas Throttle",
        Some(0x0738),
        Some(0xA221),
        Some(2),
        Some(0xFF00),
        Some(0x0001),
        Kind::X56,
    ),
    row(
        "Logitech X56 Rhino Hotas Joystick",
        Some(0x0738),
        Some(0x2221),
        Some(2),
        Some(0xFF00),
        Some(0x0003),
        Kind::X56,
    ),
    row(
        "Logitech X56 Rhino Hotas Throttle",
        Some(0x0738),
        Some(0xA221),
        Some(2),
        Some(0xFF00),
        Some(0x0003),
        Kind::X56,
    ),
    row(
        "Logitech Lightspeed Receiver",
        Some(0x046D),
        Some(0xC539),
        Some(2),
        Some(0xFF00),
        Some(0x0001),
        Kind::Lightspeed,
    ),
    row(
        "Logitech G Powerplay Mousepad",
        Some(0x046D),
        Some(0xC53A),
        Some(2),
        Some(0xFF00),
        Some(0x0001),
        Kind::Lightspeed,
    ),
    row(
        "Logitech G403 Wireless Gaming Mouse",
        Some(0x046D),
        Some(0x405D),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wireless,
    ),
    row(
        "Logitech G502 Wireless Gaming Mouse",
        Some(0x046D),
        Some(0x407F),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wireless,
    ),
    row(
        "Logitech G703 Wireless Gaming Mouse",
        Some(0x046D),
        Some(0x4070),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wireless,
    ),
    row(
        "Logitech G703 HERO Wireless Gaming Mouse",
        Some(0x046D),
        Some(0x4086),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wireless,
    ),
    row(
        "Logitech G900 Wireless Gaming Mouse",
        Some(0x046D),
        Some(0x4053),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wireless,
    ),
    row(
        "Logitech G903 Wireless Gaming Mouse",
        Some(0x046D),
        Some(0x4067),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wireless,
    ),
    row(
        "Logitech G903 HERO Wireless Gaming Mouse",
        Some(0x046D),
        Some(0x4087),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wireless,
    ),
    row(
        "Logitech G Pro Wireless Gaming Mouse",
        Some(0x046D),
        Some(0x4079),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wireless,
    ),
    row(
        "Logitech Powerplay Mat",
        Some(0x046D),
        Some(0x405F),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wireless,
    ),
    row(
        "Logitech G502 Wireless Gaming Mouse (wired)",
        Some(0x046D),
        Some(0xC08D),
        None,
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G502 Proteus Spectrum Gaming Mouse",
        Some(0x046D),
        Some(0xC332),
        Some(1),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G502 HERO Gaming Mouse",
        Some(0x046D),
        Some(0xC08B),
        Some(1),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G403 Prodigy Gaming Mouse",
        Some(0x046D),
        Some(0xC083),
        Some(1),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G403 Wireless Gaming Mouse (wired)",
        Some(0x046D),
        Some(0xC082),
        Some(1),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G703 Wireless Gaming Mouse (wired)",
        Some(0x046D),
        Some(0xC087),
        Some(1),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G703 HERO Wireless Gaming Mouse (wired)",
        Some(0x046D),
        Some(0xC090),
        None,
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G900 Wireless Gaming Mouse (wired)",
        Some(0x046D),
        Some(0xC081),
        Some(1),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G903 Wireless Gaming Mouse (wired)",
        Some(0x046D),
        Some(0xC086),
        Some(1),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G903 HERO Wireless Gaming Mouse (wired)",
        Some(0x046D),
        Some(0xC091),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G Pro Wireless Gaming Mouse (wired)",
        Some(0x046D),
        Some(0xC088),
        Some(2),
        Some(0xFF00),
        Some(0x0002),
        Kind::Wired,
    ),
    row(
        "Logitech G633 Gaming Headset",
        Some(0x046D),
        Some(0x0A5C),
        Some(3),
        Some(0xFF43),
        Some(0x0202),
        Kind::Wired,
    ),
    row(
        "Logitech G635 Gaming Headset",
        Some(0x046D),
        Some(0x0A89),
        Some(3),
        Some(0xFF43),
        Some(0x0202),
        Kind::Wired,
    ),
    row(
        "Logitech G733 Gaming Headset",
        Some(0x046D),
        Some(0x0AB5),
        Some(3),
        Some(0xFF43),
        Some(0x0202),
        Kind::Wired,
    ),
    row(
        "Logitech G733 Gaming Headset",
        Some(0x046D),
        Some(0x0AFE),
        Some(3),
        Some(0xFF43),
        Some(0x0202),
        Kind::Wired,
    ),
    row(
        "Logitech G733 Gaming Headset",
        Some(0x046D),
        Some(0x0B1F),
        Some(3),
        Some(0xFF43),
        Some(0x0202),
        Kind::Wired,
    ),
    row(
        "Logitech G935 Gaming Headset",
        Some(0x046D),
        Some(0x0A87),
        Some(3),
        Some(0xFF43),
        Some(0x0202),
        Kind::Wired,
    ),
];

fn is_specific(detector: &Detector) -> bool {
    detector.vendor.is_some() || detector.product.is_some()
}

fn matching_id(detector: &Detector, endpoint: &HidEndpointInfo) -> bool {
    detector
        .vendor
        .is_some_and(|vendor| vendor == endpoint.vendor_id)
        && detector
            .product
            .is_none_or(|product| product == endpoint.product_id)
}

fn compares(detector: &Detector, endpoint: &HidEndpointInfo) -> bool {
    detector
        .vendor
        .is_none_or(|vendor| vendor == endpoint.vendor_id)
        && detector
            .product
            .is_none_or(|product| product == endpoint.product_id)
        && detector
            .interface
            .is_none_or(|interface| endpoint.interface_number == interface)
        && detector
            .usage_page
            .is_none_or(|page| endpoint.usage_page == page)
        && detector.usage.is_none_or(|usage| endpoint.usage == usage)
}

/// Rows that `RunHIDDetector` would call for this endpoint.
#[must_use]
pub fn active_detectors(endpoint: &HidEndpointInfo) -> Vec<&'static Detector> {
    let specific_id = DETECTORS
        .iter()
        .any(|detector| is_specific(detector) && matching_id(detector, endpoint));
    DETECTORS
        .iter()
        .filter(|detector| {
            let class_ok = if specific_id {
                is_specific(detector)
            } else {
                !is_specific(detector)
            };
            class_ok && compares(detector, endpoint)
        })
        .collect()
}

/// First active row.
#[must_use]
pub fn match_detector(endpoint: &HidEndpointInfo) -> Option<&'static Detector> {
    active_detectors(endpoint).into_iter().next()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use openrustygb_driver_api::HidEndpointInfo;

    use super::{DETECTORS, Kind, LOGITECH_VID, active_detectors};

    fn endpoint(
        vendor: u16,
        product: u16,
        interface: i32,
        page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::<[u8]>::from([1u8].as_slice()),
            vendor,
            product,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn sixty_three_rows_and_specific_rows_skip_generic_hidpp() {
        assert_eq!(DETECTORS.len(), 63);
        let keyboard = endpoint(LOGITECH_VID, 0xC336, 1, 0xFF43, 0x0602);
        let rows = active_detectors(&keyboard);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].kind, Kind::G213);
        let wrong_interface = endpoint(LOGITECH_VID, 0xC336, 0, 0xFF43, 0x0602);
        assert_eq!(active_detectors(&wrong_interface).len(), 0);
        let generic = endpoint(LOGITECH_VID, 0x0001, 0, 0xFF43, 0x0009);
        assert_eq!(active_detectors(&generic)[0].kind, Kind::Hidpp);
        let foreign = endpoint(0x1234, 0x0001, 0, 0xFF00, 0x0002);
        assert_eq!(active_detectors(&foreign)[0].kind, Kind::Hidpp);
        assert_eq!(
            active_detectors(&endpoint(0x1234, 0x0001, 0, 0x0001, 0)).len(),
            0
        );
    }

    #[test]
    fn shared_c547_and_x56_usages() {
        let shared = endpoint(LOGITECH_VID, 0xC547, 2, 0xFF00, 2);
        let kinds: Vec<Kind> = active_detectors(&shared)
            .iter()
            .map(|row| row.kind)
            .collect();
        assert!(kinds.contains(&Kind::G915Receiver2));
        assert!(kinds.contains(&Kind::Hidpp));
        let stick = endpoint(0x0738, 0x2221, 2, 0xFF00, 1);
        assert_eq!(active_detectors(&stick)[0].kind, Kind::X56);
        assert_eq!(
            active_detectors(&endpoint(0x0738, 0x2221, 2, 0xFF00, 3))[0].usage,
            Some(3)
        );
        assert_eq!(
            active_detectors(&endpoint(0x0738, 0x2221, 2, 0xFF00, 2)).len(),
            0
        );
    }
}
