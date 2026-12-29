//! File-scope `HID` detector rows from `AsusAuraUSBControllerDetect.cpp`.
//!
//! `REGISTER_HID_DETECTOR` rows ignore interface, usage page, and usage.
//! `REGISTER_HID_DETECTOR_IP` rows ignore usage. `REGISTER_HID_DETECTOR_PU`
//! rows ignore interface. `REGISTER_HID_DETECTOR_I` rows ignore usage page and usage.

use openrustygb_driver_api::HidEndpointInfo;

/// ASUS vendor.
pub const AURA_VID: u16 = 0x0B05;

/// Packet family for one detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Use only the exposed `LampArray` collection.
    OmniReceiver,
    /// Uses the dedicated LC III direct frame.
    LiquidCooler,
    /// Addressable Aura controller. Direct packets use `SendDirect`.
    Addressable,
    /// Aura motherboard. Direct mode sends the effect and skips the color packet.
    Mainboard,
    /// Scope, Scope RX, and Scope TKL keyboards. Frame packets, then a read to apply.
    Keyboard,
    /// TUF and the other ROG keyboards. K1 and K5 are not per-LED.
    TufKeyboard,
    /// Aura mice. Gladius II Origin PNK LTD uses a wider mode packet.
    Mouse,
    /// Strix Evolve. Gen 1 feature reports.
    Evolve,
    /// Spatha wired and wireless. Direct color is the Spatha feature report.
    Spatha,
    /// Balteus mats. Usage page `FF06`, usage 1. Interface is not matched.
    Mousemat,
    /// ROG monitors. Usage page `FFA0`, usage 1.
    Monitor,
    /// Aura Terminal. The detector constructs the addressable controller.
    Terminal,
    /// ROG Strix LC. Usage page `00FF`, usage 1.
    StrixLc,
    /// Ryuo and Ryujin. Usage page `FF72`, usage `00A1`.
    Ryuo,
    /// ROG Throne. Interface 0. Usage is not matched.
    Headset,
    /// ROG Ally and Ally X. Interface 2, page `FF31`, usage `0076`.
    Ally,
}

/// One compiled detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    /// Detector name.
    pub name: &'static str,
    /// `USB` vendor.
    pub vendor: u16,
    /// `USB` product.
    pub product: u16,
    /// `HID` interface. Unset when the macro does not match it.
    pub interface: Option<i32>,
    /// Usage page. Unset when the macro does not match it.
    pub usage_page: Option<u16>,
    /// Usage. Unset when the macro does not match it.
    pub usage: Option<u16>,
    /// Packet family.
    pub kind: Kind,
}

const fn row(
    name: &'static str,
    product: u16,
    interface: Option<i32>,
    usage_page: Option<u16>,
    usage: Option<u16>,
    kind: Kind,
) -> Detector {
    Detector {
        name,
        vendor: AURA_VID,
        product,
        interface,
        usage_page,
        usage,
        kind,
    }
}

