//! Corsair `DRAM` (native `CorsairDRAMController`).
//!
//! Detection is one `I2C` detector on an `IF_DRAM_SMBUS` controller. Addresses
//! run from `0x58` through `0x5F`, then `0x18` through `0x1F`. Register `0x43`
//! must be non-negative and equal `0x1A`, `0x1B`, or `0x1C`. Register `0x44`
//! must equal `0x01`, `0x03`, or `0x04`, with no sign check. The detector
//! sleeps 10 ms after every address. This crate does not sleep and does not
//! open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// Vendor string.
pub const VENDOR: &str = "Corsair";
/// Device description.
pub const DESCRIPTION: &str = "Corsair DRAM RGB Device";
/// Linear zone name.
pub const ZONE_NAME: &str = "Corsair DRAM";
/// `DEVICE_TYPE_DRAM`.
pub const DEVICE_TYPE: i32 = 1;
/// `ZONE_TYPE_LINEAR`.
pub const ZONE_TYPE: u32 = 1;

/// Corsair vendor id stored in the device-info block.
pub const VID: u16 = 0x1B1C;
/// Product-id slots per model, including unused zeros.
pub const MAX_PIDS: usize = 6;
/// Models in `corsair_dram_device_list`.
pub const DEVICE_COUNT: usize = 9;

/// Identity register. A negative result fails before the value compare.
pub const REG_IDENTITY: u8 = 0x43;
/// Second identity register. A negative result is only a failed compare.
pub const REG_VERSION: u8 = 0x44;
/// Reset the binary buffer.
pub const REG_RESET: u8 = 0x0B;
/// Start a binary transfer.
pub const REG_START: u8 = 0x21;
/// Append one byte to the binary buffer.
pub const REG_DATA: u8 = 0x20;
/// Status. Bit `0x08` means busy.
pub const REG_STATUS: u8 = 0x30;
/// Direct color block 1. The native length argument is always 32.
pub const REG_BLOCK_1: u8 = 0x31;
/// Direct color block 2. Written only when block 1 returns non-negative and the packet is longer than 32.
pub const REG_BLOCK_2: u8 = 0x32;
/// Read one byte from the binary buffer.
pub const REG_READ_DATA: u8 = 0x40;
/// `CRC-8` of the active buffer.
pub const REG_CHECKSUM: u8 = 0x42;
/// Select the device-information buffer.
pub const REG_DEVICE_INFO: u8 = 0x61;
/// Apply a configuration id.
pub const REG_APPLY: u8 = 0x82;

/// Effect-configuration id.
pub const ID_EFFECT: u8 = 1;
/// Color-data id.
pub const ID_COLOR: u8 = 2;

/// Dummy Direct value. The hardware packet never stores it.
pub const MODE_DIRECT: u8 = 0xDD;
/// Color Shift.
pub const MODE_COLOR_SHIFT: u8 = 0x00;
/// Color Pulse.
pub const MODE_COLOR_PULSE: u8 = 0x01;
/// Rainbow Wave. There is no mode `0x02`.
pub const MODE_RAINBOW_WAVE: u8 = 0x03;
/// Color Wave.
pub const MODE_COLOR_WAVE: u8 = 0x04;
/// Visor.
pub const MODE_VISOR: u8 = 0x05;
/// Rain.
pub const MODE_RAIN: u8 = 0x06;
/// Marquee.
pub const MODE_MARQUEE: u8 = 0x07;
/// Rainbow.
pub const MODE_RAINBOW: u8 = 0x08;
/// Sequential.
pub const MODE_SEQUENTIAL: u8 = 0x09;
/// Static, shown as Custom.
pub const MODE_STATIC: u8 = 0x10;
/// Native `CORSAIR_DRAM_NUMBER_MODES`. The registered list is longer when Direct is present.
pub const NUMBER_OF_MODES: u8 = 10;

/// Direct colors are sent only when the protocol byte is at least this.
pub const DIRECT_PROTOCOL: u8 = 4;
/// Device-information block length.
pub const INFO_LEN: usize = 32;
/// First direct block length requested from `SMBus`, even when the packet is shorter.
pub const BLOCK_LEN: u8 = 32;

/// Pause after every scanned address. This crate does not wait.
pub const ADDRESS_GAP_MS: u64 = 10;
/// Pause after `DeviceUpdateMode`. This crate does not wait.
pub const UPDATE_MODE_DELAY_MS: u64 = 15;
/// Pause after a busy status poll. This crate does not wait.
pub const WAIT_READY_DELAY_MS: u64 = 10;
/// Status polls before `WaitReady` returns false.
pub const WAIT_READY_TRIES: u8 = 5;

/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;
/// `MODE_COLORS_MODE_SPECIFIC`.
pub const COLOR_SPECIFIC: u32 = 2;
/// `MODE_COLORS_RANDOM`.
pub const COLOR_RANDOM: u32 = 3;

/// `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `MODE_FLAG_HAS_DIRECTION_LR`.
pub const FLAG_DIRECTION_LR: u32 = 1 << 1;
/// `MODE_FLAG_HAS_DIRECTION_UD`.
pub const FLAG_DIRECTION_UD: u32 = 1 << 2;
/// `MODE_FLAG_HAS_DIRECTION_HV`.
pub const FLAG_DIRECTION_HV: u32 = 1 << 3;
/// `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_BRIGHTNESS: u32 = 1 << 4;
/// `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_SPECIFIC: u32 = 1 << 6;
/// `MODE_FLAG_HAS_RANDOM_COLOR`.
pub const FLAG_RANDOM: u32 = 1 << 7;
/// `MODE_FLAG_AUTOMATIC_SAVE`.
pub const FLAG_AUTOMATIC_SAVE: u32 = 1 << 9;

/// `MODE_DIRECTION_LEFT`.
pub const DIRECTION_LEFT: u32 = 0;
/// `MODE_DIRECTION_RIGHT`.
pub const DIRECTION_RIGHT: u32 = 1;
/// `MODE_DIRECTION_UP`.
pub const DIRECTION_UP: u32 = 2;
/// `MODE_DIRECTION_DOWN`.
pub const DIRECTION_DOWN: u32 = 3;
/// `MODE_DIRECTION_HORIZONTAL`.
pub const DIRECTION_HORIZONTAL: u32 = 4;
/// `MODE_DIRECTION_VERTICAL`.
pub const DIRECTION_VERTICAL: u32 = 5;

/// Wire direction up.
pub const WIRE_UP: u8 = 0x00;
/// Wire direction down. Vertical uses the same byte.
pub const WIRE_DOWN: u8 = 0x01;
/// Wire direction left.
pub const WIRE_LEFT: u8 = 0x02;
/// Wire direction right. Horizontal uses the same byte.
pub const WIRE_RIGHT: u8 = 0x03;
/// Wire direction vertical.
pub const WIRE_VERTICAL: u8 = 0x01;
/// Wire direction horizontal.
pub const WIRE_HORIZONTAL: u8 = 0x03;

/// Random colors. The byte is zero.
pub const EFFECT_RANDOM: u8 = 0x00;
/// Custom colors. The byte is one.
pub const EFFECT_CUSTOM: u8 = 0x01;

