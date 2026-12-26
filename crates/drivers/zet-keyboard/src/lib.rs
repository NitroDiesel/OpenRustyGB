#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, write_exact,
};

pub const REPORT_LEN: usize = 65;
pub const LED_COUNT: usize = 104;
pub const ROWS: usize = 6;
pub const COLUMNS: usize = 22;
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x2EA8,
    product_id: 0x2125,
    interface_number: Some(1),
    usage_page: Some(0xFF00),
    usage: None,
};

const HEADER_LEN: usize = 9;
const COLOR_LEN: usize = 4;
const KEY_OFFSET: u8 = 0x80;
const PACKET_DELAY: Duration = Duration::from_millis(12);
const MODE_EXTRA_DELAY: Duration = Duration::from_millis(15);
const SKIP_INDICES: [u8; 22] = [
    1, 17, 18, 19, 20, 75, 77, 78, 79, 83, 85, 96, 98, 100, 108, 109, 111, 112, 113, 116, 123, 125,
];

pub const MATRIX_MAP: [[Option<u8>; COLUMNS]; ROWS] = [
    [
        Some(0),
        None,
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
        None,
        Some(13),
        Some(14),
        Some(15),
        None,
        None,
        None,
        None,
    ],
    [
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
        Some(28),
        Some(29),
        None,
        Some(30),
        Some(31),
        Some(32),
        Some(33),
        Some(34),
        Some(35),
        Some(36),
    ],
    [
        Some(37),
        None,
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
    ],
    [
        Some(58),
        None,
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
        Some(70),
        None,
        None,
        None,
        None,
        Some(71),
        Some(72),
        Some(73),
        None,
    ],
    [
        Some(74),
        None,
        None,
        Some(75),
        Some(76),
        Some(77),
        Some(78),
        Some(79),
        Some(80),
        Some(81),
        Some(82),
        Some(83),
        Some(84),
        Some(85),
        None,
        None,
        Some(86),
        None,
        Some(87),
        Some(88),
        Some(89),
        Some(90),
    ],
    [
        Some(91),
        Some(92),
        Some(93),
        None,
        None,
        None,
        None,
        Some(94),
        None,
        None,
        None,
        Some(95),
        Some(96),
        Some(97),
        Some(98),
        Some(99),
        Some(100),
        Some(101),
        Some(102),
        None,
        Some(103),
        None,
    ],
];

const LED_NAMES: [&str; LED_COUNT] = [
    "Escape",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Print Screen",
    "Scroll Lock",
    "Pause Break",
    "Back Tick",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "0",
    "Minus",
    "Equals",
    "Backspace",
    "Insert",
    "Home",
    "Page Up",
    "Numpad Lock",
    "Numpad Divide",
    "Numpad Times",
    "Numpad Minus",
    "Tab",
    "Q",
    "W",
    "E",
    "R",
    "T",
    "Y",
    "U",
    "I",
    "O",
    "P",
    "Left Bracket",
    "Right Bracket",
    "ANSI Backslash",
    "Delete",
    "End",
    "Page Down",
    "Numpad 7",
    "Numpad 8",
    "Numpad 9",
    "Numpad Plus",
    "Caps Lock",
    "A",
    "S",
    "D",
    "F",
    "G",
    "H",
    "J",
    "K",
    "L",
    "Semicolon",
    "Quote",
    "ANSI Enter",
    "Numpad 4",
    "Numpad 5",
    "Numpad 6",
    "Left Shift",
    "Z",
    "X",
    "C",
    "V",
    "B",
    "N",
    "M",
    "Comma",
    "Period",
    "Forward Slash",
    "Right Shift",
    "Up Arrow",
    "Numpad 1",
    "Numpad 2",
    "Numpad 3",
    "Numpad Enter",
    "Left Control",
    "Left Windows",
    "Left Alt",
    "Space",
    "Right Alt",
    "Right Function",
    "Menu",
    "Right Control",
    "Left Arrow",
    "Down Arrow",
    "Right Arrow",
    "Numpad 0",
    "Numpad Period",
];

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ZetMode {
    Off = 0x01,
    Static = 0x02,
    Breathing = 0x03,
    Reactive = 0x04,
    ReactiveRaindrop = 0x05,
    ReactiveRipple = 0x06,
    ReactiveLaser = 0x07,
    Waves = 0x08,
    Rain = 0x09,
    SpectrumCycle = 0x0A,
    RainbowWave = 0x0B,
    Vortex = 0x0C,
    RainbowWaveCenter = 0x0D,
    Traffic = 0x0E,
    RainbowWaveCross = 0x0F,
    Gradient = 0x15,
    Custom = 0x1C,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModeColor {
    None,
    Random,
    Specific(Rgb8),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Brightness(u8),
    Speed(u8),
    ColorCount { expected: usize, actual: usize },
    ColorMode(ZetMode),
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(value) => write!(f, "ZET brightness {value} is outside 0..=4"),
            Self::Speed(value) => write!(f, "ZET speed {value} is outside 0..=4"),
            Self::ColorCount { expected, actual } => {
                write!(f, "ZET Custom requires {expected} colors, got {actual}")
            }
            Self::ColorMode(mode) => write!(f, "invalid color selection for ZET {mode:?}"),
        }
    }
}

