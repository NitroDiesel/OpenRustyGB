#![forbid(unsafe_code)]

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport};
use std::fmt;

pub const REPORT_LEN: usize = 64;
pub const ZONE_IDS: [u8; 2] = [0x12, 0x11];
pub const AUTOMATIC_SAVE: bool = true;
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x17EF,
    product_id: 0xC955,
    interface_number: None,
    usage_page: Some(0xFF89),
    usage: Some(0xCC),
};

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Static = 1,
    Sparkle = 2,
    Breathing = 3,
    Wave = 4,
    Specter = 6,
    RainbowWave = 9,
    Random = 10,
}

impl Mode {
    pub const ALL: [Self; 7] = [
        Self::Static,
        Self::Sparkle,
        Self::Breathing,
        Self::Wave,
        Self::Specter,
        Self::RainbowWave,
        Self::Random,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Static => "Static",
            Self::Sparkle => "Sparkle",
            Self::Breathing => "Breathing",
            Self::Wave => "Wave",
            Self::Specter => "Specter",
            Self::RainbowWave => "Rainbow wave",
            Self::Random => "Random",
        }
    }

    #[must_use]
    pub const fn color_mode(self) -> ModeColorMode {
        match self {
            Self::Wave | Self::RainbowWave | Self::Random => ModeColorMode::None,
            _ => ModeColorMode::PerLed,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Mode,
    Brightness(u8),
    Speed(u8),
    ColorCount(usize),
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mode => f.write_str("unknown Lenovo motherboard mode"),
            Self::Brightness(n) => write!(f, "brightness must be 1..=4, got {n}"),
            Self::Speed(n) => write!(f, "speed must be 1..=4, got {n}"),
            Self::ColorCount(n) => write!(f, "expected two zone colors, got {n}"),
        }
    }
}
impl std::error::Error for InvalidSettings {}

impl std::str::FromStr for Mode {
    type Err = InvalidSettings;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "static" => Ok(Self::Static),
            "sparkle" => Ok(Self::Sparkle),
            "breathing" => Ok(Self::Breathing),
            "wave" => Ok(Self::Wave),
            "specter" => Ok(Self::Specter),
            "rainbow-wave" => Ok(Self::RainbowWave),
            "random" => Ok(Self::Random),
            _ => Err(InvalidSettings::Mode),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModeTransaction([OutputReport<REPORT_LEN>; 4]);

impl ModeTransaction {
    /// Builds both native report pairs in CPU-fan then rear-fan order.
    /// The native device automatically saves every mode, including Static.
    /// Colors are carried on the wire even for modes that do not display them.
    ///
    /// # Errors
    /// Rejects out-of-range settings and color counts other than two.
    pub fn new(
        mode: Mode,
        brightness: u8,
        speed: u8,
        colors: &[Rgb8],
    ) -> Result<Self, InvalidSettings> {
        if !(1..=4).contains(&brightness) {
            return Err(InvalidSettings::Brightness(brightness));
        }
        if !(1..=4).contains(&speed) {
            return Err(InvalidSettings::Speed(speed));
        }
        if colors.len() != 2 {
            return Err(InvalidSettings::ColorCount(colors.len()));
        }
        let speed = if mode == Mode::Static { 1 } else { speed };
        Ok(Self(std::array::from_fn(|index| {
            let zone = index / 2;
            let color = colors[zone];
            let mut bytes = [0; REPORT_LEN];
            bytes[0] = 0xCC;
            let offset = if index % 2 == 0 {
                1
            } else {
                bytes[1] = 0x28;
                bytes[2] = 0x06;
                33
            };
            bytes[offset..offset + 7].copy_from_slice(&[
                ZONE_IDS[zone],
                mode as u8,
                speed,
                brightness,
                color.r,
                color.g,
                color.b,
            ]);
            OutputReport::from_array(bytes)
        })))
    }

    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<REPORT_LEN>; 4] {
        &self.0
    }

