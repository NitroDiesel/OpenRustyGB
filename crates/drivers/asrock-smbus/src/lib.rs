//! `ASRock` `SMBus` motherboards and one `GPU` (native `ASRockSMBusController`).
//!
//! The motherboard detector is one `I2C` detector on an `IF_MOBO_SMBUS`
//! controller whose subsystem vendor is `ASRock`. Firmware major `01`, `02`, and
//! `03` select ASR RGB, Polychrome V1, and Polychrome V2. The `GPU` row is a
//! separate PCI detector at address `0x36`. This crate does not sleep and does
//! not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// Motherboard address.
pub const MOTHERBOARD_ADDRESS: u8 = 0x6A;
/// `GPU` address.
pub const GPU_ADDRESS: u8 = 0x36;
/// `ASRock` subsystem vendor.
pub const ASROCK_SUBVENDOR: u16 = 0x1849;
/// AMD vendor.
pub const AMD_VENDOR: u16 = 0x1002;
/// Navi 48. The Steel Legend row uses this device.
pub const NAVI48: u16 = 0x7550;
/// Steel Legend subsystem device.
pub const STEEL_LEGEND_SUBDEVICE: u16 = 0x5403;

/// Vendor string.
pub const VENDOR: &str = "ASRock";
/// ASR description.
pub const DESCRIPTION_ASR: &str = "ASRock ASR RGB LED Device";
/// Polychrome V1 description.
pub const DESCRIPTION_V1: &str = "ASRock Polychrome v1 Device";
/// Polychrome V2 description.
pub const DESCRIPTION_V2: &str = "ASRock Polychrome v2 Device";
/// `GPU` description.
pub const DESCRIPTION_GPU: &str = "ASRock GPU RGB Controller";
/// `GPU` detector name.
pub const GPU_NAME: &str = "ASRock Radeon RX 9070 XT Steel Legend";
/// Registered motherboard detector name.
pub const MOTHERBOARD_DETECTOR: &str = "ASRock Motherboard SMBus Controllers";
/// `DEVICE_TYPE_MOTHERBOARD`.
pub const DEVICE_TYPE_MOTHERBOARD: i32 = 0;
/// `DEVICE_TYPE_GPU`.
pub const DEVICE_TYPE_GPU: i32 = 2;

/// Firmware register.
pub const REG_FIRMWARE: u8 = 0x00;
/// Mode register.
pub const REG_MODE: u8 = 0x30;
/// ASR LED select. V1 zone select. V2 LED select.
pub const REG_SELECT: u8 = 0x31;
/// V1 set-all. V2 LED-count register.
pub const REG_SET_ALL: u8 = 0x32;
/// V1 zone size. V2 LED configuration.
pub const REG_CONFIG: u8 = 0x33;
/// V2 color register.
pub const REG_COLOR: u8 = 0x34;
/// V1 and V2 ARGB order register. Also the V1 config-mode value.
pub const REG_ARGB: u8 = 0x35;

/// Firmware major for ASR RGB.
pub const TYPE_ASR: u8 = 0x01;
/// Firmware major for Polychrome V1.
pub const TYPE_V1: u8 = 0x02;
/// Firmware major for Polychrome V2.
pub const TYPE_V2: u8 = 0x03;

/// Shared off value.
pub const MODE_OFF: u8 = 0x10;
/// Shared static value.
pub const MODE_STATIC: u8 = 0x11;
/// Shared breathing value.
pub const MODE_BREATHING: u8 = 0x12;
/// ASR and V1 music. V2 wave uses this value.
pub const MODE_MUSIC: u8 = 0x17;
/// ASR and V1 wave.
pub const MODE_WAVE: u8 = 0x18;
/// V1 rainbow.
pub const MODE_RAINBOW_V1: u8 = 0x20;
/// V2 rainbow.
pub const MODE_RAINBOW_V2: u8 = 0x1E;
/// V2 spectrum cycle.
pub const MODE_SPECTRUM: u8 = 0x14;

