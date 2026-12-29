#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactHidMatch, ExactWriteError, FeatureWriter, HidEndpointInfo, OutputReport, OutputWriter,
    send_feature, write_exact,
};

/// Report ID zero plus the eight command bytes.
pub const FEATURE_REPORT_LEN: usize = 9;
/// Report ID zero, the color table and its terminator.
pub const PALETTE_REPORT_LEN: usize = 33;
pub const REPORT_DELAY: Duration = Duration::from_millis(5);
pub const SPEED_MIN: u8 = 1;
pub const SPEED_MAX: u8 = 3;
pub const DEFAULT_SPEED: u8 = 2;

const COMMAND_HANDSHAKE: u8 = 0x03;
const COMMAND_LED_CONTROL: u8 = 0x05;
const COMMAND_PALETTE_PREP: u8 = 0x10;
const COMMAND_MODE_TRIGGER: u8 = 0x85;
const REGISTER_BRIGHTNESS: u8 = 0x00;
const REGISTER_PARAMETERS: u8 = 0x08;
const CUSTOM_PALETTE_SLOT: u8 = 0x07;
const PALETTE_TERMINATOR: u8 = 0xD0;
const MODE_OFF: u8 = 0x00;
const MODE_STATIC: u8 = 0x02;

pub const DETECTOR_NAME: &str = "MSI Clutch GM11 controller";
pub const MATCH: ExactHidMatch = ExactHidMatch {
    vendor_id: 0x0DB0,
    product_id: 0x0D11,
    interface_number: 2,
    usage_page: 0xFF00,
    usage: 0xFF00,
};

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

/// Effects that use one of the seven firmware colors or a random color.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ColorEffect {
    Breathing = 0x03,
    Reactive = 0x07,
}

/// Rainbow effects that accept a direction instead of a color.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum MotionEffect {
    Wave = 0x01,
    Radar = 0x04,
    Horizon = 0x05,
    Ripple = 0x06,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Direction {
    Up = 0x00,
    Down = 0x01,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectColor {
    Random,
    /// Reduced to a firmware color by [`firmware_color_slot`].
    Nearest(Rgb8),
}

/// One complete mouse mode. The mouse saves every mode change by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lighting {
    Off,
    Static {
        color: Rgb8,
        brightness: u8,
    },
    Color {
        effect: ColorEffect,
        color: EffectColor,
        speed: u8,
        brightness: u8,
    },
    Motion {
        effect: MotionEffect,
        direction: Direction,
        speed: u8,
        brightness: u8,
    },
}

