#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    ExactWriteError, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter,
    send_feature, write_exact,
};

pub const HYPERX_VID: u16 = 0x0951;
pub const HP_VID: u16 = 0x03F0;
pub const REPORT_LEN: usize = 65;
pub const ELITE_REPORT_LEN: usize = 264;
pub const ORIGINS_LED_COUNT: usize = 107;
pub const ORIGINS_CORE_LED_COUNT: usize = 89;
pub const ORIGINS_60_LED_COUNT: usize = 71;
pub const ORIGINS_65_LED_COUNT: usize = 77;
pub const ORIGINS_2_65_LED_COUNT: usize = 74;
pub const ELITE_LED_COUNT: usize = 128;
pub const ELITE_KEY_COUNT: usize = 106;
pub const ELITE_EXTENDED_COUNT: usize = 22;
pub const FPS_LED_COUNT: usize = 106;
pub const ELITE2_LED_COUNT: usize = 128;
pub const EVE_LED_COUNT: usize = 10;
pub const ORIGINS_CORE_COLOR_BUF_LEN: usize = 380;
pub const ORIGINS_CORE_PAYLOAD: usize = 60;
pub const ELITE_CHANNEL_DELAY: Duration = Duration::from_millis(5);
pub const FPS_CHANNEL_DELAY: Duration = Duration::from_millis(10);

const ORIGINS_PID: u16 = 0x16E5;
const ORIGINS_HP_PID: u16 = 0x0591;
const ORIGINS_CORE_PID: u16 = 0x16E6;
const ORIGINS_CORE_HP_PID: u16 = 0x098F;
const ORIGINS_60_PID: u16 = 0x1734;
const ORIGINS_60_HP_PID: u16 = 0x0C8E;
const ORIGINS_65_HP_PID: u16 = 0x038F;
const ORIGINS_2_65_HP_PID: u16 = 0x0CC2;
const ELITE_PID: u16 = 0x16BE;
const ELITE2_PID: u16 = 0x1711;
const ELITE2_HP_PID: u16 = 0x058F;
const FPS_PID: u16 = 0x16DC;
const EVE_1800_HP_PID: u16 = 0x08C2;

const ORIGINS_SKIPS: [usize; 19] = [
    23, 29, 41, 47, 59, 70, 71, 87, 88, 93, 99, 100, 102, 108, 113, 114, 120, 123, 124,
];
const ELITE2_SKIPS: [usize; 16] = [
    23, 29, 41, 47, 70, 71, 76, 77, 87, 88, 93, 99, 100, 102, 108, 113,
];

pub const ORIGINS_CORE_LED_VALUES: [u8; ORIGINS_CORE_LED_COUNT] = [
    0, 1, 2, 3, 4, 5, 6, 7, 48, 49, 50, 51, 52, 53, 54, 55, 8, 9, 10, 11, 12, 13, 14, 15, 16, 56,
    57, 58, 59, 60, 61, 62, 63, 17, 18, 19, 20, 21, 22, 23, 24, 64, 65, 66, 67, 68, 69, 70, 71, 72,
    25, 26, 27, 28, 29, 30, 31, 32, 73, 74, 75, 76, 77, 78, 33, 34, 35, 36, 37, 38, 39, 40, 79, 80,
    81, 82, 84, 85, 41, 42, 43, 45, 86, 87, 88, 89, 90, 91, 92,
];

const ELITE_KEYS: [u8; ELITE_KEY_COUNT] = [
    0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17,
    0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x20, 0x21, 0x22, 0x23, 0x24, 0x26, 0x27, 0x28, 0x29,
    0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x37, 0x38, 0x39, 0x3A, 0x3B,
    0x3C, 0x3E, 0x3F, 0x41, 0x44, 0x45, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x51, 0x54,
    0x55, 0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5E, 0x5F, 0x61, 0x64, 0x65, 0x68, 0x69, 0x6A, 0x6B, 0x6C,
    0x6E, 0x6F, 0x74, 0x75, 0x78, 0x79, 0x7A, 0x7B, 0x7C, 0x7D, 0x7E, 0x7F, 0x81, 0x84, 0x85, 0x88,
    0x89, 0x8A, 0x8B, 0x8C, 0x8D, 0x8E, 0x8F, 0x91, 0x94, 0x95,
];

const ELITE_EXTENDED_RED: [u8; ELITE_EXTENDED_COUNT] = [
    0x08, 0x48, 0x88, 0x09, 0x89, 0x0A, 0x8A, 0x0B, 0x8B, 0x0C, 0x8C, 0x0D, 0x8D, 0x0E, 0x8F, 0x8E,
    0x0F, 0x4F, 0x92, 0x13, 0x93, 0x12,
];
const ELITE_EXTENDED_GRN: [u8; ELITE_EXTENDED_COUNT] = [
    0x29, 0x28, 0x78, 0x19, 0x79, 0x1A, 0x7A, 0x1B, 0x7B, 0x1C, 0x7C, 0x1D, 0x7D, 0x1E, 0x6E, 0x7E,
    0x1F, 0x6F, 0x82, 0x23, 0x83, 0x22,
];
const ELITE_EXTENDED_BLU: [u8; ELITE_EXTENDED_COUNT] = [
    0x39, 0x38, 0x68, 0x3A, 0x69, 0x2A, 0x6A, 0x2B, 0x6B, 0x2C, 0x6C, 0x2D, 0x6D, 0x2E, 0x5E, 0x5D,
    0x2F, 0x5F, 0x72, 0x33, 0x73, 0x32,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    Origins,
    OriginsCore,
    Origins60,
    Origins65,
    Origins2_65,
    Elite,
    Elite2,
    Fps,
    Eve1800,
}

