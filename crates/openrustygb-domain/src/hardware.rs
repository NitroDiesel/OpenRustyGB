//! Searchable registration metadata. A candidate is not a device handle or
//! permission to open a transport. Families own probing and write eligibility.
use std::collections::BTreeMap;
use std::sync::LazyLock;

const PINNED: &str = include_str!("hardware.tsv");
const LOCAL: &str = "HyperX Pulsefire Haste 2 (wired)\tHID\t03F0:0B97\tI=0002 P=FF90 U=FF00\thyperx-pulsefire-haste2\t-";

#[derive(Debug)]
pub struct Registration {
    pub name: &'static str,
    pub transport: &'static str,
    pub ids: &'static str,
    pub selectors: &'static str,
    pub driver: &'static str,
    pub condition: &'static str,
    keywords: String,
}

impl Registration {
    /// These fixed HID identities need a different protocol, layout or safety
    /// check. Identifying a candidate never enables another model's writer.
    #[must_use]
    pub fn dedicated_lighting(&self) -> bool {
        self.transport == "HID"
            && matches!(
                (self.driver, self.ids),
                ("alienware-monitor", "187C:1020")
                    | (
                        "cooler-master",
                        "2516:014F"
                            | "2516:016D"
                            | "2516:0183"
                            | "2516:01EE"
                            | "2516:01F2"
                            | "2516:016F"
                            | "2516:01C3"
                    )
                    | ("asus-aura-usb", "0B05:1ACE" | "0B05:1B29")
                    | ("ducky-keyboard", "04D9:0245")
                    | ("evision-keyboard", "320F:5055" | "320F:50F6")
                    | ("lenovo-usb", "17EF:60D5")
                    | ("holtek", "04D9:A1E8")
                    | ("nzxt-hue2", "1E71:3014")
                    | ("roccat", "1E7D:2E22" | "1E7D:2F09")
            )
    }

    /// Require explicit consent for onboard profiles and potentially retained modes.
    #[must_use]
    pub fn persistent_confirmation(&self) -> bool {
        self.dedicated_lighting()
            && matches!(
                self.driver,
                "cooler-master"
                    | "holtek"
                    | "lenovo-usb"
                    | "nzxt-hue2"
                    | "alienware-monitor"
                    | "ducky-keyboard"
            )
    }

    /// Known restrictions only. No positive assertion of hardware operation.
    #[must_use]
    pub fn restriction(&self) -> &'static str {
        if self.dedicated_lighting() {
            if self.persistent_confirmation() {
                "CLI / may save"
            } else {
                "CLI / direct"
            }
        } else if self.driver == "msi-laptop" && matches!(self.ids, "1038:113A" | "1038:114B") {
            "Offline plan"
        } else if self.driver == "klipsch-lumina" && self.selectors == "-" {
            "Class exclusion"
        } else {
            ""
        }
    }

    fn parse(line: &'static str) -> Self {
        let mut fields = line.split('\t');
        let [name, transport, ids, selectors, driver, condition] =
            std::array::from_fn(|_| fields.next().expect("checked catalog row"));
        assert!(fields.next().is_none());
        Self {
            name,
            transport,
            ids,
            selectors,
            driver,
            condition,
            keywords: line.to_lowercase(),
        }
    }

    /// Source guards describe which registration is applicable on this target.
    /// They do not assert that the host has the required transport or permissions.
    #[must_use]
    pub fn applies_here(&self) -> bool {
        self.condition == "-"
            || self
                .condition
                .split('/')
                .any(|os| os.eq_ignore_ascii_case(std::env::consts::OS))
    }
}

/// Catalog rows include separate interfaces, transport variants and platform registrations.
#[must_use]
pub fn registrations() -> &'static [Registration] {
    static ROWS: LazyLock<Vec<Registration>> = LazyLock::new(|| {
        let mut rows: Vec<_> = PINNED
            .lines()
            .filter(|s| !s.starts_with('#'))
            .chain([LOCAL])
            .map(Registration::parse)
            .collect();
        rows.sort_by_cached_key(|r| r.name.to_lowercase());
        rows
    });
    &ROWS
}

pub fn search(query: &str) -> impl Iterator<Item = &'static Registration> {
    let lower = query.to_lowercase();
    registrations().iter().filter(move |r| {
        lower
            .split_whitespace()
            .all(|token| r.keywords.contains(token))
    })
}

#[derive(Debug, Clone, Copy)]
struct Selectors {
    interface: Option<i32>,
    page: Option<u16>,
    usage: Option<u16>,
}

fn hex(value: &str) -> u16 {
    u16::from_str_radix(value, 16).expect("checked catalog identifier")
}

