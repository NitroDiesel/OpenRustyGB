//! `HyperX` DRAM (native `HyperXDRAMController`).
//!
//! Detection is one `SMBus` receive-byte at `0x27` on an `IF_DRAM_SMBUS`
//! controller, for `JEDEC` `0x0117` and DDR4. Lighting is `SMBus` byte data.
//! The native detector sleeps 1 ms per SPD slot. This crate does not sleep and
//! does not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// Controller address. Identity is `i2c_smbus_read_byte`, not a quick write.
pub const ADDRESS: u8 = 0x27;
/// `JEDEC_KINGSTON`.
pub const JEDEC_KINGSTON: u16 = 0x0117;
/// `SPD_DDR4_SDRAM`.
pub const SPD_DDR4: u8 = 12;
/// Vendor string.
pub const VENDOR: &str = "HyperX";
/// Device description.
pub const DESCRIPTION: &str = "HyperX DRAM Device";
/// Name when Fury and Predator slots are mixed.
pub const NAME_DRAM: &str = "HyperX DRAM";
/// Name when every accepted slot has manufacturer byte `0x06` equal to `0x01`.
pub const NAME_FURY: &str = "HyperX Fury RGB";
/// Name when no accepted slot has manufacturer byte `0x06` equal to `0x01`.
pub const NAME_PREDATOR: &str = "HyperX Predator RGB";

/// UI and stored mode. Direct.
pub const MODE_DIRECT: u8 = 0;
/// Static.
pub const MODE_STATIC: u8 = 1;
/// Rainbow.
pub const MODE_RAINBOW: u8 = 2;
/// Comet.
pub const MODE_COMET: u8 = 3;
/// Heartbeat.
pub const MODE_HEARTBEAT: u8 = 4;
/// Spectrum cycle.
pub const MODE_CYCLE: u8 = 5;
/// Breathing.
pub const MODE_BREATHING: u8 = 6;
/// Bounce.
pub const MODE_BOUNCE: u8 = 7;
/// Blink.
pub const MODE_BLINK: u8 = 8;

/// Apply register.
pub const REG_APPLY: u8 = 0xE1;
/// Opening apply value.
pub const APPLY_OPEN: u8 = 0x01;
/// First closing apply value.
pub const APPLY_COMMIT: u8 = 0x02;
/// Second closing apply value.
pub const APPLY_FINISH: u8 = 0x03;
/// Brightness written for every LED and effect. The argument is not used.
pub const BRIGHTNESS: u8 = 0x64;
/// LEDs on one logical slot.
pub const LEDS_PER_SLOT: u8 = 5;
/// Constructor mode.
pub const INITIAL_MODE: u8 = MODE_DIRECT;

/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;
/// `MODE_COLORS_MODE_SPECIFIC`.
pub const COLOR_SPECIFIC: u32 = 2;
/// `MODE_COLORS_RANDOM`.
pub const COLOR_RANDOM: u32 = 3;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_SPECIFIC: u32 = 1 << 6;
/// `OpenRGB` `MODE_FLAG_HAS_RANDOM_COLOR`.
pub const FLAG_RANDOM: u32 = 1 << 7;

/// Shared slow and normal speed. The UI maximum is smaller.
pub const SPEED_SLOW: u16 = 0x07D0;
/// Shared fast speed for rainbow, comet, breathing, bounce, and the Heartbeat UI.
pub const SPEED_FAST: u16 = 0x0064;
/// Spectrum-cycle slow and normal speed.
pub const SPEED_CYCLE_SLOW: u16 = 0x05DC;
/// Spectrum-cycle fast speed.
pub const SPEED_CYCLE_FAST: u16 = 0x00FA;
/// Blink fast speed. The Heartbeat UI does not use this value.
pub const SPEED_BLINK_FAST: u16 = 0x01F4;
/// Native heartbeat-fast constant. The Heartbeat UI copies the comet speeds.
pub const SPEED_HEARTBEAT_FAST: u16 = 0x01F4;

/// Independent-mode register.
pub const REG_MODE_INDEPENDENT: u8 = 0xE5;
/// Random-color mode register.
pub const REG_MODE_RANDOM: u8 = 0xE3;
/// Custom-color mode register.
pub const REG_MODE_CUSTOM: u8 = 0xE4;
/// Direct wire value.
pub const WIRE_DIRECT: u8 = 0x21;
/// Effect red.
pub const REG_EFFECT_RED: u8 = 0xEC;
/// Effect brightness.
pub const REG_EFFECT_BRIGHTNESS: u8 = 0xDD;

/// Red register of LED 0 for logical slots 0 through 3.
pub const SLOT_BASE: [u8; 4] = [0x11, 0x41, 0x71, 0xA1];
/// Active-slot walk order.
pub const SLOT_MAP: [u8; 4] = [0, 2, 1, 3];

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

/// One `SMBus` byte-data write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteWrite {
    /// Register.
    pub register: u8,
    /// Data byte.
    pub value: u8,
}

