#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, TimedInputReader,
    write_exact,
};

pub const REPORT_LEN: usize = 64;
pub const TKL_LED_COUNT: usize = 87;
pub const FULL_LED_COUNT: usize = 104;
pub const INFO_COMMAND: u8 = 0x0D;
pub const INFO_RETRIES: usize = 10;
pub const INFO_TIMEOUT_MS: i32 = 150;
pub const POST_WRITE_DELAY_MS: u64 = 10;
pub const SPEED_MIN: u8 = 0;
pub const SPEED_MAX: u8 = 4;
pub const BRIGHTNESS_MIN: u8 = 0;
pub const BRIGHTNESS_MAX: u8 = 4;

pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x0416,
    product_id: 0xB23C,
    interface_number: None,
    usage_page: Some(0xFF1B),
    usage: Some(0x91),
};

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WinbondModel {
    Tkl,
    Full,
    FullFallback,
}

impl WinbondModel {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Tkl => "Winbond Gaming Keyboard TKL",
            Self::Full | Self::FullFallback => "Winbond Gaming Keyboard",
        }
    }

    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::Tkl => TKL_LED_COUNT,
            Self::Full | Self::FullFallback => FULL_LED_COUNT,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceInfo {
    pub model: WinbondModel,
    pub version: String,
    pub raw: Option<String>,
}

impl Default for DeviceInfo {
    fn default() -> Self {
        Self {
            model: WinbondModel::FullFallback,
            version: String::new(),
            raw: None,
        }
    }
}

fn parse_info_reply(reply: &[u8; REPORT_LEN]) -> Option<DeviceInfo> {
    if reply[0] != 0x01 || reply[1] != INFO_COMMAND {
        return None;
    }
    let start = reply[2..]
        .iter()
        .position(|byte| *byte > b' ')
        .map(|index| index + 2)?;
    let end = reply[start..]
        .iter()
        .position(|byte| *byte == 0)
        .map_or(REPORT_LEN, |index| start + index);
    if start == end {
        return None;
    }
    let raw = String::from_utf8_lossy(&reply[start..end]).into_owned();
    let model = if raw.contains("PCMK TKL") || raw.contains("GK8110") {
        WinbondModel::Tkl
    } else {
        WinbondModel::FullFallback
    };
    let version = raw
        .rfind('V')
        .map_or_else(String::new, |index| raw[index..].to_owned());
    Some(DeviceInfo {
        model,
        version,
        raw: Some(raw),
    })
}

/// Performs the native model/firmware query used during controller construction.
/// Unanswered or unrecognised devices retain the native TKL fallback.
///
/// # Errors
/// Returns an output or timed-input transport error.
pub fn query_device_info<W>(
    io: &mut W,
) -> Result<DeviceInfo, QueryError<<W as OutputWriter<REPORT_LEN>>::Error>>
where
    W: OutputWriter<REPORT_LEN>
        + TimedInputReader<REPORT_LEN, Error = <W as OutputWriter<REPORT_LEN>>::Error>,
{
    let request = OutputReport::from_array({
        let mut bytes = [0; REPORT_LEN];
        bytes[0] = 0x01;
        bytes[1] = INFO_COMMAND;
        bytes
    });
    write_exact(io, &request).map_err(QueryError::Write)?;
    for _ in 0..INFO_RETRIES {
        let mut reply = [0; REPORT_LEN];
        let size = io
            .read_input_timeout(&mut reply, INFO_TIMEOUT_MS)
            .map_err(QueryError::Read)?;
        if size == 0 {
            continue;
        }
        if let Some(info) = parse_info_reply(&reply) {
            return Ok(info);
        }
    }
    Ok(DeviceInfo::default())
}

#[derive(Debug)]
pub enum QueryError<E> {
    Write(ExactWriteError<E>),
    Read(E),
}

impl<E: fmt::Display> fmt::Display for QueryError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Write(error) => write!(f, "Winbond info request failed: {error}"),
            Self::Read(error) => write!(f, "Winbond info read failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for QueryError<E> {}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WinbondMode {
    Static = 0x00,
    Breathing = 0x01,
    Wave = 0x02,
    Neon = 0x03,
    Snake = 0x05,
    Reactive = 0x06,
    Aurora = 0x07,
    Ripple = 0x08,
    Direct = 0x0A,
}

