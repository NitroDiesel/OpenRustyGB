//! `TeamGroup` T-Force Xtreem `DRAM` (native `TForceXtreemController`).
//!
//! One `REGISTER_I2C_DRAM_DETECTOR` for JEDEC `046E` and DDR4. Address `77`
//! remaps SPD slots onto 13 module addresses. Lighting is `SMBus` ENE register
//! access. The folded strip stores red, blue, then green. This crate does not
//! open a bus and does not sleep.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// Remap controller address. It is not one of the 13 module addresses.
pub const REMAP_ADDRESS: u8 = 0x77;
/// `JEDEC_TEAMGROUP`.
pub const JEDEC_TEAMGROUP: u16 = 0x046E;
/// `SPD_DDR4_SDRAM`.
pub const SPD_DDR4: u8 = 12;
/// LEDs on the folded strip.
pub const LED_COUNT: usize = 15;
/// Direct mode UI value. It is not a wire mode.
pub const UI_DIRECT: u16 = 0xFFFF;
/// Apply register value.
pub const APPLY: u8 = 0x01;
/// `I2C_SMBUS_WRITE`. A non-negative quick write means the address is occupied.
pub const SMBUS_WRITE: u8 = 0;
/// Vendor string.
pub const VENDOR: &str = "TeamGroup";
/// Device name.
pub const NAME: &str = "T-Force Xtreem RGB";
/// Device description.
pub const DESCRIPTION: &str = "TeamGroup T-Force Xtreem DRAM";
/// Zone name.
pub const ZONE_NAME: &str = "DRAM";

/// Direct-color base.
pub const REG_COLORS_DIRECT: u16 = 0xE100;
/// Effect-color base.
pub const REG_COLORS_EFFECT: u16 = 0xE300;
/// Direct-enable register.
pub const REG_DIRECT: u16 = 0xE020;
/// Mode register.
pub const REG_MODE: u16 = 0xE021;
/// Speed register.
pub const REG_SPEED: u16 = 0xE022;
/// Direction register.
pub const REG_DIRECTION: u16 = 0xE023;
/// Apply register.
pub const REG_APPLY: u16 = 0xE02F;
/// Remap slot index.
pub const REG_SLOT_INDEX: u16 = 0xE0F8;
/// Remap `I2C` address. The stored byte is the address shifted left by 1.
pub const REG_I2C_ADDRESS: u16 = 0xE0F9;

/// Wire forward. The UI calls this right.
pub const WIRE_FORWARD: u8 = 0x00;
/// Wire reverse. The UI calls this left.
pub const WIRE_REVERSE: u8 = 0x01;
/// `MODE_DIRECTION_LEFT`.
pub const DIRECTION_LEFT: u32 = 0;
/// `MODE_DIRECTION_RIGHT`.
pub const DIRECTION_RIGHT: u32 = 1;

/// Slowest speed. The UI minimum is larger than the maximum.
pub const SPEED_SLOWEST: u8 = 0x04;
/// Normal speed.
pub const SPEED_NORMAL: u8 = 0x02;
/// Fastest speed.
pub const SPEED_FASTEST: u8 = 0x00;

/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;
/// `MODE_COLORS_RANDOM`.
pub const COLOR_RANDOM: u32 = 3;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_DIRECTION_LR`.
pub const FLAG_DIRECTION: u32 = 1 << 1;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_HAS_RANDOM_COLOR`.
pub const FLAG_RANDOM: u32 = 1 << 7;

/// Off.
pub const MODE_OFF: u8 = 0;
/// Static.
pub const MODE_STATIC: u8 = 1;
/// Breathing.
pub const MODE_BREATHING: u8 = 2;
/// Spectrum-cycle breathing. Random breathing uses this wire value.
pub const MODE_SPECTRUM_BREATHING: u8 = 6;
/// Chase fade.
pub const MODE_CHASE_FADE: u8 = 7;
/// Spectrum-cycle chase fade.
pub const MODE_SPECTRUM_CHASE_FADE: u8 = 8;
/// Chase.
pub const MODE_CHASE: u8 = 9;
/// Spectrum-cycle chase.
pub const MODE_SPECTRUM_CHASE: u8 = 10;
/// Spectrum-cycle wave. It is not a UI mode.
pub const MODE_SPECTRUM_WAVE: u8 = 11;
/// Chase rainbow pulse. It is not a UI mode.
pub const MODE_CHASE_RAINBOW_PULSE: u8 = 12;

