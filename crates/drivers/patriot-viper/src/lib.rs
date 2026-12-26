//! Patriot Viper RGB DRAM (native `PatriotViperController`).
//!
//! Detection quick-writes address `0x77` on an `IF_DRAM_SMBUS` controller, then
//! accepts SPD slots whose manufacturer bytes are `MICSYS_D`. Each controller
//! register call is two `SMBus` byte writes. This crate does not sleep, does
//! not start the keepalive thread, and does not open `SMBus`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// Controller address.
pub const ADDRESS: u8 = 0x77;
/// Quick-write value `I2C_SMBUS_WRITE`.
pub const SMBUS_WRITE: u8 = 0x00;
/// JEDEC id `JEDEC_PATRIOT`.
pub const JEDEC_PATRIOT: u16 = 0x8501;
/// SPD type `SPD_DDR4_SDRAM`.
pub const SPD_DDR4: u8 = 12;
/// SPD addresses scanned by the DRAM detector.
pub const SPD_ADDRESSES: [u8; 8] = [0x50, 0x51, 0x52, 0x53, 0x54, 0x55, 0x56, 0x57];
/// Manufacturer bytes `MICSYS_D`.
pub const MANUFACTURER: [u8; 8] = [0x4D, 0x49, 0x43, 0x53, 0x59, 0x53, 0x5F, 0x44];

/// Device name stored by the controller.
pub const NAME: &str = "Patriot Viper RGB";
/// Product vendor.
pub const VENDOR: &str = "Patriot";
/// Device description.
pub const DESCRIPTION: &str = "Patriot Viper Device";
/// Single zone name.
pub const ZONE_NAME: &str = "Patriot Viper RGB";
/// LEDs updated by the RGB controller. The loop is fixed at 5.
pub const LED_COUNT: usize = 5;
/// Constructor leaves `active_mode` at Direct.
pub const ACTIVE_MODE: usize = 0;

/// Start frame register.
pub const REG_START: u8 = 0xFF;
/// Static preamble register.
pub const REG_STATIC: u8 = 0x01;
/// Mode register.
pub const REG_MODE: u8 = 0x03;
/// Direct color for LED 0. Later LEDs add their index.
pub const REG_DIRECT_COLOR: u8 = 0x30;
/// Apply register.
pub const REG_APPLY: u8 = 0x35;
/// Effect color for LED 0. Later LEDs add their index.
pub const REG_EFFECT_COLOR: u8 = 0x3B;

/// Dark.
pub const MODE_DARK: u8 = 0x00;
/// Breathing.
pub const MODE_BREATHING: u8 = 0x01;
/// Viper.
pub const MODE_VIPER: u8 = 0x02;
/// Heartbeat.
pub const MODE_HEARTBEAT: u8 = 0x03;
/// Marquee.
pub const MODE_MARQUEE: u8 = 0x04;
/// Raindrop.
pub const MODE_RAINDROP: u8 = 0x05;
/// Aurora.
pub const MODE_AURORA: u8 = 0x06;
/// Direct wire mode. The UI Direct value is `0xFFFF` and calls `SetDirect`.
pub const MODE_DIRECT: u8 = 0x07;
/// Neon.
pub const MODE_NEON: u8 = 0x08;
/// UI Direct mode value. It is not a wire mode.
pub const UI_DIRECT: u16 = 0xFFFF;

