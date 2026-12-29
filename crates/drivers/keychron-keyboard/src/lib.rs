#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactHidMatch, FeatureReader, FeatureWriter, HidEndpointInfo, OutputReport,
};

pub const MATCH: ExactHidMatch = ExactHidMatch {
    vendor_id: 0x05AC,
    product_id: 0x024F,
    interface_number: 0,
    usage_page: 0x0001,
    usage: 0x0006,
};
pub const REPORT_LEN: usize = 65;
pub const PACKET_DATA_LEN: usize = 64;
pub const LED_COUNT: usize = 84;
pub const MATRIX_WIDTH: usize = 16;
pub const MATRIX_HEIGHT: usize = 6;
pub const POST_IO_DELAY_MS: u64 = 10;

const REPORT_ID: u8 = 0;
const PACKET_HEADER: u8 = 0x04;
const COMMUNICATION_END_COMMAND: u8 = 0x02;
const WRITE_LED_SPECIAL_EFFECT_AREA_COMMAND: u8 = 0x13;
const TURN_ON_CUSTOMIZATION_COMMAND: u8 = 0x18;
const TURN_OFF_CUSTOMIZATION_COMMAND: u8 = 0x19;
const LED_EFFECT_START_COMMAND: u8 = 0xF0;
const LED_SPECIAL_EFFECT_PACKETS: u8 = 0x12;
const CHECK_L: u8 = 0xAA;
const CHECK_H: u8 = 0x55;

pub const LED_SEQUENCE_POSITIONS: [usize; LED_COUNT] = [
    143, 18, 34, 50, 66, 81, 2, 19, 82, 3, 20, 35, 51, 67, 83, 4, 21, 36, 52, 68, 5, 22, 37, 53,
    69, 6, 23, 38, 54, 70, 7, 24, 39, 55, 71, 84, 8, 25, 40, 56, 72, 9, 26, 41, 57, 73, 10, 27, 42,
    58, 74, 11, 28, 43, 59, 75, 85, 12, 29, 44, 60, 76, 86, 13, 30, 45, 61, 77, 87, 14, 31, 46, 88,
    15, 47, 63, 78, 89, 16, 32, 48, 64, 79, 90,
];

pub const LED_NAMES: [&str; LED_COUNT] = [
    "Key: Escape",
    "Key: `",
    "Key: Tab",
    "Key: Caps Lock",
    "Key: Left Shift",
    "Key: Left Control",
    "Key: F1",
    "Key: 1",
    "Key: Left Windows",
    "Key: F2",
    "Key: 2",
    "Key: Q",
    "Key: A",
    "Key: Z",
    "Key: Left Alt",
    "Key: F3",
    "Key: 3",
    "Key: W",
    "Key: S",
    "Key: X",
    "Key: F4",
    "Key: 4",
    "Key: E",
    "Key: D",
    "Key: C",
    "Key: F5",
    "Key: 5",
    "Key: R",
    "Key: F",
    "Key: V",
    "Key: F6",
    "Key: 6",
    "Key: T",
    "Key: G",
    "Key: B",
    "Key: Space",
    "Key: F7",
    "Key: 7",
    "Key: Y",
    "Key: H",
    "Key: N",
    "Key: F8",
    "Key: 8",
    "Key: U",
    "Key: J",
    "Key: M",
    "Key: F9",
    "Key: 9",
    "Key: I",
    "Key: K",
    "Key: ,",
    "Key: F10",
    "Key: 0",
    "Key: O",
    "Key: L",
    "Key: .",
    "Key: Right Alt",
    "Key: F11",
    "Key: -",
    "Key: P",
    "Key: ;",
    "Key: /",
    "Key: Right Fn",
    "Key: F12",
    "Key: +",
    "Key: [",
    "Key: '",
    "Key: Left Shift",
    "Key: Right Control",
    "Key: Print Screen",
    "Key: Backspace",
    "Key: ]",
    "Key: Left Arrow",
    "Key: Delete",
    "Key: \\ (ANSI)",
    "Key: Enter",
    "Key: Up Arrow",
    "Key: Down Arrow",
    "Key: Light",
    "Key: Page Up",
    "Key: Page Down",
    "Key: Home",
    "Key: End",
    "Key: Right Arrow",
];