    /// Sends the complete update, stopping on the first failed report.
    ///
    /// # Errors
    /// Returns the transport error. Earlier reports may already have been saved.
    pub fn apply<W: FeatureWriter<REPORT_LEN>>(&self, writer: &mut W) -> Result<(), W::Error> {
        for report in &self.0 {
            writer.send_feature_report(report)?;
        }
        Ok(())
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn description(mainboard: &str) -> ControllerDescription {
    let name = format!("Lenovo {mainboard}");
    ControllerDescription {
        description: name.clone(),
        name,
        vendor: "Lenovo".into(),
        device_type: DeviceType::Motherboard,
        modes: Mode::ALL
            .into_iter()
            .map(|mode| ModeDescription {
                name: mode.name().into(),
                value: mode as u32,
                color_mode: mode.color_mode(),
                brightness: Some(BrightnessRange {
                    min: 1,
                    max: 4,
                    current: 4,
                }),
                speed: (mode != Mode::Static).then_some(SpeedRange {
                    min: 1,
                    max: 4,
                    current: 1,
                }),
            })
            .collect(),
        zone_names: vec!["CPU FAN Zone".into(), "Rear FAN Zone".into()],
        led_names: vec!["LED 1".into(), "LED 2".into()],
        capabilities: ControllerCapabilities::PER_LED_COLOR
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io, sync::Arc};

    #[test]
    fn detector_preserves_optional_interface_and_exact_identity() {
        let endpoint = HidEndpointInfo::new(
            Arc::from(&b"test"[..]),
            0x17EF,
            0xC955,
            5,
            0xFF89,
            0xCC,
            None,
            None,
            None,
        );
        assert!(matches(&endpoint));
        let mut wrong = endpoint.clone();
        wrong.vendor_id = 0x17EE;
        assert!(!matches(&wrong));
        let mut wrong = endpoint.clone();
        wrong.product_id = 0xC954;
        assert!(!matches(&wrong));
        let mut wrong = endpoint.clone();
        wrong.usage_page = 0xFF88;
        assert!(!matches(&wrong));
        let mut wrong = endpoint;
        wrong.usage = 0xCD;
        assert!(!matches(&wrong));
    }

    #[test]
    fn native_report_pairs_preserve_zones_offsets_and_padding() {
        let tx = ModeTransaction::new(
            Mode::Specter,
            3,
            2,
            &[Rgb8::new(11, 22, 33), Rgb8::new(44, 55, 66)],
        )
        .unwrap();
        let mut expected = [[0; 64]; 4];
        expected[0][..8].copy_from_slice(&[0xCC, 0x12, 6, 2, 3, 11, 22, 33]);
        expected[1][..3].copy_from_slice(&[0xCC, 0x28, 6]);
        expected[1][33..40].copy_from_slice(&[0x12, 6, 2, 3, 11, 22, 33]);
        expected[2][..8].copy_from_slice(&[0xCC, 0x11, 6, 2, 3, 44, 55, 66]);
        expected[3][..3].copy_from_slice(&[0xCC, 0x28, 6]);
        expected[3][33..40].copy_from_slice(&[0x11, 6, 2, 3, 44, 55, 66]);
        for (report, expected) in tx.reports().iter().zip(expected) {
            assert_eq!(report.as_bytes(), &expected);
        }
    }

    #[test]
    fn all_modes_preserve_wire_values_and_hidden_colors() {
        for (mode, code) in Mode::ALL.into_iter().zip([1, 2, 3, 4, 6, 9, 10]) {
            let tx = ModeTransaction::new(mode, 4, 4, &[Rgb8::new(255, 128, 1); 2]).unwrap();
            let bytes = tx.reports()[0].as_bytes();
            assert_eq!(bytes[2], code);
            assert_eq!(bytes[3], if mode == Mode::Static { 1 } else { 4 });
            assert_eq!(&bytes[5..8], &[255, 128, 1]);
        }
        for invalid in [0, 5, 255] {
            assert!(ModeTransaction::new(Mode::Static, invalid, 1, &[Rgb8::BLACK; 2]).is_err());
            assert!(ModeTransaction::new(Mode::Wave, 1, invalid, &[Rgb8::BLACK; 2]).is_err());
        }
        for count in [0, 1, 3] {
            assert!(ModeTransaction::new(Mode::Static, 1, 1, &vec![Rgb8::BLACK; count]).is_err());
        }
    }

    #[derive(Debug, Default)]
    struct Writer {
        reports: Vec<[u8; 64]>,
        fail_at: Option<usize>,
    }
    impl FeatureWriter<64> for Writer {
        type Error = io::Error;
        fn send_feature_report(&mut self, report: &OutputReport<64>) -> Result<(), Self::Error> {
            if self.fail_at == Some(self.reports.len()) {
                return Err(io::Error::other("injected failure"));
            }
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }

    #[test]
    fn transport_stops_without_retrying_partial_saved_transactions() {
        let tx = ModeTransaction::new(Mode::Static, 4, 1, &[Rgb8::BLACK; 2]).unwrap();
        for count in 0..4 {
            let mut writer = Writer {
                fail_at: Some(count),
                ..Writer::default()
            };
            assert!(tx.apply(&mut writer).is_err());
            assert_eq!(writer.reports.len(), count);
        }
        let mut writer = Writer::default();
        tx.apply(&mut writer).unwrap();
        assert_eq!(
            writer.reports,
            tx.reports()
                .iter()
                .map(|r| *r.as_bytes())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn metadata_retains_native_modes_and_zone_order_without_direct_support() {
        let info = description("Test Board");
        assert_eq!(info.name, "Lenovo Test Board");
        assert_eq!(info.zone_names, ["CPU FAN Zone", "Rear FAN Zone"]);
        assert_eq!(info.led_names, ["LED 1", "LED 2"]);
        assert!(
            !info
                .capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        assert_eq!(info.modes.len(), 7);
        assert_eq!(info.modes[3].color_mode, ModeColorMode::None);
        assert_eq!(info.modes[4].color_mode, ModeColorMode::PerLed);
        assert!(info.modes[0].speed.is_none());
        assert_eq!("rainbow-wave".parse::<Mode>().unwrap(), Mode::RainbowWave);
        assert!("direct".parse::<Mode>().is_err());
    }
}
