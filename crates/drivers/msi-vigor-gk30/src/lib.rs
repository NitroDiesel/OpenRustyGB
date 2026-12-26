#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactHidMatch, FeatureWriter, HidEndpointInfo, OutputReport, send_feature,
};

pub const MATCH: ExactHidMatch = ExactHidMatch {
    vendor_id: 0x0DB0,
    product_id: 0x0B30,
    interface_number: 1,
    usage_page: 0xFF01,
    usage: 1,
};
pub const FEATURE_REPORT_LEN: usize = 8;
pub const LED_COUNT: usize = 6;
pub const REPORT_ID: u8 = 0x07;
const SETTLE_DELAY: Duration = Duration::from_millis(10);
const PALETTE: [[[u8; 2]; 2]; 2] = [[[0x00, 0x04], [0x02, 0x03]], [[0x00, 0x05], [0x01, 0x06]]];

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VigorMode {
    Off = 0x00,
    Static = 0x10,
    Breathing = 0x20,
    Rainbow = 0x30,
    Meteor = 0x40,
    Ripple = 0x50,
    Dimming = 0x60,
    Custom = 0x70,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    Left = 0,
    Right = 1,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModeColor {
    None,
    Specific(Rgb8),
    Random,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Brightness(u8),
    Speed(u8),
    ColorCount { expected: usize, actual: usize },
    ColorMode(VigorMode),
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(value) => {
                write!(f, "MSI Vigor GK30 brightness {value} is outside 1..=3")
            }
            Self::Speed(value) => write!(f, "MSI Vigor GK30 speed {value} is outside 1..=3"),
            Self::ColorCount { expected, actual } => {
                write!(
                    f,
                    "MSI Vigor GK30 mode requires {expected} colors, got {actual}"
                )
            }
            Self::ColorMode(mode) => write!(
                f,
                "invalid color selection for MSI Vigor GK30 {mode:?} mode"
            ),
        }
    }
}