/// Addressable zone index.
pub const ZONE_ADDRESSABLE: usize = 5;
/// Addressable LED index forced by V2.
pub const V2_ADDRESSABLE_LED: u8 = 0x19;
/// Maximum V1 addressable count.
pub const ARGB_MAX: u8 = 0x64;

/// Pause after an ASR, V1, or V2 block. This crate does not wait.
pub const STEP_MS: u64 = 1;
/// Pause after a `GPU` query write. This crate does not wait.
pub const GPU_GAP_MS: u64 = 20;
/// `I2C` read size used for channel discovery.
pub const BLOCK_MAX: usize = 32;

/// `GPU` channel 3.
pub const GPU_ARGB: u8 = 3;
/// `GPU` channel 6.
pub const GPU_TOP: u8 = 6;
/// `GPU` channel 7.
pub const GPU_FAN: u8 = 7;

/// `MODE_FLAG_AUTOMATIC_SAVE`.
pub const FLAG_AUTOMATIC_SAVE: u32 = 1 << 9;

/// `IF_MOBO_SMBUS` pairs. Vendor `0` matches every device. `FFFF/FFFF` matches.
pub const MOBO_SMBUS: [(u16, u16); 12] = [
    (0x1022, 0x790B),
    (0x8086, 0x3A30),
    (0x8086, 0xA123),
    (0x8086, 0x2085),
    (0x8086, 0xA2A3),
    (0x8086, 0xA323),
    (0x8086, 0x06A3),
    (0x8086, 0xA3A3),
    (0x8086, 0x43A3),
    (0x8086, 0x7AA3),
    (0x8086, 0x7A23),
    (0x8086, 0x7F23),
];

/// V1 zone names. Index 2 is PCH and index 4 is Audio.
pub const V1_ZONE_NAMES: [&str; 6] = [
    "RGB LED 1 Header",
    "RGB LED 2 Header",
    "PCH",
    "IO Cover",
    "Audio",
    "Addressable Header",
];

/// V2 zone names. Index 2 is Audio and index 3 is PCH.
pub const V2_ZONE_NAMES: [&str; 6] = [
    "RGB LED 1 Header",
    "RGB LED 2 Header",
    "Audio",
    "PCH",
    "IO Cover",
    "Addressable Header",
];

/// ASR UI modes. Music is `0x17` and wave is `0x18`.
const ASR_MODE_NAMES: &[(&str, u8)] = &[
    ("off", MODE_OFF),
    ("static", MODE_STATIC),
    ("breathing", MODE_BREATHING),
    ("strobe", 0x13),
    ("spectrum", MODE_SPECTRUM),
    ("random", 0x15),
    ("music", MODE_MUSIC),
    ("wave", MODE_WAVE),
];

/// V1 UI modes. Meteor is `0x1A`. Rainbow is `0x20`. ARGB config is not a color mode.
const V1_MODE_NAMES: &[(&str, u8)] = &[
    ("off", MODE_OFF),
    ("static", MODE_STATIC),
    ("breathing", MODE_BREATHING),
    ("strobe", 0x13),
    ("spectrum", MODE_SPECTRUM),
    ("random", 0x15),
    ("music", MODE_MUSIC),
    ("wave", MODE_WAVE),
    ("spring", 0x19),
    ("meteor", 0x1A),
    ("stack", 0x1B),
    ("cram", 0x1C),
    ("scan", 0x1D),
    ("neon", 0x1E),
    ("water", 0x1F),
    ("rainbow", MODE_RAINBOW_V1),
];

/// V2 UI modes. Wave is `0x17`. Spring is `0x18`. Rainbow is `0x1E`. There is no music mode.
const V2_MODE_NAMES: &[(&str, u8)] = &[
    ("off", MODE_OFF),
    ("static", MODE_STATIC),
    ("breathing", MODE_BREATHING),
    ("strobe", 0x13),
    ("spectrum", MODE_SPECTRUM),
    ("random", 0x15),
    ("wave", 0x17),
    ("spring", 0x18),
    ("stack", 0x19),
    ("cram", 0x1A),
    ("scan", 0x1B),
    ("neon", 0x1C),
    ("water", 0x1D),
    ("rainbow", MODE_RAINBOW_V2),
];

