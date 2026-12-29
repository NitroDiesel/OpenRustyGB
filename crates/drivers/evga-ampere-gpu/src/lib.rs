//! EVGA Ampere `GPU` (native `EVGAAmpereGPUController`).
//!
//! Sixty `REGISTER_I2C_PCI_DETECTOR` rows at address `0x2D`. Firmware is a
//! 6-byte block read, and the length is stored in a `u8` before it is compared.
//! Lighting is `SMBus` block writes. This crate does not open a bus.

#![forbid(unsafe_code)]

mod cards;

use std::fmt;

use openrustygb_domain::Rgb8;

pub use cards::CARDS;

/// `NVIDIA` vendor.
pub const NVIDIA_VENDOR: u16 = 0x10DE;
/// EVGA subsystem vendor.
pub const EVGA_SUBVENDOR: u16 = 0x3842;
/// Detector address.
pub const ADDRESS: u8 = 0x2D;
/// `I2C` port that is allowed to read firmware.
pub const PORT_ID: u8 = 1;

/// Vendor string.
pub const VENDOR: &str = "EVGA";
/// Description.
pub const DESCRIPTION: &str = "EVGA Ampere RGB GPU Device";
/// Zone names, in hardware order.
pub const ZONE_NAMES: [&str; 4] = [
    "Front Logo",
    "End plate Logo",
    "Back Logo",
    "Addressable Header",
];

/// Enable register.
pub const REG_ENABLE: u8 = 0xB2;
/// Firmware register.
pub const REG_FIRMWARE: u8 = 0xB1;
/// Mode register.
pub const REG_MODE: u8 = 0xC0;
/// First zone-data register. Later modes add `(mode - 1) * 4`.
pub const REG_STATIC: u8 = 0xC1;
/// Color-cycle count register.
pub const REG_CYCLE_COUNT: u8 = 0xE5;
/// Color-stack count register.
pub const REG_STACK_COUNT: u8 = 0xE6;
/// Color-stack direction register.
pub const REG_STACK_DIRECTION: u8 = 0xEB;
/// Save register.
pub const REG_SAVE: u8 = 0x90;

/// Off.
pub const MODE_OFF: u8 = 0x00;
/// Static. The UI name is Direct.
pub const MODE_STATIC: u8 = 0x01;
/// Breathing.
pub const MODE_BREATHING: u8 = 0x02;
/// Spectrum cycle.
pub const MODE_RAINBOW: u8 = 0x03;
/// Color cycle.
pub const MODE_COLOR_CYCLE: u8 = 0x04;
/// Rainbow wave.
pub const MODE_RAINBOW_WAVE: u8 = 0x05;
/// Wave.
pub const MODE_WAVE: u8 = 0x06;
/// Star.
pub const MODE_STAR: u8 = 0x07;
/// Color stack.
pub const MODE_COLOR_STACK: u8 = 0x08;

/// Packet fill byte.
pub const INIT: u8 = 0xFF;
/// Addressable header minimum. The native macro is octal `01`.
pub const LEDS_MIN: u8 = 1;
/// Addressable header maximum.
pub const LEDS_MAX: u8 = 60;
/// Mode packet length.
pub const MODE_PACKET_SIZE: usize = 10;

/// Brightness minimum.
pub const BRIGHTNESS_MIN: u8 = 0;
/// Brightness default and maximum.
pub const BRIGHTNESS_MAX: u8 = 0xFF;
/// Generic slowest speed. It is numerically larger than the fastest speed.
pub const SPEED_GENERIC_SLOWEST: u16 = 0x4E20;
/// Generic normal speed.
pub const SPEED_GENERIC_NORMAL: u16 = 0x1388;
/// Generic fastest speed.
pub const SPEED_GENERIC_FASTEST: u16 = 0x03E8;
/// Wave and color-stack slowest speed.
pub const SPEED_WAVE_SLOWEST: u16 = 0x0148;
/// Wave and color-stack normal speed.
pub const SPEED_WAVE_NORMAL: u16 = 0x0028;
/// Wave and color-stack fastest speed.
pub const SPEED_WAVE_FASTEST: u16 = 0x000A;
/// Star slowest speed.
pub const SPEED_STAR_SLOWEST: u16 = 0x2710;
/// Star normal speed.
pub const SPEED_STAR_NORMAL: u16 = 0x07D0;
/// Star fastest speed.
pub const SPEED_STAR_FASTEST: u16 = 0x01F4;

