//! Royuan HID keyboards (Akko 3068B Plus, Skyloong GK68HE Pro, Epomaker TH80 Pro, Attack Shark K86).
//!
//! Matcher, layouts, modes, and feature-report bytes follow native
//! `RoyuanKeyboardController`. This crate does not open HID devices.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const VENDOR_ID: u16 = 0x3151;
pub const AKKO_B_SERIES_PID: u16 = 0x4003;
pub const EPOMAKER_TH80_PRO_USB_PID: u16 = 0x4010;
pub const EPOMAKER_TH80_PRO_DONGLE_PID: u16 = 0x4011;
pub const ATTACKSHARK_K86_USB_PID: u16 = 0x4015;
pub const SKYLOONG_GK68HE_PRO_PID: u16 = 0x5029;

pub const AKKO_INTERFACE: i32 = 0;
pub const LEGACY_INTERFACE: i32 = 2;
pub const GK68HE_PRO_INTERFACE: i32 = 2;

/// Native `ROYUAN_REPORT_LENGTH` plus the report-id byte sent to hidapi.
pub const FEATURE_REPORT_LEN: usize = 65;
pub const PAYLOAD_LEN: usize = 64;
pub const DIRECT_COLOR_COUNT: usize = 1;
pub const SINGLE_ZONE_LED_COUNT: usize = 1;
pub const GK68HE_PRO_LED_COUNT: usize = 67;
pub const GK68HE_PRO_MATRIX_ROWS: usize = 5;
pub const GK68HE_PRO_MATRIX_COLUMNS: usize = 16;
pub const USERPIC_SLOTS: usize = 128;
pub const USERPIC_FRAMES: usize = 7;
pub const USERPIC_PAYLOAD_LEN: usize = USERPIC_SLOTS * 3;

pub const COMMAND_SET_LED_PARAMS: u8 = 0x07;
pub const COMMAND_GET_LED_PARAMS: u8 = 0x87;
pub const COMMAND_SET_USERPIC: u8 = 0x0C;
pub const COMMAND_SET_DIRECT_COLOR: u8 = 0x0E;

pub const AKKO_EFFECT_OFF: u8 = 0x00;
pub const AKKO_EFFECT_STATIC: u8 = 0x01;
pub const AKKO_EFFECT_BREATHING: u8 = 0x02;
pub const AKKO_EFFECT_WAVE: u8 = 0x04;
pub const AKKO_EFFECT_RIPPLE: u8 = 0x05;
pub const AKKO_EFFECT_REACTIVE: u8 = 0x08;

pub const GK68HE_PRO_EFFECT_ALWAYS_ON: u8 = 0x01;
pub const GK68HE_PRO_EFFECT_DYNAMIC_BREATHING: u8 = 0x02;
pub const GK68HE_PRO_EFFECT_SPECTRUM_CYCLE: u8 = 0x03;
pub const GK68HE_PRO_EFFECT_WAVE: u8 = 0x04;
pub const GK68HE_PRO_EFFECT_RIPPLE: u8 = 0x05;
pub const GK68HE_PRO_EFFECT_STARLIGHT: u8 = 0x06;
pub const GK68HE_PRO_EFFECT_STREAM: u8 = 0x07;
pub const GK68HE_PRO_EFFECT_SHADOW: u8 = 0x08;
pub const GK68HE_PRO_EFFECT_MOUNTAIN_WAVE: u8 = 0x09;
pub const GK68HE_PRO_EFFECT_SINE_WAVE: u8 = 0x0A;
pub const GK68HE_PRO_EFFECT_COLOR_SPRING: u8 = 0x0B;
pub const GK68HE_PRO_EFFECT_FLOWER_WAVE: u8 = 0x0C;
pub const GK68HE_PRO_EFFECT_CUSTOM: u8 = 0x0D;
pub const GK68HE_PRO_EFFECT_KILL_TWO_BIRDS: u8 = 0x0E;
pub const GK68HE_PRO_EFFECT_CIRCLE_WAVE: u8 = 0x0F;
pub const GK68HE_PRO_EFFECT_COLORFUL_CROSS: u8 = 0x10;
pub const GK68HE_PRO_EFFECT_SNOW_FALL: u8 = 0x11;
pub const GK68HE_PRO_EFFECT_METEOR: u8 = 0x12;
pub const GK68HE_PRO_EFFECT_TRACELESS_SNOWSTEP: u8 = 0x13;
pub const GK68HE_PRO_EFFECT_DIRECT: u8 = 0x15;

pub const GK68HE_PRO_OPTION_USER_COLOR: u8 = 0x07;
pub const GK68HE_PRO_OPTION_RAINBOW: u8 = 0x08;
pub const GK68HE_PRO_OPTION_PATTERN_1_DEFAULT: u8 = 0x00;
pub const GK68HE_PRO_OPTION_PATTERN_2: u8 = 0x10;
pub const GK68HE_PRO_OPTION_PATTERN_3: u8 = 0x20;
pub const GK68HE_PRO_OPTION_PATTERN_4: u8 = 0x30;
pub const GK68HE_PRO_OPTION_PATTERN_5: u8 = 0x40;

pub const EPOMAKER_MODE_ALWAYS_ON: u8 = 0x01;
pub const EPOMAKER_MODE_DYNAMIC_BREATHING: u8 = 0x02;
pub const EPOMAKER_MODE_SPECTRUM_CYCLE: u8 = 0x03;
pub const EPOMAKER_MODE_DRIFT: u8 = 0x04;
pub const EPOMAKER_MODE_WAVES_RIPPLE: u8 = 0x05;
pub const EPOMAKER_MODE_STARS_TWINKLE: u8 = 0x06;
pub const EPOMAKER_MODE_STEADY_STREAM: u8 = 0x07;
pub const EPOMAKER_MODE_SHADOWING: u8 = 0x08;
pub const EPOMAKER_MODE_PEAKS_RISING: u8 = 0x09;
pub const EPOMAKER_MODE_SINE_WAVE: u8 = 0x0A;
pub const EPOMAKER_MODE_CAISPRING_SURGING: u8 = 0x0B;
pub const EPOMAKER_MODE_FLOWERS_BLOOMING: u8 = 0x0C;
pub const EPOMAKER_MODE_LASER: u8 = 0x0E;
pub const EPOMAKER_MODE_PEAK_TURN: u8 = 0x0F;
pub const EPOMAKER_MODE_INCLINED_RAIN: u8 = 0x10;
pub const EPOMAKER_MODE_SNOW: u8 = 0x11;
pub const EPOMAKER_MODE_METEOR: u8 = 0x12;
pub const EPOMAKER_MODE_THROUGH_THE_SNOW: u8 = 0x13;
pub const EPOMAKER_MODE_LIGHT_SHADOW: u8 = 0x15;

