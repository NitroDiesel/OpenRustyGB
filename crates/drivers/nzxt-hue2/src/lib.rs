#![forbid(unsafe_code)]

pub mod plus;

/// The 2024 Plus protocol uses 512-byte packets and can save settings.
/// Keep these endpoints out of the standard family writer.
pub const DEDICATED_LIGHTING: &[(HidDeviceMatch, &str)] =
    &[(matcher(0x3014), "NZXT Kraken 2024 Plus")];

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription,
    Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport, OutputWriter,
    write_exact,
};

pub const VENDOR_ID: u16 = 0x1E71;
pub const REPORT_LEN: usize = 64;
pub const MAX_LEDS: usize = 40;
pub const MAX_EFFECT_COLORS: usize = 8;
pub const DEVICES_PER_CHANNEL: usize = 6;
pub const MAX_RGB_CHANNELS: usize = 6;
pub const DIRECT_GROUP_LEDS: usize = 20;

pub const HUE_2_PID: u16 = 0x2001;
pub const HUE_2_AMBIENT_PID: u16 = 0x2002;
pub const MOTHERBOARD_DEVICE_PID: u16 = 0x2005;
pub const MOTHERBOARD_DEVICE_2_PID: u16 = 0x200B;
pub const SMART_DEVICE_V2_PID: u16 = 0x2006;
pub const SMART_DEVICE_V2_1_PID: u16 = 0x200D;
pub const SMART_DEVICE_V2_2_PID: u16 = 0x200F;
pub const KRAKEN_X3_SERIES_PID: u16 = 0x2007;
pub const KRAKEN_X3_SERIES_RGB_PID: u16 = 0x2014;
pub const KRAKEN_2024_ELITE_SERIES_RGB_PID: u16 = 0x3012;
pub const RGB_FAN_CONTROLLER_PID: u16 = 0x2009;
pub const RGB_FAN_CONTROLLER2_PID: u16 = 0x2010;
pub const RGB_FAN_CONTROLLER3_PID: u16 = 0x200E;
pub const RGB_FAN_CONTROLLER4_PID: u16 = 0x2011;
pub const RGB_FAN_CONTROLLER5_PID: u16 = 0x2019;
pub const RGB_FAN_CONTROLLER6_PID: u16 = 0x2020;
pub const RGB_FAN_CONTROLLER7_PID: u16 = 0x201F;
pub const RGB_FAN_CONTROLLER8_PID: u16 = 0x2022;
pub const RGB_FAN_CONTROLLER9_PID: u16 = 0x201B;
pub const RGB_CONTROLLER_1_PID: u16 = 0x2012;
pub const RGB_CONTROLLER_2_PID: u16 = 0x2021;

pub const CHANNEL_ALL: u8 = 0x00;
pub const CHANNEL_1: u8 = 0x01;
pub const CHANNEL_2: u8 = 0x02;
pub const CHANNEL_3: u8 = 0x03;
pub const CHANNEL_4: u8 = 0x04;
pub const CHANNEL_5: u8 = 0x05;
pub const CHANNEL_6: u8 = 0x06;

pub const SPEED_SLOWEST: u8 = 0x00;
pub const SPEED_SLOW: u8 = 0x01;
pub const SPEED_NORMAL: u8 = 0x02;
pub const SPEED_FAST: u8 = 0x03;
pub const SPEED_FASTEST: u8 = 0x04;

pub const MODE_FIXED: u8 = 0x00;
pub const MODE_FADING: u8 = 0x01;
pub const MODE_SPECTRUM: u8 = 0x02;
pub const MODE_MARQUEE: u8 = 0x03;
pub const MODE_COVER_MARQUEE: u8 = 0x04;
pub const MODE_ALTERNATING: u8 = 0x05;
pub const MODE_PULSING: u8 = 0x06;
pub const MODE_BREATHING: u8 = 0x07;
pub const MODE_CANDLE: u8 = 0x08;
pub const MODE_STARRY_NIGHT: u8 = 0x09;
pub const MODE_RAINBOW_FLOW: u8 = 0x0B;
pub const MODE_SUPER_RAINBOW: u8 = 0x0C;
pub const MODE_RAINBOW_PULSE: u8 = 0x0D;
pub const MODE_DIRECT: u32 = 0xFFFF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceSpec {
    pub product_id: u16,
    pub name: &'static str,
    pub rgb_channels: u8,
    pub fan_channels: u8,
    pub use_2023_effects: bool,
}

