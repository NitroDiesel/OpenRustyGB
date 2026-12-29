//! Compiled `REGISTER_HID_DETECTOR` rows from `SteelSeriesControllerDetect.cpp`.

use openrustygb_driver_api::HidEndpointInfo;

/// `SteelSeries` vendor. The Acer Predator Rival 300 uses this vendor too.
pub const STEELSERIES_VID: u16 = 0x1038;

/// Which color protocol a detector constructs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Wired Aerox 3. `SetLightEffectAll` is empty.
    Aerox3,
    /// Wired Aerox 5. The detector passes protocol `AEROX_3` into the Aerox 5 controller.
    Aerox5,
    /// Aerox 3, 5, or 9 wireless controller, including the tethered mode.
    AeroxWireless(AeroxWireless),
    /// Rival 100, 105, 106, and 110.
    Rival100,
    /// Rival 300, including the Acer Predator and the Black Ops edition.
    Rival300,
    /// Rival 600.
    Rival600,
    /// Rival 650, wired and wireless.
    Rival650,
    /// Rival 700 and 710.
    Rival700,
    /// Rival 3, old firmware and current firmware.
    Rival3,
    /// Rival 5. `Save` is empty because the mouse stores the current state itself.
    Rival5,
    /// Sensei and Rival 310.
    Sensei,
    /// Siberia 350.
    Siberia,
    /// `QCK` Prism mats.
    Qck,
    /// Arctis 5 and Arctis 5 v2.
    Arctis5,
    /// Arctis Nova 3.
    Nova3,
    /// Apex 5, 7, 9, Pro, and Pro 3 direct keyboards.
    Apex,
    /// Apex M750.
    ApexM,
    /// Apex 3 full keyboard. The detector constructs the T-zone controller.
    ApexTZone,
    /// Apex 3 `TKL`. The detector constructs the 8-zone controller.
    Apex8Zone,
    /// Apex, Apex Fnatic, and Apex 350.
    OldApex,
}

/// Model half of an Aerox wireless detector.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AeroxWirelessModel {
    /// Rival 3 Wireless uses the unflagged command format, even over its receiver.
    RivalThree,
    /// Aerox 3, including the CS2 Dragon Lore editions.
    Three,
    /// Aerox 3 Gen 2.
    ThreeGen2,
    /// Aerox 5.
    Five,
    /// Aerox 5 Destiny 2 edition.
    FiveDestiny,
    /// Aerox 5 Diablo IV edition.
    FiveDiablo,
    /// Aerox 9. Zone 3 uses command `0x26`.
    Nine,
}

/// Radio versus tethered Aerox wireless protocol.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AeroxWireless {
    /// Which Aerox wireless body the packets follow.
    pub model: AeroxWirelessModel,
    /// `true` when `IsWireless` sets bit 6 of the command byte.
    pub radio: bool,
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
    /// `HID` interface.
    pub interface: i32,
    /// Usage page. `REGISTER_HID_DETECTOR_I` leaves this unset.
    pub usage_page: Option<u16>,
    /// Usage. `REGISTER_HID_DETECTOR_I` leaves this unset.
    pub usage: Option<u16>,
    /// Packet family.
    pub kind: Kind,
}

const fn iface(name: &'static str, product: u16, interface: i32, kind: Kind) -> Detector {
    Detector {
        name,
        vendor: STEELSERIES_VID,
        product,
        interface,
        usage_page: None,
        usage: None,
        kind,
    }
}

const fn ipu(name: &'static str, product: u16, interface: i32, kind: Kind) -> Detector {
    Detector {
        name,
        vendor: STEELSERIES_VID,
        product,
        interface,
        usage_page: Some(0xFFC0),
        usage: Some(1),
        kind,
    }
}

const fn radio(model: AeroxWirelessModel) -> Kind {
    Kind::AeroxWireless(AeroxWireless { model, radio: true })
}

const fn tethered(model: AeroxWirelessModel) -> Kind {
    Kind::AeroxWireless(AeroxWireless {
        model,
        radio: false,
    })
}

