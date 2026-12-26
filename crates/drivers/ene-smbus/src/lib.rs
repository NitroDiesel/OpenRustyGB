//! ENE `SMBus` devices (native `ENESMBusController`).
//!
//! `DRAM`, motherboard, and `GPU` rows share one register protocol. The `ROG`
//! Arion path is `SCSI`. The Spectrix S40G path is an `NVMe` admin command.
//! This crate does not sleep and does not open a bus.

#![forbid(unsafe_code)]

mod cards;

use std::fmt;

pub use cards::{GPU_CARDS, GpuCard};
use openrustygb_domain::Rgb8;

/// `ASUS` subsystem vendor.
pub const ASUS_SUBVENDOR: u16 = 0x1043;
/// `GPU`, Arion, and Spectrix address.
pub const GPU_ADDRESS: u8 = 0x67;
/// `DRAM` remap controller.
pub const REMAP_ADDRESS: u8 = 0x77;
/// Pause after a `DRAM` or motherboard address. This crate does not wait.
pub const ADDRESS_PAUSE_MS: u64 = 1;
/// `SMBus` block limit.
pub const MAX_BLOCK_SMBUS: u8 = 3;
/// Arion and Spectrix block limit.
pub const MAX_BLOCK_STORAGE: u8 = 24;
/// Apply value.
pub const APPLY: u8 = 0x01;
/// Save value.
pub const SAVE: u8 = 0xAA;
/// Description.
pub const DESCRIPTION: &str = "ENE SMBus Device";
/// `DRAM` detector name.
pub const DRAM_DETECTOR: &str = "ENE SMBus DRAM";
/// Motherboard detector name.
pub const MOTHERBOARD_DETECTOR: &str = "ASUS Aura SMBus Motherboard";
/// Arion detector name.
pub const ARION_DETECTOR: &str = "ASUS ROG Arion";
/// Spectrix detector name.
pub const SPECTRIX_DETECTOR: &str = "XPG Spectrix S40G";
/// Spectrix model prefix. The compare is 17 bytes.
pub const SPECTRIX_MODEL: &str = "XPG SPECTRIX S40G";
/// Arion vendor prefix.
pub const ARION_VENDOR: &str = "ROG";
/// Arion product prefix.
pub const ARION_PRODUCT: &str = "ESD-S1C";
/// `DEVICE_TYPE_MOTHERBOARD`.
pub const DEVICE_TYPE_MOTHERBOARD: i32 = 0;
/// `DEVICE_TYPE_DRAM`.
pub const DEVICE_TYPE_DRAM: i32 = 1;
/// `DEVICE_TYPE_GPU`.
pub const DEVICE_TYPE_GPU: i32 = 2;
/// `DEVICE_TYPE_STORAGE`.
pub const DEVICE_TYPE_STORAGE: i32 = 14;
/// `MODE_DIRECTION_LEFT`.
pub const DIRECTION_LEFT: u32 = 0;
/// `MODE_DIRECTION_RIGHT`.
pub const DIRECTION_RIGHT: u32 = 1;

/// `DRAM` addresses, in remap order.
pub const DRAM_ADDRESSES: [u8; 16] = [
    0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x4F, 0x66, 0x67, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
];
/// Motherboard addresses.
pub const MOBO_ADDRESSES: [u8; 3] = [0x40, 0x4E, 0x4F];

