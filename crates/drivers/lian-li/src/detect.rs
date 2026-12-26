//! Startup detector rows from `LianLiControllerDetect.cpp`.
//!
//! `DetectLianLiUniHub_AL10` is not in this table. It is a function-local static
//! created the first time an AL `HID` device reports firmware `v1.0`.

use openrustygb_driver_api::HidEndpointInfo;

/// ENE vendor used by the Uni Hub, Strimer, and hub `HID` rows.
pub const ENE_VID: u16 = 0x0CF2;
/// Nuvoton vendor used by the universal screen and GA II coolers.
pub const NUVOTON_VID: u16 = 0x0416;

/// Packet family for one startup registration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Original Uni Hub. Raw `USB` control transfers, product `7750`.
    UniHub,
    /// 8.8 inch universal screen. Raw `USB` bulk writes, product `8050`.
    Screen,
    /// Uni Hub SL. The detector keeps the controller only when the version is `v1.8`.
    Sl,
    /// Uni Hub AL `HID`. Firmware `v1.7` stays here. Firmware `v1.0` hands off to AL10.
    Al,
    /// SL V2, AL V2, and SL V2 v0.5 share one controller.
    SlV2,
    /// SL Infinity.
    Infinity,
    /// Strimer L Connect.
    Strimer,
    /// GA II Trinity and GA II Trinity Performance. Usage is not matched.
    Gaii,
}

/// What the AL firmware string does. Comparison is exact, the same as `std::string` equality.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AlFirmware {
    /// `v1.7` keeps the `HID` controller.
    Hid,
    /// `v1.0` deletes the `HID` controller and constructs the AL10 `USB` detector.
    LibusbAl10,
    /// Any other string deletes the controller and registers nothing.
    Drop,
}

/// One file-scope detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    /// Detector name.
    pub name: &'static str,
    /// `USB` vendor.
    pub vendor: u16,
    /// `USB` product.
    pub product: u16,
    /// `HID` interface. `USB` rows leave this unset.
    pub interface: Option<i32>,
    /// Usage page. `REGISTER_HID_DETECTOR_I` and `USB` rows leave this unset.
    pub usage_page: Option<u16>,
    /// Usage. `REGISTER_HID_DETECTOR_I` and `USB` rows leave this unset.
    pub usage: Option<u16>,
    /// Packet family.
    pub kind: Kind,
    /// `true` when the row is a libusb detector rather than `HID`.
    pub usb: bool,
}

const fn usb(name: &'static str, vendor: u16, product: u16, kind: Kind) -> Detector {
    Detector {
        name,
        vendor,
        product,
        interface: None,
        usage_page: None,
        usage: None,
        kind,
        usb: true,
    }
}

const fn hid_i(
    name: &'static str,
    vendor: u16,
    product: u16,
    interface: i32,
    kind: Kind,
) -> Detector {
    Detector {
        name,
        vendor,
        product,
        interface: Some(interface),
        usage_page: None,
        usage: None,
        kind,
        usb: false,
    }
}

const fn hid_ipu(
    name: &'static str,
    vendor: u16,
    product: u16,
    interface: i32,
    kind: Kind,
) -> Detector {
    Detector {
        name,
        vendor,
        product,
        interface: Some(interface),
        usage_page: Some(0xFF72),
        usage: Some(0xA1),
        kind,
        usb: false,
    }
}

/// File-scope rows, in source order. The AL10 detector is absent.
pub const DETECTORS: &[Detector] = &[
    usb("Lian Li Uni Hub", ENE_VID, 0x7750, Kind::UniHub),
    usb(
        "Lian Li Universal Screen",
        NUVOTON_VID,
        0x8050,
        Kind::Screen,
    ),
    hid_ipu("Lian Li Uni Hub - SL", ENE_VID, 0xA100, 1, Kind::Sl),
    hid_ipu("Lian Li Uni Hub - AL", ENE_VID, 0xA101, 1, Kind::Al),
    hid_ipu("Lian Li Uni Hub - SL V2", ENE_VID, 0xA103, 1, Kind::SlV2),
    hid_ipu("Lian Li Uni Hub - AL V2", ENE_VID, 0xA104, 1, Kind::SlV2),
    hid_ipu(
        "Lian Li Uni Hub - SL V2 v0.5",
        ENE_VID,
        0xA105,
        1,
        Kind::SlV2,
    ),
    hid_ipu(
        "Lian Li Uni Hub - SL Infinity",
        ENE_VID,
        0xA102,
        1,
        Kind::Infinity,
    ),
    hid_ipu(
        "Lian Li Strimer L Connect",
        ENE_VID,
        0xA200,
        1,
        Kind::Strimer,
    ),
    hid_i("Lian Li GA II Trinity", NUVOTON_VID, 0x7373, 2, Kind::Gaii),
    hid_i(
        "Lian Li GA II Trinity Performance",
        NUVOTON_VID,
        0x7371,
        2,
        Kind::Gaii,
    ),
];