/// Which firmware created the controller.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BoardKind {
    /// Major `01`.
    Asr,
    /// Major `02`.
    V1,
    /// Major `03`.
    V2,
}

/// Parsed firmware. A block length other than 2 is not a controller.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Firmware {
    /// High byte of the version word. This selects the protocol.
    pub major: u8,
    /// Low byte.
    pub minor: u8,
    /// Protocol.
    pub kind: BoardKind,
}

/// One recorded transfer or pause.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BusOp {
    /// `i2c_smbus_write_block_data`. `len` can be 0.
    WriteBlock {
        /// Register.
        register: u8,
        /// Length argument.
        len: u8,
        /// Bytes inside that length.
        data: Vec<u8>,
    },
    /// `i2c_smbus_read_block_data`.
    ReadBlock {
        /// Register.
        register: u8,
    },
    /// Raw 12-byte `i2c_write_block`.
    WriteRaw {
        /// Packet.
        data: [u8; 12],
    },
    /// Native pause. This crate does not wait.
    Delay {
        /// Milliseconds.
        ms: u64,
    },
}

/// One enabled `GPU` channel.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GpuChannel {
    /// Hardware channel index.
    pub index: u8,
    /// LED count byte. The zone is still one LED.
    pub leds: u8,
    /// UI name. Unknown indexes are `Channel N`.
    pub name: String,
}

/// Rejected before a packet byte is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Zone or LED index is outside the supplied list.
    Index,
    /// Color count does not match the update.
    ColorCount,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Index => "ASRock SMBus zone or LED is outside the list",
            Self::ColorCount => "ASRock SMBus update needs a color",
        })
    }
}

impl std::error::Error for PrepareError {}

/// `IF_MOBO_SMBUS`. Vendor `0` matches. `FFFF/FFFF` matches.
#[must_use]
pub const fn mobo_smbus(vendor: u16, device: u16) -> bool {
    if vendor == 0 || (vendor == 0xFFFF && device == 0xFFFF) {
        return true;
    }
    let mut index = 0;
    while index < MOBO_SMBUS.len() {
        if MOBO_SMBUS[index].0 == vendor && MOBO_SMBUS[index].1 == device {
            return true;
        }
        index += 1;
    }
    false
}

/// Match all four PCI fields before considering an `ASRock` GPU.
#[must_use]
pub const fn match_gpu(vendor: u16, device: u16, subvendor: u16, subdevice: u16) -> bool {
    subvendor == ASROCK_SUBVENDOR
        && matches!(
            (vendor, device, subdevice),
            (AMD_VENDOR, NAVI48, STEEL_LEGEND_SUBDEVICE | 0x5414 | 0x5401)
                | (AMD_VENDOR, 0x744C, 0x5308 | 0x5304 | 0x5305 | 0x5302)
                | (AMD_VENDOR, 0x7590, 0x5407)
                | (0x8086, 0xE20B, 0x6020)
        )
}

/// Quick write result. Negative means the address is empty.
#[must_use]
pub const fn quick_accepted(result: i32) -> bool {
    result >= 0
}

/// Firmware block. The length compare is exact, so `258` is not 2.
#[must_use]
pub fn parse_firmware(length: i32, data: &[u8]) -> Option<Firmware> {
    if length != 2 || data.len() < 2 {
        return None;
    }
    let kind = match data[0] {
        TYPE_ASR => BoardKind::Asr,
        TYPE_V1 => BoardKind::V1,
        TYPE_V2 => BoardKind::V2,
        _ => return None,
    };
    Some(Firmware {
        major: data[0],
        minor: data[1],
        kind,
    })
}

/// UI mode byte. V1 wave and V2 wave are different values. An unknown token is absent.
#[must_use]
pub fn mode_value(kind: BoardKind, token: &str) -> Option<u8> {
    let table = match kind {
        BoardKind::Asr => ASR_MODE_NAMES,
        BoardKind::V1 => V1_MODE_NAMES,
        BoardKind::V2 => V2_MODE_NAMES,
    };
    table
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, value)| *value)
}

