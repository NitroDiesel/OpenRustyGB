#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, FeatureReader, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport,
    OutputWriter, write_exact,
};

pub const VID: u16 = 0x0414;
pub const FEATURE_REPORT_LEN: usize = 9;
pub const COLOR_REPORT_LEN: usize = 65;
pub const REPORT_ID: u8 = 0x08;
pub const KEY_LED_COUNT: usize = 101;
pub const CUSTOM_BUFFER_LEN: usize = 512;
pub const BRIGHTNESS_MIN: u8 = 0;
pub const BRIGHTNESS_MAX: u8 = 0x32;
pub const SPEED_MIN: u8 = 1;
pub const SPEED_MAX: u8 = 9;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndpointKind {
    Keyboard,
    Backlight,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Model {
    pub product_id: u16,
    pub kind: EndpointKind,
    pub name: &'static str,
}

pub const MODELS: [Model; 6] = [
    Model {
        product_id: 0x7A3F,
        kind: EndpointKind::Keyboard,
        name: "Gigabyte Aorus 17X Keyboard",
    },
    Model {
        product_id: 0x7A42,
        kind: EndpointKind::Backlight,
        name: "Gigabyte Aorus 17X Backlight",
    },
    Model {
        product_id: 0x7A43,
        kind: EndpointKind::Keyboard,
        name: "Gigabyte Aorus 15BKF Keyboard",
    },
    Model {
        product_id: 0x7A44,
        kind: EndpointKind::Backlight,
        name: "Gigabyte Aorus 15BKF Backlight",
    },
    Model {
        product_id: 0x8005,
        kind: EndpointKind::Keyboard,
        name: "Gigabyte Aorus 16X Keyboard",
    },
    Model {
        product_id: 0x8012,
        kind: EndpointKind::Backlight,
        name: "Gigabyte Aorus 16X Backlight",
    },
];

#[must_use]
pub const fn matcher(model: Model) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VID,
        product_id: model.product_id,
        interface_number: Some(3),
        usage_page: Some(0xFF01),
        usage: Some(0x0001),
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    MODELS
        .iter()
        .copied()
        .find(|model| matcher(*model).matches(endpoint))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Mode {
    Direct = 0x00,
    Static = 0x01,
    Breathing = 0x02,
    RainbowWave = 0x03,
    Reactive = 0x04,
    Marquee = 0x05,
    Ripple = 0x06,
    SpectrumCycle = 0x08,
    RainbowMarquee = 0x09,
    Droplet = 0x0A,
    CircleMarquee = 0x0B,
    Hedge = 0x0C,
    Spiral = 0x0D,
    Custom = 0x33,
    Curtain = 0x40,
    Comet = 0x41,
    Chase = 0x43,
}

impl Mode {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Direct => "Direct",
            Self::Static => "Static",
            Self::Breathing => "Breathing",
            Self::RainbowWave => "Rainbow Wave",
            Self::Reactive => "Reactive",
            Self::Marquee => "Marquee",
            Self::Ripple => "Ripple",
            Self::SpectrumCycle => "Spectrum Cycle",
            Self::RainbowMarquee => "Rainbow Marquee",
            Self::Droplet => "Droplet",
            Self::CircleMarquee => "Circle Marquee",
            Self::Hedge => "Hedge",
            Self::Spiral => "Spiral",
            Self::Custom => "Custom",
            Self::Curtain => "Curtain",
            Self::Comet => "Comet",
            Self::Chase => "Chase",
        }
    }

    #[must_use]
    pub const fn has_speed(self) -> bool {
        matches!(
            self,
            Self::Breathing
                | Self::RainbowWave
                | Self::Marquee
                | Self::Ripple
                | Self::SpectrumCycle
                | Self::RainbowMarquee
                | Self::Droplet
                | Self::CircleMarquee
                | Self::Hedge
                | Self::Spiral
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Direction {
    Left = 1,
    Right = 2,
    Up = 3,
    Down = 4,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HardwareSettings {
    pub mode: Mode,
    pub speed: u8,
    pub brightness: u8,
    pub direction: Direction,
    pub color: Rgb8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Brightness(u8),
    Speed(u8),
    UnsupportedMode { kind: EndpointKind, mode: Mode },
    ColorCount(usize),
}
impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(v) => write!(f, "Aorus laptop brightness must be 0..=50, got {v}"),
            Self::Speed(v) => write!(f, "Aorus laptop speed must be 1..=9, got {v}"),
            Self::UnsupportedMode { kind, mode } => {
                write!(f, "Aorus {kind:?} does not expose {mode:?}")
            }
            Self::ColorCount(v) => write!(
                f,
                "Aorus keyboard Custom requires {KEY_LED_COUNT} colors, got {v}"
            ),
        }
    }
}
impl std::error::Error for InvalidSettings {}

