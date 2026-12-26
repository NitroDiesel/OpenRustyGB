#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const FEATURE_REPORT_LEN: usize = 9;
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x1044,
    product_id: 0x7A42,
    interface_number: Some(0),
    usage_page: Some(0xFF01),
    usage: Some(0x0001),
};

pub const SPEED_MIN: u8 = 0;
pub const SPEED_MAX: u8 = 5;
pub const SPEED_NORMAL: u8 = 2;
pub const BRIGHTNESS_MIN: u8 = 0;
pub const BRIGHTNESS_MAX: u8 = 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Atc800Mode {
    Off = 0x00,
    Custom = 0x01,
    Breathing = 0x02,
    SpectrumCycle = 0x03,
    Flashing = 0x04,
    DoubleFlashing = 0x05,
    Gradient = 0x06,
    ColorShift = 0x07,
    RainbowWave = 0x08,
    Radiate = 0x09,
    RainbowLoop = 0x0A,
    Tricolor = 0x0B,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Zone {
    Fans = 0,
    Top = 1,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Brightness(u8),
    Speed(u8),
    ColorCount {
        mode: Atc800Mode,
        count: usize,
        min: usize,
        max: usize,
    },
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(value) => write!(
                f,
                "ATC800 brightness must be in {BRIGHTNESS_MIN}..={BRIGHTNESS_MAX}, got {value}"
            ),
            Self::Speed(value) => write!(
                f,
                "ATC800 speed must be in {SPEED_MIN}..={SPEED_MAX}, got {value}"
            ),
            Self::ColorCount {
                mode,
                count,
                min,
                max,
            } => write!(
                f,
                "ATC800 {mode:?} requires {min}..={max} colors, got {count}"
            ),
        }
    }
}