/// Module addresses. `0x77` is absent. `0x78` is present and `0x77` is not between `0x76` and `0x78`.
pub const ADDRESSES: [u8; 13] = [
    0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x78, 0x39, 0x3A, 0x3B, 0x3C, 0x3D,
];

/// `IF_DRAM_SMBUS` pairs. Vendor `0` and `FFFF/FFFF` do not match.
pub const DRAM_SMBUS: [(u16, u16); 12] = [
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

/// One `SMBus` transfer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Op {
    /// Device address.
    pub address: u8,
    /// `SMBus` command.
    pub command: u8,
    /// Payload.
    pub payload: Payload,
}

/// Word, byte, or 3-byte block payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Payload {
    /// `write_word_data` value. The register is byte-swapped.
    Word(u16),
    /// `write_byte_data` value.
    Byte(u8),
    /// `write_block_data` payload. Length is 3. Order is red, blue, green.
    Block([u8; 3]),
}

/// UI mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// UI value. Direct is `0xFFFF`.
    pub value: u16,
    /// Mode flags.
    pub flags: u32,
    /// Default color mode.
    pub color_mode: u32,
    /// Speed minimum.
    pub speed_min: u8,
    /// Speed maximum.
    pub speed_max: u8,
    /// Speed default.
    pub speed: u8,
}

/// Registers read back into a mode. LED values stay 0, so every LED copies LED 0.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeRead {
    /// Matching UI index. Unmatched hardware stays at index 0.
    pub index: usize,
    /// A UI row matched the remapped value.
    pub matched: bool,
    /// Color mode stored when a row matches.
    pub color_mode: u32,
    /// Speed, present only when the row has the speed flag.
    pub speed: Option<u8>,
    /// UI direction, present only when the row has the direction flag.
    pub direction: Option<u32>,
}

/// Rejected before any transfer is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Color count is not 15, or a single LED has no color.
    ColorCount,
    /// LED index is outside 0 through 14.
    Led,
    /// Zone index is not 0.
    Zone,
    /// Address is not one of the 13 module addresses.
    Address,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ColorCount => "T-Force Xtreem color update needs 15 colors",
            Self::Led => "T-Force Xtreem LED is outside 0 through 14",
            Self::Zone => "T-Force Xtreem zone is not the DRAM zone",
            Self::Address => "T-Force Xtreem address is not one of the 13 module addresses",
        })
    }
}

impl std::error::Error for PrepareError {}

/// `SMBus` bus. A failed transfer does not stop the next transfer.
pub trait XtreemBus {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// `i2c_smbus_write_word_data`.
    ///
    /// # Errors
    /// Returns the bus error. Later transfers still run.
    fn write_word_data(&mut self, address: u8, command: u8, value: u16) -> Result<(), Self::Error>;

    /// `i2c_smbus_write_byte_data`.
    ///
    /// # Errors
    /// Returns the bus error. Later transfers still run.
    fn write_byte_data(&mut self, address: u8, command: u8, value: u8) -> Result<(), Self::Error>;

    /// `i2c_smbus_write_block_data`.
    ///
    /// # Errors
    /// Returns the bus error. Later transfers still run.
    fn write_block_data(
        &mut self,
        address: u8,
        command: u8,
        data: &[u8],
    ) -> Result<(), Self::Error>;
}

const fn row(
    name: &'static str,
    value: u16,
    flags: u32,
    color_mode: u32,
    has_speed: bool,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        speed_min: if has_speed { SPEED_SLOWEST } else { 0 },
        speed_max: if has_speed { SPEED_FASTEST } else { 0 },
        speed: if has_speed { SPEED_NORMAL } else { 0 },
    }
}