pub const DEVICES: &[DeviceSpec] = &[
    DeviceSpec {
        product_id: RGB_FAN_CONTROLLER_PID,
        name: "NZXT RGB & Fan Controller",
        rgb_channels: 2,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: RGB_FAN_CONTROLLER2_PID,
        name: "NZXT RGB & Fan Controller",
        rgb_channels: 2,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: RGB_FAN_CONTROLLER3_PID,
        name: "NZXT RGB & Fan Controller",
        rgb_channels: 2,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: RGB_FAN_CONTROLLER4_PID,
        name: "NZXT RGB & Fan Controller",
        rgb_channels: 6,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: RGB_FAN_CONTROLLER5_PID,
        name: "NZXT RGB & Fan Controller",
        rgb_channels: 6,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: RGB_FAN_CONTROLLER6_PID,
        name: "NZXT RGB & Fan Controller",
        rgb_channels: 6,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: RGB_FAN_CONTROLLER7_PID,
        name: "NZXT RGB & Fan Controller",
        rgb_channels: 6,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: RGB_FAN_CONTROLLER8_PID,
        name: "NZXT RGB & Fan Controller 2024",
        rgb_channels: 6,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: RGB_FAN_CONTROLLER9_PID,
        name: "NZXT B650E Motherboard",
        rgb_channels: 6,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: HUE_2_PID,
        name: "NZXT Hue 2",
        rgb_channels: 4,
        fan_channels: 0,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: HUE_2_AMBIENT_PID,
        name: "NZXT Hue 2 Ambient",
        rgb_channels: 2,
        fan_channels: 0,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: MOTHERBOARD_DEVICE_PID,
        name: "NZXT Hue 2 Motherboard",
        rgb_channels: 2,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: MOTHERBOARD_DEVICE_2_PID,
        name: "NZXT Hue 2 Motherboard",
        rgb_channels: 2,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: KRAKEN_X3_SERIES_PID,
        name: "NZXT Kraken X3 Series",
        rgb_channels: 3,
        fan_channels: 0,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: KRAKEN_X3_SERIES_RGB_PID,
        name: "NZXT Kraken X3 Series RGB",
        rgb_channels: 3,
        fan_channels: 0,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: KRAKEN_2024_ELITE_SERIES_RGB_PID,
        name: "NZXT Kraken 2024 ELITE Series RGB",
        rgb_channels: 2,
        fan_channels: 2,
        use_2023_effects: true,
    },
    DeviceSpec {
        product_id: RGB_CONTROLLER_1_PID,
        name: "NZXT RGB Controller",
        rgb_channels: 3,
        fan_channels: 0,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: RGB_CONTROLLER_2_PID,
        name: "NZXT RGB Controller",
        rgb_channels: 3,
        fan_channels: 0,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: SMART_DEVICE_V2_PID,
        name: "NZXT Smart Device V2",
        rgb_channels: 2,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: SMART_DEVICE_V2_1_PID,
        name: "NZXT Smart Device V2",
        rgb_channels: 2,
        fan_channels: 3,
        use_2023_effects: false,
    },
    DeviceSpec {
        product_id: SMART_DEVICE_V2_2_PID,
        name: "NZXT Smart Device V2",
        rgb_channels: 2,
        fan_channels: 3,
        use_2023_effects: false,
    },
];

#[must_use]
pub const fn matcher(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VENDOR_ID,
        product_id,
        interface_number: None,
        usage_page: None,
        usage: None,
    }
}