pub const MATRIX_MAP: [[Option<usize>; MATRIX_WIDTH]; MATRIX_HEIGHT] = [
    [
        Some(0),
        Some(6),
        Some(9),
        Some(15),
        Some(20),
        Some(25),
        Some(30),
        Some(36),
        Some(41),
        Some(46),
        Some(51),
        Some(57),
        Some(63),
        Some(69),
        Some(73),
        Some(78),
    ],
    [
        Some(1),
        Some(7),
        Some(10),
        Some(16),
        Some(21),
        Some(26),
        Some(31),
        Some(37),
        Some(42),
        Some(47),
        Some(52),
        Some(58),
        Some(64),
        Some(70),
        None,
        Some(79),
    ],
    [
        Some(2),
        None,
        Some(11),
        Some(17),
        Some(22),
        Some(27),
        Some(32),
        Some(38),
        Some(43),
        Some(48),
        Some(53),
        Some(59),
        Some(65),
        Some(71),
        Some(74),
        Some(80),
    ],
    [
        Some(3),
        None,
        Some(12),
        Some(18),
        Some(23),
        Some(28),
        Some(33),
        Some(39),
        Some(44),
        Some(49),
        Some(54),
        Some(60),
        Some(66),
        None,
        Some(75),
        Some(81),
    ],
    [
        Some(4),
        None,
        Some(13),
        Some(19),
        Some(24),
        Some(29),
        Some(34),
        Some(40),
        Some(45),
        Some(50),
        Some(55),
        Some(61),
        Some(67),
        None,
        Some(76),
        Some(82),
    ],
    [
        Some(5),
        Some(8),
        Some(14),
        None,
        None,
        None,
        Some(35),
        None,
        None,
        None,
        Some(56),
        Some(62),
        Some(68),
        Some(72),
        Some(77),
        Some(83),
    ],
];

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeychronMode {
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeState {
    pub mode: KeychronMode,
    pub color: Option<Rgb8>,
    pub random: bool,
    pub brightness: u8,
    pub speed: u8,
    pub direction: u8,
}

#[derive(Debug)]
pub enum Error<E> {
    Transport(E),
    InvalidBrightness(u8),
    InvalidSpeed(u8),
    InvalidColorCount(usize),
}
impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "Keychron HID transport failed: {e}"),
            Self::InvalidBrightness(v) => write!(f, "Keychron brightness {v} outside 0..=15"),
            Self::InvalidSpeed(v) => write!(f, "Keychron speed {v} outside 0..=15"),
            Self::InvalidColorCount(n) => write!(
                f,
                "Keychron custom mode requires {LED_COUNT} colors, got {n}"
            ),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for Error<E> {}

fn report(data: [u8; PACKET_DATA_LEN]) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0; REPORT_LEN];
    bytes[0] = REPORT_ID;
    bytes[1..].copy_from_slice(&data);
    OutputReport::from_array(bytes)
}