/// `IF_DRAM_SMBUS` pairs. Vendor `0` and `FFFF/FFFF` do not match.
const DRAM_IDS: [(u16, u16); 12] = [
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

const GEN1: Generation = Generation {
    direct: 0x8000,
    effect: 0x8010,
    channel: 0x13,
    count_offset: 0x02,
};
const V2_CHANNEL_V1: Generation = Generation {
    direct: 0x8100,
    effect: 0x8160,
    channel: 0x13,
    count_offset: 0x02,
};
const V2_CHANNEL_V2: Generation = Generation {
    direct: 0x8100,
    effect: 0x8160,
    channel: 0x1B,
    count_offset: 0x02,
};
const V2_GPU: Generation = Generation {
    direct: 0x8100,
    effect: 0x8160,
    channel: 0x1B,
    count_offset: 0x03,
};
const V2_SUPER: Generation = Generation {
    direct: 0x8100,
    effect: 0x8160,
    channel: 0x13,
    count_offset: 0x03,
};

/// How a register write leaves the host.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Wire<'a> {
    /// `SMBus`. `results` is one block status per chunk. Exactly `-1` falls back.
    Smbus { results: &'a [i32] },
    /// `SCSI` Arion. Reads are not supported.
    Arion,
    /// `NVMe` admin command. `address` is shifted left by one in `CDW12`.
    Spectrix { address: u8 },
}

/// One recorded transfer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BusOp {
    /// `i2c_smbus_write_word_data` command `0x00`. The value is byte-swapped.
    WriteWord { command: u8, value: u16 },
    /// `i2c_smbus_write_byte_data` command `0x01`.
    WriteByte { command: u8, value: u8 },
    /// `i2c_smbus_write_block_data` command `0x03`.
    WriteBlock { command: u8, len: u8, data: Vec<u8> },
    /// Arion `CDB`.
    Scsi { cdb: [u8; 16], data: Vec<u8> },
    /// Spectrix admin command. A read has an empty `data` vector.
    Nvme {
        opcode: u8,
        cdw12: u32,
        cdw13: u32,
        len: u8,
        data: Vec<u8>,
    },
}

/// Register generation selected by `strcmp` on the 16-byte name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Generation {
    /// Direct color register.
    pub direct: u16,
    /// Effect color register.
    pub effect: u16,
    /// First channel-id byte.
    pub channel: u8,
    /// LED-count byte. `GPU` versions use `0x03`.
    pub count_offset: u8,
}

/// One merged zone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Zone {
    /// Channel name. Header 3 shares `RGB Header`.
    pub name: &'static str,
    /// Sum of the merged counts.
    pub leds: u16,
}

/// One `DRAM` remap.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Remap {
    /// Slot `0` through `7`.
    pub slot: u8,
    /// Address that did not respond.
    pub address: u8,
}

/// UI mode body. Direct is not a wire mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeBody {
    /// Wire mode before the random remap.
    pub wire: u8,
    /// Speed is written only when this is set.
    pub speed: bool,
    /// Direction is written only when this is set.
    pub direction: bool,
}

/// Color path passed to a mode update.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColorChoice {
    /// No colors.
    None,
    /// Per-LED colors.
    PerLed,
    /// Random remap for breathing, chase, and chase fade.
    Random,
}

/// Read-back UI mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShownMode {
    /// UI index. A miss stays at 0.
    pub index: usize,
    /// `0` none, `1` per LED, `3` random.
    pub color: u8,
    /// A registered mode matched.
    pub matched: bool,
}

/// Rejected before a transfer is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Color count does not match the LED count.
    ColorCount,
    /// Block size is 0 while colors remain.
    Block,
    /// Mode token is not registered.
    Mode,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ColorCount => "ENE SMBus color count does not match the LED count",
            Self::Block => "ENE SMBus block size is 0",
            Self::Mode => "ENE SMBus mode is not registered",
        })
    }
}

impl std::error::Error for PrepareError {}

/// `IF_DRAM_SMBUS`.
#[must_use]
pub const fn dram_smbus(vendor: u16, device: u16) -> bool {
    let mut index = 0;
    while index < DRAM_IDS.len() {
        if DRAM_IDS[index].0 == vendor && DRAM_IDS[index].1 == device {
            return true;
        }
        index += 1;
    }
    false
}

/// `IF_MOBO_SMBUS`. Vendor `0` matches. `FFFF/FFFF` matches.
#[must_use]
pub const fn mobo_smbus(vendor: u16, device: u16) -> bool {
    if vendor == 0 || (vendor == 0xFFFF && device == 0xFFFF) {
        return true;
    }
    dram_smbus(vendor, device)
}

/// Motherboard subsystem vendor. `ASUS`, `0`, and `FFFF` pass.
#[must_use]
pub const fn motherboard_subvendor(subvendor: u16) -> bool {
    subvendor == ASUS_SUBVENDOR || subvendor == 0 || subvendor == 0xFFFF
}

/// The `GPU` row. Subsystem vendor must be `ASUS`.
#[must_use]
pub fn match_gpu(
    vendor: u16,
    device: u16,
    subvendor: u16,
    subdevice: u16,
) -> Option<&'static GpuCard> {
    if subvendor != ASUS_SUBVENDOR {
        return None;
    }
    GPU_CARDS
        .iter()
        .find(|card| card.vendor == vendor && card.device == device && card.subdevice == subdevice)
}

