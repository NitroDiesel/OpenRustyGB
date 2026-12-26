#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const REPORT_LEN: usize = 168;
pub const LED_COUNT: usize = 12;
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x1462,
    product_id: 0x3FA4,
    interface_number: Some(0),
    usage_page: Some(0xFF00),
    usage: Some(1),
};

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OptixMode {
    Off = 0x00,
    Static = 0x01,
    Breathing = 0x02,
    Flashing = 0x03,
    DoubleFlashing = 0x04,
    Lightning = 0x05,
    Meteor = 0x07,
    Stack = 0x08,
    Rainbow = 0x0F,
    Planetary = 0x10,
    DoubleMeteor = 0x11,
    Energy = 0x12,
    Blink = 0x13,
    Clock = 0x14,
    ColorPulse = 0x15,
    ColorShift = 0x16,
    ColorWave = 0x17,
    Marquee = 0x18,
    RainbowWave = 0x1A,
    Visor = 0x1B,
}

impl OptixMode {
    #[must_use]
    pub const fn uses_speed(self) -> bool {
        !matches!(self, Self::Off | Self::Static)
    }

    #[must_use]
    pub const fn color_kind(self) -> ModeColorMode {
        match self {
            Self::Breathing => ModeColorMode::PerLed,
            Self::Static
            | Self::Meteor
            | Self::Stack
            | Self::Flashing
            | Self::DoubleFlashing
            | Self::Lightning
            | Self::Energy
            | Self::Marquee => ModeColorMode::ModeSpecific,
            _ => ModeColorMode::None,
        }
    }

    const fn mysterious(self) -> u8 {
        match self {
            Self::Rainbow
            | Self::Stack
            | Self::Breathing
            | Self::Flashing
            | Self::DoubleFlashing
            | Self::Static
            | Self::Meteor
            | Self::Lightning
            | Self::Planetary
            | Self::DoubleMeteor
            | Self::Energy
            | Self::Marquee => 0x80,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Brightness(u8),
    Speed(u8),
    ColorCount { expected: usize, actual: usize },
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(value) => {
                write!(f, "MSI Optix brightness must be in 0..=100, got {value}")
            }
            Self::Speed(value) => write!(f, "MSI Optix speed must be in 0..=2, got {value}"),
            Self::ColorCount { expected, actual } => {
                write!(f, "expected exactly {expected} colors, got {actual}")
            }
        }
    }
}

impl std::error::Error for InvalidSettings {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModeTransaction(OutputReport<REPORT_LEN>);

impl ModeTransaction {
    /// Builds the upstream Direct-mode report. Direct shares byte value 0x01
    /// with Static but uses the 12-LED color block at offset 95.
    ///
    /// # Errors
    /// Rejects brightness above the upstream 0..=100 range.
    pub fn direct(brightness: u8, colors: &[Rgb8]) -> Result<Self, InvalidSettings> {
        if brightness > 100 {
            return Err(InvalidSettings::Brightness(brightness));
        }
        if colors.len() != LED_COUNT {
            return Err(InvalidSettings::ColorCount {
                expected: LED_COUNT,
                actual: colors.len(),
            });
        }
        let mut raw = Self::header(0x01, 0xFF, 0xFF, 0xFF, 0, brightness, 0x80);
        for (index, color) in colors.iter().enumerate() {
            let offset = 95 + index * 3;
            raw[offset..offset + 3].copy_from_slice(&[color.r, color.g, color.b]);
        }
        Ok(Self(OutputReport::from_array(raw)))
    }

    /// Builds the exact 168-byte native feature report.
    ///
    /// # Errors
    /// Rejects settings and color counts outside the upstream mode surface.
    pub fn new(
        mode: OptixMode,
        brightness: u8,
        speed: u8,
        colors: &[Rgb8],
    ) -> Result<Self, InvalidSettings> {
        if brightness > 100 {
            return Err(InvalidSettings::Brightness(brightness));
        }
        if mode.uses_speed() && speed > 2 {
            return Err(InvalidSettings::Speed(speed));
        }
        let expected = match mode.color_kind() {
            ModeColorMode::PerLed => LED_COUNT,
            ModeColorMode::ModeSpecific => 1,
            ModeColorMode::None | ModeColorMode::Random => 0,
        };
        if colors.len() != expected {
            return Err(InvalidSettings::ColorCount {
                expected,
                actual: colors.len(),
            });
        }

        let selected = colors
            .first()
            .copied()
            .unwrap_or(Rgb8::new(0xFF, 0xFF, 0xFF));
        let (r, g, b) = if mode.color_kind() == ModeColorMode::ModeSpecific {
            (selected.r, selected.g, selected.b)
        } else {
            (0xFF, 0xFF, 0xFF)
        };
        let mut raw = Self::header(
            mode as u8,
            r,
            g,
            b,
            if mode.uses_speed() { speed } else { 0 },
            brightness,
            mode.mysterious(),
        );
        match mode.color_kind() {
            ModeColorMode::PerLed => {
                for (index, color) in colors.iter().enumerate() {
                    let offset = 95 + index * 3;
                    raw[offset..offset + 3].copy_from_slice(&[color.r, color.g, color.b]);
                }
            }
            ModeColorMode::ModeSpecific => {
                for index in 0..48 {
                    let offset = 23 + index * 3;
                    raw[offset..offset + 3].copy_from_slice(&[selected.r, selected.g, selected.b]);
                }
            }
            ModeColorMode::None | ModeColorMode::Random => {}
        }
        Ok(Self(OutputReport::from_array(raw)))
    }