/// UI modes in registration order. Spectrum-cycle wave and chase rainbow pulse are absent.
pub const MODES: [ModeSpec; 22] = [
    row("Direct", UI_DIRECT, FLAG_PER_LED, COLOR_PER_LED, false),
    row("Off", 0, 0, COLOR_NONE, false),
    row("Static", 1, FLAG_PER_LED, COLOR_PER_LED, false),
    row(
        "Breathing",
        2,
        FLAG_RANDOM | FLAG_PER_LED | FLAG_SPEED,
        COLOR_PER_LED,
        true,
    ),
    row(
        "Flashing",
        3,
        FLAG_PER_LED | FLAG_SPEED,
        COLOR_PER_LED,
        true,
    ),
    row("Spectrum Cycle", 4, FLAG_SPEED, COLOR_NONE, true),
    row("Rainbow", 5, FLAG_SPEED | FLAG_DIRECTION, COLOR_NONE, true),
    row(
        "Chase Fade",
        7,
        FLAG_RANDOM | FLAG_PER_LED | FLAG_SPEED | FLAG_DIRECTION,
        COLOR_PER_LED,
        true,
    ),
    row(
        "Chase",
        9,
        FLAG_RANDOM | FLAG_PER_LED | FLAG_SPEED | FLAG_DIRECTION,
        COLOR_PER_LED,
        true,
    ),
    row("Random Flicker", 13, FLAG_SPEED, COLOR_NONE, true),
    row("Stack", 14, FLAG_SPEED | FLAG_DIRECTION, COLOR_NONE, true),
    row("Pong", 15, FLAG_SPEED | FLAG_DIRECTION, COLOR_NONE, true),
    row("Fill up", 16, FLAG_SPEED | FLAG_DIRECTION, COLOR_NONE, true),
    row("Neon Sign", 17, FLAG_SPEED, COLOR_NONE, true),
    row("Wave", 18, FLAG_SPEED, COLOR_NONE, true),
    row("Double Wave", 19, FLAG_SPEED, COLOR_NONE, true),
    row("Mixer", 20, FLAG_SPEED, COLOR_NONE, true),
    row("Spectrum Cycle 2", 21, FLAG_SPEED, COLOR_NONE, true),
    row("Fire Breathing", 22, FLAG_SPEED, COLOR_NONE, true),
    row("Spectrum Cycle 3", 23, FLAG_SPEED, COLOR_NONE, true),
    row("Slither", 24, FLAG_SPEED, COLOR_NONE, true),
    row("T-Force Xtreem", 25, FLAG_SPEED, COLOR_NONE, true),
];

/// `IF_DRAM_SMBUS`.
#[must_use]
pub const fn dram_smbus(vendor: u16, device: u16) -> bool {
    let mut index = 0;
    while index < DRAM_SMBUS.len() {
        if DRAM_SMBUS[index].0 == vendor && DRAM_SMBUS[index].1 == device {
            return true;
        }
        index += 1;
    }
    false
}

/// SPD index for addresses `0x50` through `0x57`.
#[must_use]
pub const fn spd_index(address: u8) -> Option<u8> {
    if address >= 0x50 && address < 0x58 {
        Some(address - 0x50)
    } else {
        None
    }
}

/// One of the 13 lighting addresses.
#[must_use]
pub fn module_address(address: u8) -> bool {
    ADDRESSES.contains(&address)
}

/// Folded LED position. Even indexes count up from 0. Odd indexes count down from 14.
#[must_use]
pub const fn led_offset(led: u32) -> Option<u32> {
    if led >= 15 {
        return None;
    }
    if led & 1 == 1 {
        Some(14 - (led >> 1))
    } else {
        Some(led >> 1)
    }
}

/// Byte-swapped ENE register word passed to `write_word_data`.
#[must_use]
pub const fn register_word(register: u16) -> u16 {
    register.swap_bytes()
}

/// A negative receive-byte is followed by a byte read at command `0x00`.
#[must_use]
pub const fn needs_register_fallback(receive: i32) -> bool {
    receive < 0
}

/// Identity. Registers `0x90` through `0xA0` must equal `register - 0x80`.
#[must_use]
pub fn identity(receive: i32, fallback: i32, registers: &[i32]) -> bool {
    let gate = if receive >= 0 { receive } else { fallback };
    if gate < 0 || registers.len() != 0xA1 - 0x90 {
        return false;
    }
    for (index, value) in registers.iter().enumerate() {
        let expected = i32::try_from(0x10 + index).unwrap_or(i32::MAX);
        if *value != expected {
            return false;
        }
    }
    true
}

/// First free remap address. A non-negative quick write is occupied and is skipped.
#[must_use]
pub fn remap_address(slot_index: i32, quick: &[i32]) -> Option<u8> {
    if slot_index < 0 {
        return None;
    }
    let mut index = slot_index - 1;
    for result in quick {
        index += 1;
        if index < 0 || index >= i32::try_from(ADDRESSES.len()).unwrap_or(i32::MAX) {
            return None;
        }
        if *result < 0 {
            return Some(ADDRESSES[usize::try_from(index).unwrap_or(0)]);
        }
    }
    None
}