impl Protocol {
    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::Origins => ORIGINS_LED_COUNT,
            Self::OriginsCore => ORIGINS_CORE_LED_COUNT,
            Self::Origins60 => ORIGINS_60_LED_COUNT,
            Self::Origins65 => ORIGINS_65_LED_COUNT,
            Self::Origins2_65 => ORIGINS_2_65_LED_COUNT,
            Self::Elite => ELITE_LED_COUNT,
            Self::Elite2 => ELITE2_LED_COUNT,
            Self::Fps => FPS_LED_COUNT,
            Self::Eve1800 => EVE_LED_COUNT,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HyperXKeyboardModel {
    pub name: &'static str,
    pub matcher: HidDeviceMatch,
    pub protocol: Protocol,
}

impl HyperXKeyboardModel {
    #[must_use]
    pub const fn led_count(self) -> usize {
        self.protocol.led_count()
    }
}

const fn model_i(
    name: &'static str,
    vendor_id: u16,
    product_id: u16,
    interface_number: i32,
    protocol: Protocol,
) -> HyperXKeyboardModel {
    HyperXKeyboardModel {
        name,
        matcher: HidDeviceMatch {
            vendor_id,
            product_id,
            interface_number: Some(interface_number),
            usage_page: None,
            usage: None,
        },
        protocol,
    }
}

const fn model_ip(
    name: &'static str,
    vendor_id: u16,
    product_id: u16,
    interface_number: i32,
    usage_page: u16,
    protocol: Protocol,
) -> HyperXKeyboardModel {
    HyperXKeyboardModel {
        name,
        matcher: HidDeviceMatch {
            vendor_id,
            product_id,
            interface_number: Some(interface_number),
            usage_page: Some(usage_page),
            usage: None,
        },
        protocol,
    }
}

const ORIGINS_CORE: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins Core",
    HYPERX_VID,
    ORIGINS_CORE_PID,
    2,
    Protocol::OriginsCore,
);
const ORIGINS_CORE_HP: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins Core (HP)",
    HP_VID,
    ORIGINS_CORE_HP_PID,
    2,
    Protocol::OriginsCore,
);
const ORIGINS_2_65_HP: HyperXKeyboardModel = model_i(
    "HyperX Origins 2 65 (HP)",
    HP_VID,
    ORIGINS_2_65_HP_PID,
    3,
    Protocol::Origins2_65,
);
const ELITE: HyperXKeyboardModel = model_ip(
    "HyperX Alloy Elite RGB",
    HYPERX_VID,
    ELITE_PID,
    2,
    0xFF01,
    Protocol::Elite,
);
const FPS: HyperXKeyboardModel = model_ip(
    "HyperX Alloy FPS RGB",
    HYPERX_VID,
    FPS_PID,
    2,
    0xFF01,
    Protocol::Fps,
);
const EVE_1800: HyperXKeyboardModel = model_i(
    "HyperX Eve 1800 (HP)",
    HP_VID,
    EVE_1800_HP_PID,
    2,
    Protocol::Eve1800,
);

#[cfg(target_os = "windows")]
const ORIGINS: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins",
    HYPERX_VID,
    ORIGINS_PID,
    3,
    Protocol::Origins,
);
#[cfg(not(target_os = "windows"))]
const ORIGINS: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins",
    HYPERX_VID,
    ORIGINS_PID,
    0,
    Protocol::Origins,
);

#[cfg(target_os = "windows")]
const ORIGINS_HP: HyperXKeyboardModel = model_ip(
    "HyperX Alloy Origins (HP)",
    HP_VID,
    ORIGINS_HP_PID,
    3,
    0xFF90,
    Protocol::Origins,
);
#[cfg(not(target_os = "windows"))]
const ORIGINS_HP: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins (HP)",
    HP_VID,
    ORIGINS_HP_PID,
    0,
    Protocol::Origins,
);

#[cfg(target_os = "windows")]
const ORIGINS_60: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins 60",
    HYPERX_VID,
    ORIGINS_60_PID,
    3,
    Protocol::Origins60,
);
#[cfg(not(target_os = "windows"))]
const ORIGINS_60: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins 60",
    HYPERX_VID,
    ORIGINS_60_PID,
    0,
    Protocol::Origins60,
);

