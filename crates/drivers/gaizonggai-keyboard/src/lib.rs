#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo, OutputReport};

pub const VID: u16 = 0x3061;
pub const INTERFACE_NUMBER: i32 = 3;
pub const REPORT_LEN: usize = 65;
pub const DATA_FLASH_LEN: usize = 128;
pub const LIGHT_BOARD_PROGRAM_LEN: usize = 120;
pub const LIGHT_BOARD_MAP_LEN: usize = 1024;
pub const CHANNEL_SLOTS: usize = 8;
pub const HUB_CHUNK_LEN: usize = 60;
pub const HUB_MAX_PACKETS: usize = 32;
pub const COLOR_PACKET_DELAY: Duration = Duration::from_millis(2);
pub const CHANNEL_COMMIT_DELAY: Duration = Duration::from_millis(50);
pub const DIRECT_MODE_VALUE: u32 = 0xFFFF;
/// Native `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const DIRECT_MODE_FLAGS: u32 = 1 << 5;
pub const HUB_GREEN_LED_MAX: u16 = 637;
pub const HUB_BLUE_LED_MAX: u16 = 633;
pub const AUTO_MEASURE_CHANNEL: u8 = 3;
pub const AUTO_MEASURE_LENGTH: u16 = 637;

pub const CMD_COLOR_0: u8 = 0x10;
pub const CMD_COLOR_1: u8 = 0x11;
pub const CMD_COLOR_2: u8 = 0x12;
pub const CMD_COLOR_3: u8 = 0x13;
/// Documented beside the native driver. The C++ controller never sends it.
pub const CMD_GET_COLOR_0: u8 = 0x20;
/// Documented beside the native driver. The C++ controller never sends it.
pub const CMD_GET_COLOR_1: u8 = 0x21;
pub const CMD_READ_FLASH: u8 = 0x85;
pub const CMD_SET_LENGTHS: u8 = 0x86;
pub const CMD_READ_LENGTHS: u8 = 0x87;
pub const CMD_AUTO_MEASURE: u8 = 0x88;
pub const CMD_RESTORE: u8 = 0xFF;

pub const ZONE_FLAG_CONFIGURABLE_SIZE: u32 = 1 << 1;
pub const ZONE_FLAG_CONFIGURABLE_NAME: u32 = 1 << 2;
pub const ZONE_FLAG_CONFIGURABLE_TYPE: u32 = 1 << 3;
pub const ZONE_FLAG_CONFIGURABLE_MATRIX: u32 = 1 << 4;
pub const ZONE_FLAG_CONFIGURABLE_SEGMENTS: u32 = 1 << 5;
pub const HUB_ZONE_FLAGS: u32 = ZONE_FLAG_CONFIGURABLE_SIZE
    | ZONE_FLAG_CONFIGURABLE_NAME
    | ZONE_FLAG_CONFIGURABLE_TYPE
    | ZONE_FLAG_CONFIGURABLE_MATRIX
    | ZONE_FLAG_CONFIGURABLE_SEGMENTS;

const PID_68_PRO: u16 = 0x4700;
const PID_42_PRO: u16 = 0x4701;
const PID_LIGHT_BOARD: u16 = 0x4710;
const PID_HUB_GREEN: u16 = 0x4711;
const PID_HUB_BLUE: u16 = 0x4712;
const PID_DIAL: u16 = 0x4720;
const PID_17_TOUCH: u16 = 0x4770;
const PID_17_PRO: u16 = 0x4771;
const PID_20_PRO: u16 = 0x4772;

const VENDOR: &str = "Yang";

macro_rules! matrix_cells {
    (NA) => {
        None
    };
    ($n:literal) => {
        Some($n)
    };
    [$($cell:tt),* $(,)?] => {
        [$(matrix_cells!($cell)),*]
    };
}

/// `matrix_map.Set` is called as `(height, width)`, which swaps the C array bounds.
const MATRIX_68_CELLS: [Option<u16>; 85] = matrix_cells![
    52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, NA, 66, 67, 36, NA, 37, 38, 39, 40, 41,
    42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 23, NA, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, NA,
    35, NA, NA, 10, NA, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, NA, 21, NA, 22, NA, 0, 1, 2, NA,
    NA, NA, 3, NA, NA, NA, 4, 5, 6, NA, 7, 8, 9
];

const MATRIX_42_CELLS: [Option<u16>; 48] = matrix_cells![
    41, 40, 39, 38, 37, 36, 35, 34, 33, 32, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, NA, 19,
    18, NA, 17, 16, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, NA, 4, NA, NA, 3, NA, 2, 1, 0
];

const MATRIX_DIAL_CELLS: [Option<u16>; 4] = matrix_cells![88, 85, 87, 86];

const MATRIX_17_CELLS: [Option<u16>; 20] = matrix_cells![
    84, 83, 82, 81, 80, 79, 78, 77, 76, 75, 74, NA, 73, 72, 71, 68, 70, NA, 69, NA
];

const MATRIX_20_CELLS: [Option<u16>; 24] = matrix_cells![
    86, 87, 85, NA, 84, 83, 82, 81, 80, 79, 78, 77, 76, 75, 74, NA, 73, 72, 71, 68, 70, NA, 69, NA
];