/// Byte-swapped register word passed to `write_word_data`.
#[must_use]
pub const fn swap_register(register: u16) -> u16 {
    register.rotate_left(8)
}

/// `strcmp` generation. A longer string does not match a known name.
#[must_use]
pub fn generation(version: &str) -> Generation {
    match version {
        "AUDA0-E6K5-0101" => V2_CHANNEL_V1,
        "AUMA0-E6K5-0106" | "AUMA0-E6K5-0105" | "AUMA0-E6K5-0104" | "ROG STRIX ARION" => {
            V2_CHANNEL_V2
        }
        "AUMA0-E6K5-0107" | "AUMA0-E6K5-1110" | "AUMA0-E6K5-1111" | "AUMA0-E6K5-1107"
        | "AUMA0-E6K5-1113" | "AUMA0-E6K5-1114" => V2_GPU,
        "AUMA0-E6K5-0008" => V2_SUPER,
        _ => GEN1,
    }
}

/// LED count from the generation's offset.
#[must_use]
pub fn led_count(config: &[u8], version: &str) -> u8 {
    byte_at(config, usize::from(generation(version).count_offset))
}

/// Hard-coded Arion table. Offset `0x02` and `0x03` are 4.
#[must_use]
pub fn arion_config() -> [u8; 64] {
    let mut config = [0; 64];
    config[0x02] = 4;
    config[0x03] = 4;
    config
}

/// Mode 14 exists only for `AUDA0-E6K5-0101` with channel `0x0E` in the first 8 bytes.
#[must_use]
pub fn supports_mode_14(version: &str, channels: &[u8]) -> bool {
    if version != "AUDA0-E6K5-0101" {
        return false;
    }
    let mut index = 0;
    while index < 8 {
        if channels.get(index).copied() == Some(0x0E) {
            return true;
        }
        index += 1;
    }
    false
}

/// Channel label. Arion is always `SSD`. Header 3 is `RGB Header`.
#[must_use]
pub fn channel_name(channel: u8, arion: bool) -> &'static str {
    if arion {
        return "SSD";
    }
    match channel {
        0x84 => "Audio",
        0x88 => "Backplate",
        0x85 => "Back I/O",
        0x82 | 0x83 => "Center",
        0x05 | 0x0E | 0x8A => "DRAM",
        0x8B => "PCIe",
        0x86 | 0x91 => "RGB Header",
        0x87 => "RGB Header 2",
        _ => "Unknown",
    }
}

/// Zones with a count of 0 are skipped. The same name adds its LEDs.
#[must_use]
pub fn zones(config: &[u8], channel_base: u8, arion: bool) -> Vec<Zone> {
    let mut found: Vec<Zone> = Vec::new();
    let mut index = 0u8;
    while index < 8 {
        let count = u16::from(byte_at(config, 0x03 + usize::from(index)));
        if count > 0 {
            let name = channel_name(
                byte_at(config, usize::from(channel_base.wrapping_add(index))),
                arion,
            );
            if let Some(existing) = found.iter_mut().find(|zone| zone.name == name) {
                existing.leds = existing.leds.wrapping_add(count);
            } else {
                found.push(Zone { name, leds: count });
            }
        }
        index += 1;
    }
    found
}

/// `LED` label. The number is 1-based.
#[must_use]
pub fn led_label(zone: &str, number: usize) -> String {
    format!("{zone} LED {number}")
}

/// More than one LED is a linear zone.
#[must_use]
pub const fn zone_linear(leds: u16) -> bool {
    leds > 1
}

/// Vendor from the version substring, then the location.
#[must_use]
pub fn vendor_name(version: &str, location: &str) -> &'static str {
    if version.contains("DIMM_LED") || version.contains("AUDA") {
        "ENE"
    } else if version.contains("ROG STRIX ARION") {
        "ASUS"
    } else if location.contains("NVMe:") {
        "XPG"
    } else {
        "ASUS"
    }
}

/// Location plus the address.
#[must_use]
pub fn location(interface_location: &str, address: u8) -> String {
    format!("{interface_location}, address 0x{address:02X}")
}

/// Address responds. A negative receive-byte falls through to command `0x00`.
#[must_use]
pub const fn address_responds(read_byte: i32, byte_data: i32) -> bool {
    read_byte >= 0 || byte_data >= 0
}