impl std::error::Error for InvalidSettings {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModeTransaction {
    reports: Vec<OutputReport<FEATURE_REPORT_LEN>>,
}

impl ModeTransaction {
    /// Serializes the exact native feature-report sequence for one logical zone.
    ///
    /// The C++ implementation reads uninitialized entries when Color Shift is
    /// configured with fewer than eight colors. Rust deterministically pads
    /// those protocol slots with black; the advertised color count is preserved.
    ///
    /// # Errors
    ///
    /// Rejects settings outside the ranges exposed by the pinned controller.
    #[allow(clippy::too_many_lines)]
    pub fn new(
        zone: Zone,
        mode: Atc800Mode,
        brightness: u8,
        speed: u8,
        colors: &[Rgb8],
    ) -> Result<Self, InvalidSettings> {
        validate(mode, brightness, speed, colors.len())?;

        let scaled_brightness = if brightness <= BRIGHTNESS_MAX {
            (brightness + 1) * 0x0A
        } else {
            0
        };
        let mut palette = [Rgb8::BLACK; 8];
        palette[..colors.len()].copy_from_slice(colors);
        let protocol_zone = match zone {
            Zone::Fans => 0x01,
            Zone::Top => 0x00,
        };
        let mut reports = Vec::with_capacity(7);

        match mode {
            Atc800Mode::Off => match zone {
                Zone::Top => {
                    reports.push(disable_indicator());
                    reports.push(mode_report(0x01, 0x3C, 0x02, 0x02, 0x00));
                    reports.push(one_color(0xBC, Rgb8::BLACK));
                    reports.push(commit());
                }
                Zone::Fans => {
                    reports.push(mode_report(0x01, 0x3C, 0x02, 0x02, 0x01));
                    push_four_pairs(&mut reports, 0x01, &[Rgb8::BLACK; 8]);
                    reports.push(commit());
                }
            },
            Atc800Mode::Custom => match zone {
                Zone::Top => {
                    reports.push(disable_indicator());
                    reports.push(mode_report(mode as u8, scaled_brightness, 0x02, 0x00, 0x00));
                    reports.push(one_color(0xBC, palette[0]));
                    reports.push(commit());
                }
                Zone::Fans => {
                    reports.push(mode_report(mode as u8, scaled_brightness, 0x02, 0x00, 0x01));
                    push_repeated_color_pairs(&mut reports, mode as u8, palette[0]);
                    reports.push(commit());
                }
            },
            Atc800Mode::Breathing => match zone {
                Zone::Top => {
                    reports.push(disable_indicator());
                    reports.push(mode_report(mode as u8, 0x3C, speed, 0x00, 0x00));
                    reports.push(one_color(0xBC, palette[0]));
                    reports.push(commit());
                }
                Zone::Fans => {
                    reports.push(mode_report(mode as u8, 0x3C, speed, 0x00, 0x01));
                    push_repeated_color_pairs(&mut reports, mode as u8, palette[0]);
                    reports.push(commit());
                }
            },
            Atc800Mode::SpectrumCycle => {
                if zone == Zone::Top {
                    reports.push(disable_indicator());
                }
                reports.push(mode_report(
                    mode as u8,
                    scaled_brightness,
                    speed,
                    0x00,
                    protocol_zone,
                ));
                reports.push(commit());
            }
            Atc800Mode::Flashing | Atc800Mode::DoubleFlashing => match zone {
                Zone::Top => {
                    reports.push(disable_indicator());
                    reports.push(mode_report(
                        mode as u8,
                        scaled_brightness,
                        speed,
                        0x00,
                        0x00,
                    ));
                    reports.push(one_color(0xBC, palette[0]));
                    reports.push(commit());
                }
                Zone::Fans => {
                    reports.push(mode_report(
                        mode as u8,
                        scaled_brightness,
                        speed,
                        0x00,
                        0x01,
                    ));
                    push_repeated_color_pairs(&mut reports, mode as u8, palette[0]);
                    reports.push(commit());
                }
            },
            Atc800Mode::Gradient => match zone {
                Zone::Top => {
                    reports.push(disable_indicator());
                    reports.push(mode_report(
                        mode as u8,
                        scaled_brightness,
                        speed,
                        0x00,
                        0x00,
                    ));
                    reports.push(one_color(0xCD, palette[0]));
                    reports.push(mode_report(
                        mode as u8,
                        scaled_brightness,
                        speed,
                        0x0A,
                        0x00,
                    ));
                    reports.push(commit());
                }
                Zone::Fans => {
                    reports.push(mode_report(
                        mode as u8,
                        scaled_brightness,
                        speed,
                        0x08,
                        0x01,
                    ));
                    reports.push(one_color(0xCD, palette[0]));
                    reports.push(mode_report(
                        mode as u8,
                        scaled_brightness,
                        speed,
                        0x0A,
                        0x01,
                    ));
                    reports.push(commit());
                }
            },
            Atc800Mode::ColorShift => {
                reports.push(disable_indicator());
                reports.push(mode_report(
                    mode as u8,
                    scaled_brightness,
                    speed,
                    u8::try_from(colors.len()).unwrap_or(0),
                    0x02,
                ));
                push_four_pairs(&mut reports, mode as u8, &palette);
                reports.push(commit());
            }
            Atc800Mode::RainbowWave => {
                if zone == Zone::Top {
                    reports.push(disable_indicator());
                }
                reports.push(mode_report(
                    mode as u8,
                    scaled_brightness,
                    speed,
                    0x02,
                    protocol_zone,
                ));
                reports.push(commit());
            }
            Atc800Mode::Radiate => {
                reports.push(disable_indicator());
                reports.push(mode_report(
                    mode as u8,
                    scaled_brightness,
                    speed,
                    0x02,
                    0x02,
                ));
                push_four_pairs(&mut reports, mode as u8, &palette);
                reports.push(commit());
            }
            Atc800Mode::RainbowLoop => {
                if zone == Zone::Top {
                    reports.push(disable_indicator());
                }
                let flag = if zone == Zone::Fans { 0x08 } else { 0x00 };
                reports.push(mode_report(
                    mode as u8,
                    scaled_brightness,
                    speed,
                    flag,
                    zone as u8,
                ));
                reports.push(commit());
            }
            Atc800Mode::Tricolor => {
                if zone == Zone::Top {
                    reports.push(disable_indicator());
                }
                reports.push(mode_report(
                    mode as u8,
                    scaled_brightness,
                    speed,
                    0x02,
                    protocol_zone,
                ));
                push_four_pairs(&mut reports, mode as u8, &palette);
                reports.push(commit());
            }
        }

        Ok(Self { reports })
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<FEATURE_REPORT_LEN>] {
        &self.reports
    }