const MATRIX_TOUCH_CELLS: [Option<u16>; 25] = matrix_cells![
    84, 83, 82, 81, NA, 80, 79, 78, 77, 85, 76, 75, 74, NA, 86, 73, 72, 71, 68, 87, 70, NA, 69, NA,
    NA
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixedMatrix {
    pub height: u32,
    pub width: u32,
    pub cells: &'static [Option<u16>],
}

pub const MATRIX_68: FixedMatrix = FixedMatrix {
    height: 17,
    width: 5,
    cells: &MATRIX_68_CELLS,
};
pub const MATRIX_42: FixedMatrix = FixedMatrix {
    height: 12,
    width: 4,
    cells: &MATRIX_42_CELLS,
};
pub const MATRIX_DIAL: FixedMatrix = FixedMatrix {
    height: 2,
    width: 2,
    cells: &MATRIX_DIAL_CELLS,
};
pub const MATRIX_17: FixedMatrix = FixedMatrix {
    height: 4,
    width: 5,
    cells: &MATRIX_17_CELLS,
};
pub const MATRIX_20: FixedMatrix = FixedMatrix {
    height: 4,
    width: 6,
    cells: &MATRIX_20_CELLS,
};
pub const MATRIX_TOUCH: FixedMatrix = FixedMatrix {
    height: 5,
    width: 5,
    cells: &MATRIX_TOUCH_CELLS,
};

const ZONE_NAMES: [&str; 9] = [
    "Keyboard",
    "RGB HUB CH1",
    "RGB HUB CH2",
    "RGB HUB CH3",
    "RGB HUB CH4",
    "RGB HUB CH5",
    "RGB HUB CH6",
    "RGB HUB CH7",
    "RGB HUB CH8",
];

const GENERAL_LED_NAMES: [&str; 91] = [
    "Key: Left Control",
    "Key: Left Windows",
    "Key: Left Alt",
    "Key: Space",
    "Key: Right Alt",
    "Key: Menu",
    "Key: Right Fn",
    "Key: Left Arrow",
    "Key: Down Arrow",
    "Key: Right Arrow",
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
    "Key: Page Down",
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
    "Key: Print Screen",
    "Key: Page Up",
    "Key: Number Pad Enter",
    "Key: Number Pad .",
    "Key: Number Pad 0",
    "Key: Number Pad 3",
    "Key: Number Pad 2",
    "Key: Number Pad 1",
    "Key: Number Pad 6",
    "Key: Number Pad 5",
    "Key: Number Pad 4",
    "Key: Number Pad +",
    "Key: Number Pad 9",
    "Key: Number Pad 8",
    "Key: Number Pad 7",
    "Key: Number Pad -",
    "Key: Number Pad *",
    "Key: Number Pad /",
    "Key: Num Lock",
    "RGB Strip 1",
    "RGB Strip 2",
    "RGB Strip 3",
    "RGB Strip 4",
    "RGB Strip 5",
    "RGB Strip 6",
];

const LED_NAMES_42: [&str; 42] = [
    "Key: Right Arrow",
    "Key: Down Arrow",
    "Key: Left Arrow",
    "Key: Right Fn",
    "Key: Space",
    "Key: Left Alt",
    "Key: Left Windows",
    "Key: Left Control",
    "Key: Right Shift",
    "Key: Up Arrow",
    "Key: /",
    "Key: M",
    "Key: N",
    "Key: B",
    "Key: V",
    "Key: C",
    "Key: X",
    "Key: Z",
    "Key: Left Shift",
    "Key: Enter",
    "Key: L",
    "Key: K",
    "Key: J",
    "Key: H",
    "Key: G",
    "Key: F",
    "Key: D",
    "Key: S",
    "Key: A",
    "Key: Caps Lock",
    "Key: Backspace",
    "Key: P",
    "Key: O",
    "Key: I",
    "Key: U",
    "Key: Y",
    "Key: T",
    "Key: R",
    "Key: E",
    "Key: W",
    "Key: Q",
    "Key: Escape",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Pro68,
    Pro42,
    Dial,
    LightBoard,
    HubGreen,
    HubBlue,
    Touch17,
    Pro17,
    Pro20,
}

impl Model {
    pub const ALL: [Self; 9] = [
        Self::Pro68,
        Self::Pro42,
        Self::Dial,
        Self::LightBoard,
        Self::HubGreen,
        Self::HubBlue,
        Self::Touch17,
        Self::Pro17,
        Self::Pro20,
    ];

    #[must_use]
    pub const fn from_pid(pid: u16) -> Option<Self> {
        match pid {
            PID_68_PRO => Some(Self::Pro68),
            PID_42_PRO => Some(Self::Pro42),
            PID_DIAL => Some(Self::Dial),
            PID_LIGHT_BOARD => Some(Self::LightBoard),
            PID_HUB_GREEN => Some(Self::HubGreen),
            PID_HUB_BLUE => Some(Self::HubBlue),
            PID_17_TOUCH => Some(Self::Touch17),
            PID_17_PRO => Some(Self::Pro17),
            PID_20_PRO => Some(Self::Pro20),
            _ => None,
        }
    }

    #[must_use]
    pub const fn pid(self) -> u16 {
        match self {
            Self::Pro68 => PID_68_PRO,
            Self::Pro42 => PID_42_PRO,
            Self::Dial => PID_DIAL,
            Self::LightBoard => PID_LIGHT_BOARD,
            Self::HubGreen => PID_HUB_GREEN,
            Self::HubBlue => PID_HUB_BLUE,
            Self::Touch17 => PID_17_TOUCH,
            Self::Pro17 => PID_17_PRO,
            Self::Pro20 => PID_20_PRO,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pro68 => "GaiZhongGai 68+4 PRO",
            Self::Pro42 => "GaiZhongGai 42 PRO",
            Self::Dial => "GaiZhongGai Dial",
            Self::LightBoard => "GaiZhongGai LightBoard",
            Self::HubGreen => "GaiZhongGai RGB HUB Green",
            Self::HubBlue => "GaiZhongGai RGB HUB Blue",
            Self::Touch17 => "GaiZhongGai 17+4+Touch PRO",
            Self::Pro17 => "GaiZhongGai 17 PRO",
            Self::Pro20 => "GaiZhongGai 20 PRO",
        }
    }

    #[must_use]
    pub const fn product_url(self) -> &'static str {
        match self {
            Self::Pro68 => "https://oshwhub.com/yangzen/zui-gai68-/",
            Self::Pro42 => "https://oshwhub.com/myng/42-jian-pan/",
            Self::Touch17 => {
                "https://oshwhub.com/yangzen/xing-huo-ji-hua-zui-gai-17-4-chu-mo-ji-xie-jian-pan-pro/"
            }
            Self::Pro17 => "https://oshwhub.com/hivisme/17jian-shuo-zi-xiao-jian-pan/",
            Self::Pro20 => "https://oshwhub.com/runkuny/19keys_pad_normal/",
            Self::LightBoard => "https://oshwhub.com/yangzen/xing-huo-2-qi-guang-ban-qu-dong-/",
            Self::HubGreen | Self::HubBlue => {
                "https://oshwhub.com/yangzen/album/gai-zhong-gai-jian-pan-ge-ji/"
            }
            Self::Dial => "https://oshwhub.com/morempty/CH552gyin-liang-xuan-niu/",
        }
    }

    #[must_use]
    pub const fn device_type(self) -> DeviceType {
        match self {
            Self::Pro68 | Self::Pro42 => DeviceType::Keyboard,
            Self::Touch17 | Self::Pro17 | Self::Pro20 => DeviceType::Keypad,
            Self::LightBoard => DeviceType::Accessory,
            Self::HubGreen | Self::HubBlue => DeviceType::LedStrip,
            Self::Dial => DeviceType::Unknown,
        }
    }

    /// Interface 3, any HID usage. Native registration is `REGISTER_HID_DETECTOR_I`.
    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        HidDeviceMatch {
            vendor_id: VID,
            product_id: self.pid(),
            interface_number: Some(INTERFACE_NUMBER),
            usage_page: None,
            usage: None,
        }
    }

    #[must_use]
    pub const fn direct_led_count(self) -> Option<usize> {
        match self {
            Self::Pro68 => Some(68),
            Self::Pro42 => Some(42),
            Self::Touch17 | Self::Pro20 => Some(88),
            Self::Pro17 => Some(85),
            Self::Dial => Some(89),
            Self::LightBoard | Self::HubGreen | Self::HubBlue => None,
        }
    }

    #[must_use]
    pub const fn matrix(self) -> Option<FixedMatrix> {
        match self {
            Self::Pro68 => Some(MATRIX_68),
            Self::Pro42 => Some(MATRIX_42),
            Self::Dial => Some(MATRIX_DIAL),
            Self::Pro17 => Some(MATRIX_17),
            Self::Pro20 => Some(MATRIX_20),
            Self::Touch17 => Some(MATRIX_TOUCH),
            Self::LightBoard | Self::HubGreen | Self::HubBlue => None,
        }
    }

    #[must_use]
    pub const fn is_hub(self) -> bool {
        matches!(self, Self::HubGreen | Self::HubBlue)
    }

    #[must_use]
    pub const fn hub_zone_count(self) -> Option<usize> {
        match self {
            Self::HubGreen => Some(4),
            Self::HubBlue => Some(8),
            _ => None,
        }
    }

    #[must_use]
    pub const fn hub_led_max(self) -> Option<u16> {
        match self {
            Self::HubGreen => Some(HUB_GREEN_LED_MAX),
            Self::HubBlue => Some(HUB_BLUE_LED_MAX),
            _ => None,
        }
    }

    const fn color_frames(self) -> Option<&'static [ColorFrame]> {
        match self {
            Self::Pro68 => Some(&FRAMES_68),
            Self::Pro42 => Some(&FRAMES_42),
            Self::Touch17 | Self::Pro20 => Some(&FRAMES_TOUCH_OR_20),
            Self::Pro17 => Some(&FRAMES_17),
            Self::Dial => Some(&FRAMES_DIAL),
            Self::LightBoard | Self::HubGreen | Self::HubBlue => None,
        }
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> Option<Model> {
    Model::ALL
        .into_iter()
        .find(|model| model.matcher().matches(endpoint))
}