/// `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `MODE_FLAG_HAS_DIRECTION_LR`.
pub const FLAG_DIRECTION_LR: u32 = 1 << 1;
/// `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_BRIGHTNESS: u32 = 1 << 4;
/// `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_MODE_SPECIFIC: u32 = 1 << 6;
/// `MODE_FLAG_HAS_RANDOM_COLOR`.
pub const FLAG_RANDOM: u32 = 1 << 7;
/// `MODE_FLAG_MANUAL_SAVE`.
pub const FLAG_MANUAL_SAVE: u32 = 1 << 8;
/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;
/// `MODE_COLORS_MODE_SPECIFIC`.
pub const COLOR_MODE_SPECIFIC: u32 = 2;

/// One detector row. Vendor and subsystem vendor are fixed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciCard {
    /// Detector name.
    pub name: &'static str,
    /// PCI device.
    pub device: u16,
    /// PCI subsystem device.
    pub subdevice: u16,
}

/// UI mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// Wire mode.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// `MODE_COLORS_*`.
    pub color_mode: u32,
    /// Speed minimum. Zero when the mode has no speed flag.
    pub speed_min: u16,
    /// Speed maximum.
    pub speed_max: u16,
    /// Speed default.
    pub speed: u16,
}

/// Colors and timing for one zone write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ZoneConfig {
    /// Brightness. It is not clamped.
    pub brightness: u8,
    /// Up to seven colors. Unused slots stay black.
    pub colors: [Rgb8; 7],
    /// Colors written. Breathing treats 1 as a request to zero the second color.
    pub color_count: u8,
    /// Speed. Little-endian on the wire. It is not clamped.
    pub speed: u16,
    /// Direction. Only color stack writes it.
    pub direction: u8,
}

/// One `i2c_smbus_write_i2c_block_data` buffer. Byte 0 is the block length minus one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlockWrite {
    /// Register.
    pub register: u8,
    /// Buffer, including the leading length byte.
    pub data: Vec<u8>,
}

/// Hardware zone map from a 10-byte mode read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeMap {
    /// Mode of hardware zones 0 through 3.
    pub modes: [u8; 4],
    /// LED counts. A count of 0 omits that zone from the UI.
    pub led_counts: [u8; 4],
    /// Sync byte. `None` when the read did not match, which leaves the field unwritten.
    pub sync: Option<u8>,
}

/// Config returned by `GetZoneConfig`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ZoneRead {
    /// Brightness. A failed read keeps the default `0xFF`.
    pub brightness: u8,
    /// Colors. A failed read clears all seven.
    pub colors: [Rgb8; 7],
    /// Color count. A failed read clears it.
    pub color_count: u8,
    /// Speed. A failed read keeps `0x1388` unless a later successful body replaced it.
    pub speed: u16,
    /// Direction. A failed read clears it.
    pub direction: u8,
}

/// Rejected before a block is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Hardware zone is not 0 through 3.
    Zone,
    /// Color cycle or color stack asked for more than seven colors.
    Count,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Zone => "EVGA Ampere zone is not 0 through 3",
            Self::Count => "EVGA Ampere color count is above 7",
        })
    }
}

impl std::error::Error for PrepareError {}

/// `SMBus` block bus. A failed block does not stop the next block.
pub trait AmpereBus {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// `i2c_smbus_write_i2c_block_data`.
    ///
    /// # Errors
    /// Returns the bus error. Later blocks still run.
    fn write_block(&mut self, address: u8, register: u8, data: &[u8]) -> Result<(), Self::Error>;
}

const fn mode_row(
    name: &'static str,
    value: u8,
    flags: u32,
    color_mode: u32,
    speed_min: u16,
    speed_max: u16,
    speed: u16,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        speed_min,
        speed_max,
        speed,
    }
}