/// `major.minor` with no zero padding.
#[must_use]
pub fn firmware_string(firmware: Firmware) -> String {
    format!("{}.{}", firmware.major, firmware.minor)
}

/// Six zone counts. Any length other than 6 becomes zeros.
#[must_use]
pub fn zone_counts(length: i32, data: &[u8]) -> [u8; 6] {
    if length == 6 && data.len() >= 6 {
        let mut counts = [0; 6];
        counts.copy_from_slice(&data[..6]);
        counts
    } else {
        [0; 6]
    }
}

/// ARGB order byte. A length other than 1 returns 0.
#[must_use]
pub fn argb_order(length: i32, data: &[u8]) -> u8 {
    if length == 1 {
        data.first().copied().unwrap_or(0)
    } else {
        0
    }
}

/// Native location.
#[must_use]
pub fn location(bus_name: &str, address: u8) -> String {
    format!("I2C: {bus_name}, address 0x{address:02X}")
}

/// `GPU` channel name. Indexes other than 3, 6, and 7 are `Channel N`.
#[must_use]
pub fn gpu_channel_name(index: u8) -> String {
    match index {
        GPU_ARGB => "ARGB Header".to_owned(),
        GPU_TOP => "Top Side".to_owned(),
        GPU_FAN => "Fan".to_owned(),
        _ => format!("Channel {index}"),
    }
}

/// V2 LED label. The number is 1-based.
#[must_use]
pub fn v2_led_name(zone: &str, led_number: usize) -> String {
    format!("{zone} {led_number}")
}

/// Enabled channels. Bits come from response bytes 4 and 5. LED counts start at byte 4 of the second read.
#[must_use]
pub fn gpu_channels(enable: &[u8], counts: &[u8]) -> Vec<GpuChannel> {
    let bits = u16::from(byte_at(enable, 4)) | (u16::from(byte_at(enable, 5)) << 8);
    let mut channels = Vec::new();
    let mut index = 0_u8;
    while index < 16 {
        if bits & (1_u16 << index) != 0 {
            channels.push(GpuChannel {
                index,
                leds: byte_at(counts, 4 + usize::from(index)),
                name: gpu_channel_name(index),
            });
        }
        index += 1;
    }
    channels
}

/// 12-byte channel query. Command `0x14`.
#[must_use]
pub fn gpu_query_packet(subcommand: u8) -> [u8; 12] {
    let mut packet = [0; 12];
    packet[0] = 0x14;
    packet[2] = subcommand;
    packet
}

/// 12-byte direct color packet. Data after the header is capped at 9 bytes.
#[must_use]
pub fn gpu_color_packet(channel: u8, color: Rgb8) -> [u8; 12] {
    let mut packet = [0; 12];
    packet[0] = 0x10;
    packet[2] = channel;
    let data = [0x01, color.r, color.g, color.b, 0x80, 0xFF, 0x00, 0x1A];
    copy_capped(&mut packet, &data);
    packet
}

/// Direct colors for the enabled channels. A short color list is rejected first.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` is not one per channel.
pub fn gpu_colors(channels: &[GpuChannel], colors: &[Rgb8]) -> Result<Vec<[u8; 12]>, PrepareError> {
    if colors.len() != channels.len() {
        return Err(PrepareError::ColorCount);
    }
    Ok(channels
        .iter()
        .zip(colors.iter().copied())
        .map(|(channel, color)| gpu_color_packet(channel.index, color))
        .collect())
}

/// Channel discovery. A negative write stops before the following read.
#[must_use]
pub fn detect_gpu(
    enable_write: i32,
    enable: Option<&[u8]>,
    count_write: i32,
    counts: Option<&[u8]>,
) -> (bool, Vec<BusOp>, Vec<GpuChannel>) {
    let mut steps = vec![BusOp::WriteRaw {
        data: gpu_query_packet(0x01),
    }];
    if enable_write < 0 {
        return (false, steps, Vec::new());
    }
    steps.push(BusOp::Delay { ms: GPU_GAP_MS });
    let Some(enable) = enable else {
        return (false, steps, Vec::new());
    };
    steps.push(BusOp::WriteRaw {
        data: gpu_query_packet(0x02),
    });
    if count_write < 0 {
        return (false, steps, Vec::new());
    }
    steps.push(BusOp::Delay { ms: GPU_GAP_MS });
    let Some(counts) = counts else {
        return (false, steps, Vec::new());
    };
    let channels = gpu_channels(enable, counts);
    (!channels.is_empty(), steps, channels)
}