/// UI mode metadata. Speeds are not clamped onto the wire.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// UI mode index.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// Default `MODE_COLORS_*` value.
    pub color_mode: u32,
    /// Speed minimum. Several modes invert this against the maximum.
    pub speed_min: u16,
    /// Speed default.
    pub speed: u16,
    /// Speed maximum.
    pub speed_max: u16,
}

/// One SPD slot already read by the caller.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpdSlot {
    /// `SPD` address minus `0x50`.
    pub index: u8,
    /// Manufacturer byte `0x06`. `0x01` is Fury. Every other value is Predator.
    pub manufacturer_06: u8,
}

/// Registered controller identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detection {
    /// `HyperX Fury RGB`, `HyperX Predator RGB`, or mixed `HyperX DRAM`.
    pub name: &'static str,
    /// Raw slot bitmask. Bits `n` and `n + 4` enable logical slot `n`.
    pub slots: u8,
}

/// Rejected before any write is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Direct color count is not five times the active logical slots.
    ColorCount,
    /// Slot index is outside 0 through 3.
    Slot,
    /// LED index is outside the supplied color list, or LED 5 or above on a slot.
    Led,
    /// An effect or specific-color update indexed a missing color.
    EmptyColor,
    /// Zone index is outside the active slot count.
    Zone,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ColorCount => "HyperX DRAM direct update needs one color per active LED",
            Self::Slot => "HyperX DRAM slot is outside 0 through 3",
            Self::Led => "HyperX DRAM LED is outside the color list",
            Self::EmptyColor => "HyperX DRAM effect update needs a color",
            Self::Zone => "HyperX DRAM zone is outside the active slots",
        })
    }
}

impl std::error::Error for PrepareError {}

/// Byte-data bus. A failed byte does not stop the next byte.
pub trait HyperxBus {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// `i2c_smbus_write_byte_data`.
    ///
    /// # Errors
    /// Returns the bus error. Later writes still run.
    fn write_byte_data(&mut self, address: u8, register: u8, value: u8) -> Result<(), Self::Error>;
}

const fn mode_row(
    name: &'static str,
    value: u8,
    flags: u32,
    color_mode: u32,
    speed_min: u16,
    speed: u16,
    speed_max: u16,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        speed_min,
        speed,
        speed_max,
    }
}

/// UI modes in registration order.
pub const MODES: [ModeSpec; 9] = [
    mode_row("Direct", MODE_DIRECT, FLAG_PER_LED, COLOR_PER_LED, 0, 0, 0),
    mode_row(
        "Static",
        MODE_STATIC,
        FLAG_SPECIFIC,
        COLOR_SPECIFIC,
        0,
        0,
        0,
    ),
    mode_row(
        "Rainbow",
        MODE_RAINBOW,
        FLAG_SPEED,
        COLOR_NONE,
        SPEED_SLOW,
        SPEED_SLOW,
        SPEED_FAST,
    ),
    mode_row(
        "Comet",
        MODE_COMET,
        FLAG_SPEED | FLAG_SPECIFIC | FLAG_RANDOM,
        COLOR_SPECIFIC,
        SPEED_SLOW,
        SPEED_SLOW,
        SPEED_FAST,
    ),
    mode_row(
        "Heartbeat",
        MODE_HEARTBEAT,
        FLAG_SPEED | FLAG_SPECIFIC | FLAG_RANDOM,
        COLOR_SPECIFIC,
        SPEED_SLOW,
        SPEED_SLOW,
        SPEED_FAST,
    ),
    mode_row(
        "Spectrum Cycle",
        MODE_CYCLE,
        FLAG_SPEED,
        COLOR_NONE,
        SPEED_CYCLE_SLOW,
        SPEED_CYCLE_SLOW,
        SPEED_CYCLE_FAST,
    ),
    mode_row(
        "Breathing",
        MODE_BREATHING,
        FLAG_SPEED | FLAG_SPECIFIC | FLAG_RANDOM,
        COLOR_SPECIFIC,
        SPEED_SLOW,
        SPEED_SLOW,
        SPEED_FAST,
    ),
    mode_row(
        "Bounce",
        MODE_BOUNCE,
        FLAG_SPEED | FLAG_SPECIFIC | FLAG_RANDOM,
        COLOR_SPECIFIC,
        SPEED_SLOW,
        SPEED_SLOW,
        SPEED_FAST,
    ),
    mode_row(
        "Blink",
        MODE_BLINK,
        FLAG_SPEED | FLAG_SPECIFIC | FLAG_RANDOM,
        COLOR_SPECIFIC,
        SPEED_SLOW,
        SPEED_SLOW,
        SPEED_BLINK_FAST,
    ),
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

/// SPD slot index from an address in `0x50` through `0x57`.
#[must_use]
pub const fn spd_index(address: u8) -> Option<u8> {
    if address >= 0x50 && address < 0x58 {
        Some(address - 0x50)
    } else {
        None
    }
}

#[allow(clippy::cast_lossless)]
const fn widen(value: u8) -> u16 {
    value as u16
}

/// Logical slot `slot` is active when bit `slot` or bit `slot + 4` is set.
#[must_use]
pub const fn slot_active(mask: u8, slot: u8) -> bool {
    if slot >= 4 {
        return false;
    }
    let low = 1u16 << slot;
    let high = 0x10u16 << slot;
    let bits = widen(mask);
    (bits & low) != 0 || (bits & high) != 0
}

/// Active logical slots. Bits 0 and 4 count once.
#[must_use]
pub const fn active_count(mask: u8) -> u8 {
    let mut count = 0u8;
    let mut slot = 0u8;
    while slot < 4 {
        if slot_active(mask, slot) {
            count += 1;
        }
        slot += 1;
    }
    count
}

/// Five LEDs per active logical slot.
#[must_use]
pub const fn led_count(mask: u8) -> u8 {
    active_count(mask) * LEDS_PER_SLOT
}

/// Zone label `HyperX Slot {n}`, 1-based, in count order.
#[must_use]
pub fn zone_name(zone: usize) -> String {
    format!("HyperX Slot {}", zone + 1)
}

/// LED label. `value` is the flat index.
#[must_use]
pub fn led_name(zone: usize, led: usize) -> String {
    format!("HyperX Slot {}, LED {}", zone + 1, led + 1)
}

/// Receive-byte result then every SPD slot. A negative result ignores the slots.
///
/// An index of 8 or more does not stick in the `unsigned char` mask. It still
/// updates the Fury or Predator flag. An empty mask does not register. This
/// function does not sleep.
#[must_use]
pub fn detect(identity: i32, slots: &[SpdSlot]) -> Option<Detection> {
    if identity < 0 {
        return None;
    }
    let mut mask = 0u8;
    let mut fury = false;
    let mut predator = false;
    for slot in slots {
        if slot.index < 8 {
            mask |= 1 << slot.index;
        }
        if slot.manufacturer_06 == 0x01 {
            fury = true;
        } else {
            predator = true;
        }
    }
    if mask == 0 {
        return None;
    }
    let name = if fury && !predator {
        NAME_FURY
    } else if !fury && predator {
        NAME_PREDATOR
    } else {
        NAME_DRAM
    };
    Some(Detection { name, slots: mask })
}

/// UI mode. `spectrum-cycle` matches `Spectrum Cycle`.
#[must_use]
pub fn mode_from_name(name: &str) -> Option<&'static ModeSpec> {
    let normalized = name.replace('-', " ");
    MODES
        .iter()
        .find(|mode| mode.name.eq_ignore_ascii_case(&normalized))
}