/// UI modes. Spectrum cycle and wave OR the brightness flag twice in the source.
pub const MODES: [ModeSpec; 9] = [
    mode_row("Off", MODE_OFF, FLAG_MANUAL_SAVE, COLOR_NONE, 0, 0, 0),
    mode_row(
        "Direct",
        MODE_STATIC,
        FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE,
        COLOR_PER_LED,
        0,
        0,
        0,
    ),
    mode_row(
        "Breathing",
        MODE_BREATHING,
        FLAG_SPEED | FLAG_MODE_SPECIFIC | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE,
        COLOR_MODE_SPECIFIC,
        SPEED_GENERIC_SLOWEST,
        SPEED_GENERIC_FASTEST,
        SPEED_GENERIC_NORMAL,
    ),
    mode_row(
        "Spectrum Cycle",
        MODE_RAINBOW,
        FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_MANUAL_SAVE,
        COLOR_NONE,
        SPEED_GENERIC_SLOWEST,
        SPEED_GENERIC_FASTEST,
        SPEED_GENERIC_NORMAL,
    ),
    mode_row(
        "Color Cycle",
        MODE_COLOR_CYCLE,
        FLAG_SPEED | FLAG_MODE_SPECIFIC | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE,
        COLOR_MODE_SPECIFIC,
        SPEED_GENERIC_SLOWEST,
        SPEED_GENERIC_FASTEST,
        SPEED_GENERIC_NORMAL,
    ),
    mode_row(
        "Rainbow Wave",
        MODE_RAINBOW_WAVE,
        FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_MANUAL_SAVE,
        COLOR_NONE,
        SPEED_GENERIC_SLOWEST,
        SPEED_GENERIC_FASTEST,
        SPEED_GENERIC_NORMAL,
    ),
    mode_row(
        "Wave",
        MODE_WAVE,
        FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_PER_LED | FLAG_MANUAL_SAVE,
        COLOR_PER_LED,
        SPEED_WAVE_SLOWEST,
        SPEED_WAVE_FASTEST,
        SPEED_WAVE_NORMAL,
    ),
    mode_row(
        "Star",
        MODE_STAR,
        FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_RANDOM | FLAG_MANUAL_SAVE,
        COLOR_NONE,
        SPEED_STAR_SLOWEST,
        SPEED_STAR_FASTEST,
        SPEED_STAR_NORMAL,
    ),
    mode_row(
        "Color Stack",
        MODE_COLOR_STACK,
        FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_MODE_SPECIFIC | FLAG_DIRECTION_LR | FLAG_MANUAL_SAVE,
        COLOR_MODE_SPECIFIC,
        SPEED_WAVE_SLOWEST,
        SPEED_WAVE_FASTEST,
        SPEED_WAVE_NORMAL,
    ),
];

fn named(name: &str) -> Option<&'static ModeSpec> {
    MODES.iter().find(|mode| {
        let hyphenated = mode.name.to_ascii_lowercase().replace(' ', "-");
        name.eq_ignore_ascii_case(mode.name) || name.eq_ignore_ascii_case(&hyphenated)
    })
}

/// UI mode. `spectrum-cycle` matches `Spectrum Cycle`. Direct is the static wire mode.
#[must_use]
pub fn mode(name: &str) -> Option<&'static ModeSpec> {
    named(name)
}

/// `getModeIndex`. An unknown value returns 0.
#[must_use]
pub fn mode_index(value: u8) -> usize {
    MODES
        .iter()
        .position(|mode| mode.value == value)
        .unwrap_or(0)
}

/// Match a PCI 4-tuple. The vendor must be `NVIDIA` and the subsystem vendor must be EVGA.
#[must_use]
pub fn match_pci(
    vendor: u16,
    device: u16,
    subvendor: u16,
    subdevice: u16,
) -> Option<&'static PciCard> {
    if vendor != NVIDIA_VENDOR || subvendor != EVGA_SUBVENDOR {
        return None;
    }
    CARDS
        .iter()
        .find(|row| row.device == device && row.subdevice == subdevice)
}

/// Firmware is read only when `port_id` is 1.
#[must_use]
pub const fn port_reads_firmware(port_id: u8) -> bool {
    port_id == PORT_ID
}

fn low_byte(raw: i32) -> u8 {
    raw.to_le_bytes()[0]
}

/// Firmware string. The native length is stored in a `u8`, so `262` matches 6 and `-1` does not.
/// Bytes 4 and 5 are decimal, formatted `1.MM.mm`.
#[must_use]
pub fn firmware_version(raw_len: i32, data: &[u8]) -> Option<String> {
    if low_byte(raw_len) != 6 || data.len() < 6 {
        return None;
    }
    Some(format!("1.{:02}.{:02}", data[4], data[5]))
}

/// `I2C: {bus}, address 0x2D`.
#[must_use]
pub fn location(bus_name: &str, address: u8) -> String {
    format!("I2C: {bus_name}, address {address:#04X}")
}

/// Mode-register read. A short result zeros the four modes and counts and does not write sync.
#[must_use]
pub fn mode_map(raw_len: i32, data: &[u8]) -> ModeMap {
    if low_byte(raw_len) == 10 && data.len() >= 10 {
        ModeMap {
            modes: [data[1], data[2], data[3], data[4]],
            led_counts: [data[5], data[6], data[7], data[8]],
            sync: Some(data[9]),
        }
    } else {
        ModeMap {
            modes: [0; 4],
            led_counts: [0; 4],
            sync: None,
        }
    }
}