/// ASR color and mode script. Every mode has automatic save.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before a byte when the mode needs a color and none is supplied.
pub fn asr_update(
    mode: u8,
    speed: u8,
    led: u8,
    led_value: u8,
    color: Option<Rgb8>,
) -> Result<Vec<BusOp>, PrepareError> {
    if color_len(mode, false).is_some() && color.is_none() {
        return Err(PrepareError::ColorCount);
    }
    let selected = if led_value == 0 { led } else { led_value };
    let mut steps = Vec::new();
    push_block(&mut steps, REG_MODE, &[mode]);
    push_asr_color(&mut steps, mode, speed, selected, color);
    Ok(steps)
}

/// V1 mode and color for one hardware zone.
///
/// # Errors
///
/// Returns [`PrepareError::Index`] when `zone` is outside 0 through 5, or
/// [`PrepareError::ColorCount`] when the mode needs a missing color.
pub fn v1_update(
    zone: u8,
    mode: u8,
    speed: u8,
    color: Option<Rgb8>,
) -> Result<Vec<BusOp>, PrepareError> {
    if usize::from(zone) >= V1_ZONE_NAMES.len() {
        return Err(PrepareError::Index);
    }
    if v1_color_len(mode).is_some() && color.is_none() {
        return Err(PrepareError::ColorCount);
    }
    let mut steps = Vec::new();
    push_block(&mut steps, REG_SET_ALL, &[0]);
    push_block(&mut steps, REG_SELECT, &[zone]);
    push_block(&mut steps, REG_MODE, &[mode]);
    push_v1_color(&mut steps, zone, mode, speed, color);
    Ok(steps)
}

/// V1 ARGB config mode. Direction `0` writes order 0. Any other direction writes 1.
#[must_use]
pub fn v1_argb_config(direction: u32, size: u8, counts: [u8; 6]) -> (Vec<BusOp>, [u8; 6]) {
    let mut written = counts;
    written[ZONE_ADDRESSABLE] = size;
    let mut steps = Vec::new();
    let order = u8::from(direction != 0);
    push_block(&mut steps, REG_ARGB, &[order]);
    steps.push(BusOp::ReadBlock { register: REG_ARGB });
    push_block(&mut steps, REG_CONFIG, &written);
    steps.push(BusOp::ReadBlock {
        register: REG_CONFIG,
    });
    (steps, written)
}

/// Size readback. The length must be exactly 6 and every byte must match.
#[must_use]
pub fn size_validated(written: &[u8], length: i32, readback: &[u8]) -> bool {
    length == 6 && readback.len() >= written.len() && readback[..written.len()] == *written
}

/// V2 mode and color. Addressable LEDs pass `0x19` as `led`.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when the mode writes a color and none is supplied.
pub fn v2_update(
    mode: u8,
    speed: u8,
    led: u8,
    color: Option<Rgb8>,
) -> Result<Vec<BusOp>, PrepareError> {
    if v2_writes_color(mode) && color.is_none() {
        return Err(PrepareError::ColorCount);
    }
    let mut steps = Vec::new();
    push_block(&mut steps, REG_MODE, &[mode]);
    steps.push(BusOp::WriteBlock {
        register: REG_SET_ALL,
        len: 0,
        data: Vec::new(),
    });
    steps.push(BusOp::Delay { ms: STEP_MS });
    if mode != MODE_OFF && mode != MODE_STATIC {
        push_block(&mut steps, mode, &[speed]);
    }
    if v2_writes_color(mode) {
        let color = color.unwrap_or(Rgb8::BLACK);
        push_block(&mut steps, REG_SELECT, &[led]);
        push_block(&mut steps, REG_COLOR, &[color.r, color.g, color.b]);
    }
    Ok(steps)
}