fn push(writes: &mut Vec<ByteWrite>, register: u8, value: u8) {
    writes.push(ByteWrite { register, value });
}

fn close_apply(writes: &mut Vec<ByteWrite>) {
    push(writes, REG_APPLY, APPLY_COMMIT);
    push(writes, REG_APPLY, APPLY_FINISH);
}

fn speed_bytes(speed: u16) -> (u8, u8) {
    let bytes = speed.to_be_bytes();
    (bytes[0], bytes[1])
}

fn word(writes: &mut Vec<ByteWrite>, msb_register: u8, msb: u8, lsb: u8) {
    push(writes, msb_register, msb);
    push(writes, msb_register.wrapping_add(1), lsb);
}

/// `SendApply`: register `E1` values `02` then `03`.
#[must_use]
pub fn send_apply() -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    close_apply(&mut writes);
    writes
}

/// Effect color. Brightness is `0x64`. The packet includes its own apply.
#[must_use]
pub fn set_effect_color(color: Rgb8) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    push(&mut writes, REG_APPLY, APPLY_OPEN);
    push(&mut writes, REG_EFFECT_RED, color.r);
    push(&mut writes, REG_EFFECT_RED.wrapping_add(1), color.g);
    push(&mut writes, REG_EFFECT_RED.wrapping_add(2), color.b);
    push(&mut writes, REG_EFFECT_BRIGHTNESS, BRIGHTNESS);
    close_apply(&mut writes);
    writes
}

fn led_bytes(slot: u8, led: u8, color: Rgb8) -> Vec<ByteWrite> {
    let base = SLOT_BASE[usize::from(slot)];
    let stride = led.saturating_mul(3);
    let mut writes = Vec::new();
    push(&mut writes, REG_APPLY, APPLY_OPEN);
    push(&mut writes, base.wrapping_add(stride), color.r);
    push(
        &mut writes,
        base.wrapping_add(stride).wrapping_add(1),
        color.g,
    );
    push(
        &mut writes,
        base.wrapping_add(stride).wrapping_add(2),
        color.b,
    );
    push(
        &mut writes,
        base.wrapping_add(0x10).wrapping_add(stride),
        BRIGHTNESS,
    );
    writes
}

/// Slot overload. A slot of 4 or more, or an LED of 5 or more, writes nothing.
///
/// # Errors
/// Returns [`PrepareError::Slot`] or [`PrepareError::Led`] before any byte is built.
pub fn set_led_slot(slot: u8, led: u8, color: Rgb8) -> Result<Vec<ByteWrite>, PrepareError> {
    if slot >= 4 {
        return Err(PrepareError::Slot);
    }
    if led >= LEDS_PER_SLOT {
        return Err(PrepareError::Led);
    }
    Ok(led_bytes(slot, led, color))
}