#[must_use]
pub const fn supported_mode(kind: EndpointKind, mode: Mode) -> bool {
    match kind {
        EndpointKind::Keyboard => matches!(
            mode,
            Mode::Direct
                | Mode::Static
                | Mode::Breathing
                | Mode::RainbowWave
                | Mode::SpectrumCycle
                | Mode::Droplet
                | Mode::Spiral
                | Mode::Reactive
                | Mode::Marquee
                | Mode::CircleMarquee
                | Mode::RainbowMarquee
                | Mode::Ripple
                | Mode::Hedge
                | Mode::Custom
        ),
        EndpointKind::Backlight => matches!(
            mode,
            Mode::Static
                | Mode::Breathing
                | Mode::RainbowWave
                | Mode::SpectrumCycle
                | Mode::Droplet
                | Mode::Spiral
                | Mode::Curtain
                | Mode::Comet
                | Mode::Chase
        ),
    }
}

fn checksum(bytes: &[u8; FEATURE_REPORT_LEN]) -> u8 {
    bytes[1..8]
        .iter()
        .fold(0xFFu8, |sum, byte| sum.wrapping_sub(*byte))
}

/// Builds the native whole-keyboard Direct feature report.
///
/// # Errors
/// Returns an error when brightness is outside the native range.
pub fn direct_report(
    brightness: u8,
    color: Rgb8,
) -> Result<OutputReport<FEATURE_REPORT_LEN>, InvalidSettings> {
    if brightness > BRIGHTNESS_MAX {
        return Err(InvalidSettings::Brightness(brightness));
    }
    let mut bytes = [0u8; FEATURE_REPORT_LEN];
    bytes[1] = REPORT_ID;
    bytes[2] = 0x01;
    bytes[3..6].copy_from_slice(&[color.r, color.g, color.b]);
    bytes[6] = brightness;
    bytes[8] = checksum(&bytes);
    Ok(OutputReport::from_array(bytes))
}

const INDEXED_COLOR_MAP: [[[u8; 2]; 2]; 2] =
    [[[0x01, 0x04], [0x02, 0x04]], [[0x01, 0x06], [0x05, 0x07]]];

#[must_use]
pub fn indexed_color(color: Rgb8) -> u8 {
    let largest = color.r.max(color.g).max(color.b).max(1);
    let r = usize::from(color.r / largest);
    let g = usize::from(color.g / largest);
    let b = usize::from(color.b / largest);
    INDEXED_COLOR_MAP[r][g][b]
}

/// Builds a native hardware-effect feature report.
///
/// # Errors
/// Returns an error for unsupported mode/range combinations.
pub fn hardware_report(
    kind: EndpointKind,
    settings: HardwareSettings,
) -> Result<OutputReport<FEATURE_REPORT_LEN>, InvalidSettings> {
    if !supported_mode(kind, settings.mode) || matches!(settings.mode, Mode::Direct | Mode::Custom)
    {
        return Err(InvalidSettings::UnsupportedMode {
            kind,
            mode: settings.mode,
        });
    }
    if settings.brightness > BRIGHTNESS_MAX {
        return Err(InvalidSettings::Brightness(settings.brightness));
    }
    if settings.mode.has_speed() && !(SPEED_MIN..=SPEED_MAX).contains(&settings.speed) {
        return Err(InvalidSettings::Speed(settings.speed));
    }
    let mut bytes = [0u8; FEATURE_REPORT_LEN];
    bytes[1] = REPORT_ID;
    bytes[3] = settings.mode as u8;
    bytes[4] = settings.speed;
    bytes[5] = if settings.color == Rgb8::BLACK {
        0
    } else {
        settings.brightness
    };
    bytes[6] = indexed_color(settings.color);
    bytes[7] = settings.direction as u8;
    bytes[8] = checksum(&bytes);
    Ok(OutputReport::from_array(bytes))
}