/// Hardware zones whose LED count is greater than 0. The UI still creates one LED for each.
#[must_use]
pub fn present_zones(counts: [u8; 4]) -> Vec<u8> {
    counts
        .iter()
        .enumerate()
        .filter(|(_, count)| **count > 0)
        .map(|(index, _)| u8::try_from(index).unwrap_or(0))
        .collect()
}

fn black() -> Rgb8 {
    Rgb8::new(0, 0, 0)
}

fn blank_colors() -> [Rgb8; 7] {
    [black(); 7]
}

fn default_read() -> ZoneRead {
    ZoneRead {
        brightness: BRIGHTNESS_MAX,
        colors: blank_colors(),
        color_count: 0,
        speed: SPEED_GENERIC_NORMAL,
        direction: 0,
    }
}

fn failed_read(brightness: u8, speed: u16) -> ZoneRead {
    ZoneRead {
        brightness,
        speed,
        direction: 0,
        color_count: 0,
        colors: blank_colors(),
    }
}

fn speed_at(data: &[u8], index: usize) -> u16 {
    u16::from_le_bytes([data[index], data[index + 1]])
}

fn color_at(data: &[u8], index: usize) -> Rgb8 {
    Rgb8::new(data[index], data[index + 1], data[index + 2])
}

/// `GetZoneConfig` for static, breathing, rainbow, rainbow wave, star, and wave.
///
/// A failed length keeps brightness `0xFF` and speed `0x1388`, then clears colors.
#[must_use]
pub fn read_simple_zone(mode: u8, raw_len: i32, data: &[u8]) -> ZoneRead {
    let mut parsed = default_read();
    let matched = match mode {
        MODE_STATIC => low_byte(raw_len) == 5 && data.len() >= 5,
        MODE_BREATHING => low_byte(raw_len) == 10 && data.len() >= 10,
        MODE_RAINBOW | MODE_RAINBOW_WAVE | MODE_STAR => low_byte(raw_len) == 4 && data.len() >= 4,
        MODE_WAVE => low_byte(raw_len) == 7 && data.len() >= 7,
        _ => false,
    };
    if !matched {
        return if matches!(mode, MODE_OFF | 0x09..=u8::MAX) {
            parsed
        } else {
            failed_read(parsed.brightness, parsed.speed)
        };
    }
    parsed.brightness = data[1];
    match mode {
        MODE_STATIC => {
            parsed.colors[0] = color_at(data, 2);
            parsed.color_count = 1;
            parsed.speed = 0;
        }
        MODE_BREATHING => {
            parsed.colors[0] = color_at(data, 2);
            parsed.colors[1] = color_at(data, 5);
            parsed.color_count = if parsed.colors[1] == black() { 1 } else { 2 };
            parsed.speed = speed_at(data, 8);
        }
        MODE_WAVE => {
            parsed.colors[0] = color_at(data, 2);
            parsed.color_count = 1;
            parsed.speed = speed_at(data, 5);
        }
        _ => parsed.speed = speed_at(data, 2),
    }
    parsed
}

/// Inputs for a color-cycle or color-stack read.
#[derive(Clone, Copy, Debug)]
pub struct CycleRead<'a> {
    /// True for color stack, which also reads direction.
    pub stack: bool,
    /// Count-register length.
    pub count_raw: i32,
    /// Count-register bytes.
    pub count_data: &'a [u8],
    /// Direction-register length. Ignored unless `stack` is set.
    pub direction_raw: i32,
    /// Direction-register bytes.
    pub direction_data: &'a [u8],
    /// 31-byte body length.
    pub body_raw: i32,
    /// 31-byte body.
    pub body: &'a [u8],
    /// Hardware zone.
    pub zone: u8,
}

/// Color-cycle or color-stack read.
///
/// A failed count still lets a successful 31-byte body replace brightness and speed.
/// The final failure path then clears colors and direction.
#[must_use]
pub fn read_cycle_zone(read: CycleRead<'_>) -> ZoneRead {
    let mut parsed = default_read();
    let mut failed = false;
    if low_byte(read.count_raw) == 5 && read.count_data.len() >= 5 && read.zone < 4 {
        parsed.color_count = read.count_data[usize::from(read.zone) + 1];
    } else {
        failed = true;
    }
    if read.stack {
        if low_byte(read.direction_raw) == 5 && read.direction_data.len() >= 5 && read.zone < 4 {
            parsed.direction = read.direction_data[usize::from(read.zone) + 1];
        } else {
            failed = true;
        }
    }
    if low_byte(read.body_raw) == 31 && read.body.len() >= 31 {
        parsed.brightness = read.body[1];
        let limit = usize::from(parsed.color_count).min(7);
        for (index, color) in parsed.colors.iter_mut().take(limit).enumerate() {
            *color = color_at(read.body, index * 4 + 2);
        }
        parsed.speed = speed_at(read.body, 29);
    } else {
        failed = true;
    }
    if failed {
        failed_read(parsed.brightness, parsed.speed)
    } else {
        parsed
    }
}