fn select(address: u8, register: u16) -> Op {
    Op {
        address,
        command: 0x00,
        payload: Payload::Word(register_word(register)),
    }
}

fn write_byte(address: u8, value: u8) -> Op {
    Op {
        address,
        command: 0x01,
        payload: Payload::Byte(value),
    }
}

fn write_block(address: u8, data: [u8; 3]) -> Op {
    Op {
        address,
        command: 0x03,
        payload: Payload::Block(data),
    }
}

fn register_byte(address: u8, register: u16, value: u8) -> Vec<Op> {
    vec![select(address, register), write_byte(address, value)]
}

/// Remap writes at `0x77`. The address byte is shifted left by 1.
#[must_use]
pub fn remap_writes(slot_index: u8, address: u8) -> Vec<Op> {
    let mut writes = register_byte(REMAP_ADDRESS, REG_SLOT_INDEX, slot_index);
    writes.extend(register_byte(REMAP_ADDRESS, REG_I2C_ADDRESS, address << 1));
    writes
}

fn color_channels(color: Rgb8) -> [u8; 3] {
    [color.r, color.b, color.g]
}

fn color_buffer(colors: &[Rgb8]) -> [u8; LED_COUNT * 3] {
    let mut buffer = [0u8; LED_COUNT * 3];
    for (led, color) in colors.iter().enumerate() {
        let offset =
            3 * usize::try_from(led_offset(u32::try_from(led).unwrap_or(u32::MAX)).unwrap_or(0))
                .unwrap_or(0);
        let channels = color_channels(*color);
        buffer[offset] = channels[0];
        buffer[offset + 1] = channels[1];
        buffer[offset + 2] = channels[2];
    }
    buffer
}

fn color_blocks(address: u8, base: u16, colors: &[Rgb8]) -> Vec<Op> {
    let buffer = color_buffer(colors);
    let mut writes = Vec::new();
    let mut sent = 0u16;
    while usize::from(sent) < buffer.len() {
        let start = usize::from(sent);
        writes.push(select(address, base.wrapping_add(sent)));
        writes.push(write_block(
            address,
            [buffer[start], buffer[start + 1], buffer[start + 2]],
        ));
        sent += 3;
    }
    writes
}

/// Direct colors. There is no apply.
///
/// # Errors
/// Returns [`PrepareError::ColorCount`] or [`PrepareError::Address`] before any transfer is built.
pub fn direct_colors(address: u8, colors: &[Rgb8]) -> Result<Vec<Op>, PrepareError> {
    if !module_address(address) {
        return Err(PrepareError::Address);
    }
    if colors.len() != LED_COUNT {
        return Err(PrepareError::ColorCount);
    }
    Ok(color_blocks(address, REG_COLORS_DIRECT, colors))
}

/// Effect colors, then one apply.
///
/// # Errors
/// Returns [`PrepareError::ColorCount`] or [`PrepareError::Address`] before any transfer is built.
pub fn effect_colors(address: u8, colors: &[Rgb8]) -> Result<Vec<Op>, PrepareError> {
    if !module_address(address) {
        return Err(PrepareError::Address);
    }
    if colors.len() != LED_COUNT {
        return Err(PrepareError::ColorCount);
    }
    let mut writes = color_blocks(address, REG_COLORS_EFFECT, colors);
    writes.extend(register_byte(address, REG_APPLY, APPLY));
    Ok(writes)
}

/// One direct or effect LED. Effect mode applies. Direct mode does not.
///
/// # Errors
/// Returns [`PrepareError`] before any transfer is built.
pub fn set_led(
    address: u8,
    direct: bool,
    led: usize,
    colors: &[Rgb8],
) -> Result<Vec<Op>, PrepareError> {
    if !module_address(address) {
        return Err(PrepareError::Address);
    }
    if led >= LED_COUNT {
        return Err(PrepareError::Led);
    }
    let Some(color) = colors.get(led).copied() else {
        return Err(PrepareError::ColorCount);
    };
    let base = if direct {
        REG_COLORS_DIRECT
    } else {
        REG_COLORS_EFFECT
    };
    let offset =
        3 * u16::try_from(led_offset(u32::try_from(led).unwrap_or(0)).unwrap_or(0)).unwrap_or(0);
    let mut writes = vec![
        select(address, base.wrapping_add(offset)),
        write_block(address, color_channels(color)),
    ];
    if !direct {
        writes.extend(register_byte(address, REG_APPLY, APPLY));
    }
    Ok(writes)
}