impl std::error::Error for InvalidSettings {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CustomTransaction {
    reports: Vec<OutputReport<REPORT_LEN>>,
}

impl CustomTransaction {
    /// Builds the native 65-byte packet stream for the 104 logical keys.
    ///
    /// # Errors
    /// Rejects non-104 color lists and brightness outside 0..=4.
    pub fn new(colors: &[Rgb8], brightness: u8) -> Result<Self, InvalidSettings> {
        if colors.len() != LED_COUNT {
            return Err(InvalidSettings::ColorCount {
                expected: LED_COUNT,
                actual: colors.len(),
            });
        }
        if brightness > 4 {
            return Err(InvalidSettings::Brightness(brightness));
        }

        let mut reports = Vec::with_capacity(9);
        let mut buffer = custom_header(brightness);
        let mut buffer_index = HEADER_LEN;
        let mut physical_index = 0_u8;

        for color in colors {
            while SKIP_INDICES.contains(&physical_index) {
                physical_index = physical_index.wrapping_add(1);
            }
            buffer[buffer_index] = physical_index.wrapping_add(KEY_OFFSET);
            buffer[buffer_index + 1..buffer_index + 4]
                .copy_from_slice(&[color.r, color.g, color.b]);
            buffer_index += COLOR_LEN;
            physical_index = physical_index.wrapping_add(1);

            if buffer_index + HEADER_LEN >= REPORT_LEN {
                reports.push(OutputReport::from_array(buffer));
                buffer = custom_header(brightness);
                buffer_index = HEADER_LEN;
            }
        }

        buffer[buffer_index] = 0xFF;
        reports.push(OutputReport::from_array(buffer));

        Ok(Self { reports })
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<REPORT_LEN>] {
        &self.reports
    }