/// USB registrations, including detection-only families.
pub const DETECTORS: &[Detector] = &[
    row(
        "ASUS ROG Omni Receiver",
        0x1ACE,
        None,
        Some(0x0059),
        Some(1),
        Kind::OmniReceiver,
    ),
    row(
        "ASUS ROG Strix LC III",
        0x1B29,
        None,
        None,
        None,
        Kind::LiquidCooler,
    ),
    row(
        "ASUS ROG Strix Scope NX TKL Moonlight White",
        0x19D0,
        Some(1),
        Some(0xFF00),
        None,
        Kind::Keyboard,
    ),
    row(
        "ASUS ROG Strix XG32VQ",
        0x186E,
        None,
        Some(0xFFA0),
        Some(1),
        Kind::Monitor,
    ),
    row(
        "ASUS Aura Addressable",
        0x1867,
        None,
        None,
        None,
        Kind::Addressable,
    ),
    row(
        "ASUS Aura Addressable",
        0x1872,
        None,
        None,
        None,
        Kind::Addressable,
    ),
    row(
        "ASUS Aura Addressable",
        0x18A3,
        None,
        None,
        None,
        Kind::Addressable,
    ),
    row(
        "ASUS Aura Addressable",
        0x18A5,
        None,
        None,
        None,
        Kind::Addressable,
    ),
    row(
        "ASUS Aura Motherboard",
        0x18F3,
        None,
        None,
        None,
        Kind::Mainboard,
    ),
    row(
        "ASUS Aura Motherboard",
        0x1939,
        None,
        None,
        None,
        Kind::Mainboard,
    ),
    row(
        "ASUS Aura Motherboard",
        0x19AF,
        None,
        None,
        None,
        Kind::Mainboard,
    ),
    row(
        "ASUS Aura Motherboard",
        0x1AA6,
        None,
        None,
        None,
        Kind::Mainboard,
    ),
    row(
        "ASUS Aura Motherboard",
        0x1BED,
        None,
        None,
        None,
        Kind::Mainboard,
    ),
    row(
        "ASUS ROG Strix Scope TKL",
        0x190C,
        Some(1),
        Some(0xFF00),
        None,
        Kind::Keyboard,
    ),
    row(
        "ASUS ROG Strix Scope RX TKL Wireless Deluxe",
        0x1A05,
        Some(1),
        Some(0xFF00),
        None,
        Kind::Keyboard,
    ),
    row(
        "ASUS ROG Strix Scope TKL PNK LTD",
        0x1954,
        Some(1),
        Some(0xFF00),
        None,
        Kind::Keyboard,
    ),
    row(
        "ASUS ROG Azoth USB",
        0x1A83,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Azoth 2.4GHz",
        0x1A85,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Claymore",
        0x184D,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Falchion (Wired)",
        0x193C,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Falchion (Wireless)",
        0x193E,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Flare",
        0x1875,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Flare PNK LTD",
        0x18CF,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Flare CoD Black Ops 4 Edition",
        0x18AF,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Flare II Animate",
        0x19FC,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Flare II",
        0x19FE,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Scope",
        0x18F8,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Scope RX",
        0x1951,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Scope RX EVA-02 Edition",
        0x1B12,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Scope NX Wireless Deluxe USB",
        0x19F6,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Scope NX Wireless Deluxe 2.4GHz",
        0x19F8,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Scope II",
        0x1AB3,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Scope II RX",
        0x1AB5,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Scope II 96 Wireless USB",
        0x1AAE,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Strix Scope II 96 RX Wireless USB",
        0x1B78,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS TUF Gaming K1",
        0x1945,
        Some(2),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS TUF Gaming K3",
        0x194B,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS TUF Gaming K3 GEN II",
        0x1B30,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS TUF Gaming K5",
        0x1899,
        Some(2),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS TUF Gaming K7",
        0x18AA,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS TUF Gaming K3 GEN II MIKU EDITION",
        0x1C5E,
        Some(1),
        Some(0xFF00),
        None,
        Kind::TufKeyboard,
    ),
    row(
        "ASUS ROG Gladius II Core",
        0x18DD,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius II",
        0x1845,
        Some(2),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius II Origin",
        0x1877,
        Some(2),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius II Origin PNK LTD",
        0x18CD,
        Some(2),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius II Origin COD",
        0x18B1,
        Some(2),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius II Wireless",
        0x189E,
        Some(1),
        Some(0xFF13),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius II Wireless",
        0x18A0,
        Some(2),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius III",
        0x197B,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius III Core",
        0x1C8D,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius III Wireless USB",
        0x197D,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius III Wireless 2.4Ghz",
        0x197F,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius III Wireless Bluetooth",
        0x1981,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius III Wireless AimPoint USB",
        0x1A70,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Gladius III Wireless AimPoint 2.4Ghz",
        0x1A72,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Chakram (Wireless)",
        0x18E5,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "Asus ROG Chakram (Wired)",
        0x18E3,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "Asus ROG Chakram Core",
        0x1958,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "Asus ROG Chakram X USB",
        0x1A18,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "Asus ROG Chakram X 2.4GHz",
        0x1A1A,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "Asus ROG Spatha X USB",
        0x1977,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "Asus ROG Spatha X 2.4GHz",
        0x1979,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "Asus ROG Spatha X Dock",
        0x1979,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Pugio",
        0x1846,
        Some(2),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Pugio II (Wired)",
        0x1906,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Pugio II (Wireless)",
        0x1908,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Strix Impact",
        0x1847,
        Some(2),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Strix Impact II",
        0x18E1,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Strix Impact II Gundam",
        0x189E,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Strix Impact II Electro Punk",
        0x1956,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Strix Impact II Moonlight White",
        0x19D2,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Strix Impact II Wireless USB",
        0x1947,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Strix Impact II Wireless 2.4 Ghz",
        0x1949,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Strix Impact III",
        0x1A88,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Keris",
        0x195C,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Keris Wireless USB",
        0x195E,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Keris Wireless 2.4Ghz",
        0x1960,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Keris Wireless Bluetooth",
        0x1962,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Keris Wireless AimPoint USB",
        0x1A66,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Keris Wireless AimPoint 2.4Ghz",
        0x1A68,
        Some(0),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS TUF Gaming M3",
        0x1910,
        Some(1),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS TUF Gaming M3 Gen II",
        0x1A9B,
        Some(2),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS TUF Gaming M5",
        0x1898,
        Some(2),
        Some(0xFF01),
        None,
        Kind::Mouse,
    ),
    row(
        "ASUS ROG Strix Evolve",
        0x185B,
        Some(1),
        Some(0x0008),
        None,
        Kind::Evolve,
    ),
    row(
        "ASUS ROG Spatha Wired",
        0x181C,
        Some(1),
        Some(0x0008),
        None,
        Kind::Spatha,
    ),
    row(
        "ASUS ROG Spatha Wireless",
        0x1824,
        Some(1),
        Some(0x0008),
        None,
        Kind::Spatha,
    ),
    row(
        "ASUS ROG Balteus",
        0x1891,
        None,
        Some(0xFF06),
        Some(0x0001),
        Kind::Mousemat,
    ),
    row(
        "ASUS ROG Balteus Qi",
        0x1890,
        None,
        Some(0xFF06),
        Some(0x0001),
        Kind::Mousemat,
    ),
    row(
        "ASUS ROG Strix XG27AQ",
        0x198C,
        None,
        Some(0xFFA0),
        Some(0x0001),
        Kind::Monitor,
    ),
    row(
        "ASUS ROG Strix XG27AQM",
        0x19BB,
        None,
        Some(0xFFA0),
        Some(0x0001),
        Kind::Monitor,
    ),
    row(
        "ASUS ROG Strix XG279Q",
        0x1919,
        None,
        Some(0xFFA0),
        Some(0x0001),
        Kind::Monitor,
    ),
    row(
        "ASUS ROG Strix XG27W",
        0x1933,
        None,
        Some(0xFFA0),
        Some(0x0001),
        Kind::Monitor,
    ),
    row(
        "ASUS ROG Strix XG32VC",
        0x1968,
        None,
        Some(0xFFA0),
        Some(0x0001),
        Kind::Monitor,
    ),
    row(
        "ASUS ROG PG32UQ",
        0x19B9,
        None,
        Some(0xFFA0),
        Some(0x0001),
        Kind::Monitor,
    ),
    row(
        "ASUS ROG AURA Terminal",
        0x1889,
        None,
        None,
        None,
        Kind::Terminal,
    ),
    row(
        "ASUS ROG Strix LC",
        0x879E,
        None,
        Some(0x00FF),
        Some(0x0001),
        Kind::StrixLc,
    ),
    row(
        "ASUS ROG Ryuo AIO",
        0x1887,
        None,
        Some(0xFF72),
        Some(0x00A1),
        Kind::Ryuo,
    ),
    row(
        "ASUS ROG Ryujin AIO",
        0x18AE,
        None,
        Some(0xFF72),
        Some(0x00A1),
        Kind::Ryuo,
    ),
    row(
        "ASUS ROG Throne",
        0x18D9,
        Some(0),
        None,
        None,
        Kind::Headset,
    ),
    row(
        "ASUS ROG Throne QI",
        0x18C5,
        Some(0),
        None,
        None,
        Kind::Headset,
    ),
    row(
        "ASUS ROG Throne QI GUNDAM",
        0x1994,
        Some(0),
        None,
        None,
        Kind::Headset,
    ),
    row(
        "ASUS ROG Ally",
        0x1ABE,
        Some(2),
        Some(0xFF31),
        Some(0x0076),
        Kind::Ally,
    ),
    row(
        "ASUS ROG Ally X",
        0x1B4C,
        Some(2),
        Some(0xFF31),
        Some(0x0076),
        Kind::Ally,
    ),
];