pub const EPOMAKER_OPTION_DAZZLE_OFF: u8 = 0x07;
pub const EPOMAKER_OPTION_DAZZLE_ON: u8 = 0x08;
pub const EPOMAKER_OPTION_DEFAULT: u8 = 0x00;
pub const EPOMAKER_OPTION_DRIFT_RIGHT: u8 = 0x00;
pub const EPOMAKER_OPTION_DRIFT_LEFT: u8 = 0x10;
pub const EPOMAKER_OPTION_DRIFT_DOWN: u8 = 0x20;
pub const EPOMAKER_OPTION_DRIFT_UP: u8 = 0x30;
pub const EPOMAKER_OPTION_STEADY_STREAM_ZIG_ZAG: u8 = 0x00;
pub const EPOMAKER_OPTION_STEADY_STREAM_RETURN: u8 = 0x10;
pub const EPOMAKER_OPTION_CAISPRING_SURGING_OUT: u8 = 0x00;
pub const EPOMAKER_OPTION_CAISPRING_SURGING_IN: u8 = 0x10;
pub const EPOMAKER_OPTION_FLOWERS_BLOOMING_RIGHT: u8 = 0x00;
pub const EPOMAKER_OPTION_FLOWERS_BLOOMING_LEFT: u8 = 0x10;
pub const EPOMAKER_OPTION_PEAK_TURN_ANTI_CLOCKWISE: u8 = 0x00;
pub const EPOMAKER_OPTION_PEAK_TURN_CLOCKWISE: u8 = 0x10;

pub const AKKO_SPEED_MIN: u8 = 0x00;
pub const AKKO_SPEED_MAX: u8 = 0x04;
pub const AKKO_SPEED_DEFAULT: u8 = 0x00;
pub const AKKO_BRIGHTNESS_MIN: u8 = 0x00;
pub const AKKO_BRIGHTNESS_MAX: u8 = 0x04;
pub const AKKO_BRIGHTNESS_DEFAULT: u8 = 0x03;

pub const GK68HE_PRO_SPEED_MIN: u8 = 0x00;
pub const GK68HE_PRO_SPEED_MAX: u8 = 0x04;
pub const GK68HE_PRO_SPEED_DEFAULT: u8 = 0x02;
pub const GK68HE_PRO_BRIGHTNESS_MIN: u8 = 0x00;
pub const GK68HE_PRO_BRIGHTNESS_MAX: u8 = 0x04;
pub const GK68HE_PRO_BRIGHTNESS_DEFAULT: u8 = 0x04;

pub const EPOMAKER_SPEED_MIN: u8 = 0x00;
pub const EPOMAKER_SPEED_MAX: u8 = 0x05;
pub const EPOMAKER_SPEED_MAX_SPECIAL: u8 = 0x04;
pub const EPOMAKER_SPEED_DEFAULT: u8 = 0x04;
pub const EPOMAKER_BRIGHTNESS_MIN: u8 = 0x00;
pub const EPOMAKER_BRIGHTNESS_MAX: u8 = 0x04;
pub const EPOMAKER_BRIGHTNESS_DEFAULT: u8 = 0x04;

pub const AKKO_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: AKKO_B_SERIES_PID,
    interface_number: Some(AKKO_INTERFACE),
    usage_page: None,
    usage: None,
};

pub const GK68HE_PRO_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: SKYLOONG_GK68HE_PRO_PID,
    interface_number: Some(GK68HE_PRO_INTERFACE),
    usage_page: None,
    usage: None,
};

pub const EPOMAKER_TH80_PRO_USB_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: EPOMAKER_TH80_PRO_USB_PID,
    interface_number: Some(LEGACY_INTERFACE),
    usage_page: None,
    usage: None,
};

pub const EPOMAKER_TH80_PRO_DONGLE_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: EPOMAKER_TH80_PRO_DONGLE_PID,
    interface_number: Some(LEGACY_INTERFACE),
    usage_page: None,
    usage: None,
};

pub const ATTACKSHARK_K86_USB_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: ATTACKSHARK_K86_USB_PID,
    interface_number: Some(LEGACY_INTERFACE),
    usage_page: None,
    usage: None,
};

/// Native `REGISTER_HID_DETECTOR_I` order.
pub const MATCHES: [HidDeviceMatch; 5] = [
    AKKO_MATCH,
    GK68HE_PRO_MATCH,
    EPOMAKER_TH80_PRO_USB_MATCH,
    EPOMAKER_TH80_PRO_DONGLE_MATCH,
    ATTACKSHARK_K86_USB_MATCH,
];

pub const USERPIC_FRAME_SIZES: [usize; USERPIC_FRAMES] = [56, 56, 56, 56, 56, 56, 48];
pub const USERPIC_FRAME_LENGTH_LO: [u8; USERPIC_FRAMES] = [56, 56, 56, 56, 56, 56, 42];
pub const USERPIC_FRAME_LENGTH_HI: [u8; USERPIC_FRAMES] = [0, 0, 0, 0, 0, 0, 1];