pub const KEY_POSITIONS: [usize; KEY_LED_COUNT] = [
    11, 17, 23, 29, 35, 41, 47, 53, 59, 65, 71, 77, 83, 89, 95, 101, 107, 113, 119, 10, 16, 22, 28,
    34, 40, 46, 52, 58, 64, 70, 76, 82, 94, 100, 106, 112, 118, 9, 15, 21, 27, 33, 39, 45, 51, 57,
    63, 69, 75, 81, 87, 99, 105, 111, 116, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 74, 92, 98,
    104, 110, 7, 19, 25, 31, 37, 43, 49, 55, 61, 67, 73, 85, 91, 97, 103, 109, 114, 6, 12, 18, 24,
    42, 60, 66, 72, 84, 90, 96, 102, 108,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CustomTransaction {
    pub mode: OutputReport<FEATURE_REPORT_LEN>,
    pub start: OutputReport<FEATURE_REPORT_LEN>,
    pub second: OutputReport<FEATURE_REPORT_LEN>,
    pub color_reports: Vec<OutputReport<COLOR_REPORT_LEN>>,
}

impl CustomTransaction {
    /// Builds the exact native Custom transfer for the 101-key logical layout.
    ///
    /// # Errors
    /// Returns an error for invalid brightness or color cardinality.
    pub fn new(colors: &[Rgb8], brightness: u8) -> Result<Self, InvalidSettings> {
        if colors.len() != KEY_LED_COUNT {
            return Err(InvalidSettings::ColorCount(colors.len()));
        }
        if brightness > BRIGHTNESS_MAX {
            return Err(InvalidSettings::Brightness(brightness));
        }
        let mode = hardware_like_custom_mode(brightness);
        let start =
            OutputReport::from_array([0x00, 0x92, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x6D]);
        let second =
            OutputReport::from_array([0x00, 0x12, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0xE5]);
        let mut data = [0u8; CUSTOM_BUFFER_LEN];
        for (&position, &color) in KEY_POSITIONS.iter().zip(colors) {
            let offset = position * 4;
            data[offset + 1..offset + 4].copy_from_slice(&[color.r, color.g, color.b]);
        }
        let color_reports = data
            .as_chunks::<64>()
            .0
            .iter()
            .map(|chunk| {
                let mut report = [0u8; COLOR_REPORT_LEN];
                report[1..].copy_from_slice(chunk);
                OutputReport::from_array(report)
            })
            .collect();
        Ok(Self {
            mode,
            start,
            second,
            color_reports,
        })
    }

    /// Applies the native feature-write / feature-read / output-write lifecycle.
    ///
    /// # Errors
    /// Returns a HID transport or short output-write failure.
    pub fn apply<W>(
        &self,
        io: &mut W,
    ) -> Result<(), CustomApplyError<<W as FeatureWriter<FEATURE_REPORT_LEN>>::Error>>
    where
        W: FeatureWriter<FEATURE_REPORT_LEN>
            + FeatureReader<
                FEATURE_REPORT_LEN,
                Error = <W as FeatureWriter<FEATURE_REPORT_LEN>>::Error,
            > + OutputWriter<COLOR_REPORT_LEN, Error = <W as FeatureWriter<FEATURE_REPORT_LEN>>::Error>,
    {
        io.send_feature_report(&self.mode)
            .map_err(CustomApplyError::Transport)?;
        io.send_feature_report(&self.start)
            .map_err(CustomApplyError::Transport)?;
        let mut response = [0u8; FEATURE_REPORT_LEN];
        response[1] = REPORT_ID;
        let _ = io
            .get_feature_report(&mut response)
            .map_err(CustomApplyError::Transport)?;
        io.send_feature_report(&self.second)
            .map_err(CustomApplyError::Transport)?;
        for report in &self.color_reports {
            write_exact(io, report).map_err(CustomApplyError::Write)?;
        }
        Ok(())
    }
}

fn hardware_like_custom_mode(brightness: u8) -> OutputReport<FEATURE_REPORT_LEN> {
    let mut bytes = [0u8; FEATURE_REPORT_LEN];
    bytes[1] = REPORT_ID;
    bytes[3] = Mode::Custom as u8;
    bytes[4] = 0x01;
    bytes[5] = brightness;
    bytes[6] = 0x05;
    bytes[7] = 0x01;
    bytes[8] = checksum(&bytes);
    OutputReport::from_array(bytes)
}

#[derive(Debug)]
pub enum CustomApplyError<E> {
    Transport(E),
    Write(ExactWriteError<E>),
}
impl<E: fmt::Display> fmt::Display for CustomApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "Aorus laptop feature transport failed: {e}"),
            Self::Write(e) => write!(f, "Aorus laptop color output failed: {e}"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for CustomApplyError<E> {}

#[must_use]
pub fn modes(kind: EndpointKind) -> Vec<Mode> {
    const ALL: [Mode; 17] = [
        Mode::Direct,
        Mode::Static,
        Mode::Breathing,
        Mode::RainbowWave,
        Mode::Reactive,
        Mode::Marquee,
        Mode::Ripple,
        Mode::SpectrumCycle,
        Mode::RainbowMarquee,
        Mode::Droplet,
        Mode::CircleMarquee,
        Mode::Hedge,
        Mode::Spiral,
        Mode::Custom,
        Mode::Curtain,
        Mode::Comet,
        Mode::Chase,
    ];
    ALL.into_iter()
        .filter(|mode| supported_mode(kind, *mode))
        .collect()
}

fn mode_description(mode: Mode) -> ModeDescription {
    ModeDescription {
        name: mode.name().into(),
        value: u32::from(mode as u8),
        color_mode: match mode {
            Mode::Direct | Mode::Custom => ModeColorMode::PerLed,
            _ => ModeColorMode::ModeSpecific,
        },
        speed: mode.has_speed().then_some(SpeedRange {
            min: u32::from(SPEED_MIN),
            max: u32::from(SPEED_MAX),
            current: u32::from(SPEED_MAX / 2),
        }),
        brightness: Some(BrightnessRange {
            min: BRIGHTNESS_MIN,
            max: BRIGHTNESS_MAX,
            current: BRIGHTNESS_MAX / 2,
        }),
    }
}

#[must_use]
pub fn description(model: Model) -> ControllerDescription {
    let keyboard = model.kind == EndpointKind::Keyboard;
    ControllerDescription {
        name: model.name.into(),
        vendor: "Gigabyte".into(),
        description: "Aorus Laptop".into(),
        device_type: DeviceType::Laptop,
        modes: modes(model.kind)
            .into_iter()
            .map(mode_description)
            .collect(),
        zone_names: if keyboard {
            vec!["Keyboard".into(), "Keyboard layout".into()]
        } else {
            vec!["Backlight".into()]
        },
        led_names: if keyboard {
            std::iter::once("LED".into())
                .chain((0..KEY_LED_COUNT).map(|i| format!("Key {i}")))
                .collect()
        } else {
            vec!["LED".into()]
        },
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn exact_four_detectors_are_preserved() {
        assert_eq!(MODELS.len(), 6);
        for model in MODELS {
            let ep = HidEndpointInfo::new(
                std::sync::Arc::<[u8]>::from(&b"x"[..]),
                VID,
                model.product_id,
                3,
                0xFF01,
                1,
                None,
                None,
                None,
            );
            assert_eq!(match_model(&ep), Some(model));
            let wrong = HidEndpointInfo::new(
                std::sync::Arc::<[u8]>::from(&b"x"[..]),
                VID,
                model.product_id,
                2,
                0xFF01,
                1,
                None,
                None,
                None,
            );
            assert_eq!(match_model(&wrong), None);
        }
    }

    #[test]
    fn direct_and_hardware_packets_are_byte_exact() {
        let direct = direct_report(0x32, Rgb8::new(0, 0, 0xFF)).unwrap();
        assert_eq!(direct.as_bytes(), &[0, 8, 1, 0, 0, 0xFF, 0x32, 0, 0xC5]);
        let mode = hardware_report(
            EndpointKind::Keyboard,
            HardwareSettings {
                mode: Mode::Static,
                speed: 8,
                brightness: 0x32,
                direction: Direction::Left,
                color: Rgb8::new(0xFF, 0, 0),
            },
        )
        .unwrap();
        assert_eq!(&mode.as_bytes()[1..8], &[8, 0, 1, 8, 0x32, 1, 1]);
        assert_eq!(mode.as_bytes()[8], checksum(mode.as_bytes()));
    }

    #[test]
    fn indexed_palette_preserves_integer_dominant_channel_mapping() {
        assert_eq!(indexed_color(Rgb8::new(255, 0, 0)), 1);
        assert_eq!(indexed_color(Rgb8::new(0, 255, 0)), 2);
        assert_eq!(indexed_color(Rgb8::new(0, 0, 255)), 4);
        assert_eq!(indexed_color(Rgb8::new(255, 255, 0)), 5);
        assert_eq!(indexed_color(Rgb8::new(255, 255, 255)), 7);
        assert_eq!(indexed_color(Rgb8::BLACK), 1);
    }

    #[test]
    fn custom_transfer_preserves_positions_and_lifecycle_shape() {
        let mut colors = vec![Rgb8::BLACK; KEY_LED_COUNT];
        colors[0] = Rgb8::new(1, 2, 3);
        let tx = CustomTransaction::new(&colors, 25).unwrap();
        assert_eq!(tx.mode.as_bytes()[3], 0x33);
        assert_eq!(tx.start.as_bytes(), &[0, 0x92, 0, 0, 0, 0, 0, 0, 0x6D]);
        assert_eq!(tx.second.as_bytes(), &[0, 0x12, 0, 0, 8, 0, 0, 0, 0xE5]);
        assert_eq!(tx.color_reports.len(), 8);
        let physical_offset = KEY_POSITIONS[0] * 4;
        let packet = physical_offset / 64;
        let offset = physical_offset % 64;
        assert_eq!(
            &tx.color_reports[packet].as_bytes()[offset + 2..offset + 5],
            &[1, 2, 3]
        );
    }

    #[test]
    fn model_specific_mode_sets_match_native_split() {
        let keyboard = modes(EndpointKind::Keyboard);
        assert!(keyboard.contains(&Mode::Direct));
        assert!(keyboard.contains(&Mode::Custom));
        assert!(!keyboard.contains(&Mode::Curtain));
        let backlight = modes(EndpointKind::Backlight);
        assert!(backlight.contains(&Mode::Curtain));
        assert!(!backlight.contains(&Mode::Direct));
        assert!(!backlight.contains(&Mode::Custom));
    }

    #[derive(Debug, Default)]
    struct FakeIo {
        features: Vec<[u8; 9]>,
        outputs: Vec<[u8; 65]>,
        reads: usize,
    }
    impl FeatureWriter<9> for FakeIo {
        type Error = io::Error;
        fn send_feature_report(&mut self, report: &OutputReport<9>) -> Result<(), Self::Error> {
            self.features.push(*report.as_bytes());
            Ok(())
        }
    }
    impl FeatureReader<9> for FakeIo {
        type Error = io::Error;
        fn get_feature_report(&mut self, _report: &mut [u8; 9]) -> Result<usize, Self::Error> {
            self.reads += 1;
            Ok(9)
        }
    }
    impl OutputWriter<65> for FakeIo {
        type Error = io::Error;
        fn write_output(&mut self, report: &OutputReport<65>) -> Result<usize, Self::Error> {
            self.outputs.push(*report.as_bytes());
            Ok(65)
        }
    }
    #[test]
    fn custom_apply_orders_feature_read_and_eight_output_reports() {
        let tx = CustomTransaction::new(&vec![Rgb8::BLACK; KEY_LED_COUNT], 25).unwrap();
        let mut io = FakeIo::default();
        tx.apply(&mut io).unwrap();
        assert_eq!(io.features.len(), 3);
        assert_eq!(io.reads, 1);
        assert_eq!(io.outputs.len(), 8);
    }
}