/// Registers `A0` through `AF` must equal `0` through `15`. The compare is exact.
#[must_use]
pub fn register_window_matches(values: &[i32]) -> bool {
    if values.len() != 16 {
        return false;
    }
    let mut index = 0usize;
    while index < 16 {
        let expected = i32::from(u8::try_from(index).unwrap_or(u8::MAX));
        if values[index] != expected {
            return false;
        }
        index += 1;
    }
    true
}

/// `strcmp` against `Micron`. Byte 6 must be `0`.
#[must_use]
pub fn is_micron(bytes: &[u8]) -> bool {
    bytes.len() >= 7 && bytes[..7] == *b"Micron\0"
}

/// Full address test. A failed address does not accept the window.
#[must_use]
pub fn controller_present(read_byte: i32, byte_data: i32, window: &[i32], name: &[u8]) -> bool {
    address_responds(read_byte, byte_data) && register_window_matches(window) && !is_micron(name)
}

/// `DRAM` remap. A negative read at `0x77` stops the remaining slots.
#[must_use]
pub fn dram_remaps(controller_reads: &[i32], address_reads: &[i32]) -> Vec<Remap> {
    let mut remaps = Vec::new();
    let mut list_index: i32 = -1;
    let mut cursor = 0usize;
    let mut slot = 0u8;
    while slot < 8 {
        let present = controller_reads
            .get(usize::from(slot))
            .copied()
            .unwrap_or(-1);
        if present < 0 {
            break;
        }
        loop {
            list_index += 1;
            let Ok(index) = usize::try_from(list_index) else {
                break;
            };
            if index >= DRAM_ADDRESSES.len() {
                break;
            }
            let Some(result) = address_reads.get(cursor).copied() else {
                break;
            };
            cursor += 1;
            if result < 0 {
                remaps.push(Remap {
                    slot,
                    address: DRAM_ADDRESSES[index],
                });
                break;
            }
        }
        slot += 1;
    }
    remaps
}

/// Remap address shifted left by one, keeping the low byte.
#[must_use]
pub const fn remap_value(address: u8) -> u8 {
    address.wrapping_mul(2)
}

/// UI token. `direct` is absent here.
#[must_use]
pub fn mode_from_token(token: &str) -> Option<ModeBody> {
    const MODES: &[(&str, u8, bool, bool)] = &[
        ("off", 0, false, false),
        ("static", 1, false, false),
        ("breathing", 2, true, false),
        ("flashing", 3, true, false),
        ("spectrum", 4, true, false),
        ("rainbow", 5, true, true),
        ("chase-fade", 7, true, true),
        ("chase", 9, true, true),
        ("flicker", 13, true, false),
        ("double-fade", 14, true, false),
    ];
    MODES
        .iter()
        .find(|(name, _, _, _)| *name == token)
        .map(|(_, wire, speed, direction)| ModeBody {
            wire: *wire,
            speed: *speed,
            direction: *direction,
        })
}

/// Mode read-back. Any non-zero direct byte selects Direct.
#[must_use]
pub fn shown_mode(wire: u8, direct: u8, double_fade: bool) -> ShownMode {
    if direct != 0 {
        return ShownMode {
            index: 0,
            color: 1,
            matched: true,
        };
    }
    let (wire, color) = match wire {
        10 => (9, 3),
        6 => (2, 3),
        8 => (7, 3),
        0 | 4 | 5 | 13 | 14 => (wire, 0),
        other => (other, 1),
    };
    let mut table = [
        None,
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(7),
        Some(9),
        Some(13),
        None,
    ];
    if double_fade {
        table[10] = Some(14);
    }
    let mut index = 0;
    while index < table.len() {
        if table[index] == Some(wire) {
            return ShownMode {
                index,
                color,
                matched: true,
            };
        }
        index += 1;
    }
    ShownMode {
        index: 0,
        color,
        matched: false,
    }
}

/// Red, blue, and green register addresses. Index 0 uses the direct bank.
#[must_use]
pub fn color_registers(
    ui_index: usize,
    led: u16,
    direct_base: u16,
    effect_base: u16,
) -> (u16, u16, u16) {
    let base = if ui_index == 0 {
        direct_base
    } else {
        effect_base
    };
    let start = base.wrapping_add(led.wrapping_mul(3));
    (start, start.wrapping_add(1), start.wrapping_add(2))
}