fn color_len(mode: u8, v1_extra: bool) -> Option<usize> {
    match mode {
        MODE_OFF => None,
        MODE_BREATHING | 0x13 | MODE_SPECTRUM => Some(4),
        0x15 | MODE_WAVE => Some(1),
        MODE_RAINBOW_V1 if v1_extra => Some(1),
        0x19..=0x1F if v1_extra => Some(4),
        _ => Some(3),
    }
}

fn v1_color_len(mode: u8) -> Option<usize> {
    match mode {
        MODE_OFF => None,
        0x15 | MODE_WAVE | MODE_RAINBOW_V1 => Some(1),
        MODE_BREATHING | 0x13 | MODE_SPECTRUM | 0x19..=0x1F => Some(4),
        _ => Some(3),
    }
}

fn v2_writes_color(mode: u8) -> bool {
    !matches!(mode, MODE_OFF | MODE_RAINBOW_V2 | MODE_SPECTRUM)
}

fn push_asr_color(steps: &mut Vec<BusOp>, mode: u8, speed: u8, led: u8, color: Option<Rgb8>) {
    let color = color.unwrap_or(Rgb8::BLACK);
    if mode != MODE_OFF {
        push_block(steps, REG_SELECT, &[led]);
    }
    match color_len(mode, false) {
        Some(4) => push_block(steps, mode, &[color.r, color.g, color.b, speed]),
        Some(1) => push_block(steps, mode, &[speed]),
        Some(_) => push_block(steps, mode, &[color.r, color.g, color.b]),
        None => steps.push(BusOp::Delay { ms: STEP_MS }),
    }
}

fn push_v1_color(steps: &mut Vec<BusOp>, zone: u8, mode: u8, speed: u8, color: Option<Rgb8>) {
    let color = color.unwrap_or(Rgb8::BLACK);
    if mode != MODE_OFF {
        push_block(steps, REG_SELECT, &[zone]);
    }
    match v1_color_len(mode) {
        Some(4) => push_block(steps, mode, &[color.r, color.g, color.b, speed]),
        Some(1) => push_block(steps, mode, &[speed]),
        Some(_) => push_block(steps, mode, &[color.r, color.g, color.b]),
        None => steps.push(BusOp::Delay { ms: STEP_MS }),
    }
}

fn push_block(steps: &mut Vec<BusOp>, register: u8, data: &[u8]) {
    steps.push(BusOp::WriteBlock {
        register,
        len: low_u8(data.len()),
        data: data.to_vec(),
    });
    steps.push(BusOp::Delay { ms: STEP_MS });
}

fn copy_capped(packet: &mut [u8; 12], data: &[u8]) {
    let limit = data.len().min(9);
    packet[3..3 + limit].copy_from_slice(&data[..limit]);
}

fn byte_at(data: &[u8], index: usize) -> u8 {
    data.get(index).copied().unwrap_or(0)
}