fn block(register: u8, data: Vec<u8>) -> BlockWrite {
    BlockWrite { register, data }
}

/// Enable block. `GetDeviceModes`, `SetAllModes`, and `SetZoneMode` send this first.
#[must_use]
pub fn enable_block() -> BlockWrite {
    block(REG_ENABLE, vec![0x04, 0xC6, 0xEB, 0xEA, 0x15])
}

/// Save block. It does not send the enable block.
#[must_use]
pub fn save_block() -> BlockWrite {
    block(REG_SAVE, vec![0x04, 0x9E, 0xEB, 0x00, 0x90])
}

/// Addressable-header resize. Values outside 1 through 60 are clamped.
#[must_use]
pub fn resize_block(size: u8) -> BlockWrite {
    let size = size.clamp(LEDS_MIN, LEDS_MAX);
    block(
        REG_MODE,
        vec![0x09, INIT, INIT, INIT, INIT, INIT, INIT, INIT, size, INIT],
    )
}

fn mode_packet(zones: [u8; 4], sync: u8) -> BlockWrite {
    block(
        REG_MODE,
        vec![
            0x09, zones[0], zones[1], zones[2], zones[3], INIT, INIT, INIT, INIT, sync,
        ],
    )
}

/// `SetAllModes`. The enable block is first. Sync is 1 or 0.
#[must_use]
pub fn set_all_modes(zones: [u8; 4], sync: bool) -> Vec<BlockWrite> {
    vec![enable_block(), mode_packet(zones, u8::from(sync))]
}

/// `SetZoneMode`. Zone 4 or more is rejected before the enable block.
///
/// # Errors
/// Returns [`PrepareError::Zone`] before any byte is built.
pub fn set_zone_mode(zone: u8, mode: u8) -> Result<Vec<BlockWrite>, PrepareError> {
    if zone >= 4 {
        return Err(PrepareError::Zone);
    }
    let mut zones = [INIT; 4];
    zones[usize::from(zone)] = mode;
    Ok(vec![enable_block(), mode_packet(zones, 0)])
}

fn zone_register(mode: u8, zone: u8) -> u8 {
    REG_STATIC
        .wrapping_add(mode.wrapping_sub(1).wrapping_mul(4))
        .wrapping_add(zone)
}

fn push_speed(data: &mut [u8], index: usize, speed: u16) {
    let bytes = speed.to_le_bytes();
    data[index] = bytes[0];
    data[index + 1] = bytes[1];
}

/// `SetZone`. Off and unknown modes build nothing. Zone 4 or more, and more than seven colors, are rejected first.
///
/// # Errors
/// Returns [`PrepareError`] before any byte is built.
pub fn set_zone(zone: u8, mode: u8, config: &ZoneConfig) -> Result<Vec<BlockWrite>, PrepareError> {
    if zone >= 4 {
        return Err(PrepareError::Zone);
    }
    let register = zone_register(mode, zone);
    let mut writes = Vec::new();
    match mode {
        MODE_STATIC => {
            writes.push(block(
                register,
                vec![
                    4,
                    config.brightness,
                    config.colors[0].r,
                    config.colors[0].g,
                    config.colors[0].b,
                ],
            ));
        }
        MODE_BREATHING => {
            let second = if config.color_count == 1 {
                black()
            } else {
                config.colors[1]
            };
            let mut data = vec![INIT; 10];
            data[0] = 9;
            data[1] = config.brightness;
            data[2] = config.colors[0].r;
            data[3] = config.colors[0].g;
            data[4] = config.colors[0].b;
            data[5] = second.r;
            data[6] = second.g;
            data[7] = second.b;
            push_speed(&mut data, 8, config.speed);
            writes.push(block(register, data));
        }
        MODE_RAINBOW | MODE_RAINBOW_WAVE | MODE_STAR => {
            let mut data = vec![INIT; 4];
            data[0] = 3;
            data[1] = config.brightness;
            push_speed(&mut data, 2, config.speed);
            writes.push(block(register, data));
        }
        MODE_WAVE => {
            let mut data = vec![INIT; 7];
            data[0] = 6;
            data[1] = config.brightness;
            data[2] = config.colors[0].r;
            data[3] = config.colors[0].g;
            data[4] = config.colors[0].b;
            push_speed(&mut data, 5, config.speed);
            writes.push(block(register, data));
        }
        MODE_COLOR_CYCLE | MODE_COLOR_STACK => {
            if config.color_count > 7 {
                return Err(PrepareError::Count);
            }
            let mut data = vec![INIT; 31];
            data[0] = 30;
            for index in 0..usize::from(config.color_count) {
                let color = config.colors[index];
                data[1 + index * 4] = config.brightness;
                data[2 + index * 4] = color.r;
                data[3 + index * 4] = color.g;
                data[4 + index * 4] = color.b;
            }
            push_speed(&mut data, 29, config.speed);
            writes.push(block(register, data));
            let mut count = vec![INIT; 5];
            count[0] = 4;
            count[usize::from(zone) + 1] = config.color_count;
            let count_register = if mode == MODE_COLOR_STACK {
                REG_STACK_COUNT
            } else {
                REG_CYCLE_COUNT
            };
            writes.push(block(count_register, count));
            if mode == MODE_COLOR_STACK {
                let mut direction = vec![INIT; 5];
                direction[0] = 4;
                direction[usize::from(zone) + 1] = config.direction;
                writes.push(block(REG_STACK_DIRECTION, direction));
            }
        }
        _ => {}
    }
    Ok(writes)
}

