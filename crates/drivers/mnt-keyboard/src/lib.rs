#![forbid(unsafe_code)]

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, write_exact,
};
use std::fmt;

pub const USB_VENDOR_ID: u16 = 0x1209;
pub const REFORM_PRODUCT_ID: u16 = 0x6D02;
pub const POCKET_PRODUCT_ID: u16 = 0x6D06;
pub const ROWS: usize = 6;
pub const REFORM_COLS: usize = 14;
pub const POCKET_COLS: usize = 12;
pub const REFORM_LED_COUNT: usize = ROWS * REFORM_COLS;
pub const POCKET_LED_COUNT: usize = ROWS * POCKET_COLS;
pub const REFORM_REPORT_LEN: usize = 6 + REFORM_COLS * 3;
pub const POCKET_REPORT_LEN: usize = 6 + POCKET_COLS * 3;
pub const MATCH_REFORM: HidDeviceMatch = HidDeviceMatch {
    vendor_id: USB_VENDOR_ID,
    product_id: REFORM_PRODUCT_ID,
    interface_number: Some(0),
    usage_page: Some(0x0001),
    usage: Some(0x0006),
};
pub const MATCH_POCKET: HidDeviceMatch = HidDeviceMatch {
    vendor_id: USB_VENDOR_ID,
    product_id: POCKET_PRODUCT_ID,
    interface_number: Some(0),
    usage_page: Some(0x0001),
    usage: Some(0x0006),
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Reform,
    PocketReform,
}
impl Model {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Reform => "MNT Reform Keyboard",
            Self::PocketReform => "MNT Pocket Reform Keyboard",
        }
    }
    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::Reform => REFORM_LED_COUNT,
            Self::PocketReform => POCKET_LED_COUNT,
        }
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    if MATCH_REFORM.matches(endpoint) {
        Some(Model::Reform)
    } else if MATCH_POCKET.matches(endpoint) {
        Some(Model::PocketReform)
    } else {
        None
    }
}

pub const REFORM_MATRIX: [[Option<u8>; REFORM_COLS]; ROWS] = [
    [
        Some(0),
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
        Some(13),
    ],
    [
        Some(14),
        Some(15),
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
    ],
    [
        Some(28),
        Some(29),
        Some(30),
        Some(31),
        Some(32),
        Some(33),
        Some(34),
        Some(35),
        Some(36),
        Some(37),
        Some(38),
        Some(39),
        Some(40),
        Some(41),
    ],
    [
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
        None,
    ],
    [
        Some(56),
        Some(57),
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
    ],
    [
        Some(70),
        Some(71),
        Some(72),
        Some(73),
        Some(74),
        Some(75),
        Some(76),
        Some(77),
        Some(78),
        Some(79),
        Some(80),
        None,
        None,
        None,
    ],
];
pub const POCKET_MATRIX: [[Option<u8>; POCKET_COLS]; ROWS] = [
    [
        Some(0),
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
    ],
    [
        Some(12),
        Some(13),
        Some(14),
        Some(15),
        Some(16),
        Some(17),
        Some(18),
        Some(19),
        Some(20),
        Some(21),
        Some(22),
        Some(23),
    ],
    [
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
    ],
    [
        Some(36),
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
    ],
    [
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
        Some(58),
        Some(59),
    ],
    [
        None,
        None,
        None,
        Some(63),
        Some(64),
        None,
        None,
        Some(69),
        Some(70),
        None,
        None,
        None,
    ],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidColorCount {
    pub expected: usize,
    pub actual: usize,
}
impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "MNT keyboard requires exactly {} colors, got {}",
            self.expected, self.actual
        )
    }
}
impl std::error::Error for InvalidColorCount {}

fn build<const COLS: usize, const LEDS: usize, const N: usize>(
    colors: &[Rgb8],
) -> Result<[OutputReport<N>; ROWS], InvalidColorCount> {
    if colors.len() != LEDS {
        return Err(InvalidColorCount {
            expected: LEDS,
            actual: colors.len(),
        });
    }
    let mut rows = std::array::from_fn(|_| OutputReport::from_array([0; N]));
    for row in 0..ROWS {
        let mut bytes = [0u8; N];
        bytes[..5].copy_from_slice(b"xXRGB");
        bytes[5] = row as u8;
        for col in 0..COLS {
            let c = colors[row * COLS + col];
            let o = 6 + col * 3;
            bytes[o] = c.b;
            bytes[o + 1] = c.g;
            bytes[o + 2] = c.r;
        }
        rows[row] = OutputReport::from_array(bytes);
    }
    Ok(rows)
}