/// Slow speed and the UI default.
pub const SPEED_SLOW: u8 = 0x00;
/// Fast speed. The minimum is not above the maximum, and the value is not clamped.
pub const SPEED_FAST: u8 = 0x02;
/// Brightness default for modes that set it.
pub const BRIGHTNESS_DEFAULT: u8 = 255;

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

/// Address order. The high range is scanned before the low range.
pub const SCAN_ADDRESSES: [u8; 16] = [
    0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x5F, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F,
];

/// One model row. Unused product ids are zero.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Device {
    /// UI name.
    pub name: &'static str,
    /// Up to six product ids.
    pub pids: [u16; MAX_PIDS],
    /// Fixed `LED` count.
    pub led_count: u8,
    /// Reverse the color index while packing.
    pub reverse: bool,
}

/// Shipped model table, in native order.
pub const DEVICES: [Device; DEVICE_COUNT] = [
    Device {
        name: "Corsair Vengeance RGB Pro DDR4",
        pids: [0x0100, 0x0101, 0, 0, 0, 0],
        led_count: 10,
        reverse: false,
    },
    Device {
        name: "Corsair Dominator Platinum RGB DDR4",
        pids: [0x0200, 0x0201, 0, 0, 0, 0],
        led_count: 12,
        reverse: true,
    },
    Device {
        name: "Corsair Vengeance RGB Pro SL DDR4",
        pids: [0x0300, 0x0301, 0, 0, 0, 0],
        led_count: 10,
        reverse: false,
    },
    Device {
        name: "Corsair Vengeance RGB RS DDR4",
        pids: [0x0400, 0x0401, 0, 0, 0, 0],
        led_count: 6,
        reverse: false,
    },
    Device {
        name: "Corsair Dominator Platinum RGB DDR5",
        pids: [0x0600, 0x0601, 0, 0, 0, 0],
        led_count: 12,
        reverse: true,
    },
    Device {
        name: "Corsair Dominator Titanium RGB DDR5",
        pids: [0x0800, 0x0801, 0x0810, 0x0811, 0, 0],
        led_count: 12,
        reverse: true,
    },
    Device {
        name: "Corsair Vengeance RGB DDR5",
        pids: [0x0700, 0x0701, 0x0900, 0x0901, 0x0910, 0x0911],
        led_count: 10,
        reverse: false,
    },
    Device {
        name: "Corsair Vengeance Shugo Series DDR5",
        pids: [0x0A00, 0x0A01, 0x0A10, 0x0A11, 0, 0],
        led_count: 10,
        reverse: false,
    },
    Device {
        name: "Corsair Vengeance RGB RS DDR5",
        pids: [0x0B00, 0x0B01, 0, 0, 0, 0],
        led_count: 6,
        reverse: false,
    },
];

/// UI mode. Speed and brightness are not clamped onto the wire.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// CLI token.
    pub token: &'static str,
    /// Native mode name. Direct is compared as this exact string.
    pub name: &'static str,
    /// Wire or dummy mode value.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// Default `MODE_COLORS_*` value.
    pub color_mode: u32,
    /// Speed minimum.
    pub speed_min: u8,
    /// Speed default.
    pub speed: u8,
    /// Speed maximum.
    pub speed_max: u8,
    /// Brightness minimum. Modes that never set brightness leave this at 0.
    pub brightness_min: u8,
    /// Brightness default.
    pub brightness: u8,
    /// Brightness maximum.
    pub brightness_max: u8,
    /// Minimum mode colors.
    pub colors_min: u8,
    /// Maximum mode colors.
    pub colors_max: u8,
    /// Default `OpenRGB` direction. Constructor default is left.
    pub direction: u32,
    /// Direct is omitted when the protocol is below this.
    pub protocol_min: u8,
}

const FLAG_SHIFT: u32 =
    FLAG_SPEED | FLAG_SPECIFIC | FLAG_RANDOM | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE;
const FLAG_WAVE: u32 = FLAG_SPEED | FLAG_DIRECTION_LR | FLAG_DIRECTION_UD | FLAG_AUTOMATIC_SAVE;
const FLAG_VISOR: u32 = FLAG_SPEED
    | FLAG_DIRECTION_HV
    | FLAG_SPECIFIC
    | FLAG_RANDOM
    | FLAG_BRIGHTNESS
    | FLAG_AUTOMATIC_SAVE;
const FLAG_RAIN: u32 = FLAG_SPEED
    | FLAG_DIRECTION_UD
    | FLAG_SPECIFIC
    | FLAG_RANDOM
    | FLAG_BRIGHTNESS
    | FLAG_AUTOMATIC_SAVE;