/// `DeviceUpdateMode` for the zones that have LEDs, then one synced mode write.
///
/// # Errors
/// Returns [`PrepareError`] before any byte is built.
pub fn update_mode(
    zones: &[u8],
    mode: u8,
    config: &ZoneConfig,
) -> Result<Vec<BlockWrite>, PrepareError> {
    let mut writes = Vec::new();
    for zone in zones {
        writes.extend(set_zone(*zone, mode, config)?);
    }
    writes.extend(set_all_modes([mode, mode, mode, mode], true));
    Ok(writes)
}

/// Attempt every block. The count includes a block whose transfer failed.
pub fn apply_blocks<B: AmpereBus>(bus: &mut B, address: u8, blocks: &[BlockWrite]) -> usize {
    let mut attempts = 0usize;
    for write in blocks {
        attempts += 1;
        let _ = bus.write_block(address, write.register, &write.data);
    }
    attempts
}

#[cfg(test)]
mod tests {
    use super::{
        ADDRESS, BRIGHTNESS_MAX, CARDS, COLOR_MODE_SPECIFIC, COLOR_NONE, DESCRIPTION,
        EVGA_SUBVENDOR, FLAG_MANUAL_SAVE, INIT, LEDS_MAX, LEDS_MIN, MODE_BREATHING,
        MODE_COLOR_CYCLE, MODE_COLOR_STACK, MODE_OFF, MODE_STATIC, MODE_WAVE, NVIDIA_VENDOR,
        PrepareError, REG_CYCLE_COUNT, REG_ENABLE, REG_MODE, REG_SAVE, REG_STACK_COUNT,
        REG_STACK_DIRECTION, REG_STATIC, SPEED_GENERIC_NORMAL, SPEED_WAVE_FASTEST,
        SPEED_WAVE_SLOWEST, VENDOR, ZONE_NAMES, ZoneConfig, apply_blocks, firmware_version,
        match_pci, mode, mode_index, mode_map, port_reads_firmware, present_zones, read_cycle_zone,
        read_simple_zone, resize_block, save_block, set_all_modes, set_zone, set_zone_mode,
        update_mode,
    };
    use openrustygb_domain::Rgb8;

    fn config(count: u8, speed: u16) -> ZoneConfig {
        let mut colors = [Rgb8::new(0, 0, 0); 7];
        colors[0] = Rgb8::new(1, 2, 3);
        colors[1] = Rgb8::new(4, 5, 6);
        ZoneConfig {
            brightness: 9,
            colors,
            color_count: count,
            speed,
            direction: 1,
        }
    }

