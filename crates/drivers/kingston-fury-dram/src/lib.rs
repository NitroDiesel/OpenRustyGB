//! Kingston Fury DDR4 and DDR5 `DRAM` (native `KingstonFuryDRAMController`).
//!
//! Five `REGISTER_I2C_DRAM_DETECTOR` rows. The signature is the high byte of
//! word reads at registers 1 through 4, spelling `FURY`, then a model byte.
//! `FURY_SYNC` is not defined in the pinned tree, so Countdown is not
//! registered and every stick index is written as 0. This crate does not
//! sleep and does not open a bus.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt::Write as _;

use openrustygb_domain::Rgb8;

/// Vendor string.
pub const VENDOR: &str = "Kingston";
/// Device description.
pub const DESCRIPTION: &str = "Kingston Fury Beast/Renegade DDR4/5 DRAM Device";
/// DDR4 detector name.
pub const DDR4_NAME: &str = "Kingston Fury DDR4 DRAM";
/// DDR5 detector name.
pub const DDR5_NAME: &str = "Kingston Fury DDR5 DRAM";
/// `DEVICE_TYPE_DRAM`.
pub const DEVICE_TYPE: i32 = 1;
/// `ZONE_TYPE_LINEAR`.
pub const ZONE_TYPE: u32 = 1;

/// DDR4 RGB base address. Slot index is added to it.
pub const BASE_DDR4: u8 = 0x58;
/// DDR5 RGB base address.
pub const BASE_DDR5: u8 = 0x60;
/// LEDs on one DDR4 module.
pub const LEDS_DDR4: u8 = 10;
/// LEDs on one DDR5 module, and on any base other than DDR4.
pub const LEDS_DDR5: u8 = 12;
/// Maximum colors accepted by `SetModeColors`.
pub const MAX_MODE_COLORS: usize = 10;

/// `JEDEC_KINGSTON`.
pub const JEDEC_KINGSTON: u16 = 0x0117;
/// `JEDEC_KINGSTON_2`.
pub const JEDEC_KINGSTON_2: u16 = 0x300F;
/// `JEDEC_KINGSTON_3`. DDR5 only.
pub const JEDEC_KINGSTON_3: u16 = 0x3011;
/// `SPD_DDR4_SDRAM`.
pub const SPD_DDR4: u8 = 12;
/// `SPD_DDR5_SDRAM`.
pub const SPD_DDR5: u8 = 18;

/// DDR4 registrations: two JEDEC ids, one DRAM type.
pub const DDR4_REGISTRATIONS: [(u16, u8); 2] =
    [(JEDEC_KINGSTON, SPD_DDR4), (JEDEC_KINGSTON_2, SPD_DDR4)];
/// DDR5 registrations: three JEDEC ids.
pub const DDR5_REGISTRATIONS: [(u16, u8); 3] = [
    (JEDEC_KINGSTON, SPD_DDR5),
    (JEDEC_KINGSTON_2, SPD_DDR5),
    (JEDEC_KINGSTON_3, SPD_DDR5),
];

/// Beast DDR5.
pub const MODEL_BEAST_DDR5: u8 = 0x10;
/// Renegade DDR5.
pub const MODEL_RENEGADE_DDR5: u8 = 0x11;
/// Beast RGB White DDR5.
pub const MODEL_BEAST_WHITE_DDR5: u8 = 0x12;
/// Beast 2 DDR5.
pub const MODEL_BEAST2_DDR5: u8 = 0x15;
/// Beast White DDR4.
pub const MODEL_BEAST_WHITE_DDR4: u8 = 0x21;
/// Beast DDR4.
pub const MODEL_BEAST_DDR4: u8 = 0x23;

/// Apply and transaction register.
pub const REG_APPLY: u8 = 0x08;
/// Mode register. The written value is the low byte of the UI mode.
pub const REG_MODE: u8 = 0x09;
/// Stick index. Without `FURY_SYNC` this is always 0.
pub const REG_INDEX: u8 = 0x0B;
/// Direction.
pub const REG_DIRECTION: u8 = 0x0C;
/// Delay.
pub const REG_DELAY: u8 = 0x0D;
/// Speed.
pub const REG_SPEED: u8 = 0x0E;
/// Dynamic hold high byte.
pub const REG_DYNAMIC_HOLD_A: u8 = 0x12;
/// Dynamic hold low flag.
pub const REG_DYNAMIC_HOLD_B: u8 = 0x13;
/// Dynamic fade high byte.
pub const REG_DYNAMIC_FADE_A: u8 = 0x14;
/// Dynamic fade low flag.
pub const REG_DYNAMIC_FADE_B: u8 = 0x15;
/// Breath fade from minimum to middle.
pub const REG_BREATH_MIN_TO_MID: u8 = 0x16;
/// Breath fade from middle to maximum.
pub const REG_BREATH_MID_TO_MAX: u8 = 0x17;
/// Breath fade from maximum to middle.
pub const REG_BREATH_MAX_TO_MID: u8 = 0x18;
/// Breath fade from middle to minimum.
pub const REG_BREATH_MID_TO_MIN: u8 = 0x19;
/// Breath hold at minimum brightness.
pub const REG_BREATH_MIN_HOLD: u8 = 0x1A;
/// Breath maximum brightness.
pub const REG_BREATH_MAX_BRIGHTNESS: u8 = 0x1B;
/// Breath middle brightness.
pub const REG_BREATH_MID_BRIGHTNESS: u8 = 0x1C;
/// Breath minimum brightness. Kingston's software uses 1. This tree writes 0.
pub const REG_BREATH_MIN_BRIGHTNESS: u8 = 0x1D;
/// Overall brightness.
pub const REG_BRIGHTNESS: u8 = 0x20;
/// Background red.
pub const REG_BG_RED: u8 = 0x23;
/// Background green.
pub const REG_BG_GREEN: u8 = 0x24;
/// Background blue.
pub const REG_BG_BLUE: u8 = 0x25;
/// Effect length.
pub const REG_LENGTH: u8 = 0x26;
/// Slot count seen by hardware effects. Values above 4 are written as 4.
pub const REG_NUM_SLOTS: u8 = 0x27;
/// Mode color count.
pub const REG_NUM_COLORS: u8 = 0x30;
/// First mode-color red register.
pub const REG_MODE_RED: u8 = 0x31;
/// First mode-color green register.
pub const REG_MODE_GREEN: u8 = 0x32;
/// First mode-color blue register.
pub const REG_MODE_BLUE: u8 = 0x33;
/// First direct red register.
pub const REG_LED_RED: u8 = 0x50;
/// First direct green register.
pub const REG_LED_GREEN: u8 = 0x51;
/// First direct blue register.
pub const REG_LED_BLUE: u8 = 0x52;
/// Model word register.
pub const REG_MODEL: u8 = 0x06;

/// Begin transaction.
pub const BEGIN_TRANSFER: u8 = 0x53;
/// End transaction.
pub const END_TRANSFER: u8 = 0x44;

/// Bottom to top.
pub const DIR_BOTTOM_TO_TOP: u8 = 0x01;
/// Top to bottom.
pub const DIR_TOP_TO_BOTTOM: u8 = 0x02;
/// Per-stick directions used by Slither and Teleport.
pub const ALT_DIRECTIONS: [u8; 8] = [0x01, 0x02, 0x01, 0x02, 0x01, 0x02, 0x01, 0x02];