fn low_u8(value: usize) -> u8 {
    value.to_le_bytes()[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(steps: &[BusOp], nth: usize) -> &[u8] {
        steps
            .iter()
            .filter_map(|step| match step {
                BusOp::WriteBlock { data, .. } => Some(data.as_slice()),
                _ => None,
            })
            .nth(nth)
            .unwrap_or(&[])
    }

    #[test]
    fn detection_keeps_vendor_zero_and_exact_firmware_length() {
        assert!(mobo_smbus(0, 0x1234));
        assert!(mobo_smbus(0xFFFF, 0xFFFF));
        assert!(!mobo_smbus(0xFFFF, 0));
        assert!(mobo_smbus(0x1022, 0x790B));
        assert!(mobo_smbus(0x8086, 0x7F23));
        assert!(!mobo_smbus(0x8086, 0));
        assert!(match_gpu(
            AMD_VENDOR,
            NAVI48,
            ASROCK_SUBVENDOR,
            STEEL_LEGEND_SUBDEVICE
        ));
        assert!(!match_gpu(AMD_VENDOR, NAVI48, ASROCK_SUBVENDOR, 0x5404));
        assert!(!quick_accepted(-1));
        assert!(quick_accepted(0));
        assert!(parse_firmware(258, &[TYPE_ASR, 2]).is_none());
        assert!(parse_firmware(2, &[0, 1]).is_none());
        let asr = parse_firmware(2, &[TYPE_ASR, 10]).unwrap();
        assert_eq!(asr.kind, BoardKind::Asr);
        assert_eq!(firmware_string(asr), "1.10");
        assert_eq!(
            parse_firmware(2, &[TYPE_V1, 0]).unwrap().kind,
            BoardKind::V1
        );
        assert_eq!(
            parse_firmware(2, &[TYPE_V2, 4]).unwrap().kind,
            BoardKind::V2
        );
        assert_eq!(zone_counts(6, &[1, 0, 2, 3, 4, 5]), [1, 0, 2, 3, 4, 5]);
        assert_eq!(zone_counts(262, &[1, 2, 3, 4, 5, 6]), [0; 6]);
        assert_eq!(argb_order(1, &[1]), 1);
        assert_eq!(argb_order(2, &[1]), 0);
        assert_eq!(V1_ZONE_NAMES[2], "PCH");
        assert_eq!(V2_ZONE_NAMES[2], "Audio");
        assert_eq!(v2_led_name("Audio", 1), "Audio 1");
        assert_eq!(
            location("SMBus", MOTHERBOARD_ADDRESS),
            "I2C: SMBus, address 0x6A"
        );
        assert_eq!(DESCRIPTION_GPU, "ASRock GPU RGB Controller");
        let (ok, steps, _channels) = detect_gpu(-1, None, 0, None);
        assert!(!ok);
        assert_eq!(steps.len(), 1);
        let enable = [0, 0, 0, 0, 0b0100_1000, 0, 0, 0];
        let mut counts = [0_u8; 20];
        counts[7] = 8;
        counts[10] = 4;
        let (ok, _, channels) = detect_gpu(0, Some(&enable), 0, Some(&counts));
        assert!(ok);
        assert_eq!(channels.len(), 2);
        assert_eq!(channels[0].index, 3);
        assert_eq!(channels[0].name, "ARGB Header");
        assert_eq!(channels[0].leds, counts[7]);
        assert_eq!(channels[1].index, 6);
        assert_eq!(channels[1].leds, counts[10]);
        assert_eq!(channels[1].name, "Top Side");
        assert_eq!(gpu_channel_name(1), "Channel 1");
        assert_eq!(gpu_channel_name(GPU_FAN), "Fan");
        let (failed, _, none) = detect_gpu(0, Some(&enable), -1, Some(&counts));
        assert!(!failed);
        assert_eq!(none, []);
    }

    #[test]
    fn packets_follow_each_protocol() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        let breathing = asr_update(MODE_BREATHING, 0x03, 0, 0, Some(color)).unwrap();
        assert_eq!(block(&breathing, 0), &[MODE_BREATHING]);
        assert_eq!(block(&breathing, 1), &[0]);
        assert_eq!(block(&breathing, 2), &[0x11, 0x22, 0x33, 0x03]);
        let off = asr_update(MODE_OFF, 0, 0, 0, None).unwrap();
        assert_eq!(
            off.iter()
                .filter(|step| matches!(step, BusOp::WriteBlock { .. }))
                .count(),
            1
        );
        let wave = asr_update(MODE_WAVE, 0x05, 1, 0x19, Some(color)).unwrap();
        assert_eq!(block(&wave, 1), &[0x19]);
        assert_eq!(block(&wave, 2), &[0x05]);
        assert_eq!(
            asr_update(MODE_STATIC, 0, 0, 0, None).unwrap_err(),
            PrepareError::ColorCount
        );
        let unknown = asr_update(0x99, 1, 0, 0, Some(color)).unwrap();
        assert_eq!(block(&unknown, 2), &[0x11, 0x22, 0x33]);

        let v1 = v1_update(2, MODE_STATIC, 0x02, Some(color)).unwrap();
        assert_eq!(block(&v1, 0), &[0]);
        assert_eq!(block(&v1, 1), &[2]);
        assert_eq!(block(&v1, 2), &[MODE_STATIC]);
        assert_eq!(block(&v1, 4), &[0x11, 0x22, 0x33]);
        assert_eq!(
            v1_update(6, MODE_OFF, 0, None).unwrap_err(),
            PrepareError::Index
        );
        let rainbow = v1_update(5, MODE_RAINBOW_V1, 0x0A, Some(color)).unwrap();
        assert_eq!(block(&rainbow, 4), &[0x0A]);
        let (config, written) = v1_argb_config(0, 0x20, [1, 2, 3, 4, 5, 9]);
        assert_eq!(written, [1, 2, 3, 4, 5, 0x20]);
        assert_eq!(block(&config, 0), &[0]);
        assert!(size_validated(&written, 6, &written));
        assert!(!size_validated(&written, 262, &written));
        assert_eq!(block(&v1_argb_config(1, 1, [0; 6]).0, 0), &[1]);

        let v2_off = v2_update(MODE_OFF, 1, 0, None).unwrap();
        assert!(v2_off.iter().any(|step| matches!(
            step,
            BusOp::WriteBlock {
                register: REG_SET_ALL,
                len: 0,
                ..
            }
        )));
        assert_eq!(
            v2_off
                .iter()
                .filter(|step| matches!(step, BusOp::WriteBlock { .. }))
                .count(),
            2
        );
        let v2_color = v2_update(MODE_BREATHING, 0x06, V2_ADDRESSABLE_LED, Some(color)).unwrap();
        assert_eq!(block(&v2_color, 2), &[0x06]);
        assert_eq!(block(&v2_color, 3), &[V2_ADDRESSABLE_LED]);
        assert_eq!(block(&v2_color, 4), &[0x11, 0x22, 0x33]);
        let spectrum = v2_update(MODE_SPECTRUM, 0x50, 0, None).unwrap();
        assert!(spectrum.iter().all(|step| !matches!(
            step,
            BusOp::WriteBlock {
                register: REG_COLOR,
                ..
            }
        )));
        assert_eq!(
            v2_update(MODE_STATIC, 0, 0, None).unwrap_err(),
            PrepareError::ColorCount
        );

        let packet = gpu_color_packet(GPU_FAN, color);
        assert_eq!(
            packet,
            [
                0x10, 0, GPU_FAN, 0x01, 0x11, 0x22, 0x33, 0x80, 0xFF, 0, 0x1A, 0
            ]
        );
        let channels = [
            GpuChannel {
                index: GPU_FAN,
                leds: 0,
                name: "Fan".to_owned(),
            },
            GpuChannel {
                index: GPU_TOP,
                leds: 4,
                name: "Top Side".to_owned(),
            },
        ];
        let colors = gpu_colors(&channels, &[color, Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(colors.len(), 2);
        assert_eq!(colors[1][2], GPU_TOP);
        assert_eq!(
            gpu_colors(&channels, &[color]).unwrap_err(),
            PrepareError::ColorCount
        );
        assert_eq!(FLAG_AUTOMATIC_SAVE, 1 << 9);
        assert_eq!(DEVICE_TYPE_MOTHERBOARD, 0);
        assert_eq!(MOTHERBOARD_DETECTOR, "ASRock Motherboard SMBus Controllers");
    }

    #[test]
    fn modes_keep_each_protocol_value() {
        assert_eq!(mode_value(BoardKind::V1, "wave"), Some(MODE_WAVE));
        assert_eq!(mode_value(BoardKind::V2, "wave"), Some(0x17));
        assert_eq!(mode_value(BoardKind::V1, "meteor"), Some(0x1A));
        assert_eq!(mode_value(BoardKind::V2, "meteor"), None);
        assert_eq!(mode_value(BoardKind::Asr, "music"), Some(MODE_MUSIC));
        assert_eq!(mode_value(BoardKind::V2, "rainbow"), Some(MODE_RAINBOW_V2));
        assert_eq!(mode_value(BoardKind::Asr, "argb"), None);
        assert_eq!(mode_value(BoardKind::V1, "spring"), Some(0x19));
        assert_eq!(mode_value(BoardKind::V2, "spring"), Some(MODE_WAVE));
    }
}