    #[test]
    fn pci_rows_and_firmware_length_truncation() {
        assert_eq!(CARDS.len(), 60);
        assert_eq!((CARDS[0].device, CARDS[0].subdevice), (0x2486, 0x3665));
        assert_eq!(CARDS[10].name, CARDS[11].name);
        assert_ne!(CARDS[10].subdevice, CARDS[11].subdevice);
        assert_eq!((CARDS[59].device, CARDS[59].subdevice), (0x2203, 0x4988));
        for (left, row) in CARDS.iter().enumerate() {
            for other in CARDS.iter().skip(left + 1) {
                assert_ne!((row.device, row.subdevice), (other.device, other.subdevice));
            }
        }
        assert!(match_pci(NVIDIA_VENDOR, 0x2488, EVGA_SUBVENDOR, 0x4467).is_some());
        assert!(match_pci(0x1002, 0x2486, EVGA_SUBVENDOR, 0x3665).is_none());
        assert!(match_pci(NVIDIA_VENDOR, 0x2486, 0x19DA, 0x3665).is_none());
        assert!(port_reads_firmware(1));
        assert!(!port_reads_firmware(0));
        assert_eq!(
            firmware_version(6, &[0, 0, 0, 0, 1, 2]).as_deref(),
            Some("1.01.02")
        );
        assert_eq!(
            firmware_version(262, &[9, 9, 9, 9, 10, 3]).as_deref(),
            Some("1.10.03")
        );
        assert!(firmware_version(-1, &[0, 0, 0, 0, 1, 2]).is_none());
        assert!(firmware_version(5, &[0, 0, 0, 0, 1, 2]).is_none());
        let mapped = mode_map(10, &[0, 1, 2, 3, 4, 0, 5, 0, 60, 1]);
        assert_eq!(mapped.modes, [1, 2, 3, 4]);
        assert_eq!(mapped.led_counts, [0, 5, 0, 60]);
        assert_eq!(mapped.sync, Some(1));
        assert_eq!(present_zones(mapped.led_counts), vec![1, 3]);
        let missed = mode_map(-1, &[0; 10]);
        assert_eq!(missed.modes, [0; 4]);
        assert_eq!(missed.sync, None);
        assert_eq!(ZONE_NAMES[3], "Addressable Header");
        assert_eq!(VENDOR, "EVGA");
        assert_eq!(DESCRIPTION, "EVGA Ampere RGB GPU Device");
        assert_eq!(mode("direct").unwrap().value, MODE_STATIC);
        assert_eq!(mode("spectrum-cycle").unwrap().color_mode, COLOR_NONE);
        assert!(mode("breathing").unwrap().speed_min > mode("breathing").unwrap().speed_max);
        assert_eq!(mode("color-stack").unwrap().speed_min, SPEED_WAVE_SLOWEST);
        assert_eq!(mode("color-stack").unwrap().speed_max, SPEED_WAVE_FASTEST);
        assert_eq!(mode("off").unwrap().flags, FLAG_MANUAL_SAVE);
        assert_eq!(mode("color-cycle").unwrap().color_mode, COLOR_MODE_SPECIFIC);
        assert_eq!(mode_index(0xFF), 0);
        assert_eq!(mode_index(MODE_WAVE), 6);
        assert_eq!(SPEED_GENERIC_NORMAL, 0x1388);
    }