/// Static.
pub const MODE_STATIC: u16 = 0x00;
/// Rainbow. The wire byte is `0x01`.
pub const MODE_RAINBOW: u16 = 0x001;
/// Spectrum. The wire byte is also `0x01`.
pub const MODE_SPECTRUM: u16 = 0x101;
/// Rhythm.
pub const MODE_RHYTHM: u16 = 0x02;
/// Breath, mode-specific colors.
pub const MODE_BREATH: u16 = 0x03;
/// Dynamic.
pub const MODE_DYNAMIC: u16 = 0x04;
/// Slide. The wire byte is `0x05`.
pub const MODE_SLIDE: u16 = 0x005;
/// Slither. The wire byte is `0x05`.
pub const MODE_SLITHER: u16 = 0x105;
/// Teleport. The wire byte is `0x05`.
pub const MODE_TELEPORT: u16 = 0x205;
/// Wind. The wire byte is `0x05`.
pub const MODE_WIND: u16 = 0x305;
/// Comet. The wire byte is `0x06`.
pub const MODE_COMET: u16 = 0x006;
/// Rain. The wire byte is `0x06`.
pub const MODE_RAIN: u16 = 0x106;
/// Firework. The wire byte is `0x06`.
pub const MODE_FIREWORK: u16 = 0x206;
/// Voltage.
pub const MODE_VOLTAGE: u16 = 0x07;
/// Countdown. The switch handles it, but `FURY_SYNC` does not register it.
pub const MODE_COUNTDOWN: u16 = 0x08;
/// Flame.
pub const MODE_FLAME: u16 = 0x09;
/// Twilight.
pub const MODE_TWILIGHT: u16 = 0x0A;
/// Fury.
pub const MODE_FURY: u16 = 0x0B;
/// Direct.
pub const MODE_DIRECT: u16 = 0x10;
/// Prism.
pub const MODE_PRISM: u16 = 0x11;
/// Breath when the color mode is not mode-specific.
pub const MODE_BREATH_DIRECT: u16 = 0x13;

/// Pause after a transaction step. This crate does not wait.
pub const GAP_MS: u64 = 10;
/// `SMBus` attempts before a byte transfer is given up.
pub const TRANSFER_TRIES: u8 = 5;
/// Signature word retries.
pub const SIGNATURE_TRIES: u8 = 3;
/// Whole-signature retries after an I/O error.
pub const DETECT_TRIES: u8 = 3;

/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;
/// `MODE_COLORS_MODE_SPECIFIC`.
pub const COLOR_SPECIFIC: u32 = 2;

/// `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `MODE_FLAG_HAS_DIRECTION_UD`.
pub const FLAG_DIRECTION_UD: u32 = 1 << 2;
/// `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_BRIGHTNESS: u32 = 1 << 4;
/// `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_SPECIFIC: u32 = 1 << 6;

/// `MODE_DIRECTION_UP`.
pub const DIRECTION_UP: u32 = 2;
/// `MODE_DIRECTION_DOWN`.
pub const DIRECTION_DOWN: u32 = 3;

/// Default brightness.
pub const BRIGHTNESS_DEFAULT: u8 = 80;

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

/// Rain speed offsets, repeating every four sticks.
pub const RAIN_OFFSETS: [u8; 4] = [11, 0, 15, 9];
/// Firework speed offsets.
pub const FIREWORK_OFFSETS: [u8; 4] = [15, 0, 19, 4];

/// One UI mode. Speed is not clamped. Several minimums are above the maximum.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// CLI token.
    pub token: &'static str,
    /// UI name.
    pub name: &'static str,
    /// Full mode value. The wire byte is its low 8 bits, except Breath.
    pub value: u16,
    /// Mode flags. None of them include automatic save.
    pub flags: u32,
    /// Default color mode.
    pub color_mode: u32,
    /// Speed minimum.
    pub speed_min: u16,
    /// Speed default.
    pub speed: u16,
    /// Speed maximum.
    pub speed_max: u16,
    /// Brightness minimum.
    pub brightness_min: u8,
    /// Brightness default.
    pub brightness: u8,
    /// Brightness maximum.
    pub brightness_max: u8,
    /// Minimum mode colors.
    pub colors_min: u8,
    /// Maximum mode colors.
    pub colors_max: u8,
    /// Default `OpenRGB` direction. Unset modes stay at left, which is 0.
    pub direction: u32,
}

const FLAG_COLOR_SPEED: u32 = FLAG_SPECIFIC | FLAG_SPEED | FLAG_BRIGHTNESS;
const FLAG_COLOR_SPEED_UD: u32 = FLAG_COLOR_SPEED | FLAG_DIRECTION_UD;

/// Registered modes. Countdown is absent because `FURY_SYNC` is not defined.
pub const MODE_TABLE: [ModeSpec; 18] = [
    ModeSpec {
        token: "direct",
        name: "Direct",
        value: MODE_DIRECT,
        flags: FLAG_PER_LED | FLAG_BRIGHTNESS,
        color_mode: COLOR_PER_LED,
        speed_min: 0,
        speed: 0,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 0,
        colors_max: 0,
        direction: 0,
    },
    ModeSpec {
        token: "static",
        name: "Static",
        value: MODE_STATIC,
        flags: FLAG_SPECIFIC | FLAG_BRIGHTNESS,
        color_mode: COLOR_SPECIFIC,
        speed_min: 0,
        speed: 0,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 1,
        colors_max: 1,
        direction: 0,
    },
    ModeSpec {
        token: "rainbow",
        name: "Rainbow",
        value: MODE_RAINBOW,
        flags: FLAG_SPEED | FLAG_BRIGHTNESS | FLAG_DIRECTION_UD,
        color_mode: COLOR_NONE,
        speed_min: 60,
        speed: 25,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 0,
        colors_max: 0,
        direction: DIRECTION_UP,
    },
    ModeSpec {
        token: "spectrum",
        name: "Spectrum",
        value: MODE_SPECTRUM,
        flags: FLAG_SPEED | FLAG_BRIGHTNESS | FLAG_DIRECTION_UD,
        color_mode: COLOR_NONE,
        speed_min: 60,
        speed: 25,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 0,
        colors_max: 0,
        direction: DIRECTION_UP,
    },
    ModeSpec {
        token: "rhythm",
        name: "Rhythm",
        value: MODE_RHYTHM,
        flags: FLAG_COLOR_SPEED,
        color_mode: COLOR_SPECIFIC,
        speed_min: 10,
        speed: 0,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 2,
        colors_max: 11,
        direction: 0,
    },
    ModeSpec {
        token: "breath",
        name: "Breath",
        value: MODE_BREATH,
        flags: FLAG_SPECIFIC | FLAG_PER_LED | FLAG_SPEED | FLAG_BRIGHTNESS,
        color_mode: COLOR_SPECIFIC,
        speed_min: 10,
        speed: 5,
        speed_max: 1,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 1,
        colors_max: 10,
        direction: 0,
    },
    ModeSpec {
        token: "dynamic",
        name: "Dynamic",
        value: MODE_DYNAMIC,
        flags: FLAG_COLOR_SPEED,
        color_mode: COLOR_SPECIFIC,
        speed_min: 1000,
        speed: 300,
        speed_max: 100,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 1,
        colors_max: 10,
        direction: 0,
    },
    ModeSpec {
        token: "slide",
        name: "Slide",
        value: MODE_SLIDE,
        flags: FLAG_COLOR_SPEED_UD,
        color_mode: COLOR_SPECIFIC,
        speed_min: 255,
        speed: 8,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 2,
        colors_max: 11,
        direction: DIRECTION_UP,
    },
    ModeSpec {
        token: "slither",
        name: "Slither",
        value: MODE_SLITHER,
        flags: FLAG_COLOR_SPEED,
        color_mode: COLOR_SPECIFIC,
        speed_min: 255,
        speed: 40,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 2,
        colors_max: 11,
        direction: 0,
    },
    ModeSpec {
        token: "teleport",
        name: "Teleport",
        value: MODE_TELEPORT,
        flags: FLAG_COLOR_SPEED,
        color_mode: COLOR_SPECIFIC,
        speed_min: 255,
        speed: 8,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 2,
        colors_max: 11,
        direction: 0,
    },
    ModeSpec {
        token: "wind",
        name: "Wind",
        value: MODE_WIND,
        flags: FLAG_COLOR_SPEED_UD,
        color_mode: COLOR_SPECIFIC,
        speed_min: 255,
        speed: 8,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 2,
        colors_max: 11,
        direction: DIRECTION_UP,
    },
    ModeSpec {
        token: "comet",
        name: "Comet",
        value: MODE_COMET,
        flags: FLAG_COLOR_SPEED_UD,
        color_mode: COLOR_SPECIFIC,
        speed_min: 255,
        speed: 25,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 1,
        colors_max: 10,
        direction: DIRECTION_UP,
    },
    ModeSpec {
        token: "rain",
        name: "Rain",
        value: MODE_RAIN,
        flags: FLAG_COLOR_SPEED_UD,
        color_mode: COLOR_SPECIFIC,
        speed_min: 28,
        speed: 25,
        speed_max: 8,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 1,
        colors_max: 10,
        direction: DIRECTION_DOWN,
    },
    ModeSpec {
        token: "firework",
        name: "Firework",
        value: MODE_FIREWORK,
        flags: FLAG_COLOR_SPEED_UD,
        color_mode: COLOR_SPECIFIC,
        speed_min: 83,
        speed: 33,
        speed_max: 33,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 1,
        colors_max: 10,
        direction: DIRECTION_UP,
    },
    ModeSpec {
        token: "flame",
        name: "Flame",
        value: MODE_FLAME,
        flags: FLAG_SPEED | FLAG_BRIGHTNESS | FLAG_DIRECTION_UD,
        color_mode: COLOR_NONE,
        speed_min: 64,
        speed: 64,
        speed_max: 40,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 0,
        colors_max: 0,
        direction: DIRECTION_UP,
    },
    ModeSpec {
        token: "twilight",
        name: "Twilight",
        value: MODE_TWILIGHT,
        flags: FLAG_SPEED | FLAG_BRIGHTNESS,
        color_mode: COLOR_NONE,
        speed_min: 255,
        speed: 64,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 0,
        colors_max: 0,
        direction: 0,
    },
    ModeSpec {
        token: "fury",
        name: "Fury",
        value: MODE_FURY,
        flags: FLAG_COLOR_SPEED_UD,
        color_mode: COLOR_SPECIFIC,
        speed_min: 255,
        speed: 76,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 2,
        colors_max: 11,
        direction: DIRECTION_UP,
    },
    ModeSpec {
        token: "prism",
        name: "Prism",
        value: MODE_PRISM,
        flags: FLAG_SPEED | FLAG_BRIGHTNESS,
        color_mode: COLOR_NONE,
        speed_min: 60,
        speed: 40,
        speed_max: 0,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: 100,
        colors_min: 0,
        colors_max: 0,
        direction: 0,
    },
];

