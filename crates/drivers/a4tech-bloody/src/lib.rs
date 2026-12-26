#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const REPORT_LEN: usize = 64;
pub const B820R_LED_COUNT: usize = 104;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BloodyDevice {
    B820R,
    W60Pro,
    W70Max,
    W90Max,
    W90Pro,
    Mp50Rs,
}

#[derive(Clone, Copy, Debug)]
pub struct BloodyModel {
    pub device: BloodyDevice,
    pub name: &'static str,
    pub matcher: HidDeviceMatch,
}

pub const MODELS: [BloodyModel; 6] = [
    BloodyModel {
        device: BloodyDevice::B820R,
        name: "Bloody B820R",
        matcher: HidDeviceMatch {
            vendor_id: 0x09DA,
            product_id: 0xFA10,
            interface_number: Some(2),
            usage_page: Some(0xFF52),
            usage: Some(0x0210),
        },
    },
    BloodyModel {
        device: BloodyDevice::W60Pro,
        name: "Bloody W60 Pro",
        matcher: HidDeviceMatch {
            vendor_id: 0x09DA,
            product_id: 0x37EA,
            interface_number: Some(2),
            usage_page: Some(0xFF33),
            usage: Some(0x0529),
        },
    },
    BloodyModel {
        device: BloodyDevice::W70Max,
        name: "Bloody W70 Max",
        matcher: HidDeviceMatch {
            vendor_id: 0x09DA,
            product_id: 0x79EF,
            interface_number: Some(2),
            usage_page: Some(0xFF33),
            usage: Some(0x0518),
        },
    },
    BloodyModel {
        device: BloodyDevice::W90Max,
        name: "Bloody W90 Max",
        matcher: HidDeviceMatch {
            vendor_id: 0x09DA,
            product_id: 0x3666,
            interface_number: Some(2),
            usage_page: Some(0xFF33),
            usage: Some(0x053D),
        },
    },
    BloodyModel {
        device: BloodyDevice::W90Pro,
        name: "Bloody W90 Pro",
        matcher: HidDeviceMatch {
            vendor_id: 0x09DA,
            product_id: 0x39B6,
            interface_number: Some(2),
            usage_page: Some(0xFF33),
            usage: Some(0x054D),
        },
    },
    BloodyModel {
        device: BloodyDevice::Mp50Rs,
        name: "Bloody MP 50RS",
        matcher: HidDeviceMatch {
            vendor_id: 0x09DA,
            product_id: 0xFA60,
            interface_number: Some(2),
            usage_page: Some(0xFFF2),
            usage: Some(0x6009),
        },
    },
];

pub const B820R_MATRIX_MAP: [[Option<u8>; 21]; 6] = [
    [
        Some(0),
        None,
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(6),
        Some(7),
        Some(8),
        Some(9),
        Some(10),
        Some(11),
        Some(12),
        None,
        None,
        None,
        None,
        Some(13),
        Some(14),
        Some(15),
    ],
    [
        Some(16),
        Some(17),
        Some(18),
        Some(19),
        Some(20),
        Some(21),
        Some(22),
        Some(23),
        Some(24),
        Some(25),
        Some(26),
        Some(27),
        Some(28),
        Some(29),
        Some(30),
        Some(31),
        Some(32),
        Some(33),
        Some(34),
        Some(35),
        Some(36),
    ],
    [
        Some(37),
        Some(38),
        Some(39),
        Some(40),
        Some(41),
        Some(42),
        Some(43),
        Some(44),
        Some(45),
        Some(46),
        Some(47),
        Some(48),
        Some(49),
        Some(50),
        Some(51),
        Some(52),
        Some(53),
        Some(54),
        Some(55),
        Some(56),
        Some(57),
    ],
    [
        Some(58),
        Some(59),
        Some(60),
        Some(61),
        Some(62),
        Some(63),
        Some(64),
        Some(65),
        Some(66),
        Some(67),
        Some(68),
        Some(69),
        Some(70),
        None,
        None,
        None,
        None,
        Some(71),
        Some(72),
        Some(73),
        None,
    ],
    [
        Some(74),
        None,
        Some(75),
        Some(76),
        Some(77),
        Some(78),
        Some(79),
        Some(80),
        Some(81),
        Some(82),
        Some(83),
        Some(84),
        Some(85),
        None,
        None,
        Some(86),
        None,
        Some(87),
        Some(88),
        Some(89),
        Some(90),
    ],
    [
        Some(91),
        Some(92),
        Some(93),
        Some(94),
        None,
        None,
        None,
        None,
        None,
        None,
        Some(95),
        Some(96),
        Some(97),
        Some(98),
        Some(99),
        Some(100),
        Some(101),
        Some(102),
        None,
        Some(103),
        None,
    ],
];