/// Flat LED to `(logical slot, LED inside the slot)`.
///
/// The walk follows [`SLOT_MAP`] and counts only active slots. If the LED's slot
/// is past the active count, the native loop leaves `slot` on the last mapped
/// slot, which is 3, and still writes.
#[must_use]
pub fn resolve_led(mask: u8, led: u32) -> (u8, u8) {
    let led_slot = i32::try_from(led / u32::from(LEDS_PER_SLOT)).unwrap_or(i32::MAX);
    let within = u8::try_from(led % u32::from(LEDS_PER_SLOT)).unwrap_or(0);
    let mut slot_id = -1i32;
    let mut slot = SLOT_MAP[SLOT_MAP.len() - 1];
    for mapped in SLOT_MAP {
        slot = mapped;
        if slot_active(mask, mapped) {
            slot_id += 1;
        }
        if slot_id == led_slot {
            break;
        }
    }
    (slot, within)
}

/// `SetLEDColor(led)`. Does not send the closing apply.
#[must_use]
pub fn set_led(mask: u8, led: u32, color: Rgb8) -> Vec<ByteWrite> {
    let (slot, within) = resolve_led(mask, led);
    led_bytes(slot, within, color)
}

/// `SetAllColors`. Direct mode writes `E5 = 21` once per active slot, in map order.
#[must_use]
pub fn set_all_colors(mask: u8, mode: u8, color: Rgb8) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    push(&mut writes, REG_APPLY, APPLY_OPEN);
    for mapped in SLOT_MAP {
        if !slot_active(mask, mapped) {
            continue;
        }
        if mode == MODE_DIRECT {
            push(&mut writes, REG_MODE_INDEPENDENT, WIRE_DIRECT);
        }
        for led in 0..LEDS_PER_SLOT {
            let base = SLOT_BASE[usize::from(mapped)];
            let stride = led.saturating_mul(3);
            push(&mut writes, base.wrapping_add(stride), color.r);
            push(
                &mut writes,
                base.wrapping_add(stride).wrapping_add(1),
                color.g,
            );
            push(
                &mut writes,
                base.wrapping_add(stride).wrapping_add(2),
                color.b,
            );
            push(
                &mut writes,
                base.wrapping_add(0x10).wrapping_add(stride),
                BRIGHTNESS,
            );
        }
    }
    close_apply(&mut writes);
    writes
}

/// `SetMode`. Static always writes custom `E4 = 09`. Rainbow and cycle always
/// write the random register. An unknown mode writes only the apply bytes.
#[must_use]
pub fn set_mode(mode: u8, random: bool, speed: u16) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    push(&mut writes, REG_APPLY, APPLY_OPEN);
    let mode_register = if random {
        REG_MODE_RANDOM
    } else {
        REG_MODE_CUSTOM
    };
    let (msb, lsb) = speed_bytes(speed);
    match mode {
        MODE_DIRECT => push(&mut writes, REG_MODE_INDEPENDENT, WIRE_DIRECT),
        MODE_STATIC => push(&mut writes, REG_MODE_CUSTOM, 0x09),
        MODE_RAINBOW => {
            push(&mut writes, REG_MODE_RANDOM, 0x05);
            word(&mut writes, 0xD1, msb, lsb);
        }
        MODE_COMET => {
            push(&mut writes, mode_register, 0x08);
            word(&mut writes, 0xD1, msb, lsb);
        }
        MODE_HEARTBEAT => {
            push(&mut writes, mode_register, 0x07);
            word(&mut writes, 0xDB, msb, lsb);
            word(&mut writes, 0xD3, msb, lsb);
            word(&mut writes, 0xEA, 0x03, 0xE8);
        }
        MODE_CYCLE => {
            push(&mut writes, REG_MODE_RANDOM, 0x04);
            word(&mut writes, 0xD3, msb, lsb);
            word(&mut writes, 0xD5, msb, lsb);
        }
        MODE_BREATHING => {
            push(&mut writes, mode_register, 0x03);
            word(&mut writes, 0xD7, msb, lsb);
            word(&mut writes, 0xD9, msb, lsb);
            word(&mut writes, 0xDB, 0x00, 0x00);
        }
        MODE_BOUNCE => {
            push(&mut writes, mode_register, 0x02);
            word(&mut writes, 0xD1, msb, lsb);
        }
        MODE_BLINK => {
            push(&mut writes, mode_register, 0x06);
            word(&mut writes, 0xDB, msb, lsb);
            word(&mut writes, 0xD3, 0x07, 0xD4);
        }
        _ => {}
    }
    close_apply(&mut writes);
    writes
}