pub const GK68HE_PRO_LED_SLOTS: [u8; GK68HE_PRO_LED_COUNT] = [
    0, 6, 12, 18, 24, 30, 36, 42, 48, 54, 60, 66, 72, 78, 1, 7, 13, 19, 25, 31, 37, 43, 49, 55, 61,
    67, 73, 79, 85, 2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 62, 68, 80, 86, 3, 15, 21, 27, 33, 39,
    45, 51, 57, 63, 69, 75, 81, 87, 4, 10, 16, 40, 58, 64, 70, 76, 82, 88,
];

pub const GK68HE_PRO_LED_NAMES: [&str; GK68HE_PRO_LED_COUNT] = [
    "Key: Escape",
    "Key: 1",
    "Key: 2",
    "Key: 3",
    "Key: 4",
    "Key: 5",
    "Key: 6",
    "Key: 7",
    "Key: 8",
    "Key: 9",
    "Key: 0",
    "Key: -",
    "Key: =",
    "Key: Backspace",
    "Key: Tab",
    "Key: Q",
    "Key: W",
    "Key: E",
    "Key: R",
    "Key: T",
    "Key: Y",
    "Key: U",
    "Key: I",
    "Key: O",
    "Key: P",
    "Key: [",
    "Key: ]",
    "Key: \\",
    "Key: Delete",
    "Key: Caps Lock",
    "Key: A",
    "Key: S",
    "Key: D",
    "Key: F",
    "Key: G",
    "Key: H",
    "Key: J",
    "Key: K",
    "Key: L",
    "Key: ;",
    "Key: '",
    "Key: Enter",
    "Key: Page Up",
    "Key: Left Shift",
    "Key: Z",
    "Key: X",
    "Key: C",
    "Key: V",
    "Key: B",
    "Key: N",
    "Key: M",
    "Key: ,",
    "Key: .",
    "Key: /",
    "Key: Right Shift",
    "Key: Up Arrow",
    "Key: Page Down",
    "Key: Left Control",
    "Key: Left Windows",
    "Key: Left Alt",
    "Key: Space",
    "Key: Right Alt",
    "Key: Right Fn",
    "Key: Right Control",
    "Key: Left Arrow",
    "Key: Down Arrow",
    "Key: Right Arrow",
];