#[cfg(target_os = "windows")]
const ORIGINS_60_HP: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins 60 (HP)",
    HP_VID,
    ORIGINS_60_HP_PID,
    3,
    Protocol::Origins60,
);
#[cfg(not(target_os = "windows"))]
const ORIGINS_60_HP: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins 60 (HP)",
    HP_VID,
    ORIGINS_60_HP_PID,
    0,
    Protocol::Origins60,
);

#[cfg(target_os = "windows")]
const ORIGINS_65_HP: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins 65 (HP)",
    HP_VID,
    ORIGINS_65_HP_PID,
    3,
    Protocol::Origins65,
);
#[cfg(not(target_os = "windows"))]
const ORIGINS_65_HP: HyperXKeyboardModel = model_i(
    "HyperX Alloy Origins 65 (HP)",
    HP_VID,
    ORIGINS_65_HP_PID,
    0,
    Protocol::Origins65,
);

#[cfg(target_os = "windows")]
const ELITE2: HyperXKeyboardModel = model_ip(
    "HyperX Alloy Elite 2",
    HYPERX_VID,
    ELITE2_PID,
    3,
    0xFF90,
    Protocol::Elite2,
);
#[cfg(not(target_os = "windows"))]
const ELITE2: HyperXKeyboardModel = model_i(
    "HyperX Alloy Elite 2",
    HYPERX_VID,
    ELITE2_PID,
    0,
    Protocol::Elite2,
);

#[cfg(target_os = "windows")]
const ELITE2_HP: HyperXKeyboardModel = model_ip(
    "HyperX Alloy Elite 2 (HP)",
    HP_VID,
    ELITE2_HP_PID,
    3,
    0xFF90,
    Protocol::Elite2,
);
#[cfg(not(target_os = "windows"))]
const ELITE2_HP: HyperXKeyboardModel = model_i(
    "HyperX Alloy Elite 2 (HP)",
    HP_VID,
    ELITE2_HP_PID,
    0,
    Protocol::Elite2,
);

pub const MODELS: [HyperXKeyboardModel; 13] = [
    ORIGINS,
    ORIGINS_HP,
    ORIGINS_CORE,
    ORIGINS_CORE_HP,
    ORIGINS_60,
    ORIGINS_60_HP,
    ORIGINS_65_HP,
    ORIGINS_2_65_HP,
    ELITE,
    ELITE2,
    ELITE2_HP,
    FPS,
    EVE_1800,
];

pub const MATCHES: [HidDeviceMatch; 13] = [
    MODELS[0].matcher,
    MODELS[1].matcher,
    MODELS[2].matcher,
    MODELS[3].matcher,
    MODELS[4].matcher,
    MODELS[5].matcher,
    MODELS[6].matcher,
    MODELS[7].matcher,
    MODELS[8].matcher,
    MODELS[9].matcher,
    MODELS[10].matcher,
    MODELS[11].matcher,
    MODELS[12].matcher,
];