/// Native `snprintf(str, 10, "Ver%04X", release_number)`.
#[must_use]
pub fn firmware_version(release_number: u16) -> String {
    format!("Ver{release_number:04X}")
}

/// Native location string is `"HID: "` plus the HID path.
#[must_use]
pub fn hid_location(path: &str) -> String {
    format!("HID: {path}")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ColorFrame {
    command: u8,
    offset: usize,
    len: usize,
    delay_after: Option<Duration>,
}

const fn color_frame(command: u8, offset: usize, len: usize, delayed: bool) -> ColorFrame {
    ColorFrame {
        command,
        offset,
        len,
        delay_after: if delayed {
            Some(COLOR_PACKET_DELAY)
        } else {
            None
        },
    }
}

const FRAMES_68: [ColorFrame; 4] = [
    color_frame(CMD_COLOR_0, 0, 63, true),
    color_frame(CMD_COLOR_1, 63, 63, true),
    color_frame(CMD_COLOR_2, 126, 63, true),
    color_frame(CMD_COLOR_3, 189, 15, false),
];
const FRAMES_42: [ColorFrame; 2] = [
    color_frame(CMD_COLOR_0, 0, 63, true),
    color_frame(CMD_COLOR_1, 63, 63, false),
];
const FRAMES_TOUCH_OR_20: [ColorFrame; 1] = [color_frame(CMD_COLOR_0, 68 * 3, 60, false)];
const FRAMES_17: [ColorFrame; 1] = [color_frame(CMD_COLOR_0, 68 * 3, 51, false)];
/// Native copies 63 bytes from LED 85. Only 12 of those bytes are initialized.
const FRAMES_DIAL: [ColorFrame; 1] = [color_frame(CMD_COLOR_0, 85 * 3, 63, false)];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScheduledReport {
    pub report: OutputReport<REPORT_LEN>,
    pub delay_after: Option<Duration>,
}

fn blank_report(command: u8) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0; REPORT_LEN];
    bytes[1] = command;
    OutputReport::from_array(bytes)
}

fn report_with_payload(command: u8, payload: &[u8]) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0; REPORT_LEN];
    bytes[1] = command;
    let room = REPORT_LEN - 2;
    let len = payload.len().min(room);
    bytes[2..2 + len].copy_from_slice(&payload[..len]);
    OutputReport::from_array(bytes)
}

