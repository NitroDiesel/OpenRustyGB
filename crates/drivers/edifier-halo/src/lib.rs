#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, write_exact,
};

pub const REPORT_LEN: usize = 64;
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x2D99,
    product_id: 0xA106,
    interface_number: Some(4),
    usage_page: Some(0xFF14),
    usage: Some(0x0001),
};

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AmbientMode {
    Breathing = 1,
    Rainbow = 2,
    Static = 3,
    GlitteringAndColorful = 4,
    LightFlow = 5,
    DynamicShadows = 6,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Brightness(u8),
    Speed(u8),
    PayloadTooLong(usize),
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(value) => write!(f, "Edifier brightness {value} is outside 1..=3"),
            Self::Speed(value) => write!(f, "Edifier speed {value} is outside 1..=10"),
            Self::PayloadTooLong(value) => {
                write!(f, "Edifier payload length {value} exceeds 57 bytes")
            }
        }
    }
}
impl std::error::Error for InvalidSettings {}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

fn packet(command: u8, payload: &[u8]) -> Result<OutputReport<REPORT_LEN>, InvalidSettings> {
    if payload.len() > 57 {
        return Err(InvalidSettings::PayloadTooLong(payload.len()));
    }
    let mut report = [0_u8; REPORT_LEN];
    report[0] = 0x2E;
    report[1] = 0xAA;
    report[2] = 0xEC;
    report[3] = command;
    report[4] = u8::try_from((payload.len() >> 8) & 0xFF)
        .expect("validated Edifier payload high byte fits");
    report[5] =
        u8::try_from(payload.len() & 0xFF).expect("validated Edifier payload low byte fits");
    report[6..6 + payload.len()].copy_from_slice(payload);
    let checksum = report[1..6 + payload.len()]
        .iter()
        .fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
    report[6 + payload.len()] = checksum;
    Ok(OutputReport::from_array(report))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AmbientTransaction {
    power: OutputReport<REPORT_LEN>,
    effect: OutputReport<REPORT_LEN>,
}
impl AmbientTransaction {
    /// Builds the two HID writes used by the native ambient controller after its first-update suppression.
    ///
    /// # Errors
    /// Rejects brightness outside 1..=3 or speed outside 1..=10.
    pub fn new(
        mode: AmbientMode,
        color: Rgb8,
        brightness: u8,
        speed: u8,
    ) -> Result<Self, InvalidSettings> {
        if !(1..=3).contains(&brightness) {
            return Err(InvalidSettings::Brightness(brightness));
        }
        if !(1..=10).contains(&speed) {
            return Err(InvalidSettings::Speed(speed));
        }
        let raw_brightness = match brightness {
            1 => 0x14,
            2 => 0x28,
            _ => 0x3C,
        };
        Ok(Self {
            power: packet(0x6B, &[0, 0, 0, 0, 1, 0xFF, 0xFF])?,
            effect: packet(
                0x6B,
                &[
                    0x13,
                    mode as u8,
                    color.r,
                    color.g,
                    color.b,
                    raw_brightness,
                    speed,
                ],
            )?,
        })
    }
    #[must_use]
    pub const fn reports(&self) -> [&OutputReport<REPORT_LEN>; 2] {
        [&self.power, &self.effect]
    }
    /// # Errors
    /// Returns a transport or short-write error.
    pub fn apply<W: OutputWriter<REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        write_exact(writer, &self.power)?;
        write_exact(writer, &self.effect)?;
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScreenColorTransaction(OutputReport<REPORT_LEN>);
impl ScreenColorTransaction {
    /// # Errors
    /// Only internal fixed-size packet construction can fail.
    pub fn new(color: Rgb8) -> Result<Self, InvalidSettings> {
        Ok(Self(packet(0xEF, &[0x03, color.r, color.g, color.b])?))
    }
    #[must_use]
    pub const fn report(&self) -> &OutputReport<REPORT_LEN> {
        &self.0
    }
    /// # Errors
    /// Returns a transport or short-write error.
    pub fn apply<W: OutputWriter<REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        write_exact(writer, &self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScreenMode {
    Clock(u8),
    UiCategory(u8),
}
impl ScreenMode {
    /// # Errors
    /// Clock indices are 0..=10 and UI categories are 1..=8.
    pub fn transaction(self, color: Rgb8) -> Result<ScreenModeTransaction, InvalidScreenMode> {
        match self {
            Self::Clock(index) if index <= 10 => Ok(ScreenModeTransaction::scene(0, index, color)),
            Self::UiCategory(category) if (1..=8).contains(&category) => {
                Ok(ScreenModeTransaction::ui(category, color))
            }
            Self::Clock(index) => Err(InvalidScreenMode::Clock(index)),
            Self::UiCategory(category) => Err(InvalidScreenMode::Category(category)),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidScreenMode {
    Clock(u8),
    Category(u8),
}
impl fmt::Display for InvalidScreenMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clock(v) => write!(f, "Edifier clock index {v} is outside 0..=10"),
            Self::Category(v) => write!(f, "Edifier UI category {v} is outside 1..=8"),
        }
    }
}
impl std::error::Error for InvalidScreenMode {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScreenModeTransaction(OutputReport<REPORT_LEN>);
impl ScreenModeTransaction {
    fn scene(category: u8, index: u8, color: Rgb8) -> Self {
        Self(
            packet(
                0xEF,
                &[0x01, color.r, color.g, color.b, 0, 1, category, index, 0xFF],
            )
            .expect("fixed Edifier scene payload fits"),
        )
    }
    fn ui(model: u8, color: Rgb8) -> Self {
        Self(
            packet(
                0xEF,
                &[0x02, color.r, color.g, color.b, 0, 1, model, 0xFF, 0xFF],
            )
            .expect("fixed Edifier UI payload fits"),
        )
    }
    #[must_use]
    pub const fn report(&self) -> &OutputReport<REPORT_LEN> {
        &self.0
    }
    /// # Errors
    /// Returns a transport or short-write error.
    pub fn apply<W: OutputWriter<REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        write_exact(writer, &self.0)
    }
}

#[must_use]
pub fn ambient_description() -> ControllerDescription {
    let speed = || {
        Some(SpeedRange {
            min: 1,
            max: 10,
            current: 10,
        })
    };
    let brightness = || {
        Some(BrightnessRange {
            min: 1,
            max: 3,
            current: 3,
        })
    };
    let mode = |name: &str, value: AmbientMode, color_mode: ModeColorMode, has_speed: bool| {
        ModeDescription {
            name: name.into(),
            value: u32::from(value as u8),
            color_mode,
            speed: has_speed.then(speed).flatten(),
            brightness: brightness(),
        }
    };
    ControllerDescription {
        name: "Edifier Halo Pixelbar - Light Effects".into(),
        vendor: "Edifier".into(),
        description: "Edifier Halo PixelBar Light Effects".into(),
        device_type: DeviceType::Speaker,
        modes: vec![
            mode(
                "Breathing",
                AmbientMode::Breathing,
                ModeColorMode::PerLed,
                true,
            ),
            mode("Rainbow", AmbientMode::Rainbow, ModeColorMode::None, true),
            mode(
                "Static",
                AmbientMode::Static,
                ModeColorMode::ModeSpecific,
                false,
            ),
            mode(
                "Glittering and colorful",
                AmbientMode::GlitteringAndColorful,
                ModeColorMode::None,
                true,
            ),
            mode(
                "Light-flow",
                AmbientMode::LightFlow,
                ModeColorMode::None,
                true,
            ),
            mode(
                "Dynamic Shadows",
                AmbientMode::DynamicShadows,
                ModeColorMode::None,
                true,
            ),
        ],
        zone_names: vec!["Light Effects".into()],
        led_names: vec!["Light Effects".into()],
        capabilities: ControllerCapabilities::EFFECTS.union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[must_use]
pub fn screen_description() -> ControllerDescription {
    let mut modes = Vec::with_capacity(19);
    for index in 0_u8..11 {
        modes.push(ModeDescription {
            name: format!("Clock {}", index + 1),
            value: u32::from(index),
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        });
    }
    for (name, category) in [
        ("Gaming", 1_u8),
        ("Work", 2),
        ("Study", 3),
        ("Cats", 4),
        ("Dogs", 5),
        ("Buzzwords", 6),
        ("Cyberpunk", 7),
        ("Spectrum", 8),
    ] {
        modes.push(ModeDescription {
            name: name.into(),
            value: u32::from(category) << 8,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        });
    }
    ControllerDescription {
        name: "Edifier Halo Pixelbar - Pixel Display".into(),
        vendor: "Edifier".into(),
        description: "Edifier Halo PixelBar Pixel Display Color".into(),
        device_type: DeviceType::Speaker,
        modes,
        zone_names: vec!["Screen Color".into()],
        led_names: vec!["Screen Text".into()],
        capabilities: ControllerCapabilities::EFFECTS.union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;
    use std::sync::Arc;

    fn endpoint(interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"edifier"[..]),
            0x2D99,
            0xA106,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }
    #[test]
    fn detector_is_exact_ipu_match() {
        assert!(matches(&endpoint(4, 0xFF14, 1)));
        assert!(!matches(&endpoint(3, 0xFF14, 1)));
        assert!(!matches(&endpoint(4, 0xFF14, 2)));
        assert!(!matches(&endpoint(4, 0xFF15, 1)));
    }
    #[test]
    fn ambient_packets_match_native_bytes_and_checksum() {
        let tx = AmbientTransaction::new(AmbientMode::Breathing, Rgb8::new(1, 2, 3), 2, 7).unwrap();
        let [power, effect] = tx.reports();
        assert_eq!(
            &power.as_bytes()[..14],
            &[
                0x2E, 0xAA, 0xEC, 0x6B, 0, 7, 0, 0, 0, 0, 1, 0xFF, 0xFF, 0x07
            ]
        );
        assert_eq!(
            &effect.as_bytes()[..14],
            &[
                0x2E, 0xAA, 0xEC, 0x6B, 0, 7, 0x13, 1, 1, 2, 3, 0x28, 7, 0x51
            ]
        );
    }
    #[test]
    fn brightness_translation_and_validation_match_native_public_range() {
        for (level, raw) in [(1, 0x14), (2, 0x28), (3, 0x3C)] {
            let tx = AmbientTransaction::new(AmbientMode::Static, Rgb8::BLACK, level, 1).unwrap();
            assert_eq!(tx.reports()[1].as_bytes()[11], raw);
        }
        assert!(AmbientTransaction::new(AmbientMode::Static, Rgb8::BLACK, 0, 1).is_err());
        assert!(AmbientTransaction::new(AmbientMode::Static, Rgb8::BLACK, 3, 11).is_err());
    }
    #[test]
    fn screen_color_scene_and_ui_packets_are_exact() {
        let c = Rgb8::new(0x11, 0x22, 0x33);
        let color = ScreenColorTransaction::new(c).unwrap();
        assert_eq!(
            &color.report().as_bytes()[..11],
            &[0x2E, 0xAA, 0xEC, 0xEF, 0, 4, 3, 0x11, 0x22, 0x33, 0xF2]
        );
        let scene = ScreenMode::Clock(10).transaction(c).unwrap();
        assert_eq!(
            &scene.report().as_bytes()[6..15],
            &[1, 0x11, 0x22, 0x33, 0, 1, 0, 10, 0xFF]
        );
        let ui = ScreenMode::UiCategory(8).transaction(c).unwrap();
        assert_eq!(
            &ui.report().as_bytes()[6..15],
            &[2, 0x11, 0x22, 0x33, 0, 1, 8, 0xFF, 0xFF]
        );
    }
    #[test]
    fn screen_mode_ranges_are_rejected() {
        assert!(ScreenMode::Clock(11).transaction(Rgb8::BLACK).is_err());
        assert!(ScreenMode::UiCategory(0).transaction(Rgb8::BLACK).is_err());
        assert!(ScreenMode::UiCategory(9).transaction(Rgb8::BLACK).is_err());
    }
    #[derive(Default)]
    struct Recorder(Vec<[u8; REPORT_LEN]>);
    impl OutputWriter<REPORT_LEN> for Recorder {
        type Error = Infallible;
        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.0.push(*report.as_bytes());
            Ok(REPORT_LEN)
        }
    }
    struct Short;
    impl OutputWriter<REPORT_LEN> for Short {
        type Error = Infallible;
        fn write_output(&mut self, _: &OutputReport<REPORT_LEN>) -> Result<usize, Self::Error> {
            Ok(REPORT_LEN - 1)
        }
    }
    #[test]
    fn apply_preserves_two_write_ambient_sequence_and_short_writes_fail() {
        let tx = AmbientTransaction::new(AmbientMode::Static, Rgb8::BLACK, 3, 1).unwrap();
        let mut r = Recorder::default();
        tx.apply(&mut r).unwrap();
        assert_eq!(r.0.len(), 2);
        let mut s = Short;
        assert!(tx.apply(&mut s).is_err());
    }
    #[test]
    fn logical_controller_metadata_preserves_topology_and_modes() {
        let a = ambient_description();
        let s = screen_description();
        assert_eq!(a.modes.len(), 6);
        assert_eq!(a.modes[2].name, "Static");
        assert_eq!(a.led_names.len(), 1);
        assert_eq!(s.modes.len(), 19);
        assert_eq!(s.modes[10].name, "Clock 11");
        assert_eq!(s.modes[11].name, "Gaming");
        assert_eq!(s.modes[18].name, "Spectrum");
    }
}