#[must_use]
pub fn match_device(endpoint: &HidEndpointInfo) -> Option<DeviceSpec> {
    if endpoint.vendor_id != VENDOR_ID {
        return None;
    }
    DEVICES
        .iter()
        .copied()
        .find(|device| device.product_id == endpoint.product_id)
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_device(endpoint).is_some()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Accessory {
    pub id: u8,
    pub led_count: u8,
    pub name: &'static str,
}

#[must_use]
pub const fn accessory(id: u8) -> Option<Accessory> {
    let (led_count, name) = match id {
        0x01 => (10, "Hue 1 strip"),
        0x02 => (8, "Aer 1 fan"),
        0x04 => (10, "Hue 2 strip (10 LEDs)"),
        0x05 => (8, "Hue 2 strip (8 LEDs)"),
        0x06 => (6, "Hue 2 strip (6 LEDs)"),
        0x08 => (14, "Hue 2 Cable Comb (14 LEDs)"),
        0x09 => (15, "Hue 2 Underglow (300mm) (15 LEDs)"),
        0x0A => (10, "Hue 2 Underglow (200mm) (10 LEDs)"),
        0x0B => (8, "Aer 2 fan (120mm)"),
        0x0C => (8, "Aer 2 fan (140mm)"),
        0x10 => (8, "Kraken X3 ring"),
        0x11 => (1, "Kraken X3 logo"),
        0x13 => (18, "F120 fan (120mm)"),
        0x14 => (18, "F140 fan (140mm)"),
        0x15 => (20, "F120 Duo fan (120mm)"),
        0x16 => (20, "F140 Duo fan (140mm)"),
        0x17 => (8, "F120 Core fan (120mm)"),
        0x18 => (8, "F140 Core fan (140mm)"),
        0x19 => (8, "F120 Core fan case version (120mm)"),
        0x1D => (24, "F360 Core fan case version (360mm)"),
        0x1E => (24, "Kraken Elite Ring"),
        0x1F => (24, "F420 Core fan case version"),
        _ => return None,
    };
    Some(Accessory {
        id,
        led_count,
        name,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChannelTopology {
    pub led_count: usize,
    pub device_ids: [u8; DEVICES_PER_CHANNEL],
    pub device_led_counts: [u8; DEVICES_PER_CHANNEL],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Identity {
    pub firmware_version: String,
    pub spec: DeviceSpec,
    pub channels: Vec<ChannelTopology>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Effect<'a> {
    pub mode: u8,
    pub speed: u8,
    pub direction_left: bool,
    pub colors: &'a [Rgb8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PacketError {
    TooManyColors(usize),
    TooManyEffectColors(usize),
}

impl fmt::Display for PacketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyColors(count) => {
                write!(
                    f,
                    "NZXT Hue 2 supports at most {MAX_LEDS} colors, got {count}"
                )
            }
            Self::TooManyEffectColors(count) => {
                write!(
                    f,
                    "NZXT Hue 2 effects support at most {MAX_EFFECT_COLORS} colors, got {count}"
                )
            }
        }
    }
}

impl std::error::Error for PacketError {}

#[derive(Debug)]
pub enum ProtocolError<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    Packet(PacketError),
    InvalidChannel(u8),
    InvalidFanChannel(u8),
}

impl<E: fmt::Display> fmt::Display for ProtocolError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "HID transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(f, "short HID write: expected {expected}, got {actual}")
            }
            Self::Packet(error) => write!(f, "{error}"),
            Self::InvalidChannel(channel) => {
                write!(f, "NZXT Hue 2 RGB channel {channel} is out of range")
            }
            Self::InvalidFanChannel(channel) => {
                write!(f, "NZXT Hue 2 fan channel {channel} is out of range")
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for ProtocolError<E> {}

impl<E> From<ExactWriteError<E>> for ProtocolError<E> {
    fn from(error: ExactWriteError<E>) -> Self {
        match error {
            ExactWriteError::Transport(error) => Self::Transport(error),
            ExactWriteError::ShortWrite { expected, actual } => {
                Self::ShortWrite { expected, actual }
            }
        }
    }
}

impl<E> From<PacketError> for ProtocolError<E> {
    fn from(error: PacketError) -> Self {
        Self::Packet(error)
    }
}

#[must_use]
pub const fn channel_bit(channel: u8) -> u8 {
    match 1_u8.checked_shl(channel as u32) {
        Some(bit) => bit,
        None => 0,
    }
}

fn pack_grb(dst: &mut [u8], colors: &[Rgb8]) {
    for (index, color) in colors.iter().enumerate() {
        let offset = index * 3;
        dst[offset] = color.g;
        dst[offset + 1] = color.r;
        dst[offset + 2] = color.b;
    }
}

#[must_use]
pub const fn firmware_request() -> [u8; REPORT_LEN] {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[0] = 0x10;
    bytes[1] = 0x01;
    bytes
}

#[must_use]
pub const fn device_list_request() -> [u8; REPORT_LEN] {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[0] = 0x20;
    bytes[1] = 0x03;
    bytes
}

#[must_use]
pub const fn apply_report(channel: u8) -> [u8; REPORT_LEN] {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[0x00] = 0x22;
    bytes[0x01] = 0xA0;
    bytes[0x02] = channel_bit(channel);
    bytes[0x04] = 0x01;
    bytes[0x07] = 0x28;
    bytes[0x0A] = 0x80;
    bytes[0x0C] = 0x32;
    bytes[0x0F] = 0x01;
    bytes
}

#[must_use]
pub fn fan_report(port: u8, speed: u8) -> [u8; REPORT_LEN] {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[0x00] = 0x62;
    bytes[0x01] = 0x01;
    bytes[0x02] = channel_bit(port);
    let speed_index = 3 + usize::from(port);
    if speed_index < REPORT_LEN {
        bytes[speed_index] = speed;
    }
    bytes
}

#[must_use]
pub fn parse_firmware_version(report: &[u8; REPORT_LEN]) -> Option<String> {
    if report[0] == 0x11 && report[1] == 0x01 {
        Some(format!(
            "{}.{}.{}",
            report[0x11], report[0x12], report[0x13]
        ))
    } else {
        None
    }
}

#[must_use]
pub fn parse_channels(report: &[u8; REPORT_LEN], rgb_channels: u8) -> Option<Vec<ChannelTopology>> {
    if report[0] != 0x21 || report[1] != 0x03 {
        return None;
    }
    let mut channels = Vec::with_capacity(usize::from(rgb_channels));
    for channel in 0..rgb_channels {
        let start = 0x0F + (usize::from(channel) * DEVICES_PER_CHANNEL);
        let mut device_ids = [0_u8; DEVICES_PER_CHANNEL];
        let mut device_led_counts = [0_u8; DEVICES_PER_CHANNEL];
        let mut led_count = 0_usize;
        for slot in 0..DEVICES_PER_CHANNEL {
            let id = report[start + slot];
            let leds = accessory(id).map_or(0, |info| info.led_count);
            device_ids[slot] = id;
            device_led_counts[slot] = leds;
            led_count += usize::from(leds);
        }
        channels.push(ChannelTopology {
            led_count,
            device_ids,
            device_led_counts,
        });
    }
    Some(channels)
}

#[must_use]
pub fn parse_fan_status(report: &[u8; REPORT_LEN], fan_channels: u8) -> Option<Vec<(u8, u16)>> {
    if report[0] != 0x67 || report[1] != 0x02 {
        return None;
    }
    let mut fans = Vec::with_capacity(usize::from(fan_channels));
    for fan_idx in 0..usize::from(fan_channels) {
        let cmd = report[40 + fan_idx];
        let rpm = u16::from_le_bytes([report[24 + (2 * fan_idx)], report[25 + (2 * fan_idx)]]);
        fans.push((cmd, rpm));
    }
    Some(fans)
}

/// Serializes native Direct packets plus the apply report for one RGB channel.
///
/// # Errors
/// Returns [`PacketError::TooManyColors`] when more than 40 colors are supplied.
pub fn direct_reports(channel: u8, colors: &[Rgb8]) -> Result<Vec<[u8; REPORT_LEN]>, PacketError> {
    if colors.len() > MAX_LEDS {
        return Err(PacketError::TooManyColors(colors.len()));
    }
    let mut reports = Vec::with_capacity(3);
    let first_count = colors.len().min(DIRECT_GROUP_LEDS);
    reports.push(direct_group(channel, 0, &colors[..first_count]));
    if colors.len() > DIRECT_GROUP_LEDS {
        reports.push(direct_group(channel, 1, &colors[DIRECT_GROUP_LEDS..]));
    }
    reports.push(apply_report(channel));
    Ok(reports)
}

fn direct_group(channel: u8, group: u8, colors: &[Rgb8]) -> [u8; REPORT_LEN] {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[0x00] = 0x22;
    bytes[0x01] = 0x10 | group;
    bytes[0x02] = channel_bit(channel);
    bytes[0x03] = 0x00;
    pack_grb(&mut bytes[0x04..], colors);
    bytes
}

impl Effect<'_> {
    /// Serializes one classic `0x28` Hue 2 effect report.
    ///
    /// # Errors
    /// Returns [`PacketError::TooManyEffectColors`] when more than eight colors are supplied.
    pub fn report(self, channel: u8) -> Result<[u8; REPORT_LEN], PacketError> {
        if self.colors.len() > MAX_EFFECT_COLORS {
            return Err(PacketError::TooManyEffectColors(self.colors.len()));
        }
        let mut bytes = [0_u8; REPORT_LEN];
        bytes[0x00] = 0x28;
        bytes[0x01] = 0x03;
        bytes[0x02] = channel_bit(channel);
        bytes[0x03] = 0x28;
        bytes[0x04] = self.mode;
        bytes[0x05] = self.speed;
        bytes[0x06] = 1;
        bytes[0x07] = u8::from(self.direction_left);
        bytes[0x08] = u8::try_from(self.colors.len()).unwrap_or(0);
        pack_grb(&mut bytes[0x0A..], self.colors);
        Ok(bytes)
    }

    /// Serializes one 2023 `0x2A` Hue 2 effect report.
    ///
    /// # Errors
    /// Returns [`PacketError::TooManyEffectColors`] when more than eight colors are supplied.
    pub fn report_2023(self, channel: u8) -> Result<[u8; REPORT_LEN], PacketError> {
        if self.colors.len() > MAX_EFFECT_COLORS {
            return Err(PacketError::TooManyEffectColors(self.colors.len()));
        }
        let speed = if self.speed > SPEED_FASTEST {
            SPEED_NORMAL
        } else {
            self.speed
        };
        let (speed_data, mode_modifier) = effect_2023_speed(self.mode, usize::from(speed));
        let mut bytes = [0_u8; REPORT_LEN];
        bytes[0x00] = 0x2A;
        bytes[0x01] = 0x04;
        bytes[0x02] = channel_bit(channel);
        bytes[0x03] = bytes[0x02];
        bytes[0x04] = self.mode;
        bytes[0x05] = speed_data[0];
        bytes[0x06] = speed_data[1];
        pack_grb(&mut bytes[0x07..], self.colors);
        bytes[0x37] = if self.direction_left { 0x02 } else { 0x00 };
        bytes[0x38] = u8::try_from(self.colors.len()).unwrap_or(0);
        bytes[0x39] = mode_modifier;
        bytes[0x3A] = 0x08;
        bytes[0x3B] = 0x03;
        Ok(bytes)
    }
}