/// Direct colors. A short or long list is rejected before a transfer.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] or [`PrepareError::Block`].
pub fn direct_colors(
    version: &str,
    led_count: u8,
    colors: &[Rgb8],
    max_block: u8,
    wire: &Wire<'_>,
) -> Result<Vec<BusOp>, PrepareError> {
    write_colors(
        generation(version).direct,
        led_count,
        colors,
        max_block,
        wire,
    )
}

/// Effect colors, then apply `0x01`.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] or [`PrepareError::Block`] before apply.
pub fn effect_colors(
    version: &str,
    led_count: u8,
    colors: &[Rgb8],
    max_block: u8,
    wire: &Wire<'_>,
) -> Result<Vec<BusOp>, PrepareError> {
    let mut ops = write_colors(
        generation(version).effect,
        led_count,
        colors,
        max_block,
        wire,
    )?;
    ops.extend(byte_write(wire, 0x80A0, APPLY));
    Ok(ops)
}

/// Direct mode. Writes direct `1`, then apply.
#[must_use]
pub fn direct_mode(wire: &Wire<'_>) -> Vec<BusOp> {
    let mut ops = byte_write(wire, 0x8020, 1);
    ops.extend(byte_write(wire, 0x80A0, APPLY));
    ops
}

/// Mode, speed, direction, apply, then direct `0` and apply again.
#[must_use]
pub fn mode_script(
    wire: &Wire<'_>,
    mode: ModeBody,
    speed: u8,
    direction: u32,
    choice: ColorChoice,
) -> Vec<BusOp> {
    let wire_mode = remap_mode(mode.wire, choice);
    let speed = if mode.speed { speed } else { 0 };
    let direction = if mode.direction {
        u8::from(direction == DIRECTION_RIGHT)
    } else {
        0
    };
    let mut ops = byte_write(wire, 0x8021, wire_mode);
    ops.extend(byte_write(wire, 0x8022, speed));
    ops.extend(byte_write(wire, 0x8023, direction));
    ops.extend(byte_write(wire, 0x80A0, APPLY));
    ops.extend(byte_write(wire, 0x8020, 0));
    ops.extend(byte_write(wire, 0x80A0, APPLY));
    ops
}

/// Mode update followed by save `AA`.
#[must_use]
pub fn save_script(
    wire: &Wire<'_>,
    mode: ModeBody,
    speed: u8,
    direction: u32,
    choice: ColorChoice,
) -> Vec<BusOp> {
    let mut ops = mode_script(wire, mode, speed, direction, choice);
    ops.extend(byte_write(wire, 0x80A0, SAVE));
    ops
}

/// Direct update followed by save `AA`.
#[must_use]
pub fn save_direct(wire: &Wire<'_>) -> Vec<BusOp> {
    let mut ops = direct_mode(wire);
    ops.extend(byte_write(wire, 0x80A0, SAVE));
    ops
}

/// Arion read. The interface returns 0 and sends nothing.
#[must_use]
pub const fn arion_read() -> u8 {
    0
}

/// Spectrix read command. The data buffer is output, so `data` is empty.
#[must_use]
pub fn spectrix_read(address: u8, register: u16) -> BusOp {
    BusOp::Nvme {
        opcode: 0xFA,
        cdw12: spectrix_cdw12(register, address),
        cdw13: 0x8110_0001,
        len: 1,
        data: Vec::new(),
    }
}

fn write_colors(
    register: u16,
    led_count: u8,
    colors: &[Rgb8],
    max_block: u8,
    wire: &Wire<'_>,
) -> Result<Vec<BusOp>, PrepareError> {
    if colors.len() != usize::from(led_count) {
        return Err(PrepareError::ColorCount);
    }
    if led_count > 0 && max_block == 0 {
        return Err(PrepareError::Block);
    }
    let raw = rbg(colors);
    let mut ops = Vec::new();
    let mut sent = 0usize;
    let mut block_index = 0usize;
    while sent < raw.len() {
        let mut count = raw.len() - sent;
        if count > usize::from(max_block) {
            count = usize::from(max_block);
        }
        let Ok(offset) = u16::try_from(sent) else {
            return Err(PrepareError::Block);
        };
        ops.extend(chunk_write(
            wire,
            register.wrapping_add(offset),
            &raw[sent..sent + count],
            block_index,
        ));
        sent += count;
        block_index += 1;
    }
    Ok(ops)
}