/// Native mode list. Direct is first and is protocol-gated.
pub const MODE_TABLE: [ModeSpec; 11] = [
    ModeSpec {
        token: "direct",
        name: "Direct",
        value: MODE_DIRECT,
        flags: FLAG_PER_LED,
        color_mode: COLOR_PER_LED,
        speed_min: 0,
        speed: 0,
        speed_max: 0,
        brightness_min: 0,
        brightness: 0,
        brightness_max: 0,
        colors_min: 0,
        colors_max: 0,
        direction: DIRECTION_LEFT,
        protocol_min: DIRECT_PROTOCOL,
    },
    ModeSpec {
        token: "custom",
        name: "Custom",
        value: MODE_STATIC,
        flags: FLAG_PER_LED | FLAG_AUTOMATIC_SAVE,
        color_mode: COLOR_PER_LED,
        speed_min: 0,
        speed: 0,
        speed_max: 0,
        brightness_min: 0,
        brightness: 0,
        brightness_max: 0,
        colors_min: 0,
        colors_max: 0,
        direction: DIRECTION_LEFT,
        protocol_min: 0,
    },
    ModeSpec {
        token: "color-shift",
        name: "Color Shift",
        value: MODE_COLOR_SHIFT,
        flags: FLAG_SHIFT,
        color_mode: COLOR_SPECIFIC,
        speed_min: SPEED_SLOW,
        speed: SPEED_SLOW,
        speed_max: SPEED_FAST,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_DEFAULT,
        colors_min: 2,
        colors_max: 2,
        direction: DIRECTION_LEFT,
        protocol_min: 0,
    },
    ModeSpec {
        token: "color-pulse",
        name: "Color Pulse",
        value: MODE_COLOR_PULSE,
        flags: FLAG_SHIFT,
        color_mode: COLOR_SPECIFIC,
        speed_min: SPEED_SLOW,
        speed: SPEED_SLOW,
        speed_max: SPEED_FAST,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_DEFAULT,
        colors_min: 2,
        colors_max: 2,
        direction: DIRECTION_LEFT,
        protocol_min: 0,
    },
    ModeSpec {
        token: "rainbow-wave",
        name: "Rainbow Wave",
        value: MODE_RAINBOW_WAVE,
        flags: FLAG_WAVE,
        color_mode: COLOR_NONE,
        speed_min: SPEED_SLOW,
        speed: SPEED_SLOW,
        speed_max: SPEED_FAST,
        brightness_min: 0,
        brightness: 0,
        brightness_max: 0,
        colors_min: 0,
        colors_max: 0,
        direction: DIRECTION_DOWN,
        protocol_min: 0,
    },
    ModeSpec {
        token: "color-wave",
        name: "Color Wave",
        value: MODE_COLOR_WAVE,
        flags: FLAG_WAVE | FLAG_SPECIFIC | FLAG_RANDOM | FLAG_BRIGHTNESS,
        color_mode: COLOR_SPECIFIC,
        speed_min: SPEED_SLOW,
        speed: SPEED_SLOW,
        speed_max: SPEED_FAST,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_DEFAULT,
        colors_min: 2,
        colors_max: 2,
        direction: DIRECTION_DOWN,
        protocol_min: 0,
    },
    ModeSpec {
        token: "visor",
        name: "Visor",
        value: MODE_VISOR,
        flags: FLAG_VISOR,
        color_mode: COLOR_SPECIFIC,
        speed_min: SPEED_SLOW,
        speed: SPEED_SLOW,
        speed_max: SPEED_FAST,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_DEFAULT,
        colors_min: 2,
        colors_max: 2,
        direction: DIRECTION_VERTICAL,
        protocol_min: 0,
    },
    ModeSpec {
        token: "rain",
        name: "Rain",
        value: MODE_RAIN,
        flags: FLAG_RAIN,
        color_mode: COLOR_SPECIFIC,
        speed_min: SPEED_SLOW,
        speed: SPEED_SLOW,
        speed_max: SPEED_FAST,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_DEFAULT,
        colors_min: 2,
        colors_max: 2,
        direction: DIRECTION_DOWN,
        protocol_min: 0,
    },
    ModeSpec {
        token: "marquee",
        name: "Marquee",
        value: MODE_MARQUEE,
        flags: FLAG_SPEED | FLAG_SPECIFIC | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        color_mode: COLOR_SPECIFIC,
        speed_min: SPEED_SLOW,
        speed: SPEED_SLOW,
        speed_max: SPEED_FAST,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_DEFAULT,
        colors_min: 1,
        colors_max: 1,
        direction: DIRECTION_LEFT,
        protocol_min: 0,
    },
    ModeSpec {
        token: "rainbow",
        name: "Rainbow",
        value: MODE_RAINBOW,
        flags: FLAG_SPEED | FLAG_AUTOMATIC_SAVE,
        color_mode: COLOR_NONE,
        speed_min: SPEED_SLOW,
        speed: SPEED_SLOW,
        speed_max: SPEED_FAST,
        brightness_min: 0,
        brightness: 0,
        brightness_max: 0,
        colors_min: 0,
        colors_max: 0,
        direction: DIRECTION_LEFT,
        protocol_min: 0,
    },
    ModeSpec {
        token: "sequential",
        name: "Sequential",
        value: MODE_SEQUENTIAL,
        flags: FLAG_RAIN,
        color_mode: COLOR_SPECIFIC,
        speed_min: SPEED_SLOW,
        speed: SPEED_SLOW,
        speed_max: SPEED_FAST,
        brightness_min: 0,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_DEFAULT,
        colors_min: 1,
        colors_max: 1,
        direction: DIRECTION_DOWN,
        protocol_min: 0,
    },
];

/// One bus operation. Nothing here opens a bus.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BusOp {
    /// `i2c_smbus_write_byte_data`.
    WriteByte {
        /// Register.
        register: u8,
        /// Data byte.
        value: u8,
    },
    /// `i2c_smbus_read_byte_data`.
    ReadByte {
        /// Register.
        register: u8,
    },
    /// `i2c_smbus_write_block_data`.
    WriteBlock {
        /// Register.
        register: u8,
        /// Length argument. Block 1 is 32 even when `data` is shorter.
        requested_len: u8,
        /// Bytes the packet actually defines.
        data: Vec<u8>,
    },
    /// `i2c_smbus_write_word_data`. The low byte is sent first.
    WriteWord {
        /// Register.
        register: u8,
        /// Host word. Low 8 bits are the earlier packet byte.
        value: u16,
    },
}

/// Word-fallback write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WordWrite {
    /// Register, including a packed data nibble when present.
    pub register: u8,
    /// Little-endian word.
    pub value: u16,
}

/// Parsed device information. A `CRC` mismatch still fills the fields.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceInfo {
    /// Little-endian vendor id.
    pub vid: u16,
    /// Little-endian product id.
    pub pid: u16,
    /// `major.minor.build` with no zero padding.
    pub firmware: String,
    /// Protocol byte at offset 28.
    pub protocol: u8,
    /// Model row. Unknown non-zero ids stay on row 0.
    pub index: usize,
    /// Calculated `CRC-8` matches the low byte of the checksum read.
    pub crc_matches: bool,
    /// Thirty-two stored bytes. Each read keeps only its low 8 bits.
    pub bytes: [u8; INFO_LEN],
}

/// `WaitReady` result. The delay is data. This crate does not sleep.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WaitReady {
    /// Status reads consumed.
    pub reads: u8,
    /// True when a non-negative status has bit `0x08` clear.
    pub ready: bool,
    /// Native 10 ms pauses. One follows every busy or failed read.
    pub sleeps: u8,
}

/// Direct color plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectPlan {
    /// Protocol below 4 returns before any byte is built.
    pub ignored: bool,
    /// Packet. Byte 0 is the `LED` count. The last byte is `CRC-8`.
    pub packet: Vec<u8>,
    /// Block attempt, optional second block, or the word fallback.
    pub steps: Vec<BusOp>,
}

/// Non-direct color plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ColorPlan {
    /// `RGB` plus `0xFF` per `LED`.
    pub payload: Vec<u8>,
    /// `CRC-8` of `payload`.
    pub crc: u8,
    /// Apply runs only when the checksum read matches `crc`.
    pub applied: bool,
    /// Negative byte-write results that did not stop the loop.
    pub failures_ignored: usize,
    /// Register script.
    pub steps: Vec<BusOp>,
    /// Status polls after a matching apply.
    pub wait: WaitReady,
}

/// Effect configuration plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectPlan {
    /// Final direct flag. `SetEffect` overwrites the name-based flag.
    pub direct: bool,
    /// True when the mode name is exactly `Direct`, before `SetEffect`.
    pub name_selected_direct: bool,
    /// Twenty-byte effect body. Absent when the mode value is Direct.
    pub packet: Option<[u8; 20]>,
    /// Apply runs only when the checksum matches.
    pub applied: bool,
    /// Register script.
    pub steps: Vec<BusOp>,
    /// Status polls after a matching apply.
    pub wait: WaitReady,
    /// `DeviceUpdateMode` pause. `SetEffect` alone leaves this at 0.
    pub delay_ms: u64,
}

/// Arguments for `SetEffect`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectRequest {
    /// Mode value.
    pub mode: u8,
    /// Speed byte. Not clamped.
    pub speed: u8,
    /// Already mapped Corsair direction byte.
    pub direction: u8,
    /// True only when the color mode is random.
    pub random: bool,
    /// Brightness copied to both color slots.
    pub brightness: u8,
    /// First mode color.
    pub color_1: Rgb8,
    /// Second mode color.
    pub color_2: Rgb8,
}