/// One recorded bus operation or pause. A delay is data. This crate does not wait.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BusOp {
    /// `i2c_smbus_write_byte_data`.
    WriteByte {
        /// `base + slot`.
        address: u8,
        /// Register.
        register: u8,
        /// Data byte.
        value: u8,
    },
    /// `i2c_smbus_read_word_data`. The value is the high byte.
    ReadWord {
        /// Address.
        address: u8,
        /// Register.
        register: u8,
    },
    /// Native pause, in milliseconds.
    Delay {
        /// Milliseconds the native code would wait.
        ms: u64,
    },
}

/// Direct channel write, red then blue then green.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LedChannel {
    /// Register.
    pub register: u8,
    /// One byte per stick, in slot order.
    pub values: Vec<u8>,
}

/// Stick group and its register cache.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Device {
    /// DDR4 `0x58` or DDR5 `0x60`. Any other base uses the DDR5 LED count.
    pub base: u8,
    /// SPD slot indexes.
    pub slots: Vec<u8>,
    /// Last value written or read, per stick.
    pub cache: Vec<BTreeMap<u8, u8>>,
}

/// Mode update. Colors are per-LED or mode-specific depending on `color_mode`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Update {
    /// Full UI mode value.
    pub mode_value: u16,
    /// Mode flags.
    pub flags: u32,
    /// `MODE_COLORS_*`.
    pub color_mode: u32,
    /// Speed. Not clamped.
    pub speed: u16,
    /// `OpenRGB` direction. Only up selects bottom-to-top.
    pub openrgb_direction: u32,
    /// Brightness. Not clamped.
    pub brightness: u8,
    /// Colors for the selected color mode.
    pub colors: Vec<Rgb8>,
}

/// Result of building an update.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Outcome {
    /// Register script, including recorded pauses.
    pub steps: Vec<BusOp>,
    /// Cache after the writes that succeeded.
    pub cache: Vec<BTreeMap<u8, u8>>,
    /// False when the result list ran out before the script finished.
    pub complete: bool,
}

/// Signature attempt result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignatureResult {
    /// Letters and model matched.
    Pass,
    /// A letter or model did not match. The end byte is still written.
    Fail,
    /// Begin failed, a letter read stayed negative, or the end write failed.
    Error,
    /// The result list ended before the attempt finished.
    Exhausted,
}

/// One signature attempt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SignatureOutcome {
    /// How the attempt ended.
    pub result: SignatureResult,
    /// Operations and pauses.
    pub steps: Vec<BusOp>,
}

/// Retries of a signature attempt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetryOutcome {
    /// Last finished result.
    pub result: SignatureResult,
    /// Combined script.
    pub steps: Vec<BusOp>,
    /// Attempts started.
    pub attempts: u8,
}

impl Device {
    /// Empty cache, one map per slot.
    #[must_use]
    pub fn new(base: u8, slots: Vec<u8>) -> Self {
        let count = slots.len();
        Self {
            base,
            slots,
            cache: vec![BTreeMap::new(); count],
        }
    }
}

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

/// LED count follows the base address. Only DDR4 base `0x58` has 10 LEDs.
#[must_use]
pub const fn leds_per_dimm(base: u8) -> u8 {
    if base == BASE_DDR4 {
        LEDS_DDR4
    } else {
        LEDS_DDR5
    }
}

/// Low byte of the mode value, or Breath Direct when the color mode is not specific.
#[must_use]
pub const fn wire_mode(value: u16, color_mode: u32) -> u8 {
    if value == MODE_BREATH {
        if color_mode == COLOR_SPECIFIC {
            0x03
        } else {
            0x13
        }
    } else {
        value.to_le_bytes()[0]
    }
}

/// Model byte is the low 8 bits of `word >> 8`.
#[must_use]
pub const fn model_accepted(ddr5: bool, word: i32) -> bool {
    let code = high_byte(word);
    if ddr5 {
        code == MODEL_BEAST_DDR5
            || code == MODEL_RENEGADE_DDR5
            || code == MODEL_BEAST_WHITE_DDR5
            || code == MODEL_BEAST2_DDR5
    } else {
        code == MODEL_BEAST_WHITE_DDR4 || code == MODEL_BEAST_DDR4
    }
}

/// CLI mode token. Countdown is not registered.
#[must_use]
pub fn mode_from_token(token: &str) -> Option<&'static ModeSpec> {
    MODE_TABLE.iter().find(|mode| mode.token == token)
}

/// Zone label. The number is 1-based.
#[must_use]
pub fn zone_name(slot_number: usize) -> String {
    format!("Fury Slot {slot_number}")
}

/// LED label. Both numbers are 1-based.
#[must_use]
pub fn led_name(slot_number: usize, led_number: usize) -> String {
    format!("Fury Slot {slot_number}, LED {led_number}")
}