    #[test]
    fn zone_packets_keep_init_bytes_and_read_defaults() {
        let static_zone = set_zone(1, MODE_STATIC, &config(1, 0x0102)).unwrap();
        assert_eq!(static_zone.len(), 1);
        assert_eq!(static_zone[0].register, REG_STATIC + 1);
        assert_eq!(static_zone[0].data, vec![4, 9, 1, 2, 3]);
        let breathing = set_zone(0, MODE_BREATHING, &config(1, 0x1388)).unwrap();
        assert_eq!(breathing[0].register, 0xC5);
        assert_eq!(&breathing[0].data[5..8], &[0, 0, 0]);
        assert_eq!(&breathing[0].data[8..10], &[0x88, 0x13]);
        let kept = set_zone(0, MODE_BREATHING, &config(0, 1)).unwrap();
        assert_eq!(&kept[0].data[5..8], &[4, 5, 6]);
        let wave = set_zone(2, MODE_WAVE, &config(1, 0x000A)).unwrap();
        assert_eq!(wave[0].register, 0xD5 + 2);
        assert_eq!(wave[0].data[0], 6);
        let cycle = set_zone(3, MODE_COLOR_CYCLE, &config(2, 0x03E8)).unwrap();
        assert_eq!(cycle.len(), 2);
        assert_eq!(cycle[0].data[0], 30);
        assert_eq!(cycle[0].data[1], 9);
        assert_eq!(&cycle[0].data[5..9], &[9, 4, 5, 6]);
        assert_eq!(cycle[0].data[9], INIT);
        assert_eq!(&cycle[0].data[29..31], &[0xE8, 0x03]);
        assert_eq!(cycle[1].register, REG_CYCLE_COUNT);
        assert_eq!(cycle[1].data, vec![4, INIT, INIT, INIT, 2]);
        let stack = set_zone(0, MODE_COLOR_STACK, &config(2, 0x000A)).unwrap();
        assert_eq!(stack.len(), 3);
        assert_eq!(stack[1].register, REG_STACK_COUNT);
        assert_eq!(stack[1].data[1], 2);
        assert_eq!(stack[2].register, REG_STACK_DIRECTION);
        assert_eq!(stack[2].data[1], 1);
        assert_eq!(set_zone(0, MODE_OFF, &config(1, 0)).unwrap(), []);
        assert_eq!(set_zone(0, 0x09, &config(1, 0)).unwrap(), []);
        assert_eq!(
            set_zone(4, MODE_STATIC, &config(1, 0)),
            Err(PrepareError::Zone)
        );
        assert_eq!(
            set_zone(0, MODE_COLOR_CYCLE, &config(8, 0)),
            Err(PrepareError::Count)
        );
        let modes = set_all_modes([1, 1, 1, 1], true);
        assert_eq!(modes[0].register, REG_ENABLE);
        assert_eq!(modes[0].data, vec![0x04, 0xC6, 0xEB, 0xEA, 0x15]);
        assert_eq!(modes[1].register, REG_MODE);
        assert_eq!(
            modes[1].data,
            vec![9, 1, 1, 1, 1, INIT, INIT, INIT, INIT, 1]
        );
        let one = set_zone_mode(2, 5).unwrap();
        assert_eq!(
            one[1].data,
            vec![9, INIT, INIT, 5, INIT, INIT, INIT, INIT, INIT, 0]
        );
        assert_eq!(set_zone_mode(4, 1), Err(PrepareError::Zone));
        assert_eq!(resize_block(0).data[8], LEDS_MIN);
        assert_eq!(resize_block(61).data[8], LEDS_MAX);
        assert_eq!(resize_block(12).register, REG_MODE);
        assert_eq!(save_block().register, REG_SAVE);
        assert_eq!(save_block().data, vec![0x04, 0x9E, 0xEB, 0x00, 0x90]);
        let update = update_mode(&[0], MODE_STATIC, &config(1, 0)).unwrap();
        assert_eq!(update[0].register, REG_STATIC);
        assert_eq!(update[1].register, REG_ENABLE);
        assert_eq!(update.last().unwrap().data[9], 1);
        let simple = read_simple_zone(MODE_STATIC, 5, &[0, 7, 8, 9, 10]);
        assert_eq!(simple.brightness, 7);
        assert_eq!(simple.speed, 0);
        assert_eq!(simple.colors[0], Rgb8::new(8, 9, 10));
        let missed = read_simple_zone(MODE_STATIC, 4, &[0, 7, 8, 9, 10]);
        assert_eq!(missed.brightness, BRIGHTNESS_MAX);
        assert_eq!(missed.speed, SPEED_GENERIC_NORMAL);
        assert_eq!(missed.color_count, 0);
        let off = read_simple_zone(MODE_OFF, 0, &[]);
        assert_eq!(off.speed, SPEED_GENERIC_NORMAL);
        let body = {
            let mut data = [0u8; 31];
            data[1] = 3;
            data[29] = 0x10;
            data[30] = 0x20;
            data
        };
        let partial = read_cycle_zone(super::CycleRead {
            stack: false,
            count_raw: 4,
            count_data: &[0; 5],
            direction_raw: 0,
            direction_data: &[],
            body_raw: 31,
            body: &body,
            zone: 0,
        });
        assert_eq!(partial.brightness, 3);
        assert_eq!(partial.speed, 0x2010);
        assert_eq!(partial.color_count, 0);
    }

    #[test]
    fn failed_block_still_attempts_the_rest() {
        let blocks = update_mode(&[0, 1], MODE_COLOR_STACK, &config(1, 2)).unwrap();
        let mut bus = Bus {
            fail: true,
            count: 0,
        };
        assert!(blocks.len() > 1);
        assert_eq!(apply_blocks(&mut bus, ADDRESS, &blocks), blocks.len());
        assert_eq!(bus.count, blocks.len());
    }

    struct Bus {
        fail: bool,
        count: usize,
    }

    impl super::AmpereBus for Bus {
        type Error = &'static str;

        fn write_block(
            &mut self,
            address: u8,
            _register: u8,
            data: &[u8],
        ) -> Result<(), Self::Error> {
            assert_eq!(address, ADDRESS);
            assert_ne!(data, []);
            self.count += 1;
            if self.fail { Err("nack") } else { Ok(()) }
        }
    }
}