/// `DeviceUpdateMode` inputs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModeUpdate {
    /// Native mode name.
    pub name: &'static str,
    /// Mode value.
    pub value: u8,
    /// Speed byte. Not clamped.
    pub speed: u8,
    /// `OpenRGB` direction value.
    pub openrgb_direction: u32,
    /// `MODE_COLORS_*` value. Random is this equality, not the random flag.
    pub color_mode: u32,
    /// Brightness field, including 0 when the mode never set it.
    pub brightness: u8,
    /// Mode-specific colors. A length other than 2 leaves the second color black.
    pub colors: Vec<Rgb8>,
}

/// Rejected before a packet byte is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Color count is not the model `LED` count.
    ColorCount,
    /// Device information was not 32 reads.
    InfoLength,
    /// Mode-specific colors were indexed while the list was empty.
    EmptyModeColor,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ColorCount => "Corsair DRAM color update needs one color per LED",
            Self::InfoLength => "Corsair DRAM device information is 32 reads",
            Self::EmptyModeColor => "Corsair DRAM mode-specific update needs a color",
        })
    }
}

impl std::error::Error for PrepareError {}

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

/// Register `0x43` must be non-negative and one of three values.
#[must_use]
pub const fn identity_accepted(value: i32) -> bool {
    value >= 0 && (value == 0x1A || value == 0x1B || value == 0x1C)
}

/// Register `0x44` is compared without a sign check.
#[must_use]
pub const fn version_accepted(value: i32) -> bool {
    value == 0x01 || value == 0x03 || value == 0x04
}

/// `CRC-8/SMBUS`: polynomial `0x07`, initial `0x00`, no reflection, xor-out `0x00`.
#[must_use]
pub const fn crc8(data: &[u8]) -> u8 {
    let mut crc = 0_u8;
    let mut index = 0;
    while index < data.len() {
        crc ^= data[index];
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 0x80 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ 0x07
            };
            bit += 1;
        }
        index += 1;
    }
    crc
}

/// Model row for a product id.
///
/// The inner loop breaks on the first slot match. The outer loop does not, so
/// a later row can override. Product id 0 matches the unused zero slots and
/// ends on the last row that still has one.
#[must_use]
pub const fn device_index(pid: u16) -> usize {
    let mut found = 0;
    let mut row = 0;
    while row < DEVICES.len() {
        let mut slot = 0;
        while slot < MAX_PIDS {
            if DEVICES[row].pids[slot] == pid {
                found = row;
                break;
            }
            slot += 1;
        }
        row += 1;
    }
    found
}

/// Modes registered for a protocol. Direct is included only at protocol 4 or newer.
#[must_use]
pub fn modes(protocol: u8) -> Vec<&'static ModeSpec> {
    MODE_TABLE
        .iter()
        .filter(|mode| protocol >= mode.protocol_min)
        .collect()
}

/// CLI mode token.
#[must_use]
pub fn mode_from_token(token: &str) -> Option<&'static ModeSpec> {
    MODE_TABLE.iter().find(|mode| mode.token == token)
}

/// CLI direction token, mapped to the `OpenRGB` direction value.
#[must_use]
pub fn direction_from_token(token: &str) -> Option<u32> {
    match token {
        "left" => Some(DIRECTION_LEFT),
        "right" => Some(DIRECTION_RIGHT),
        "up" => Some(DIRECTION_UP),
        "down" => Some(DIRECTION_DOWN),
        "horizontal" => Some(DIRECTION_HORIZONTAL),
        "vertical" => Some(DIRECTION_VERTICAL),
        _ => None,
    }
}

/// `OpenRGB` direction to the Corsair byte. Unlisted values stay 0.
#[must_use]
pub const fn map_direction(direction: u32) -> u8 {
    match direction {
        DIRECTION_LEFT => WIRE_LEFT,
        DIRECTION_UP => WIRE_UP,
        DIRECTION_DOWN | DIRECTION_VERTICAL => WIRE_DOWN,
        DIRECTION_RIGHT | DIRECTION_HORIZONTAL => WIRE_RIGHT,
        _ => 0,
    }
}

/// `LED` label. The index is 0-based.
#[must_use]
pub fn led_name(index: usize) -> String {
    format!("Corsair DRAM LED {index}")
}

/// Native location string.
#[must_use]
pub fn location(bus_name: &str, address: u8) -> String {
    format!("I2C: {bus_name}, address 0x{address:02X}")
}

/// Registers read while loading device information.
#[must_use]
pub fn device_info_ops() -> Vec<BusOp> {
    let mut ops = vec![
        BusOp::WriteByte {
            register: REG_DEVICE_INFO,
            value: 0,
        },
        BusOp::WriteByte {
            register: REG_START,
            value: 0,
        },
    ];
    let mut index = 0;
    while index < INFO_LEN {
        ops.push(BusOp::ReadByte {
            register: REG_READ_DATA,
        });
        index += 1;
    }
    ops.push(BusOp::ReadByte {
        register: REG_CHECKSUM,
    });
    ops
}

/// Parse 32 device-info reads. The checksum compare does not stop parsing.
///
/// # Errors
///
/// Returns [`PrepareError::InfoLength`] when `reads` is not 32 values.
pub fn parse_device_info(reads: &[i32], checksum: i32) -> Result<DeviceInfo, PrepareError> {
    if reads.len() != INFO_LEN {
        return Err(PrepareError::InfoLength);
    }
    let mut bytes = [0_u8; INFO_LEN];
    let mut index = 0;
    while index < INFO_LEN {
        bytes[index] = stored_byte(reads[index]);
        index += 1;
    }
    let pid = u16::from_le_bytes([bytes[2], bytes[3]]);
    let firmware = format!(
        "{}.{}.{}",
        bytes[9],
        bytes[8],
        u16::from_le_bytes([bytes[10], bytes[11]])
    );
    Ok(DeviceInfo {
        vid: u16::from_le_bytes([bytes[0], bytes[1]]),
        pid,
        firmware,
        protocol: bytes[28],
        index: device_index(pid),
        crc_matches: crc8(&bytes) == stored_byte(checksum),
        bytes,
    })
}

/// Direct colors. Protocol below 4 returns before the color list is read.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when the protocol is at least 4 and
/// the color count is not the model `LED` count.
pub fn direct_colors(
    pid: u16,
    protocol: u8,
    colors: &[Rgb8],
    block1_result: i32,
) -> Result<DirectPlan, PrepareError> {
    if protocol < DIRECT_PROTOCOL {
        return Ok(DirectPlan {
            ignored: true,
            packet: Vec::new(),
            steps: Vec::new(),
        });
    }
    let device = &DEVICES[device_index(pid)];
    let count = usize::from(device.led_count);
    if colors.len() != count {
        return Err(PrepareError::ColorCount);
    }
    let packet = direct_packet(device, colors);
    let mut steps = Vec::new();
    push_direct(&packet, block1_result, &mut steps);
    Ok(DirectPlan {
        ignored: false,
        packet,
        steps,
    })
}