/// Native location. An empty slot list leaves the bracket unclosed.
#[must_use]
pub fn location(bus_name: &str, base: u8, slots: &[u8]) -> String {
    if slots.is_empty() {
        return format!("I2C: {bus_name}, addresses [");
    }
    let mut body = String::from("[");
    for (index, slot) in slots.iter().enumerate() {
        if index > 0 {
            body.push(',');
        }
        let _ = write!(body, "0x{:02X}", base.wrapping_add(*slot));
    }
    body.push(']');
    format!("I2C: {bus_name}, addresses {body}")
}

/// Mode-color registers. Empty and more than 10 colors write nothing.
#[must_use]
pub fn mode_color_bytes(colors: &[Rgb8]) -> Option<Vec<(u8, u8)>> {
    if colors.is_empty() || colors.len() > MAX_MODE_COLORS {
        return None;
    }
    let mut bytes = vec![(REG_NUM_COLORS, low_u8(colors.len()))];
    for (index, color) in colors.iter().enumerate() {
        let step = low_u8(index).wrapping_mul(3);
        bytes.push((REG_MODE_RED.wrapping_add(step), color.r));
        bytes.push((REG_MODE_GREEN.wrapping_add(step), color.g));
        bytes.push((REG_MODE_BLUE.wrapping_add(step), color.b));
    }
    Some(bytes)
}

/// Direct colors. The channel order is red, blue, green. A wrong count writes nothing.
#[must_use]
pub fn led_channels(base: u8, slots: usize, colors: &[Rgb8]) -> Option<Vec<LedChannel>> {
    let per_dimm = usize::from(leds_per_dimm(base));
    if slots == 0 || colors.len() != per_dimm * slots {
        return None;
    }
    let mut channels = Vec::new();
    for led in 0..per_dimm {
        let mut reds = Vec::new();
        let mut greens = Vec::new();
        let mut blues = Vec::new();
        for slot in 0..slots {
            let color = colors[slot * per_dimm + led];
            reds.push(color.r);
            greens.push(color.g);
            blues.push(color.b);
        }
        let step = low_u8(led).wrapping_mul(3);
        channels.push(LedChannel {
            register: REG_LED_RED.wrapping_add(step),
            values: reds,
        });
        channels.push(LedChannel {
            register: REG_LED_BLUE.wrapping_add(step),
            values: blues,
        });
        channels.push(LedChannel {
            register: REG_LED_GREEN.wrapping_add(step),
            values: greens,
        });
    }
    Some(channels)
}

/// One signature test. `results` are the `SMBus` return codes in call order.
#[must_use]
pub fn test_signature(address: u8, ddr5: bool, results: &[i32]) -> SignatureOutcome {
    let mut cursor = Cursor {
        results: Some(results),
        index: 0,
        exhausted: false,
    };
    let mut steps = Vec::new();
    let Some(begin) = cursor.next() else {
        return SignatureOutcome {
            result: SignatureResult::Exhausted,
            steps,
        };
    };
    steps.push(BusOp::WriteByte {
        address,
        register: REG_APPLY,
        value: BEGIN_TRANSFER,
    });
    if begin < 0 {
        return SignatureOutcome {
            result: SignatureResult::Error,
            steps,
        };
    }
    steps.push(BusOp::Delay { ms: GAP_MS });

    let mut passed = true;
    let mut letter = 0_u8;
    while letter < 4 && passed {
        let mut last = 0_i32;
        let mut attempt = 0_u8;
        while attempt < SIGNATURE_TRIES {
            let Some(word) = cursor.next() else {
                return SignatureOutcome {
                    result: SignatureResult::Exhausted,
                    steps,
                };
            };
            steps.push(BusOp::ReadWord {
                address,
                register: letter + 1,
            });
            steps.push(BusOp::Delay { ms: GAP_MS });
            last = word;
            attempt += 1;
            if (0..0xFFFF).contains(&word) {
                break;
            }
        }
        if last < 0 {
            return SignatureOutcome {
                result: SignatureResult::Error,
                steps,
            };
        }
        if high_byte(last) != b"FURY"[usize::from(letter)] {
            passed = false;
        }
        letter += 1;
    }

    if passed {
        let Some(word) = cursor.next() else {
            return SignatureOutcome {
                result: SignatureResult::Exhausted,
                steps,
            };
        };
        steps.push(BusOp::ReadWord {
            address,
            register: REG_MODEL,
        });
        steps.push(BusOp::Delay { ms: GAP_MS });
        if !model_accepted(ddr5, word) {
            passed = false;
        }
    }

    let Some(end) = cursor.next() else {
        return SignatureOutcome {
            result: SignatureResult::Exhausted,
            steps,
        };
    };
    steps.push(BusOp::WriteByte {
        address,
        register: REG_APPLY,
        value: END_TRANSFER,
    });
    if end < 0 {
        return SignatureOutcome {
            result: SignatureResult::Error,
            steps,
        };
    }
    steps.push(BusOp::Delay { ms: GAP_MS });
    SignatureOutcome {
        result: if passed {
            SignatureResult::Pass
        } else {
            SignatureResult::Fail
        },
        steps,
    }
}

/// Up to three signature attempts. An I/O error waits 10 ms and retries. A mismatch does not.
#[must_use]
pub fn retry_signature(address: u8, ddr5: bool, traces: &[&[i32]]) -> RetryOutcome {
    let mut steps = Vec::new();
    let mut attempts = 0_u8;
    while attempts < DETECT_TRIES {
        let Some(trace) = traces.get(usize::from(attempts)) else {
            break;
        };
        attempts += 1;
        let outcome = test_signature(address, ddr5, trace);
        steps.extend(outcome.steps);
        match outcome.result {
            SignatureResult::Pass | SignatureResult::Fail => {
                return RetryOutcome {
                    result: outcome.result,
                    steps,
                    attempts,
                };
            }
            SignatureResult::Exhausted => {
                return RetryOutcome {
                    result: SignatureResult::Exhausted,
                    steps,
                    attempts,
                };
            }
            SignatureResult::Error => steps.push(BusOp::Delay { ms: GAP_MS }),
        }
    }
    RetryOutcome {
        result: SignatureResult::Error,
        steps,
        attempts,
    }
}

/// `DeviceUpdateMode` followed by `DeviceUpdateLEDs`.
///
/// `results` supplies `SMBus` return codes. `None` treats every transfer as
/// successful, which is the script a refused command builds.
#[must_use]
pub fn update_device(device: &Device, update: &Update, results: Option<&[i32]>) -> Outcome {
    let mut session = Session::new(device, results);
    if device.slots.is_empty() {
        return session.finish(false);
    }
    let wire = wire_mode(update.mode_value, update.color_mode);
    let Some(current) = session.read_mode() else {
        return session.finish(false);
    };
    if current != wire && !session.preamble() {
        return session.finish(false);
    }
    let complete = session.update_leds(update, wire);
    session.finish(complete)
}

enum WordRead {
    Value(u8),
    Failed,
}

struct Cursor<'a> {
    results: Option<&'a [i32]>,
    index: usize,
    exhausted: bool,
}

impl Cursor<'_> {
    fn next(&mut self) -> Option<i32> {
        let Some(results) = self.results else {
            return Some(0);
        };
        if self.index >= results.len() {
            self.exhausted = true;
            return None;
        }
        let value = results[self.index];
        self.index += 1;
        Some(value)
    }
}

struct Session<'a> {
    base: u8,
    slots: Vec<u8>,
    cache: Vec<BTreeMap<u8, u8>>,
    steps: Vec<BusOp>,
    cursor: Cursor<'a>,
}