pub fn reform_reports(
    colors: &[Rgb8],
) -> Result<[OutputReport<REFORM_REPORT_LEN>; ROWS], InvalidColorCount> {
    build::<REFORM_COLS, REFORM_LED_COUNT, REFORM_REPORT_LEN>(colors)
}
pub fn pocket_reports(
    colors: &[Rgb8],
) -> Result<[OutputReport<POCKET_REPORT_LEN>; ROWS], InvalidColorCount> {
    build::<POCKET_COLS, POCKET_LED_COUNT, POCKET_REPORT_LEN>(colors)
}

pub fn apply_reform<W: OutputWriter<REFORM_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<ExactWriteError<W::Error>>> {
    let reports = reform_reports(colors).map_err(ApplyError::Invalid)?;
    for report in &reports {
        write_exact(writer, report).map_err(ApplyError::Transport)?;
    }
    Ok(())
}
pub fn apply_pocket<W: OutputWriter<POCKET_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<ExactWriteError<W::Error>>> {
    let reports = pocket_reports(colors).map_err(ApplyError::Invalid)?;
    for report in &reports {
        write_exact(writer, report).map_err(ApplyError::Transport)?;
    }
    Ok(())
}

#[derive(Debug)]
pub enum ApplyError<E> {
    Invalid(InvalidColorCount),
    Transport(E),
}
impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(e) => e.fmt(f),
            Self::Transport(e) => write!(f, "MNT HID transport failed: {e}"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {}

#[must_use]
pub fn description(model: Model) -> ControllerDescription {
    ControllerDescription {
        name: model.name().into(),
        vendor: "MNT Research".into(),
        description: model.name().into(),
        device_type: DeviceType::Keyboard,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec![String::new()],
        led_names: led_names(model),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}
fn led_names(model: Model) -> Vec<String> {
    (0..model.led_count())
        .map(|i| format!("Key: {i}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    fn ep(pid: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"x"[..]),
            USB_VENDOR_ID,
            pid,
            0,
            1,
            6,
            None,
            None,
            None,
        )
    }
    #[test]
    fn detector_exactness() {
        assert_eq!(match_model(&ep(REFORM_PRODUCT_ID)), Some(Model::Reform));
        assert_eq!(
            match_model(&ep(POCKET_PRODUCT_ID)),
            Some(Model::PocketReform)
        );
        let mut bad = ep(REFORM_PRODUCT_ID);
        bad.interface_number = 1;
        assert_eq!(match_model(&bad), None);
    }
    #[test]
    fn reform_protocol_is_exact_bgr_rows() {
        let c = vec![Rgb8::new(1, 2, 3); REFORM_LED_COUNT];
        let r = reform_reports(&c).unwrap();
        assert_eq!(r.len(), 6);
        assert_eq!(r[0].as_bytes().len(), 48);
        assert_eq!(&r[0].as_bytes()[..9], b"xXRGB\0\x03\x02\x01");
        assert_eq!(r[5].as_bytes()[5], 5);
    }
    #[test]
    fn pocket_protocol_is_exact_bgr_rows() {
        let c = vec![Rgb8::new(9, 8, 7); POCKET_LED_COUNT];
        let r = pocket_reports(&c).unwrap();
        assert_eq!(r[0].as_bytes().len(), 42);
        assert_eq!(&r[0].as_bytes()[..9], b"xXRGB\0\x07\x08\x09");
    }
    #[test]
    fn layouts_preserve_native_holes() {
        assert_eq!(REFORM_MATRIX[3][13], None);
        assert_eq!(REFORM_MATRIX[4][0], Some(56));
        assert_eq!(POCKET_MATRIX[5][3], Some(63));
        assert_eq!(POCKET_MATRIX[5][7], Some(69));
    }
    #[test]
    fn color_counts_are_exact() {
        assert!(reform_reports(&vec![Rgb8::BLACK; 83]).is_err());
        assert!(pocket_reports(&vec![Rgb8::BLACK; 71]).is_err());
    }
    #[test]
    fn metadata_has_only_direct_mode() {
        for m in [Model::Reform, Model::PocketReform] {
            let d = description(m);
            assert_eq!(d.vendor, "MNT Research");
            assert_eq!(d.modes.len(), 1);
            assert_eq!(d.modes[0].name, "Direct");
            assert_eq!(d.led_names.len(), m.led_count());
        }
    }
}