impl Selectors {
    fn parse(rule: &str) -> Option<Self> {
        let mut s = Self {
            interface: None,
            page: None,
            usage: None,
        };
        for term in rule.split_whitespace() {
            if term == "-" {
                continue;
            }
            let (key, val) = term.split_once('=')?;
            match key {
                "I" => s.interface = Some(i32::from(hex(val))),
                "P" => s.page = Some(hex(val)),
                "U" => s.usage = Some(hex(val)),
                // The HID inventory does not currently report the physical bus.
                _ => return None,
            }
        }
        Some(s)
    }
    fn accepts(self, interface: i32, page: u16, usage: u16) -> bool {
        self.interface.is_none_or(|i| i == interface)
            && self.page.is_none_or(|p| p == page)
            && self.usage.is_none_or(|u| u == usage)
    }
}

type HidIndex = BTreeMap<(u16, u16), Vec<(Selectors, &'static Registration)>>;

/// Only fixed vendor/product pairs with all required selectors satisfied.
/// Generic class detectors and dynamic registrations stay in the catalog.
pub fn hid_candidates(
    vendor: u16,
    product: u16,
    interface: i32,
    page: u16,
    usage: u16,
) -> impl Iterator<Item = &'static Registration> {
    static INDEX: LazyLock<HidIndex> = LazyLock::new(|| {
        let mut index = HidIndex::new();
        for row in registrations()
            .iter()
            .filter(|r| r.transport == "HID" && !r.ids.contains('*'))
        {
            let (vid, pid) = row.ids.split_once(':').expect("checked HID pair");
            if let Some(rule) = Selectors::parse(row.selectors) {
                index
                    .entry((hex(vid), hex(pid)))
                    .or_default()
                    .push((rule, row));
            }
        }
        index
    });
    INDEX
        .get(&(vendor, product))
        .into_iter()
        .flatten()
        .filter_map(move |(s, row)| s.accepts(interface, page, usage).then_some(*row))
}

/// PCI device and board subsystem IDs must both match before returning any candidate.
pub fn pci_candidates(
    vendor: u16,
    device: u16,
    subvendor: u16,
    subdevice: u16,
) -> impl Iterator<Item = &'static Registration> {
    let ids = format!("{vendor:04X}:{device:04X} {subvendor:04X}:{subdevice:04X}");
    registrations()
        .iter()
        .filter(move |r| r.transport == "PCI" && r.ids == ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_selectors_round_trip_and_wrong_collections_are_rejected() {
        let mut tested = 0;
        for r in registrations()
            .iter()
            .filter(|r| r.transport == "HID" && !r.ids.contains('*'))
        {
            let (vendor, product) = r.ids.split_once(':').unwrap();
            let s = Selectors::parse(r.selectors).unwrap();
            let (i, page, u) = (
                s.interface.unwrap_or(0),
                s.page.unwrap_or(0),
                s.usage.unwrap_or(0),
            );
            let matches = |i, page, u| {
                hid_candidates(hex(vendor), hex(product), i, page, u)
                    .any(|row| std::ptr::eq(row, r))
            };
            assert!(matches(i, page, u));
            if s.interface.is_some() {
                assert!(!matches(i + 1, page, u));
            }
            if s.page.is_some() {
                assert!(!matches(i, page ^ 1, u));
            }
            if s.usage.is_some() {
                assert!(!matches(i, page, u ^ 1));
            }
            tested += 1;
        }
        assert_eq!(tested, 1252);
        assert_eq!(hid_candidates(0x046d, 0xFFFF, 1, 0xff00, 2).count(), 0);
        assert_eq!(hid_candidates(1, 2, 0, 0x59, 1).count(), 0);
    }

    #[test]
    fn pci_lookup_keeps_subsystem_and_address() {
        let mut tested = 0;
        for r in registrations().iter().filter(|r| r.transport == "PCI") {
            let mut values = r.ids.split([':', ' ']).map(hex);
            let [v, d, sv, sd] = std::array::from_fn(|_| values.next().unwrap());
            assert!(values.next().is_none());
            assert!(
                r.selectors
                    .starts_with(if r.driver == "nvidia-illumination" {
                        "NVAPI="
                    } else {
                        "I2C="
                    })
            );
            assert!(pci_candidates(v, d, sv, sd).any(|row| std::ptr::eq(row, r)));
            tested += 1;
        }
        assert_eq!(tested, 976);
        assert_eq!(pci_candidates(0x8086, 0xe20b, 0x1849, 0).count(), 0);
    }

    #[test]
    fn catalog_includes_user_mouse_and_cross_brand_registrations() {
        assert_eq!(registrations().len(), 2315);
        assert_eq!(search("31e3 80he").count(), 3);
        assert_eq!(
            search("HASTE 2 0b97").next().unwrap().driver,
            "hyperx-pulsefire-haste2"
        );
        assert_eq!(
            search("Azoth 1A83").next().unwrap().selectors,
            "I=0001 P=FF00"
        );
        assert_eq!(search("faustus").count(), 1);
        assert_eq!(
            search("ideapad 3-15ach6")
                .next()
                .unwrap()
                .selectors
                .split_whitespace()
                .next(),
            Some("P=FF89")
        );
    }
}