impl<'a> Session<'a> {
    fn new(device: &Device, results: Option<&'a [i32]>) -> Self {
        let mut cache = device.cache.clone();
        cache.resize(device.slots.len(), BTreeMap::new());
        Self {
            base: device.base,
            slots: device.slots.clone(),
            cache,
            steps: Vec::new(),
            cursor: Cursor {
                results,
                index: 0,
                exhausted: false,
            },
        }
    }

    fn finish(self, complete: bool) -> Outcome {
        Outcome {
            steps: self.steps,
            cache: self.cache,
            complete,
        }
    }

    fn address(&self, slot: usize) -> u8 {
        self.base.wrapping_add(self.slots[slot])
    }

    fn delay(&mut self, ms: u64) {
        self.steps.push(BusOp::Delay { ms });
    }

    fn smbus_write(&mut self, slot: usize, register: u8, value: u8) -> Option<bool> {
        let address = self.address(slot);
        let mut attempt = 1_u8;
        while attempt <= TRANSFER_TRIES {
            let result = self.cursor.next()?;
            self.steps.push(BusOp::WriteByte {
                address,
                register,
                value,
            });
            if result >= 0 {
                return Some(true);
            }
            self.delay(u64::from(attempt) * 3 * GAP_MS);
            attempt += 1;
        }
        Some(false)
    }

    fn smbus_read(&mut self, slot: usize, register: u8) -> Option<WordRead> {
        let address = self.address(slot);
        let mut attempt = 1_u8;
        while attempt <= TRANSFER_TRIES {
            let result = self.cursor.next()?;
            self.steps.push(BusOp::ReadWord { address, register });
            if result >= 0 {
                return Some(WordRead::Value(high_byte(result)));
            }
            self.delay(u64::from(attempt) * 3 * GAP_MS);
            attempt += 1;
        }
        Some(WordRead::Failed)
    }

    fn cached_write(&mut self, slot: usize, register: u8, value: u8) -> Option<bool> {
        if self.cache[slot].get(&register).copied() == Some(value) {
            return Some(false);
        }
        let wrote = self.smbus_write(slot, register, value)?;
        if wrote {
            self.cache[slot].insert(register, value);
        }
        Some(wrote)
    }

    fn set_scalar(&mut self, register: u8, value: u8) -> bool {
        let mut wrote = false;
        for slot in 0..self.slots.len() {
            match self.cached_write(slot, register, value) {
                None => return false,
                Some(true) => wrote = true,
                Some(false) => {}
            }
        }
        if wrote {
            self.delay(GAP_MS);
        }
        true
    }

    fn set_vector(&mut self, register: u8, values: &[u8]) -> bool {
        if values.len() < self.slots.len() {
            return true;
        }
        let mut wrote = false;
        for (slot, value) in values.iter().enumerate().take(self.slots.len()) {
            match self.cached_write(slot, register, *value) {
                None => return false,
                Some(true) => wrote = true,
                Some(false) => {}
            }
        }
        if wrote {
            self.delay(GAP_MS);
        }
        true
    }

    fn write_each(&mut self, register: u8, value: u8) -> bool {
        for slot in 0..self.slots.len() {
            if self.smbus_write(slot, register, value).is_none() {
                return false;
            }
        }
        self.delay(GAP_MS);
        true
    }

    fn read_mode(&mut self) -> Option<u8> {
        if let Some(value) = self
            .cache
            .first()
            .and_then(|slot| slot.get(&REG_MODE).copied())
        {
            return Some(value);
        }
        match self.smbus_read(0, REG_MODE)? {
            WordRead::Value(value) => {
                if let Some(slot) = self.cache.first_mut() {
                    slot.insert(REG_MODE, value);
                }
                Some(value)
            }
            WordRead::Failed => Some(0),
        }
    }

    fn preamble(&mut self) -> bool {
        self.write_each(REG_APPLY, BEGIN_TRANSFER)
            && self.write_each(REG_INDEX, 0)
            && self.write_each(REG_APPLY, END_TRANSFER)
    }

    fn update_leds(&mut self, update: &Update, wire: u8) -> bool {
        if !self.write_each(REG_APPLY, BEGIN_TRANSFER) {
            return false;
        }
        if !self.set_scalar(REG_MODE, wire) {
            return false;
        }
        if !self.fixed_registers(update.mode_value) || !self.extra_registers(update.mode_value) {
            return false;
        }
        if !self.write_colors(update) {
            return false;
        }
        if !self.write_direction(update) || !self.write_speed(update) {
            return false;
        }
        let slot_count = if self.slots.len() <= 4 {
            low_u8(self.slots.len())
        } else {
            4
        };
        self.set_scalar(REG_BRIGHTNESS, update.brightness)
            && self.set_scalar(REG_NUM_SLOTS, slot_count)
            && self.write_each(REG_APPLY, END_TRANSFER)
    }

    fn fixed_registers(&mut self, value: u16) -> bool {
        match value {
            MODE_STATIC => {
                self.set_scalar(REG_DIRECTION, DIR_BOTTOM_TO_TOP)
                    && self.set_scalar(REG_DELAY, 0)
                    && self.set_scalar(REG_SPEED, 0)
            }
            MODE_RAINBOW | MODE_VOLTAGE | MODE_COUNTDOWN | MODE_FLAME | MODE_TWILIGHT
            | MODE_FURY => self.set_scalar(REG_DELAY, 0),
            MODE_RHYTHM | MODE_BREATH | MODE_DYNAMIC => {
                self.set_scalar(REG_DIRECTION, DIR_BOTTOM_TO_TOP) && self.set_scalar(REG_DELAY, 0)
            }
            MODE_SLITHER => {
                self.set_scalar(REG_DELAY, 12) && self.set_vector(REG_DIRECTION, &ALT_DIRECTIONS)
            }
            MODE_TELEPORT => {
                self.set_scalar(REG_DELAY, 0) && self.set_vector(REG_DIRECTION, &ALT_DIRECTIONS)
            }
            MODE_RAIN => self.set_scalar(REG_DELAY, 0) && self.set_scalar(REG_LENGTH, 3),
            MODE_FIREWORK => self.set_scalar(REG_DELAY, 0) && self.set_scalar(REG_LENGTH, 7),
            _ => true,
        }
    }

    fn extra_registers(&mut self, value: u16) -> bool {
        match value {
            MODE_RHYTHM => self.set_scalar(REG_DELAY, 3),
            MODE_SLIDE => self.set_scalar(REG_DELAY, 3) && self.set_scalar(REG_LENGTH, 4),
            MODE_SLITHER => self.set_scalar(REG_LENGTH, 12),
            MODE_TELEPORT => self.set_scalar(REG_LENGTH, 3),
            MODE_WIND => self.set_scalar(REG_DELAY, 0) && self.set_scalar(REG_LENGTH, 12),
            MODE_COMET => self.set_scalar(REG_DELAY, 0) && self.set_scalar(REG_LENGTH, 7),
            MODE_PRISM => self.set_scalar(REG_DELAY, 2),
            MODE_SPECTRUM => self.set_scalar(REG_DELAY, 4),
            _ => true,
        }
    }

    fn write_colors(&mut self, update: &Update) -> bool {
        match update.color_mode {
            COLOR_PER_LED => {
                let Some(channels) = led_channels(self.base, self.slots.len(), &update.colors)
                else {
                    return true;
                };
                for channel in channels {
                    if !self.set_vector(channel.register, &channel.values) {
                        return false;
                    }
                }
                true
            }
            COLOR_SPECIFIC => self.write_specific(update.mode_value, &update.colors),
            _ => true,
        }
    }