const fn effect_2023_speed(mode: u8, index: usize) -> ([u8; 2], u8) {
    match mode {
        MODE_FADING => {
            const VALUES: [[u8; 2]; 5] = [
                [0x50, 0x00],
                [0x3C, 0x00],
                [0x28, 0x00],
                [0x14, 0x00],
                [0x0A, 0x00],
            ];
            (VALUES[index], 0x08)
        }
        MODE_SPECTRUM | MODE_RAINBOW_FLOW | MODE_SUPER_RAINBOW | MODE_RAINBOW_PULSE => {
            const VALUES: [[u8; 2]; 5] = [
                [0x5E, 0x01],
                [0x2C, 0x01],
                [0xFA, 0x00],
                [0x96, 0x00],
                [0x50, 0x00],
            ];
            (VALUES[index], 0x00)
        }
        MODE_ALTERNATING => {
            const VALUES: [[u8; 2]; 5] = [
                [0x40, 0x06],
                [0x14, 0x05],
                [0xE8, 0x03],
                [0x20, 0x03],
                [0x58, 0x02],
            ];
            (VALUES[index], 0x00)
        }
        MODE_PULSING => {
            const VALUES: [[u8; 2]; 5] = [
                [0x19, 0x00],
                [0x14, 0x00],
                [0x0F, 0x00],
                [0x07, 0x00],
                [0x04, 0x00],
            ];
            (VALUES[index], 0x08)
        }
        MODE_STARRY_NIGHT => {
            const VALUES: [[u8; 2]; 5] = [
                [0x19, 0x00],
                [0x14, 0x00],
                [0x0F, 0x00],
                [0x07, 0x00],
                [0x04, 0x00],
            ];
            (VALUES[index], 0x00)
        }
        MODE_BREATHING => {
            const VALUES: [[u8; 2]; 5] = [
                [0x28, 0x00],
                [0x1E, 0x00],
                [0x14, 0x00],
                [0x0A, 0x00],
                [0x04, 0x00],
            ];
            (VALUES[index], 0x08)
        }
        _ => ([0x32, 0x00], 0x00),
    }
}

fn send_report<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    bytes: [u8; REPORT_LEN],
) -> Result<(), ProtocolError<W::Error>> {
    write_exact(writer, &OutputReport::from_array(bytes)).map_err(ProtocolError::from)
}

fn read_matching<T, E>(
    io: &mut T,
    first: u8,
    second: u8,
) -> Result<[u8; REPORT_LEN], ProtocolError<E>>
where
    T: InputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    loop {
        let mut report = [0_u8; REPORT_LEN];
        let actual = io
            .read_input(&mut report)
            .map_err(ProtocolError::Transport)?;
        if actual == REPORT_LEN && report[0] == first && report[1] == second {
            return Ok(report);
        }
    }
}

/// Performs the native constructor handshake: firmware query, then accessory topology.
/// Fan status is not queried; native `UpdateStatus` is compiled out.
///
/// # Errors
/// Returns a transport or short-write error.
pub fn initialize<T, E>(io: &mut T, spec: DeviceSpec) -> Result<Identity, ProtocolError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    send_report(io, firmware_request())?;
    let firmware_report = read_matching(io, 0x11, 0x01)?;
    let firmware_version =
        parse_firmware_version(&firmware_report).unwrap_or_else(|| "0.0.0".into());

    send_report(io, device_list_request())?;
    let topology_report = read_matching(io, 0x21, 0x03)?;
    let channels = parse_channels(&topology_report, spec.rgb_channels).unwrap_or_default();

    Ok(Identity {
        firmware_version,
        spec,
        channels,
    })
}