/// Zone update. Every LED value is 0, so LED 0 and `colors[0]` are written 15 times.
///
/// # Errors
/// Returns [`PrepareError`] before any transfer is built.
pub fn update_zone(
    address: u8,
    direct: bool,
    zone: usize,
    colors: &[Rgb8],
) -> Result<Vec<Op>, PrepareError> {
    if zone != 0 {
        return Err(PrepareError::Zone);
    }
    if colors.is_empty() {
        return Err(PrepareError::ColorCount);
    }
    let mut writes = Vec::new();
    for _ in 0..LED_COUNT {
        writes.extend(set_led(address, direct, 0, colors)?);
    }
    Ok(writes)
}

fn wire_mode(value: u16, color_mode: u32) -> u16 {
    if color_mode != COLOR_RANDOM {
        return value;
    }
    match u8::try_from(value).ok() {
        Some(MODE_CHASE) => u16::from(MODE_SPECTRUM_CHASE),
        Some(MODE_BREATHING) => u16::from(MODE_SPECTRUM_BREATHING),
        Some(MODE_CHASE_FADE) => u16::from(MODE_SPECTRUM_CHASE_FADE),
        _ => value,
    }
}

fn wire_direction(ui_direction: u32) -> u8 {
    match ui_direction {
        DIRECTION_LEFT => WIRE_REVERSE,
        DIRECTION_RIGHT => WIRE_FORWARD,
        _ => 0,
    }
}

/// `SetDirect`.
#[must_use]
pub fn set_direct(address: u8, enabled: bool) -> Vec<Op> {
    let mut writes = register_byte(address, REG_DIRECT, u8::from(enabled));
    writes.extend(register_byte(address, REG_APPLY, APPLY));
    writes
}

/// `DeviceUpdateMode`. Direct only enables the direct register. Other modes write
/// mode, speed, and direction, apply, then clear the direct register and apply again.
#[must_use]
pub fn mode_update(
    address: u8,
    spec: &ModeSpec,
    speed: u8,
    ui_direction: u32,
    color_mode: u32,
) -> Vec<Op> {
    if spec.value == UI_DIRECT {
        return set_direct(address, true);
    }
    let mode = u8::try_from(wire_mode(spec.value, color_mode)).unwrap_or(0);
    let used_speed = if spec.flags & FLAG_SPEED == 0 {
        0
    } else {
        speed
    };
    let used_direction = if spec.flags & FLAG_DIRECTION == 0 {
        0
    } else {
        wire_direction(ui_direction)
    };
    let mut writes = register_byte(address, REG_MODE, mode);
    writes.extend(register_byte(address, REG_SPEED, used_speed));
    writes.extend(register_byte(address, REG_DIRECTION, used_direction));
    writes.extend(register_byte(address, REG_APPLY, APPLY));
    writes.extend(set_direct(address, false));
    writes
}

/// UI mode. `fill-up` matches `Fill up`.
#[must_use]
pub fn mode_from_name(name: &str) -> Option<&'static ModeSpec> {
    MODES.iter().find(|mode| {
        let hyphenated = mode.name.to_ascii_lowercase().replace(' ', "-");
        name.eq_ignore_ascii_case(mode.name) || name.eq_ignore_ascii_case(&hyphenated)
    })
}

/// LED label. The index is 0-based.
#[must_use]
pub fn led_name(index: usize) -> String {
    format!("DRAM LED {index}")
}

