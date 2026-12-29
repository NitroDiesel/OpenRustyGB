#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const REPORT_LEN: usize = 64;
pub const MSI_VID: u16 = 0x1462;

const fn matcher(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: MSI_VID,
        product_id,
        interface_number: None,
        usage_page: Some(0x00FF),
        usage: Some(0x0001),
    }
}

pub const MYSTIC_MATCHES: [HidDeviceMatch; 3] = [matcher(0x1562), matcher(0x1563), matcher(0x1564)];
pub const MS1565_MATCH: HidDeviceMatch = matcher(0x1601);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MsiKeyboardModel {
    MysticLight64,
    Ms1565,
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<MsiKeyboardModel> {
    if MYSTIC_MATCHES.iter().any(|m| m.matches(endpoint)) {
        Some(MsiKeyboardModel::MysticLight64)
    } else if MS1565_MATCH.matches(endpoint) {
        Some(MsiKeyboardModel::Ms1565)
    } else {
        None
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MysticMode {
    Off = 0,
    Static = 1,
    Breathing = 2,
    Flashing = 3,
    DoubleFlashing = 4,
    SpectrumCycle = 5,
    SmoothSpectrumCycle = 6,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysticTransaction(OutputReport<REPORT_LEN>);

impl MysticTransaction {
    /// Builds the exact native 64-byte Mystic Light feature report.
    ///
    /// # Errors
    /// Returns [`InvalidSettings`] when brightness, speed, or color count is outside upstream limits.
    pub fn new(
        mode: MysticMode,
        speed: u8,
        brightness: u8,
        colors: &[Rgb8],
    ) -> Result<Self, InvalidSettings> {
        let transition = !matches!(mode, MysticMode::Off | MysticMode::Static);
        if mode != MysticMode::Off && !(1..=10).contains(&brightness) {
            return Err(InvalidSettings::Brightness(brightness));
        }
        if transition && speed > 2 {
            return Err(InvalidSettings::Speed(speed));
        }
        let valid_count = match mode {
            MysticMode::Off => colors.is_empty(),
            MysticMode::Static => colors.len() == 1,
            _ => (1..=7).contains(&colors.len()),
        };
        if !valid_count {
            return Err(InvalidSettings::ColorCount(colors.len()));
        }
        let mut b = [0; REPORT_LEN];
        b[0] = 0x02;
        b[2] = mode as u8;
        b[3] = speed;
        b[4] = brightness;
        b[5] = u8::try_from(colors.len()).unwrap_or(0);
        for (i, c) in colors.iter().enumerate() {
            let o = 6 + i * 3;
            b[o..o + 3].copy_from_slice(&[c.r, c.g, c.b]);
        }
        Ok(Self(OutputReport::from_array(b)))
    }
    #[must_use]
    pub const fn report(&self) -> &OutputReport<REPORT_LEN> {
        &self.0
    }
    /// Sends the exact native feature report.
    ///
    /// # Errors
    /// Returns the HID transport error.
    pub fn apply<W: FeatureWriter<REPORT_LEN>>(&self, writer: &mut W) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ms1565Mode {
    Off = 0,
    Static = 1,
    Breathing = 2,
    ColorCycle = 3,
    Wave = 4,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ms1565Zone {
    Zone1 = 1,
    Zone2 = 2,
    Zone3 = 3,
    Zone4 = 4,
    Device = 5,
}

impl Ms1565Zone {
    #[must_use]
    pub const fn mask(self) -> u8 {
        match self {
            Self::Zone1 => 1,
            Self::Zone2 => 2,
            Self::Zone3 => 4,
            Self::Zone4 => 8,
            Self::Device => 15,
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WaveDirection {
    RightToLeft = 0,
    LeftToRight = 1,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ms1565Transaction([OutputReport<REPORT_LEN>; 2]);

impl Ms1565Transaction {
    /// Builds the native zone-selection and mode feature reports.
    ///
    /// # Errors
    /// Returns [`InvalidSettings`] when brightness, speed, or keyframe count is outside upstream limits.
    pub fn new(
        mode: Ms1565Mode,
        speed: u8,
        brightness: u8,
        direction: WaveDirection,
        zone: Ms1565Zone,
        colors: &[Rgb8],
    ) -> Result<Self, InvalidSettings> {
        if speed > 100 {
            return Err(InvalidSettings::Speed(speed));
        }
        if brightness > 100 {
            return Err(InvalidSettings::Brightness(brightness));
        }
        let valid_count = match mode {
            Ms1565Mode::Off | Ms1565Mode::Static => colors.len() == 1,
            _ => (1..=9).contains(&colors.len()),
        };
        if !valid_count {
            return Err(InvalidSettings::ColorCount(colors.len()));
        }
        let mut select = [0; REPORT_LEN];
        select[0] = 0x02;
        select[1] = 0x01;
        select[2] = zone.mask();
        let mut data = [0; REPORT_LEN];
        data[0] = 0x02;
        data[1] = 0x02;
        data[2] = mode as u8;
        let cycle = 1200u16 - 9u16 * u16::from(speed);
        let [cycle_lo, cycle_hi] = cycle.to_le_bytes();
        data[3] = cycle_lo;
        data[4] = cycle_hi;
        data[7] = 0x0F;
        data[8] = 0x01;
        data[9] = direction as u8;
        for (i, c) in colors.iter().enumerate() {
            let o = 10 + i * 4;
            data[o] = u8::try_from(i * 100 / colors.len()).unwrap_or(0);
            data[o + 1] = scale(c.r, brightness);
            data[o + 2] = scale(c.g, brightness);
            data[o + 3] = scale(c.b, brightness);
        }
        let o = 10 + colors.len() * 4;
        data[o] = 100;
        data[o + 1] = scale(colors[0].r, brightness);
        data[o + 2] = scale(colors[0].g, brightness);
        data[o + 3] = scale(colors[0].b, brightness);
        Ok(Self([
            OutputReport::from_array(select),
            OutputReport::from_array(data),
        ]))
    }
    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<REPORT_LEN>; 2] {
        &self.0
    }
    /// Sends both native feature reports in order.
    ///
    /// # Errors
    /// Returns the first HID transport error.
    pub fn apply<W: FeatureWriter<REPORT_LEN>>(&self, writer: &mut W) -> Result<(), W::Error> {
        for r in &self.0 {
            send_feature(writer, r)?;
        }
        Ok(())
    }
}

fn scale(v: u8, brightness: u8) -> u8 {
    let scaled = (u16::from(v) * u16::from(brightness)) / 100;
    u8::try_from(scaled).unwrap_or(u8::MAX)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Brightness(u8),
    Speed(u8),
    ColorCount(usize),
}
impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(v) => write!(f, "invalid MSI keyboard brightness {v}"),
            Self::Speed(v) => write!(f, "invalid MSI keyboard speed {v}"),
            Self::ColorCount(v) => write!(f, "invalid MSI keyboard color count {v}"),
        }
    }
}
impl std::error::Error for InvalidSettings {}

#[must_use]
pub fn description(model: MsiKeyboardModel) -> ControllerDescription {
    match model {
        MsiKeyboardModel::MysticLight64 => mystic_description(),
        MsiKeyboardModel::Ms1565 => ms1565_description(),
    }
}

fn mystic_description() -> ControllerDescription {
    ControllerDescription {
        name: "MSI Mystic Light keyboard".into(),
        vendor: "MSI".into(),
        description: "MSI Mystic Light Device (64-byte)".into(),
        device_type: DeviceType::Keyboard,
        modes: vec![
            mode("Off", 0, ModeColorMode::None, None, None),
            mode(
                "Static",
                1,
                ModeColorMode::ModeSpecific,
                None,
                Some(bright(1, 10, 10)),
            ),
            mode(
                "Breathing",
                2,
                ModeColorMode::ModeSpecific,
                Some(speed(0, 2, 0)),
                Some(bright(1, 10, 10)),
            ),
            mode(
                "Flashing",
                3,
                ModeColorMode::ModeSpecific,
                Some(speed(0, 2, 0)),
                Some(bright(1, 10, 10)),
            ),
            mode(
                "Double Flashing",
                4,
                ModeColorMode::ModeSpecific,
                Some(speed(0, 2, 0)),
                Some(bright(1, 10, 10)),
            ),
            mode(
                "Spectrum Cycle",
                5,
                ModeColorMode::ModeSpecific,
                Some(speed(0, 2, 0)),
                Some(bright(1, 10, 10)),
            ),
            mode(
                "Smooth Spectrum Cycle",
                6,
                ModeColorMode::ModeSpecific,
                Some(speed(0, 2, 0)),
                Some(bright(1, 10, 10)),
            ),
        ],
        zone_names: vec!["MSI Zone".into()],
        led_names: vec!["MSI LED".into()],
        capabilities: ControllerCapabilities::EFFECTS.union(ControllerCapabilities::BRIGHTNESS),
    }
}

fn ms1565_description() -> ControllerDescription {
    let mut descriptions = Vec::with_capacity(25);
    for (name, value, color, has_speed) in [
        ("Off", 0, ModeColorMode::None, false),
        ("Static", 1, ModeColorMode::ModeSpecific, false),
        ("Breathing", 2, ModeColorMode::ModeSpecific, true),
        ("Color Cycle", 3, ModeColorMode::ModeSpecific, true),
        ("Wave", 4, ModeColorMode::ModeSpecific, true),
    ] {
        descriptions.push(mode(
            name,
            value,
            color,
            has_speed.then_some(SpeedRange {
                min: 0,
                max: 100,
                current: 50,
            }),
            (value != 0).then_some(BrightnessRange {
                min: 0,
                max: 100,
                current: 100,
            }),
        ));
        for z in 1..=4 {
            descriptions.push(mode(
                &format!("{name} zone {z}"),
                value,
                color,
                has_speed.then_some(SpeedRange {
                    min: 0,
                    max: 100,
                    current: 50,
                }),
                (value != 0).then_some(BrightnessRange {
                    min: 0,
                    max: 100,
                    current: 100,
                }),
            ));
        }
    }
    ControllerDescription {
        name: "MSI MS-1565 Mystic Light Keyboard".into(),
        vendor: "MSI".into(),
        description: "MSI Mystic Light MS-1565 Keyboard Device".into(),
        device_type: DeviceType::Keyboard,
        modes: descriptions,
        zone_names: vec![],
        led_names: vec![],
        capabilities: ControllerCapabilities::EFFECTS.union(ControllerCapabilities::BRIGHTNESS),
    }
}

fn mode(
    name: &str,
    value: u32,
    color_mode: ModeColorMode,
    speed: Option<SpeedRange>,
    brightness: Option<BrightnessRange>,
) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value,
        color_mode,
        speed,
        brightness,
    }
}
const fn speed(min: u32, max: u32, current: u32) -> SpeedRange {
    SpeedRange { min, max, current }
}
const fn bright(min: u8, max: u8, current: u8) -> BrightnessRange {
    BrightnessRange { min, max, current }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    fn ep(pid: u16, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"msi"[..]),
            MSI_VID,
            pid,
            7,
            page,
            usage,
            None,
            None,
            None,
        )
    }
    #[test]
    fn detectors_preserve_all_four_ids_and_wildcard_interface() {
        for pid in [0x1562, 0x1563, 0x1564] {
            assert_eq!(
                match_model(&ep(pid, 0xff, 1)),
                Some(MsiKeyboardModel::MysticLight64)
            );
        }
        assert_eq!(
            match_model(&ep(0x1601, 0xff, 1)),
            Some(MsiKeyboardModel::Ms1565)
        );
        assert!(match_model(&ep(0x1601, 0xff, 2)).is_none());
    }
    #[test]
    fn mystic_packet_is_exact() {
        let t = MysticTransaction::new(
            MysticMode::Breathing,
            2,
            10,
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        )
        .unwrap();
        assert_eq!(
            &t.report().as_bytes()[..12],
            &[2, 0, 2, 2, 10, 2, 1, 2, 3, 4, 5, 6]
        );
    }
    #[test]
    fn ms1565_packets_and_speed_math_are_exact() {
        let t = Ms1565Transaction::new(
            Ms1565Mode::Wave,
            50,
            100,
            WaveDirection::LeftToRight,
            Ms1565Zone::Zone3,
            &[Rgb8::new(10, 20, 30), Rgb8::new(40, 50, 60)],
        )
        .unwrap();
        assert_eq!(&t.reports()[0].as_bytes()[..4], &[2, 1, 4, 0]);
        assert_eq!(
            &t.reports()[1].as_bytes()[..18],
            &[
                2, 2, 4, 0xee, 0x02, 0, 0, 0x0f, 1, 1, 0, 10, 20, 30, 50, 40, 50, 60
            ]
        );
        assert_eq!(&t.reports()[1].as_bytes()[18..22], &[100, 10, 20, 30]);
    }
    #[test]
    fn zone_masks_match_native_map() {
        assert_eq!(
            [
                Ms1565Zone::Zone1.mask(),
                Ms1565Zone::Zone2.mask(),
                Ms1565Zone::Zone3.mask(),
                Ms1565Zone::Zone4.mask(),
                Ms1565Zone::Device.mask()
            ],
            [1, 2, 4, 8, 15]
        );
    }
    #[test]
    fn metadata_preserves_mode_counts_and_shapes() {
        let a = description(MsiKeyboardModel::MysticLight64);
        assert_eq!(a.modes.len(), 7);
        assert_eq!(a.zone_names, ["MSI Zone"]);
        let b = description(MsiKeyboardModel::Ms1565);
        assert_eq!(b.modes.len(), 25);
        assert_eq!(b.zone_names.len(), 0);
        assert_eq!(
            &b.modes[..5]
                .iter()
                .map(|m| m.name.as_str())
                .collect::<Vec<_>>(),
            &[
                "Off",
                "Off zone 1",
                "Off zone 2",
                "Off zone 3",
                "Off zone 4"
            ]
        );
    }
    #[test]
    fn native_ranges_are_enforced() {
        assert!(MysticTransaction::new(MysticMode::Static, 0, 10, &[]).is_err());
        assert!(
            Ms1565Transaction::new(
                Ms1565Mode::Wave,
                101,
                100,
                WaveDirection::RightToLeft,
                Ms1565Zone::Device,
                &[Rgb8::BLACK]
            )
            .is_err()
        );
    }
}