    /// Sends every report with the native 12 ms inter-packet pacing.
    ///
    /// # Errors
    /// Returns a transport or short-write error.
    pub fn apply<W: OutputWriter<REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        for report in &self.reports {
            write_exact(writer, report)?;
            thread::sleep(PACKET_DELAY);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectTransaction(OutputReport<REPORT_LEN>);

impl EffectTransaction {
    /// Builds one native automatic-save hardware-effect report.
    ///
    /// # Errors
    /// Rejects unsupported color/mode combinations and out-of-range settings.
    pub fn new(
        mode: ZetMode,
        brightness: u8,
        speed: u8,
        color: ModeColor,
    ) -> Result<Self, InvalidSettings> {
        if mode == ZetMode::Custom {
            return Err(InvalidSettings::ColorMode(mode));
        }
        if mode != ZetMode::Off && brightness > 4 {
            return Err(InvalidSettings::Brightness(brightness));
        }
        if has_speed(mode) && speed > 4 {
            return Err(InvalidSettings::Speed(speed));
        }

        let valid_color = match mode {
            ZetMode::Static => matches!(color, ModeColor::Specific(_)),
            ZetMode::Breathing
            | ZetMode::Reactive
            | ZetMode::ReactiveRaindrop
            | ZetMode::ReactiveRipple
            | ZetMode::ReactiveLaser
            | ZetMode::Waves => matches!(color, ModeColor::Random | ModeColor::Specific(_)),
            _ => color == ModeColor::None,
        };
        if !valid_color {
            return Err(InvalidSettings::ColorMode(mode));
        }

        let mut report = [0; REPORT_LEN];
        let rgb = match color {
            ModeColor::Specific(rgb) => rgb,
            ModeColor::None | ModeColor::Random => Rgb8::BLACK,
        };
        let mut palette = rgb_to_palette(rgb);
        let static_mode = mode == ZetMode::Static;
        let brightness = if static_mode && palette == 0 {
            0
        } else if mode == ZetMode::Off {
            4
        } else {
            brightness
        };
        if static_mode && palette > 0 {
            palette -= 1;
        }
        if matches!(color, ModeColor::Random | ModeColor::None) {
            palette = 0;
        }
        prepare_header(
            &mut report,
            mode as u8,
            if has_speed(mode) { speed } else { 2 },
            brightness,
            palette,
        );
        Ok(Self(OutputReport::from_array(report)))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<REPORT_LEN> {
        &self.0
    }

    /// Sends one effect report and preserves controller + RGB-wrapper pacing.
    ///
    /// # Errors
    /// Returns a transport or short-write error.
    pub fn apply<W: OutputWriter<REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        write_exact(writer, &self.0)?;
        thread::sleep(PACKET_DELAY + MODE_EXTRA_DELAY);
        Ok(())
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn description() -> ControllerDescription {
    let brightness = || {
        Some(BrightnessRange {
            min: 0,
            max: 4,
            current: 4,
        })
    };
    let speed = || {
        Some(SpeedRange {
            min: 0,
            max: 4,
            current: 2,
        })
    };
    let effect = |name: &str, mode: ZetMode, color_mode: ModeColorMode, has_mode_speed: bool| {
        ModeDescription {
            name: name.into(),
            value: u32::from(mode as u8),
            color_mode,
            speed: has_mode_speed.then(speed).flatten(),
            brightness: brightness(),
        }
    };
    ControllerDescription {
        name: "ZET Blade Optical".into(),
        vendor: "ZET".into(),
        description: "ZET Blade Optical Keyboard Device".into(),
        device_type: DeviceType::Keyboard,
        modes: vec![
            effect("Custom", ZetMode::Custom, ModeColorMode::PerLed, false),
            effect(
                "Static",
                ZetMode::Static,
                ModeColorMode::ModeSpecific,
                false,
            ),
            effect("Breathing", ZetMode::Breathing, ModeColorMode::Random, true),
            effect("Reactive", ZetMode::Reactive, ModeColorMode::Random, true),
            effect(
                "Reactive Raindrop",
                ZetMode::ReactiveRaindrop,
                ModeColorMode::Random,
                true,
            ),
            effect(
                "Reactive Ripple",
                ZetMode::ReactiveRipple,
                ModeColorMode::Random,
                true,
            ),
            effect(
                "Reactive Laser",
                ZetMode::ReactiveLaser,
                ModeColorMode::Random,
                true,
            ),
            effect("Waves", ZetMode::Waves, ModeColorMode::Random, true),
            effect("Rain", ZetMode::Rain, ModeColorMode::None, true),
            effect(
                "Spectrum Cycle",
                ZetMode::SpectrumCycle,
                ModeColorMode::None,
                true,
            ),
            effect(
                "Rainbow Wave",
                ZetMode::RainbowWave,
                ModeColorMode::None,
                true,
            ),
            effect(
                "Rainbow Wave Center",
                ZetMode::RainbowWaveCenter,
                ModeColorMode::None,
                true,
            ),
            effect(
                "Rainbow Wave Cross",
                ZetMode::RainbowWaveCross,
                ModeColorMode::None,
                true,
            ),
            effect("Vortex", ZetMode::Vortex, ModeColorMode::None, true),
            effect("Traffic", ZetMode::Traffic, ModeColorMode::None, true),
            effect("Gradient", ZetMode::Gradient, ModeColorMode::None, true),
            ModeDescription {
                name: "Off".into(),
                value: u32::from(ZetMode::Off as u8),
                color_mode: ModeColorMode::None,
                speed: None,
                brightness: None,
            },
        ],
        zone_names: vec!["Keyboard".into()],
        led_names: LED_NAMES.iter().map(|name| (*name).into()).collect(),
        capabilities: ControllerCapabilities::PER_LED_COLOR
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

fn has_speed(mode: ZetMode) -> bool {
    !matches!(mode, ZetMode::Custom | ZetMode::Static | ZetMode::Off)
}

fn custom_header(brightness: u8) -> [u8; REPORT_LEN] {
    let mut report = [0; REPORT_LEN];
    prepare_header(&mut report, ZetMode::Custom as u8, 2, brightness, 0xFF);
    report
}

fn prepare_header(report: &mut [u8; REPORT_LEN], mode: u8, speed: u8, brightness: u8, color: u8) {
    report[0] = 0x04;
    report[1] = 0xAE;
    report[2] = 0x01;
    report[5] = mode;
    report[6] = speed;
    report[7] = brightness;
    report[8] = color;
}

fn rgb_to_palette(rgb: Rgb8) -> u8 {
    let mask = u8::from(rgb.b > 127) << 2 | u8::from(rgb.g > 127) << 1 | u8::from(rgb.r > 127);
    match mask {
        3 => 4,
        4 => 3,
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;
    use std::sync::Arc;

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

    struct ShortWriter;
    impl OutputWriter<REPORT_LEN> for ShortWriter {
        type Error = Infallible;
        fn write_output(
            &mut self,
            _report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            Ok(REPORT_LEN - 1)
        }
    }

    fn endpoint(interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"zet"[..]),
            0x2EA8,
            0x2125,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detector_preserves_native_ip_match() {
        assert!(matches(&endpoint(1, 0xFF00, 1)));
        assert!(matches(&endpoint(1, 0xFF00, 0x77)));
        assert!(!matches(&endpoint(0, 0xFF00, 1)));
        assert!(!matches(&endpoint(1, 0xFF01, 1)));
    }

    #[test]
    fn palette_threshold_and_blue_yellow_swap_match_native() {
        assert_eq!(rgb_to_palette(Rgb8::new(255, 0, 0)), 1);
        assert_eq!(rgb_to_palette(Rgb8::new(0, 255, 0)), 2);
        assert_eq!(rgb_to_palette(Rgb8::new(0, 0, 255)), 3);
        assert_eq!(rgb_to_palette(Rgb8::new(255, 255, 0)), 4);
        assert_eq!(rgb_to_palette(Rgb8::new(127, 127, 127)), 0);
        assert_eq!(rgb_to_palette(Rgb8::new(128, 128, 128)), 7);
    }

    #[test]
    fn effect_packets_preserve_header_palette_and_black_static_behavior() {
        let red = EffectTransaction::new(
            ZetMode::Static,
            4,
            99,
            ModeColor::Specific(Rgb8::new(255, 0, 0)),
        )
        .unwrap();
        assert_eq!(
            &red.report().as_bytes()[..9],
            &[4, 0xAE, 1, 0, 0, 2, 2, 4, 0]
        );
        let black = EffectTransaction::new(ZetMode::Static, 4, 0, ModeColor::Specific(Rgb8::BLACK))
            .unwrap();
        assert_eq!(black.report().as_bytes()[7], 0);
        let random = EffectTransaction::new(ZetMode::Reactive, 3, 4, ModeColor::Random).unwrap();
        assert_eq!(&random.report().as_bytes()[5..9], &[4, 4, 3, 0]);
    }

    #[test]
    fn custom_stream_skips_native_physical_indices_and_terminates() {
        let colors: Vec<_> = (0..LED_COUNT)
            .map(|index| Rgb8::new(u8::try_from(index).expect("104 fits in u8"), 2, 3))
            .collect();
        let tx = CustomTransaction::new(&colors, 4).unwrap();
        assert_eq!(tx.reports().len(), 9);
        assert_eq!(
            &tx.reports()[0].as_bytes()[..9],
            &[4, 0xAE, 1, 0, 0, 0x1C, 2, 4, 0xFF]
        );
        assert_eq!(tx.reports()[0].as_bytes()[9], 0x80);
        assert_eq!(tx.reports()[0].as_bytes()[13], 0x82);
        let last = tx.reports().last().unwrap().as_bytes();
        assert_eq!(last[37], 0xFC);
        assert_eq!(last[41], 0xFF);
    }

    #[test]
    fn custom_apply_uses_exact_65_byte_reports() {
        let tx = CustomTransaction::new(&[Rgb8::BLACK; LED_COUNT], 4).unwrap();
        let mut recorder = Recorder::default();
        tx.apply(&mut recorder).unwrap();
        assert_eq!(recorder.0.len(), 9);
    }

    #[test]
    fn short_hid_writes_are_rejected() {
        let tx = EffectTransaction::new(ZetMode::Rain, 4, 2, ModeColor::None).unwrap();
        assert!(matches!(
            tx.apply(&mut ShortWriter),
            Err(ExactWriteError::ShortWrite {
                expected: REPORT_LEN,
                actual
            }) if actual == REPORT_LEN - 1
        ));
    }

    #[test]
    fn invalid_mode_settings_are_rejected() {
        assert!(CustomTransaction::new(&[Rgb8::BLACK; LED_COUNT - 1], 4).is_err());
        assert!(CustomTransaction::new(&[Rgb8::BLACK; LED_COUNT], 5).is_err());
        assert!(EffectTransaction::new(ZetMode::Rain, 4, 5, ModeColor::None).is_err());
        assert!(EffectTransaction::new(ZetMode::Rain, 4, 2, ModeColor::Random).is_err());
        assert!(EffectTransaction::new(ZetMode::Custom, 4, 2, ModeColor::None).is_err());
    }

    #[test]
    fn metadata_preserves_all_native_modes_and_matrix_shape() {
        let description = description();
        assert_eq!(description.modes.len(), 17);
        assert_eq!(description.modes[0].name, "Custom");
        assert_eq!(description.modes[16].name, "Off");
        assert_eq!(description.led_names.len(), LED_COUNT);
        assert_eq!(MATRIX_MAP.len(), ROWS);
        assert!(MATRIX_MAP.iter().all(|row| row.len() == COLUMNS));
    }
}
