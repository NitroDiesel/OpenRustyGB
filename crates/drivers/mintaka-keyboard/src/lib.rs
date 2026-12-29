#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    FeatureReader, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport,
};

pub const FEATURE_REPORT_LEN: usize = 65;
pub const DATA_LEN: usize = 64;
pub const LED_COUNT: usize = 62;
pub const SPEED_MIN: u8 = 0;
pub const SPEED_MAX: u8 = 15;
pub const BRIGHTNESS_MIN: u8 = 0;
pub const BRIGHTNESS_MAX: u8 = 15;
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x05AC,
    product_id: 0x0256,
    interface_number: Some(0),
    usage_page: Some(0x0001),
    usage: Some(0x0006),
};

pub const LED_SEQUENCE_POSITIONS: [usize; LED_COUNT] = [
    19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 103, 37, 38, 39, 40, 41, 42, 43, 44, 45,
    46, 47, 48, 49, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 108, 85, 73, 109, 74, 75, 76,
    77, 78, 79, 80, 81, 82, 83, 84, 91, 92, 93, 94, 95, 96, 97, 98,
];

pub const LED_NAMES: [&str; LED_COUNT] = [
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
    "Key: Quote",
    "Key: Open Question Mark",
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
    "Key: Tilde",
    "Key: +",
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
    "Key: Enye",
    "Key: [",
    "Key: ]",
    "Key: Enter",
    "Key: Left Shift",
    "Key: Angle Bracket",
    "Key: Z",
    "Key: X",
    "Key: C",
    "Key: V",
    "Key: B",
    "Key: N",
    "Key: M",
    "Key: ,",
    "Key: .",
    "Key: -",
    "Key: Right Shift",
    "Key: Left Control",
    "Key: Left Windows",
    "Key: Left Alt",
    "Key: Space",
    "Key: Right Alt",
    "Key: Menu",
    "Key: Right Control",
    "Key: Right Fn",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum MintakaMode {
    Custom = 0x00,
    Static = 0x01,
    KeystrokeLightUp = 0x02,
    KeystrokeDim = 0x03,
    Sparkle = 0x04,
    Rain = 0x05,
    RandomColors = 0x06,
    Breathing = 0x07,
    SpectrumCycle = 0x08,
    RingGradient = 0x09,
    VerticalGradient = 0x0A,
    HorizontalGradientWave = 0x0B,
    AroundEdges = 0x0C,
    KeystrokeHorizontalLines = 0x0D,
    KeystrokeTiltedLines = 0x0E,
    KeystrokeRipples = 0x0F,
    Sequence = 0x10,
    WaveLine = 0x11,
    TiltedLines = 0x12,
    BackAndForth = 0x13,
    Off = 0x80,
}

pub const ALL_MODES: [MintakaMode; 21] = [
    MintakaMode::Custom,
    MintakaMode::Static,
    MintakaMode::KeystrokeLightUp,
    MintakaMode::KeystrokeDim,
    MintakaMode::Sparkle,
    MintakaMode::Rain,
    MintakaMode::RandomColors,
    MintakaMode::Breathing,
    MintakaMode::SpectrumCycle,
    MintakaMode::RingGradient,
    MintakaMode::VerticalGradient,
    MintakaMode::HorizontalGradientWave,
    MintakaMode::AroundEdges,
    MintakaMode::KeystrokeHorizontalLines,
    MintakaMode::KeystrokeTiltedLines,
    MintakaMode::KeystrokeRipples,
    MintakaMode::Sequence,
    MintakaMode::WaveLine,
    MintakaMode::TiltedLines,
    MintakaMode::BackAndForth,
    MintakaMode::Off,
];

impl MintakaMode {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Custom => "Custom",
            Self::Static => "Static",
            Self::KeystrokeLightUp => "Keystroke light up",
            Self::KeystrokeDim => "Keystroke dim",
            Self::Sparkle => "Sparkle",
            Self::Rain => "Rain",
            Self::RandomColors => "Random colors",
            Self::Breathing => "Breathing",
            Self::SpectrumCycle => "Spectrum cycle",
            Self::RingGradient => "Ring gradient",
            Self::VerticalGradient => "Vertical gradient",
            Self::HorizontalGradientWave => "Horizontal gradient / Rainbow wave",
            Self::AroundEdges => "Around edges",
            Self::KeystrokeHorizontalLines => "Keystroke horizontal lines",
            Self::KeystrokeTiltedLines => "Keystroke tilted lines",
            Self::KeystrokeRipples => "Keystroke ripples",
            Self::Sequence => "Sequence",
            Self::WaveLine => "Wave line",
            Self::TiltedLines => "Tilted lines",
            Self::BackAndForth => "Back and forth",
            Self::Off => "Off",
        }
    }
    #[must_use]
    pub const fn has_speed(self) -> bool {
        !matches!(self, Self::Custom | Self::Static | Self::Off)
    }
    #[must_use]
    pub const fn has_color(self) -> bool {
        !matches!(
            self,
            Self::Custom | Self::RandomColors | Self::SpectrumCycle | Self::Off
        )
    }
    #[must_use]
    pub const fn supports_random(self) -> bool {
        !matches!(self, Self::Custom | Self::Off)
    }
    #[must_use]
    pub const fn has_direction(self) -> bool {
        matches!(
            self,
            Self::VerticalGradient
                | Self::HorizontalGradientWave
                | Self::Sequence
                | Self::BackAndForth
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeState {
    pub mode: MintakaMode,
    pub color: Rgb8,
    pub random: bool,
    pub brightness: u8,
    pub speed: u8,
    pub direction: u8,
}

impl ModeState {
    #[must_use]
    pub const fn defaults(mode: MintakaMode) -> Self {
        Self {
            mode,
            color: Rgb8::BLACK,
            random: false,
            brightness: BRIGHTNESS_MAX,
            speed: SPEED_MIN,
            direction: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum InvalidSettings {
    ColorCount(usize),
    Brightness(u8),
    Speed(u8),
    Direction(u8),
    ModeSet,
}
impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(n) => {
                write!(f, "Mintaka requires exactly {LED_COUNT} colors, got {n}")
            }
            Self::Brightness(v) => write!(
                f,
                "Mintaka brightness must be {BRIGHTNESS_MIN}..={BRIGHTNESS_MAX}, got {v}"
            ),
            Self::Speed(v) => write!(
                f,
                "Mintaka speed must be {SPEED_MIN}..={SPEED_MAX}, got {v}"
            ),
            Self::Direction(v) => write!(f, "Mintaka direction must be 0..=3, got {v}"),
            Self::ModeSet => {
                f.write_str("Mintaka mode state array must contain native modes in native order")
            }
        }
    }
}
impl std::error::Error for InvalidSettings {}

#[derive(Debug)]
pub enum ApplyError<E> {
    Invalid(InvalidSettings),
    Transport(E),
}
impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(e) => e.fmt(f),
            Self::Transport(e) => write!(f, "Mintaka HID transport failed: {e}"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

fn feature(data: [u8; DATA_LEN]) -> OutputReport<FEATURE_REPORT_LEN> {
    let mut out = [0u8; FEATURE_REPORT_LEN];
    out[1..].copy_from_slice(&data);
    OutputReport::from_array(out)
}
fn command(cmd: u8) -> OutputReport<FEATURE_REPORT_LEN> {
    let mut d = [0u8; DATA_LEN];
    d[0] = 0x04;
    d[1] = cmd;
    feature(d)
}

#[derive(Debug)]
pub struct Transaction {
    reports: Vec<OutputReport<FEATURE_REPORT_LEN>>,
    ack_after: Vec<usize>,
}
impl Transaction {
    /// Builds the exact native feature-report transaction.
    ///
    /// # Errors
    /// Returns an error for invalid mode settings, wrong native mode ordering, or a color-count mismatch.
    pub fn new(
        states: &[ModeState; 21],
        active: usize,
        colors: &[Rgb8],
    ) -> Result<Self, InvalidSettings> {
        if active >= states.len() || states.iter().zip(ALL_MODES).any(|(s, m)| s.mode != m) {
            return Err(InvalidSettings::ModeSet);
        }
        if colors.len() != LED_COUNT {
            return Err(InvalidSettings::ColorCount(colors.len()));
        }
        for s in states {
            if s.brightness > 15 {
                return Err(InvalidSettings::Brightness(s.brightness));
            }
            if s.mode.has_speed() && s.speed > 15 {
                return Err(InvalidSettings::Speed(s.speed));
            }
            if s.mode.has_direction() && s.direction > 3 {
                return Err(InvalidSettings::Direction(s.direction));
            }
        }
        let mut reports = Vec::with_capacity(22);
        let mut ack_after = Vec::with_capacity(3);
        reports.push(command(if states[active].mode == MintakaMode::Custom {
            0x18
        } else {
            0x19
        }));
        ack_after.push(0);
        let mut start = [0u8; DATA_LEN];
        start[0] = 0x04;
        start[1] = 0x13;
        start[8] = 0x12;
        reports.push(feature(start));
        ack_after.push(1);
        let mut selected = [0u8; 16];
        for page in 0..5 {
            let mut data = [0u8; DATA_LEN];
            for j in 0..4 {
                let idx = 1 + j + page * 4;
                let s = states[idx];
                let off = j * 16;
                data[off] = s.mode as u8;
                if s.mode.has_color() {
                    data[off + 1] = s.color.r;
                    data[off + 2] = s.color.g;
                    data[off + 3] = s.color.b;
                }
                data[off + 8] = u8::from(s.random);
                data[off + 9] = s.brightness;
                data[off + 10] = s.speed;
                data[off + 11] = s.direction;
                data[off + 14] = 0xAA;
                data[off + 15] = 0x55;
                if s.mode == states[active].mode
                    || (s.mode == MintakaMode::Off && states[active].mode == MintakaMode::Custom)
                {
                    data[off + 9] = states[active].brightness;
                    selected.copy_from_slice(&data[off..off + 16]);
                }
            }
            reports.push(feature(data));
        }
        for _ in 0..3 {
            reports.push(feature([0; DATA_LEN]));
        }
        let mut color_buf = [0u8; 576];
        for chunk in color_buf.as_chunks_mut::<4>().0 {
            chunk[0] = 0x80;
        }
        for (color, pos) in colors.iter().zip(LED_SEQUENCE_POSITIONS) {
            let o = pos * 4;
            color_buf[o + 1] = color.r;
            color_buf[o + 2] = color.g;
            color_buf[o + 3] = color.b;
        }
        for p in 0..9 {
            let mut data = [0u8; DATA_LEN];
            data.copy_from_slice(&color_buf[p * 64..(p + 1) * 64]);
            reports.push(feature(data));
        }
        let mut final_page = [0u8; DATA_LEN];
        final_page[..16].copy_from_slice(&selected);
        reports.push(feature(final_page));
        reports.push(command(0x02));
        ack_after.push(reports.len() - 1);
        reports.push(command(0xF0));
        Ok(Self { reports, ack_after })
    }
    #[must_use]
    pub fn reports(&self) -> &[OutputReport<FEATURE_REPORT_LEN>] {
        &self.reports
    }
    /// Applies all native feature reports with original 10 ms pacing and three feature-read acknowledgements.
    ///
    /// # Errors
    /// Returns the first HID feature-write/read transport error.
    pub fn apply<T, E>(&self, io: &mut T) -> Result<(), ApplyError<E>>
    where
        T: FeatureWriter<FEATURE_REPORT_LEN, Error = E>
            + FeatureReader<FEATURE_REPORT_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        for (i, r) in self.reports.iter().enumerate() {
            io.send_feature_report(r).map_err(ApplyError::Transport)?;
            thread::sleep(Duration::from_millis(10));
            if self.ack_after.contains(&i) {
                let mut ack = [0u8; FEATURE_REPORT_LEN];
                io.get_feature_report(&mut ack)
                    .map_err(ApplyError::Transport)?;
                thread::sleep(Duration::from_millis(10));
            }
        }
        Ok(())
    }
}

#[must_use]
pub fn description(name: &str) -> ControllerDescription {
    let modes = ALL_MODES
        .iter()
        .map(|m| ModeDescription {
            name: m.name().into(),
            value: u32::from(*m as u8),
            color_mode: if *m == MintakaMode::Custom {
                ModeColorMode::PerLed
            } else if m.has_color() {
                ModeColorMode::ModeSpecific
            } else {
                ModeColorMode::None
            },
            speed: m.has_speed().then_some(SpeedRange {
                min: 0,
                max: 15,
                current: 0,
            }),
            brightness: (!matches!(m, MintakaMode::Off)).then_some(BrightnessRange {
                min: 0,
                max: 15,
                current: 15,
            }),
        })
        .collect();
    ControllerDescription {
        name: name.into(),
        vendor: "VSG".into(),
        description: name.into(),
        device_type: DeviceType::Keyboard,
        modes,
        zone_names: vec!["Keyboard".into()],
        led_names: LED_NAMES.iter().map(ToString::to_string).collect(),
        capabilities: ControllerCapabilities::EFFECTS
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_matcher() {
        let e = HidEndpointInfo::new(
            std::sync::Arc::<[u8]>::from(&b"x"[..]),
            0x05AC,
            0x0256,
            0,
            1,
            6,
            None,
            None,
            None,
        );
        assert!(matches(&e));
        let mut bad = e.clone();
        bad.interface_number = 1;
        assert!(!matches(&bad));
    }
    #[test]
    fn sequence_matches_pinned_layout() {
        assert_eq!(LED_SEQUENCE_POSITIONS.len(), 62);
        assert_eq!(LED_SEQUENCE_POSITIONS[0], 19);
        assert_eq!(LED_SEQUENCE_POSITIONS[13], 103);
        assert_eq!(LED_SEQUENCE_POSITIONS[39], 108);
        assert_eq!(LED_SEQUENCE_POSITIONS[42], 109);
        assert_eq!(LED_SEQUENCE_POSITIONS[61], 98);
    }
    #[test]
    fn transaction_shape_and_commands() {
        let states = ALL_MODES.map(ModeState::defaults);
        let tx = Transaction::new(&states, 0, &[Rgb8::new(1, 2, 3); LED_COUNT]).unwrap();
        assert_eq!(tx.reports().len(), 22);
        assert_eq!(&tx.reports()[0].as_bytes()[1..3], &[0x04, 0x18]);
        assert_eq!(&tx.reports()[1].as_bytes()[1..3], &[0x04, 0x13]);
        assert_eq!(tx.reports()[1].as_bytes()[9], 0x12);
        assert_eq!(&tx.reports()[21].as_bytes()[1..3], &[0x04, 0xF0]);
    }
    #[test]
    fn effect_page_has_native_checks() {
        let states = ALL_MODES.map(ModeState::defaults);
        let tx = Transaction::new(&states, 1, &[Rgb8::BLACK; LED_COUNT]).unwrap();
        let p = tx.reports()[2].as_bytes();
        assert_eq!(p[1], MintakaMode::Static as u8);
        assert_eq!(p[15], 0xAA);
        assert_eq!(p[16], 0x55);
    }
    #[test]
    fn custom_colors_land_at_native_positions() {
        let states = ALL_MODES.map(ModeState::defaults);
        let mut colors = [Rgb8::BLACK; LED_COUNT];
        colors[0] = Rgb8::new(1, 2, 3);
        let tx = Transaction::new(&states, 0, &colors).unwrap();
        let absolute = LED_SEQUENCE_POSITIONS[0] * 4;
        let page = 10 + absolute / 64;
        let inner = absolute % 64;
        let r = tx.reports()[page].as_bytes();
        assert_eq!(&r[1 + inner..1 + inner + 4], &[0x80, 1, 2, 3]);
    }
    #[test]
    fn description_preserves_native_model() {
        let d = description("VSG Mintaka");
        assert_eq!(d.vendor, "VSG");
        assert_eq!(d.modes.len(), 21);
        assert_eq!(d.led_names.len(), 62);
        assert!(d.modes.iter().any(|m| m.value == 0x80 && m.name == "Off"));
    }
}