pub const DETECTORS: [HyperXKeyboardModel; 13] = MODELS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidColorCount {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for InvalidColorCount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "HyperX keyboard expected {} colors, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for InvalidColorCount {}

#[derive(Debug)]
pub enum Error<E> {
    ColorCount(InvalidColorCount),
    Feature(E),
    Output(ExactWriteError<E>),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::Feature(error) => write!(formatter, "HyperX keyboard feature failed: {error}"),
            Self::Output(error) => write!(formatter, "HyperX keyboard output failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ColorCount(error) => Some(error),
            Self::Feature(error) => Some(error),
            Self::Output(error) => Some(error),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DirectFrame {
    Feature65(OutputReport<REPORT_LEN>),
    Feature264(OutputReport<ELITE_REPORT_LEN>),
    Output65(OutputReport<REPORT_LEN>),
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<HyperXKeyboardModel> {
    MODELS
        .iter()
        .copied()
        .find(|model| model.matcher.matches(endpoint))
}

fn require_colors(colors: &[Rgb8], expected: usize) -> Result<(), InvalidColorCount> {
    if colors.len() == expected {
        Ok(())
    } else {
        Err(InvalidColorCount {
            expected,
            actual: colors.len(),
        })
    }
}

fn report65(bytes: [u8; REPORT_LEN]) -> DirectFrame {
    DirectFrame::Feature65(OutputReport::from_array(bytes))
}

fn output65(bytes: [u8; REPORT_LEN]) -> DirectFrame {
    DirectFrame::Output65(OutputReport::from_array(bytes))
}

fn report264(bytes: &[u8; ELITE_REPORT_LEN]) -> DirectFrame {
    DirectFrame::Feature264(OutputReport::from_array(*bytes))
}

fn origins_init(packet_count: u8) -> [u8; REPORT_LEN] {
    let mut buf = [0; REPORT_LEN];
    buf[1] = 0x04;
    buf[2] = 0xF2;
    buf[9] = packet_count;
    buf
}

fn elite2_init() -> [u8; REPORT_LEN] {
    let mut buf = [0; REPORT_LEN];
    buf[1] = 0x04;
    buf[2] = 0xF2;
    buf
}

fn pack_81_rgb(colors: &[Rgb8]) -> [u8; REPORT_LEN] {
    let mut buf = [0; REPORT_LEN];
    for (index, color) in colors.iter().take(16).enumerate() {
        let offset = index * 4;
        buf[offset + 1] = 0x81;
        buf[offset + 2] = color.r;
        buf[offset + 3] = color.g;
        buf[offset + 4] = color.b;
    }
    buf
}

fn insert_skips(colors: &[Rgb8], skips: &[usize]) -> Vec<Rgb8> {
    let mut padded = colors.to_vec();
    for &index in skips {
        padded.insert(index, Rgb8::BLACK);
    }
    padded
}

fn chunked_81_packets(colors: &[Rgb8], packet_count: usize) -> Vec<[u8; REPORT_LEN]> {
    let mut remaining = colors;
    let mut packets = Vec::with_capacity(packet_count);
    for _ in 0..packet_count {
        if remaining.len() > 16 {
            packets.push(pack_81_rgb(&remaining[..16]));
            remaining = &remaining[16..];
        } else if remaining.is_empty() {
            packets.push(pack_81_rgb(&[Rgb8::BLACK]));
        } else {
            packets.push(pack_81_rgb(remaining));
            remaining = &[];
        }
    }
    packets
}

fn origins_family_frames(
    colors: &[Rgb8],
    skips: &[usize],
    init_count: u8,
    packet_count: usize,
) -> Vec<DirectFrame> {
    let padded = if skips.is_empty() {
        colors.to_vec()
    } else {
        insert_skips(colors, skips)
    };
    let mut frames = Vec::with_capacity(packet_count + 1);
    frames.push(report65(origins_init(init_count)));
    for packet in chunked_81_packets(&padded, packet_count) {
        frames.push(report65(packet));
    }
    frames
}

fn elite2_color_packets(colors: &[Rgb8]) -> [[u8; REPORT_LEN]; 9] {
    let mut packets = [[0; REPORT_LEN]; 9];
    let mut buf = [0; REPORT_LEN];
    let mut buf_idx = 1;
    let mut color_idx = 0;
    let mut packets_sent = 0;
    let mut skipped = 0;
    let mut skip_idx = 0;
    while color_idx < colors.len() {
        buf[buf_idx] = 0x81;
        if ELITE2_SKIPS[skip_idx] == color_idx + skipped {
            skip_idx += 1;
            if skip_idx >= ELITE2_SKIPS.len() {
                skip_idx = 0;
            }
            skipped += 1;
        } else {
            buf[buf_idx + 1] = colors[color_idx].r;
            buf[buf_idx + 2] = colors[color_idx].g;
            buf[buf_idx + 3] = colors[color_idx].b;
            color_idx += 1;
        }
        buf_idx += 4;
        if buf_idx >= REPORT_LEN || color_idx == colors.len() {
            packets[packets_sent] = buf;
            buf = [0; REPORT_LEN];
            buf_idx = 1;
            packets_sent += 1;
        }
    }
    packets
}

fn elite_channel_report(channel: u8, colors: &[Rgb8]) -> [u8; ELITE_REPORT_LEN] {
    let mut buf = [0; ELITE_REPORT_LEN];
    buf[0] = 0x07;
    buf[1] = 0x16;
    buf[2] = channel;
    buf[3] = 0xA0;
    for (index, color) in colors.iter().take(ELITE_KEY_COUNT).enumerate() {
        let slot = usize::from(ELITE_KEYS[index]);
        buf[slot] = match channel {
            0x01 => color.r,
            0x02 => color.g,
            _ => color.b,
        };
    }
    buf
}

fn elite_extended_report(colors: &[Rgb8]) -> [u8; ELITE_REPORT_LEN] {
    let mut ext = [0; 150];
    for index in 0..ELITE_EXTENDED_COUNT {
        let color = colors[ELITE_KEY_COUNT + index];
        ext[usize::from(ELITE_EXTENDED_RED[index])] = color.r;
        ext[usize::from(ELITE_EXTENDED_GRN[index])] = color.g;
        ext[usize::from(ELITE_EXTENDED_BLU[index])] = color.b;
    }
    let mut buf = [0; ELITE_REPORT_LEN];
    buf[0] = 0x07;
    buf[1] = 0x16;
    buf[2] = 0x04;
    buf[3] = 0xA0;
    buf[0x08..0x94].copy_from_slice(&ext[0x08..0x94]);
    buf
}

fn origins_2_init() -> [u8; REPORT_LEN] {
    let mut buf = [0; REPORT_LEN];
    buf[0] = 0x44;
    buf[1] = 0x01;
    buf[2] = 0x04;
    buf
}

fn origins_2_color_packet(seq: u8, colors: &[Rgb8]) -> [u8; REPORT_LEN] {
    let mut buf = [0; REPORT_LEN];
    buf[0] = 0x44;
    buf[1] = 0x02;
    buf[2] = seq;
    for (index, color) in colors.iter().take(20).enumerate() {
        let offset = 4 + index * 3;
        buf[offset] = color.r;
        buf[offset + 1] = color.g;
        buf[offset + 2] = color.b;
    }
    buf
}

fn origins_core_color_buf(colors: &[Rgb8]) -> [u8; ORIGINS_CORE_COLOR_BUF_LEN] {
    let mut color_buf = [0; ORIGINS_CORE_COLOR_BUF_LEN];
    for (led_index, color) in colors.iter().enumerate() {
        let color_idx = usize::from(ORIGINS_CORE_LED_VALUES[led_index]);
        let segment = (color_idx / 12) * 48;
        let sector = ((color_idx / 6) & 1) * 8;
        let sequence = color_idx % 6;
        let pos = segment + sector + sequence;
        color_buf[pos] = color.g;
        color_buf[pos + 16] = color.r;
        color_buf[pos + 32] = color.b;
    }
    color_buf
}

fn origins_core_packets(colors: &[Rgb8]) -> Vec<[u8; REPORT_LEN]> {
    let color_buf = origins_core_color_buf(colors);
    let mut packets = Vec::new();
    let mut sent = 0;
    let mut seq = 0_u8;
    while sent < ORIGINS_CORE_COLOR_BUF_LEN {
        let payload = (ORIGINS_CORE_COLOR_BUF_LEN - sent).min(ORIGINS_CORE_PAYLOAD);
        let mut packet = [0; REPORT_LEN];
        packet[1] = 0xA2;
        packet[2] = seq;
        packet[4] = u8::try_from(payload).unwrap_or(u8::MAX);
        packet[5..5 + payload].copy_from_slice(&color_buf[sent..sent + payload]);
        packets.push(packet);
        sent += payload;
        seq += 1;
    }
    packets
}

/// Builds native Direct frames. No HID I/O.
///
/// # Errors
///
/// Returns [`InvalidColorCount`] when `colors.len()` is not the model's LED count.
pub fn direct_frames(
    model: HyperXKeyboardModel,
    colors: &[Rgb8],
) -> Result<Vec<DirectFrame>, InvalidColorCount> {
    require_colors(colors, model.led_count())?;
    Ok(match model.protocol {
        Protocol::Origins => origins_family_frames(colors, &ORIGINS_SKIPS, 0x09, 9),
        Protocol::Origins60 | Protocol::Origins65 => origins_family_frames(colors, &[], 0x05, 5),
        Protocol::Elite2 => {
            let mut frames = vec![report65(elite2_init())];
            frames.extend(elite2_color_packets(colors).into_iter().map(report65));
            frames
        }
        Protocol::Elite => vec![
            report264(&elite_channel_report(0x01, colors)),
            report264(&elite_channel_report(0x02, colors)),
            report264(&elite_channel_report(0x03, colors)),
            report264(&elite_extended_report(colors)),
        ],
        Protocol::Fps => vec![
            report264(&elite_channel_report(0x01, colors)),
            report264(&elite_channel_report(0x02, colors)),
            report264(&elite_channel_report(0x03, colors)),
        ],
        Protocol::Origins2_65 => {
            let mut frames = vec![output65(origins_2_init())];
            let mut remaining = colors;
            for seq in 0..4_u8 {
                if remaining.len() > 20 {
                    frames.push(output65(origins_2_color_packet(seq, &remaining[..20])));
                    remaining = &remaining[20..];
                } else if remaining.is_empty() {
                    frames.push(output65(origins_2_color_packet(seq, &[Rgb8::BLACK])));
                } else {
                    frames.push(output65(origins_2_color_packet(seq, remaining)));
                    remaining = &[];
                }
            }
            frames
        }
        Protocol::Eve1800 => vec![
            output65(origins_2_init()),
            output65(origins_2_color_packet(0, colors)),
        ],
        Protocol::OriginsCore => origins_core_packets(colors)
            .into_iter()
            .map(output65)
            .collect(),
    })
}

/// Sends native Direct packets for `model`.
///
/// Feature reports stay on `hid_send_feature_report` paths. Output reports stay
/// on `hid_write` paths. Wrong color counts return before any write.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any HID write when the color count is
/// wrong. Returns [`Error::Feature`] or [`Error::Output`] for a transport failure.
pub fn apply_direct<W, E>(
    writer: &mut W,
    model: HyperXKeyboardModel,
    colors: &[Rgb8],
) -> Result<(), Error<E>>
where
    W: FeatureWriter<REPORT_LEN, Error = E>
        + FeatureWriter<ELITE_REPORT_LEN, Error = E>
        + OutputWriter<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let frames = direct_frames(model, colors).map_err(Error::ColorCount)?;
    let delay = match model.protocol {
        Protocol::Elite => Some(ELITE_CHANNEL_DELAY),
        Protocol::Fps => Some(FPS_CHANNEL_DELAY),
        _ => None,
    };
    let last = frames.len().saturating_sub(1);
    for (index, frame) in frames.into_iter().enumerate() {
        match frame {
            DirectFrame::Feature65(report) => {
                send_feature(writer, &report).map_err(Error::Feature)?;
            }
            DirectFrame::Feature264(report) => {
                send_feature(writer, &report).map_err(Error::Feature)?;
            }
            DirectFrame::Output65(report) => {
                write_exact(writer, &report).map_err(Error::Output)?;
            }
        }
        if let Some(pause) = delay
            && index != last
        {
            thread::sleep(pause);
        }
    }
    Ok(())
}

#[must_use]
pub fn description(model: HyperXKeyboardModel) -> ControllerDescription {
    let led_names = (1..=model.led_count())
        .map(|index| format!("LED {index}"))
        .collect();
    ControllerDescription {
        name: model.name.into(),
        vendor: "HyperX".into(),
        description: format!("{} Keyboard Device", model.name),
        device_type: DeviceType::Keyboard,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0xFFFF,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Keyboard".into()],
        led_names,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct Recording {
        feature65: Vec<[u8; REPORT_LEN]>,
        feature264: Vec<[u8; ELITE_REPORT_LEN]>,
        output65: Vec<[u8; REPORT_LEN]>,
    }

    impl FeatureWriter<REPORT_LEN> for Recording {
        type Error = Infallible;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.feature65.push(*report.as_bytes());
            Ok(())
        }
    }

    impl FeatureWriter<ELITE_REPORT_LEN> for Recording {
        type Error = Infallible;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<ELITE_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.feature264.push(*report.as_bytes());
            Ok(())
        }
    }

    impl OutputWriter<REPORT_LEN> for Recording {
        type Error = Infallible;

        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.output65.push(*report.as_bytes());
            Ok(REPORT_LEN)
        }
    }

    struct Closed;

    impl FeatureWriter<REPORT_LEN> for Closed {
        type Error = Infallible;

        fn send_feature_report(
            &mut self,
            _report: &OutputReport<REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            panic!("must not write")
        }
    }

    impl FeatureWriter<ELITE_REPORT_LEN> for Closed {
        type Error = Infallible;

        fn send_feature_report(
            &mut self,
            _report: &OutputReport<ELITE_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            panic!("must not write")
        }
    }

    impl OutputWriter<REPORT_LEN> for Closed {
        type Error = Infallible;

        fn write_output(
            &mut self,
            _report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            panic!("must not write")
        }
    }

    fn endpoint(matcher: HidDeviceMatch) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"hyperx-keyboard-test"[..]),
            matcher.vendor_id,
            matcher.product_id,
            matcher.interface_number.unwrap_or(7),
            matcher.usage_page.unwrap_or(0x1234),
            matcher.usage.unwrap_or(0x5678),
            None,
            None,
            None,
        )
    }

    fn sample(count: usize) -> Vec<Rgb8> {
        (0..count)
            .map(|index| {
                Rgb8::new(
                    u8::try_from(index & 0xFF).unwrap_or(u8::MAX),
                    u8::try_from((index * 3) & 0xFF).unwrap_or(u8::MAX),
                    u8::try_from((index * 7) & 0xFF).unwrap_or(u8::MAX),
                )
            })
            .collect()
    }

    fn model_for(protocol: Protocol) -> HyperXKeyboardModel {
        MODELS
            .iter()
            .copied()
            .find(|model| model.protocol == protocol)
            .expect("protocol registered")
    }

    fn as_feature65(frame: &DirectFrame) -> &[u8; REPORT_LEN] {
        match frame {
            DirectFrame::Feature65(report) => report.as_bytes(),
            _ => panic!("expected feature 65"),
        }
    }

    fn as_feature264(frame: &DirectFrame) -> &[u8; ELITE_REPORT_LEN] {
        match frame {
            DirectFrame::Feature264(report) => report.as_bytes(),
            _ => panic!("expected feature 264"),
        }
    }

    fn as_output65(frame: &DirectFrame) -> &[u8; REPORT_LEN] {
        match frame {
            DirectFrame::Output65(report) => report.as_bytes(),
            _ => panic!("expected output 65"),
        }
    }

    #[test]
    fn every_native_detector_matches() {
        assert_eq!(MODELS.len(), 13);
        assert_eq!(MATCHES.len(), 13);
        for model in MODELS {
            let found = match_model(&endpoint(model.matcher));
            assert_eq!(found, Some(model), "{}", model.name);
            assert!(matches(&endpoint(model.matcher)));
        }
    }

    #[test]
    fn detector_negatives_per_class() {
        for model in MODELS {
            let matcher = model.matcher;
            let mut wrong_iface = matcher;
            wrong_iface.interface_number =
                Some(matcher.interface_number.unwrap_or(0).wrapping_add(1));
            assert!(
                match_model(&endpoint(wrong_iface)).is_none(),
                "{} iface",
                model.name
            );

            let mut other_vendor = matcher;
            other_vendor.vendor_id ^= 0x0001;
            assert!(
                match_model(&endpoint(other_vendor)).is_none(),
                "{} vid",
                model.name
            );

            let mut other_product = matcher;
            other_product.product_id ^= 0x0001;
            assert!(
                match_model(&endpoint(other_product)).is_none(),
                "{} pid",
                model.name
            );

            if matcher.usage_page.is_some() {
                let mut wrong_page = matcher;
                wrong_page.usage_page = Some(0x0001);
                assert!(
                    match_model(&endpoint(wrong_page)).is_none(),
                    "{} usage page",
                    model.name
                );
            }
        }
    }

    #[test]
    fn windows_and_linux_iface_split_is_encoded() {
        let origins = model_for(Protocol::Origins);
        let elite2 = model_for(Protocol::Elite2);
        #[cfg(target_os = "windows")]
        {
            assert_eq!(origins.matcher.interface_number, Some(3));
            assert_eq!(ORIGINS_HP.matcher.usage_page, Some(0xFF90));
            assert_eq!(elite2.matcher.interface_number, Some(3));
            assert_eq!(elite2.matcher.usage_page, Some(0xFF90));
            assert_eq!(ORIGINS_60.matcher.interface_number, Some(3));
        }
        #[cfg(not(target_os = "windows"))]
        {
            assert_eq!(origins.matcher.interface_number, Some(0));
            assert_eq!(ORIGINS_HP.matcher.usage_page, None);
            assert_eq!(elite2.matcher.interface_number, Some(0));
            assert_eq!(elite2.matcher.usage_page, None);
            assert_eq!(ORIGINS_60.matcher.interface_number, Some(0));
        }
        assert_eq!(ORIGINS_CORE.matcher.interface_number, Some(2));
        assert_eq!(ORIGINS_2_65_HP.matcher.interface_number, Some(3));
        assert_eq!(ELITE.matcher.usage_page, Some(0xFF01));
        assert_eq!(FPS.matcher.usage_page, Some(0xFF01));
        assert_eq!(EVE_1800.matcher.interface_number, Some(2));
    }

    #[test]
    fn apply_direct_rejects_wrong_color_count_on_closed_writer() {
        for model in MODELS {
            let error = apply_direct(&mut Closed, model, &[]).unwrap_err();
            match error {
                Error::ColorCount(count) => {
                    assert_eq!(count.expected, model.led_count());
                    assert_eq!(count.actual, 0);
                }
                other => panic!("expected color count, got {other:?}"),
            }
        }
    }

    #[test]
    fn origins_direct_is_feature_init_plus_nine_color_packets() {
        let colors = sample(ORIGINS_LED_COUNT);
        let frames = direct_frames(ORIGINS, &colors).unwrap();
        assert_eq!(frames.len(), 10);
        let init = as_feature65(&frames[0]);
        assert_eq!(init[1], 0x04);
        assert_eq!(init[2], 0xF2);
        assert_eq!(init[9], 0x09);
        let first = as_feature65(&frames[1]);
        assert_eq!(first[1], 0x81);
        assert_eq!(&first[2..5], &[colors[0].r, colors[0].g, colors[0].b]);
        let second = as_feature65(&frames[2]);
        let skip_slot = (23 - 16) * 4;
        assert_eq!(second[1 + skip_slot], 0x81);
        assert_eq!(&second[2 + skip_slot..5 + skip_slot], &[0, 0, 0]);
        assert!(matches!(frames[9], DirectFrame::Feature65(_)));
        assert!(
            frames
                .iter()
                .all(|frame| matches!(frame, DirectFrame::Feature65(_)))
        );
    }

    #[test]
    fn origins_60_and_65_use_five_feature_packets() {
        let frames60 = direct_frames(ORIGINS_60, &sample(ORIGINS_60_LED_COUNT)).unwrap();
        let frames65 = direct_frames(ORIGINS_65_HP, &sample(ORIGINS_65_LED_COUNT)).unwrap();
        assert_eq!(frames60.len(), 6);
        assert_eq!(frames65.len(), 6);
        assert_eq!(as_feature65(&frames60[0])[9], 0x05);
        assert_eq!(as_feature65(&frames65[0])[9], 0x05);
    }

    #[test]
    fn elite2_direct_is_feature_init_plus_nine_packets() {
        let colors = sample(ELITE2_LED_COUNT);
        let frames = direct_frames(ELITE2, &colors).unwrap();
        assert_eq!(frames.len(), 10);
        let init = as_feature65(&frames[0]);
        assert_eq!((init[1], init[2], init[9]), (0x04, 0xF2, 0x00));
        let first = as_feature65(&frames[1]);
        assert_eq!(first[1], 0x81);
        assert_eq!(&first[2..5], &[colors[0].r, colors[0].g, colors[0].b]);
        let second = as_feature65(&frames[2]);
        let skip_slot = (23 - 16) * 4;
        assert_eq!(&second[2 + skip_slot..5 + skip_slot], &[0, 0, 0]);
        assert!(
            frames
                .iter()
                .all(|frame| matches!(frame, DirectFrame::Feature65(_)))
        );
    }

    #[test]
    fn elite_direct_is_four_264_feature_channel_reports() {
        let colors = sample(ELITE_LED_COUNT);
        let frames = direct_frames(ELITE, &colors).unwrap();
        assert_eq!(frames.len(), 4);
        for (index, channel) in [0x01_u8, 0x02, 0x03, 0x04].into_iter().enumerate() {
            let report = as_feature264(&frames[index]);
            assert_eq!(report[0], 0x07);
            assert_eq!(report[1], 0x16);
            assert_eq!(report[2], channel);
            assert_eq!(report[3], 0xA0);
        }
        let red = as_feature264(&frames[0]);
        assert_eq!(red[usize::from(ELITE_KEYS[0])], colors[0].r);
        let ext = as_feature264(&frames[3]);
        assert_eq!(ext[usize::from(ELITE_EXTENDED_RED[0])], colors[106].r);
        assert_eq!(ext[usize::from(ELITE_EXTENDED_GRN[0])], colors[106].g);
        assert_eq!(ext[usize::from(ELITE_EXTENDED_BLU[0])], colors[106].b);
    }

    #[test]
    fn fps_direct_is_three_264_feature_channel_reports() {
        let colors = sample(FPS_LED_COUNT);
        let frames = direct_frames(FPS, &colors).unwrap();
        assert_eq!(frames.len(), 3);
        assert!(
            frames
                .iter()
                .all(|frame| matches!(frame, DirectFrame::Feature264(_)))
        );
        assert_eq!(
            as_feature264(&frames[0])[usize::from(ELITE_KEYS[1])],
            colors[1].r
        );
    }

    #[test]
    fn origins_2_65_direct_is_output_init_plus_four_rgb_packets() {
        let colors = sample(ORIGINS_2_65_LED_COUNT);
        let frames = direct_frames(ORIGINS_2_65_HP, &colors).unwrap();
        assert_eq!(frames.len(), 5);
        let init = as_output65(&frames[0]);
        assert_eq!(&init[..4], &[0x44, 0x01, 0x04, 0x00]);
        let first = as_output65(&frames[1]);
        assert_eq!(&first[..4], &[0x44, 0x02, 0x00, 0x00]);
        assert_eq!(&first[4..7], &[colors[0].r, colors[0].g, colors[0].b]);
        assert_eq!(as_output65(&frames[4])[2], 3);
        assert!(
            frames
                .iter()
                .all(|frame| matches!(frame, DirectFrame::Output65(_)))
        );
    }

    #[test]
    fn eve_direct_is_output_init_plus_one_color_packet() {
        let colors = sample(EVE_LED_COUNT);
        let frames = direct_frames(EVE_1800, &colors).unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(&as_output65(&frames[0])[..4], &[0x44, 0x01, 0x04, 0x00]);
        let color = as_output65(&frames[1]);
        assert_eq!(&color[..4], &[0x44, 0x02, 0x00, 0x00]);
        assert_eq!(&color[4..7], &[colors[0].r, colors[0].g, colors[0].b]);
        assert_eq!(
            &color[4 + 9 * 3..4 + 10 * 3],
            &[colors[9].r, colors[9].g, colors[9].b]
        );
    }

    #[test]
    fn origins_core_direct_is_output_a2_chunks() {
        let colors = sample(ORIGINS_CORE_LED_COUNT);
        let frames = direct_frames(ORIGINS_CORE, &colors).unwrap();
        assert_eq!(frames.len(), 7);
        let first = as_output65(&frames[0]);
        assert_eq!(first[1], 0xA2);
        assert_eq!(first[2], 0);
        assert_eq!(first[4], 60);
        let last = as_output65(&frames[6]);
        assert_eq!(last[2], 6);
        assert_eq!(last[4], 20);
        let buf = origins_core_color_buf(&colors);
        assert_eq!(buf[0], colors[0].g);
        assert_eq!(buf[16], colors[0].r);
        assert_eq!(buf[32], colors[0].b);
        assert!(
            frames
                .iter()
                .all(|frame| matches!(frame, DirectFrame::Output65(_)))
        );
    }

    #[test]
    fn apply_direct_writes_feature_or_output_without_mixing() {
        let mut origins = Recording::default();
        apply_direct(&mut origins, ORIGINS, &sample(ORIGINS_LED_COUNT)).unwrap();
        assert_eq!(origins.feature65.len(), 10);
        assert_eq!(origins.feature264.len(), 0);
        assert_eq!(origins.output65.len(), 0);

        let mut elite = Recording::default();
        apply_direct(&mut elite, ELITE, &sample(ELITE_LED_COUNT)).unwrap();
        assert_eq!(elite.feature264.len(), 4);
        assert_eq!(elite.feature65.len(), 0);
        assert_eq!(elite.output65.len(), 0);

        let mut core = Recording::default();
        apply_direct(&mut core, ORIGINS_CORE, &sample(ORIGINS_CORE_LED_COUNT)).unwrap();
        assert_eq!(core.output65.len(), 7);
        assert_eq!(core.feature65.len(), 0);
        assert_eq!(core.feature264.len(), 0);
    }
}