/// Selects the firmware color made of the channels that share the largest value.
///
/// Slots are 1 red, 2 yellow, 3 green, 4 cyan, 5 blue, 6 magenta and 7 white.
/// Black has no slot. Like the pinned upstream driver, it falls back to red.
#[must_use]
pub fn firmware_color_slot(color: Rgb8) -> u8 {
    let largest = color.r.max(color.g).max(color.b);
    if largest == 0 {
        return 1;
    }
    match (color.r == largest, color.g == largest, color.b == largest) {
        (true, true, false) => 2,
        (false, true, false) => 3,
        (false, true, true) => 4,
        (false, false, true) => 5,
        (true, false, true) => 6,
        (true, true, true) => 7,
        _ => 1,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Report {
    Feature(OutputReport<FEATURE_REPORT_LEN>),
    Palette(OutputReport<PALETTE_REPORT_LEN>),
}

fn command(payload: [u8; 4]) -> Report {
    command_with_tail(payload, 0)
}

fn command_with_tail(payload: [u8; 4], fifth: u8) -> Report {
    let mut bytes = [0; FEATURE_REPORT_LEN];
    bytes[1..5].copy_from_slice(&payload);
    bytes[5] = fifth;
    let sum = bytes[1..8]
        .iter()
        .fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
    bytes[8] = 0xFF - sum;
    Report::Feature(OutputReport::from_array(bytes))
}

fn palette(color: Rgb8) -> Report {
    let mut bytes = [0; PALETTE_REPORT_LEN];
    let slots = [
        [0xFF, 0x00, 0x00],
        [0xFF, 0xFF, 0x00],
        [0x00, 0xFF, 0x00],
        [0x00, 0xFF, 0xFF],
        [0x00, 0x00, 0xFF],
        [0xFF, 0x00, 0xFF],
        [0xFF, 0xFF, 0xFF],
        [color.r, color.g, color.b],
    ];
    for (target, slot) in bytes[1..].as_chunks_mut::<3>().0.iter_mut().zip(slots) {
        target.copy_from_slice(&slot);
    }
    bytes[PALETTE_REPORT_LEN - 1] = PALETTE_TERMINATOR;
    Report::Palette(OutputReport::from_array(bytes))
}

#[derive(Debug, Eq, PartialEq)]
pub enum ApplyError<E> {
    Feature(E),
    Palette(ExactWriteError<E>),
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Feature(error) => write!(f, "MSI Clutch GM11 command failed: {error}"),
            Self::Palette(error) => write!(f, "MSI Clutch GM11 palette failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {}

/// The ordered reports for one mode change. Building it performs no I/O.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModeTransaction(Vec<Report>);

impl ModeTransaction {
    /// Speeds outside 1 to 3 are clamped as in the pinned upstream driver.
    #[must_use]
    pub fn new(lighting: Lighting) -> Self {
        let mut reports = vec![command_with_tail(
            [COMMAND_HANDSHAKE, 0x03, 0x0F, 0xF2],
            0x40,
        )];
        let speed_bits = |speed: u8| speed.clamp(SPEED_MIN, SPEED_MAX) << 4;
        let (mode, brightness, parameter) = match lighting {
            Lighting::Off => {
                reports.push(command([COMMAND_LED_CONTROL, MODE_OFF, 0, 0]));
                return Self(reports);
            }
            Lighting::Static { brightness, .. } => (MODE_STATIC, brightness, CUSTOM_PALETTE_SLOT),
            Lighting::Color {
                effect,
                color,
                speed,
                brightness,
            } => {
                let slot = match color {
                    EffectColor::Random => 0,
                    EffectColor::Nearest(color) => firmware_color_slot(color),
                };
                (effect as u8, brightness, speed_bits(speed) | slot)
            }
            Lighting::Motion {
                effect,
                direction,
                speed,
                brightness,
            } => (
                effect as u8,
                brightness,
                speed_bits(speed) | direction as u8,
            ),
        };
        reports.push(command([COMMAND_MODE_TRIGGER, mode, 0, 0]));
        reports.push(command([
            COMMAND_LED_CONTROL,
            mode,
            REGISTER_BRIGHTNESS,
            brightness,
        ]));
        if let Lighting::Static { color, .. } = lighting {
            reports.push(command([COMMAND_PALETTE_PREP, 0, 0x18, 0]));
            reports.push(palette(color));
        }
        reports.push(command([
            COMMAND_LED_CONTROL,
            mode,
            REGISTER_PARAMETERS,
            parameter,
        ]));
        Self(reports)
    }

    #[must_use]
    pub fn reports(&self) -> &[Report] {
        &self.0
    }

    /// Sends every report in order with the upstream 5 ms delay after each one.
    ///
    /// # Errors
    /// Stops at the first transport failure or short palette write.
    pub fn apply<IO, E>(&self, io: &mut IO) -> Result<(), ApplyError<E>>
    where
        IO: FeatureWriter<FEATURE_REPORT_LEN, Error = E>
            + OutputWriter<PALETTE_REPORT_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        for report in &self.0 {
            match report {
                Report::Feature(report) => {
                    send_feature(io, report).map_err(ApplyError::Feature)?;
                }
                Report::Palette(report) => write_exact(io, report).map_err(ApplyError::Palette)?,
            }
            thread::sleep(REPORT_DELAY);
        }
        Ok(())
    }
}

#[must_use]
pub fn description() -> ControllerDescription {
    let mode = |name: &str, value: u8, color_mode, animated: bool| ModeDescription {
        name: name.into(),
        value: u32::from(value),
        color_mode,
        speed: animated.then_some(SpeedRange {
            min: u32::from(SPEED_MIN),
            max: u32::from(SPEED_MAX),
            current: u32::from(DEFAULT_SPEED),
        }),
        brightness: (value != MODE_OFF).then_some(BrightnessRange {
            min: 0,
            max: u8::MAX,
            current: u8::MAX,
        }),
    };
    let specific = ModeColorMode::ModeSpecific;
    let none = ModeColorMode::None;
    ControllerDescription {
        name: "MSI Clutch GM11".into(),
        vendor: "MSI".into(),
        description: "MSI Clutch GM11 Gaming Mouse".into(),
        device_type: DeviceType::Mouse,
        modes: vec![
            mode("Static", MODE_STATIC, specific, false),
            mode("Breathing", ColorEffect::Breathing as u8, specific, true),
            mode("Wave", MotionEffect::Wave as u8, none, true),
            mode("Radar", MotionEffect::Radar as u8, none, true),
            mode("Horizon", MotionEffect::Horizon as u8, none, true),
            mode("Ripple", MotionEffect::Ripple as u8, none, true),
            mode("Reactive", ColorEffect::Reactive as u8, specific, true),
            mode("Off", MODE_OFF, none, false),
        ],
        zone_names: vec!["Mouse".into()],
        led_names: vec!["Logo & Underglow".into()],
        capabilities: ControllerCapabilities::EFFECTS.union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::Arc;

    #[derive(Default)]
    struct FakeMouse {
        sent: Vec<Vec<u8>>,
        fail_at: Option<usize>,
        short_palette: bool,
    }

    impl FakeMouse {
        fn record(&mut self, bytes: &[u8]) -> Result<(), io::Error> {
            if self.fail_at == Some(self.sent.len()) {
                return Err(io::Error::other("unplugged"));
            }
            self.sent.push(bytes.to_vec());
            Ok(())
        }
    }

    impl FeatureWriter<FEATURE_REPORT_LEN> for FakeMouse {
        type Error = io::Error;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<FEATURE_REPORT_LEN>,
        ) -> Result<(), io::Error> {
            self.record(report.as_bytes())
        }
    }

    impl OutputWriter<PALETTE_REPORT_LEN> for FakeMouse {
        type Error = io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<PALETTE_REPORT_LEN>,
        ) -> Result<usize, io::Error> {
            self.record(report.as_bytes())?;
            Ok(PALETTE_REPORT_LEN - usize::from(self.short_palette))
        }
    }

    fn sent(lighting: Lighting) -> Vec<Vec<u8>> {
        let mut mouse = FakeMouse::default();
        ModeTransaction::new(lighting).apply(&mut mouse).unwrap();
        mouse.sent
    }

    const HANDSHAKE: [u8; 9] = [0, 0x03, 0x03, 0x0F, 0xF2, 0x40, 0, 0, 0xB8];

    #[test]
    fn matcher_requires_every_detector_field() {
        let endpoint = |vid, pid, interface, page, usage| {
            HidEndpointInfo::new(
                Arc::from(&b"gm11"[..]),
                vid,
                pid,
                interface,
                page,
                usage,
                None,
                None,
                None,
            )
        };
        assert!(matches(&endpoint(0x0DB0, 0x0D11, 2, 0xFF00, 0xFF00)));
        assert!(!matches(&endpoint(0x0DB1, 0x0D11, 2, 0xFF00, 0xFF00)));
        assert!(!matches(&endpoint(0x0DB0, 0x0D12, 2, 0xFF00, 0xFF00)));
        assert!(!matches(&endpoint(0x0DB0, 0x0D11, 1, 0xFF00, 0xFF00)));
        assert!(!matches(&endpoint(0x0DB0, 0x0D11, 2, 0xFF01, 0xFF00)));
        assert!(!matches(&endpoint(0x0DB0, 0x0D11, 2, 0xFF00, 0x0001)));
    }

    #[test]
    fn off_sends_only_the_handshake_and_off_command() {
        assert_eq!(
            sent(Lighting::Off),
            [HANDSHAKE, [0, 0x05, 0, 0, 0, 0, 0, 0, 0xFA]]
        );
    }

    #[test]
    fn static_uploads_the_custom_palette_before_selecting_it() {
        let reports = sent(Lighting::Static {
            color: Rgb8::new(0x12, 0x34, 0x56),
            brightness: 0x80,
        });
        assert_eq!(reports.len(), 6);
        assert_eq!(reports[0], HANDSHAKE);
        assert_eq!(reports[1], [0, 0x85, 0x02, 0, 0, 0, 0, 0, 0x78]);
        assert_eq!(reports[2], [0, 0x05, 0x02, 0x00, 0x80, 0, 0, 0, 0x78]);
        assert_eq!(reports[3], [0, 0x10, 0x00, 0x18, 0, 0, 0, 0, 0xD7]);
        assert_eq!(
            reports[4],
            [
                0, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0xFF,
                0xFF, 0xFF, 0xFF, 0x12, 0x34, 0x56, 0, 0, 0, 0, 0, 0, 0, 0xD0
            ]
        );
        assert_eq!(reports[5], [0, 0x05, 0x02, 0x08, 0x07, 0, 0, 0, 0xE9]);
    }

    #[test]
    fn color_effects_pack_speed_with_a_firmware_color() {
        let parameter = |effect, color, speed| {
            let reports = sent(Lighting::Color {
                effect,
                color,
                speed,
                brightness: 0xFF,
            });
            assert_eq!(reports.len(), 4);
            assert_eq!(reports[3][1..4], [0x05, effect as u8, 0x08]);
            reports[3][4]
        };
        let red = EffectColor::Nearest(Rgb8::new(255, 0, 0));
        assert_eq!(parameter(ColorEffect::Breathing, red, 2), 0x21);
        assert_eq!(
            parameter(ColorEffect::Reactive, EffectColor::Random, 3),
            0x30
        );
        assert_eq!(parameter(ColorEffect::Reactive, red, 0), 0x11);
        assert_eq!(parameter(ColorEffect::Reactive, red, 200), 0x31);
    }

    #[test]
    fn motion_effects_pack_speed_with_direction() {
        for effect in [
            MotionEffect::Wave,
            MotionEffect::Radar,
            MotionEffect::Horizon,
            MotionEffect::Ripple,
        ] {
            for (direction, expected) in [(Direction::Up, 0x20), (Direction::Down, 0x21)] {
                let reports = sent(Lighting::Motion {
                    effect,
                    direction,
                    speed: 2,
                    brightness: 7,
                });
                assert_eq!(reports.len(), 4);
                assert_eq!(reports[1][1..3], [0x85, effect as u8]);
                assert_eq!(reports[2][1..5], [0x05, effect as u8, 0x00, 7]);
                assert_eq!(reports[3][1..5], [0x05, effect as u8, 0x08, expected]);
            }
        }
    }

    #[test]
    fn firmware_colors_follow_the_largest_channels() {
        for (color, slot) in [
            ([0, 0, 0], 1),
            ([9, 1, 2], 1),
            ([9, 9, 2], 2),
            ([1, 9, 2], 3),
            ([1, 9, 9], 4),
            ([1, 2, 9], 5),
            ([9, 2, 9], 6),
            ([9, 9, 9], 7),
        ] {
            assert_eq!(
                firmware_color_slot(Rgb8::new(color[0], color[1], color[2])),
                slot
            );
        }
    }

    #[test]
    fn transport_failures_stop_the_transaction() {
        let transaction = ModeTransaction::new(Lighting::Static {
            color: Rgb8::BLACK,
            brightness: 1,
        });
        let mut mouse = FakeMouse {
            fail_at: Some(2),
            ..FakeMouse::default()
        };
        assert!(matches!(
            transaction.apply(&mut mouse),
            Err(ApplyError::Feature(_))
        ));
        assert_eq!(mouse.sent.len(), 2);

        let mut mouse = FakeMouse {
            short_palette: true,
            ..FakeMouse::default()
        };
        assert!(matches!(
            transaction.apply(&mut mouse),
            Err(ApplyError::Palette(ExactWriteError::ShortWrite { .. }))
        ));
        assert_eq!(mouse.sent.len(), 5);
    }

    #[test]
    fn description_matches_upstream_modes() {
        let device = description();
        assert_eq!(device.device_type, DeviceType::Mouse);
        assert_eq!(device.led_names, ["Logo & Underglow"]);
        let modes: Vec<_> = device
            .modes
            .iter()
            .map(|mode| (mode.name.as_str(), mode.value))
            .collect();
        assert_eq!(
            modes,
            [
                ("Static", 2),
                ("Breathing", 3),
                ("Wave", 1),
                ("Radar", 4),
                ("Horizon", 5),
                ("Ripple", 6),
                ("Reactive", 7),
                ("Off", 0)
            ]
        );
        assert!(device.modes[0].speed.is_none());
        assert!(device.modes[7].brightness.is_none());
    }
}
