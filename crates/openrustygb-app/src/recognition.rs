//! Dedicated lighting routes are isolated from older family writers.
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo};

type Identities = &'static [(HidDeviceMatch, &'static str)];

const TABLES: &[(&str, Identities)] = &[
    (
        "alienware-monitor",
        openrustygb_driver_alienware_monitor::DEDICATED_LIGHTING,
    ),
    (
        "cooler-master",
        openrustygb_driver_cooler_master::DEDICATED_LIGHTING,
    ),
    (
        "ducky-keyboard",
        openrustygb_driver_ducky_keyboard::DEDICATED_LIGHTING,
    ),
    (
        "evision-keyboard",
        openrustygb_driver_evision_keyboard::DEDICATED_LIGHTING,
    ),
    ("holtek", openrustygb_driver_holtek::DEDICATED_LIGHTING),
    (
        "lenovo-usb",
        openrustygb_driver_lenovo_usb::DEDICATED_LIGHTING,
    ),
    (
        "nzxt-hue2",
        openrustygb_driver_nzxt_hue2::DEDICATED_LIGHTING,
    ),
    ("roccat", openrustygb_driver_roccat::DEDICATED_LIGHTING),
];

pub(super) fn selector(vendor: u16, product: u16) -> Option<(HidDeviceMatch, &'static str)> {
    let mut rows = TABLES
        .iter()
        .flat_map(|(_, rows)| rows.iter().copied())
        .chain(
            openrustygb_driver_asus_aura_usb::DETECTORS
                .iter()
                .filter(|d| matches!(d.product, 0x1ace | 0x1b29))
                .map(|d| {
                    (
                        HidDeviceMatch {
                            vendor_id: d.vendor,
                            product_id: d.product,
                            interface_number: d.interface,
                            usage_page: d.usage_page,
                            usage: d.usage,
                        },
                        d.name,
                    )
                }),
        )
        .filter(|(rule, _)| rule.vendor_id == vendor && rule.product_id == product);
    let row = rows.next()?;
    rows.next().is_none().then_some(row)
}

pub(super) fn identify(endpoint: &HidEndpointInfo) -> Option<(&'static str, &'static str)> {
    let mut candidates = TABLES.iter().flat_map(|&(family, rows)| {
        rows.iter()
            .filter_map(move |(rule, name)| rule.matches(endpoint).then_some((family, *name)))
    });
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn identification_never_falls_back_to_a_neighboring_collection() {
        for &(family, rows) in TABLES {
            for &(rule, name) in rows {
                let ep = HidEndpointInfo::new(
                    Arc::from(&b"fixture"[..]),
                    rule.vendor_id,
                    rule.product_id,
                    rule.interface_number.unwrap_or(0),
                    rule.usage_page.unwrap_or(0),
                    rule.usage.unwrap_or(0),
                    None,
                    None,
                    None,
                );
                assert_eq!(identify(&ep), Some((family, name)));
                assert_eq!(
                    selector(rule.vendor_id, rule.product_id),
                    Some((rule, name))
                );
                let mut other = ep.clone();
                other.vendor_id ^= 1;
                assert_eq!(identify(&other), None);
                if rule.interface_number.is_some() {
                    let mut other = ep.clone();
                    other.interface_number ^= 1;
                    assert_eq!(identify(&other), None);
                }
                if rule.usage_page.is_some() {
                    let mut other = ep.clone();
                    other.usage_page ^= 1;
                    assert_eq!(identify(&other), None);
                }
                if rule.usage.is_some() {
                    let mut other = ep.clone();
                    other.usage ^= 1;
                    assert_eq!(identify(&other), None);
                }
            }
        }
    }
}