pub const B820R_LED_NAMES: [&str; B820R_LED_COUNT] = [
    "Escape",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Print Screen",
    "Scroll Lock",
    "Pause Break",
    "Back Tick",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "0",
    "Minus",
    "Equals",
    "Backspace",
    "Insert",
    "Home",
    "Page Up",
    "Numpad Lock",
    "Numpad Divide",
    "Numpad Times",
    "Numpad Minus",
    "Tab",
    "Q",
    "W",
    "E",
    "R",
    "T",
    "Y",
    "U",
    "I",
    "O",
    "P",
    "Left Bracket",
    "Right Bracket",
    "ANSI Backslash",
    "Delete",
    "End",
    "Page Down",
    "Numpad 7",
    "Numpad 8",
    "Numpad 9",
    "Numpad Plus",
    "Caps Lock",
    "A",
    "S",
    "D",
    "F",
    "G",
    "H",
    "J",
    "K",
    "L",
    "Semicolon",
    "Quote",
    "ANSI Enter",
    "Numpad 4",
    "Numpad 5",
    "Numpad 6",
    "Left Shift",
    "Z",
    "X",
    "C",
    "V",
    "B",
    "N",
    "M",
    "Comma",
    "Period",
    "Forward Slash",
    "Right Shift",
    "Up Arrow",
    "Numpad 1",
    "Numpad 2",
    "Numpad 3",
    "Numpad Enter",
    "Left Control",
    "Left Windows",
    "Left Alt",
    "Space",
    "Right Alt",
    "Right Function",
    "Menu",
    "Right Control",
    "Left Arrow",
    "Down Arrow",
    "Right Arrow",
    "Numpad 0",
    "Numpad Period",
];