/// Compiled detector rows.
pub const DETECTORS: &[Detector] = &[
    ipu(
        "SteelSeries Rival 3 Wireless",
        0x1830,
        3,
        tethered(AeroxWirelessModel::RivalThree),
    ),
    ipu(
        "SteelSeries Aerox 3 Wireless",
        0x1838,
        3,
        radio(AeroxWirelessModel::Three),
    ),
    ipu(
        "SteelSeries Aerox 3 Wireless Wired",
        0x183A,
        3,
        tethered(AeroxWirelessModel::Three),
    ),
    ipu(
        "SteelSeries Aerox 3 CS2 Dragon Lore Edition Wireless",
        0x1878,
        3,
        radio(AeroxWirelessModel::Three),
    ),
    ipu(
        "SteelSeries Aerox 3 CS2 Dragon Lore Edition Wireless Wired",
        0x187A,
        3,
        tethered(AeroxWirelessModel::Three),
    ),
    ipu(
        "SteelSeries Aerox 3 Wireless Gen 2",
        0x1890,
        3,
        radio(AeroxWirelessModel::ThreeGen2),
    ),
    ipu("SteelSeries Aerox 3 Wired", 0x1836, 3, Kind::Aerox3),
    ipu(
        "SteelSeries Aerox 5 Wireless",
        0x1852,
        3,
        radio(AeroxWirelessModel::Five),
    ),
    ipu(
        "SteelSeries Aerox 5 Wireless Wired",
        0x1854,
        3,
        tethered(AeroxWirelessModel::Five),
    ),
    ipu(
        "SteelSeries Aerox 5 Destiny 2 Edition Wireless",
        0x185C,
        3,
        radio(AeroxWirelessModel::FiveDestiny),
    ),
    ipu(
        "SteelSeries Aerox 5 Destiny 2 Edition Wireless Wired",
        0x185E,
        3,
        tethered(AeroxWirelessModel::FiveDestiny),
    ),
    ipu(
        "SteelSeries Aerox 5 Diablo IV Edition Wireless",
        0x1860,
        3,
        radio(AeroxWirelessModel::FiveDiablo),
    ),
    ipu(
        "SteelSeries Aerox 5 Diablo IV Edition Wireless Wired",
        0x1862,
        3,
        tethered(AeroxWirelessModel::FiveDiablo),
    ),
    ipu("SteelSeries Aerox 5 Wired", 0x1850, 3, Kind::Aerox5),
    ipu(
        "SteelSeries Aerox 9 Wireless",
        0x1858,
        3,
        radio(AeroxWirelessModel::Nine),
    ),
    ipu(
        "SteelSeries Aerox 9 Wireless Wired",
        0x185A,
        3,
        tethered(AeroxWirelessModel::Nine),
    ),
    iface("SteelSeries Rival 100", 0x1702, 0, Kind::Rival100),
    iface(
        "SteelSeries Rival 100 DotA 2 Edition",
        0x170C,
        0,
        Kind::Rival100,
    ),
    iface("SteelSeries Rival 105", 0x1814, 0, Kind::Rival100),
    iface("SteelSeries Rival 106", 0x1816, 0, Kind::Rival100),
    iface("SteelSeries Rival 110", 0x1729, 0, Kind::Rival100),
    iface("SteelSeries Rival 300", 0x1710, 0, Kind::Rival300),
    iface(
        "Acer Predator Gaming Mouse (Rival 300)",
        0x1714,
        0,
        Kind::Rival300,
    ),
    iface(
        "SteelSeries Rival 300 CS:GO Fade Edition",
        0x1394,
        0,
        Kind::Rival300,
    ),
    iface(
        "SteelSeries Rival 300 CS:GO Fade Edition (stm32)",
        0x1716,
        0,
        Kind::Rival300,
    ),
    iface(
        "SteelSeries Rival 300 CS:GO Hyperbeast Edition",
        0x171A,
        0,
        Kind::Rival300,
    ),
    iface(
        "SteelSeries Rival 300 Dota 2 Edition",
        0x1392,
        0,
        Kind::Rival300,
    ),
    iface(
        "SteelSeries Rival 300 HP Omen Edition",
        0x1718,
        0,
        Kind::Rival300,
    ),
    iface(
        "SteelSeries Rival 300 Black Ops Edition",
        0x1710,
        0,
        Kind::Rival300,
    ),
    iface("SteelSeries Rival 310", 0x1720, 0, Kind::Sensei),
    iface(
        "SteelSeries Rival 310 CS:GO Howl Edition",
        0x171E,
        0,
        Kind::Sensei,
    ),
    iface(
        "SteelSeries Rival 310 PUBG Edition",
        0x1736,
        0,
        Kind::Sensei,
    ),
    iface("SteelSeries Rival 600", 0x1724, 0, Kind::Rival600),
    iface(
        "SteelSeries Rival 600 Dota 2 Edition",
        0x172E,
        0,
        Kind::Rival600,
    ),
    iface("SteelSeries Rival 650", 0x172B, 0, Kind::Rival650),
    iface("SteelSeries Rival 650 Wireless", 0x1726, 0, Kind::Rival650),
    iface("SteelSeries Rival 700", 0x1700, 0, Kind::Rival700),
    iface("SteelSeries Rival 710", 0x1730, 0, Kind::Rival700),
    iface(
        "SteelSeries Rival 3 (Old Firmware)",
        0x1824,
        3,
        Kind::Rival3,
    ),
    iface("SteelSeries Rival 3", 0x184C, 3, Kind::Rival3),
    ipu("SteelSeries Rival 5", 0x183C, 0, Kind::Rival5),
    iface("SteelSeries Sensei TEN", 0x1832, 0, Kind::Sensei),
    iface(
        "SteelSeries Sensei TEN CS:GO Neon Rider Edition",
        0x1834,
        0,
        Kind::Sensei,
    ),
    iface("SteelSeries Sensei 310", 0x1722, 0, Kind::Sensei),
    iface("SteelSeries Siberia 350", 0x1229, 3, Kind::Siberia),
    ipu("SteelSeries Arctis Nova 3", 0x12EC, 4, Kind::Nova3),
    iface("SteelSeries Arctis 5", 0x1250, 5, Kind::Arctis5),
    iface("SteelSeries Arctis 5", 0x12AA, 5, Kind::Arctis5),
    iface("SteelSeries QCK Prism Cloth Medium", 0x150A, 0, Kind::Qck),
    iface("SteelSeries QCK Prism Cloth XL", 0x150D, 0, Kind::Qck),
    iface(
        "SteelSeries QCK Prism Cloth XL Destiny Ed.",
        0x151E,
        0,
        Kind::Qck,
    ),
    iface(
        "SteelSeries QCK Prism Cloth XL Destiny 2 Lightfall Ed.",
        0x1520,
        0,
        Kind::Qck,
    ),
    iface(
        "SteelSeries QCK Prism Cloth XL CS:GO Neon Rider Ed.",
        0x1514,
        0,
        Kind::Qck,
    ),
    iface(
        "SteelSeries QCK Prism Cloth XL CS:GO Neo Noir Ed.",
        0x151C,
        0,
        Kind::Qck,
    ),
    iface("SteelSeries QCK Prism Cloth 3XL", 0x1516, 0, Kind::Qck),
    iface("SteelSeries QCK Prism Cloth 4XL", 0x1518, 0, Kind::Qck),
    iface("SteelSeries QCK Prism Cloth 5XL", 0x151A, 0, Kind::Qck),
    iface("SteelSeries Apex 3", 0x161A, 3, Kind::ApexTZone),
    ipu("SteelSeries Apex 3 TKL", 0x1622, 1, Kind::Apex8Zone),
    iface("SteelSeries Apex 5", 0x161C, 1, Kind::Apex),
    iface("SteelSeries Apex 7", 0x1612, 1, Kind::Apex),
    iface("SteelSeries Apex 7 TKL", 0x1618, 1, Kind::Apex),
    iface("SteelSeries Apex 9 TKL", 0x1634, 1, Kind::Apex),
    iface("SteelSeries Apex 9 Mini", 0x1620, 1, Kind::Apex),
    iface("SteelSeries Apex Pro", 0x1610, 1, Kind::Apex),
    iface("SteelSeries Apex Pro TKL", 0x1614, 1, Kind::Apex),
    iface("SteelSeries Apex Pro TKL 2023 Wired", 0x1628, 1, Kind::Apex),
    ipu(
        "SteelSeries Apex Pro TKL 2023 Wireless",
        0x1630,
        3,
        Kind::Apex,
    ),
    ipu(
        "SteelSeries Apex Pro TKL 2023 Wireless",
        0x1632,
        3,
        Kind::Apex,
    ),
    iface(
        "SteelSeries Apex Pro TKL Gen 3 Wired",
        0x1642,
        1,
        Kind::Apex,
    ),
    ipu(
        "SteelSeries Apex Pro TKL Gen 3 Wireless",
        0x1644,
        3,
        Kind::Apex,
    ),
    ipu(
        "SteelSeries Apex Pro TKL Gen 3 Wireless",
        0x1646,
        3,
        Kind::Apex,
    ),
    iface("SteelSeries Apex M750", 0x0616, 2, Kind::ApexM),
    iface(
        "SteelSeries Apex (OG)/Apex Fnatic",
        0x1202,
        0,
        Kind::OldApex,
    ),
    iface("SteelSeries Apex 350", 0x1206, 0, Kind::OldApex),
    iface("SteelSeries Apex Pro 3", 0x1640, 1, Kind::Apex),
];