fn chunk_write(wire: &Wire<'_>, register: u16, chunk: &[u8], block_index: usize) -> Vec<BusOp> {
    match wire {
        Wire::Smbus { results } => {
            let result = results.get(block_index).copied().unwrap_or(0);
            smbus_block(register, chunk, result)
        }
        Wire::Arion => vec![scsi_packet(register, chunk)],
        Wire::Spectrix { address } => vec![spectrix_block(*address, register, chunk)],
    }
}

fn byte_write(wire: &Wire<'_>, register: u16, value: u8) -> Vec<BusOp> {
    match wire {
        Wire::Smbus { .. } => vec![
            select(register),
            BusOp::WriteByte {
                command: 0x01,
                value,
            },
        ],
        Wire::Arion => vec![scsi_packet(register, &[value])],
        Wire::Spectrix { address } => vec![BusOp::Nvme {
            opcode: 0xFB,
            cdw12: spectrix_cdw12(register, *address),
            cdw13: 0x0110_0001,
            len: 1,
            data: vec![value],
        }],
    }
}

fn smbus_block(register: u16, data: &[u8], result: i32) -> Vec<BusOp> {
    let mut ops = vec![select(register)];
    if result == -1 {
        for byte in data {
            ops.push(BusOp::WriteByte {
                command: 0x01,
                value: *byte,
            });
        }
    } else {
        ops.push(BusOp::WriteBlock {
            command: 0x03,
            len: low_u8(data.len()),
            data: data.to_vec(),
        });
    }
    ops
}

fn select(register: u16) -> BusOp {
    BusOp::WriteWord {
        command: 0x00,
        value: swap_register(register),
    }
}

fn scsi_packet(register: u16, data: &[u8]) -> BusOp {
    let mut cdb = [0u8; 16];
    cdb[0] = 0xEC;
    cdb[1] = 0x41;
    cdb[2] = 0x53;
    let bytes = register.to_be_bytes();
    cdb[3] = bytes[0];
    cdb[4] = bytes[1];
    cdb[13] = low_u8(data.len());
    BusOp::Scsi {
        cdb,
        data: data.to_vec(),
    }
}

fn spectrix_block(address: u8, register: u16, data: &[u8]) -> BusOp {
    BusOp::Nvme {
        opcode: 0xFB,
        cdw12: spectrix_cdw12(register, address),
        cdw13: 0x0310_0000 | u32::from(low_u8(data.len())),
        len: low_u8(data.len()),
        data: data.to_vec(),
    }
}

fn spectrix_cdw12(register: u16, address: u8) -> u32 {
    (u32::from(swap_register(register)) << 16) | u32::from(address.wrapping_mul(2))
}

fn remap_mode(mode: u8, choice: ColorChoice) -> u8 {
    if choice != ColorChoice::Random {
        return mode;
    }
    match mode {
        9 => 10,
        2 => 6,
        7 => 8,
        other => other,
    }
}