    fn write_specific(&mut self, value: u16, colors: &[Rgb8]) -> bool {
        let background = matches!(
            value,
            MODE_RHYTHM
                | MODE_SLIDE
                | MODE_SLITHER
                | MODE_TELEPORT
                | MODE_WIND
                | MODE_VOLTAGE
                | MODE_COUNTDOWN
                | MODE_FURY
        );
        if background {
            if colors.is_empty() {
                return true;
            }
            let body = &colors[..colors.len() - 1];
            if !self.write_mode_colors(body) {
                return false;
            }
            let color = colors[colors.len() - 1];
            return self.set_scalar(REG_BG_RED, color.r)
                && self.set_scalar(REG_BG_GREEN, color.g)
                && self.set_scalar(REG_BG_BLUE, color.b);
        }
        self.write_mode_colors(colors)
    }

    fn write_mode_colors(&mut self, colors: &[Rgb8]) -> bool {
        let Some(bytes) = mode_color_bytes(colors) else {
            return true;
        };
        for (register, value) in bytes {
            if !self.set_scalar(register, value) {
                return false;
            }
        }
        true
    }

    fn write_direction(&mut self, update: &Update) -> bool {
        if update.flags & FLAG_DIRECTION_UD == 0 {
            return true;
        }
        let value = if update.openrgb_direction == DIRECTION_UP {
            DIR_BOTTOM_TO_TOP
        } else {
            DIR_TOP_TO_BOTTOM
        };
        self.set_scalar(REG_DIRECTION, value)
    }

    fn write_speed(&mut self, update: &Update) -> bool {
        if update.flags & FLAG_SPEED == 0 {
            return true;
        }
        match update.mode_value {
            MODE_DYNAMIC => {
                let hold = low_u8(usize::from(update.speed) >> 8);
                let fade = low_u8((usize::from(update.speed).wrapping_mul(5)) >> 8);
                self.set_scalar(REG_SPEED, 0)
                    && self.set_scalar(REG_DYNAMIC_HOLD_A, hold)
                    && self.set_scalar(REG_DYNAMIC_HOLD_B, 1)
                    && self.set_scalar(REG_DYNAMIC_FADE_A, fade)
                    && self.set_scalar(REG_DYNAMIC_FADE_B, 1)
            }
            MODE_BREATH => {
                let slow = update.speed.wrapping_mul(3).to_le_bytes()[0];
                let fast = update.speed.to_le_bytes()[0];
                self.set_scalar(REG_SPEED, 0)
                    && self.set_scalar(REG_BREATH_MIN_TO_MID, slow)
                    && self.set_scalar(REG_BREATH_MID_TO_MAX, fast)
                    && self.set_scalar(REG_BREATH_MAX_TO_MID, fast)
                    && self.set_scalar(REG_BREATH_MID_TO_MIN, slow)
                    && self.set_scalar(REG_BREATH_MIN_HOLD, 1)
                    && self.set_scalar(REG_BREATH_MAX_BRIGHTNESS, 100)
                    && self.set_scalar(REG_BREATH_MID_BRIGHTNESS, 64)
                    && self.set_scalar(REG_BREATH_MIN_BRIGHTNESS, 0)
            }
            MODE_RAIN => self.offset_speeds(update.speed, RAIN_OFFSETS),
            MODE_FIREWORK => self.offset_speeds(update.speed, FIREWORK_OFFSETS),
            _ => self.set_scalar(REG_SPEED, update.speed.to_le_bytes()[0]),
        }
    }

    fn offset_speeds(&mut self, speed: u16, offsets: [u8; 4]) -> bool {
        let values: Vec<u8> = (0..self.slots.len())
            .map(|slot| {
                speed
                    .wrapping_add(u16::from(offsets[slot % 4]))
                    .to_le_bytes()[0]
            })
            .collect();
        self.set_vector(REG_SPEED, &values)
    }
}

const fn high_byte(word: i32) -> u8 {
    (word >> 8).to_le_bytes()[0]
}

fn low_u8(value: usize) -> u8 {
    value.to_le_bytes()[0]
}

#[cfg(test)]
mod tests {
    use super::{
        ALT_DIRECTIONS, BASE_DDR4, BASE_DDR5, BEGIN_TRANSFER, BRIGHTNESS_DEFAULT, BusOp,
        COLOR_NONE, COLOR_PER_LED, COLOR_SPECIFIC, DDR4_REGISTRATIONS, DDR5_REGISTRATIONS,
        DESCRIPTION, DEVICE_TYPE, DIR_BOTTOM_TO_TOP, DIR_TOP_TO_BOTTOM, DIRECTION_DOWN,
        DIRECTION_UP, DRAM_SMBUS, Device, END_TRANSFER, FLAG_DIRECTION_UD, JEDEC_KINGSTON,
        LEDS_DDR4, LEDS_DDR5, LedChannel, MODE_BREATH, MODE_DIRECT, MODE_DYNAMIC, MODE_RAIN,
        MODE_RAINBOW, MODE_SLITHER, MODE_SPECTRUM, MODE_STATIC, MODE_TABLE, REG_APPLY,
        REG_BRIGHTNESS, REG_DELAY, REG_DIRECTION, REG_INDEX, REG_LED_BLUE, REG_LED_GREEN,
        REG_LED_RED, REG_LENGTH, REG_MODE, REG_MODEL, REG_NUM_COLORS, REG_NUM_SLOTS, REG_SPEED,
        SPD_DDR4, SPD_DDR5, SignatureResult, Update, VENDOR, ZONE_TYPE, mode_color_bytes,
        mode_from_token, model_accepted, retry_signature, test_signature, update_device, wire_mode,
    };
    use openrustygb_domain::Rgb8;

    fn writes(steps: &[BusOp], register: u8) -> Vec<u8> {
        steps
            .iter()
            .filter_map(|step| match step {
                BusOp::WriteByte {
                    register: found,
                    value,
                    ..
                } if *found == register => Some(*value),
                _ => None,
            })
            .collect()
    }

    fn seeded(base: u8, slots: Vec<u8>, mode: u8) -> Device {
        let mut device = Device::new(base, slots);
        device.cache[0].insert(REG_MODE, mode);
        device
    }

    #[test]
    fn signature_and_model_bytes_match_the_detector() {
        assert!(dram_pci());
        assert_eq!(DDR4_REGISTRATIONS.len(), 2);
        assert_eq!(DDR5_REGISTRATIONS.len(), 3);
        assert_eq!(DDR5_REGISTRATIONS[2].0, 0x3011);
        assert_eq!(SPD_DDR4, 12);
        assert_eq!(SPD_DDR5, 18);
        assert!(model_accepted(false, 0x2300));
        assert!(model_accepted(false, 0x2100));
        assert!(model_accepted(false, 0x12100));
        assert!(!model_accepted(false, 0x1000));
        assert!(model_accepted(true, 0x1500));
        assert!(!model_accepted(true, 0x2300));
        assert!(!model_accepted(true, -1));

        let pass = test_signature(
            BASE_DDR4,
            false,
            &[0, 0x4600, 0x5500, 0x5200, 0x5900, 0x2300, 0],
        );
        assert_eq!(pass.result, SignatureResult::Pass);
        assert_eq!(
            pass.steps[0],
            BusOp::WriteByte {
                address: BASE_DDR4,
                register: REG_APPLY,
                value: BEGIN_TRANSFER
            }
        );
        assert!(pass.steps.contains(&BusOp::ReadWord {
            address: BASE_DDR4,
            register: REG_MODEL
        }));
        assert_eq!(*pass.steps.last().unwrap(), BusOp::Delay { ms: 10 });

        let mismatch = test_signature(BASE_DDR4, false, &[0, 0x4600, 0x0000, 0]);
        assert_eq!(mismatch.result, SignatureResult::Fail);
        assert!(!mismatch.steps.iter().any(|step| matches!(
            step,
            BusOp::ReadWord {
                register: REG_MODEL,
                ..
            }
        )));
        assert!(mismatch.steps.iter().any(|step| matches!(
            step,
            BusOp::WriteByte {
                value: END_TRANSFER,
                ..
            }
        )));

        let absent = test_signature(BASE_DDR5, true, &[-1]);
        assert_eq!(absent.result, SignatureResult::Error);
        assert_eq!(absent.steps.len(), 1);

        let dead_letter = test_signature(BASE_DDR4, false, &[0, -1, -1, -1]);
        assert_eq!(dead_letter.result, SignatureResult::Error);
        assert_eq!(
            dead_letter
                .steps
                .iter()
                .filter(|step| matches!(step, BusOp::ReadWord { register: 1, .. }))
                .count(),
            3
        );
        assert!(!dead_letter.steps.iter().any(|step| matches!(
            step,
            BusOp::WriteByte {
                value: END_TRANSFER,
                ..
            }
        )));
    }