    /// Sends the native feature reports without adding delay; upstream has no pacing sleeps.
    ///
    /// # Errors
    ///
    /// Stops on the first feature-report transport failure.
    pub fn apply<W: FeatureWriter<FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.reports {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

fn validate(
    mode: Atc800Mode,
    brightness: u8,
    speed: u8,
    color_count: usize,
) -> Result<(), InvalidSettings> {
    let uses_brightness = !matches!(mode, Atc800Mode::Off | Atc800Mode::Breathing);
    if uses_brightness && !(BRIGHTNESS_MIN..=BRIGHTNESS_MAX).contains(&brightness) {
        return Err(InvalidSettings::Brightness(brightness));
    }
    let uses_speed = !matches!(mode, Atc800Mode::Off | Atc800Mode::Custom);
    if uses_speed && !(SPEED_MIN..=SPEED_MAX).contains(&speed) {
        return Err(InvalidSettings::Speed(speed));
    }
    let (min, max) = match mode {
        Atc800Mode::Off
        | Atc800Mode::SpectrumCycle
        | Atc800Mode::RainbowWave
        | Atc800Mode::RainbowLoop => (0, 0),
        Atc800Mode::Custom
        | Atc800Mode::Breathing
        | Atc800Mode::Flashing
        | Atc800Mode::DoubleFlashing
        | Atc800Mode::Gradient => (1, 1),
        Atc800Mode::ColorShift => (2, 8),
        Atc800Mode::Radiate => (8, 8),
        Atc800Mode::Tricolor => (3, 3),
    };
    if !(min..=max).contains(&color_count) {
        return Err(InvalidSettings::ColorCount {
            mode,
            count: color_count,
            min,
            max,
        });
    }
    Ok(())
}

fn disable_indicator() -> OutputReport<FEATURE_REPORT_LEN> {
    OutputReport::from_array([0x00, 0xBE, 0, 0, 0, 0, 0, 0, 0xCC])
}

fn mode_report(
    mode: u8,
    brightness: u8,
    speed: u8,
    mystery_flag: u8,
    zone: u8,
) -> OutputReport<FEATURE_REPORT_LEN> {
    OutputReport::from_array([
        0x00,
        0xC9,
        mode,
        brightness,
        speed,
        mystery_flag,
        zone,
        0,
        0,
    ])
}

fn one_color(flag: u8, color: Rgb8) -> OutputReport<FEATURE_REPORT_LEN> {
    OutputReport::from_array([0x00, flag, color.r, color.g, color.b, 0, 0, 0, 0])
}

fn color_pair(flag: u8, mode: u8, first: Rgb8, second: Rgb8) -> OutputReport<FEATURE_REPORT_LEN> {
    OutputReport::from_array([
        0x00, flag, mode, first.r, first.g, first.b, second.r, second.g, second.b,
    ])
}

fn push_four_pairs(
    reports: &mut Vec<OutputReport<FEATURE_REPORT_LEN>>,
    mode: u8,
    colors: &[Rgb8; 8],
) {
    for pair in 0..4 {
        reports.push(color_pair(
            0xB0 + u8::try_from(pair).expect("pair index is below four"),
            mode,
            colors[pair * 2],
            colors[pair * 2 + 1],
        ));
    }
}

fn push_repeated_color_pairs(
    reports: &mut Vec<OutputReport<FEATURE_REPORT_LEN>>,
    mode: u8,
    color: Rgb8,
) {
    push_four_pairs(reports, mode, &[color; 8]);
}

fn commit() -> OutputReport<FEATURE_REPORT_LEN> {
    OutputReport::from_array([0x00, 0xB6, 0, 0, 0, 0, 0, 0, 0])
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

fn mode_description(
    name: &str,
    mode: Atc800Mode,
    color_mode: ModeColorMode,
    speed: bool,
    brightness: bool,
) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value: mode as u32,
        color_mode,
        speed: speed.then_some(SpeedRange {
            min: u32::from(SPEED_MIN),
            max: u32::from(SPEED_MAX),
            current: u32::from(SPEED_NORMAL),
        }),
        brightness: brightness.then_some(BrightnessRange {
            min: BRIGHTNESS_MIN,
            max: BRIGHTNESS_MAX,
            current: BRIGHTNESS_MAX,
        }),
    }
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "Gigabyte AORUS ATC800".into(),
        vendor: "Gigabyte".into(),
        description: "Aorus ATC800 CPU Cooler Device".into(),
        device_type: DeviceType::Cooler,
        modes: vec![
            mode_description(
                "Custom",
                Atc800Mode::Custom,
                ModeColorMode::PerLed,
                false,
                true,
            ),
            mode_description("Off", Atc800Mode::Off, ModeColorMode::None, false, false),
            mode_description(
                "Flashing",
                Atc800Mode::Flashing,
                ModeColorMode::PerLed,
                true,
                true,
            ),
            mode_description(
                "Double Flashing",
                Atc800Mode::DoubleFlashing,
                ModeColorMode::PerLed,
                true,
                true,
            ),
            mode_description(
                "Breathing",
                Atc800Mode::Breathing,
                ModeColorMode::PerLed,
                true,
                false,
            ),
            mode_description(
                "Gradient",
                Atc800Mode::Gradient,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_description(
                "Color Shift",
                Atc800Mode::ColorShift,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_description(
                "Rainbow Wave",
                Atc800Mode::RainbowWave,
                ModeColorMode::None,
                true,
                true,
            ),
            mode_description(
                "Radiate",
                Atc800Mode::Radiate,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_description(
                "Rainbow Loop",
                Atc800Mode::RainbowLoop,
                ModeColorMode::None,
                true,
                true,
            ),
            mode_description(
                "Tricolor",
                Atc800Mode::Tricolor,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_description(
                "Spectrum Cycle",
                Atc800Mode::SpectrumCycle,
                ModeColorMode::None,
                true,
                true,
            ),
        ],
        zone_names: vec!["Fan".into(), "Top".into()],
        led_names: vec!["Fan".into(), "Top".into()],
        capabilities: ControllerCapabilities::PER_LED_COLOR
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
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
            Arc::from(&b"atc800-test"[..]),
            0x1044,
            0x7A42,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn matcher_is_exact() {
        assert!(matches(&endpoint(0, 0xFF01, 1)));
        assert!(!matches(&endpoint(1, 0xFF01, 1)));
        assert!(!matches(&endpoint(0, 0xFF00, 1)));
        assert!(!matches(&endpoint(0, 0xFF01, 2)));
    }

    #[test]
    fn top_custom_preserves_indicator_mode_color_and_commit() {
        let transaction = ModeTransaction::new(
            Zone::Top,
            Atc800Mode::Custom,
            5,
            255,
            &[Rgb8::new(0x11, 0x22, 0x33)],
        )
        .unwrap();
        let actual: Vec<_> = transaction
            .reports()
            .iter()
            .map(OutputReport::as_bytes)
            .collect();
        assert_eq!(
            actual,
            vec![
                &[0, 0xBE, 0, 0, 0, 0, 0, 0, 0xCC],
                &[0, 0xC9, 1, 0x3C, 2, 0, 0, 0, 0],
                &[0, 0xBC, 0x11, 0x22, 0x33, 0, 0, 0, 0],
                &[0, 0xB6, 0, 0, 0, 0, 0, 0, 0],
            ]
        );
    }

    #[test]
    fn fan_off_writes_all_four_black_pairs() {
        let transaction = ModeTransaction::new(Zone::Fans, Atc800Mode::Off, 255, 255, &[]).unwrap();
        assert_eq!(transaction.reports().len(), 6);
        assert_eq!(
            transaction.reports()[0].as_bytes(),
            &[0, 0xC9, 1, 0x3C, 2, 2, 1, 0, 0]
        );
        for (index, report) in transaction.reports()[1..5].iter().enumerate() {
            assert_eq!(report.as_bytes()[1], 0xB0 + u8::try_from(index).unwrap());
            assert_eq!(&report.as_bytes()[2..], &[1, 0, 0, 0, 0, 0, 0]);
        }
    }

    #[test]
    fn gradient_preserves_two_mode_reports_and_zone_flags() {
        let top =
            ModeTransaction::new(Zone::Top, Atc800Mode::Gradient, 2, 4, &[Rgb8::new(1, 2, 3)])
                .unwrap();
        assert_eq!(
            top.reports()[1].as_bytes(),
            &[0, 0xC9, 6, 30, 4, 0, 0, 0, 0]
        );
        assert_eq!(top.reports()[2].as_bytes(), &[0, 0xCD, 1, 2, 3, 0, 0, 0, 0]);
        assert_eq!(
            top.reports()[3].as_bytes(),
            &[0, 0xC9, 6, 30, 4, 0x0A, 0, 0, 0]
        );

        let fans = ModeTransaction::new(
            Zone::Fans,
            Atc800Mode::Gradient,
            2,
            4,
            &[Rgb8::new(1, 2, 3)],
        )
        .unwrap();
        assert_eq!(
            fans.reports()[0].as_bytes(),
            &[0, 0xC9, 6, 30, 4, 8, 1, 0, 0]
        );
        assert_eq!(
            fans.reports()[2].as_bytes(),
            &[0, 0xC9, 6, 30, 4, 0x0A, 1, 0, 0]
        );
    }

    #[test]
    fn whole_device_modes_ignore_requested_zone_like_native() {
        let colors = [
            Rgb8::new(1, 2, 3),
            Rgb8::new(4, 5, 6),
            Rgb8::new(7, 8, 9),
            Rgb8::new(10, 11, 12),
            Rgb8::new(13, 14, 15),
            Rgb8::new(16, 17, 18),
            Rgb8::new(19, 20, 21),
            Rgb8::new(22, 23, 24),
        ];
        let top = ModeTransaction::new(Zone::Top, Atc800Mode::Radiate, 5, 2, &colors).unwrap();
        let fans = ModeTransaction::new(Zone::Fans, Atc800Mode::Radiate, 5, 2, &colors).unwrap();
        assert_eq!(top, fans);
        assert_eq!(top.reports().len(), 7);
        assert_eq!(
            top.reports()[1].as_bytes(),
            &[0, 0xC9, 9, 60, 2, 2, 2, 0, 0]
        );
    }

    #[test]
    fn color_shift_uses_count_and_deterministically_zero_pads_unused_native_slots() {
        let transaction = ModeTransaction::new(
            Zone::Fans,
            Atc800Mode::ColorShift,
            0,
            5,
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        )
        .unwrap();
        assert_eq!(
            transaction.reports()[1].as_bytes(),
            &[0, 0xC9, 7, 10, 5, 2, 2, 0, 0]
        );
        assert_eq!(
            transaction.reports()[2].as_bytes(),
            &[0, 0xB0, 7, 1, 2, 3, 4, 5, 6]
        );
        assert_eq!(
            transaction.reports()[3].as_bytes(),
            &[0, 0xB1, 7, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn tricolor_zero_fills_remaining_protocol_slots() {
        let transaction = ModeTransaction::new(
            Zone::Top,
            Atc800Mode::Tricolor,
            5,
            2,
            &[Rgb8::new(1, 0, 0), Rgb8::new(0, 2, 0), Rgb8::new(0, 0, 3)],
        )
        .unwrap();
        assert_eq!(transaction.reports().len(), 7);
        assert_eq!(
            transaction.reports()[2].as_bytes(),
            &[0, 0xB0, 0x0B, 1, 0, 0, 0, 2, 0]
        );
        assert_eq!(
            transaction.reports()[3].as_bytes(),
            &[0, 0xB1, 0x0B, 0, 0, 3, 0, 0, 0]
        );
        assert_eq!(
            transaction.reports()[4].as_bytes(),
            &[0, 0xB2, 0x0B, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn validation_and_model_metadata_match_native_surface() {
        assert!(ModeTransaction::new(Zone::Top, Atc800Mode::Custom, 6, 0, &[Rgb8::BLACK]).is_err());
        assert!(ModeTransaction::new(Zone::Top, Atc800Mode::RainbowWave, 5, 6, &[]).is_err());
        assert!(
            ModeTransaction::new(Zone::Top, Atc800Mode::ColorShift, 5, 2, &[Rgb8::BLACK]).is_err()
        );
        assert!(
            ModeTransaction::new(Zone::Top, Atc800Mode::Radiate, 5, 2, &[Rgb8::BLACK; 7]).is_err()
        );

        let device = description();
        assert_eq!(device.device_type, DeviceType::Cooler);
        assert_eq!(device.modes.len(), 12);
        assert_eq!(device.zone_names, ["Fan", "Top"]);
        assert_eq!(device.led_names, ["Fan", "Top"]);
        assert_eq!(device.modes[0].name, "Custom");
        assert_eq!(device.modes[11].name, "Spectrum Cycle");
        assert_eq!(device.modes[2].speed.unwrap().current, 2);
        assert_eq!(device.modes[0].brightness.unwrap().max, 5);
    }

    #[test]
    fn apply_stops_after_exact_native_order() {
        let transaction =
            ModeTransaction::new(Zone::Top, Atc800Mode::SpectrumCycle, 5, 2, &[]).unwrap();
        let mut recorder = Recorder::default();
        transaction.apply(&mut recorder).unwrap();
        assert_eq!(recorder.0.len(), 3);
        assert_eq!(recorder.0[0], [0, 0xBE, 0, 0, 0, 0, 0, 0, 0xCC]);
        assert_eq!(recorder.0[1], [0, 0xC9, 3, 60, 2, 0, 0, 0, 0]);
        assert_eq!(recorder.0[2], [0, 0xB6, 0, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn rainbow_loop_preserves_raw_logical_zone_quirk() {
        let fans = ModeTransaction::new(Zone::Fans, Atc800Mode::RainbowLoop, 5, 2, &[]).unwrap();
        let top = ModeTransaction::new(Zone::Top, Atc800Mode::RainbowLoop, 5, 2, &[]).unwrap();
        assert_eq!(
            fans.reports()[0].as_bytes(),
            &[0, 0xC9, 0x0A, 60, 2, 8, 0, 0, 0]
        );
        assert_eq!(
            top.reports()[1].as_bytes(),
            &[0, 0xC9, 0x0A, 60, 2, 0, 1, 0, 0]
        );
    }

    #[derive(Debug, Clone, Copy, Eq, PartialEq)]
    struct Fail;

    impl fmt::Display for Fail {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("injected transport failure")
        }
    }

    impl std::error::Error for Fail {}

    #[derive(Debug, Default)]
    struct FailingWriter {
        calls: usize,
    }

    impl FeatureWriter<FEATURE_REPORT_LEN> for FailingWriter {
        type Error = Fail;

        fn send_feature_report(
            &mut self,
            _report: &OutputReport<FEATURE_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.calls += 1;
            if self.calls == 2 { Err(Fail) } else { Ok(()) }
        }
    }

    #[test]
    fn transport_failure_stops_transaction_immediately() {
        let transaction =
            ModeTransaction::new(Zone::Top, Atc800Mode::Custom, 5, 2, &[Rgb8::new(1, 2, 3)])
                .unwrap();
        let mut writer = FailingWriter::default();
        assert_eq!(transaction.apply(&mut writer), Err(Fail));
        assert_eq!(writer.calls, 2);
    }
}