/// Direct `DeviceUpdateLEDs` guarded by the active LED count.
///
/// A short or long list is rejected before any byte is built. A mask with no
/// active slot and an empty list is the closing apply only.
///
/// # Errors
/// Returns [`PrepareError::ColorCount`] when the list length is not [`led_count`].
pub fn direct_colors(mask: u8, colors: &[Rgb8]) -> Result<Vec<ByteWrite>, PrepareError> {
    if colors.len() != usize::from(led_count(mask)) {
        return Err(PrepareError::ColorCount);
    }
    let mut writes = Vec::new();
    for (index, color) in colors.iter().enumerate() {
        let led = u32::try_from(index).unwrap_or(u32::MAX);
        writes.extend(set_led(mask, led, *color));
    }
    writes.extend(send_apply());
    Ok(writes)
}

/// Native direct `DeviceUpdateLEDs` for any color length, then one apply.
///
/// An empty list still applies. LEDs past the active count use [`resolve_led`].
#[must_use]
pub fn update_leds_direct(mask: u8, colors: &[Rgb8]) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    for (index, color) in colors.iter().enumerate() {
        let led = u32::try_from(index).unwrap_or(u32::MAX);
        writes.extend(set_led(mask, led, *color));
    }
    writes.extend(send_apply());
    writes
}

/// Non-direct `DeviceUpdateLEDs`. Only `colors[0]` is sent.
///
/// # Errors
/// Returns [`PrepareError::EmptyColor`] before any byte is built when `colors` is empty.
pub fn effect_update(colors: &[Rgb8]) -> Result<Vec<ByteWrite>, PrepareError> {
    colors
        .first()
        .map(|color| set_effect_color(*color))
        .ok_or(PrepareError::EmptyColor)
}

/// `DeviceUpdateSingleLED`. Non-direct mode applies inside the effect packet and again.
///
/// # Errors
/// Returns [`PrepareError::Led`] before any byte is built when `led` is outside `colors`.
pub fn update_single_led(
    mask: u8,
    mode: u8,
    led: usize,
    colors: &[Rgb8],
) -> Result<Vec<ByteWrite>, PrepareError> {
    let Some(color) = colors.get(led).copied() else {
        return Err(PrepareError::Led);
    };
    let mut writes = if mode == MODE_DIRECT {
        let index = u32::try_from(led).unwrap_or(u32::MAX);
        set_led(mask, index, color)
    } else {
        set_effect_color(color)
    };
    writes.extend(send_apply());
    Ok(writes)
}

/// `DeviceUpdateZoneLEDs`. Non-direct mode ignores the zone and uses `colors[0]`.
///
/// # Errors
/// Returns [`PrepareError::Zone`], [`PrepareError::ColorCount`], or
/// [`PrepareError::EmptyColor`] before any byte is built.
pub fn update_zone(
    mask: u8,
    mode: u8,
    zone: usize,
    colors: &[Rgb8],
) -> Result<Vec<ByteWrite>, PrepareError> {
    if mode != MODE_DIRECT {
        return effect_update(colors);
    }
    if zone >= usize::from(active_count(mask)) {
        return Err(PrepareError::Zone);
    }
    let start = zone * usize::from(LEDS_PER_SLOT);
    if colors.len() < start + usize::from(LEDS_PER_SLOT) {
        return Err(PrepareError::ColorCount);
    }
    let mut writes = Vec::new();
    for offset in 0..usize::from(LEDS_PER_SLOT) {
        let index = start + offset;
        let led = u32::try_from(index).unwrap_or(u32::MAX);
        writes.extend(set_led(mask, led, colors[index]));
    }
    writes.extend(send_apply());
    Ok(writes)
}

/// `DeviceUpdateMode`. Specific color appends [`set_effect_color`] after the mode packet.
///
/// Random is true only when `color_mode` is [`COLOR_RANDOM`]. Direct, rainbow, and
/// cycle send no color when the caller passes [`COLOR_NONE`].
///
/// # Errors
/// Returns [`PrepareError::EmptyColor`] before any byte is built when a specific
/// color was requested and `colors` is empty.
pub fn device_update_mode(
    mode: u8,
    color_mode: u32,
    speed: u16,
    colors: &[Rgb8],
) -> Result<Vec<ByteWrite>, PrepareError> {
    if color_mode == COLOR_SPECIFIC && colors.is_empty() {
        return Err(PrepareError::EmptyColor);
    }
    let mut writes = set_mode(mode, color_mode == COLOR_RANDOM, speed);
    if color_mode == COLOR_SPECIFIC {
        writes.extend(set_effect_color(colors[0]));
    }
    Ok(writes)
}

/// Attempt every write. The returned count includes bytes whose transfer failed.
pub fn apply_writes<B: HyperxBus>(bus: &mut B, address: u8, writes: &[ByteWrite]) -> usize {
    let mut attempts = 0usize;
    for write in writes {
        attempts += 1;
        let _ = bus.write_byte_data(address, write.register, write.value);
    }
    attempts
}