fn grb_bytes(colors: &[Rgb8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(colors.len().saturating_mul(3));
    for color in colors {
        bytes.extend([color.g, color.r, color.b]);
    }
    bytes
}

fn frame_packet(frame: ColorFrame, bytes: &[u8]) -> ScheduledReport {
    let mut payload = vec![0; frame.len];
    if frame.offset < bytes.len() {
        let available = bytes.len() - frame.offset;
        let copy = available.min(frame.len);
        payload[..copy].copy_from_slice(&bytes[frame.offset..frame.offset + copy]);
    }
    ScheduledReport {
        report: report_with_payload(frame.command, &payload),
        delay_after: frame.delay_after,
    }
}

/// Chunked direct stream used by the light board and both RGB hubs.
///
/// Native keeps sending while `packet_index > byte_len / 60` is false, so an
/// exact multiple of 60 bytes still gets one extra all-zero packet when the
/// next index is below 32. Packet index 32 is never sent. Bytes 62..=64 stay 0.
fn hub_packets(bytes: &[u8]) -> Vec<ScheduledReport> {
    let mut packets = Vec::new();
    for index in 0..HUB_MAX_PACKETS {
        if index > bytes.len() / HUB_CHUNK_LEN {
            break;
        }
        let mut payload = [0; HUB_CHUNK_LEN];
        let start = index * HUB_CHUNK_LEN;
        for (slot, byte) in payload.iter_mut().enumerate() {
            if let Some(value) = bytes.get(start + slot) {
                *byte = *value;
            }
        }
        let Ok(command) = u8::try_from(index) else {
            break;
        };
        packets.push(ScheduledReport {
            report: report_with_payload(command, &payload),
            delay_after: None,
        });
    }
    packets
}

/// Builds the native `SendColors` output reports for one direct update.
///
/// # Errors
///
/// Returns [`PacketError::LedCount`] when a fixed-layout model is not given
/// exactly its zone LED count. There is no checksum.
pub fn direct_packets(model: Model, colors: &[Rgb8]) -> Result<Vec<ScheduledReport>, PacketError> {
    if let Some(expected) = model.direct_led_count()
        && colors.len() != expected
    {
        return Err(PacketError::LedCount {
            expected,
            actual: colors.len(),
        });
    }
    let bytes = grb_bytes(colors);
    if let Some(frames) = model.color_frames() {
        return Ok(frames
            .iter()
            .copied()
            .map(|frame| frame_packet(frame, &bytes))
            .collect());
    }
    Ok(hub_packets(&bytes))
}

#[must_use]
pub fn restore_builtin_effect() -> OutputReport<REPORT_LEN> {
    blank_report(CMD_RESTORE)
}

/// Three `0x85` reads. Later requests keep the previous length byte until replaced.
#[must_use]
pub fn light_board_read_requests() -> [OutputReport<REPORT_LEN>; 3] {
    let mut first = [0; REPORT_LEN];
    first[1] = CMD_READ_FLASH;
    first[3] = 60;
    let mut second = first;
    second[2] = 60;
    let mut third = second;
    third[2] = 120;
    third[3] = 8;
    [
        OutputReport::from_array(first),
        OutputReport::from_array(second),
        OutputReport::from_array(third),
    ]
}

#[must_use]
pub fn read_lengths_request() -> OutputReport<REPORT_LEN> {
    blank_report(CMD_READ_LENGTHS)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChannelTable {
    lengths: [u16; CHANNEL_SLOTS],
}

impl ChannelTable {
    #[must_use]
    pub const fn new(lengths: [u16; CHANNEL_SLOTS]) -> Self {
        Self { lengths }
    }

    #[must_use]
    pub const fn lengths(self) -> [u16; CHANNEL_SLOTS] {
        self.lengths
    }

    #[must_use]
    pub fn get(self, channel: u8) -> Option<u16> {
        self.lengths.get(usize::from(channel)).copied()
    }

    #[must_use]
    pub fn from_wire(bytes: [u8; CHANNEL_SLOTS * 2]) -> Self {
        let mut lengths = [0; CHANNEL_SLOTS];
        for (index, slot) in lengths.iter_mut().enumerate() {
            *slot = u16::from_be_bytes([bytes[index * 2], bytes[index * 2 + 1]]);
        }
        Self { lengths }
    }

    #[must_use]
    pub fn to_wire(self) -> [u8; CHANNEL_SLOTS * 2] {
        let mut bytes = [0; CHANNEL_SLOTS * 2];
        for (index, length) in self.lengths.iter().enumerate() {
            let pair = length.to_be_bytes();
            bytes[index * 2] = pair[0];
            bytes[index * 2 + 1] = pair[1];
        }
        bytes
    }

    fn with_channel(self, channel: u8, len: u16) -> Result<Self, PacketError> {
        let mut lengths = self.lengths;
        let Some(slot) = lengths.get_mut(usize::from(channel)) else {
            return Err(PacketError::Channel(channel));
        };
        *slot = len;
        Ok(Self { lengths })
    }
}

fn copy_fixed(report: &[u8; REPORT_LEN], start: usize, dest: &mut [u8]) -> bool {
    let Some(end) = start.checked_add(dest.len()) else {
        return false;
    };
    let Some(src) = report.get(start..end) else {
        return false;
    };
    dest.copy_from_slice(src);
    true
}

/// Copies the 128-byte light-board flash from the three native read buffers.
/// Payload bytes start at index 3. The third read contributes 8 bytes.
#[must_use]
pub fn parse_light_board_reports(reports: &[[u8; REPORT_LEN]; 3]) -> Option<[u8; DATA_FLASH_LEN]> {
    let mut flash = [0; DATA_FLASH_LEN];
    if !copy_fixed(&reports[0], 3, &mut flash[..60])
        || !copy_fixed(&reports[1], 3, &mut flash[60..120])
        || !copy_fixed(&reports[2], 3, &mut flash[120..128])
    {
        return None;
    }
    Some(flash)
}

/// Channel lengths are 16 big-endian bytes starting at read index 2.
#[must_use]
pub fn parse_channel_report(report: &[u8; REPORT_LEN]) -> Option<ChannelTable> {
    let mut bytes = [0; CHANNEL_SLOTS * 2];
    if !copy_fixed(report, 2, &mut bytes) {
        return None;
    }
    Some(ChannelTable::from_wire(bytes))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelProgram {
    pub command: OutputReport<REPORT_LEN>,
    /// `Some(50ms)` after `0x86`. The `0x88` auto-measure path does not sleep.
    pub delay_after_command: Option<Duration>,
    pub read_back: OutputReport<REPORT_LEN>,
}

/// Native `SetChannelLen`. Green hub channel 3 length 637 sends `0x88` instead.
///
/// # Errors
///
/// Returns [`PacketError::NotHub`] for keyboards, the dial, and the light board,
/// and [`PacketError::Channel`] when `channel` is outside the 8-slot table.
pub fn program_channel(
    model: Model,
    table: ChannelTable,
    channel: u8,
    len: u16,
) -> Result<ChannelProgram, PacketError> {
    if !model.is_hub() {
        return Err(PacketError::NotHub);
    }
    if usize::from(channel) >= CHANNEL_SLOTS {
        return Err(PacketError::Channel(channel));
    }
    if model == Model::HubGreen && channel == AUTO_MEASURE_CHANNEL && len == AUTO_MEASURE_LENGTH {
        return Ok(ChannelProgram {
            command: blank_report(CMD_AUTO_MEASURE),
            delay_after_command: None,
            read_back: read_lengths_request(),
        });
    }
    let updated = table.with_channel(channel, len)?;
    let mut command = [0; REPORT_LEN];
    command[1] = CMD_SET_LENGTHS;
    let wire = updated.to_wire();
    command[3..3 + wire.len()].copy_from_slice(&wire);
    Ok(ChannelProgram {
        command: OutputReport::from_array(command),
        delay_after_command: Some(CHANNEL_COMMIT_DELAY),
        read_back: read_lengths_request(),
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LightBoardMap {
    pub led_count: u16,
    pub height: u8,
    pub width: u8,
    pub cells: Vec<Option<u16>>,
}

#[derive(Clone, Copy, Debug)]
struct Shape {
    led_distance: f32,
    board_distance: f32,
    range_num: u8,
    angle_step: f32,
}

fn shape_of(temp: u8) -> Shape {
    let pi = std::f32::consts::PI;
    match temp >> 5 {
        0x01 => Shape {
            led_distance: 3.0,
            board_distance: 4.33,
            range_num: 12,
            angle_step: pi / 6.0,
        },
        0x00 => match temp >> 3 {
            0x01 => Shape {
                led_distance: 3.54,
                board_distance: 5.0,
                range_num: 8,
                angle_step: pi / 4.0,
            },
            0x00 if temp >> 2 == 1 => Shape {
                led_distance: 2.8,
                board_distance: 2.9,
                range_num: 6,
                angle_step: pi / 3.0,
            },
            _ => Shape {
                led_distance: 0.0,
                board_distance: 0.0,
                range_num: 0,
                angle_step: 0.0,
            },
        },
        _ => Shape {
            led_distance: 0.0,
            board_distance: 0.0,
            range_num: 0,
            angle_step: 0.0,
        },
    }
}

fn trunc_i16(value: f32) -> Result<i16, LayoutError> {
    if !value.is_finite() {
        return Err(LayoutError::Coordinate);
    }
    let truncated = value.trunc();
    if truncated < f32::from(i16::MIN) || truncated > f32::from(i16::MAX) {
        return Err(LayoutError::Coordinate);
    }
    #[allow(clippy::cast_possible_truncation)]
    Ok(truncated as i16)
}

fn bias_u8(coord: i16, bias: u8) -> u8 {
    let signed_bias = i32::from(i8::from_ne_bytes([bias]));
    let delta = i32::from(coord).wrapping_sub(signed_bias);
    // `rem_euclid(256)` is 0..=255, so the error path is not used.
    u8::try_from(delta.rem_euclid(256)).unwrap_or_default()
}

fn map_coord(
    origin: f32,
    angle: f32,
    led_distance: f32,
    scale: u8,
    negate: bool,
) -> Result<i16, LayoutError> {
    // A one-ULP difference in platform sinf changes the row at a half-cell
    // boundary. Use the same Rust trig implementation for both board and LED
    // positions, retaining the original f32 operation and truncation order.
    let trig = if negate {
        libm::sinf(angle)
    } else {
        libm::cosf(angle)
    };
    let mut value = (origin + trig * led_distance) * f32::from(scale) * 0.01 + 0.5;
    if negate {
        value /= -1.0;
    }
    trunc_i16(value)
}

fn place_led(
    cells: &mut [Option<u16>],
    led_len: &mut u16,
    x: u8,
    y: u8,
    stride: u8,
) -> Result<(), LayoutError> {
    let index = usize::from(y) * usize::from(stride) + usize::from(x);
    if let Some(slot) = cells.get_mut(index) {
        *slot = Some(*led_len);
    }
    *led_len = led_len.checked_add(1).ok_or(LayoutError::LedCount)?;
    Ok(())
}

#[derive(Clone, Copy)]
struct Pose {
    x: f32,
    y: f32,
    distance: f32,
    angle: f32,
}

fn walk_board(
    flash: &[u8; DATA_FLASH_LEN],
    offset: &mut u8,
    cells: &mut [Option<u16>],
    led_len: &mut u16,
    pose: Pose,
) -> Result<(), LayoutError> {
    if usize::from(*offset) == LIGHT_BOARD_PROGRAM_LEN {
        return Ok(());
    }
    let Some(temp) = flash.get(usize::from(*offset)).copied() else {
        return Ok(());
    };
    if temp >> 5 == 0x07 {
        return Ok(());
    }
    let shape = shape_of(temp);
    let pi = std::f32::consts::PI;
    let new_x = pose.x + libm::cosf(pose.angle) * (pose.distance + shape.board_distance);
    let new_y = pose.y + libm::sinf(pose.angle) * (pose.distance + shape.board_distance);
    let mut new_angle = if pose.angle > pi {
        pose.angle - pi
    } else {
        pose.angle + pi
    };
    let mut step = 1_u8;
    while step < shape.range_num {
        new_angle -= shape.angle_step;
        if step & 1 == 1 {
            let x_i = map_coord(new_x, new_angle, shape.led_distance, flash[120], false)?;
            let y_i = map_coord(new_y, new_angle, shape.led_distance, flash[120], true)?;
            place_led(
                cells,
                led_len,
                bias_u8(x_i, flash[122]),
                bias_u8(y_i, flash[123]),
                flash[124],
            )?;
        } else {
            let shift = u32::from(step) / 2;
            if shift > 0 {
                let bit = shift - 1;
                let child = bit < 8 && (u32::from(temp) & (1_u32 << bit)) != 0;
                if child {
                    *offset = offset.checked_add(1).ok_or(LayoutError::Offset)?;
                    walk_board(
                        flash,
                        offset,
                        cells,
                        led_len,
                        Pose {
                            x: new_x,
                            y: new_y,
                            distance: shape.board_distance,
                            angle: new_angle,
                        },
                    )?;
                }
            }
        }
        step = step.saturating_add(1);
    }
    Ok(())
}

/// Replays `LightBoard_init`. Map writes past 1023 are dropped instead of overflowing.
///
/// # Errors
///
/// Returns [`LayoutError::Coordinate`] or [`LayoutError::LedCount`] if a placement
/// cannot be represented the way the native `int16_t` / `uint16_t` math does.
pub fn light_board_map(flash: &[u8; DATA_FLASH_LEN]) -> Result<LightBoardMap, LayoutError> {
    let mut cells = vec![None; LIGHT_BOARD_MAP_LEN];
    let mut led_len = 0_u16;
    let mut offset = 0_u8;
    let pi = std::f32::consts::PI;
    let turns = (21_i32 - i32::from(flash[121])) % 12;
    let angle = match i8::try_from(turns) {
        Ok(turns) => f32::from(turns) * pi / 6.0,
        Err(_) => 0.0,
    };
    walk_board(
        flash,
        &mut offset,
        &mut cells,
        &mut led_len,
        Pose {
            x: 0.0,
            y: 0.0,
            distance: 0.0,
            angle,
        },
    )?;
    Ok(LightBoardMap {
        led_count: led_len,
        height: flash[124],
        width: flash[125],
        cells,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ZoneKind {
    Linear = 1,
    Matrix = 2,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZoneLayout {
    pub name: String,
    pub kind: ZoneKind,
    pub leds_min: u16,
    pub leds_max: u16,
    pub leds_count: u16,
    pub flags: u32,
    pub matrix_height: u32,
    pub matrix_width: u32,
    pub matrix: Vec<Option<u16>>,
    pub led_names: Vec<String>,
}

fn named_leds(names: &[&str], count: usize) -> Vec<String> {
    names
        .iter()
        .take(count)
        .map(|name| (*name).into())
        .collect()
}

fn strip_leds(zone: &str, count: u16) -> Vec<String> {
    (0..count)
        .map(|index| format!("{zone}, LED {}", u32::from(index) + 1))
        .collect()
}

fn fixed_zone(model: Model) -> Option<ZoneLayout> {
    let count = model.direct_led_count()?;
    let count_u16 = u16::try_from(count).ok()?;
    let matrix = model.matrix()?;
    let led_names = if model == Model::Pro42 {
        named_leds(&LED_NAMES_42, count)
    } else {
        named_leds(&GENERAL_LED_NAMES, count)
    };
    Some(ZoneLayout {
        name: ZONE_NAMES[0].to_owned(),
        kind: ZoneKind::Matrix,
        leds_min: count_u16,
        leds_max: count_u16,
        leds_count: count_u16,
        flags: 0,
        matrix_height: matrix.height,
        matrix_width: matrix.width,
        matrix: matrix.cells.to_vec(),
        led_names,
    })
}

fn hub_zones(model: Model, lengths: &[u16]) -> Result<Vec<ZoneLayout>, LayoutError> {
    let zones = model.hub_zone_count().ok_or(LayoutError::NotHub)?;
    let max = model.hub_led_max().ok_or(LayoutError::NotHub)?;
    if lengths.len() < zones {
        return Err(LayoutError::ChannelLengths {
            expected: zones,
            actual: lengths.len(),
        });
    }
    let mut layouts = Vec::with_capacity(zones);
    for (index, length) in lengths.iter().take(zones).enumerate() {
        let name = ZONE_NAMES[index + 1].to_owned();
        layouts.push(ZoneLayout {
            led_names: strip_leds(&name, *length),
            name,
            kind: ZoneKind::Linear,
            leds_min: 0,
            leds_max: max,
            leds_count: *length,
            flags: HUB_ZONE_FLAGS,
            matrix_height: 0,
            matrix_width: 0,
            matrix: Vec::new(),
        });
    }
    Ok(layouts)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LayoutInput<'a> {
    pub hub_lengths: &'a [u16],
    pub light_board_flash: Option<&'a [u8; DATA_FLASH_LEN]>,
}

pub const EMPTY_LAYOUT: LayoutInput<'static> = LayoutInput {
    hub_lengths: &[],
    light_board_flash: None,
};

/// Fresh-device zones. Hub lengths and the light-board flash are required only
/// for those models. Manual `OpenRGB` zone overrides are not applied.
///
/// # Errors
///
/// Returns [`LayoutError`] when hub lengths or light-board geometry are missing
/// or the matrix copied by native `Set` would read past the 1024-cell map.
pub fn zone_layouts(model: Model, input: &LayoutInput<'_>) -> Result<Vec<ZoneLayout>, LayoutError> {
    if let Some(zone) = fixed_zone(model) {
        return Ok(vec![zone]);
    }
    if model.is_hub() {
        return hub_zones(model, input.hub_lengths);
    }
    if model != Model::LightBoard {
        return Ok(Vec::new());
    }
    let flash = input.light_board_flash.ok_or(LayoutError::MissingFlash)?;
    let map = light_board_map(flash)?;
    let cells = u32::from(map.height) * u32::from(map.width);
    let Ok(cell_count) = usize::try_from(cells) else {
        return Err(LayoutError::MatrixTooLarge { cells });
    };
    if cell_count > LIGHT_BOARD_MAP_LEN {
        return Err(LayoutError::MatrixTooLarge { cells });
    }
    let name = ZONE_NAMES[1];
    Ok(vec![ZoneLayout {
        led_names: strip_leds(name, map.led_count),
        name: name.to_owned(),
        kind: ZoneKind::Matrix,
        leds_min: map.led_count,
        leds_max: map.led_count,
        leds_count: map.led_count,
        flags: 0,
        matrix_height: u32::from(map.height),
        matrix_width: u32::from(map.width),
        matrix: map.cells.into_iter().take(cell_count).collect(),
    }])
}

fn direct_mode() -> ModeDescription {
    ModeDescription {
        name: "Direct".to_owned(),
        value: DIRECT_MODE_VALUE,
        color_mode: ModeColorMode::PerLed,
        speed: None,
        brightness: None,
    }
}

/// Controller description for a freshly detected device.
///
/// # Errors
///
/// See [`zone_layouts`].
pub fn description(
    model: Model,
    input: &LayoutInput<'_>,
) -> Result<ControllerDescription, LayoutError> {
    let zones = zone_layouts(model, input)?;
    Ok(ControllerDescription {
        name: model.name().to_owned(),
        vendor: VENDOR.to_owned(),
        description: model.product_url().to_owned(),
        device_type: model.device_type(),
        modes: vec![direct_mode()],
        zone_names: zones.iter().map(|zone| zone.name.clone()).collect(),
        led_names: zones
            .iter()
            .flat_map(|zone| zone.led_names.iter().cloned())
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PacketError {
    LedCount { expected: usize, actual: usize },
    NotHub,
    Channel(u8),
}

impl fmt::Display for PacketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LedCount { expected, actual } => {
                write!(f, "direct update needs {expected} LEDs, got {actual}")
            }
            Self::NotHub => f.write_str("channel length applies only to GaiZhongGai RGB hubs"),
            Self::Channel(channel) => {
                write!(f, "channel {channel} is outside the 8-slot length table")
            }
        }
    }
}

impl std::error::Error for PacketError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LayoutError {
    MissingFlash,
    NotHub,
    ChannelLengths { expected: usize, actual: usize },
    Coordinate,
    LedCount,
    Offset,
    MatrixTooLarge { cells: u32 },
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFlash => f.write_str("light board geometry needs the 128-byte data flash"),
            Self::NotHub => f.write_str("channel lengths apply only to RGB hubs"),
            Self::ChannelLengths { expected, actual } => {
                write!(f, "hub needs {expected} channel lengths, got {actual}")
            }
            Self::Coordinate => f.write_str("light board coordinate does not fit in int16"),
            Self::LedCount => f.write_str("light board LED count does not fit in uint16"),
            Self::Offset => f.write_str("light board program offset overflowed"),
            Self::MatrixTooLarge { cells } => {
                write!(f, "light board matrix of {cells} cells exceeds 1024")
            }
        }
    }
}

impl std::error::Error for LayoutError {}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn endpoint(pid: u16, interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::<[u8]>::from(&b"gaizhonggai"[..]),
            VID,
            pid,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
        .with_release_number(0x0B1E)
    }

    fn color(index: u8) -> Rgb8 {
        Rgb8::new(index, index.wrapping_add(0x10), index.wrapping_add(0x20))
    }

    fn colors(count: usize) -> Vec<Rgb8> {
        (0..count)
            .map(|index| color(u8::try_from(index).unwrap_or(0)))
            .collect()
    }

    trait TestRequired {
        type Output;
        /// # Panics
        /// Panics when the value is missing. Test-only.
        fn required(self) -> Self::Output;
    }

    impl<T, E: std::fmt::Display> TestRequired for Result<T, E> {
        type Output = T;
        fn required(self) -> T {
            match self {
                Ok(value) => value,
                Err(error) => panic!("gaizonggai test: {error}"),
            }
        }
    }

    impl<T> TestRequired for Option<T> {
        type Output = T;
        fn required(self) -> T {
            match self {
                Some(value) => value,
                None => panic!("gaizonggai test: missing value"),
            }
        }
    }

    fn occupied(cells: &[Option<u16>]) -> Vec<u16> {
        let mut ids: Vec<u16> = cells.iter().copied().flatten().collect();
        ids.sort_unstable();
        ids
    }

    #[test]
    fn matcher_is_vid_pid_and_interface_3_with_any_usage() {
        assert_eq!(matches(&endpoint(0x4700, 3, 0, 0)), Some(Model::Pro68));
        assert_eq!(
            matches(&endpoint(0x4712, 3, 0xFF00, 0x00AB)),
            Some(Model::HubBlue)
        );
        assert_eq!(matches(&endpoint(0x4700, 2, 0, 0)), None);
        assert_eq!(matches(&endpoint(0x4703, 3, 0, 0)), None);
        assert_eq!(
            matches(&endpoint(0x4700, 3, 0, 0).with_release_number(1)),
            Some(Model::Pro68)
        );
        assert!(Model::ALL.iter().all(|model| {
            let matcher = model.matcher();
            matcher.vendor_id == VID
                && matcher.product_id == model.pid()
                && matcher.interface_number == Some(3)
                && matcher.usage_page.is_none()
                && matcher.usage.is_none()
        }));
    }

    #[test]
    fn version_and_location_match_native_formatting() {
        assert_eq!(firmware_version(0x0B1E), "Ver0B1E");
        assert_eq!(firmware_version(0), "Ver0000");
        assert_eq!(hid_location("/dev/hidraw3"), "HID: /dev/hidraw3");
    }

    #[test]
    fn matrices_preserve_set_dimensions_and_led_ids() {
        assert_eq!(
            (MATRIX_68.height, MATRIX_68.width, MATRIX_68.cells.len()),
            (17, 5, 85)
        );
        assert_eq!(MATRIX_68.cells[0], Some(52));
        assert_eq!(MATRIX_68.cells[14], None);
        assert_eq!(occupied(MATRIX_68.cells), (0..68).collect::<Vec<_>>());
        assert_eq!((MATRIX_42.height, MATRIX_42.width), (12, 4));
        assert_eq!(occupied(MATRIX_42.cells), (0..42).collect::<Vec<_>>());
        assert_eq!(MATRIX_DIAL.cells, &[Some(88), Some(85), Some(87), Some(86)]);
        assert_eq!(
            (MATRIX_17.height, MATRIX_17.width, MATRIX_17.cells.len()),
            (4, 5, 20)
        );
        assert_eq!(
            (MATRIX_20.height, MATRIX_20.width, MATRIX_20.cells.len()),
            (4, 6, 24)
        );
        assert_eq!((MATRIX_TOUCH.height, MATRIX_TOUCH.width), (5, 5));
        assert_eq!(MATRIX_TOUCH.cells[4], None);
        assert_eq!(MATRIX_TOUCH.cells[9], Some(85));
    }

    #[test]
    fn fixed_descriptions_preserve_modes_zones_and_led_names() {
        let keyboard = description(Model::Pro68, &EMPTY_LAYOUT).required();
        assert_eq!(keyboard.name, "GaiZhongGai 68+4 PRO");
        assert_eq!(keyboard.vendor, "Yang");
        assert_eq!(keyboard.description, Model::Pro68.product_url());
        assert_eq!(keyboard.device_type, DeviceType::Keyboard);
        assert_eq!(keyboard.zone_names, vec!["Keyboard".to_owned()]);
        assert_eq!(keyboard.led_names.len(), 68);
        assert_eq!(keyboard.led_names[0], "Key: Left Control");
        assert_eq!(keyboard.led_names[67], "Key: Page Up");
        assert_eq!(keyboard.modes.len(), 1);
        assert_eq!(keyboard.modes[0].name, "Direct");
        assert_eq!(keyboard.modes[0].value, 0xFFFF);
        assert_eq!(keyboard.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(keyboard.modes[0].speed, None);
        assert_eq!(keyboard.modes[0].brightness, None);
        assert!(
            keyboard
                .capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        assert!(
            keyboard
                .capabilities
                .contains(ControllerCapabilities::PER_LED_COLOR)
        );
        assert!(
            !keyboard
                .capabilities
                .contains(ControllerCapabilities::EFFECTS)
        );
        assert!(
            !keyboard
                .capabilities
                .contains(ControllerCapabilities::BRIGHTNESS)
        );
        assert_eq!(DIRECT_MODE_FLAGS, 1 << 5);

        let compact = description(Model::Pro42, &EMPTY_LAYOUT).required();
        assert_eq!(compact.led_names[0], "Key: Right Arrow");
        assert_eq!(compact.led_names[41], "Key: Escape");
        assert_eq!(
            description(Model::Touch17, &EMPTY_LAYOUT)
                .required()
                .led_names[87],
            "RGB Strip 3"
        );
        assert_eq!(
            description(Model::Pro17, &EMPTY_LAYOUT)
                .required()
                .led_names[84],
            "Key: Num Lock"
        );
        assert_eq!(
            description(Model::Dial, &EMPTY_LAYOUT)
                .required()
                .device_type,
            DeviceType::Unknown
        );
        assert_eq!(
            description(Model::Dial, &EMPTY_LAYOUT).required().led_names[88],
            "RGB Strip 4"
        );
        assert_eq!(
            description(Model::Pro20, &EMPTY_LAYOUT)
                .required()
                .device_type,
            DeviceType::Keypad
        );
        assert_eq!(
            description(Model::LightBoard, &EMPTY_LAYOUT),
            Err(LayoutError::MissingFlash)
        );
    }

    #[test]
    fn direct_packets_match_native_offsets_grb_delays_and_zero_tails() {
        let packets = direct_packets(Model::Pro68, &colors(68)).required();
        assert_eq!(packets.len(), 4);
        assert_eq!(packets[0].report.as_bytes()[0], 0);
        assert_eq!(
            &packets[0].report.as_bytes()[1..5],
            &[0x10, 0x10, 0x00, 0x20]
        );
        assert_eq!(packets[0].delay_after, Some(COLOR_PACKET_DELAY));
        assert_eq!(packets[1].report.as_bytes()[1], 0x11);
        assert_eq!(
            &packets[1].report.as_bytes()[2..5],
            &[0x10 + 21, 21, 0x20 + 21]
        );
        assert_eq!(packets[2].report.as_bytes()[1], 0x12);
        assert_eq!(packets[2].delay_after, Some(Duration::from_millis(2)));
        assert_eq!(packets[3].report.as_bytes()[1], 0x13);
        assert_eq!(packets[3].delay_after, None);
        assert_eq!(
            &packets[3].report.as_bytes()[2..5],
            &[0x10 + 63, 63, 0x20 + 63]
        );
        assert!(
            packets[3].report.as_bytes()[17..]
                .iter()
                .all(|byte| *byte == 0)
        );
        assert_eq!(packets[3].report.as_bytes().len(), 65);

        let compact = direct_packets(Model::Pro42, &colors(42)).required();
        assert_eq!(compact.len(), 2);
        assert_eq!(compact[0].delay_after, Some(COLOR_PACKET_DELAY));
        assert_eq!(compact[1].delay_after, None);
        assert_eq!(compact[1].report.as_bytes()[1], 0x11);

        let pad = direct_packets(Model::Pro17, &colors(85)).required();
        assert_eq!(pad.len(), 1);
        assert_eq!(pad[0].report.as_bytes()[1], 0x10);
        assert_eq!(&pad[0].report.as_bytes()[2..5], &[0x10 + 68, 68, 0x20 + 68]);
        assert_eq!(
            &pad[0].report.as_bytes()[50..53],
            &[0x10 + 84, 84, 0x20 + 84]
        );
        assert!(pad[0].report.as_bytes()[53..].iter().all(|byte| *byte == 0));
        assert!(
            pad[0].report.as_bytes()[2..]
                .windows(3)
                .all(|chunk| chunk != [0x10, 0, 0x20])
        );

        let touch = direct_packets(Model::Touch17, &colors(88)).required();
        let twenty = direct_packets(Model::Pro20, &colors(88)).required();
        assert_eq!(touch, twenty);
        assert_eq!(
            &touch[0].report.as_bytes()[59..62],
            &[0x10 + 87, 87, 0x20 + 87]
        );
        assert!(
            touch[0].report.as_bytes()[62..]
                .iter()
                .all(|byte| *byte == 0)
        );

        let mut dial_colors = vec![Rgb8::new(0xFF, 0, 0); 89];
        dial_colors[85] = Rgb8::new(1, 2, 3);
        dial_colors[86] = Rgb8::new(4, 5, 6);
        dial_colors[87] = Rgb8::new(7, 8, 9);
        dial_colors[88] = Rgb8::new(10, 11, 12);
        let dial = direct_packets(Model::Dial, &dial_colors).required();
        assert_eq!(
            &dial[0].report.as_bytes()[..14],
            &[0x00, 0x10, 2, 1, 3, 5, 4, 6, 8, 7, 9, 11, 10, 12]
        );
        assert!(
            dial[0].report.as_bytes()[14..]
                .iter()
                .all(|byte| *byte == 0)
        );

        assert!(direct_packets(Model::Pro68, &colors(67)).is_err());
        assert!(direct_packets(Model::Pro42, &colors(43)).is_err());
    }

    #[test]
    fn hub_packets_preserve_extra_zero_chunk_and_32_packet_cap() {
        let empty = direct_packets(Model::HubGreen, &[]).required();
        assert_eq!(empty.len(), 1);
        assert_eq!(empty[0].report.as_bytes(), &[0; REPORT_LEN]);

        let exact = direct_packets(Model::LightBoard, &colors(20)).required();
        assert_eq!(exact.len(), 2);
        assert_eq!(exact[0].report.as_bytes()[1], 0);
        assert_eq!(&exact[0].report.as_bytes()[2..5], &[0x10, 0, 0x20]);
        assert_eq!(exact[1].report.as_bytes()[1], 1);
        assert!(
            exact[1].report.as_bytes()[2..]
                .iter()
                .all(|byte| *byte == 0)
        );
        assert!(exact.iter().all(|packet| packet.delay_after.is_none()));

        let short = direct_packets(Model::HubBlue, &colors(19)).required();
        assert_eq!(short.len(), 1);
        assert_eq!(
            &short[0].report.as_bytes()[56..62],
            &[0x10 + 18, 18, 0x20 + 18, 0, 0, 0]
        );
        assert!(
            short[0].report.as_bytes()[62..]
                .iter()
                .all(|byte| *byte == 0)
        );

        let full = direct_packets(Model::HubGreen, &vec![Rgb8::new(9, 8, 7); 640]).required();
        assert_eq!(full.len(), 32);
        assert_eq!(full[31].report.as_bytes()[1], 31);
        assert_eq!(&full[31].report.as_bytes()[2..5], &[8, 9, 7]);
        let mut overflow_colors = vec![Rgb8::new(1, 2, 3); 641];
        overflow_colors[640] = Rgb8::new(0xAA, 0xBB, 0xCC);
        let overflow = direct_packets(Model::HubBlue, &overflow_colors).required();
        assert_eq!(overflow.len(), 32);
        assert!(overflow.iter().all(|packet| {
            !packet
                .report
                .as_bytes()
                .windows(3)
                .any(|chunk| chunk == [0xBB, 0xAA, 0xCC])
        }));
    }

    #[test]
    fn control_packets_match_native_bytes_and_channel_timing() {
        let reads = light_board_read_requests();
        assert_eq!(&reads[0].as_bytes()[..4], &[0x00, 0x85, 0x00, 60]);
        assert!(reads[0].as_bytes()[4..].iter().all(|byte| *byte == 0));
        assert_eq!(&reads[1].as_bytes()[..4], &[0x00, 0x85, 60, 60]);
        assert_eq!(&reads[2].as_bytes()[..4], &[0x00, 0x85, 120, 8]);
        assert_eq!(restore_builtin_effect().as_bytes()[1], 0xFF);
        assert!(
            restore_builtin_effect()
                .as_bytes()
                .iter()
                .enumerate()
                .all(|(index, byte)| { *byte == u8::from(index == 1) * 0xFF })
        );
        assert_eq!(read_lengths_request().as_bytes()[1], 0x87);

        let table = ChannelTable::new([1, 2, 3, 4, 5, 6, 7, 8]);
        let program = program_channel(Model::HubGreen, table, 0, 9).required();
        assert_eq!(program.delay_after_command, Some(CHANNEL_COMMIT_DELAY));
        assert_eq!(program.read_back.as_bytes()[1], 0x87);
        assert_eq!(program.command.as_bytes()[1], 0x86);
        assert_eq!(program.command.as_bytes()[2], 0);
        assert_eq!(
            &program.command.as_bytes()[3..19],
            &[
                0x00, 0x09, 0x00, 0x02, 0x00, 0x03, 0x00, 0x04, 0x00, 0x05, 0x00, 0x06, 0x00, 0x07,
                0x00, 0x08
            ]
        );
        assert!(
            program.command.as_bytes()[19..]
                .iter()
                .all(|byte| *byte == 0)
        );

        let measured = program_channel(Model::HubGreen, table, 3, 637).required();
        assert_eq!(measured.command.as_bytes()[1], 0x88);
        assert!(
            measured
                .command
                .as_bytes()
                .iter()
                .skip(2)
                .all(|byte| *byte == 0)
        );
        assert_eq!(measured.delay_after_command, None);

        let blue = program_channel(Model::HubBlue, table, 3, 637).required();
        assert_eq!(blue.command.as_bytes()[1], 0x86);
        assert_eq!(&blue.command.as_bytes()[9..11], &[0x02, 0x7D]);
        assert_eq!(blue.delay_after_command, Some(Duration::from_millis(50)));
        assert_eq!(
            program_channel(Model::Pro68, table, 0, 1),
            Err(PacketError::NotHub)
        );
        assert_eq!(
            program_channel(Model::HubBlue, table, 8, 1),
            Err(PacketError::Channel(8))
        );
    }

    #[test]
    fn parsers_use_native_read_offsets() {
        let mut reports = [[0; REPORT_LEN]; 3];
        reports[0][3] = 0x20;
        reports[0][62] = 0x59;
        reports[1][3] = 0x60;
        reports[1][62] = 0x77;
        reports[2][3] = 100;
        reports[2][10] = 0x2A;
        let flash = parse_light_board_reports(&reports).required();
        assert_eq!(flash[0], 0x20);
        assert_eq!(flash[59], 0x59);
        assert_eq!(flash[60], 0x60);
        assert_eq!(flash[119], 0x77);
        assert_eq!(flash[120], 100);
        assert_eq!(flash[127], 0x2A);
        assert_eq!(flash[2], 0);

        let mut lengths = [0; REPORT_LEN];
        lengths[1] = 0x87;
        lengths[2] = 0x01;
        lengths[3] = 0x02;
        lengths[17] = 0x08;
        let table = parse_channel_report(&lengths).required();
        assert_eq!(table.lengths(), [0x0102, 0, 0, 0, 0, 0, 0, 0x0008]);
        assert_eq!(table.to_wire()[0], 0x01);
    }

    fn flash_with(
        opcode: &[u8],
        scale: u8,
        rotation: u8,
        bias_x: u8,
        bias_y: u8,
        height: u8,
        width: u8,
    ) -> [u8; DATA_FLASH_LEN] {
        let mut flash = [0; DATA_FLASH_LEN];
        flash[..opcode.len()].copy_from_slice(opcode);
        flash[120] = scale;
        flash[121] = rotation;
        flash[122] = bias_x;
        flash[123] = bias_y;
        flash[124] = height;
        flash[125] = width;
        flash
    }

    fn placed(map: &LightBoardMap) -> Vec<(usize, u16)> {
        map.cells
            .iter()
            .enumerate()
            .filter_map(|(index, led)| led.map(|led| (index, led)))
            .collect()
    }

    #[test]
    fn light_board_geometry_matches_native_placements() {
        let hex = light_board_map(&flash_with(&[0x20], 100, 21, 0, 0, 16, 16)).required();
        assert_eq!(hex.led_count, 6);
        assert_eq!(placed(&hex), vec![(18, 5), (23, 3), (36, 4)]);

        let end = light_board_map(&flash_with(&[0xE0], 100, 21, 0, 0, 8, 8)).required();
        assert_eq!(end.led_count, 0);
        assert!(placed(&end).is_empty());

        let triangle = light_board_map(&flash_with(
            &[0x04],
            50,
            9,
            u8::from_ne_bytes((-2_i8).to_ne_bytes()),
            3,
            10,
            10,
        ))
        .required();
        assert_eq!(triangle.led_count, 3);
        assert!(placed(&triangle).is_empty());

        let square = light_board_map(&flash_with(&[0x08], 100, 0, 0, 0, 20, 12)).required();
        assert_eq!(square.led_count, 4);
        assert_eq!(placed(&square), vec![(23, 0), (143, 1), (274, 3), (394, 2)]);

        let child = light_board_map(&flash_with(&[0x21, 0x04], 100, 21, 0, 0, 32, 32)).required();
        assert_eq!(child.led_count, 9);
        assert_eq!(placed(&child), vec![(34, 8), (39, 6), (68, 7)]);

        let input = LayoutInput {
            hub_lengths: &[],
            light_board_flash: Some(&flash_with(&[0x20], 100, 21, 0, 0, 16, 16)),
        };
        let zones = zone_layouts(Model::LightBoard, &input).required();
        assert_eq!(zones.len(), 1);
        assert_eq!(zones[0].name, "RGB HUB CH1");
        assert_eq!(zones[0].kind, ZoneKind::Matrix);
        assert_eq!((zones[0].matrix_height, zones[0].matrix_width), (16, 16));
        assert_eq!(zones[0].leds_count, 6);
        assert_eq!(zones[0].matrix.len(), 256);
        assert_eq!(zones[0].matrix[18], Some(5));
        assert_eq!(zones[0].led_names[0], "RGB HUB CH1, LED 1");
        assert_eq!(zones[0].led_names[5], "RGB HUB CH1, LED 6");
        let described = description(Model::LightBoard, &input).required();
        assert_eq!(described.device_type, DeviceType::Accessory);
        assert_eq!(described.led_names.len(), 6);
    }

    #[test]
    fn hub_zones_use_channel_lengths_and_configurable_flags() {
        let input = LayoutInput {
            hub_lengths: &[2, 0, 1, 4],
            light_board_flash: None,
        };
        let zones = zone_layouts(Model::HubGreen, &input).required();
        assert_eq!(zones.len(), 4);
        assert_eq!(zones[0].leds_max, 637);
        assert_eq!(zones[0].leds_min, 0);
        assert_eq!(zones[0].flags, 0x3E);
        assert_eq!(zones[0].kind, ZoneKind::Linear);
        assert!(zones[0].matrix.is_empty());
        assert_eq!(zones[1].led_names, Vec::<String>::new());
        assert_eq!(zones[2].name, "RGB HUB CH3");
        assert_eq!(zones[3].led_names.len(), 4);
        let described = description(Model::HubGreen, &input).required();
        assert_eq!(described.device_type, DeviceType::LedStrip);
        assert_eq!(described.zone_names.len(), 4);
        assert_eq!(described.led_names.len(), 7);
        assert_eq!(described.led_names[0], "RGB HUB CH1, LED 1");
        assert_eq!(described.led_names[2], "RGB HUB CH3, LED 1");

        let blue = LayoutInput {
            hub_lengths: &[0; 8],
            light_board_flash: None,
        };
        let blue_zones = zone_layouts(Model::HubBlue, &blue).required();
        assert_eq!(blue_zones.len(), 8);
        assert_eq!(blue_zones[7].name, "RGB HUB CH8");
        assert_eq!(blue_zones[7].leds_max, 633);
        assert!(zone_layouts(Model::HubGreen, &EMPTY_LAYOUT).is_err());
    }
}