/// Non-direct color buffer. A short list returns before any byte is built.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when the color count is not the model
/// `LED` count. Negative `write_results` are counted and do not stop the loop.
pub fn effect_colors(
    pid: u16,
    colors: &[Rgb8],
    write_results: &[i32],
    checksum: i32,
    statuses: &[i32],
) -> Result<ColorPlan, PrepareError> {
    let device = &DEVICES[device_index(pid)];
    let count = usize::from(device.led_count);
    if colors.len() != count {
        return Err(PrepareError::ColorCount);
    }
    let payload = color_payload(device, colors);
    let crc = crc8(&payload);
    let failures_ignored = write_results
        .iter()
        .copied()
        .filter(|result| *result < 0)
        .count();
    let mut steps = Vec::new();
    push_binary(&payload, &mut steps);
    steps.push(BusOp::ReadByte {
        register: REG_CHECKSUM,
    });
    let applied = crc == stored_byte(checksum);
    let wait = if applied {
        steps.push(BusOp::WriteByte {
            register: REG_APPLY,
            value: ID_COLOR,
        });
        let wait = wait_ready(statuses);
        push_wait(wait.reads, &mut steps);
        wait
    } else {
        WaitReady {
            reads: 0,
            ready: false,
            sleeps: 0,
        }
    };
    Ok(ColorPlan {
        payload,
        crc,
        applied,
        failures_ignored,
        steps,
        wait,
    })
}