#[cfg(test)]
mod tests {
    use super::{
        ADDRESS, APPLY_COMMIT, APPLY_FINISH, APPLY_OPEN, BRIGHTNESS, ByteWrite, COLOR_NONE,
        COLOR_PER_LED, COLOR_RANDOM, COLOR_SPECIFIC, DESCRIPTION, FLAG_PER_LED, FLAG_RANDOM,
        FLAG_SPECIFIC, FLAG_SPEED, INITIAL_MODE, JEDEC_KINGSTON, MODE_BLINK, MODE_BREATHING,
        MODE_COMET, MODE_CYCLE, MODE_DIRECT, MODE_HEARTBEAT, MODE_RAINBOW, MODE_STATIC, NAME_DRAM,
        NAME_FURY, NAME_PREDATOR, PrepareError, REG_APPLY, REG_EFFECT_BRIGHTNESS, REG_EFFECT_RED,
        REG_MODE_CUSTOM, REG_MODE_INDEPENDENT, REG_MODE_RANDOM, SPD_DDR4, SPEED_BLINK_FAST,
        SPEED_CYCLE_FAST, SPEED_CYCLE_SLOW, SPEED_FAST, SPEED_HEARTBEAT_FAST, SPEED_SLOW, SpdSlot,
        VENDOR, active_count, apply_writes, detect, device_update_mode, direct_colors, dram_smbus,
        effect_update, led_count, led_name, mode_from_name, resolve_led, send_apply,
        set_all_colors, set_effect_color, set_led_slot, set_mode, spd_index, update_leds_direct,
        update_single_led, update_zone, zone_name,
    };
    use openrustygb_domain::Rgb8;

    fn slot(index: u8, manufacturer_06: u8) -> SpdSlot {
        SpdSlot {
            index,
            manufacturer_06,
        }
    }

    fn color(red: u8, green: u8, blue: u8) -> Rgb8 {
        Rgb8::new(red, green, blue)
    }

    fn at(write: ByteWrite, register: u8, value: u8) {
        assert_eq!((write.register, write.value), (register, value));
    }

    fn has(writes: &[ByteWrite], register: u8, value: u8) -> bool {
        writes
            .iter()
            .any(|write| write.register == register && write.value == value)
    }

    #[test]
    fn identity_names_and_paired_slot_bits() {
        assert!(dram_smbus(0x1022, 0x790B));
        assert!(dram_smbus(0x8086, 0x7F23));
        assert!(!dram_smbus(0, 0x790B));
        assert!(!dram_smbus(0xFFFF, 0xFFFF));
        assert_eq!(JEDEC_KINGSTON, 0x0117);
        assert_eq!(SPD_DDR4, 12);
        assert_eq!(ADDRESS, 0x27);
        assert_eq!(spd_index(0x50), Some(0));
        assert_eq!(spd_index(0x57), Some(7));
        assert_eq!(spd_index(0x58), None);
        assert!(detect(-1, &[slot(0, 0x01)]).is_none());
        assert!(detect(0, &[]).is_none());
        assert!(detect(1, &[slot(8, 0x01)]).is_none());

        let fury = detect(0, &[slot(0, 0x01)]).unwrap();
        assert_eq!(fury.name, NAME_FURY);
        assert_eq!(fury.slots, 0x01);
        let predator = detect(1, &[slot(1, 0x00)]).unwrap();
        assert_eq!(predator.name, NAME_PREDATOR);
        assert_eq!(predator.slots, 0x02);
        let mixed = detect(0, &[slot(0, 0x01), slot(1, 0x00)]).unwrap();
        assert_eq!(mixed.name, NAME_DRAM);
        assert_eq!(mixed.slots, 0x03);
        let high = detect(0, &[slot(0, 0x01), slot(8, 0x00)]).unwrap();
        assert_eq!((high.name, high.slots), (NAME_DRAM, 0x01));

        assert_eq!(active_count(0x11), 1);
        assert_eq!(led_count(0x11), 5);
        assert_eq!(active_count(0x01), active_count(0x10));
        assert_eq!(active_count(0x0F), 4);
        assert_eq!(led_count(0x0F), 20);
        assert_eq!(active_count(0xF0), 4);
        assert_eq!(INITIAL_MODE, MODE_DIRECT);
        assert_eq!(VENDOR, "HyperX");
        assert_eq!(DESCRIPTION, "HyperX DRAM Device");

        let heartbeat = mode_from_name("heartbeat").unwrap();
        assert_eq!(heartbeat.speed_min, SPEED_SLOW);
        assert_eq!(heartbeat.speed_max, SPEED_FAST);
        assert_ne!(heartbeat.speed_max, SPEED_HEARTBEAT_FAST);
        assert_eq!(heartbeat.color_mode, COLOR_SPECIFIC);
        assert_eq!(heartbeat.flags, FLAG_SPEED | FLAG_SPECIFIC | FLAG_RANDOM);
        let blink = mode_from_name("blink").unwrap();
        assert_eq!(blink.speed_max, SPEED_BLINK_FAST);
        let cycle = mode_from_name("spectrum-cycle").unwrap();
        assert_eq!(cycle.value, MODE_CYCLE);
        assert_eq!(
            (cycle.speed_min, cycle.speed_max),
            (SPEED_CYCLE_SLOW, SPEED_CYCLE_FAST)
        );
        assert_eq!(cycle.color_mode, COLOR_NONE);
        let rainbow = mode_from_name("Rainbow").unwrap();
        assert!(rainbow.speed_min > rainbow.speed_max);
        assert_eq!(rainbow.flags, FLAG_SPEED);
        let direct = mode_from_name("direct").unwrap();
        assert_eq!(direct.flags, FLAG_PER_LED);
        assert_eq!(direct.color_mode, COLOR_PER_LED);
        assert_eq!(zone_name(0), "HyperX Slot 1");
        assert_eq!(led_name(1, 2), "HyperX Slot 2, LED 3");
        assert!(mode_from_name("music").is_none());
    }