    #[test]
    fn retries_names_and_wire_bytes() {
        let retried = test_signature(
            BASE_DDR4,
            false,
            &[0, 0xFFFF, 0xFFFF, 0x4600, 0x5500, 0x5200, 0x5900, 0x2300, 0],
        );
        assert_eq!(retried.result, SignatureResult::Pass);

        let retry = retry_signature(
            BASE_DDR4,
            false,
            &[&[-1], &[0, 0x4600, 0x5500, 0x5200, 0x5900, 0x2100, 0]],
        );
        assert_eq!(retry.result, SignatureResult::Pass);
        assert_eq!(retry.attempts, 2);
        let fail_once = retry_signature(
            BASE_DDR4,
            false,
            &[
                &[0, 0x0000, 0],
                &[0, 0x4600, 0x5500, 0x5200, 0x5900, 0x2300, 0],
            ],
        );
        assert_eq!(fail_once.result, SignatureResult::Fail);
        assert_eq!(fail_once.attempts, 1);
        assert_eq!(
            test_signature(0x58, false, &[]).result,
            SignatureResult::Exhausted
        );

        assert_eq!(VENDOR, "Kingston");
        assert_eq!(
            DESCRIPTION,
            "Kingston Fury Beast/Renegade DDR4/5 DRAM Device"
        );
        assert_eq!(DEVICE_TYPE, 1);
        assert_eq!(ZONE_TYPE, 1);
        assert_eq!(super::zone_name(1), "Fury Slot 1");
        assert_eq!(super::led_name(1, 1), "Fury Slot 1, LED 1");
        assert_eq!(
            super::location("SMBus", BASE_DDR4, &[0, 1]),
            "I2C: SMBus, addresses [0x58,0x59]"
        );
        assert_eq!(
            super::location("SMBus", BASE_DDR4, &[]),
            "I2C: SMBus, addresses ["
        );
        assert_eq!(MODE_TABLE.len(), 18);
        assert!(MODE_TABLE.iter().all(|mode| mode.name != "Countdown"));
        assert!(mode_from_token("countdown").is_none());
        assert_eq!(mode_from_token("spectrum").unwrap().value, MODE_SPECTRUM);
        assert_eq!(wire_mode(MODE_SPECTRUM, COLOR_NONE), 0x01);
        assert_eq!(wire_mode(MODE_RAINBOW, COLOR_NONE), 0x01);
        assert_eq!(wire_mode(MODE_BREATH, COLOR_SPECIFIC), 0x03);
        assert_eq!(wire_mode(MODE_BREATH, COLOR_PER_LED), 0x13);
        assert_eq!(wire_mode(MODE_BREATH, COLOR_NONE), 0x13);
        assert_eq!(super::leds_per_dimm(BASE_DDR4), LEDS_DDR4);
        assert_eq!(super::leds_per_dimm(BASE_DDR5), LEDS_DDR5);
        assert_eq!(super::leds_per_dimm(0), LEDS_DDR5);
        let _ = JEDEC_KINGSTON;
    }

    fn dram_pci() -> bool {
        dram_smbus_ok()
    }

    fn dram_smbus_ok() -> bool {
        super::dram_smbus(0x1022, 0x790B)
            && super::dram_smbus(0x8086, 0x7F23)
            && !super::dram_smbus(0, 0)
            && !super::dram_smbus(0xFFFF, 0xFFFF)
            && DRAM_SMBUS.len() == 12
    }

    #[test]
    fn static_direct_and_effect_registers() {
        static_mode_registers();
        direct_mode_registers();
        rain_mode_registers();
    }

    fn static_mode_registers() {
        let static_mode = seeded(BASE_DDR4, vec![0], 0);
        let update = Update {
            mode_value: MODE_STATIC,
            flags: FLAG_SPECIFIC_BRIGHTNESS,
            color_mode: COLOR_SPECIFIC,
            speed: 9,
            openrgb_direction: DIRECTION_UP,
            brightness: 200,
            colors: vec![Rgb8::new(0x10, 0x20, 0x30)],
        };
        let outcome = update_device(&static_mode, &update, None);
        assert!(outcome.complete);
        assert!(
            outcome
                .steps
                .iter()
                .all(|step| !matches!(step, BusOp::ReadWord { .. }))
        );
        assert_eq!(writes(&outcome.steps, REG_MODE), Vec::<u8>::new());
        assert_eq!(
            writes(&outcome.steps, REG_DIRECTION),
            vec![DIR_BOTTOM_TO_TOP]
        );
        assert_eq!(writes(&outcome.steps, REG_DELAY), vec![0]);
        assert_eq!(writes(&outcome.steps, REG_SPEED), vec![0]);
        assert_eq!(writes(&outcome.steps, REG_NUM_COLORS), vec![1]);
        assert_eq!(writes(&outcome.steps, 0x31), vec![0x10]);
        assert_eq!(writes(&outcome.steps, 0x32), vec![0x20]);
        assert_eq!(writes(&outcome.steps, 0x33), vec![0x30]);
        assert_eq!(writes(&outcome.steps, REG_BRIGHTNESS), vec![200]);
        assert_eq!(writes(&outcome.steps, REG_NUM_SLOTS), vec![1]);
        assert!(mode_color_bytes(&[]).is_none());
        assert!(mode_color_bytes(&[Rgb8::BLACK; 11]).is_none());

        let mut again = static_mode.clone();
        again.cache = outcome.cache;
        let second = update_device(&again, &update, None);
        assert_eq!(writes(&second.steps, REG_DIRECTION), Vec::<u8>::new());
        assert!(writes(&second.steps, REG_APPLY).contains(&BEGIN_TRANSFER));
    }

    fn direct_mode_registers() {
        let mut colors = vec![Rgb8::BLACK; 10];
        colors[0] = Rgb8::new(1, 2, 3);
        let direct = Update {
            mode_value: MODE_DIRECT,
            flags: super::FLAG_PER_LED | super::FLAG_BRIGHTNESS,
            color_mode: COLOR_PER_LED,
            speed: 0,
            openrgb_direction: DIRECTION_DOWN,
            brightness: BRIGHTNESS_DEFAULT,
            colors: colors.clone(),
        };
        let lit = update_device(&seeded(BASE_DDR4, vec![0], 0x10), &direct, None);
        assert_eq!(writes(&lit.steps, REG_LED_RED), vec![1]);
        assert_eq!(writes(&lit.steps, REG_LED_BLUE), vec![3]);
        assert_eq!(writes(&lit.steps, REG_LED_GREEN), vec![2]);
        let channels = super::led_channels(BASE_DDR4, 1, &colors).unwrap();
        assert_eq!(channels[0].register, REG_LED_RED);
        assert_eq!(channels[1].register, REG_LED_BLUE);
        assert_eq!(channels[2].register, REG_LED_GREEN);
        assert!(super::led_channels(BASE_DDR4, 1, &[Rgb8::BLACK]).is_none());
        let short = update_device(
            &seeded(BASE_DDR4, vec![0], 0x10),
            &Update {
                colors: vec![Rgb8::new(9, 9, 9)],
                ..direct
            },
            None,
        );
        assert!(short.complete);
        assert!(writes(&short.steps, REG_LED_RED).is_empty());
        assert_eq!(
            writes(&short.steps, REG_BRIGHTNESS),
            vec![BRIGHTNESS_DEFAULT]
        );
    }