fn rbg(colors: &[Rgb8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(colors.len().saturating_mul(3));
    for color in colors {
        raw.push(color.r);
        raw.push(color.b);
        raw.push(color.g);
    }
    raw
}

fn byte_at(data: &[u8], index: usize) -> u8 {
    data.get(index).copied().unwrap_or(0)
}

fn low_u8(value: usize) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window() -> Vec<i32> {
        (0..16).collect()
    }

    fn color() -> Rgb8 {
        Rgb8::new(0x11, 0x22, 0x33)
    }

    #[test]
    fn detection_keeps_pci_identity_and_remap() {
        assert!(dram_smbus(0x8086, 0x7F23));
        assert!(!dram_smbus(0, 0x7F23));
        assert!(!dram_smbus(0xFFFF, 0xFFFF));
        assert!(mobo_smbus(0, 1));
        assert!(mobo_smbus(0xFFFF, 0xFFFF));
        assert!(motherboard_subvendor(0));
        assert!(motherboard_subvendor(0xFFFF));
        assert!(motherboard_subvendor(ASUS_SUBVENDOR));
        assert!(!motherboard_subvendor(0x1849));
        assert_eq!(GPU_CARDS.len(), 171);
        assert_eq!(GPU_CARDS[0].name, "ASUS ROG STRIX GeForce RTX 3050 Gaming");
        assert!(match_gpu(0x10DE, 0x2507, ASUS_SUBVENDOR, GPU_CARDS[0].subdevice).is_some());
        assert!(match_gpu(0x1002, 0x7550, ASUS_SUBVENDOR, GPU_CARDS[170].subdevice).is_some());
        assert!(match_gpu(0x10DE, 0x2507, ASUS_SUBVENDOR, 0).is_none());
        assert!(!controller_present(-1, -1, &window(), b"ok\0"));
        assert!(controller_present(-1, 0, &window(), b"ok\0"));
        assert!(!controller_present(0, 0, &[0i32; 16], b"ok\0"));
        let mut bad = window();
        bad[3] = 256;
        assert!(!controller_present(0, -1, &bad, b"ok\0"));
        assert!(!controller_present(0, 0, &window(), b"Micron\0rest"));
        assert!(controller_present(0, 0, &window(), b"MicronX"));
        let remaps = dram_remaps(&[0, 0, -1], &[0, -1, -5]);
        assert_eq!(remaps.len(), 2);
        assert_eq!(
            remaps[0],
            Remap {
                slot: 0,
                address: 0x71
            }
        );
        assert_eq!(remap_value(remaps[0].address), 0xE2);
        assert_eq!(remaps[1].address, 0x72);
        assert_eq!(swap_register(0x8021), 0x2180);
        assert_eq!(ADDRESS_PAUSE_MS, 1);
        assert_eq!(DRAM_ADDRESSES.len(), 16);
        assert_eq!(MOBO_ADDRESSES, [0x40, 0x4E, 0x4F]);
    }

    #[test]
    fn versions_zones_and_mode_readback() {
        assert_eq!(generation("LED-0116"), GEN1);
        assert_eq!(generation("AUDA0-E6K5-0101-extra"), GEN1);
        assert_eq!(generation("AUMA0-E6K5-0008").channel, 0x13);
        assert_eq!(generation("AUMA0-E6K5-0008").count_offset, 0x03);
        assert_eq!(generation("AUMA0-E6K5-1110").count_offset, 0x03);
        assert_eq!(generation("ROG STRIX ARION").direct, 0x8100);
        let mut config = [0u8; 64];
        config[0x02] = 9;
        config[0x03] = 4;
        assert_eq!(led_count(&config, "AUMA0-E6K5-0107"), 4);
        assert_eq!(led_count(&config, "LED-0116"), 9);
        assert!(supports_mode_14("AUDA0-E6K5-0101", &[0, 0x0E]));
        assert!(!supports_mode_14(
            "AUDA0-E6K5-0101",
            &[0, 0, 0, 0, 0, 0, 0, 0, 0x0E]
        ));
        assert!(!supports_mode_14("LED-0116", &[0x0E]));
        config[0x03] = 1;
        config[0x04] = 1;
        config[0x13] = 0x82;
        config[0x14] = 0x83;
        let merged = zones(&config, 0x13, false);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].name, "Center");
        assert_eq!(merged[0].leds, 2);
        assert!(zone_linear(merged[0].leds));
        assert_eq!(channel_name(0x91, false), "RGB Header");
        assert_eq!(channel_name(0x01, true), "SSD");
        let arion = zones(&arion_config(), 0x1B, true);
        assert_eq!(
            arion,
            vec![Zone {
                name: "SSD",
                leds: 4
            }]
        );
        assert_eq!(led_label("SSD", 1), "SSD LED 1");
        assert_eq!(vendor_name("AUDA0-E6K5-0101", "NVMe: x"), "ENE");
        assert_eq!(vendor_name("ROG STRIX ARION", "NVMe: x"), "ASUS");
        assert_eq!(vendor_name("LED-0116", "NVMe: /dev/nvme0"), "XPG");
        assert_eq!(vendor_name("LED-0116", "I2C: bus"), "ASUS");
        assert_eq!(location("I2C: bus", 0x67), "I2C: bus, address 0x67");
        assert_eq!(shown_mode(1, 1, false).index, 0);
        assert_eq!(
            shown_mode(10, 0, false),
            ShownMode {
                index: 8,
                color: 3,
                matched: true
            }
        );
        assert!(!shown_mode(14, 0, false).matched);
        assert!(shown_mode(14, 0, true).matched);
        assert!(!shown_mode(11, 0, true).matched);
        let (red, blue, green) = color_registers(0, 1, 0x8000, 0x8010);
        assert_eq!((red, blue, green), (0x8003, 0x8004, 0x8005));
        assert_eq!(DESCRIPTION, "ENE SMBus Device");
        assert_eq!(DEVICE_TYPE_STORAGE, 14);
    }

    #[test]
    fn packets_follow_smbus_scsi_and_nvme() {
        let wire = Wire::Smbus { results: &[-1, 0] };
        let colors = [color(), Rgb8::new(4, 5, 6)];
        let direct = direct_colors("LED-0116", 2, &colors, MAX_BLOCK_SMBUS, &wire).unwrap();
        assert!(matches!(direct[0], BusOp::WriteWord { value: 0x0080, .. }));
        assert!(matches!(direct[1], BusOp::WriteByte { value: 0x11, .. }));
        assert!(matches!(direct[2], BusOp::WriteByte { value: 0x33, .. }));
        assert!(matches!(direct[3], BusOp::WriteByte { value: 0x22, .. }));
        assert!(matches!(direct[4], BusOp::WriteWord { value: 0x0380, .. }));
        assert!(matches!(direct[5], BusOp::WriteBlock { len: 3, .. }));
        assert_eq!(
            direct_colors("LED-0116", 2, &[color()], 3, &wire).unwrap_err(),
            PrepareError::ColorCount
        );
        let failed = Wire::Smbus { results: &[-2] };
        let one = direct_colors("LED-0116", 1, &[color()], 3, &failed).unwrap();
        assert!(matches!(one[1], BusOp::WriteBlock { .. }));
        let empty = effect_colors("LED-0116", 0, &[], 3, &failed).unwrap();
        assert!(matches!(
            empty.last(),
            Some(BusOp::WriteByte { value: APPLY, .. })
        ));
        let mode = mode_from_token("breathing").unwrap();
        let script = mode_script(&failed, mode, 0x04, DIRECTION_RIGHT, ColorChoice::Random);
        assert!(matches!(script[1], BusOp::WriteByte { value: 6, .. }));
        assert!(matches!(script[3], BusOp::WriteByte { value: 0x04, .. }));
        assert!(matches!(script[5], BusOp::WriteByte { value: 0, .. }));
        let rainbow = mode_from_token("rainbow").unwrap();
        let turned = mode_script(&failed, rainbow, 1, 2, ColorChoice::None);
        assert!(matches!(turned[5], BusOp::WriteByte { value: 0, .. }));
        let right = mode_script(&failed, rainbow, 1, DIRECTION_RIGHT, ColorChoice::PerLed);
        assert!(matches!(right[5], BusOp::WriteByte { value: 1, .. }));
        let saved = save_direct(&failed);
        assert!(matches!(
            saved.last(),
            Some(BusOp::WriteByte { value: SAVE, .. })
        ));
        assert_eq!(arion_read(), 0);
        let arion = Wire::Arion;
        let scsi =
            direct_colors("ROG STRIX ARION", 1, &[color()], MAX_BLOCK_STORAGE, &arion).unwrap();
        match &scsi[0] {
            BusOp::Scsi { cdb, data } => {
                assert_eq!(cdb[0], 0xEC);
                assert_eq!(cdb[3], 0x81);
                assert_eq!(cdb[4], 0x00);
                assert_eq!(cdb[13], 3);
                assert_eq!(data, &[0x11, 0x33, 0x22]);
            }
            other => panic!("unexpected {other:?}"),
        }
        let nvme = Wire::Spectrix {
            address: GPU_ADDRESS,
        };
        let admin = effect_colors("LED-0116", 1, &[color()], MAX_BLOCK_STORAGE, &nvme).unwrap();
        match &admin[0] {
            BusOp::Nvme {
                opcode,
                cdw12,
                cdw13,
                data,
                ..
            } => {
                assert_eq!(*opcode, 0xFB);
                assert_eq!(*cdw12, 0x1080_00CE);
                assert_eq!(*cdw13, 0x0310_0003);
                assert_eq!(data, &[0x11, 0x33, 0x22]);
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(
            spectrix_read(GPU_ADDRESS, 0x1000),
            BusOp::Nvme {
                opcode: 0xFA,
                len: 1,
                ..
            }
        ));
        assert!(mode_from_token("wave").is_none());
        assert_eq!(mode_from_token("chase").unwrap().wire, 9);
        assert_eq!(DRAM_DETECTOR, "ENE SMBus DRAM");
        assert_eq!(SPECTRIX_MODEL.len(), 17);
        assert_eq!(ARION_PRODUCT, "ESD-S1C");
    }
}