const W60_ZONES: [(&str, &[u8]); 4] = [
    ("Scroll Wheel", &[14]),
    ("Mid Line", &[0, 1, 2, 9, 3, 4, 5, 6]),
    ("Logo", &[10]),
    ("Rear", &[8, 7, 13, 12, 11]),
];
const W90_ZONES: [(&str, &[u8]); 3] = [
    ("Scroll Wheel", &[14]),
    ("Logo", &[7]),
    ("Rear", &[13, 12, 11, 10, 9, 8, 6, 5, 4, 3, 2, 1, 0]),
];
const MP50_ZONES: [(&str, &[u8]); 1] = [("Mouse Pad", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9])];

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<BloodyModel> {
    MODELS
        .into_iter()
        .find(|model| model.matcher.matches(endpoint))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ControlTransaction {
    reports: [OutputReport<REPORT_LEN>; 2],
}

impl ControlTransaction {
    #[must_use]
    pub fn new(data: u8) -> Self {
        let mut first = [0; REPORT_LEN];
        first[..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x01]);
        let mut second = first;
        second[3] = 0;
        second[8] = data;
        Self {
            reports: [
                OutputReport::from_array(first),
                OutputReport::from_array(second),
            ],
        }
    }

    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<REPORT_LEN>; 2] {
        &self.reports
    }

    /// Sends the native two-report control transaction.
    ///
    /// # Errors
    /// Returns the first HID feature-report transport error.
    pub fn apply<W: FeatureWriter<REPORT_LEN>>(&self, writer: &mut W) -> Result<(), W::Error> {
        for report in &self.reports {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidColors {
    Count { expected: usize, actual: usize },
}

impl fmt::Display for InvalidColors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count { expected, actual } => {
                write!(f, "expected exactly {expected} colors, got {actual}")
            }
        }
    }
}
impl std::error::Error for InvalidColors {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct B820RDirectTransaction {
    reports: [OutputReport<REPORT_LEN>; 6],
}

impl B820RDirectTransaction {
    /// Builds all six native RGB-plane reports.
    ///
    /// # Errors
    /// Requires exactly 104 logical keyboard colors.
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidColors> {
        if colors.len() != B820R_LED_COUNT {
            return Err(InvalidColors::Count {
                expected: B820R_LED_COUNT,
                actual: colors.len(),
            });
        }
        let mut raw = [[0u8; REPORT_LEN]; 6];
        for (idx, command) in (0x07u8..=0x0C).enumerate() {
            raw[idx][..4].copy_from_slice(&[0x07, 0x03, 0x06, command]);
        }
        for (i, color) in colors.iter().enumerate() {
            let half = usize::from(i >= 58);
            let offset = 6 + (i % 58);
            raw[half][offset] = color.r;
            raw[2 + half][offset] = color.g;
            raw[4 + half][offset] = color.b;
        }
        Ok(Self {
            reports: raw.map(OutputReport::from_array),
        })
    }
    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<REPORT_LEN>; 6] {
        &self.reports
    }
    /// Sends all six feature reports in native R1/R2/G1/G2/B1/B2 order.
    ///
    /// # Errors
    /// Returns the first HID feature-report transport error.
    pub fn apply<W: FeatureWriter<REPORT_LEN>>(&self, writer: &mut W) -> Result<(), W::Error> {
        for report in &self.reports {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MouseDirectTransaction(OutputReport<REPORT_LEN>);

impl MouseDirectTransaction {
    /// Builds one native Direct report for a supported mouse or mousemat.
    ///
    /// # Errors
    /// Requires the exact logical color count for the selected model.
    pub fn new(device: BloodyDevice, colors: &[Rgb8]) -> Result<Self, InvalidColors> {
        let ids = mouse_led_ids(device).ok_or(InvalidColors::Count {
            expected: 0,
            actual: colors.len(),
        })?;
        if colors.len() != ids.len() {
            return Err(InvalidColors::Count {
                expected: ids.len(),
                actual: colors.len(),
            });
        }
        let mut raw = [0u8; REPORT_LEN];
        raw[..4].copy_from_slice(&[0x07, 0x03, 0x06, 0x02]);
        for (color, led_id) in colors.iter().zip(ids) {
            let offset = 8 + 3 * usize::from(led_id);
            raw[offset..offset + 3].copy_from_slice(&[color.r, color.g, color.b]);
        }
        Ok(Self(OutputReport::from_array(raw)))
    }
    #[must_use]
    pub const fn report(&self) -> &OutputReport<REPORT_LEN> {
        &self.0
    }
    /// Sends the native Direct feature report.
    ///
    /// # Errors
    /// Returns the HID feature-report transport error.
    pub fn apply<W: FeatureWriter<REPORT_LEN>>(&self, writer: &mut W) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

fn zones(device: BloodyDevice) -> Option<&'static [(&'static str, &'static [u8])]> {
    match device {
        BloodyDevice::W60Pro => Some(&W60_ZONES),
        BloodyDevice::W70Max | BloodyDevice::W90Max | BloodyDevice::W90Pro => Some(&W90_ZONES),
        BloodyDevice::Mp50Rs => Some(&MP50_ZONES),
        BloodyDevice::B820R => None,
    }
}

fn mouse_led_ids(device: BloodyDevice) -> Option<Vec<u8>> {
    Some(
        zones(device)?
            .iter()
            .flat_map(|(_, ids)| ids.iter().copied())
            .collect(),
    )
}

fn direct_mode() -> ModeDescription {
    ModeDescription {
        name: "Direct".into(),
        value: 1,
        color_mode: ModeColorMode::PerLed,
        speed: None,
        brightness: None,
    }
}

#[must_use]
pub fn description(model: BloodyModel) -> ControllerDescription {
    match model.device {
        BloodyDevice::B820R => ControllerDescription {
            name: model.name.into(),
            vendor: "A4Tech".into(),
            description: "A4Tech Bloody Keyboard".into(),
            device_type: DeviceType::Keyboard,
            modes: vec![direct_mode()],
            zone_names: vec!["Keyboard".into()],
            led_names: B820R_LED_NAMES.iter().map(|name| (*name).into()).collect(),
            capabilities: ControllerCapabilities::DIRECT_COLOR
                .union(ControllerCapabilities::PER_LED_COLOR),
        },
        device => {
            let zone_data = zones(device).unwrap_or(&[]);
            let mut led_names = Vec::new();
            for (zone_name, ids) in zone_data {
                for index in 0..ids.len() {
                    led_names.push(if ids.len() == 1 {
                        format!("{zone_name} LED")
                    } else {
                        format!("{zone_name} LED {index}")
                    });
                }
            }
            ControllerDescription {
                name: model.name.into(),
                vendor: "Bloody".into(),
                description: "Controller compatible with the Bloody W60 Pro and MP 50RS".into(),
                device_type: if device == BloodyDevice::Mp50Rs {
                    DeviceType::MouseMat
                } else {
                    DeviceType::Mouse
                },
                modes: vec![direct_mode()],
                zone_names: zone_data.iter().map(|(name, _)| (*name).into()).collect(),
                led_names,
                capabilities: ControllerCapabilities::DIRECT_COLOR
                    .union(ControllerCapabilities::PER_LED_COLOR),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::Arc;

    #[derive(Debug, Default)]
    struct Recorder {
        reports: Vec<[u8; REPORT_LEN]>,
    }
    impl FeatureWriter<REPORT_LEN> for Recorder {
        type Error = io::Error;
        fn send_feature_report(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }
    fn endpoint(pid: u16, interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"bloody-test"[..]),
            0x09DA,
            pid,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn exact_matchers_cover_all_native_registrations() {
        for model in MODELS {
            let m = model.matcher;
            assert_eq!(
                match_model(&endpoint(
                    m.product_id,
                    m.interface_number.unwrap(),
                    m.usage_page.unwrap(),
                    m.usage.unwrap()
                ))
                .unwrap()
                .device,
                model.device
            );
        }
        assert!(match_model(&endpoint(0x37EA, 1, 0xFF33, 0x0529)).is_none());
        assert!(match_model(&endpoint(0x37EA, 2, 0xFF33, 0x0528)).is_none());
    }
    #[test]
    fn control_packets_match_native_gain_and_release() {
        let gain = ControlTransaction::new(1);
        assert_eq!(
            &gain.reports()[0].as_bytes()[..9],
            &[7, 3, 6, 1, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            &gain.reports()[1].as_bytes()[..9],
            &[7, 3, 6, 0, 0, 0, 0, 0, 1]
        );
        let release = ControlTransaction::new(0);
        assert_eq!(release.reports()[1].as_bytes()[8], 0);
    }
    #[test]
    fn b820r_packets_preserve_plane_split_and_order() {
        let mut colors = [Rgb8::BLACK; B820R_LED_COUNT];
        colors[0] = Rgb8::new(1, 2, 3);
        colors[58] = Rgb8::new(4, 5, 6);
        colors[103] = Rgb8::new(7, 8, 9);
        let tx = B820RDirectTransaction::new(&colors).unwrap();
        let r = tx.reports();
        assert_eq!(
            r.iter().map(|x| x.as_bytes()[3]).collect::<Vec<_>>(),
            [7, 8, 9, 10, 11, 12]
        );
        assert_eq!(r[0].as_bytes()[6], 1);
        assert_eq!(r[2].as_bytes()[6], 2);
        assert_eq!(r[4].as_bytes()[6], 3);
        assert_eq!(r[1].as_bytes()[6], 4);
        assert_eq!(r[3].as_bytes()[6], 5);
        assert_eq!(r[5].as_bytes()[6], 6);
        assert_eq!(r[1].as_bytes()[51], 7);
        assert_eq!(r[3].as_bytes()[51], 8);
        assert_eq!(r[5].as_bytes()[51], 9);
        assert!(B820RDirectTransaction::new(&colors[..103]).is_err());
    }
    #[test]
    fn mouse_layout_drives_native_led_offsets() {
        let colors = (0..15)
            .map(|i| Rgb8::new(i, i + 1, i + 2))
            .collect::<Vec<_>>();
        let tx = MouseDirectTransaction::new(BloodyDevice::W60Pro, &colors).unwrap();
        let raw = tx.report().as_bytes();
        assert_eq!(&raw[8 + 3 * 14..11 + 3 * 14], &[0, 1, 2]);
        assert_eq!(&raw[8..11], &[1, 2, 3]);
        assert_eq!(&raw[8 + 3 * 10..11 + 3 * 10], &[9, 10, 11]);
        assert!(MouseDirectTransaction::new(BloodyDevice::W60Pro, &colors[..14]).is_err());
        assert!(MouseDirectTransaction::new(BloodyDevice::B820R, &[]).is_err());
    }
    #[test]
    fn topology_and_metadata_preserve_submodels() {
        assert_eq!(
            B820R_MATRIX_MAP.iter().flatten().flatten().count(),
            B820R_LED_COUNT
        );
        assert_eq!(description(MODELS[0]).led_names.len(), 104);
        assert_eq!(description(MODELS[1]).led_names.len(), 15);
        assert_eq!(description(MODELS[2]).led_names.len(), 15);
        assert_eq!(description(MODELS[5]).led_names.len(), 10);
        assert_eq!(description(MODELS[5]).device_type, DeviceType::MouseMat);
    }
    #[test]
    fn writes_are_feature_reports_in_native_sequence() {
        let mut r = Recorder::default();
        ControlTransaction::new(1).apply(&mut r).unwrap();
        B820RDirectTransaction::new(&[Rgb8::BLACK; 104])
            .unwrap()
            .apply(&mut r)
            .unwrap();
        ControlTransaction::new(0).apply(&mut r).unwrap();
        assert_eq!(r.reports.len(), 10);
    }
}