    #[test]
    fn mode_bytes_direct_order_and_double_apply() {
        let static_mode = set_mode(MODE_STATIC, true, 0x0102);
        at(static_mode[0], REG_APPLY, APPLY_OPEN);
        at(static_mode[1], REG_MODE_CUSTOM, 0x09);
        assert!(!has(&static_mode, REG_MODE_RANDOM, 0x09));
        at(static_mode[2], REG_APPLY, APPLY_COMMIT);
        at(static_mode[3], REG_APPLY, APPLY_FINISH);

        let rainbow = set_mode(MODE_RAINBOW, false, SPEED_SLOW);
        at(rainbow[1], REG_MODE_RANDOM, 0x05);
        at(rainbow[2], 0xD1, 0x07);
        at(rainbow[3], 0xD2, 0xD0);
        assert!(!has(&rainbow, REG_MODE_CUSTOM, 0x05));
        let wide = set_mode(MODE_RAINBOW, false, 0x0100);
        at(wide[2], 0xD1, 0x01);
        at(wide[3], 0xD2, 0x00);
        let unclamped = set_mode(MODE_RAINBOW, false, 1);
        at(unclamped[3], 0xD2, 0x01);

        let heartbeat = set_mode(MODE_HEARTBEAT, false, 0x0102);
        at(heartbeat[1], REG_MODE_CUSTOM, 0x07);
        at(heartbeat[2], 0xDB, 0x01);
        at(heartbeat[3], 0xDC, 0x02);
        at(heartbeat[4], 0xD3, 0x01);
        at(heartbeat[5], 0xD4, 0x02);
        at(heartbeat[6], 0xEA, 0x03);
        at(heartbeat[7], 0xEB, 0xE8);

        let blink = set_mode(MODE_BLINK, true, 0x0102);
        at(blink[1], REG_MODE_RANDOM, 0x06);
        at(blink[2], 0xDB, 0x01);
        at(blink[3], 0xDC, 0x02);
        at(blink[4], 0xD3, 0x07);
        at(blink[5], 0xD4, 0xD4);
        let comet = set_mode(MODE_COMET, true, SPEED_FAST);
        at(comet[1], REG_MODE_RANDOM, 0x08);
        let cycle = set_mode(MODE_CYCLE, false, SPEED_CYCLE_SLOW);
        at(cycle[1], REG_MODE_RANDOM, 0x04);
        at(cycle[2], 0xD3, 0x05);
        at(cycle[3], 0xD4, 0xDC);
        at(cycle[4], 0xD5, 0x05);
        at(cycle[5], 0xD6, 0xDC);
        let direct = set_mode(MODE_DIRECT, true, 0xFFFF);
        at(direct[1], REG_MODE_INDEPENDENT, 0x21);
        assert!(!has(&direct, REG_MODE_RANDOM, 0x21));
        assert_eq!(set_mode(0x09, true, 0), send_apply_open_close());

        let breathing = set_mode(MODE_BREATHING, false, 0x0004);
        at(breathing[1], REG_MODE_CUSTOM, 0x03);
        at(breathing[6], 0xDB, 0x00);
        at(breathing[7], 0xDC, 0x00);

        assert_eq!(resolve_led(0x01, 0), (0, 0));
        assert_eq!(resolve_led(0x05, 5), (2, 0));
        assert_eq!(resolve_led(0x0A, 0), (1, 0));
        assert_eq!(resolve_led(0x0F, 10), (1, 0));
        assert_eq!(resolve_led(0x0F, 15), (3, 0));
        assert_eq!(resolve_led(0x01, 5), (3, 0));
        assert_eq!(resolve_led(0x00, 0), (3, 0));

        let colors = [
            color(0x11, 0x22, 0x33),
            color(0x44, 0x55, 0x66),
            color(0x77, 0x88, 0x99),
            color(0xAA, 0xBB, 0xCC),
            color(0xDE, 0xAD, 0xBE),
        ];
        let frame = direct_colors(0x01, &colors).unwrap();
        assert_eq!(frame.len(), 27);
        at(frame[0], REG_APPLY, APPLY_OPEN);
        at(frame[1], 0x11, 0x11);
        at(frame[2], 0x12, 0x22);
        at(frame[3], 0x13, 0x33);
        at(frame[4], 0x21, BRIGHTNESS);
        at(frame[6], 0x14, 0x44);
        at(frame[25], REG_APPLY, APPLY_COMMIT);
        at(frame[26], REG_APPLY, APPLY_FINISH);
        assert!(direct_colors(0x01, &colors[..4]).is_err());
        assert_eq!(update_leds_direct(0x01, &[]), send_apply());

        let effect = set_effect_color(color(0x10, 0x20, 0x30));
        at(effect[1], REG_EFFECT_RED, 0x10);
        at(effect[2], 0xED, 0x20);
        at(effect[3], 0xEE, 0x30);
        at(effect[4], REG_EFFECT_BRIGHTNESS, BRIGHTNESS);
        let ignored = effect_update(&[color(0x10, 0x20, 0x30), color(1, 2, 3)]).unwrap();
        assert_eq!(ignored, effect);
        assert_eq!(effect_update(&[]), Err(PrepareError::EmptyColor));

        let single = update_single_led(0x01, MODE_STATIC, 0, &colors).unwrap();
        assert_eq!(single.len(), effect.len() + send_apply().len());
        assert_eq!(&single[single.len() - 2..], send_apply().as_slice());
        let all = set_all_colors(0x05, MODE_DIRECT, color(9, 8, 7));
        at(all[1], REG_MODE_INDEPENDENT, 0x21);
        at(all[2], 0x11, 9);
        at(all[22], REG_MODE_INDEPENDENT, 0x21);
        at(all[23], 0x71, 9);
        let static_all = set_all_colors(0x05, MODE_STATIC, color(9, 8, 7));
        assert!(!has(&static_all, REG_MODE_INDEPENDENT, 0x21));
    }