fn command(command: u8, packet_count: Option<u8>) -> [u8; PACKET_DATA_LEN] {
    let mut data = [0; PACKET_DATA_LEN];
    data[0] = PACKET_HEADER;
    data[1] = command;
    if let Some(n) = packet_count {
        data[8] = n;
    }
    data
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Transaction {
    writes: Vec<OutputReport<REPORT_LEN>>,
    read_after: Vec<usize>,
}
impl Transaction {
    /// Builds the exact native Keychron effect/customization transaction.
    /// # Errors
    /// Rejects brightness/speed outside 0..=15 or a custom color count other than 84.
    pub fn new(
        active: ModeState,
        colors: &[Rgb8],
    ) -> Result<Self, Error<std::convert::Infallible>> {
        if active.brightness > 15 {
            return Err(Error::InvalidBrightness(active.brightness));
        }
        if active.speed > 15 {
            return Err(Error::InvalidSpeed(active.speed));
        }
        if active.mode == KeychronMode::Custom && colors.len() != LED_COUNT {
            return Err(Error::InvalidColorCount(colors.len()));
        }
        let mut writes = Vec::with_capacity(22);
        let mut read_after = Vec::with_capacity(3);
        writes.push(report(command(
            if active.mode == KeychronMode::Custom {
                TURN_ON_CUSTOMIZATION_COMMAND
            } else {
                TURN_OFF_CUSTOMIZATION_COMMAND
            },
            None,
        )));
        read_after.push(writes.len() - 1);
        writes.push(report(command(
            WRITE_LED_SPECIAL_EFFECT_AREA_COMMAND,
            Some(LED_SPECIAL_EFFECT_PACKETS),
        )));
        read_after.push(writes.len() - 1);

        let modes = all_mode_states(active);
        let mut selected = [0u8; 16];
        for page in 0..5 {
            let mut data = [0u8; 64];
            for j in 0..4 {
                let m = modes[1 + j + page * 4];
                let o = j * 16;
                data[o] = m.mode as u8;
                if let Some(c) = m.color {
                    data[o + 1] = c.r;
                    data[o + 2] = c.g;
                    data[o + 3] = c.b;
                }
                data[o + 8] = u8::from(m.random);
                data[o + 9] = m.brightness;
                data[o + 10] = m.speed;
                data[o + 11] = m.direction;
                data[o + 14] = CHECK_L;
                data[o + 15] = CHECK_H;
                if m.mode == active.mode
                    || (m.mode == KeychronMode::Off && active.mode == KeychronMode::Custom)
                {
                    data[o + 9] = active.brightness;
                    selected.copy_from_slice(&data[o..o + 16]);
                }
            }
            writes.push(report(data));
        }
        for _ in 0..3 {
            writes.push(report([0; 64]));
        }
        let mut color_buf = [0u8; 576];
        for chunk in color_buf.as_chunks_mut::<4>().0 {
            chunk[0] = 0x80;
        }
        for (i, c) in colors.iter().enumerate() {
            let o = LED_SEQUENCE_POSITIONS[i] * 4;
            color_buf[o + 1] = c.r;
            color_buf[o + 2] = c.g;
            color_buf[o + 3] = c.b;
        }
        for page in 0..9 {
            let mut data = [0; 64];
            data.copy_from_slice(&color_buf[page * 64..(page + 1) * 64]);
            writes.push(report(data));
        }
        let mut data = [0; 64];
        data[..16].copy_from_slice(&selected);
        writes.push(report(data));
        writes.push(report(command(COMMUNICATION_END_COMMAND, None)));
        read_after.push(writes.len() - 1);
        writes.push(report(command(LED_EFFECT_START_COMMAND, None)));
        Ok(Self { writes, read_after })
    }
    #[must_use]
    pub fn writes(&self) -> &[OutputReport<REPORT_LEN>] {
        &self.writes
    }
    /// Applies native feature-write/read lifecycle with 10 ms pacing after every I/O.
    /// # Errors
    /// Returns HID transport failures.
    pub fn apply<T>(&self, io: &mut T) -> Result<(), Error<<T as FeatureWriter<REPORT_LEN>>::Error>>
    where
        T: FeatureWriter<REPORT_LEN>
            + FeatureReader<REPORT_LEN, Error = <T as FeatureWriter<REPORT_LEN>>::Error>,
    {
        for (idx, w) in self.writes.iter().enumerate() {
            io.send_feature_report(w).map_err(Error::Transport)?;
            thread::sleep(Duration::from_millis(POST_IO_DELAY_MS));
            if self.read_after.contains(&idx) {
                let mut buf = [0u8; REPORT_LEN];
                buf[0] = REPORT_ID;
                let _ = io.get_feature_report(&mut buf).map_err(Error::Transport)?;
                thread::sleep(Duration::from_millis(POST_IO_DELAY_MS));
            }
        }
        Ok(())
    }
}

fn all_mode_states(active: ModeState) -> [ModeState; 21] {
    let defaults = |mode| ModeState {
        mode,
        color: None,
        random: false,
        brightness: 15,
        speed: 0,
        direction: 0,
    };
    let mut a = [
        defaults(KeychronMode::Custom),
        defaults(KeychronMode::Static),
        defaults(KeychronMode::KeystrokeLightUp),
        defaults(KeychronMode::KeystrokeDim),
        defaults(KeychronMode::Sparkle),
        defaults(KeychronMode::Rain),
        defaults(KeychronMode::RandomColors),
        defaults(KeychronMode::Breathing),
        defaults(KeychronMode::SpectrumCycle),
        defaults(KeychronMode::RingGradient),
        defaults(KeychronMode::VerticalGradient),
        defaults(KeychronMode::HorizontalGradientWave),
        defaults(KeychronMode::AroundEdges),
        defaults(KeychronMode::KeystrokeHorizontalLines),
        defaults(KeychronMode::KeystrokeTiltedLines),
        defaults(KeychronMode::KeystrokeRipples),
        defaults(KeychronMode::Sequence),
        defaults(KeychronMode::WaveLine),
        defaults(KeychronMode::TiltedLines),
        defaults(KeychronMode::BackAndForth),
        defaults(KeychronMode::Off),
    ];
    for m in &mut a {
        if m.mode == active.mode {
            *m = active;
        }
    }
    a
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn description(name: &str) -> ControllerDescription {
    let speed = || {
        Some(SpeedRange {
            min: 0,
            max: 15,
            current: 0,
        })
    };
    let brightness = || {
        Some(BrightnessRange {
            min: 0,
            max: 15,
            current: 15,
        })
    };
    let names = [
        "Custom",
        "Static",
        "Keystroke light up",
        "Keystroke dim",
        "Sparkle",
        "Rain",
        "Random colors",
        "Breathing",
        "Spectrum cycle",
        "Ring gradient",
        "Vertical gradient",
        "Horizontal gradient / Rainbow wave",
        "Around edges",
        "Keystroke horizontal lines",
        "Keystroke tilted lines",
        "Keystroke ripples",
        "Sequence",
        "Wave line",
        "Tilted lines",
        "Back and forth",
        "Off",
    ];
    let values = [
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 128,
    ];
    let modes = names
        .into_iter()
        .zip(values)
        .map(|(n, v)| ModeDescription {
            name: n.into(),
            value: v,
            color_mode: if v == 0 {
                ModeColorMode::PerLed
            } else if matches!(v, 6 | 8 | 128) {
                ModeColorMode::None
            } else {
                ModeColorMode::ModeSpecific
            },
            speed: if matches!(v, 0 | 1 | 128) {
                None
            } else {
                speed()
            },
            brightness: if v == 128 { None } else { brightness() },
        })
        .collect();
    ControllerDescription {
        name: name.into(),
        vendor: "Keychron".into(),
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
    fn matcher_exact() {
        let e = HidEndpointInfo::new(
            std::sync::Arc::from(&b"x"[..]),
            0x05AC,
            0x024F,
            0,
            1,
            6,
            None,
            None,
            None,
        );
        assert!(matches(&e));
    }
    #[test]
    fn topology() {
        assert_eq!(
            MATRIX_MAP.iter().flatten().filter(|x| x.is_some()).count(),
            LED_COUNT
        );
        assert_eq!(LED_SEQUENCE_POSITIONS.len(), LED_COUNT);
    }
    #[test]
    fn transaction_shape() {
        let active = ModeState {
            mode: KeychronMode::Static,
            color: Some(Rgb8::new(1, 2, 3)),
            random: false,
            brightness: 15,
            speed: 0,
            direction: 0,
        };
        let t = Transaction::new(active, &[]).unwrap();
        assert_eq!(t.writes.len(), 22);
        assert_eq!(
            &t.writes[0].as_bytes()[1..3],
            &[4, TURN_OFF_CUSTOMIZATION_COMMAND]
        );
        assert_eq!(t.writes[1].as_bytes()[9], 0x12);
        assert_eq!(&t.writes[2].as_bytes()[1..5], &[1, 1, 2, 3]);
        assert_eq!(t.writes[21].as_bytes()[2], LED_EFFECT_START_COMMAND);
    }
    #[test]
    fn custom_maps_colors_to_native_slots() {
        let c = vec![Rgb8::new(10, 20, 30); LED_COUNT];
        let active = ModeState {
            mode: KeychronMode::Custom,
            color: None,
            random: false,
            brightness: 7,
            speed: 0,
            direction: 0,
        };
        let t = Transaction::new(active, &c).unwrap();
        assert_eq!(t.writes[0].as_bytes()[2], TURN_ON_CUSTOMIZATION_COMMAND);
        let slot = LED_SEQUENCE_POSITIONS[0] * 4;
        let page = slot / 64;
        let off = slot % 64;
        assert_eq!(
            &t.writes[10 + page].as_bytes()[1 + off..1 + off + 4],
            &[0x80, 10, 20, 30]
        );
    }
    #[test]
    fn bounds() {
        let a = ModeState {
            mode: KeychronMode::Custom,
            color: None,
            random: false,
            brightness: 16,
            speed: 0,
            direction: 0,
        };
        assert!(matches!(
            Transaction::new(a, &[]),
            Err(Error::InvalidBrightness(16))
        ));
    }
}