    fn header(
        mode: u8,
        r: u8,
        g: u8,
        b: u8,
        speed: u8,
        brightness: u8,
        flag: u8,
    ) -> [u8; REPORT_LEN] {
        let mut raw = [0u8; REPORT_LEN];
        raw[0] = 0x72;
        for offset in [0usize, 0x0B] {
            raw[offset + 1] = mode;
            raw[offset + 2] = r;
            raw[offset + 3] = g;
            raw[offset + 4] = b;
            raw[offset + 5] = speed;
            raw[offset + 6] = brightness;
            raw[offset + 8] = 0xFF;
            raw[offset + 10] = flag;
        }
        raw
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<REPORT_LEN> {
        &self.0
    }

    /// Sends the native feature report.
    ///
    /// # Errors
    /// Returns the HID feature-report transport error.
    pub fn apply<W: FeatureWriter<REPORT_LEN>>(&self, writer: &mut W) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

const MODES: [(&str, OptixMode); 20] = [
    ("Static", OptixMode::Static),
    ("Off", OptixMode::Off),
    ("Rainbow", OptixMode::Rainbow),
    ("Meteor", OptixMode::Meteor),
    ("Stack", OptixMode::Stack),
    ("Breathing", OptixMode::Breathing),
    ("Flashing", OptixMode::Flashing),
    ("Double Flashing", OptixMode::DoubleFlashing),
    ("Lightning", OptixMode::Lightning),
    ("Planetary", OptixMode::Planetary),
    ("Double_Meteor", OptixMode::DoubleMeteor),
    ("Energy", OptixMode::Energy),
    ("Blink", OptixMode::Blink),
    ("Clock", OptixMode::Clock),
    ("Color Pulse", OptixMode::ColorPulse),
    ("Color Shift", OptixMode::ColorShift),
    ("Color Wave", OptixMode::ColorWave),
    ("Marquee", OptixMode::Marquee),
    ("Rainbow Wave", OptixMode::RainbowWave),
    ("Visor", OptixMode::Visor),
];

#[must_use]
pub fn description() -> ControllerDescription {
    let brightness = Some(BrightnessRange {
        min: 0,
        max: 100,
        current: 100,
    });
    let speed = Some(SpeedRange {
        min: 0,
        max: 2,
        current: 0,
    });
    let mut modes = vec![ModeDescription {
        name: "Direct".into(),
        value: 1,
        color_mode: ModeColorMode::PerLed,
        speed: None,
        brightness,
    }];
    modes.extend(MODES.into_iter().map(|(name, mode)| ModeDescription {
        name: name.into(),
        value: u32::from(mode as u8),
        color_mode: mode.color_kind(),
        speed: mode.uses_speed().then_some(speed).flatten(),
        brightness: (mode != OptixMode::Off).then_some(brightness).flatten(),
    }));
    ControllerDescription {
        name: "MSI Optix controller".into(),
        vendor: "MSI".into(),
        description: "MSI Optix USB Device".into(),
        device_type: DeviceType::LedStrip,
        modes,
        zone_names: vec!["Backside".into()],
        led_names: (0..LED_COUNT).map(|index| format!("LED {index}")).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn endpoint(interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"optix"[..]),
            0x1462,
            0x3FA4,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn exact_detector_matches_only_native_ipu() {
        assert!(matches(&endpoint(0, 0xFF00, 1)));
        assert!(!matches(&endpoint(1, 0xFF00, 1)));
        assert!(!matches(&endpoint(0, 0xFF00, 2)));
    }

    #[test]
    fn static_packet_duplicates_header_and_repeats_color() {
        let tx = ModeTransaction::new(OptixMode::Static, 100, 0, &[Rgb8::new(1, 2, 3)]).unwrap();
        let raw = tx.report().as_bytes();
        assert_eq!(&raw[..12], &[0x72, 1, 1, 2, 3, 0, 100, 0, 0xFF, 0, 0x80, 0]);
        assert_eq!(&raw[12..23], &[1, 1, 2, 3, 0, 100, 0, 0xFF, 0, 0x80, 0]);
        assert_eq!(&raw[23..29], &[1, 2, 3, 1, 2, 3]);
        assert_eq!(&raw[164..167], &[1, 2, 3]);
    }

    #[test]
    fn direct_packet_starts_colors_at_native_offset() {
        let colors = (0u8..12).map(|i| Rgb8::new(i, 10, 20)).collect::<Vec<_>>();
        let tx = ModeTransaction::direct(42, &colors).unwrap();
        let raw = tx.report().as_bytes();
        assert_eq!(&raw[95..101], &[0, 10, 20, 1, 10, 20]);
        assert_eq!(&raw[128..131], &[11, 10, 20]);
        assert_eq!(raw[10], 0x80);
    }

    #[test]
    fn mysterious_flag_matches_native_switch() {
        assert_eq!(OptixMode::Rainbow.mysterious(), 0x80);
        assert_eq!(OptixMode::Marquee.mysterious(), 0x80);
        assert_eq!(OptixMode::Blink.mysterious(), 0);
        assert_eq!(OptixMode::Visor.mysterious(), 0);
    }

    #[test]
    fn ranges_and_color_shapes_are_enforced() {
        assert!(ModeTransaction::new(OptixMode::Rainbow, 101, 0, &[]).is_err());
        assert!(ModeTransaction::new(OptixMode::Rainbow, 100, 3, &[]).is_err());
        assert!(ModeTransaction::new(OptixMode::Breathing, 100, 0, &[Rgb8::BLACK]).is_err());
    }

    #[test]
    fn metadata_preserves_all_modes_and_topology() {
        let d = description();
        assert_eq!(d.modes.len(), 21);
        assert_eq!(d.led_names.len(), 12);
        assert_eq!(d.zone_names, ["Backside"]);
        assert_eq!(d.device_type, DeviceType::LedStrip);
        assert_eq!(d.modes[11].name, "Double_Meteor");
    }
}