/// Read the mode registers. A non-zero direct register forces UI Direct.
#[must_use]
pub fn read_mode(mode_reg: u8, speed_reg: u8, direction_reg: u8, direct_reg: u8) -> ModeRead {
    let mut value = u16::from(mode_reg);
    let mut color_mode = COLOR_PER_LED;
    if direct_reg != 0 {
        value = UI_DIRECT;
    } else {
        match mode_reg {
            MODE_OFF | 5 | 4 | 13 => color_mode = COLOR_NONE,
            MODE_SPECTRUM_CHASE => {
                value = u16::from(MODE_CHASE);
                color_mode = COLOR_RANDOM;
            }
            MODE_SPECTRUM_BREATHING => {
                value = u16::from(MODE_BREATHING);
                color_mode = COLOR_RANDOM;
            }
            MODE_SPECTRUM_CHASE_FADE => {
                value = u16::from(MODE_CHASE_FADE);
                color_mode = COLOR_RANDOM;
            }
            _ => {}
        }
    }
    let Some((index, spec)) = MODES
        .iter()
        .enumerate()
        .find(|(_, mode)| mode.value == value)
    else {
        return ModeRead {
            index: 0,
            matched: false,
            color_mode,
            speed: None,
            direction: None,
        };
    };
    ModeRead {
        index,
        matched: true,
        color_mode,
        speed: (spec.flags & FLAG_SPEED != 0).then_some(speed_reg),
        direction: (spec.flags & FLAG_DIRECTION != 0).then_some(if direction_reg == WIRE_FORWARD {
            DIRECTION_RIGHT
        } else {
            DIRECTION_LEFT
        }),
    }
}

/// Attempt every transfer. The count includes transfers that fail.
pub fn apply_ops<B: XtreemBus>(bus: &mut B, ops: &[Op]) -> usize {
    let mut attempts = 0usize;
    for op in ops {
        attempts += 1;
        let _ = match op.payload {
            Payload::Word(value) => bus.write_word_data(op.address, op.command, value),
            Payload::Byte(value) => bus.write_byte_data(op.address, op.command, value),
            Payload::Block(data) => bus.write_block_data(op.address, op.command, &data),
        };
    }
    attempts
}

#[cfg(test)]
mod tests {
    use super::{
        ADDRESSES, APPLY, COLOR_NONE, COLOR_PER_LED, COLOR_RANDOM, DESCRIPTION, DIRECTION_LEFT,
        DIRECTION_RIGHT, DRAM_SMBUS, FLAG_DIRECTION, FLAG_PER_LED, FLAG_RANDOM, FLAG_SPEED,
        JEDEC_TEAMGROUP, LED_COUNT, MODE_OFF, MODE_SPECTRUM_BREATHING, MODE_SPECTRUM_CHASE,
        MODE_SPECTRUM_WAVE, NAME, Payload, PrepareError, REG_APPLY, REG_COLORS_DIRECT, REG_DIRECT,
        REG_I2C_ADDRESS, REG_MODE, REG_SLOT_INDEX, REMAP_ADDRESS, SMBUS_WRITE, SPD_DDR4,
        SPEED_FASTEST, SPEED_NORMAL, SPEED_SLOWEST, VENDOR, ZONE_NAME, apply_ops, direct_colors,
        dram_smbus, effect_colors, identity, led_name, led_offset, mode_from_name, mode_update,
        module_address, needs_register_fallback, read_mode, register_word, remap_address,
        remap_writes, set_led, spd_index, update_zone,
    };
    use openrustygb_domain::Rgb8;

    fn paint(red: u8, green: u8, blue: u8) -> Rgb8 {
        Rgb8::new(red, green, blue)
    }

    fn word(op: &super::Op) -> u16 {
        match op.payload {
            Payload::Word(value) => value,
            _ => panic!("expected word"),
        }
    }

    fn block(op: &super::Op) -> [u8; 3] {
        match op.payload {
            Payload::Block(data) => data,
            _ => panic!("expected block"),
        }
    }