impl WinbondMode {
    #[must_use]
    pub const fn uses_speed(self) -> bool {
        !matches!(self, Self::Static | Self::Direct)
    }

    #[must_use]
    pub const fn uses_two_colors(self) -> bool {
        !matches!(self, Self::Static | Self::Direct)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
    Horizontal,
    Vertical,
}

fn direction_value(mode: WinbondMode, direction: Direction) -> u8 {
    match mode {
        WinbondMode::Wave => match direction {
            Direction::Left => 1,
            Direction::Right => 0,
            Direction::Up => 2,
            Direction::Down => 3,
            Direction::Horizontal => 4,
            Direction::Vertical => 5,
        },
        WinbondMode::Snake => u8::from(direction != Direction::Down) + 6,
        WinbondMode::Aurora => {
            if direction == Direction::Horizontal {
                4
            } else {
                5
            }
        }
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModeColors {
    Fixed { foreground: Rgb8, background: Rgb8 },
    Random { foreground: Rgb8 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Brightness(u8),
    Speed(u8),
    DirectColorCount { expected: usize, actual: usize },
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(value) => write!(f, "brightness must be 0..=4, got {value}"),
            Self::Speed(value) => write!(f, "speed must be 0..=4, got {value}"),
            Self::DirectColorCount { expected, actual } => write!(
                f,
                "Winbond Direct requires exactly {expected} colors for this model, got {actual}"
            ),
        }
    }
}

impl std::error::Error for InvalidSettings {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModeTransaction(OutputReport<REPORT_LEN>);

impl ModeTransaction {
    /// Builds the native 64-byte mode report.
    ///
    /// # Errors
    /// Rejects brightness or speed outside the upstream 0..=4 ranges.
    pub fn new(
        mode: WinbondMode,
        brightness: u8,
        speed: u8,
        direction: Direction,
        colors: ModeColors,
    ) -> Result<Self, InvalidSettings> {
        if brightness > BRIGHTNESS_MAX {
            return Err(InvalidSettings::Brightness(brightness));
        }
        if mode.uses_speed() && speed > SPEED_MAX {
            return Err(InvalidSettings::Speed(speed));
        }
        let mut bytes = [0; REPORT_LEN];
        bytes[0] = 0x01;
        bytes[1] = 0x07;
        bytes[5] = 0x0E;
        bytes[6] = mode as u8;
        bytes[7] = brightness;
        bytes[8] = speed;
        let (foreground, background, random) = match colors {
            ModeColors::Fixed {
                foreground,
                background,
            } => (foreground, background, false),
            ModeColors::Random { foreground } => (foreground, Rgb8::BLACK, true),
        };
        bytes[9..12].copy_from_slice(&[foreground.r, foreground.g, foreground.b]);
        if mode.uses_two_colors() && !random {
            bytes[12..15].copy_from_slice(&[background.r, background.g, background.b]);
        }
        bytes[15] = direction_value(mode, direction);
        bytes[16] = u8::from(random);
        Ok(Self(OutputReport::from_array(bytes)))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<REPORT_LEN> {
        &self.0
    }

    /// Sends the mode report and preserves the native 10 ms post-write delay.
    ///
    /// # Errors
    /// Returns an output transport or short-write error.
    pub fn apply<W: OutputWriter<REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        write_exact(writer, &self.0)?;
        thread::sleep(Duration::from_millis(POST_WRITE_DELAY_MS));
        Ok(())
    }
}

const TKL_LED_OFFSETS: [usize; TKL_LED_COUNT] = [
    7, 13, 16, 19, 22, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58, 83, 86, 89, 92, 95, 98, 101,
    104, 107, 110, 113, 116, 119, 135, 138, 141, 144, 159, 162, 165, 168, 171, 174, 177, 180, 183,
    186, 199, 202, 205, 211, 214, 217, 220, 235, 241, 244, 247, 250, 263, 266, 269, 272, 275, 278,
    281, 287, 311, 327, 330, 333, 336, 339, 342, 345, 348, 351, 354, 363, 369, 397, 400, 403, 415,
    427, 430, 433, 436, 442, 455, 458,
];

const FULL_LED_OFFSETS: [usize; FULL_LED_COUNT] = [
    7, 13, 16, 19, 22, 28, 31, 34, 37, 40, 43, 46, 49, 52, 55, 58, 83, 86, 89, 92, 95, 98, 101,
    104, 107, 110, 113, 116, 119, 135, 138, 141, 144, 147, 150, 153, 156, 159, 162, 165, 168, 171,
    174, 177, 180, 183, 186, 199, 202, 205, 211, 214, 217, 220, 223, 226, 229, 232, 235, 241, 244,
    247, 250, 263, 266, 269, 272, 275, 278, 281, 287, 299, 302, 305, 311, 327, 330, 333, 336, 339,
    342, 345, 348, 351, 354, 363, 369, 375, 378, 391, 394, 397, 400, 403, 415, 427, 430, 433, 436,
    442, 455, 458, 461, 467,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectTransaction([OutputReport<REPORT_LEN>; 8]);

impl DirectTransaction {
    /// Builds the native eight-packet Direct color transfer for the detected keyboard size.
    ///
    /// # Errors
    /// Rejects a color count that does not match the model selected by the device-info reply.
    pub fn new(model: WinbondModel, colors: &[Rgb8]) -> Result<Self, InvalidSettings> {
        let offsets: &[usize] = match model {
            WinbondModel::Full | WinbondModel::FullFallback => &FULL_LED_OFFSETS,
            WinbondModel::Tkl => &TKL_LED_OFFSETS,
        };
        if colors.len() != offsets.len() {
            return Err(InvalidSettings::DirectColorCount {
                expected: offsets.len(),
                actual: colors.len(),
            });
        }
        let mut raw = [0u8; REPORT_LEN * 8];
        for (color, offset) in colors.iter().zip(offsets.iter().copied()) {
            let scale = |value: u8| u8::try_from((u16::from(value) * 0xC1) / 0xFF).unwrap_or(0);
            raw[offset - 1..=offset + 1].copy_from_slice(&[
                scale(color.r),
                scale(color.g),
                scale(color.b),
            ]);
        }
        let reports = std::array::from_fn(|packet_index| {
            let mut packet = [0u8; REPORT_LEN];
            packet[0] = 0x01;
            packet[1] = 0x09;
            packet[4] = u8::try_from(packet_index).unwrap_or(0);
            packet[5] = if packet_index == 7 { 0x12 } else { 0x36 };
            let start = packet_index * REPORT_LEN;
            packet[6..].copy_from_slice(&raw[start + 6..start + REPORT_LEN]);
            OutputReport::from_array(packet)
        });
        Ok(Self(reports))
    }

    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<REPORT_LEN>; 8] {
        &self.0
    }

    /// Sends all eight packets and preserves the native 10 ms post-transfer delay.
    ///
    /// # Errors
    /// Returns the first output transport or short-write error.
    pub fn apply<W: OutputWriter<REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        for report in &self.0 {
            write_exact(writer, report)?;
        }
        thread::sleep(Duration::from_millis(POST_WRITE_DELAY_MS));
        Ok(())
    }
}

const TKL_LED_NAMES: [&str; TKL_LED_COUNT] = [
    "Key: Escape",
    "Key: F1",
    "Key: F2",
    "Key: F3",
    "Key: F4",
    "Key: F5",
    "Key: F6",
    "Key: F7",
    "Key: F8",
    "Key: F9",
    "Key: F10",
    "Key: F11",
    "Key: F12",
    "Key: Print Screen",
    "Key: Scroll Lock",
    "Key: Pause/Break",
    "Key: `",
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
    "Key: Insert",
    "Key: Home",
    "Key: Page Up",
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
    "Key: \\ (ANSI)",
    "Key: Delete",
    "Key: End",
    "Key: Page Down",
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
    "Key: Left Control",
    "Key: Left Windows",
    "Key: Left Alt",
    "Key: Space",
    "Key: Right Alt",
    "Key: Right Fn",
    "Key: Menu",
    "Key: Right Control",
    "Key: Left Arrow",
    "Key: Down Arrow",
    "Key: Right Arrow",
];

const FULL_LED_NAMES: [&str; FULL_LED_COUNT] = [
    "Key: Escape",
    "Key: F1",
    "Key: F2",
    "Key: F3",
    "Key: F4",
    "Key: F5",
    "Key: F6",
    "Key: F7",
    "Key: F8",
    "Key: F9",
    "Key: F10",
    "Key: F11",
    "Key: F12",
    "Key: Print Screen",
    "Key: Scroll Lock",
    "Key: Pause/Break",
    "Key: `",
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
    "Key: Insert",
    "Key: Home",
    "Key: Page Up",
    "Key: Numpad Lock",
    "Key: Numpad /",
    "Key: Numpad *",
    "Key: Numpad -",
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
    "Key: \\ (ANSI)",
    "Key: Delete",
    "Key: End",
    "Key: Page Down",
    "Key: Numpad 7",
    "Key: Numpad 8",
    "Key: Numpad 9",
    "Key: Numpad +",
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
    "Key: Numpad 4",
    "Key: Numpad 5",
    "Key: Numpad 6",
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
    "Key: Numpad 1",
    "Key: Numpad 2",
    "Key: Numpad 3",
    "Key: Numpad Enter",
    "Key: Left Control",
    "Key: Left Windows",
    "Key: Left Alt",
    "Key: Space",
    "Key: Right Alt",
    "Key: Right Fn",
    "Key: Menu",
    "Key: Right Control",
    "Key: Left Arrow",
    "Key: Down Arrow",
    "Key: Right Arrow",
    "Key: Numpad 0",
    "Key: Numpad .",
];

#[must_use]
#[allow(clippy::too_many_lines)]
pub fn description(model: WinbondModel) -> ControllerDescription {
    let brightness = Some(BrightnessRange {
        min: BRIGHTNESS_MIN,
        max: BRIGHTNESS_MAX,
        current: BRIGHTNESS_MAX,
    });
    let speed = Some(SpeedRange {
        min: u32::from(SPEED_MIN),
        max: u32::from(SPEED_MAX),
        current: u32::from((SPEED_MAX - SPEED_MIN) / 2),
    });
    let mode_list = [
        (
            "Static",
            WinbondMode::Static,
            ModeColorMode::ModeSpecific,
            None,
        ),
        ("Direct", WinbondMode::Direct, ModeColorMode::PerLed, None),
        (
            "Wave",
            WinbondMode::Wave,
            ModeColorMode::ModeSpecific,
            speed,
        ),
        (
            "Breathing",
            WinbondMode::Breathing,
            ModeColorMode::ModeSpecific,
            speed,
        ),
        (
            "Neon",
            WinbondMode::Neon,
            ModeColorMode::ModeSpecific,
            speed,
        ),
        (
            "Snake",
            WinbondMode::Snake,
            ModeColorMode::ModeSpecific,
            speed,
        ),
        (
            "Aurora (on keypress)",
            WinbondMode::Aurora,
            ModeColorMode::ModeSpecific,
            speed,
        ),
        (
            "Ripple (on keypress)",
            WinbondMode::Ripple,
            ModeColorMode::ModeSpecific,
            speed,
        ),
        (
            "Reactive (on keypress)",
            WinbondMode::Reactive,
            ModeColorMode::ModeSpecific,
            speed,
        ),
    ]
    .into_iter()
    .map(|(name, mode, color_mode, speed)| ModeDescription {
        name: name.into(),
        value: mode as u32,
        color_mode,
        speed,
        brightness,
    })
    .collect();
    let led_names = match model {
        WinbondModel::Full | WinbondModel::FullFallback => FULL_LED_NAMES.as_slice(),
        WinbondModel::Tkl => TKL_LED_NAMES.as_slice(),
    };
    ControllerDescription {
        name: model.name().into(),
        vendor: "Winbond".into(),
        description: "Winbond Keyboard Device".into(),
        device_type: DeviceType::Keyboard,
        modes: mode_list,
        zone_names: vec!["Keyboard".into()],
        led_names: led_names.iter().map(ToString::to_string).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use super::*;

    fn endpoint(interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"winbond-test"[..]),
            0x0416,
            0xB23C,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detector_preserves_usage_constraint() {
        assert!(matches(&endpoint(2, 0xFF1B, 0x91)));
        assert!(!matches(&endpoint(2, 0xFF1B, 0x90)));
        assert!(!matches(&endpoint(2, 0xFF00, 0x91)));
    }

    #[derive(Default)]
    struct InfoIo {
        writes: Vec<[u8; REPORT_LEN]>,
        reads: Vec<[u8; REPORT_LEN]>,
    }

    impl OutputWriter<REPORT_LEN> for InfoIo {
        type Error = io::Error;
        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(REPORT_LEN)
        }
    }

    impl TimedInputReader<REPORT_LEN> for InfoIo {
        type Error = io::Error;
        fn read_input_timeout(
            &mut self,
            report: &mut [u8; REPORT_LEN],
            _timeout_ms: i32,
        ) -> Result<usize, Self::Error> {
            if self.reads.is_empty() {
                return Ok(0);
            }
            *report = self.reads.remove(0);
            Ok(REPORT_LEN)
        }
    }

    #[test]
    fn info_query_skips_effect_reports_and_detects_full_size() {
        let mut unrelated = [0; REPORT_LEN];
        unrelated[0] = 1;
        unrelated[1] = 7;
        let mut reply = [0; REPORT_LEN];
        reply[0] = 1;
        reply[1] = INFO_COMMAND;
        let text = b"  2M252,01,KB,JC,GK8120SKRGB,V1.04.04\0";
        reply[2..2 + text.len()].copy_from_slice(text);
        let mut io = InfoIo {
            writes: Vec::new(),
            reads: vec![unrelated, reply],
        };
        let info = query_device_info(&mut io).unwrap();
        assert_eq!(info.model, WinbondModel::FullFallback);
        assert_eq!(info.version, "V1.04.04");
        assert_eq!(&io.writes[0][..3], &[1, INFO_COMMAND, 0]);
    }

    #[test]
    fn unanswered_info_query_defaults_to_tkl() {
        let mut io = InfoIo::default();
        assert_eq!(query_device_info(&mut io).unwrap(), DeviceInfo::default());
    }

    #[test]
    fn hardware_mode_report_preserves_direction_random_and_colors() {
        let fixed = ModeTransaction::new(
            WinbondMode::Wave,
            4,
            2,
            Direction::Horizontal,
            ModeColors::Fixed {
                foreground: Rgb8::new(1, 2, 3),
                background: Rgb8::new(4, 5, 6),
            },
        )
        .unwrap();
        assert_eq!(
            &fixed.report().as_bytes()[0..17],
            &[1, 7, 0, 0, 0, 0x0E, 2, 4, 2, 1, 2, 3, 4, 5, 6, 4, 0]
        );
        let random = ModeTransaction::new(
            WinbondMode::Snake,
            3,
            1,
            Direction::Left,
            ModeColors::Random {
                foreground: Rgb8::new(7, 8, 9),
            },
        )
        .unwrap();
        assert_eq!(
            &random.report().as_bytes()[9..17],
            &[7, 8, 9, 0, 0, 0, 7, 1]
        );
    }

    #[test]
    fn direct_packets_preserve_offsets_headers_and_last_size() {
        let mut colors = [Rgb8::BLACK; TKL_LED_COUNT];
        colors[0] = Rgb8::new(1, 2, 3);
        colors[TKL_LED_COUNT - 1] = Rgb8::new(4, 5, 6);
        let tx = DirectTransaction::new(WinbondModel::Tkl, &colors).unwrap();
        assert_eq!(
            &tx.reports()[0].as_bytes()[0..8],
            &[1, 0x09, 0, 0, 0, 0x36, 0, 1]
        );
        assert_eq!(tx.reports()[0].as_bytes()[8], 2);
        assert_eq!(&tx.reports()[7].as_bytes()[0..6], &[1, 0x09, 0, 0, 7, 0x12]);
    }

    #[test]
    fn model_specific_direct_counts_are_enforced() {
        assert!(DirectTransaction::new(WinbondModel::Tkl, &[Rgb8::BLACK; TKL_LED_COUNT]).is_ok());
        assert!(DirectTransaction::new(WinbondModel::Full, &[Rgb8::BLACK; FULL_LED_COUNT]).is_ok());
        assert!(DirectTransaction::new(WinbondModel::Full, &[Rgb8::BLACK; TKL_LED_COUNT]).is_err());
    }

    #[test]
    fn metadata_preserves_modes_and_model_sizes() {
        let tkl = description(WinbondModel::Tkl);
        let full = description(WinbondModel::Full);
        assert_eq!(tkl.modes.len(), 9);
        assert_eq!(tkl.led_names.len(), TKL_LED_COUNT);
        assert_eq!(full.led_names.len(), FULL_LED_COUNT);
        assert_eq!(tkl.modes[2].speed.unwrap().current, 2);
        assert_eq!(tkl.modes[0].brightness.unwrap().max, 4);
    }
}