/// Applies serialized reports in order to an already-open HID endpoint.
///
/// # Errors
/// Returns transport or short-write errors.
pub fn apply_reports<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    reports: impl IntoIterator<Item = [u8; REPORT_LEN]>,
) -> Result<(), ProtocolError<W::Error>> {
    for report in reports {
        send_report(writer, report)?;
    }
    Ok(())
}

/// Sends Direct GRB groups and the apply packet for one RGB channel.
///
/// # Errors
/// Rejects a channel outside the device RGB count or more than 40 colors.
pub fn apply_direct<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    spec: DeviceSpec,
    channel: u8,
    colors: &[Rgb8],
) -> Result<(), ProtocolError<W::Error>> {
    if channel >= spec.rgb_channels {
        return Err(ProtocolError::InvalidChannel(channel));
    }
    let reports = direct_reports(channel, colors)?;
    apply_reports(writer, reports)
}

/// Sends one classic or 2023 effect report based on `spec.use_2023_effects`.
///
/// # Errors
/// Rejects a channel outside the device RGB count or more than eight effect colors.
pub fn apply_effect<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    spec: DeviceSpec,
    channel: u8,
    effect: Effect<'_>,
) -> Result<(), ProtocolError<W::Error>> {
    if channel >= spec.rgb_channels {
        return Err(ProtocolError::InvalidChannel(channel));
    }
    let report = if spec.use_2023_effects {
        effect.report_2023(channel)
    } else {
        effect.report(channel)
    }?;
    send_report(writer, report)
}

/// Sends a fan speed packet and discards the following input report.
///
/// # Errors
/// Rejects a fan port outside the device fan count, or a transport failure.
pub fn send_fan<T, E>(
    io: &mut T,
    spec: DeviceSpec,
    port: u8,
    speed: u8,
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    if port >= spec.fan_channels {
        return Err(ProtocolError::InvalidFanChannel(port));
    }
    send_report(io, fan_report(port, speed))?;
    let mut discarded = [0_u8; REPORT_LEN];
    io.read_input(&mut discarded)
        .map_err(ProtocolError::Transport)?;
    Ok(())
}

#[derive(Clone, Copy, Debug)]
struct ModeSpec {
    name: &'static str,
    value: u32,
    color_mode: ModeColorMode,
    has_speed: bool,
}

const MODES: &[ModeSpec] = &[
    ModeSpec {
        name: "Direct",
        value: MODE_DIRECT,
        color_mode: ModeColorMode::PerLed,
        has_speed: false,
    },
    ModeSpec {
        name: "Static",
        value: MODE_FIXED as u32,
        color_mode: ModeColorMode::ModeSpecific,
        has_speed: false,
    },
    ModeSpec {
        name: "Fading",
        value: MODE_FADING as u32,
        color_mode: ModeColorMode::ModeSpecific,
        has_speed: true,
    },
    ModeSpec {
        name: "Rainbow Wave",
        value: MODE_SPECTRUM as u32,
        color_mode: ModeColorMode::None,
        has_speed: true,
    },
    ModeSpec {
        name: "Marquee",
        value: MODE_MARQUEE as u32,
        color_mode: ModeColorMode::ModeSpecific,
        has_speed: true,
    },
    ModeSpec {
        name: "Cover Marquee",
        value: MODE_COVER_MARQUEE as u32,
        color_mode: ModeColorMode::ModeSpecific,
        has_speed: true,
    },
    ModeSpec {
        name: "Alternating",
        value: MODE_ALTERNATING as u32,
        color_mode: ModeColorMode::ModeSpecific,
        has_speed: true,
    },
    ModeSpec {
        name: "Pulsing",
        value: MODE_PULSING as u32,
        color_mode: ModeColorMode::ModeSpecific,
        has_speed: true,
    },
    ModeSpec {
        name: "Breathing",
        value: MODE_BREATHING as u32,
        color_mode: ModeColorMode::ModeSpecific,
        has_speed: true,
    },
    ModeSpec {
        name: "Candle",
        value: MODE_CANDLE as u32,
        color_mode: ModeColorMode::ModeSpecific,
        has_speed: true,
    },
    ModeSpec {
        name: "Starry Night",
        value: MODE_STARRY_NIGHT as u32,
        color_mode: ModeColorMode::ModeSpecific,
        has_speed: true,
    },
    ModeSpec {
        name: "Super Rainbow",
        value: MODE_SUPER_RAINBOW as u32,
        color_mode: ModeColorMode::None,
        has_speed: true,
    },
    ModeSpec {
        name: "Rainbow Pulse",
        value: MODE_RAINBOW_PULSE as u32,
        color_mode: ModeColorMode::None,
        has_speed: true,
    },
    ModeSpec {
        name: "Rainbow Flow",
        value: MODE_RAINBOW_FLOW as u32,
        color_mode: ModeColorMode::None,
        has_speed: true,
    },
];