impl std::error::Error for InvalidSettings {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModeTransaction(OutputReport<FEATURE_REPORT_LEN>);

impl ModeTransaction {
    /// Builds the exact eight-byte native automatic-save feature report.
    ///
    /// # Errors
    /// Rejects settings not exposed by the native RGB controller metadata.
    pub fn new(
        mode: VigorMode,
        colors: &[Rgb8],
        color: ModeColor,
        brightness: u8,
        speed: u8,
        direction: Direction,
    ) -> Result<Self, InvalidSettings> {
        validate(mode, colors, color, brightness, speed)?;

        let mut bytes = [0; FEATURE_REPORT_LEN];
        bytes[0] = REPORT_ID;
        bytes[1] = 0xFF;
        bytes[2] = mode as u8;

        if let ModeColor::Specific(rgb) = color
            && rgb == Rgb8::BLACK
        {
            bytes[2] = VigorMode::Off as u8;
            return Ok(Self(OutputReport::from_array(bytes)));
        }

        match mode {
            VigorMode::Off => {}
            VigorMode::Custom => {
                if colors.iter().all(|value| *value == Rgb8::BLACK) {
                    bytes[2] = VigorMode::Off as u8;
                    return Ok(Self(OutputReport::from_array(bytes)));
                }
                for (index, rgb) in colors.iter().enumerate() {
                    let palette = colour_index(*rgb);
                    let byte = 3 + index / 2;
                    bytes[byte] |= if index % 2 == 0 {
                        palette << 4
                    } else {
                        palette
                    };
                }
                bytes[6] = brightness;
            }
            VigorMode::Static => {
                let ModeColor::Specific(rgb) = color else {
                    unreachable!()
                };
                bytes[3] = colour_index(rgb);
                bytes[6] = brightness;
            }
            VigorMode::Breathing => {
                bytes[3] = match color {
                    ModeColor::Random => 0,
                    ModeColor::Specific(rgb) => colour_index(rgb).wrapping_add(1),
                    ModeColor::None => unreachable!(),
                };
                bytes[5] = speed;
                bytes[6] = brightness;
            }
            VigorMode::Dimming => {
                let ModeColor::Specific(rgb) = color else {
                    unreachable!()
                };
                bytes[3] = colour_index(rgb);
                bytes[5] = speed;
                bytes[6] = brightness;
            }
            VigorMode::Rainbow | VigorMode::Meteor => {
                bytes[4] = direction as u8;
                bytes[5] = speed;
                bytes[6] = brightness;
            }
            VigorMode::Ripple => {
                bytes[5] = speed;
                bytes[6] = brightness;
            }
        }
        Ok(Self(OutputReport::from_array(bytes)))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<FEATURE_REPORT_LEN> {
        &self.0
    }

    /// Sends the native feature report and preserves its 10 ms post-write pacing.
    ///
    /// # Errors
    /// Returns the HID transport error.
    pub fn apply<W: FeatureWriter<FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        send_feature(writer, &self.0)?;
        thread::sleep(SETTLE_DELAY);
        Ok(())
    }
}

fn validate(
    mode: VigorMode,
    colors: &[Rgb8],
    color: ModeColor,
    brightness: u8,
    speed: u8,
) -> Result<(), InvalidSettings> {
    let has_brightness = mode != VigorMode::Off;
    let has_speed = matches!(
        mode,
        VigorMode::Breathing
            | VigorMode::Rainbow
            | VigorMode::Meteor
            | VigorMode::Ripple
            | VigorMode::Dimming
    );
    if has_brightness && !(1..=3).contains(&brightness) {
        return Err(InvalidSettings::Brightness(brightness));
    }
    if has_speed && !(1..=3).contains(&speed) {
        return Err(InvalidSettings::Speed(speed));
    }
    let expected_colors = if mode == VigorMode::Custom {
        LED_COUNT
    } else {
        0
    };
    if colors.len() != expected_colors {
        return Err(InvalidSettings::ColorCount {
            expected: expected_colors,
            actual: colors.len(),
        });
    }
    let valid_color = match mode {
        VigorMode::Static | VigorMode::Dimming => matches!(color, ModeColor::Specific(_)),
        VigorMode::Breathing => matches!(color, ModeColor::Specific(_) | ModeColor::Random),
        _ => color == ModeColor::None,
    };
    if !valid_color {
        return Err(InvalidSettings::ColorMode(mode));
    }
    Ok(())
}

/// Reproduces the native seven-color palette quantizer. Upstream performs
/// integer division before `round`, so each channel becomes 1 only when tied
/// for the largest channel value.
#[must_use]
pub fn colour_index(rgb: Rgb8) -> u8 {
    let largest = rgb.r.max(rgb.g).max(rgb.b).max(1);
    let r = usize::from(rgb.r / largest);
    let g = usize::from(rgb.g / largest);
    let b = usize::from(rgb.b / largest);
    PALETTE[r][g][b]
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn description() -> ControllerDescription {
    let brightness = || {
        Some(BrightnessRange {
            min: 1,
            max: 3,
            current: 3,
        })
    };
    let speed = || {
        Some(SpeedRange {
            min: 1,
            max: 3,
            current: 1,
        })
    };
    ControllerDescription {
        name: "MSI Vigor GK30 controller".into(),
        vendor: "MSI".into(),
        description: "MSI VigorGK30 USB Device".into(),
        device_type: DeviceType::Keyboard,
        modes: vec![
            ModeDescription {
                name: "Custom".into(),
                value: 0x70,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: brightness(),
            },
            ModeDescription {
                name: "Static".into(),
                value: 0x10,
                color_mode: ModeColorMode::ModeSpecific,
                speed: None,
                brightness: brightness(),
            },
            ModeDescription {
                name: "Off".into(),
                value: 0x00,
                color_mode: ModeColorMode::None,
                speed: None,
                brightness: None,
            },
            ModeDescription {
                name: "Breathing".into(),
                value: 0x20,
                color_mode: ModeColorMode::ModeSpecific,
                speed: speed(),
                brightness: brightness(),
            },
            ModeDescription {
                name: "Rainbow".into(),
                value: 0x30,
                color_mode: ModeColorMode::None,
                speed: speed(),
                brightness: brightness(),
            },
            ModeDescription {
                name: "Meteor".into(),
                value: 0x40,
                color_mode: ModeColorMode::None,
                speed: speed(),
                brightness: brightness(),
            },
            ModeDescription {
                name: "Ripple".into(),
                value: 0x50,
                color_mode: ModeColorMode::None,
                speed: speed(),
                brightness: brightness(),
            },
            ModeDescription {
                name: "Dimming".into(),
                value: 0x60,
                color_mode: ModeColorMode::ModeSpecific,
                speed: speed(),
                brightness: brightness(),
            },
        ],
        zone_names: vec!["Keyboard".into()],
        led_names: (0..LED_COUNT).map(|index| format!("LED {index}")).collect(),
        capabilities: ControllerCapabilities::EFFECTS
            .union(ControllerCapabilities::BRIGHTNESS)
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;
    use std::sync::Arc;

    #[derive(Default)]
    struct Recorder(Vec<[u8; FEATURE_REPORT_LEN]>);
    impl FeatureWriter<FEATURE_REPORT_LEN> for Recorder {
        type Error = Infallible;
        fn send_feature_report(
            &mut self,
            report: &OutputReport<FEATURE_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.0.push(*report.as_bytes());
            Ok(())
        }
    }

    fn endpoint(interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"vigor"[..]),
            0x0DB0,
            0x0B30,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detector_match_is_exact() {
        assert!(matches(&endpoint(1, 0xFF01, 1)));
        assert!(!matches(&endpoint(0, 0xFF01, 1)));
        assert!(!matches(&endpoint(1, 0xFF00, 1)));
        assert!(!matches(&endpoint(1, 0xFF01, 2)));
    }

    #[test]
    fn palette_matches_native_integer_quantizer() {
        assert_eq!(colour_index(Rgb8::new(255, 0, 0)), 0);
        assert_eq!(colour_index(Rgb8::new(255, 255, 0)), 1);
        assert_eq!(colour_index(Rgb8::new(0, 255, 0)), 2);
        assert_eq!(colour_index(Rgb8::new(0, 255, 255)), 3);
        assert_eq!(colour_index(Rgb8::new(0, 0, 255)), 4);
        assert_eq!(colour_index(Rgb8::new(255, 0, 255)), 5);
        assert_eq!(colour_index(Rgb8::new(255, 255, 255)), 6);
        assert_eq!(colour_index(Rgb8::new(250, 249, 249)), 0);
    }

    #[test]
    fn custom_report_packs_six_palette_nibbles() {
        let colors = [
            Rgb8::new(255, 0, 0),
            Rgb8::new(255, 255, 0),
            Rgb8::new(0, 255, 0),
            Rgb8::new(0, 255, 255),
            Rgb8::new(0, 0, 255),
            Rgb8::new(255, 0, 255),
        ];
        let tx = ModeTransaction::new(
            VigorMode::Custom,
            &colors,
            ModeColor::None,
            3,
            0,
            Direction::Left,
        )
        .unwrap();
        assert_eq!(
            tx.report().as_bytes(),
            &[0x07, 0xFF, 0x70, 0x01, 0x23, 0x45, 0x03, 0]
        );
    }

    #[test]
    fn native_black_special_cases_turn_mode_off() {
        let static_off = ModeTransaction::new(
            VigorMode::Static,
            &[],
            ModeColor::Specific(Rgb8::BLACK),
            3,
            0,
            Direction::Left,
        )
        .unwrap();
        assert_eq!(static_off.report().as_bytes(), &[7, 0xFF, 0, 0, 0, 0, 0, 0]);
        let custom_off = ModeTransaction::new(
            VigorMode::Custom,
            &[Rgb8::BLACK; 6],
            ModeColor::None,
            3,
            0,
            Direction::Left,
        )
        .unwrap();
        assert_eq!(custom_off.report().as_bytes(), &[7, 0xFF, 0, 0, 0, 0, 0, 0]);
        let breathing_off = ModeTransaction::new(
            VigorMode::Breathing,
            &[],
            ModeColor::Specific(Rgb8::BLACK),
            3,
            1,
            Direction::Left,
        )
        .unwrap();
        assert_eq!(
            breathing_off.report().as_bytes(),
            &[7, 0xFF, 0, 0, 0, 0, 0, 0]
        );
        let dimming_off = ModeTransaction::new(
            VigorMode::Dimming,
            &[],
            ModeColor::Specific(Rgb8::BLACK),
            3,
            1,
            Direction::Left,
        )
        .unwrap();
        assert_eq!(
            dimming_off.report().as_bytes(),
            &[7, 0xFF, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn breathing_random_and_shifted_specific_match_native() {
        let random = ModeTransaction::new(
            VigorMode::Breathing,
            &[],
            ModeColor::Random,
            3,
            1,
            Direction::Left,
        )
        .unwrap();
        assert_eq!(random.report().as_bytes(), &[7, 0xFF, 0x20, 0, 0, 1, 3, 0]);
        let red = ModeTransaction::new(
            VigorMode::Breathing,
            &[],
            ModeColor::Specific(Rgb8::new(255, 0, 0)),
            2,
            3,
            Direction::Left,
        )
        .unwrap();
        assert_eq!(red.report().as_bytes(), &[7, 0xFF, 0x20, 1, 0, 3, 2, 0]);
    }

    #[test]
    fn directional_and_non_directional_modes_use_native_offsets() {
        let rainbow = ModeTransaction::new(
            VigorMode::Rainbow,
            &[],
            ModeColor::None,
            2,
            3,
            Direction::Right,
        )
        .unwrap();
        assert_eq!(rainbow.report().as_bytes(), &[7, 0xFF, 0x30, 0, 1, 3, 2, 0]);
        let ripple = ModeTransaction::new(
            VigorMode::Ripple,
            &[],
            ModeColor::None,
            1,
            2,
            Direction::Right,
        )
        .unwrap();
        assert_eq!(ripple.report().as_bytes(), &[7, 0xFF, 0x50, 0, 0, 2, 1, 0]);
    }

    #[test]
    fn invalid_native_ui_values_are_rejected() {
        assert!(
            ModeTransaction::new(
                VigorMode::Static,
                &[],
                ModeColor::Specific(Rgb8::new(1, 2, 3)),
                0,
                0,
                Direction::Left
            )
            .is_err()
        );
        assert!(
            ModeTransaction::new(
                VigorMode::Rainbow,
                &[],
                ModeColor::None,
                3,
                4,
                Direction::Left
            )
            .is_err()
        );
        assert!(
            ModeTransaction::new(
                VigorMode::Custom,
                &[Rgb8::BLACK; 5],
                ModeColor::None,
                3,
                0,
                Direction::Left
            )
            .is_err()
        );
    }

    #[test]
    fn model_metadata_preserves_native_order_and_layout() {
        let d = description();
        assert_eq!(d.name, "MSI Vigor GK30 controller");
        assert_eq!(d.device_type, DeviceType::Keyboard);
        assert_eq!(
            d.modes.iter().map(|mode| mode.value).collect::<Vec<_>>(),
            [0x70, 0x10, 0, 0x20, 0x30, 0x40, 0x50, 0x60]
        );
        assert_eq!(d.zone_names, ["Keyboard"]);
        assert_eq!(
            d.led_names,
            ["LED 0", "LED 1", "LED 2", "LED 3", "LED 4", "LED 5"]
        );
    }

    #[test]
    fn apply_sends_exact_feature_report() {
        let tx = ModeTransaction::new(VigorMode::Off, &[], ModeColor::None, 0, 0, Direction::Left)
            .unwrap();
        let mut recorder = Recorder::default();
        tx.apply(&mut recorder).unwrap();
        assert_eq!(recorder.0, vec![[7, 0xFF, 0, 0, 0, 0, 0, 0]]);
    }
}