    fn send_apply_open_close() -> Vec<ByteWrite> {
        let mut writes = Vec::new();
        writes.push(ByteWrite {
            register: REG_APPLY,
            value: APPLY_OPEN,
        });
        writes.extend(send_apply());
        writes
    }

    #[test]
    fn failed_write_still_attempts_every_byte_and_short_lists_build_nothing() {
        let packet = set_effect_color(color(1, 2, 3));
        let mut bus = Bus {
            fail: true,
            writes: Vec::new(),
        };
        assert_eq!(apply_writes(&mut bus, ADDRESS, &packet), packet.len());
        assert_eq!(bus.writes.len(), packet.len());
        assert_eq!(bus.writes[0], (REG_APPLY, APPLY_OPEN));
        assert_eq!(bus.writes[4], (REG_EFFECT_BRIGHTNESS, BRIGHTNESS));
        assert!(set_led_slot(4, 0, color(1, 2, 3)).is_err());
        assert!(set_led_slot(0, 5, color(1, 2, 3)).is_err());
        assert_eq!(
            device_update_mode(MODE_STATIC, COLOR_SPECIFIC, 0, &[]),
            Err(PrepareError::EmptyColor)
        );
        let specific =
            device_update_mode(MODE_STATIC, COLOR_SPECIFIC, 0, &[color(0xAB, 0xCD, 0xEF)]).unwrap();
        assert!(has(&specific, REG_MODE_CUSTOM, 0x09));
        assert!(has(&specific, REG_EFFECT_RED, 0xAB));
        let none = device_update_mode(MODE_RAINBOW, COLOR_NONE, SPEED_SLOW, &[]).unwrap();
        assert!(!has(&none, REG_EFFECT_RED, 0));
        let random = device_update_mode(MODE_STATIC, COLOR_RANDOM, 9, &[color(1, 2, 3)]).unwrap();
        assert!(has(&random, REG_MODE_CUSTOM, 0x09));
        assert!(!has(&random, REG_EFFECT_RED, 1));
        let asked = device_update_mode(MODE_RAINBOW, COLOR_SPECIFIC, 4, &[color(5, 6, 7)]).unwrap();
        assert!(has(&asked, REG_MODE_RANDOM, 0x05));
        assert!(has(&asked, REG_EFFECT_RED, 5));
        assert!(update_zone(0x01, MODE_DIRECT, 1, &[color(1, 2, 3); 5]).is_err());
        let zone = update_zone(0x05, MODE_DIRECT, 1, &[color(1, 2, 3); 10]).unwrap();
        at(zone[1], 0x71, 1);
        let effect_zone = update_zone(0x05, MODE_STATIC, 9, &[color(4, 5, 6)]).unwrap();
        assert!(has(&effect_zone, REG_EFFECT_RED, 4));
        assert_eq!(
            update_single_led(0x01, MODE_DIRECT, 3, &[color(1, 2, 3)]),
            Err(PrepareError::Led)
        );
    }

    struct Bus {
        fail: bool,
        writes: Vec<(u8, u8)>,
    }

    impl super::HyperxBus for Bus {
        type Error = &'static str;

        fn write_byte_data(
            &mut self,
            address: u8,
            register: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            assert_eq!(address, ADDRESS);
            self.writes.push((register, value));
            if self.fail { Err("nack") } else { Ok(()) }
        }
    }
}