/// First `HID` row. Usage page and usage are ignored when the row has none.
#[must_use]
pub fn match_hid(endpoint: &HidEndpointInfo) -> Option<&'static Detector> {
    DETECTORS.iter().find(|detector| {
        !detector.usb
            && endpoint.vendor_id == detector.vendor
            && endpoint.product_id == detector.product
            && detector.interface == Some(endpoint.interface_number)
            && detector
                .usage_page
                .is_none_or(|page| endpoint.usage_page == page)
            && detector.usage.is_none_or(|usage| endpoint.usage == usage)
    })
}

/// First libusb row for a vendor and product. This does not open the device.
#[must_use]
pub fn match_usb(vendor: u16, product: u16) -> Option<&'static Detector> {
    DETECTORS
        .iter()
        .find(|detector| detector.usb && detector.vendor == vendor && detector.product == product)
}

/// SL keeps its controller only for the exact string `v1.8`.
#[must_use]
pub fn sl_keeps_controller(version: &str) -> bool {
    version == "v1.8"
}

/// AL firmware gate. `v1.0` is the only string that registers AL10.
#[must_use]
pub fn al_firmware(version: &str) -> AlFirmware {
    match version {
        "v1.7" => AlFirmware::Hid,
        "v1.0" => AlFirmware::LibusbAl10,
        _ => AlFirmware::Drop,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use openrustygb_driver_api::HidEndpointInfo;

    use super::{
        AlFirmware, DETECTORS, ENE_VID, Kind, NUVOTON_VID, al_firmware, match_hid, match_usb,
        sl_keeps_controller,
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
    fn startup_table_has_eleven_rows_and_excludes_al10() {
        assert_eq!(DETECTORS.len(), 11);
        assert!(
            DETECTORS
                .iter()
                .all(|row| row.product != 0xA101 || row.kind == Kind::Al)
        );
        assert!(match_usb(ENE_VID, 0xA101).is_none());
        assert_eq!(match_usb(ENE_VID, 0x7750).unwrap().kind, Kind::UniHub);
        assert_eq!(match_usb(NUVOTON_VID, 0x8050).unwrap().kind, Kind::Screen);
        assert!(match_usb(0x046D, 0x7750).is_none());
    }

    #[test]
    fn interface_only_ignores_usage_and_ipu_requires_page_and_usage() {
        let gaii = endpoint(NUVOTON_VID, 0x7373, 2, 0x0001, 0x0002);
        assert_eq!(match_hid(&gaii).unwrap().kind, Kind::Gaii);
        let wrong_usage = endpoint(ENE_VID, 0xA100, 1, 0xFF72, 0x00A0);
        assert!(match_hid(&wrong_usage).is_none());
        let wrong_page = endpoint(ENE_VID, 0xA100, 1, 0xFF00, 0x00A1);
        assert!(match_hid(&wrong_page).is_none());
        let sl = endpoint(ENE_VID, 0xA100, 1, 0xFF72, 0x00A1);
        assert_eq!(match_hid(&sl).unwrap().kind, Kind::Sl);
        assert!(!sl_keeps_controller("v1.80"));
        assert!(sl_keeps_controller("v1.8"));
        assert_eq!(al_firmware("v1.7"), AlFirmware::Hid);
        assert_eq!(al_firmware("v1.0"), AlFirmware::LibusbAl10);
        assert_eq!(al_firmware("v1.0 "), AlFirmware::Drop);
    }
}