#[must_use]
pub fn description(identity: &Identity) -> ControllerDescription {
    let speed = SpeedRange {
        min: u32::from(SPEED_SLOWEST),
        max: u32::from(SPEED_FASTEST),
        current: u32::from(SPEED_NORMAL),
    };
    let zone_count = usize::from(identity.spec.rgb_channels);
    let mut zone_names = Vec::with_capacity(zone_count);
    let mut led_names = Vec::new();
    for index in 0..zone_count {
        let zone = format!("Hue 2 Channel {}", index + 1);
        let leds = identity
            .channels
            .get(index)
            .map_or(0, |channel| channel.led_count);
        led_names.extend((1..=leds).map(|led| format!("{zone}, LED {led}")));
        zone_names.push(zone);
    }
    ControllerDescription {
        name: identity.spec.name.into(),
        vendor: "NZXT".into(),
        description: "NZXT Hue 2 Device".into(),
        device_type: DeviceType::LedStrip,
        modes: MODES
            .iter()
            .map(|mode| ModeDescription {
                name: mode.name.into(),
                value: mode.value,
                color_mode: mode.color_mode,
                speed: mode.has_speed.then_some(speed),
                brightness: None,
            })
            .collect(),
        zone_names,
        led_names,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(vendor_id: u16, product_id: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            std::sync::Arc::from(&b"p"[..]),
            vendor_id,
            product_id,
            1,
            0xFF00,
            1,
            None,
            None,
            None,
        )
    }

    const NATIVE_SPAWN: &[(u16, &str, u8, u8, bool)] = &[
        (0x2009, "NZXT RGB & Fan Controller", 2, 3, false),
        (0x2010, "NZXT RGB & Fan Controller", 2, 3, false),
        (0x200E, "NZXT RGB & Fan Controller", 2, 3, false),
        (0x2011, "NZXT RGB & Fan Controller", 6, 3, false),
        (0x2019, "NZXT RGB & Fan Controller", 6, 3, false),
        (0x2020, "NZXT RGB & Fan Controller", 6, 3, false),
        (0x201F, "NZXT RGB & Fan Controller", 6, 3, false),
        (0x2022, "NZXT RGB & Fan Controller 2024", 6, 3, false),
        (0x201B, "NZXT B650E Motherboard", 6, 3, false),
        (0x2001, "NZXT Hue 2", 4, 0, false),
        (0x2002, "NZXT Hue 2 Ambient", 2, 0, false),
        (0x2005, "NZXT Hue 2 Motherboard", 2, 3, false),
        (0x200B, "NZXT Hue 2 Motherboard", 2, 3, false),
        (0x2007, "NZXT Kraken X3 Series", 3, 0, false),
        (0x2014, "NZXT Kraken X3 Series RGB", 3, 0, false),
        (0x3012, "NZXT Kraken 2024 ELITE Series RGB", 2, 2, true),
        (0x2012, "NZXT RGB Controller", 3, 0, false),
        (0x2021, "NZXT RGB Controller", 3, 0, false),
        (0x2006, "NZXT Smart Device V2", 2, 3, false),
        (0x200D, "NZXT Smart Device V2", 2, 3, false),
        (0x200F, "NZXT Smart Device V2", 2, 3, false),
    ];

    #[test]
    fn detector_table_matches_native_spawn_hue_calls() {
        assert_eq!(DEVICES.len(), NATIVE_SPAWN.len());
        for (device, &(pid, name, rgb, fan, effects_2023)) in DEVICES.iter().zip(NATIVE_SPAWN) {
            assert_eq!(
                (
                    device.product_id,
                    device.name,
                    device.rgb_channels,
                    device.fan_channels,
                    device.use_2023_effects
                ),
                (pid, name, rgb, fan, effects_2023)
            );
        }
        let mut pids: Vec<_> = DEVICES.iter().map(|device| device.product_id).collect();
        let count = pids.len();
        pids.sort_unstable();
        pids.dedup();
        assert_eq!(pids.len(), count);
    }

    #[test]
    fn matcher_is_vid_pid_only() {
        let hue2 = endpoint(VENDOR_ID, HUE_2_PID);
        assert_eq!(
            match_device(&hue2).map(|device| device.rgb_channels),
            Some(4)
        );
        assert!(matches(&hue2));
        assert!(!matches(&endpoint(VENDOR_ID, 0x1714)));
        assert!(!matches(&endpoint(0x1234, HUE_2_PID)));
        let elite = match_device(&endpoint(VENDOR_ID, KRAKEN_2024_ELITE_SERIES_RGB_PID)).unwrap();
        assert!(elite.use_2023_effects);
        assert_eq!(elite.fan_channels, 2);
    }

    #[test]
    fn firmware_and_topology_parse_native_layouts() {
        let mut firmware = [0_u8; REPORT_LEN];
        firmware[0] = 0x11;
        firmware[1] = 0x01;
        firmware[0x11] = 1;
        firmware[0x12] = 2;
        firmware[0x13] = 3;
        assert_eq!(parse_firmware_version(&firmware).as_deref(), Some("1.2.3"));
        assert_eq!(parse_firmware_version(&[0; REPORT_LEN]), None);

        let mut topology = [0_u8; REPORT_LEN];
        topology[0] = 0x21;
        topology[1] = 0x03;
        topology[0x0F] = 0x04;
        topology[0x10] = 0x11;
        topology[0x15] = 0x02;
        topology[0x16] = 0xFF;
        let channels = parse_channels(&topology, 2).unwrap();
        assert_eq!(channels[0].led_count, 11);
        assert_eq!(channels[0].device_ids[0], 0x04);
        assert_eq!(channels[0].device_led_counts[1], 1);
        assert_eq!(channels[1].led_count, 8);
        assert_eq!(channels[1].device_ids[1], 0xFF);
        assert_eq!(accessory(0x1E).unwrap().name, "Kraken Elite Ring");
        assert_eq!(accessory(0x03), None);
    }

    #[test]
    fn direct_packets_are_grb_split_at_20_then_apply() {
        let colors: Vec<_> = (0_u8..21).map(|i| Rgb8::new(i, i + 1, i + 2)).collect();
        let reports = direct_reports(1, &colors).unwrap();
        assert_eq!(reports.len(), 3);
        assert_eq!(&reports[0][..4], &[0x22, 0x10, 0x02, 0x00]);
        assert_eq!(&reports[0][4..7], &[1, 0, 2]);
        assert_eq!(&reports[0][4 + 19 * 3..4 + 20 * 3], &[20, 19, 21]);
        assert_eq!(&reports[1][..4], &[0x22, 0x11, 0x02, 0x00]);
        assert_eq!(&reports[1][4..7], &[21, 20, 22]);
        assert_eq!(
            &reports[2][..16],
            &[
                0x22, 0xA0, 0x02, 0x00, 0x01, 0x00, 0x00, 0x28, 0x00, 0x00, 0x80, 0x00, 0x32, 0x00,
                0x00, 0x01
            ]
        );
        assert!(direct_reports(0, &[Rgb8::BLACK; 41]).is_err());
    }

    #[test]
    fn classic_effect_packet_matches_native_bytes() {
        let effect = Effect {
            mode: MODE_FADING,
            speed: SPEED_NORMAL,
            direction_left: true,
            colors: &[Rgb8::new(1, 2, 3)],
        };
        let report = effect.report(0).unwrap();
        assert_eq!(
            &report[..13],
            &[
                0x28,
                0x03,
                0x01,
                0x28,
                MODE_FADING,
                SPEED_NORMAL,
                1,
                1,
                1,
                0,
                2,
                1,
                3
            ]
        );
        let right = Effect {
            direction_left: false,
            colors: &[],
            ..effect
        }
        .report(3)
        .unwrap();
        assert_eq!(right[2], 0x08);
        assert_eq!(right[7], 0);
        assert_eq!(right[8], 0);
        assert!(
            Effect {
                colors: &[Rgb8::BLACK; 9],
                ..effect
            }
            .report(0)
            .is_err()
        );
    }

    #[test]
    fn effect_2023_uses_speed_tables_direction_0x02_and_clamps() {
        let colors = [Rgb8::new(1, 2, 3)];
        let fading = Effect {
            mode: MODE_FADING,
            speed: SPEED_NORMAL,
            direction_left: true,
            colors: &colors,
        }
        .report_2023(0)
        .unwrap();
        assert_eq!(
            &fading[..10],
            &[0x2A, 0x04, 0x01, 0x01, MODE_FADING, 0x28, 0x00, 2, 1, 3]
        );
        assert_eq!(fading[0x37], 0x02);
        assert_eq!(fading[0x38], 1);
        assert_eq!(fading[0x39], 0x08);
        assert_eq!(&fading[0x3A..=0x3B], &[0x08, 0x03]);

        let clamped = Effect {
            mode: MODE_FADING,
            speed: 99,
            direction_left: false,
            colors: &colors,
        }
        .report_2023(0)
        .unwrap();
        assert_eq!(&clamped[5..=6], &[0x28, 0x00]);
        assert_eq!(clamped[0x37], 0x00);

        let spectrum = Effect {
            mode: MODE_SPECTRUM,
            speed: SPEED_SLOWEST,
            direction_left: false,
            colors: &[],
        }
        .report_2023(1)
        .unwrap();
        assert_eq!(spectrum[2], 0x02);
        assert_eq!(&spectrum[5..=6], &[0x5E, 0x01]);
        assert_eq!(spectrum[0x39], 0x00);

        let pulsing = Effect {
            mode: MODE_PULSING,
            speed: SPEED_FASTEST,
            direction_left: false,
            colors: &[],
        }
        .report_2023(0)
        .unwrap();
        assert_eq!(&pulsing[5..=6], &[0x04, 0x00]);
        assert_eq!(pulsing[0x39], 0x08);

        let starry = Effect {
            mode: MODE_STARRY_NIGHT,
            speed: SPEED_FASTEST,
            direction_left: false,
            colors: &[],
        }
        .report_2023(0)
        .unwrap();
        assert_eq!(starry[0x39], 0x00);

        let fixed = Effect {
            mode: MODE_FIXED,
            speed: SPEED_NORMAL,
            direction_left: false,
            colors: &[],
        }
        .report_2023(0)
        .unwrap();
        assert_eq!(&fixed[5..=6], &[0x32, 0x00]);
    }

    #[test]
    fn fan_packet_places_speed_at_port_plus_three() {
        let bytes = fan_report(2, 50);
        assert_eq!(&bytes[..6], &[0x62, 0x01, 0x04, 0, 0, 50]);
        let status = {
            let mut report = [0_u8; REPORT_LEN];
            report[0] = 0x67;
            report[1] = 0x02;
            report[24] = 0x34;
            report[25] = 0x12;
            report[40] = 0xAB;
            parse_fan_status(&report, 1).unwrap()
        };
        assert_eq!(status, vec![(0xAB, 0x1234)]);
    }

    #[derive(Debug, Default)]
    struct FakeIo {
        writes: Vec<[u8; REPORT_LEN]>,
        reads: Vec<(usize, [u8; REPORT_LEN])>,
    }

    #[derive(Debug)]
    struct FakeError;
    impl fmt::Display for FakeError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("fake")
        }
    }
    impl std::error::Error for FakeError {}

    impl OutputWriter<REPORT_LEN> for FakeIo {
        type Error = FakeError;
        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(REPORT_LEN)
        }
    }

    impl InputReader<REPORT_LEN> for FakeIo {
        type Error = FakeError;
        fn read_input(&mut self, report: &mut [u8; REPORT_LEN]) -> Result<usize, Self::Error> {
            let (len, data) = self.reads.remove(0);
            *report = data;
            Ok(len)
        }
    }

    fn hue2_spec() -> DeviceSpec {
        *DEVICES
            .iter()
            .find(|device| device.product_id == HUE_2_PID)
            .unwrap()
    }

    #[test]
    fn initialize_discards_non_matching_reads_and_skips_fan_status() {
        let mut firmware = [0_u8; REPORT_LEN];
        firmware[0] = 0x11;
        firmware[1] = 0x01;
        firmware[0x11] = 3;
        firmware[0x12] = 4;
        firmware[0x13] = 5;
        let mut topology = [0_u8; REPORT_LEN];
        topology[0] = 0x21;
        topology[1] = 0x03;
        topology[0x0F] = 0x06;
        let mut noise = [0_u8; REPORT_LEN];
        noise[0] = 0x99;
        noise[1] = 0x01;
        let mut io = FakeIo {
            reads: vec![
                (4, [0; REPORT_LEN]),
                (REPORT_LEN, noise),
                (REPORT_LEN, firmware),
                (REPORT_LEN, topology),
            ],
            ..Default::default()
        };
        let identity = initialize(&mut io, hue2_spec()).unwrap();
        assert_eq!(&io.writes[0][..2], &[0x10, 0x01]);
        assert_eq!(&io.writes[1][..2], &[0x20, 0x03]);
        assert_eq!(io.writes.len(), 2);
        assert_eq!(identity.firmware_version, "3.4.5");
        assert_eq!(identity.channels.len(), 4);
        assert_eq!(identity.channels[0].led_count, 6);
    }

    #[test]
    fn apply_paths_write_native_packets_and_reject_bad_channels() {
        let spec = hue2_spec();
        let mut io = FakeIo::default();
        apply_direct(&mut io, spec, 0, &[Rgb8::new(9, 8, 7)]).unwrap();
        assert_eq!(io.writes.len(), 2);
        assert_eq!(&io.writes[0][..7], &[0x22, 0x10, 0x01, 0x00, 8, 9, 7]);
        assert_eq!(io.writes[1][1], 0xA0);
        assert!(apply_direct(&mut io, spec, 4, &[Rgb8::BLACK]).is_err());

        let elite = match_device(&endpoint(VENDOR_ID, KRAKEN_2024_ELITE_SERIES_RGB_PID)).unwrap();
        apply_effect(
            &mut io,
            elite,
            1,
            Effect {
                mode: MODE_BREATHING,
                speed: SPEED_SLOW,
                direction_left: false,
                colors: &[Rgb8::new(4, 5, 6)],
            },
        )
        .unwrap();
        let effect_packet = io.writes.last().unwrap();
        assert_eq!(effect_packet[0], 0x2A);
        assert_eq!(effect_packet[2], 0x02);
        assert_eq!(&effect_packet[5..=6], &[0x1E, 0x00]);

        apply_effect(
            &mut io,
            spec,
            0,
            Effect {
                mode: MODE_CANDLE,
                speed: SPEED_FAST,
                direction_left: true,
                colors: &[Rgb8::new(1, 0, 2)],
            },
        )
        .unwrap();
        let classic = io.writes.last().unwrap();
        assert_eq!(classic[0], 0x28);
        assert_eq!(classic[4], MODE_CANDLE);

        io.reads.push((REPORT_LEN, [0; REPORT_LEN]));
        let fan_spec = match_device(&endpoint(VENDOR_ID, SMART_DEVICE_V2_PID)).unwrap();
        send_fan(&mut io, fan_spec, 1, 80).unwrap();
        let fan = io.writes.last().unwrap();
        assert_eq!(&fan[..5], &[0x62, 0x01, 0x02, 0x00, 80]);
        assert!(send_fan(&mut io, spec, 0, 1).is_err());
    }

    #[test]
    fn model_preserves_mode_order_zones_and_direct_dummy_value() {
        let identity = Identity {
            firmware_version: "1.0.0".into(),
            spec: hue2_spec(),
            channels: vec![
                ChannelTopology {
                    led_count: 10,
                    device_ids: [0x04, 0, 0, 0, 0, 0],
                    device_led_counts: [10, 0, 0, 0, 0, 0],
                },
                ChannelTopology {
                    led_count: 0,
                    device_ids: [0; 6],
                    device_led_counts: [0; 6],
                },
                ChannelTopology {
                    led_count: 8,
                    device_ids: [0x0B, 0, 0, 0, 0, 0],
                    device_led_counts: [8, 0, 0, 0, 0, 0],
                },
                ChannelTopology {
                    led_count: 1,
                    device_ids: [0x11, 0, 0, 0, 0, 0],
                    device_led_counts: [1, 0, 0, 0, 0, 0],
                },
            ],
        };
        let model = description(&identity);
        assert_eq!(model.name, "NZXT Hue 2");
        assert_eq!(model.device_type, DeviceType::LedStrip);
        assert_eq!(model.modes.len(), 14);
        assert_eq!(model.modes[0].name, "Direct");
        assert_eq!(model.modes[0].value, MODE_DIRECT);
        assert_eq!(model.modes[1].name, "Static");
        assert_eq!(model.modes[13].name, "Rainbow Flow");
        assert_eq!(model.modes[13].value, u32::from(MODE_RAINBOW_FLOW));
        assert_eq!(model.zone_names.len(), 4);
        assert_eq!(model.zone_names[0], "Hue 2 Channel 1");
        assert_eq!(model.led_names.len(), 19);
        assert_eq!(model.led_names[0], "Hue 2 Channel 1, LED 1");
        assert!(model.modes[2].speed.is_some());
        assert!(model.modes[1].speed.is_none());
        assert_eq!(CHANNEL_ALL, 0);
    }
}