/// `SetEffect`. Direct returns before any write and does not sleep.
#[must_use]
pub fn set_effect(request: EffectRequest, checksum: i32, statuses: &[i32]) -> EffectPlan {
    if request.mode == MODE_DIRECT {
        return EffectPlan {
            direct: true,
            name_selected_direct: false,
            packet: None,
            applied: false,
            steps: Vec::new(),
            wait: WaitReady {
                reads: 0,
                ready: false,
                sleeps: 0,
            },
            delay_ms: 0,
        };
    }
    let random_byte = if request.random {
        EFFECT_RANDOM
    } else {
        EFFECT_CUSTOM
    };
    let packet = [
        request.mode,
        request.speed,
        random_byte,
        request.direction,
        request.color_1.r,
        request.color_1.g,
        request.color_1.b,
        request.brightness,
        request.color_2.r,
        request.color_2.g,
        request.color_2.b,
        request.brightness,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    let mut steps = Vec::new();
    push_binary(&packet, &mut steps);
    steps.push(BusOp::ReadByte {
        register: REG_CHECKSUM,
    });
    let applied = crc8(&packet) == stored_byte(checksum);
    let wait = if applied {
        steps.push(BusOp::WriteByte {
            register: REG_APPLY,
            value: ID_EFFECT,
        });
        let wait = wait_ready(statuses);
        push_wait(wait.reads, &mut steps);
        wait
    } else {
        WaitReady {
            reads: 0,
            ready: false,
            sleeps: 0,
        }
    };
    EffectPlan {
        direct: false,
        name_selected_direct: false,
        packet: Some(packet),
        applied,
        steps,
        wait,
        delay_ms: 0,
    }
}

/// `DeviceUpdateMode`. The 15 ms pause is recorded and not performed.
///
/// # Errors
///
/// Returns [`PrepareError::EmptyModeColor`] when the color mode is specific
/// and `colors` is empty. No effect byte is built.
pub fn update_mode(
    update: &ModeUpdate,
    checksum: i32,
    statuses: &[i32],
) -> Result<EffectPlan, PrepareError> {
    if update.color_mode == COLOR_SPECIFIC && update.colors.is_empty() {
        return Err(PrepareError::EmptyModeColor);
    }
    let (color_1, color_2) = mode_colors(update);
    let mut plan = set_effect(
        EffectRequest {
            mode: update.value,
            speed: update.speed,
            direction: map_direction(update.openrgb_direction),
            random: update.color_mode == COLOR_RANDOM,
            brightness: update.brightness,
            color_1,
            color_2,
        },
        checksum,
        statuses,
    );
    plan.name_selected_direct = update.name == "Direct";
    plan.delay_ms = UPDATE_MODE_DELAY_MS;
    Ok(plan)
}

/// Word fallback used when the first direct block returns negative.
#[must_use]
pub fn fallback_words(packet: &[u8]) -> Vec<WordWrite> {
    let mut words = Vec::new();
    let mut index = 0;
    while index < packet.len() {
        let mut register_0 = if index == 0 { 0x90 } else { 0xA0 };
        let mut register_1 = 0_u8;
        let mut word_0 = u16::from(packet[index]);
        index += 1;
        if index < packet.len() {
            word_0 |= u16::from(packet[index]) << 8;
            index += 1;
        }
        if index < packet.len() {
            register_1 = 0xA0 | (packet[index] >> 4);
            register_0 |= packet[index] & 0x0F;
            index += 1;
        }
        let mut word_1 = 0_u16;
        if index < packet.len() {
            word_1 = u16::from(packet[index]);
            index += 1;
        }
        if index < packet.len() {
            word_1 |= u16::from(packet[index]) << 8;
            index += 1;
        }
        words.push(WordWrite {
            register: register_0,
            value: word_0,
        });
        if register_1 > 0 {
            words.push(WordWrite {
                register: register_1,
                value: word_1,
            });
        }
    }
    words
}

/// Status poll. A negative read is not ready. Bit `0x08` set is not ready.
#[must_use]
pub fn wait_ready(statuses: &[i32]) -> WaitReady {
    let mut reads = 0_u8;
    let mut sleeps = 0_u8;
    while reads < WAIT_READY_TRIES {
        let Some(status) = statuses.get(usize::from(reads)) else {
            break;
        };
        reads += 1;
        if *status >= 0 && (*status & 0x08) == 0 {
            return WaitReady {
                reads,
                ready: true,
                sleeps,
            };
        }
        sleeps += 1;
    }
    WaitReady {
        reads,
        ready: false,
        sleeps,
    }
}

const fn stored_byte(value: i32) -> u8 {
    value.to_le_bytes()[0]
}

fn direct_packet(device: &Device, colors: &[Rgb8]) -> Vec<u8> {
    let count = usize::from(device.led_count);
    let mut packet = vec![0_u8; count * 3 + 2];
    packet[0] = device.led_count;
    let mut led = 0;
    while led < count {
        let color_index = if device.reverse { count - 1 - led } else { led };
        let color = colors[color_index];
        let offset = led * 3 + 1;
        packet[offset] = color.r;
        packet[offset + 1] = color.g;
        packet[offset + 2] = color.b;
        led += 1;
    }
    let crc = crc8(&packet[..packet.len() - 1]);
    let last = packet.len() - 1;
    packet[last] = crc;
    packet
}

fn push_direct(packet: &[u8], block1_result: i32, steps: &mut Vec<BusOp>) {
    let defined = if packet.len() > usize::from(BLOCK_LEN) {
        &packet[..usize::from(BLOCK_LEN)]
    } else {
        packet
    };
    steps.push(BusOp::WriteBlock {
        register: REG_BLOCK_1,
        requested_len: BLOCK_LEN,
        data: defined.to_vec(),
    });
    if block1_result >= 0 {
        if packet.len() > usize::from(BLOCK_LEN) {
            let rest = &packet[usize::from(BLOCK_LEN)..];
            steps.push(BusOp::WriteBlock {
                register: REG_BLOCK_2,
                requested_len: u8::try_from(rest.len()).unwrap_or(0),
                data: rest.to_vec(),
            });
        }
        return;
    }
    for word in fallback_words(packet) {
        steps.push(BusOp::WriteWord {
            register: word.register,
            value: word.value,
        });
    }
}

fn color_payload(device: &Device, colors: &[Rgb8]) -> Vec<u8> {
    let count = usize::from(device.led_count);
    let mut payload = vec![0_u8; count * 4];
    let mut led = 0;
    while led < count {
        let color_index = if device.reverse { count - 1 - led } else { led };
        let color = colors[color_index];
        let offset = led * 4;
        payload[offset] = color.r;
        payload[offset + 1] = color.g;
        payload[offset + 2] = color.b;
        payload[offset + 3] = 0xFF;
        led += 1;
    }
    payload
}

fn push_binary(payload: &[u8], steps: &mut Vec<BusOp>) {
    steps.push(BusOp::WriteByte {
        register: REG_RESET,
        value: 0,
    });
    steps.push(BusOp::WriteByte {
        register: REG_START,
        value: 0,
    });
    for byte in payload {
        steps.push(BusOp::WriteByte {
            register: REG_DATA,
            value: *byte,
        });
    }
}

fn push_wait(reads: u8, steps: &mut Vec<BusOp>) {
    let mut index = 0;
    while index < reads {
        steps.push(BusOp::ReadByte {
            register: REG_STATUS,
        });
        index += 1;
    }
}

fn mode_colors(update: &ModeUpdate) -> (Rgb8, Rgb8) {
    if update.color_mode != COLOR_SPECIFIC {
        return (Rgb8::BLACK, Rgb8::BLACK);
    }
    let color_1 = update.colors[0];
    let color_2 = if update.colors.len() == 2 {
        update.colors[1]
    } else {
        Rgb8::BLACK
    };
    (color_1, color_2)
}

#[cfg(test)]
mod tests {
    use super::{
        BusOp, COLOR_NONE, COLOR_RANDOM, COLOR_SPECIFIC, DESCRIPTION, DEVICE_TYPE, DEVICES,
        DIRECTION_DOWN, DIRECTION_LEFT, DIRECTION_VERTICAL, DRAM_SMBUS, EFFECT_CUSTOM,
        EFFECT_RANDOM, EffectRequest, FLAG_AUTOMATIC_SAVE, ID_COLOR, ID_EFFECT, INFO_LEN,
        MODE_DIRECT, MODE_STATIC, ModeUpdate, NUMBER_OF_MODES, PrepareError, REG_APPLY,
        REG_BLOCK_1, REG_BLOCK_2, REG_CHECKSUM, REG_DATA, REG_DEVICE_INFO, REG_READ_DATA,
        REG_RESET, REG_START, REG_STATUS, SCAN_ADDRESSES, UPDATE_MODE_DELAY_MS, VENDOR, VID,
        WIRE_DOWN, WIRE_HORIZONTAL, WIRE_LEFT, WIRE_RIGHT, WIRE_UP, WIRE_VERTICAL, ZONE_NAME,
        ZONE_TYPE, crc8, device_index, device_info_ops, direct_colors, dram_smbus, effect_colors,
        fallback_words, identity_accepted, led_name, location, map_direction, mode_from_token,
        modes, parse_device_info, set_effect, update_mode, version_accepted, wait_ready,
    };
    use openrustygb_domain::Rgb8;

    #[test]
    fn detection_matches_the_native_table() {
        assert_eq!(crc8(b"123456789"), 0xF4);
        assert!(dram_smbus(0x1022, 0x790B));
        assert!(dram_smbus(0x8086, 0x7F23));
        assert!(!dram_smbus(0, 0));
        assert!(!dram_smbus(0xFFFF, 0xFFFF));
        assert!(!dram_smbus(0x8086, 0));
        assert_eq!(DRAM_SMBUS.len(), 12);
        assert!(identity_accepted(0x1A));
        assert!(identity_accepted(0x1B));
        assert!(identity_accepted(0x1C));
        assert!(!identity_accepted(-1));
        assert!(!identity_accepted(0x1D));
        assert!(!identity_accepted(0x11A));
        assert!(version_accepted(0x01));
        assert!(version_accepted(0x03));
        assert!(version_accepted(0x04));
        assert!(!version_accepted(-1));
        assert!(!version_accepted(0x02));
        assert!(!version_accepted(0x101));
        assert_eq!(SCAN_ADDRESSES[0], 0x58);
        assert_eq!(SCAN_ADDRESSES[7], 0x5F);
        assert_eq!(SCAN_ADDRESSES[8], 0x18);
        assert_eq!(*SCAN_ADDRESSES.last().unwrap(), 0x1F);
        assert_eq!(DEVICES.len(), 9);
        assert_eq!(device_index(0x0100), 0);
        assert_eq!(device_index(0x0201), 1);
        assert_eq!(device_index(0x0810), 5);
        assert_eq!(device_index(0x0911), 6);
        assert_eq!(device_index(0xFFFF), 0);
        assert_eq!(device_index(0), 8);
        assert_eq!(DEVICES[8].name, "Corsair Vengeance RGB RS DDR5");
        assert_eq!(DEVICES[1].led_count, 12);
        assert!(DEVICES[1].reverse);
        assert_eq!(DEVICES[3].led_count, 6);
        assert!(!DEVICES[3].reverse);
        assert_eq!(VENDOR, "Corsair");
        assert_eq!(DESCRIPTION, "Corsair DRAM RGB Device");
        assert_eq!(ZONE_NAME, "Corsair DRAM");
        assert_eq!(DEVICE_TYPE, 1);
        assert_eq!(ZONE_TYPE, 1);
        assert_eq!(led_name(0), "Corsair DRAM LED 0");
        assert_eq!(
            location("SMBus PIIX4", 0x58),
            "I2C: SMBus PIIX4, address 0x58"
        );
        assert_eq!(modes(3).len(), 10);
        assert_eq!(modes(4).len(), 11);
        assert_eq!(modes(4)[0].name, "Direct");
        assert_eq!(modes(4)[0].value, MODE_DIRECT);
        assert_eq!(modes(4)[0].flags & FLAG_AUTOMATIC_SAVE, 0);
        assert!(
            modes(3)
                .iter()
                .all(|mode| mode.flags & FLAG_AUTOMATIC_SAVE != 0)
        );
        assert_eq!(NUMBER_OF_MODES, 10);
        assert!(modes(4).iter().all(|mode| mode.value != 0x02));
        assert_eq!(mode_from_token("rainbow").unwrap().brightness, 0);
        assert_eq!(
            mode_from_token("rainbow").unwrap().direction,
            DIRECTION_LEFT
        );
        assert_eq!(
            mode_from_token("rainbow-wave").unwrap().direction,
            DIRECTION_DOWN
        );
        assert_eq!(
            mode_from_token("visor").unwrap().direction,
            DIRECTION_VERTICAL
        );
        assert!(mode_from_token("missing").is_none());
        let ops = device_info_ops();
        assert_eq!(ops.len(), 35);
        assert_eq!(
            ops[0],
            BusOp::WriteByte {
                register: REG_DEVICE_INFO,
                value: 0
            }
        );
        assert_eq!(
            ops[1],
            BusOp::WriteByte {
                register: REG_START,
                value: 0
            }
        );
        assert_eq!(
            ops[2],
            BusOp::ReadByte {
                register: REG_READ_DATA
            }
        );
        assert_eq!(
            ops[34],
            BusOp::ReadByte {
                register: REG_CHECKSUM
            }
        );
    }

    #[test]
    fn packets_keep_the_native_byte_order() {
        let ten: Vec<_> = (0..10).map(|index| Rgb8::new(index, 0, 0)).collect();
        let exact = direct_colors(0x0100, 4, &ten, 0).unwrap();
        assert!(!exact.ignored);
        assert_eq!(exact.packet.len(), 32);
        assert_eq!(exact.packet[0], 10);
        assert_eq!(exact.packet[1], 0);
        assert_eq!(exact.packet[1 + 9 * 3], 9);
        assert_eq!(exact.packet[31], crc8(&exact.packet[..31]));
        assert_eq!(exact.steps.len(), 1);
        assert_eq!(
            exact.steps[0],
            BusOp::WriteBlock {
                register: REG_BLOCK_1,
                requested_len: 32,
                data: exact.packet.clone()
            }
        );

        let mut twelve = vec![Rgb8::BLACK; 12];
        twelve[0] = Rgb8::new(0x11, 0x22, 0x33);
        twelve[11] = Rgb8::new(0xAA, 0xBB, 0xCC);
        let reversed = direct_colors(0x0200, 4, &twelve, 0).unwrap();
        assert_eq!(reversed.packet.len(), 38);
        assert_eq!(reversed.packet[0], 12);
        assert_eq!(&reversed.packet[1..4], &[0xAA, 0xBB, 0xCC]);
        assert_eq!(&reversed.packet[34..37], &[0x11, 0x22, 0x33]);
        assert_eq!(reversed.packet[37], crc8(&reversed.packet[..37]));
        assert_eq!(reversed.steps.len(), 2);
        match &reversed.steps[1] {
            BusOp::WriteBlock {
                register,
                requested_len,
                data,
            } => {
                assert_eq!(*register, REG_BLOCK_2);
                assert_eq!(*requested_len, 6);
                assert_eq!(data.len(), 6);
            }
            other => panic!("second block missing: {other:?}"),
        }

        let six = vec![Rgb8::new(1, 2, 3); 6];
        let short = direct_colors(0x0400, 4, &six, 0).unwrap();
        assert_eq!(short.packet.len(), 20);
        assert_eq!(short.packet[0], 6);
        assert_eq!(short.steps.len(), 1);
        match &short.steps[0] {
            BusOp::WriteBlock {
                requested_len,
                data,
                ..
            } => {
                assert_eq!(*requested_len, 32);
                assert_eq!(data.len(), 20);
            }
            other => panic!("short block missing: {other:?}"),
        }
    }

    #[test]
    fn word_fallback_and_effect_layout() {
        let words = fallback_words(&[0x12, 0x34]);
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].register, 0x90);
        assert_eq!(words[0].value, 0x3412);
        let three = fallback_words(&[0x12, 0x34, 0xAB]);
        assert_eq!(three.len(), 2);
        assert_eq!(three[0].register, 0x9B);
        assert_eq!(three[0].value, 0x3412);
        assert_eq!(three[1].register, 0xAA);
        assert_eq!(three[1].value, 0);
        let seven = fallback_words(&[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07]);
        assert_eq!(seven.len(), 3);
        assert_eq!(seven[0].register, 0x93);
        assert_eq!(seven[0].value, 0x0201);
        assert_eq!(seven[1].register, 0xA0);
        assert_eq!(seven[1].value, 0x0504);
        assert_eq!(seven[2].register, 0xA0);
        assert_eq!(seven[2].value, 0x0706);

        let wave = update_mode(
            &ModeUpdate {
                name: "Color Wave",
                value: 0x04,
                speed: 9,
                openrgb_direction: DIRECTION_VERTICAL,
                color_mode: COLOR_SPECIFIC,
                brightness: 0x40,
                colors: vec![Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6), Rgb8::new(7, 8, 9)],
            },
            -1,
            &[],
        )
        .unwrap();
        let packet = wave.packet.unwrap();
        assert_eq!(packet[0], 0x04);
        assert_eq!(packet[1], 9);
        assert_eq!(packet[2], EFFECT_CUSTOM);
        assert_eq!(packet[3], WIRE_VERTICAL);
        assert_eq!(&packet[4..8], &[1, 2, 3, 0x40]);
        assert_eq!(&packet[8..12], &[0, 0, 0, 0x40]);
        assert_eq!(&packet[12..], &[0; 8]);
        assert_eq!(wave.delay_ms, UPDATE_MODE_DELAY_MS);
        assert_eq!(WIRE_VERTICAL, WIRE_DOWN);
        assert_eq!(WIRE_HORIZONTAL, WIRE_RIGHT);
        assert_eq!(map_direction(DIRECTION_LEFT), WIRE_LEFT);
        assert_eq!(map_direction(DIRECTION_DOWN), WIRE_DOWN);
        assert_eq!(map_direction(6), 0);
        assert_eq!(map_direction(0), WIRE_LEFT);

        let random = update_mode(
            &ModeUpdate {
                name: "Rainbow",
                value: 0x08,
                speed: 0,
                openrgb_direction: DIRECTION_LEFT,
                color_mode: COLOR_RANDOM,
                brightness: 0,
                colors: vec![Rgb8::new(9, 9, 9)],
            },
            -1,
            &[],
        )
        .unwrap();
        let rainbow = random.packet.unwrap();
        assert_eq!(rainbow[2], EFFECT_RANDOM);
        assert_eq!(rainbow[3], WIRE_LEFT);
        assert_eq!(rainbow[7], 0);
        assert_eq!(&rainbow[4..7], &[0, 0, 0]);
        assert_eq!(&rainbow[8..11], &[0, 0, 0]);
    }

    #[test]
    fn bad_input_and_failed_transfers_do_not_pretend_to_finish() {
        let ignored = direct_colors(0x0100, 3, &[], 0).unwrap();
        assert!(ignored.ignored);
        assert!(ignored.packet.is_empty());
        assert!(ignored.steps.is_empty());
        let error = direct_colors(0x0100, 4, &[Rgb8::new(1, 2, 3)], 0).unwrap_err();
        assert_eq!(error, PrepareError::ColorCount);

        let mut reads = [0_i32; INFO_LEN];
        reads[0] = 0x1C;
        reads[1] = 0x1B;
        reads[2] = 0x00;
        reads[3] = 0x02;
        reads[4] = -1;
        reads[5] = 0x11A;
        reads[8] = 2;
        reads[9] = 10;
        reads[10] = 3;
        reads[11] = 1;
        reads[28] = 4;
        assert_eq!(
            parse_device_info(&reads[..31], 0).unwrap_err(),
            PrepareError::InfoLength
        );
        let mismatched = parse_device_info(&reads, -1).unwrap();
        assert_eq!(mismatched.vid, VID);
        assert_eq!(mismatched.pid, 0x0200);
        assert_eq!(mismatched.firmware, "10.2.259");
        assert_eq!(mismatched.protocol, 4);
        assert_eq!(mismatched.index, 1);
        assert_eq!(mismatched.bytes[4], 0xFF);
        assert_eq!(mismatched.bytes[5], 0x1A);
        assert!(!mismatched.crc_matches);
        let matched = parse_device_info(&reads, i32::from(crc8(&mismatched.bytes))).unwrap();
        assert!(matched.crc_matches);
        assert_eq!(matched.index, 1);
    }

    #[test]
    fn failed_byte_writes_still_finish_the_color_buffer() {
        let colors = vec![Rgb8::new(1, 2, 3); 6];
        let built = effect_colors(0x0400, &colors, &[-1], -1, &[]).unwrap();
        assert!(!built.applied);
        assert_eq!(built.failures_ignored, 1);
        assert_eq!(built.payload.len(), 24);
        assert_eq!(built.payload[3], 0xFF);
        let data_writes = built
            .steps
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    BusOp::WriteByte {
                        register: REG_DATA,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(data_writes, 24);
        assert_eq!(
            built.steps[0],
            BusOp::WriteByte {
                register: REG_RESET,
                value: 0
            }
        );
        assert!(built.steps.iter().all(|op| !matches!(
            op,
            BusOp::WriteByte {
                register: REG_APPLY,
                ..
            }
        )));
        assert_eq!(
            *built.steps.last().unwrap(),
            BusOp::ReadByte {
                register: REG_CHECKSUM
            }
        );

        let applied =
            effect_colors(0x0400, &colors, &[-1, 0, -5], i32::from(built.crc), &[0]).unwrap();
        assert!(applied.applied);
        assert_eq!(applied.failures_ignored, 2);
        assert_eq!(data_writes, applied.payload.len());
        assert!(applied.steps.iter().any(|op| {
            matches!(
                op,
                BusOp::WriteByte {
                    register: REG_APPLY,
                    value: ID_COLOR
                }
            )
        }));
        assert!(applied.wait.ready);
        assert_eq!(applied.wait.reads, 1);
        assert_eq!(applied.wait.sleeps, 0);

        let mut dominator = vec![Rgb8::BLACK; 12];
        dominator[0] = Rgb8::new(9, 8, 7);
        dominator[11] = Rgb8::new(1, 2, 3);
        let reversed = effect_colors(0x0200, &dominator, &[], 1, &[]).unwrap();
        assert_eq!(&reversed.payload[..4], &[1, 2, 3, 0xFF]);
        assert_eq!(&reversed.payload[44..48], &[9, 8, 7, 0xFF]);
    }

    #[test]
    fn negative_block_and_effect_checksum_change_the_script() {
        let mut dominator = vec![Rgb8::BLACK; 12];
        dominator[0] = Rgb8::new(9, 8, 7);
        dominator[11] = Rgb8::new(1, 2, 3);
        let failed = direct_colors(0x0200, 4, &dominator, -1).unwrap();
        assert!(failed.steps.iter().all(|op| !matches!(
            op,
            BusOp::WriteBlock {
                register: REG_BLOCK_2,
                ..
            }
        )));
        assert_eq!(
            failed.steps[0],
            BusOp::WriteBlock {
                register: REG_BLOCK_1,
                requested_len: 32,
                data: failed.packet[..32].to_vec()
            }
        );
        assert_eq!(failed.steps.len(), 17);
        assert!(matches!(failed.steps[1], BusOp::WriteWord { .. }));
    }

    #[test]
    fn direct_mode_writes_nothing_and_effect_overwrites_the_name() {
        let empty = update_mode(
            &ModeUpdate {
                name: "Color Shift",
                value: 0x00,
                speed: 0,
                openrgb_direction: DIRECTION_DOWN,
                color_mode: COLOR_SPECIFIC,
                brightness: 255,
                colors: Vec::new(),
            },
            0,
            &[],
        )
        .unwrap_err();
        assert_eq!(empty, PrepareError::EmptyModeColor);

        let direct = set_effect(
            EffectRequest {
                mode: MODE_DIRECT,
                speed: 1,
                direction: 1,
                random: false,
                brightness: 1,
                color_1: Rgb8::new(1, 1, 1),
                color_2: Rgb8::BLACK,
            },
            0,
            &[0],
        );
        assert!(direct.direct);
        assert!(direct.packet.is_none());
        assert!(direct.steps.is_empty());
        assert_eq!(direct.delay_ms, 0);

        let overwritten = update_mode(
            &ModeUpdate {
                name: "Direct",
                value: MODE_STATIC,
                speed: 0,
                openrgb_direction: 9,
                color_mode: COLOR_NONE,
                brightness: 0,
                colors: Vec::new(),
            },
            -1,
            &[],
        )
        .unwrap();
        assert!(overwritten.name_selected_direct);
        assert!(!overwritten.direct);
        assert_eq!(overwritten.packet.unwrap()[3], 0);
        assert_eq!(overwritten.delay_ms, UPDATE_MODE_DELAY_MS);
    }

    #[test]
    fn status_poll_and_effect_checksum_gate_the_apply() {
        let busy = wait_ready(&[-1, 0x08, 0]);
        assert!(busy.ready);
        assert_eq!(busy.reads, 3);
        assert_eq!(busy.sleeps, 2);
        let stuck = wait_ready(&[0x08, 0x0F, 0x18, 0x08, 0x08]);
        assert!(!stuck.ready);
        assert_eq!(stuck.reads, 5);
        assert_eq!(stuck.sleeps, 5);
        let wide = wait_ready(&[0x100]);
        assert!(wide.ready);
        assert_eq!(wide.sleeps, 0);
        let busy_high = wait_ready(&[0x108]);
        assert!(!busy_high.ready);
        let negative_idle_byte = wait_ready(&[-9]);
        assert!(!negative_idle_byte.ready);
        assert_eq!(negative_idle_byte.sleeps, 1);

        let request = EffectRequest {
            mode: MODE_STATIC,
            speed: 0,
            direction: WIRE_UP,
            random: true,
            brightness: 7,
            color_1: Rgb8::new(1, 0, 0),
            color_2: Rgb8::BLACK,
        };
        let preview = set_effect(request, -1, &[]);
        let body = preview.packet.unwrap();
        assert_eq!(body[2], EFFECT_RANDOM);
        assert!(!preview.applied);
        let effect = set_effect(request, i32::from(crc8(&body)), &[-1, 0x08, 0]);
        assert!(effect.applied);
        assert!(effect.steps.iter().any(|op| {
            matches!(
                op,
                BusOp::WriteByte {
                    register: REG_APPLY,
                    value: ID_EFFECT
                }
            )
        }));
        assert!(effect.wait.ready);
        assert_eq!(effect.wait.reads, 3);
        assert_eq!(effect.wait.sleeps, 2);
        let skipped = set_effect(request, i32::from(crc8(&body).wrapping_add(1)), &[0]);
        assert!(!skipped.applied);
        assert_eq!(skipped.wait.reads, 0);
        assert!(skipped.steps.iter().all(|op| !matches!(
            op,
            BusOp::WriteByte {
                register: REG_APPLY,
                ..
            } | BusOp::ReadByte {
                register: REG_STATUS
            }
        )));
    }
}