/// `MODE_COLORS_RANDOM`.
pub const COLOR_RANDOM: u32 = 3;
/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_HAS_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_HAS_RANDOM_COLOR`.
pub const FLAG_HAS_RANDOM_COLOR: u32 = 1 << 7;

/// Non-breathing slowest speed.
pub const SPEED_MIN: u8 = 0xC8;
/// Non-breathing default speed.
pub const SPEED_DEFAULT: u8 = 0x64;
/// Non-breathing fastest speed.
pub const SPEED_MAX: u8 = 0x14;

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

/// UI mode metadata.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// UI value. Direct is `0xFFFF`.
    pub value: u16,
    /// Mode flags.
    pub flags: u32,
    /// `MODE_COLORS_*` value passed to `SetMode`.
    pub color_mode: u32,
    /// Speed minimum.
    pub speed_min: u8,
    /// Speed default.
    pub speed: u8,
    /// Speed maximum.
    pub speed_max: u8,
}

/// Native step tables. Missing keys read as 0, which is what `std::map::operator[]` inserts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeTable {
    /// Step count. `-1` means the mode is written immediately.
    pub steps: i32,
    /// Sub-step count.
    pub sub_steps: i32,
    /// Fixed speed. `-1` means the caller speed is kept.
    pub speed: i32,
}

/// Keepalive counters. The crate does not wait.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Keepalive {
    /// Current step.
    pub step: i32,
    /// Current sub-step.
    pub sub_step: i32,
    /// Wire mode.
    pub mode: u8,
    /// Speed stored by `SetMode`.
    pub speed: u8,
}

/// Result of `SetMode` or `SetDirect`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModePlan {
    /// Bytes written before a keepalive thread would start.
    pub writes: Vec<ByteWrite>,
    /// Present when native would start the thread at step 0.
    pub keepalive: Option<Keepalive>,
    /// `direct` flag after the call.
    pub direct: bool,
    /// Speed stored on the controller.
    pub speed: u8,
}

/// Rejected before any write is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// The RGB update indexes five colors.
    ColorCount,
    /// LED index is outside 0 through 4.
    Led,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ColorCount => "Patriot Viper update needs five colors",
            Self::Led => "Patriot Viper LED is outside 0 through 4",
        })
    }
}

impl std::error::Error for PrepareError {}

/// Byte-data bus.
pub trait ViperBus {
    /// Transport error. A failed byte does not stop the next byte.
    type Error: Send + Sync + 'static;

    /// `i2c_smbus_write_quick`.
    fn write_quick(&mut self, address: u8, value: u8) -> i32;

    /// Write one register.
    ///
    /// # Errors
    /// Returns the bus error. Later writes still run.
    fn write_byte_data(&mut self, address: u8, register: u8, value: u8) -> Result<(), Self::Error>;
}

#[allow(clippy::cast_lossless)]
const fn widen(value: u8) -> u16 {
    value as u16
}

const fn mode_row(
    name: &'static str,
    value: u16,
    flags: u32,
    color_mode: u32,
    speed_min: u8,
    speed: u8,
    speed_max: u8,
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
    mode_row("Direct", UI_DIRECT, FLAG_HAS_PER_LED_COLOR, 1, 0, 0, 0),
    mode_row("Dark", widen(MODE_DARK), 0, COLOR_NONE, 0, 0, 0),
    mode_row(
        "Breathing",
        widen(MODE_BREATHING),
        FLAG_HAS_PER_LED_COLOR | FLAG_HAS_RANDOM_COLOR,
        COLOR_RANDOM,
        0x06,
        0x06,
        0x06,
    ),
    mode_row(
        "Viper",
        widen(MODE_VIPER),
        FLAG_HAS_PER_LED_COLOR | FLAG_HAS_RANDOM_COLOR,
        COLOR_RANDOM,
        0x3C,
        0x3C,
        0x3C,
    ),
    mode_row(
        "Heartbeat",
        widen(MODE_HEARTBEAT),
        FLAG_HAS_PER_LED_COLOR | FLAG_HAS_RANDOM_COLOR,
        COLOR_RANDOM,
        0x3C,
        0x3C,
        0x3C,
    ),
    mode_row(
        "Marquee",
        widen(MODE_MARQUEE),
        FLAG_HAS_PER_LED_COLOR | FLAG_HAS_RANDOM_COLOR,
        COLOR_RANDOM,
        0x3C,
        0x3C,
        0x3C,
    ),
    mode_row(
        "Raindrop",
        widen(MODE_RAINDROP),
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR | FLAG_HAS_RANDOM_COLOR,
        COLOR_RANDOM,
        SPEED_MIN,
        SPEED_DEFAULT,
        SPEED_MAX,
    ),
    mode_row(
        "Aurora",
        widen(MODE_AURORA),
        FLAG_HAS_RANDOM_COLOR,
        COLOR_RANDOM,
        0x3C,
        0x3C,
        0x3C,
    ),
    mode_row(
        "Neon",
        widen(MODE_NEON),
        FLAG_HAS_RANDOM_COLOR,
        COLOR_RANDOM,
        0x3C,
        0x3C,
        0x3C,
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

/// Eight manufacturer bytes match `MICSYS_D`.
#[must_use]
pub fn manufacturer_matches(bytes: &[u8]) -> bool {
    bytes.len() >= MANUFACTURER.len() && bytes[..MANUFACTURER.len()] == MANUFACTURER
}

/// Slot bitmask. An index of 8 or more does not stick in the `unsigned char` mask.
#[must_use]
pub fn slots_mask(slots: &[(u8, &[u8])]) -> u8 {
    let mut mask = 0u8;
    for (index, bytes) in slots {
        if manufacturer_matches(bytes) && *index < 8 {
            mask |= 1 << index;
        }
    }
    mask
}

/// Quick write then the manufacturer check. A negative quick result ignores the slots.
#[must_use]
pub fn detect(quick: i32, slots: &[(u8, &[u8])]) -> Option<u8> {
    if quick < 0 {
        return None;
    }
    let mask = slots_mask(slots);
    if mask == 0 { None } else { Some(mask) }
}

/// LEDs: five for every set bit in the low eight bits.
#[must_use]
pub fn led_count(slots: u8) -> u32 {
    let mut count = 0;
    let mut index = 0;
    while index < 8 {
        if slots & (1 << index) != 0 {
            count += 5;
        }
        index += 1;
    }
    count
}

/// Slots: only the low four bits are counted.
#[must_use]
pub fn slot_count(slots: u8) -> u32 {
    let mut count = 0;
    let mut index = 0;
    while index < 4 {
        if slots & (1 << index) != 0 {
            count += 1;
        }
        index += 1;
    }
    count
}

/// LED label. The number is 1-based.
#[must_use]
pub fn led_name(index: usize) -> String {
    format!("Patriot Viper RGB LED {}", index + 1)
}

/// CLI mode name.
#[must_use]
pub fn mode_from_name(name: &str) -> Option<&'static ModeSpec> {
    MODES
        .iter()
        .find(|mode| mode.name.eq_ignore_ascii_case(name))
}

/// Step table. An unknown mode, including wire Direct, reads as zeros.
#[must_use]
pub const fn mode_table(mode: u8) -> ModeTable {
    match mode {
        MODE_DARK | MODE_RAINDROP => ModeTable {
            steps: -1,
            sub_steps: -1,
            speed: -1,
        },
        MODE_BREATHING => ModeTable {
            steps: 4,
            sub_steps: 1,
            speed: 0x06,
        },
        MODE_VIPER => ModeTable {
            steps: 4,
            sub_steps: 6,
            speed: 0x3C,
        },
        MODE_HEARTBEAT => ModeTable {
            steps: 6,
            sub_steps: 59,
            speed: 0x3C,
        },
        MODE_MARQUEE => ModeTable {
            steps: 3,
            sub_steps: 30,
            speed: 0x3C,
        },
        MODE_AURORA => ModeTable {
            steps: 4,
            sub_steps: 0,
            speed: 0x3C,
        },
        MODE_NEON => ModeTable {
            steps: 0,
            sub_steps: 5,
            speed: 0x3C,
        },
        _ => ModeTable {
            steps: 0,
            sub_steps: 0,
            speed: 0,
        },
    }
}

/// One native register call: `(reg, val0)` then `(val2, val1)`.
#[must_use]
pub const fn register_write(register: u8, val0: u8, val1: u8, val2: u8) -> [ByteWrite; 2] {
    [
        ByteWrite {
            register,
            value: val0,
        },
        ByteWrite {
            register: val2,
            value: val1,
        },
    ]
}

/// Color call order is red, blue, green, so the second write's register is green.
#[must_use]
pub const fn color_write(register: u8, color: Rgb8) -> [ByteWrite; 2] {
    register_write(register, color.r, color.b, color.g)
}

/// `SetDirect`.
#[must_use]
pub fn set_direct() -> ModePlan {
    let mut writes = Vec::new();
    writes.extend(preamble());
    writes.extend(register_write(REG_MODE, MODE_DIRECT, 0x00, 0x00));
    ModePlan {
        writes,
        keepalive: None,
        direct: true,
        speed: 0,
    }
}

/// `SetMode`. Random color mode writes the dark reset first.
///
/// Modes whose step count is not `-1` do not write the mode in this call.
/// Native would start the keepalive thread. The returned state is that thread's start.
#[must_use]
pub fn set_mode(mode: u8, requested_speed: u8, color_mode: u32) -> ModePlan {
    let table = mode_table(mode);
    let speed = if table.speed == -1 {
        requested_speed
    } else {
        u8::try_from(table.speed).unwrap_or(0)
    };
    let mut writes = Vec::new();
    if color_mode == COLOR_RANDOM {
        writes.extend(random_reset());
    }
    if table.steps == -1 {
        writes.extend(mode_commit(mode, speed));
        ModePlan {
            writes,
            keepalive: None,
            direct: false,
            speed,
        }
    } else {
        ModePlan {
            writes,
            keepalive: Some(Keepalive {
                step: 0,
                sub_step: 0,
                mode,
                speed,
            }),
            direct: false,
            speed,
        }
    }
}

/// UI mode change, including the first keepalive step when native would start the thread.
#[must_use]
pub fn mode_command(spec: &ModeSpec, requested_speed: u8) -> (Vec<ByteWrite>, Option<u32>) {
    if spec.value == UI_DIRECT {
        return (set_direct().writes, None);
    }
    let mode = u8::try_from(spec.value).unwrap_or(0);
    let plan = set_mode(mode, requested_speed, spec.color_mode);
    let mut writes = plan.writes;
    let delay = plan.keepalive.map(|state| {
        let (step_writes, wait, _next) = keepalive_step(&state);
        writes.extend(step_writes);
        wait
    });
    (writes, delay)
}

/// Direct LED update. It writes effect-color registers and does not apply.
///
/// # Errors
/// Fewer than five colors is rejected before any write is built.
pub fn direct_colors(colors: &[Rgb8]) -> Result<Vec<ByteWrite>, PrepareError> {
    led_colors(REG_EFFECT_COLOR, colors)
}

/// Effect LED update. Every LED repeats the start, static, and mode sequence.
///
/// # Errors
/// Fewer than five colors is rejected before any write is built.
pub fn effect_colors(mode: u8, speed: u8, colors: &[Rgb8]) -> Result<Vec<ByteWrite>, PrepareError> {
    if colors.len() < LED_COUNT {
        return Err(PrepareError::ColorCount);
    }
    let mut writes = Vec::new();
    for (led, color) in colors.iter().take(LED_COUNT).enumerate() {
        writes.extend(effect_preamble());
        writes.extend(color_write(
            REG_EFFECT_COLOR.wrapping_add(u8::try_from(led).unwrap_or(0)),
            *color,
        ));
        writes.extend(mode_tail(mode, speed));
    }
    Ok(writes)
}

/// Slot color overload. The slot argument is ignored. The register is a direct color.
///
/// # Errors
/// LED 5 or above is rejected.
pub fn direct_slot_color(led: usize, color: Rgb8) -> Result<Vec<ByteWrite>, PrepareError> {
    let led = led_index(led)?;
    let mut writes = Vec::new();
    writes.extend(preamble());
    writes.extend(color_write(REG_DIRECT_COLOR.wrapping_add(led), color));
    writes.extend(register_write(REG_APPLY, 0x01, 0x00, 0x00));
    Ok(writes)
}

/// One keepalive iteration and the delay native would wait afterward.
#[must_use]
pub fn keepalive_step(state: &Keepalive) -> (Vec<ByteWrite>, u32, Keepalive) {
    let table = mode_table(state.mode);
    let mut writes = Vec::new();
    if state.sub_step == 0 {
        writes.extend(register_write(
            REG_MODE,
            state.mode,
            low_i32(state.step),
            state.speed,
        ));
        writes.extend(register_write(
            REG_MODE,
            0xAA,
            0x00,
            low_i32(state.sub_step),
        ));
    } else {
        writes.extend(register_write(
            REG_MODE,
            0xAA,
            0x00,
            low_i32(state.sub_step),
        ));
    }
    let loop_end = state.sub_step == table.sub_steps;
    let mut next = *state;
    if loop_end {
        next.sub_step = 0;
        next.step = if state.step == table.steps {
            0
        } else {
            state.step + 1
        };
    } else {
        next.sub_step += 1;
    }
    let delay = get_delay(state.mode, state.sub_step, loop_end);
    (writes, delay, next)
}

/// Native `GetDelay`. The step argument is unused.
#[must_use]
pub const fn get_delay(mode: u8, sub_step: i32, loop_end: bool) -> u32 {
    if loop_end {
        if mode == MODE_VIPER {
            7000
        } else if mode == MODE_BREATHING {
            3000
        } else if mode == MODE_NEON {
            600
        } else if mode == MODE_AURORA {
            300
        } else {
            0
        }
    } else if sub_step == 0 {
        if mode == MODE_VIPER || mode == MODE_BREATHING {
            3000
        } else {
            0
        }
    } else if sub_step == 4 && mode == MODE_VIPER {
        1000
    } else if sub_step == 5 && mode == MODE_VIPER {
        590
    } else if mode == MODE_NEON {
        600
    } else if mode == MODE_HEARTBEAT {
        100
    } else if mode == MODE_MARQUEE {
        300
    } else {
        0
    }
}

/// Apply every byte. A failed write does not stop the rest.
pub fn apply_writes<B: ViperBus>(bus: &mut B, address: u8, writes: &[ByteWrite]) -> usize {
    let mut attempts = 0;
    for write in writes {
        let _ = bus.write_byte_data(address, write.register, write.value);
        attempts += 1;
    }
    attempts
}

fn led_colors(base: u8, colors: &[Rgb8]) -> Result<Vec<ByteWrite>, PrepareError> {
    if colors.len() < LED_COUNT {
        return Err(PrepareError::ColorCount);
    }
    let mut writes = Vec::new();
    for (led, color) in colors.iter().take(LED_COUNT).enumerate() {
        writes.extend(color_write(
            base.wrapping_add(u8::try_from(led).unwrap_or(0)),
            *color,
        ));
    }
    Ok(writes)
}

fn led_index(led: usize) -> Result<u8, PrepareError> {
    u8::try_from(led)
        .ok()
        .filter(|led| *led < 5)
        .ok_or(PrepareError::Led)
}

fn preamble() -> [ByteWrite; 4] {
    let mut writes = [ByteWrite {
        register: 0,
        value: 0,
    }; 4];
    let start = register_write(REG_START, 0xFF, 0xFF, 0xFF);
    let static_mode = register_write(REG_STATIC, 0x04, 0x00, 0x00);
    writes[0] = start[0];
    writes[1] = start[1];
    writes[2] = static_mode[0];
    writes[3] = static_mode[1];
    writes
}

fn effect_preamble() -> [ByteWrite; 4] {
    preamble()
}

fn mode_tail(mode: u8, speed: u8) -> [ByteWrite; 6] {
    let mut writes = [ByteWrite {
        register: 0,
        value: 0,
    }; 6];
    let first = register_write(REG_MODE, mode, 0x00, speed);
    let second = register_write(REG_MODE, 0xAA, 0x00, 0x00);
    let third = register_write(REG_MODE, 0xFA, 0x00, 0x00);
    writes[0] = first[0];
    writes[1] = first[1];
    writes[2] = second[0];
    writes[3] = second[1];
    writes[4] = third[0];
    writes[5] = third[1];
    writes
}

fn mode_commit(mode: u8, speed: u8) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    writes.extend(preamble());
    writes.extend(mode_tail(mode, speed));
    writes
}

fn random_reset() -> Vec<ByteWrite> {
    mode_commit(MODE_DARK, 0x00)
}

fn low_i32(value: i32) -> u8 {
    u32::try_from(value).unwrap_or(0).to_le_bytes()[0]
}

#[cfg(test)]
mod tests {
    use super::{
        ADDRESS, ByteWrite, COLOR_RANDOM, DESCRIPTION, DRAM_SMBUS, FLAG_HAS_RANDOM_COLOR,
        Keepalive, LED_COUNT, MANUFACTURER, MODE_AURORA, MODE_BREATHING, MODE_DIRECT,
        MODE_HEARTBEAT, MODE_NEON, MODE_VIPER, NAME, REG_EFFECT_COLOR, SMBUS_WRITE, SPEED_DEFAULT,
        VENDOR, ZONE_NAME, apply_writes, color_write, detect, direct_colors, direct_slot_color,
        dram_smbus, effect_colors, get_delay, keepalive_step, led_count, led_name,
        manufacturer_matches, mode_command, mode_from_name, mode_table, register_write, set_direct,
        set_mode, slot_count, spd_index,
    };

    use openrustygb_domain::Rgb8;

    fn color(red: u8, green: u8, blue: u8) -> Rgb8 {
        Rgb8::new(red, green, blue)
    }

    fn at(write: ByteWrite, register: u8, value: u8) {
        assert_eq!((write.register, write.value), (register, value));
    }

    #[test]
    fn dram_slots_and_direct_colors_use_effect_registers() {
        assert!(!dram_smbus(0, 0x790B));
        assert!(!dram_smbus(0xFFFF, 0xFFFF));
        assert!(dram_smbus(0x8086, 0x7F23));
        assert_eq!(DRAM_SMBUS.len(), 12);
        assert_eq!(spd_index(0x50), Some(0));
        assert_eq!(spd_index(0x57), Some(7));
        assert_eq!(spd_index(0x58), None);
        assert!(manufacturer_matches(&MANUFACTURER));
        assert!(!manufacturer_matches(b"MICSYS_C"));
        let matched = MANUFACTURER;
        assert_eq!(detect(-1, &[(0, &matched)]), None);
        assert_eq!(detect(0, &[(2, &matched), (0, b"xxxxxxxx")]), Some(0x04));
        assert_eq!(
            detect(1, &[(0, &matched), (4, &matched), (8, &matched)]),
            Some(0x11)
        );
        assert_eq!(led_count(0x11), 10);
        assert_eq!(slot_count(0x11), 1);
        assert_eq!(slot_count(0x10), 0);
        assert_eq!(led_count(0x10), 5);
        assert_eq!(led_name(0), "Patriot Viper RGB LED 1");
        assert_eq!(led_name(4), "Patriot Viper RGB LED 5");
        assert_eq!(NAME, "Patriot Viper RGB");
        assert_eq!(VENDOR, "Patriot");
        assert_eq!(DESCRIPTION, "Patriot Viper Device");
        assert_eq!(ZONE_NAME, NAME);
        assert_eq!(LED_COUNT, 5);

        let hue = color(0x11, 0x22, 0x33);
        assert_eq!(
            color_write(REG_EFFECT_COLOR, hue),
            [
                ByteWrite {
                    register: 0x3B,
                    value: 0x11
                },
                ByteWrite {
                    register: 0x22,
                    value: 0x33
                }
            ]
        );
        let colors = [
            hue,
            color(1, 0, 0),
            color(0, 1, 0),
            color(0, 0, 1),
            color(2, 2, 2),
            color(9, 9, 9),
        ];
        let direct = direct_colors(&colors).unwrap();
        assert_eq!(direct.len(), 10);
        at(direct[0], 0x3B, 0x11);
        at(direct[1], 0x22, 0x33);
        at(direct[8], 0x3F, 0x02);
        assert!(
            direct
                .iter()
                .all(|write| write.register != 0x35 && write.register != 0x30)
        );
        assert_eq!(
            direct_colors(&colors[..4]),
            Err(super::PrepareError::ColorCount)
        );
        let slotted = direct_slot_color(2, hue).unwrap();
        at(slotted[0], 0xFF, 0xFF);
        at(slotted[2], 0x01, 0x04);
        at(slotted[4], 0x32, 0x11);
        at(slotted[5], 0x22, 0x33);
        at(slotted[6], 0x35, 0x01);
        assert_eq!(direct_slot_color(5, hue), Err(super::PrepareError::Led));
    }

    #[test]
    fn modes_override_speed_and_keepalive_does_not_wait() {
        let dark = mode_from_name("dark").unwrap();
        let (dark_writes, dark_delay) = mode_command(dark, 0x64);
        assert!(dark_delay.is_none());
        assert_eq!(dark_writes.len(), 10);
        at(dark_writes[4], 0x03, 0x00);
        at(dark_writes[5], 0x64, 0x00);

        let breathing = mode_from_name("breathing").unwrap();
        assert_eq!(
            breathing.flags & FLAG_HAS_RANDOM_COLOR,
            FLAG_HAS_RANDOM_COLOR
        );
        let (breathing_writes, breathing_delay) = mode_command(breathing, 0xFF);
        assert_eq!(breathing_delay, Some(3000));
        at(breathing_writes[4], 0x03, 0x00);
        at(breathing_writes[5], 0x00, 0x00);
        at(breathing_writes[10], 0x03, MODE_BREATHING);
        at(breathing_writes[11], 0x06, 0x00);
        at(breathing_writes[12], 0x03, 0xAA);
        assert_ne!(breathing_writes[11].register, 0xFF);

        let rain = mode_command(mode_from_name("raindrop").unwrap(), SPEED_DEFAULT);
        at(rain.0[rain.0.len() - 6], 0x03, 0x05);
        at(rain.0[rain.0.len() - 5], SPEED_DEFAULT, 0x00);
        assert!(rain.1.is_none());

        let plan = set_mode(MODE_DIRECT, 0x22, COLOR_RANDOM);
        assert_eq!(plan.speed, 0);
        assert!(plan.keepalive.is_some());
        assert_eq!(mode_table(MODE_DIRECT).steps, 0);
        let direct = set_direct();
        assert!(direct.direct);
        assert!(direct.keepalive.is_none());
        at(direct.writes[4], 0x03, MODE_DIRECT);
        at(direct.writes[5], 0x00, 0x00);

        let state = Keepalive {
            step: 0,
            sub_step: 0,
            mode: MODE_BREATHING,
            speed: 0x06,
        };
        let (first, delay, next) = keepalive_step(&state);
        assert_eq!(delay, 3000);
        assert_eq!(next.sub_step, 1);
        assert_eq!(first.len(), 4);
        let (second, second_delay, after) = keepalive_step(&next);
        assert_eq!(second_delay, 3000);
        assert_eq!(second.len(), 2);
        at(second[1], 0x01, 0x00);
        assert_eq!(after.step, 1);
        assert_eq!(after.sub_step, 0);
        assert_eq!(get_delay(MODE_VIPER, 4, false), 1000);
        assert_eq!(get_delay(MODE_VIPER, 5, false), 590);
        assert_eq!(get_delay(MODE_VIPER, 6, true), 7000);
        assert_eq!(get_delay(MODE_HEARTBEAT, 59, true), 0);
        assert_eq!(get_delay(MODE_AURORA, 0, true), 300);
        assert_eq!(get_delay(MODE_NEON, 1, false), 600);

        let effect = effect_colors(MODE_BREATHING, 0x06, &[color(0x10, 0x20, 0x30); 5]).unwrap();
        assert_eq!(effect.len(), 60);
        at(effect[0], 0xFF, 0xFF);
        at(effect[4], 0x3B, 0x10);
        at(effect[5], 0x20, 0x30);
        at(effect[6], 0x03, MODE_BREATHING);
        at(effect[7], 0x06, 0x00);
    }

    #[derive(Default)]
    struct Bus {
        fail: bool,
        writes: Vec<(u8, u8)>,
    }

    impl super::ViperBus for Bus {
        type Error = &'static str;

        fn write_quick(&mut self, address: u8, value: u8) -> i32 {
            assert_eq!((address, value), (ADDRESS, SMBUS_WRITE));
            0
        }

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

    #[test]
    fn failed_register_write_still_sends_both_bytes() {
        let packet = register_write(0x03, 0x01, 0x00, 0x06);
        let mut bus = Bus {
            fail: true,
            ..Bus::default()
        };
        assert_eq!(apply_writes(&mut bus, ADDRESS, &packet), 2);
        assert_eq!(bus.writes, vec![(0x03, 0x01), (0x06, 0x00)]);
    }
}