/// First matching detector. Usage page and usage are ignored when the row has none.
#[must_use]
pub fn match_detector(endpoint: &HidEndpointInfo) -> Option<&'static Detector> {
    DETECTORS
        .iter()
        .find(|detector| row_matches(detector, endpoint))
}

/// Wireless link for a product id registered on the Aerox wireless controller.
#[must_use]
pub fn aerox_wireless_from_product(product: u16) -> Option<AeroxWireless> {
    DETECTORS.iter().find_map(|detector| match detector.kind {
        Kind::AeroxWireless(link) if detector.product == product => Some(link),
        _ => None,
    })
}

pub(crate) fn row_matches(detector: &Detector, endpoint: &HidEndpointInfo) -> bool {
    endpoint.vendor_id == detector.vendor
        && endpoint.product_id == detector.product
        && endpoint.interface_number == detector.interface
        && detector
            .usage_page
            .is_none_or(|page| endpoint.usage_page == page)
        && detector.usage.is_none_or(|usage| endpoint.usage == usage)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use openrustygb_driver_api::HidEndpointInfo;

    use super::{
        AeroxWirelessModel, DETECTORS, Kind, STEELSERIES_VID, match_detector, row_matches,
    };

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
    fn keep_interface_only_and_usage_rows_apart() {
        assert_eq!(DETECTORS.len(), 76);
        let ipu = DETECTORS
            .iter()
            .filter(|row| row.usage_page == Some(0xFFC0) && row.usage == Some(1))
            .count();
        let interface_only = DETECTORS
            .iter()
            .filter(|row| row.usage_page.is_none() && row.usage.is_none())
            .count();
        assert_eq!(ipu + interface_only, DETECTORS.len());
        assert!(ipu > 0 && interface_only > 0);
    }

    #[test]
    fn interface_only_ignores_usage_and_ipu_requires_page_and_usage() {
        let rival = endpoint(STEELSERIES_VID, 0x1702, 0, 0x0001, 0x0002);
        assert_eq!(match_detector(&rival).unwrap().kind, Kind::Rival100);
        let aerox = endpoint(STEELSERIES_VID, 0x1838, 3, 0xFFC0, 2);
        assert!(match_detector(&aerox).is_none());
        let aerox_page = endpoint(STEELSERIES_VID, 0x1838, 3, 0x0001, 1);
        assert!(match_detector(&aerox_page).is_none());
        let aerox_ok = endpoint(STEELSERIES_VID, 0x1838, 3, 0xFFC0, 1);
        assert!(matches!(
            match_detector(&aerox_ok).unwrap().kind,
            Kind::AeroxWireless(link) if link.model == AeroxWirelessModel::Three && link.radio
        ));
        let foreign = endpoint(0x046D, 0x1702, 0, 0, 0);
        assert!(match_detector(&foreign).is_none());
    }

    #[test]
    fn shared_rival_300_pid_and_aerox_9_pid_follow_the_compiled_rows() {
        let rival = endpoint(STEELSERIES_VID, 0x1710, 0, 0xFFC0, 1);
        let names: Vec<_> = DETECTORS
            .iter()
            .filter(|row| row_matches(row, &rival))
            .map(|row| row.name)
            .collect();
        assert_eq!(
            names,
            [
                "SteelSeries Rival 300",
                "SteelSeries Rival 300 Black Ops Edition"
            ]
        );
        assert_eq!(match_detector(&rival).unwrap().name, names[0]);
        let aerox9 = endpoint(STEELSERIES_VID, 0x185A, 3, 0xFFC0, 0);
        assert!(match_detector(&aerox9).is_none());
        let aerox9_ok = endpoint(STEELSERIES_VID, 0x185A, 3, 0xFFC0, 1);
        assert!(matches!(
            match_detector(&aerox9_ok).unwrap().kind,
            Kind::AeroxWireless(link) if link.model == AeroxWirelessModel::Nine && !link.radio
        ));
    }
}