    #[test]
    fn identity_remap_and_folded_slots() {
        assert!(dram_smbus(0x1022, 0x790B));
        assert!(dram_smbus(0x8086, DRAM_SMBUS[11].1));
        assert!(!dram_smbus(0, 0x790B));
        assert!(!dram_smbus(0xFFFF, 0xFFFF));
        assert_eq!(JEDEC_TEAMGROUP, 0x046E);
        assert_eq!(SPD_DDR4, 12);
        assert_eq!(ADDRESSES.len(), 13);
        assert!(!module_address(REMAP_ADDRESS));
        assert!(module_address(0x78));
        assert!(!module_address(0x77));
        assert_eq!(spd_index(0x52), Some(2));
        assert_eq!(spd_index(0x58), None);
        assert!(needs_register_fallback(-1));
        assert!(!needs_register_fallback(0));
        let mut registers = [0i32; 17];
        for (index, value) in registers.iter_mut().enumerate() {
            *value = i32::try_from(0x10 + index).unwrap();
        }
        assert!(identity(0, -1, &registers));
        assert!(identity(-1, 1, &registers));
        assert!(!identity(-1, -1, &registers));
        registers[16] = 0;
        assert!(!identity(0, 0, &registers));
        assert_eq!(remap_address(0, &[-1]), Some(0x70));
        assert_eq!(remap_address(0, &[0, -1]), Some(0x71));
        assert_eq!(remap_address(8, &[-1]), Some(0x39));
        assert!(remap_address(12, &[0]).is_none());
        assert!(remap_address(-1, &[-1]).is_none());
        let writes = remap_writes(2, 0x71);
        assert_eq!(writes[0].address, REMAP_ADDRESS);
        assert_eq!(word(&writes[0]), register_word(REG_SLOT_INDEX));
        assert_eq!(writes[1].payload, Payload::Byte(2));
        assert_eq!(word(&writes[2]), register_word(REG_I2C_ADDRESS));
        assert_eq!(writes[3].payload, Payload::Byte(0xE2));
        assert_eq!(led_offset(0), Some(0));
        assert_eq!(led_offset(1), Some(14));
        assert_eq!(led_offset(2), Some(1));
        assert_eq!(led_offset(14), Some(7));
        assert_eq!(led_offset(15), None);
        assert_eq!(register_word(0xE021), 0x21E0);
        assert_eq!(register_word(REG_COLORS_DIRECT), 0x00E1);
        assert_eq!(led_name(0), "DRAM LED 0");
        assert_eq!(led_name(14), "DRAM LED 14");
        assert_eq!(
            (VENDOR, NAME, DESCRIPTION, ZONE_NAME),
            (
                "TeamGroup",
                "T-Force Xtreem RGB",
                "TeamGroup T-Force Xtreem DRAM",
                "DRAM"
            )
        );
        assert_eq!(SMBUS_WRITE, 0);
        let breathing = mode_from_name("breathing").unwrap();
        assert!(breathing.speed_min > breathing.speed_max);
        assert_eq!(
            (breathing.speed_min, breathing.speed, breathing.speed_max),
            (SPEED_SLOWEST, SPEED_NORMAL, SPEED_FASTEST)
        );
        assert_eq!(breathing.flags, FLAG_RANDOM | FLAG_PER_LED | FLAG_SPEED);
        assert_eq!(mode_from_name("fill-up").unwrap().value, 16);
        assert_eq!(mode_from_name("t-force-xtreem").unwrap().value, 25);
        assert!(mode_from_name("chase").unwrap().flags & FLAG_DIRECTION != 0);
        assert!(mode_from_name("spectrum-wave").is_none());
        assert_eq!(MODE_SPECTRUM_WAVE, 11);
        let read = read_mode(MODE_SPECTRUM_CHASE, 0x04, 0x00, 0);
        assert_eq!(read.index, 8);
        assert_eq!(read.color_mode, COLOR_RANDOM);
        assert_eq!(read.direction, Some(DIRECTION_RIGHT));
        let forced = read_mode(MODE_OFF, 0, 1, 1);
        assert_eq!(forced.index, 0);
        assert_eq!(forced.color_mode, COLOR_PER_LED);
        assert!(forced.speed.is_none());
        let off = read_mode(0, 9, 1, 0);
        assert_eq!(off.color_mode, COLOR_NONE);
        assert!(off.direction.is_none());
        assert_eq!(read_mode(MODE_SPECTRUM_BREATHING, 2, 5, 0).index, 3);
        assert!(!read_mode(MODE_SPECTRUM_WAVE, 0, 0, 0).matched);
    }