/// First matching row. A field left unset is not compared.
#[must_use]
pub fn match_detector(endpoint: &HidEndpointInfo) -> Option<&'static Detector> {
    DETECTORS
        .iter()
        .find(|detector| row_matches(detector, endpoint))
}

pub(crate) fn row_matches(detector: &Detector, endpoint: &HidEndpointInfo) -> bool {
    endpoint.vendor_id == detector.vendor
        && endpoint.product_id == detector.product
        && detector
            .interface
            .is_none_or(|interface| endpoint.interface_number == interface)
        && detector
            .usage_page
            .is_none_or(|page| endpoint.usage_page == page)
        && detector.usage.is_none_or(|usage| endpoint.usage == usage)
}

/// `true` for the TUF K1 and K5, which store a zero LED index.
#[must_use]
pub fn tuf_per_led(product: u16) -> bool {
    product != 0x1945 && product != 0x1899
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use openrustygb_driver_api::HidEndpointInfo;

    use super::{AURA_VID, DETECTORS, Kind, match_detector, row_matches, tuf_per_led};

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
    fn ninety_nine_rows_and_plain_detectors_ignore_interface_and_usage() {
        assert_eq!(DETECTORS.len(), 103);
        let board = endpoint(AURA_VID, 0x1867, 7, 0x0001, 0x0002);
        assert_eq!(match_detector(&board).unwrap().kind, Kind::Addressable);
        let foreign = endpoint(0x046D, 0x1867, 0, 0, 0);
        assert!(match_detector(&foreign).is_none());
        assert!(!tuf_per_led(0x1945));
        assert!(!tuf_per_led(0x1899));
        assert!(tuf_per_led(0x194B));
    }

    #[test]
    fn usage_page_rows_and_the_shared_spatha_pid_follow_the_macro() {
        let keyboard = endpoint(AURA_VID, 0x190C, 1, 0xFF00, 0x0004);
        assert_eq!(match_detector(&keyboard).unwrap().kind, Kind::Keyboard);
        let wrong_page = endpoint(AURA_VID, 0x190C, 1, 0xFF01, 0);
        assert!(match_detector(&wrong_page).is_none());
        let ally = endpoint(AURA_VID, 0x1ABE, 2, 0xFF31, 0x0076);
        assert_eq!(match_detector(&ally).unwrap().kind, Kind::Ally);
        let ally_usage = endpoint(AURA_VID, 0x1ABE, 2, 0xFF31, 0x0001);
        assert!(match_detector(&ally_usage).is_none());
        let spatha = endpoint(AURA_VID, 0x1979, 0, 0xFF01, 0x0009);
        let names: Vec<_> = DETECTORS
            .iter()
            .filter(|row| row_matches(row, &spatha))
            .map(|row| row.name)
            .collect();
        assert_eq!(names.len(), 2);
        assert_eq!(match_detector(&spatha).unwrap().name, names[0]);
        assert!(names[0].contains("2.4"));
    }
}
