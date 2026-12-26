#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactHidMatch, FeatureReader, FeatureWriter, HidEndpointInfo, OutputReport, send_feature,
};

pub const GXT114_MATCH: ExactHidMatch = ExactHidMatch {
    vendor_id: 0x145F,
    product_id: 0x026D,
    interface_number: 1,
    usage_page: 0xFF00,
    usage: 1,
};
pub const GXT180_MATCH: ExactHidMatch = ExactHidMatch {
    vendor_id: 0x145F,
    product_id: 0x0248,
    interface_number: 1,
    usage_page: 0xFFA0,
    usage: 1,
};

pub const GXT114_REPORT_LEN: usize = 154;
pub const GXT180_REPORT_LEN: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrustModel {
    Gxt114,
    Gxt180,
}

impl TrustModel {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gxt114 => "Trust GXT 114",
            Self::Gxt180 => "Trust GXT 180",
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gxt114Mode {
    Static = 0x28,
    Breathing = 0x22,
    Blink = 0x42,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gxt180Mode {
    Static = 0x01,
    Breathing = 0x02,
    ColorShift = 0x03,
    Off = 0x04,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Brightness(u8),
    Speed(u8),
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(value) => write!(f, "invalid Trust brightness {value}"),
            Self::Speed(value) => write!(f, "invalid Trust speed {value}"),
        }
    }
}