    #[test]
    fn color_blocks_are_red_blue_green_and_direct_does_not_apply() {
        let mut colors = vec![paint(0, 0, 0); LED_COUNT];
        colors[0] = paint(0x11, 0x22, 0x33);
        colors[1] = paint(0x44, 0x55, 0x66);
        let direct = direct_colors(0x70, &colors).unwrap();
        assert_eq!(direct.len(), LED_COUNT * 2);
        assert_eq!(word(&direct[0]), register_word(REG_COLORS_DIRECT));
        assert_eq!(block(&direct[1]), [0x11, 0x33, 0x22]);
        assert_eq!(block(&direct[direct.len() - 1]), [0x44, 0x66, 0x55]);
        assert!(direct.iter().all(|op| op.command != 0x01));
        let effect = effect_colors(0x70, &colors).unwrap();
        assert_eq!(effect.len(), LED_COUNT * 2 + 2);
        assert_eq!(word(&effect[effect.len() - 2]), register_word(REG_APPLY));
        assert_eq!(effect.last().unwrap().payload, Payload::Byte(APPLY));
        assert!(direct_colors(0x70, &colors[..14]).is_err());
        assert_eq!(
            direct_colors(REMAP_ADDRESS, &colors),
            Err(PrepareError::Address)
        );
        let one = set_led(0x71, false, 2, &colors).unwrap();
        assert_eq!(block(&one[1]), [0, 0, 0]);
        assert_eq!(one.last().unwrap().payload, Payload::Byte(APPLY));
        assert!(set_led(0x71, true, 15, &colors).is_err());
        let zone = update_zone(0x70, true, 0, &colors).unwrap();
        assert_eq!(zone.len(), LED_COUNT * 2);
        assert!(zone.iter().all(|op| matches!(
            op.payload,
            Payload::Word(_) | Payload::Block([0x11, 0x33, 0x22])
        )));
        assert!(update_zone(0x70, true, 1, &colors).is_err());
        let direct_mode = mode_from_name("direct").unwrap();
        let enabled = mode_update(0x70, direct_mode, 0xFF, DIRECTION_LEFT, COLOR_PER_LED);
        assert_eq!(word(&enabled[0]), register_word(REG_DIRECT));
        assert_eq!(enabled[1].payload, Payload::Byte(1));
        assert!(enabled.iter().all(word_is_not_mode));
        let breathing = mode_from_name("breathing").unwrap();
        let random = mode_update(0x70, breathing, 0x04, DIRECTION_RIGHT, COLOR_RANDOM);
        assert_eq!(random[1].payload, Payload::Byte(MODE_SPECTRUM_BREATHING));
        assert_eq!(random[3].payload, Payload::Byte(0x04));
        assert_eq!(random[5].payload, Payload::Byte(0));
        assert_eq!(random.last().unwrap().payload, Payload::Byte(APPLY));
        assert_eq!(random[random.len() - 3].payload, Payload::Byte(0));
        let rainbow = mode_from_name("rainbow").unwrap();
        let left = mode_update(0x72, rainbow, 0x02, DIRECTION_LEFT, COLOR_NONE);
        assert_eq!(left[5].payload, Payload::Byte(1));
        let right = mode_update(0x72, rainbow, 9, DIRECTION_RIGHT, COLOR_NONE);
        assert_eq!(right[5].payload, Payload::Byte(0));
        let static_mode = mode_from_name("static").unwrap();
        let held = mode_update(0x70, static_mode, 0xFF, DIRECTION_LEFT, COLOR_PER_LED);
        assert_eq!(held[1].payload, Payload::Byte(1));
        assert_eq!(held[3].payload, Payload::Byte(0));
        assert_eq!(held[5].payload, Payload::Byte(0));
    }

    fn word_is_not_mode(op: &super::Op) -> bool {
        match op.payload {
            Payload::Word(value) => value != register_word(REG_MODE),
            _ => true,
        }
    }

    #[test]
    fn failed_transfer_still_attempts_the_rest() {
        let colors = vec![paint(1, 2, 3); LED_COUNT];
        let ops = effect_colors(0x70, &colors).unwrap();
        let mut bus = Bus {
            fail: true,
            attempts: 0,
        };
        assert_eq!(apply_ops(&mut bus, &ops), ops.len());
        assert_eq!(bus.attempts, ops.len());
    }

    struct Bus {
        fail: bool,
        attempts: usize,
    }

    impl super::XtreemBus for Bus {
        type Error = &'static str;

        fn write_word_data(
            &mut self,
            address: u8,
            command: u8,
            _value: u16,
        ) -> Result<(), Self::Error> {
            assert_eq!((address, command), (0x70, 0x00));
            self.attempts += 1;
            if self.fail { Err("nack") } else { Ok(()) }
        }

        fn write_byte_data(
            &mut self,
            address: u8,
            command: u8,
            _value: u8,
        ) -> Result<(), Self::Error> {
            assert_eq!((address, command), (0x70, 0x01));
            self.attempts += 1;
            if self.fail { Err("nack") } else { Ok(()) }
        }

        fn write_block_data(
            &mut self,
            address: u8,
            command: u8,
            data: &[u8],
        ) -> Result<(), Self::Error> {
            assert_eq!((address, command, data.len()), (0x70, 0x03, 3));
            self.attempts += 1;
            if self.fail { Err("nack") } else { Ok(()) }
        }
    }
}