    fn rain_mode_registers() {
        let rain = Update {
            mode_value: MODE_RAIN,
            flags: super::FLAG_SPECIFIC
                | super::FLAG_SPEED
                | super::FLAG_BRIGHTNESS
                | FLAG_DIRECTION_UD,
            color_mode: COLOR_SPECIFIC,
            speed: 25,
            openrgb_direction: DIRECTION_DOWN,
            brightness: 80,
            colors: vec![Rgb8::new(4, 5, 6)],
        };
        let wet = update_device(&seeded(BASE_DDR4, vec![0, 1], 0x06), &rain, None);
        assert_eq!(writes(&wet.steps, REG_INDEX), Vec::<u8>::new());
        assert_eq!(writes(&wet.steps, REG_LENGTH), vec![3, 3]);
        assert_eq!(
            writes(&wet.steps, REG_DIRECTION),
            vec![DIR_TOP_TO_BOTTOM, DIR_TOP_TO_BOTTOM]
        );
        assert_eq!(writes(&wet.steps, REG_SPEED), vec![36, 25]);
        assert_eq!(writes(&wet.steps, REG_NUM_SLOTS), vec![2, 2]);

        let preamble = update_device(&Device::new(BASE_DDR4, vec![0, 1]), &rain, None);
        assert_eq!(writes(&preamble.steps, REG_INDEX), vec![0, 0]);
        assert!(preamble.steps.iter().any(|step| matches!(
            step,
            BusOp::ReadWord {
                register: REG_MODE,
                ..
            }
        )));
    }

    const FLAG_SPECIFIC_BRIGHTNESS: u32 = super::FLAG_SPECIFIC | super::FLAG_BRIGHTNESS;

    #[test]
    fn quirks_and_failed_transfers_stop_without_a_false_success() {
        let dynamic = Update {
            mode_value: MODE_DYNAMIC,
            flags: super::FLAG_SPECIFIC | super::FLAG_SPEED | super::FLAG_BRIGHTNESS,
            color_mode: COLOR_SPECIFIC,
            speed: 300,
            openrgb_direction: 0,
            brightness: 80,
            colors: vec![Rgb8::new(1, 0, 0)],
        };
        let moved = update_device(&seeded(BASE_DDR5, vec![3], 0x04), &dynamic, None);
        assert_eq!(writes(&moved.steps, REG_SPEED), vec![0]);
        assert_eq!(writes(&moved.steps, super::REG_DYNAMIC_HOLD_A), vec![1]);
        assert_eq!(writes(&moved.steps, super::REG_DYNAMIC_FADE_A), vec![5]);
        assert_eq!(
            moved.steps.iter().find_map(|step| match step {
                BusOp::WriteByte {
                    address,
                    register: REG_MODE,
                    value,
                    ..
                } => Some((*address, *value)),
                _ => None,
            }),
            None
        );

        let breath = Update {
            mode_value: MODE_BREATH,
            flags: super::FLAG_PER_LED | super::FLAG_SPEED | super::FLAG_BRIGHTNESS,
            color_mode: COLOR_PER_LED,
            speed: 100,
            openrgb_direction: DIRECTION_UP,
            brightness: 80,
            colors: vec![Rgb8::BLACK; 12],
        };
        let breathing = update_device(&seeded(BASE_DDR5, vec![0], 0x13), &breath, None);
        assert_eq!(writes(&breathing.steps, REG_MODE), Vec::<u8>::new());
        assert_eq!(
            writes(&breathing.steps, super::REG_BREATH_MIN_TO_MID),
            vec![44]
        );
        assert_eq!(
            writes(&breathing.steps, super::REG_BREATH_MID_TO_MAX),
            vec![100]
        );
        assert_eq!(
            writes(&breathing.steps, super::REG_BREATH_MIN_BRIGHTNESS),
            vec![0]
        );
        assert_eq!(wire_mode(MODE_BREATH, COLOR_PER_LED), 0x13);
    }

    #[test]
    fn slither_spectrum_and_failed_begin_do_not_invent_a_write() {
        let slither = Update {
            mode_value: MODE_SLITHER,
            flags: super::FLAG_SPECIFIC | super::FLAG_SPEED | super::FLAG_BRIGHTNESS,
            color_mode: COLOR_SPECIFIC,
            speed: 40,
            openrgb_direction: DIRECTION_UP,
            brightness: 80,
            colors: vec![Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        };
        let snake = update_device(&seeded(BASE_DDR4, vec![0], 0x05), &slither, None);
        assert_eq!(writes(&snake.steps, REG_DELAY), vec![12]);
        assert_eq!(writes(&snake.steps, REG_DIRECTION), vec![ALT_DIRECTIONS[0]]);
        assert_eq!(writes(&snake.steps, REG_LENGTH), vec![12]);
        assert_eq!(writes(&snake.steps, REG_NUM_COLORS), vec![1]);
        assert_eq!(writes(&snake.steps, super::REG_BG_RED), vec![4]);
        assert_eq!(writes(&snake.steps, super::REG_MODE_RED), vec![1]);

        let wide = update_device(
            &seeded(BASE_DDR4, vec![0, 1, 2, 3, 4, 5, 6, 7, 8], 0x05),
            &slither,
            None,
        );
        assert!(writes(&wide.steps, REG_DIRECTION).is_empty());
        assert_eq!(writes(&wide.steps, REG_NUM_SLOTS), vec![4; 9]);

        let spectrum = Update {
            mode_value: MODE_SPECTRUM,
            flags: super::FLAG_SPEED | super::FLAG_BRIGHTNESS | FLAG_DIRECTION_UD,
            color_mode: COLOR_NONE,
            speed: 9,
            openrgb_direction: DIRECTION_UP,
            brightness: 80,
            colors: Vec::new(),
        };
        let same_wire = update_device(&seeded(BASE_DDR4, vec![0], 0x01), &spectrum, None);
        assert!(writes(&same_wire.steps, REG_INDEX).is_empty());
        assert_eq!(writes(&same_wire.steps, REG_DELAY), vec![4]);
        assert_eq!(writes(&same_wire.steps, REG_SPEED), vec![9]);

        let failed = update_device(
            &seeded(BASE_DDR4, vec![0], 0),
            &Update {
                mode_value: MODE_STATIC,
                flags: FLAG_SPECIFIC_BRIGHTNESS,
                color_mode: COLOR_SPECIFIC,
                speed: 0,
                openrgb_direction: DIRECTION_UP,
                brightness: 80,
                colors: vec![Rgb8::BLACK],
            },
            Some(&[-1, -1, -1, -1, -1]),
        );
        assert!(!failed.complete);
        assert_eq!(writes(&failed.steps, REG_APPLY), vec![BEGIN_TRANSFER; 5]);
        assert!(writes(&failed.steps, REG_DIRECTION).is_empty());
        assert_eq!(
            failed
                .steps
                .iter()
                .filter_map(|step| match step {
                    BusOp::Delay { ms } => Some(*ms),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            vec![30, 60, 90, 120, 150, 10]
        );
        assert!(!failed.cache[0].contains_key(&REG_DIRECTION));

        let empty = update_device(&Device::new(BASE_DDR4, Vec::new()), &spectrum, None);
        assert!(!empty.complete);
        assert!(empty.steps.is_empty());
        let _channels = LedChannel {
            register: 0,
            values: Vec::new(),
        };
    }
}