impl std::error::Error for InvalidSettings {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Gxt114Probe;

impl Gxt114Probe {
    /// Performs the same read-only feature-report liveness test as upstream.
    ///
    /// # Errors
    /// Returns the HID transport error.
    pub fn apply<R: FeatureReader<GXT114_REPORT_LEN>>(reader: &mut R) -> Result<bool, R::Error> {
        let mut report = [0; GXT114_REPORT_LEN];
        report[0] = 0x04;
        Ok(reader.get_feature_report(&mut report)? > 0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Gxt114Transaction(OutputReport<GXT114_REPORT_LEN>);

impl Gxt114Transaction {
    /// Builds the exact native automatic-save feature report.
    ///
    /// # Errors
    /// Rejects values outside the mode-specific native UI ranges.
    pub fn new(
        mode: Gxt114Mode,
        color: Rgb8,
        brightness: u8,
        speed: u8,
    ) -> Result<Self, InvalidSettings> {
        let control = if mode == Gxt114Mode::Static {
            if !(0x12..=0xA2).contains(&brightness) {
                return Err(InvalidSettings::Brightness(brightness));
            }
            brightness
        } else {
            if !(0x12..=0x62).contains(&speed) {
                return Err(InvalidSettings::Speed(speed));
            }
            speed
        };
        let mut bytes = [0; GXT114_REPORT_LEN];
        bytes[0] = 0x04;
        bytes[8] = 0x4C;
        bytes[71..79].copy_from_slice(&[0x11, 0xB0, 0x00, 0x89, 0x0E, 0x9D, 0xA7, 0xB7]);
        bytes[79..=89].fill(0x80);
        bytes[93] = mode as u8;
        bytes[96] = control;
        bytes[103..106].copy_from_slice(&[color.r, color.g, color.b]);
        for index in [
            101, 108, 109, 113, 114, 115, 117, 118, 119, 124, 127, 128, 131, 134, 135, 138, 139,
            141, 142, 143, 144,
        ] {
            bytes[index] = 0xFF;
        }
        bytes[148..154].copy_from_slice(&[0x58, 0x30, 0x31, 0x30, 0x31, 0x30]);
        Ok(Self(OutputReport::from_array(bytes)))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<GXT114_REPORT_LEN> {
        &self.0
    }

    /// Sends the feature report.
    ///
    /// # Errors
    /// Returns the HID transport error.
    pub fn apply<W: FeatureWriter<GXT114_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Gxt180Transaction(OutputReport<GXT180_REPORT_LEN>);

impl Gxt180Transaction {
    /// Builds the exact native automatic-save feature report.
    ///
    /// # Errors
    /// Rejects brightness outside 0..=5 and effect speed outside the native reversed 10..=0 range.
    pub fn new(
        mode: Gxt180Mode,
        color: Rgb8,
        brightness: u8,
        speed: u8,
    ) -> Result<Self, InvalidSettings> {
        if mode != Gxt180Mode::Off && brightness > 5 {
            return Err(InvalidSettings::Brightness(brightness));
        }
        if matches!(mode, Gxt180Mode::Breathing | Gxt180Mode::ColorShift) && speed > 10 {
            return Err(InvalidSettings::Speed(speed));
        }
        let mut bytes = [0; GXT180_REPORT_LEN];
        bytes[..7].copy_from_slice(&[0x03, 0x06, 0xBB, 0xAA, 0x2A, 0x00, 0x0A]);
        if mode != Gxt180Mode::Off {
            bytes[8..11].copy_from_slice(&[color.r, color.g, color.b]);
        }
        bytes[11] = mode as u8;
        bytes[13] = brightness;
        bytes[14] = speed;
        Ok(Self(OutputReport::from_array(bytes)))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<GXT180_REPORT_LEN> {
        &self.0
    }

    /// Sends the feature report.
    ///
    /// # Errors
    /// Returns the HID transport error.
    pub fn apply<W: FeatureWriter<GXT180_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<TrustModel> {
    if GXT114_MATCH.matches(endpoint) {
        Some(TrustModel::Gxt114)
    } else if GXT180_MATCH.matches(endpoint) {
        Some(TrustModel::Gxt180)
    } else {
        None
    }
}

#[must_use]
pub fn description(model: TrustModel) -> ControllerDescription {
    let capabilities = ControllerCapabilities::EFFECTS.union(ControllerCapabilities::BRIGHTNESS);
    match model {
        TrustModel::Gxt114 => gxt114_description(capabilities),
        TrustModel::Gxt180 => gxt180_description(capabilities),
    }
}

fn gxt114_description(capabilities: ControllerCapabilities) -> ControllerDescription {
    ControllerDescription {
        name: TrustModel::Gxt114.name().into(),
        vendor: "Trust".into(),
        description: "Trust GXT 114 Device".into(),
        device_type: DeviceType::Mouse,
        modes: vec![
            ModeDescription {
                name: "Static".into(),
                value: 0x28,
                color_mode: ModeColorMode::ModeSpecific,
                speed: None,
                brightness: Some(BrightnessRange {
                    min: 0x12,
                    max: 0xA2,
                    current: 0xA2,
                }),
            },
            ModeDescription {
                name: "Breathing".into(),
                value: 0x22,
                color_mode: ModeColorMode::ModeSpecific,
                speed: Some(SpeedRange {
                    min: 0x12,
                    max: 0x62,
                    current: 0x12,
                }),
                brightness: None,
            },
            ModeDescription {
                name: "Blink".into(),
                value: 0x42,
                color_mode: ModeColorMode::ModeSpecific,
                speed: Some(SpeedRange {
                    min: 0x12,
                    max: 0x62,
                    current: 0x12,
                }),
                brightness: None,
            },
        ],
        zone_names: vec!["Mouse".into()],
        led_names: vec!["LED 0".into()],
        capabilities,
    }
}

fn gxt180_description(capabilities: ControllerCapabilities) -> ControllerDescription {
    ControllerDescription {
        name: TrustModel::Gxt180.name().into(),
        vendor: "Trust".into(),
        description: "Trust GXT 180 Device".into(),
        device_type: DeviceType::Mouse,
        modes: vec![
            ModeDescription {
                name: "Static".into(),
                value: 1,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: 5,
                    current: 5,
                }),
            },
            ModeDescription {
                name: "Breathing".into(),
                value: 2,
                color_mode: ModeColorMode::PerLed,
                speed: Some(SpeedRange {
                    min: 10,
                    max: 0,
                    current: 10,
                }),
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: 5,
                    current: 5,
                }),
            },
            ModeDescription {
                name: "ColorShift".into(),
                value: 3,
                color_mode: ModeColorMode::Random,
                speed: Some(SpeedRange {
                    min: 10,
                    max: 0,
                    current: 10,
                }),
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: 5,
                    current: 5,
                }),
            },
            ModeDescription {
                name: "Off".into(),
                value: 4,
                color_mode: ModeColorMode::None,
                speed: None,
                brightness: None,
            },
        ],
        zone_names: vec!["Mouse".into()],
        led_names: vec!["LED 1".into()],
        capabilities,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;
    use std::sync::Arc;

    #[derive(Default)]
    struct Recorder114(Vec<[u8; GXT114_REPORT_LEN]>);
    impl FeatureWriter<GXT114_REPORT_LEN> for Recorder114 {
        type Error = Infallible;
        fn send_feature_report(
            &mut self,
            r: &OutputReport<GXT114_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.0.push(*r.as_bytes());
            Ok(())
        }
    }
    struct Reader(usize);
    impl FeatureReader<GXT114_REPORT_LEN> for Reader {
        type Error = Infallible;
        fn get_feature_report(
            &mut self,
            r: &mut [u8; GXT114_REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            assert_eq!(r[0], 4);
            Ok(self.0)
        }
    }

    fn endpoint(pid: u16, interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"trust"[..]),
            0x145F,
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
    fn both_matchers_are_exact() {
        assert_eq!(
            match_model(&endpoint(0x026D, 1, 0xFF00, 1)),
            Some(TrustModel::Gxt114)
        );
        assert_eq!(
            match_model(&endpoint(0x0248, 1, 0xFFA0, 1)),
            Some(TrustModel::Gxt180)
        );
        assert!(match_model(&endpoint(0x026D, 0, 0xFF00, 1)).is_none());
        assert!(match_model(&endpoint(0x0248, 1, 0xFFA0, 2)).is_none());
    }
    #[test]
    fn gxt114_probe_preserves_read_only_liveness_test() {
        assert!(Gxt114Probe::apply(&mut Reader(154)).unwrap());
        assert!(!Gxt114Probe::apply(&mut Reader(0)).unwrap());
    }
    #[test]
    fn gxt114_static_golden() {
        let tx = Gxt114Transaction::new(Gxt114Mode::Static, Rgb8::new(1, 2, 3), 0xA2, 0).unwrap();
        let b = tx.report().as_bytes();
        assert_eq!(b[0], 4);
        assert_eq!(b[8], 0x4C);
        assert_eq!(&b[71..79], &[0x11, 0xB0, 0, 0x89, 0x0E, 0x9D, 0xA7, 0xB7]);
        assert!(b[79..=89].iter().all(|v| *v == 0x80));
        assert_eq!(&b[93..97], &[0x28, 0, 0, 0xA2]);
        assert_eq!(&b[103..106], &[1, 2, 3]);
        assert_eq!(&b[148..154], &[0x58, 0x30, 0x31, 0x30, 0x31, 0x30]);
    }
    #[test]
    fn gxt114_effect_uses_speed_not_brightness() {
        let b = Gxt114Transaction::new(Gxt114Mode::Breathing, Rgb8::BLACK, 0xA2, 0x62).unwrap();
        assert_eq!(b.report().as_bytes()[96], 0x62);
        assert!(Gxt114Transaction::new(Gxt114Mode::Static, Rgb8::BLACK, 0x11, 0).is_err());
        assert!(Gxt114Transaction::new(Gxt114Mode::Blink, Rgb8::BLACK, 0, 0x63).is_err());
    }
    #[test]
    fn gxt180_packets_preserve_modes_and_off_blackout() {
        let b = Gxt180Transaction::new(Gxt180Mode::Breathing, Rgb8::new(1, 2, 3), 5, 10).unwrap();
        assert_eq!(
            &b.report().as_bytes()[..15],
            &[3, 6, 0xBB, 0xAA, 0x2A, 0, 0x0A, 0, 1, 2, 3, 2, 0, 5, 10]
        );
        let off = Gxt180Transaction::new(Gxt180Mode::Off, Rgb8::new(9, 8, 7), 99, 99).unwrap();
        assert_eq!(&off.report().as_bytes()[8..11], &[0, 0, 0]);
        assert_eq!(off.report().as_bytes()[11], 4);
    }
    #[test]
    fn descriptions_preserve_submodel_differences() {
        let a = description(TrustModel::Gxt114);
        assert_eq!(a.modes.len(), 3);
        assert_eq!(a.led_names, ["LED 0"]);
        let b = description(TrustModel::Gxt180);
        assert_eq!(b.modes.len(), 4);
        assert_eq!(b.modes[2].color_mode, ModeColorMode::Random);
        assert_eq!(b.led_names, ["LED 1"]);
    }
    #[test]
    fn feature_send_dispatches_exact_packet() {
        let tx = Gxt114Transaction::new(Gxt114Mode::Static, Rgb8::BLACK, 0x12, 0).unwrap();
        let mut w = Recorder114::default();
        tx.apply(&mut w).unwrap();
        assert_eq!(w.0[0], *tx.report().as_bytes());
    }
}