pub const GK68HE_PRO_MATRIX_MAP: [[Option<u8>; GK68HE_PRO_MATRIX_COLUMNS]; GK68HE_PRO_MATRIX_ROWS] = [
    [
        Some(0),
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
        Some(13),
        None,
        None,
    ],
    [
        Some(14),
        Some(15),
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
        None,
        Some(28),
    ],
    [
        Some(29),
        Some(30),
        Some(31),
        Some(32),
        Some(33),
        Some(34),
        Some(35),
        Some(36),
        Some(37),
        Some(38),
        Some(39),
        Some(40),
        Some(41),
        None,
        None,
        Some(42),
    ],
    [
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
        None,
        None,
        Some(55),
        Some(56),
    ],
    [
        Some(57),
        Some(58),
        Some(59),
        Some(60),
        None,
        None,
        None,
        None,
        None,
        None,
        Some(61),
        Some(62),
        Some(63),
        Some(64),
        Some(65),
        Some(66),
    ],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    Legacy,
    AkkoBSeries,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChecksumType {
    NextPowerOfTwo,
    OnesComplement,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Akko3068BPlus,
    SkyloongGk68HePro,
    EpomakerTh80ProUsb,
    EpomakerTh80ProDongle,
    AttackSharkK86Usb,
}

impl Model {
    /// Native detector registration order.
    pub const ALL: [Self; 5] = [
        Self::Akko3068BPlus,
        Self::SkyloongGk68HePro,
        Self::EpomakerTh80ProUsb,
        Self::EpomakerTh80ProDongle,
        Self::AttackSharkK86Usb,
    ];

    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        match self {
            Self::Akko3068BPlus => AKKO_MATCH,
            Self::SkyloongGk68HePro => GK68HE_PRO_MATCH,
            Self::EpomakerTh80ProUsb => EPOMAKER_TH80_PRO_USB_MATCH,
            Self::EpomakerTh80ProDongle => EPOMAKER_TH80_PRO_DONGLE_MATCH,
            Self::AttackSharkK86Usb => ATTACKSHARK_K86_USB_MATCH,
        }
    }

    #[must_use]
    pub const fn detector_name(self) -> &'static str {
        match self {
            Self::Akko3068BPlus => "Akko 3068B Plus",
            Self::SkyloongGk68HePro => "Skyloong GK68HE Pro",
            Self::EpomakerTh80ProUsb => "Epomaker TH80 Pro (USB Cable)",
            Self::EpomakerTh80ProDongle => "Epomaker TH80 Pro (USB Dongle)",
            Self::AttackSharkK86Usb => "Attack Shark K86 (USB Cable)",
        }
    }

    #[must_use]
    pub const fn vendor(self) -> &'static str {
        match self {
            Self::Akko3068BPlus => "Akko",
            Self::SkyloongGk68HePro => "Skyloong",
            Self::EpomakerTh80ProUsb | Self::EpomakerTh80ProDongle | Self::AttackSharkK86Usb => {
                "Epomaker"
            }
        }
    }

    #[must_use]
    pub const fn fallback_name(self) -> &'static str {
        match self {
            Self::Akko3068BPlus => "Akko 3068B Plus",
            Self::SkyloongGk68HePro => "Skyloong GK68HE Pro",
            Self::EpomakerTh80ProUsb | Self::EpomakerTh80ProDongle | Self::AttackSharkK86Usb => {
                "ROYUAN Keyboard"
            }
        }
    }

    #[must_use]
    pub const fn protocol(self) -> Protocol {
        match self {
            Self::Akko3068BPlus | Self::SkyloongGk68HePro => Protocol::AkkoBSeries,
            Self::EpomakerTh80ProUsb | Self::EpomakerTh80ProDongle | Self::AttackSharkK86Usb => {
                Protocol::Legacy
            }
        }
    }

    #[must_use]
    pub const fn checksum_type(self) -> ChecksumType {
        match self.protocol() {
            Protocol::Legacy => ChecksumType::NextPowerOfTwo,
            Protocol::AkkoBSeries => ChecksumType::OnesComplement,
        }
    }

    #[must_use]
    pub const fn speed_max(self) -> u8 {
        match self.protocol() {
            Protocol::Legacy => EPOMAKER_SPEED_MAX,
            Protocol::AkkoBSeries => AKKO_SPEED_MAX,
        }
    }

    #[must_use]
    pub const fn speed_default(self) -> u8 {
        match self {
            Self::Akko3068BPlus => AKKO_SPEED_DEFAULT,
            Self::SkyloongGk68HePro => GK68HE_PRO_SPEED_DEFAULT,
            Self::EpomakerTh80ProUsb | Self::EpomakerTh80ProDongle | Self::AttackSharkK86Usb => {
                EPOMAKER_SPEED_DEFAULT
            }
        }
    }

    #[must_use]
    pub const fn brightness_max(self) -> u8 {
        match self {
            Self::Akko3068BPlus => AKKO_BRIGHTNESS_MAX,
            Self::SkyloongGk68HePro => GK68HE_PRO_BRIGHTNESS_MAX,
            Self::EpomakerTh80ProUsb | Self::EpomakerTh80ProDongle | Self::AttackSharkK86Usb => {
                EPOMAKER_BRIGHTNESS_MAX
            }
        }
    }

    #[must_use]
    pub const fn brightness_default(self) -> u8 {
        match self {
            Self::Akko3068BPlus => AKKO_BRIGHTNESS_DEFAULT,
            Self::SkyloongGk68HePro => GK68HE_PRO_BRIGHTNESS_DEFAULT,
            Self::EpomakerTh80ProUsb | Self::EpomakerTh80ProDongle | Self::AttackSharkK86Usb => {
                EPOMAKER_BRIGHTNESS_DEFAULT
            }
        }
    }

    #[must_use]
    pub const fn option_default(self) -> u8 {
        match self.protocol() {
            Protocol::Legacy => EPOMAKER_OPTION_DEFAULT,
            Protocol::AkkoBSeries => GK68HE_PRO_OPTION_RAINBOW,
        }
    }

    #[must_use]
    pub const fn solid_option_default(self) -> u8 {
        match self {
            Self::SkyloongGk68HePro => GK68HE_PRO_OPTION_USER_COLOR,
            _ => 0x00,
        }
    }

    #[must_use]
    pub const fn dazzle_default(self) -> u8 {
        match self.protocol() {
            Protocol::Legacy => EPOMAKER_OPTION_DAZZLE_OFF,
            Protocol::AkkoBSeries => 0x00,
        }
    }

    #[must_use]
    pub const fn direct_mode_id(self) -> u8 {
        match self {
            Self::SkyloongGk68HePro => GK68HE_PRO_EFFECT_DIRECT,
            _ => 0x00,
        }
    }

    #[must_use]
    pub const fn reverse_speed(self) -> bool {
        matches!(self.protocol(), Protocol::AkkoBSeries)
    }

    #[must_use]
    pub const fn supports_readback(self) -> bool {
        matches!(self.protocol(), Protocol::AkkoBSeries)
    }

    #[must_use]
    pub const fn supports_direct_mode(self) -> bool {
        matches!(self, Self::SkyloongGk68HePro)
    }

    #[must_use]
    pub const fn solid_option_overrides_static(self) -> bool {
        matches!(self, Self::SkyloongGk68HePro)
    }

    #[must_use]
    pub const fn force_option_default(self) -> bool {
        matches!(self, Self::Akko3068BPlus)
    }

    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::SkyloongGk68HePro => GK68HE_PRO_LED_COUNT,
            _ => SINGLE_ZONE_LED_COUNT,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorCountError {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for ColorCountError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "expected {} Royuan colors, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for ColorCountError {}

#[derive(Debug)]
pub enum Error<E> {
    ColorCount(ColorCountError),
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::Transport(error) => write!(formatter, "Royuan HID feature write failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ColorCount(error) => Some(error),
            Self::Transport(error) => Some(error),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LedParams {
    pub mode: u8,
    pub speed: u8,
    pub brightness: u8,
    pub option: u8,
    pub dazzle: u8,
    pub color: Rgb8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectColor(OutputReport<FEATURE_REPORT_LEN>);

impl DirectColor {
    /// Serializes native `SendDirectColor`.
    ///
    /// # Errors
    ///
    /// Returns [`ColorCountError`] unless exactly one color is supplied.
    pub fn new(colors: &[Rgb8]) -> Result<Self, ColorCountError> {
        let [color] = colors else {
            return Err(ColorCountError {
                expected: DIRECT_COLOR_COUNT,
                actual: colors.len(),
            });
        };
        Ok(Self(direct_report(*color)))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<FEATURE_REPORT_LEN> {
        &self.0
    }

    /// Sends the 65-byte direct-color feature report.
    ///
    /// # Errors
    ///
    /// Returns the HID feature transport error.
    pub fn apply<W: FeatureWriter<FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    if (HidDeviceMatch {
        interface_number: Some(1),
        usage_page: Some(0xFFFF),
        ..AKKO_MATCH
    })
    .matches(endpoint)
    {
        return Some(Model::Akko3068BPlus);
    }
    Model::ALL
        .iter()
        .copied()
        .find(|model| model.matcher().matches(endpoint))
}

/// Native `SendDirectColor` payload. Checksum is ones-complement over bytes 1..=7.
#[must_use]
pub fn direct_report(color: Rgb8) -> OutputReport<FEATURE_REPORT_LEN> {
    let mut bytes = [0_u8; FEATURE_REPORT_LEN];
    bytes[1] = COMMAND_SET_DIRECT_COLOR;
    bytes[2] = color.r;
    bytes[3] = color.g;
    bytes[4] = color.b;
    bytes[8] = checksum(ChecksumType::OnesComplement, &bytes[1..8]);
    OutputReport::from_array(bytes)
}

/// Native `SendUpdate` / `SET_LEDPARAM` payload.
#[must_use]
pub fn led_params_report(model: Model, params: LedParams) -> OutputReport<FEATURE_REPORT_LEN> {
    let speed = params.speed.min(model.speed_max());
    let brightness = params.brightness.min(model.brightness_max());
    let wire_speed = if model.reverse_speed() {
        model.speed_max() - speed
    } else {
        speed
    };
    let option = if model.solid_option_overrides_static() && params.mode == AKKO_EFFECT_STATIC {
        model.solid_option_default()
    } else {
        params.option | params.dazzle
    };
    let mut bytes = [0_u8; FEATURE_REPORT_LEN];
    bytes[1] = COMMAND_SET_LED_PARAMS;
    bytes[2] = params.mode;
    bytes[3] = wire_speed;
    bytes[4] = brightness;
    bytes[5] = option;
    bytes[6] = params.color.r;
    bytes[7] = params.color.g;
    bytes[8] = params.color.b;
    bytes[9] = checksum(model.checksum_type(), &bytes[1..9]);
    OutputReport::from_array(bytes)
}

/// Native `GET_LEDPARAM` request.
#[must_use]
pub fn get_led_params_report(model: Model) -> OutputReport<FEATURE_REPORT_LEN> {
    let mut bytes = [0_u8; FEATURE_REPORT_LEN];
    bytes[1] = COMMAND_GET_LED_PARAMS;
    bytes[8] = checksum(model.checksum_type(), &bytes[1..8]);
    OutputReport::from_array(bytes)
}

/// Packs 67 logical key colors into the 128-slot userpic buffer.
///
/// # Errors
///
/// Returns [`ColorCountError`] unless `colors.len()` is [`GK68HE_PRO_LED_COUNT`].
pub fn pack_userpic_slots(colors: &[Rgb8]) -> Result<[u8; USERPIC_PAYLOAD_LEN], ColorCountError> {
    if colors.len() != GK68HE_PRO_LED_COUNT {
        return Err(ColorCountError {
            expected: GK68HE_PRO_LED_COUNT,
            actual: colors.len(),
        });
    }
    let mut slots = [0_u8; USERPIC_PAYLOAD_LEN];
    for (color, slot) in colors.iter().zip(GK68HE_PRO_LED_SLOTS) {
        let offset = usize::from(slot) * 3;
        slots[offset] = color.r;
        slots[offset + 1] = color.g;
        slots[offset + 2] = color.b;
    }
    Ok(slots)
}

/// Native `SetUserPic` frame reports. Frame 6 copies 48 bytes while length fields stay `42, 1`.
#[must_use]
pub fn userpic_reports(
    slot_colors: &[u8; USERPIC_PAYLOAD_LEN],
    layer: u8,
) -> [OutputReport<FEATURE_REPORT_LEN>; USERPIC_FRAMES] {
    let mut reports = std::array::from_fn(|_| OutputReport::from_array([0; FEATURE_REPORT_LEN]));
    let mut offset = 0;
    for (frame, report) in reports.iter_mut().enumerate() {
        let mut bytes = [0_u8; FEATURE_REPORT_LEN];
        bytes[1] = COMMAND_SET_USERPIC;
        bytes[2] = layer;
        bytes[3] = 0xFF;
        bytes[4] = u8::try_from(frame).unwrap_or(0);
        bytes[5] = USERPIC_FRAME_LENGTH_LO[frame];
        bytes[6] = USERPIC_FRAME_LENGTH_HI[frame];
        let size = USERPIC_FRAME_SIZES[frame];
        bytes[9..9 + size].copy_from_slice(&slot_colors[offset..offset + size]);
        offset += size;
        bytes[8] = checksum(ChecksumType::OnesComplement, &bytes[1..8]);
        *report = OutputReport::from_array(bytes);
    }
    reports
}

/// Validates color count, then sends native `SendDirectColor`.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any write when `colors` is not one LED,
/// or [`Error::Transport`] when the HID feature write fails.
pub fn apply_direct<W: FeatureWriter<FEATURE_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), Error<W::Error>> {
    let packet = DirectColor::new(colors).map_err(Error::ColorCount)?;
    packet.apply(writer).map_err(Error::Transport)
}

#[must_use]
pub fn description(model: Model) -> ControllerDescription {
    match model {
        Model::Akko3068BPlus => akko_description(),
        Model::SkyloongGk68HePro => gk68_description(),
        Model::EpomakerTh80ProUsb | Model::EpomakerTh80ProDongle | Model::AttackSharkK86Usb => {
            legacy_description(model)
        }
    }
}

fn checksum(kind: ChecksumType, data: &[u8]) -> u8 {
    let sum = data.iter().fold(0_u32, |acc, byte| acc + u32::from(*byte));
    match kind {
        ChecksumType::OnesComplement => !low_byte(sum),
        ChecksumType::NextPowerOfTwo => {
            let mut next_power_of_two = 1_u32;
            while next_power_of_two < sum {
                next_power_of_two <<= 1;
            }
            low_byte(next_power_of_two.wrapping_sub(sum).wrapping_sub(1))
        }
    }
}

fn low_byte(value: u32) -> u8 {
    u8::try_from(value & 0xFF).unwrap_or(0)
}

fn brightness_range(min: u8, max: u8, current: u8) -> BrightnessRange {
    BrightnessRange { min, max, current }
}

fn speed_range(min: u8, max: u8, current: u8) -> SpeedRange {
    SpeedRange {
        min: u32::from(min),
        max: u32::from(max),
        current: u32::from(current),
    }
}

fn mode(
    name: &str,
    value: u8,
    color_mode: ModeColorMode,
    speed: Option<SpeedRange>,
    brightness: Option<BrightnessRange>,
) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value: u32::from(value),
        color_mode,
        speed,
        brightness,
    }
}

fn akko_description() -> ControllerDescription {
    let brightness = Some(brightness_range(
        AKKO_BRIGHTNESS_MIN,
        AKKO_BRIGHTNESS_MAX,
        AKKO_BRIGHTNESS_DEFAULT,
    ));
    let speed = Some(speed_range(
        AKKO_SPEED_MIN,
        AKKO_SPEED_MAX,
        AKKO_SPEED_DEFAULT,
    ));
    ControllerDescription {
        name: Model::Akko3068BPlus.detector_name().into(),
        vendor: Model::Akko3068BPlus.vendor().into(),
        description: "Akko 3068B Plus lighting controller".into(),
        device_type: DeviceType::Keyboard,
        modes: vec![
            mode("Off", AKKO_EFFECT_OFF, ModeColorMode::None, None, None),
            mode(
                "Static",
                AKKO_EFFECT_STATIC,
                ModeColorMode::PerLed,
                None,
                brightness,
            ),
            mode(
                "Breathing",
                AKKO_EFFECT_BREATHING,
                ModeColorMode::PerLed,
                speed,
                brightness,
            ),
            mode(
                "Wave",
                AKKO_EFFECT_WAVE,
                ModeColorMode::PerLed,
                speed,
                brightness,
            ),
            mode(
                "Ripple",
                AKKO_EFFECT_RIPPLE,
                ModeColorMode::PerLed,
                speed,
                brightness,
            ),
            mode(
                "Reactive",
                AKKO_EFFECT_REACTIVE,
                ModeColorMode::PerLed,
                speed,
                brightness,
            ),
        ],
        zone_names: vec!["Keyboard".into()],
        led_names: vec!["Keyboard LEDs".into()],
        capabilities: ControllerCapabilities::PER_LED_COLOR
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

fn gk68_effect(name: &str, value: u8) -> ModeDescription {
    mode(
        name,
        value,
        ModeColorMode::Random,
        Some(speed_range(
            GK68HE_PRO_SPEED_MIN,
            GK68HE_PRO_SPEED_MAX,
            GK68HE_PRO_SPEED_DEFAULT,
        )),
        Some(brightness_range(
            GK68HE_PRO_BRIGHTNESS_MIN,
            GK68HE_PRO_BRIGHTNESS_MAX,
            GK68HE_PRO_BRIGHTNESS_DEFAULT,
        )),
    )
}

fn gk68_static_like(name: &str, value: u8, color_mode: ModeColorMode) -> ModeDescription {
    mode(
        name,
        value,
        color_mode,
        None,
        Some(brightness_range(
            GK68HE_PRO_BRIGHTNESS_MIN,
            GK68HE_PRO_BRIGHTNESS_MAX,
            GK68HE_PRO_BRIGHTNESS_DEFAULT,
        )),
    )
}

fn gk68_description() -> ControllerDescription {
    ControllerDescription {
        name: Model::SkyloongGk68HePro.detector_name().into(),
        vendor: Model::SkyloongGk68HePro.vendor().into(),
        description: "Skyloong GK68HE Pro lighting controller".into(),
        device_type: DeviceType::Keyboard,
        modes: vec![
            gk68_static_like(
                "Direct",
                GK68HE_PRO_EFFECT_DIRECT,
                ModeColorMode::ModeSpecific,
            ),
            gk68_static_like(
                "Static",
                GK68HE_PRO_EFFECT_ALWAYS_ON,
                ModeColorMode::ModeSpecific,
            ),
            gk68_effect("Breathing", GK68HE_PRO_EFFECT_DYNAMIC_BREATHING),
            mode(
                "Spectrum Cycle",
                GK68HE_PRO_EFFECT_SPECTRUM_CYCLE,
                ModeColorMode::ModeSpecific,
                Some(speed_range(
                    GK68HE_PRO_SPEED_MIN,
                    GK68HE_PRO_SPEED_MAX,
                    GK68HE_PRO_SPEED_DEFAULT,
                )),
                Some(brightness_range(
                    GK68HE_PRO_BRIGHTNESS_MIN,
                    GK68HE_PRO_BRIGHTNESS_MAX,
                    GK68HE_PRO_BRIGHTNESS_DEFAULT,
                )),
            ),
            gk68_effect("Wave", GK68HE_PRO_EFFECT_WAVE),
            gk68_effect("Ripple", GK68HE_PRO_EFFECT_RIPPLE),
            gk68_effect("Starlight", GK68HE_PRO_EFFECT_STARLIGHT),
            gk68_effect("Stream", GK68HE_PRO_EFFECT_STREAM),
            gk68_effect("Reactive", GK68HE_PRO_EFFECT_SHADOW),
            gk68_effect("Mountain Wave", GK68HE_PRO_EFFECT_MOUNTAIN_WAVE),
            gk68_effect("Sine Wave", GK68HE_PRO_EFFECT_SINE_WAVE),
            gk68_effect("Color Spring", GK68HE_PRO_EFFECT_COLOR_SPRING),
            gk68_effect("Flower Wave", GK68HE_PRO_EFFECT_FLOWER_WAVE),
            gk68_static_like(
                "Custom Static Profile 1",
                GK68HE_PRO_EFFECT_CUSTOM,
                ModeColorMode::PerLed,
            ),
            gk68_static_like(
                "Custom Static Profile 2",
                GK68HE_PRO_EFFECT_CUSTOM,
                ModeColorMode::PerLed,
            ),
            gk68_static_like(
                "Custom Static Profile 3",
                GK68HE_PRO_EFFECT_CUSTOM,
                ModeColorMode::PerLed,
            ),
            gk68_static_like(
                "Custom Static Profile 4",
                GK68HE_PRO_EFFECT_CUSTOM,
                ModeColorMode::PerLed,
            ),
            gk68_static_like(
                "Custom Static Profile 5",
                GK68HE_PRO_EFFECT_CUSTOM,
                ModeColorMode::PerLed,
            ),
            gk68_effect("Kill Two Birds", GK68HE_PRO_EFFECT_KILL_TWO_BIRDS),
            gk68_effect("Circle Wave", GK68HE_PRO_EFFECT_CIRCLE_WAVE),
            gk68_effect("Colorful Cross", GK68HE_PRO_EFFECT_COLORFUL_CROSS),
            gk68_effect("Snow Fall", GK68HE_PRO_EFFECT_SNOW_FALL),
            gk68_effect("Meteor", GK68HE_PRO_EFFECT_METEOR),
            gk68_effect("Traceless Snowstep", GK68HE_PRO_EFFECT_TRACELESS_SNOWSTEP),
        ],
        zone_names: vec!["Keyboard".into()],
        led_names: GK68HE_PRO_LED_NAMES
            .iter()
            .map(|name| (*name).into())
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

fn epomaker_speed(max: u8) -> SpeedRange {
    speed_range(EPOMAKER_SPEED_MIN, max, EPOMAKER_SPEED_DEFAULT)
}

fn epomaker_brightness() -> BrightnessRange {
    brightness_range(
        EPOMAKER_BRIGHTNESS_MIN,
        EPOMAKER_BRIGHTNESS_MAX,
        EPOMAKER_BRIGHTNESS_DEFAULT,
    )
}

#[rustfmt::skip]
const LEGACY_MODE_TABLE: &[(&str, u8, ModeColorMode, Option<u8>)] = &[
    ("Off", 0, ModeColorMode::None, None),
    ("Direct", EPOMAKER_MODE_ALWAYS_ON, ModeColorMode::PerLed, None),
    ("Breathing", EPOMAKER_MODE_DYNAMIC_BREATHING, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Spectrum Cycle", EPOMAKER_MODE_SPECTRUM_CYCLE, ModeColorMode::None, Some(EPOMAKER_SPEED_MAX_SPECIAL)),
    ("Drift", EPOMAKER_MODE_DRIFT, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Waves ripple", EPOMAKER_MODE_WAVES_RIPPLE, ModeColorMode::PerLed, None),
    ("Stars twinkle", EPOMAKER_MODE_STARS_TWINKLE, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Steady stream", EPOMAKER_MODE_STEADY_STREAM, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Reactive", EPOMAKER_MODE_SHADOWING, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Peaks rising one after another", EPOMAKER_MODE_PEAKS_RISING, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Sine wave", EPOMAKER_MODE_SINE_WAVE, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Caispring Surging", EPOMAKER_MODE_CAISPRING_SURGING, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Flowers blooming", EPOMAKER_MODE_FLOWERS_BLOOMING, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Laser", EPOMAKER_MODE_LASER, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Peak turn", EPOMAKER_MODE_PEAK_TURN, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX_SPECIAL)),
    ("Inclined Rain", EPOMAKER_MODE_INCLINED_RAIN, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX)),
    ("Snow", EPOMAKER_MODE_SNOW, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX_SPECIAL)),
    ("Meteor", EPOMAKER_MODE_METEOR, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX_SPECIAL)),
    ("Through the snow (non trace)", EPOMAKER_MODE_THROUGH_THE_SNOW, ModeColorMode::PerLed, Some(EPOMAKER_SPEED_MAX_SPECIAL)),
];

fn legacy_modes() -> Vec<ModeDescription> {
    let brightness = epomaker_brightness();
    LEGACY_MODE_TABLE
        .iter()
        .map(|(name, value, color_mode, speed_max)| {
            mode(
                name,
                *value,
                *color_mode,
                speed_max.map(epomaker_speed),
                (*value != 0).then_some(brightness),
            )
        })
        .collect()
}

fn legacy_description(model: Model) -> ControllerDescription {
    ControllerDescription {
        name: model.detector_name().into(),
        vendor: model.vendor().into(),
        description: model.fallback_name().into(),
        device_type: DeviceType::Keyboard,
        modes: legacy_modes(),
        zone_names: vec!["Keyboard".into()],
        led_names: vec!["Keyboard LEDs".into()],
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
    struct Capture {
        reports: Vec<[u8; FEATURE_REPORT_LEN]>,
    }

    impl FeatureWriter<FEATURE_REPORT_LEN> for Capture {
        type Error = Infallible;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<FEATURE_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }

    struct Closed;

    impl FeatureWriter<FEATURE_REPORT_LEN> for Closed {
        type Error = std::io::Error;

        fn send_feature_report(
            &mut self,
            _report: &OutputReport<FEATURE_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            panic!("must not write")
        }
    }

    fn endpoint(
        vendor: u16,
        product: u16,
        interface: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"royuan-test"[..]),
            vendor,
            product,
            interface,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    fn native(product: u16, interface: i32) -> HidEndpointInfo {
        endpoint(VENDOR_ID, product, interface, 0x0000, 0x0000)
    }

    #[test]
    fn matcher_positives_and_negatives() {
        let akko = native(AKKO_B_SERIES_PID, AKKO_INTERFACE);
        let gk68 = native(SKYLOONG_GK68HE_PRO_PID, GK68HE_PRO_INTERFACE);
        let usb = native(EPOMAKER_TH80_PRO_USB_PID, LEGACY_INTERFACE);
        let dongle = native(EPOMAKER_TH80_PRO_DONGLE_PID, LEGACY_INTERFACE);
        let shark = native(ATTACKSHARK_K86_USB_PID, LEGACY_INTERFACE);

        assert!(matches(&akko));
        assert!(matches(&gk68));
        assert!(matches(&usb));
        assert!(matches(&dongle));
        assert!(matches(&shark));
        assert_eq!(match_model(&akko), Some(Model::Akko3068BPlus));
        assert_eq!(match_model(&gk68), Some(Model::SkyloongGk68HePro));
        assert_eq!(match_model(&usb), Some(Model::EpomakerTh80ProUsb));
        assert_eq!(match_model(&dongle), Some(Model::EpomakerTh80ProDongle));
        assert_eq!(match_model(&shark), Some(Model::AttackSharkK86Usb));

        let akko_any_usage = endpoint(VENDOR_ID, AKKO_B_SERIES_PID, AKKO_INTERFACE, 0xFF00, 0x0001);
        assert!(matches(&akko_any_usage));

        assert!(!matches(&native(AKKO_B_SERIES_PID, LEGACY_INTERFACE)));
        assert!(!matches(&native(SKYLOONG_GK68HE_PRO_PID, AKKO_INTERFACE)));
        assert!(!matches(&native(EPOMAKER_TH80_PRO_USB_PID, AKKO_INTERFACE)));
        assert!(!matches(&endpoint(
            0x3152,
            AKKO_B_SERIES_PID,
            AKKO_INTERFACE,
            0,
            0
        )));
        assert!(!matches(&endpoint(VENDOR_ID, 0x4004, AKKO_INTERFACE, 0, 0)));
        assert_eq!(MATCHES.len(), 5);
        assert_eq!(Model::Akko3068BPlus.matcher(), AKKO_MATCH);
        assert_eq!(AKKO_MATCH.usage_page, None);
        assert_eq!(AKKO_MATCH.usage, None);
        assert_eq!(GK68HE_PRO_MATCH.interface_number, Some(2));
    }

    #[test]
    fn direct_packet_goldens() {
        let serialized = direct_report(Rgb8::new(0x11, 0x22, 0x33));
        let packet = DirectColor::new(&[Rgb8::new(0x11, 0x22, 0x33)]).unwrap();
        assert_eq!(packet.report().as_bytes(), serialized.as_bytes());
        assert_eq!(serialized.as_bytes().len(), FEATURE_REPORT_LEN);
        assert_eq!(
            &serialized.as_bytes()[..9],
            &[0x00, 0x0E, 0x11, 0x22, 0x33, 0x00, 0x00, 0x00, 0x8B]
        );
        assert!(serialized.as_bytes()[9..].iter().all(|byte| *byte == 0));

        let black = direct_report(Rgb8::BLACK);
        assert_eq!(
            &black.as_bytes()[..9],
            &[0x00, 0x0E, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xF1]
        );
    }

    #[test]
    fn invalid_color_count_rejected_before_write() {
        let error = apply_direct(&mut Closed, &[]).unwrap_err();
        assert!(matches!(
            error,
            Error::ColorCount(ColorCountError {
                expected: DIRECT_COLOR_COUNT,
                actual: 0
            })
        ));
        let error = apply_direct(&mut Closed, &[Rgb8::BLACK, Rgb8::new(1, 2, 3)]).unwrap_err();
        assert!(matches!(
            error,
            Error::ColorCount(ColorCountError {
                expected: DIRECT_COLOR_COUNT,
                actual: 2
            })
        ));
        assert!(DirectColor::new(&[]).is_err());
    }

    #[test]
    fn apply_direct_writes_serialized_report() {
        let mut writer = Capture::default();
        let color = [Rgb8::new(0x11, 0x22, 0x33)];
        apply_direct(&mut writer, &color).unwrap();
        assert_eq!(writer.reports.len(), 1);
        assert_eq!(
            writer.reports[0],
            *DirectColor::new(&color).unwrap().report().as_bytes()
        );
    }

    #[test]
    fn led_params_and_layout_match_native() {
        let akko = led_params_report(
            Model::Akko3068BPlus,
            LedParams {
                mode: AKKO_EFFECT_STATIC,
                speed: AKKO_SPEED_DEFAULT,
                brightness: AKKO_BRIGHTNESS_DEFAULT,
                option: Model::Akko3068BPlus.option_default(),
                dazzle: Model::Akko3068BPlus.dazzle_default(),
                color: Rgb8::new(1, 2, 3),
            },
        );
        assert_eq!(
            &akko.as_bytes()[..10],
            &[0x00, 0x07, 0x01, 0x04, 0x03, 0x08, 1, 2, 3, 0xE2]
        );

        let gk68_static = led_params_report(
            Model::SkyloongGk68HePro,
            LedParams {
                mode: GK68HE_PRO_EFFECT_ALWAYS_ON,
                speed: GK68HE_PRO_SPEED_DEFAULT,
                brightness: GK68HE_PRO_BRIGHTNESS_DEFAULT,
                option: GK68HE_PRO_OPTION_USER_COLOR,
                dazzle: 0,
                color: Rgb8::new(1, 2, 3),
            },
        );
        assert_eq!(
            &gk68_static.as_bytes()[..10],
            &[0x00, 0x07, 0x01, 0x02, 0x04, 0x07, 1, 2, 3, 0xE4]
        );

        let legacy = led_params_report(
            Model::EpomakerTh80ProUsb,
            LedParams {
                mode: EPOMAKER_MODE_ALWAYS_ON,
                speed: EPOMAKER_SPEED_DEFAULT,
                brightness: EPOMAKER_BRIGHTNESS_DEFAULT,
                option: EPOMAKER_OPTION_DEFAULT,
                dazzle: EPOMAKER_OPTION_DAZZLE_OFF,
                color: Rgb8::new(1, 2, 3),
            },
        );
        assert_eq!(
            &legacy.as_bytes()[..10],
            &[0x00, 0x07, 0x01, 0x04, 0x04, 0x07, 1, 2, 3, 0x02]
        );

        assert_eq!(GK68HE_PRO_LED_NAMES.len(), GK68HE_PRO_LED_COUNT);
        assert_eq!(GK68HE_PRO_LED_SLOTS.len(), GK68HE_PRO_LED_COUNT);
        assert_eq!(
            GK68HE_PRO_MATRIX_MAP
                .iter()
                .flatten()
                .filter(|cell| cell.is_some())
                .count(),
            GK68HE_PRO_LED_COUNT
        );
        assert_eq!(description(Model::Akko3068BPlus).modes.len(), 6);
        assert_eq!(description(Model::SkyloongGk68HePro).modes.len(), 24);
        assert_eq!(description(Model::EpomakerTh80ProUsb).modes.len(), 19);
        assert_eq!(FEATURE_REPORT_LEN, PAYLOAD_LEN + 1);
        assert!(Model::SkyloongGk68HePro.supports_direct_mode());
        assert!(!Model::Akko3068BPlus.supports_direct_mode());
    }
}
