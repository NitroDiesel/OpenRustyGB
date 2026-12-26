//! MSI `GPU` V1 and V2 (native `MSIGPUController`).
//!
//! Both protocols use address `0x68` and MSI subsystem vendor `1462`. V1
//! accepts an NVIDIA bus only when the `I2C` port is 1, and an AMD bus only
//! when its name has an AMD `GPU` prefix. V2 has the NVIDIA port check and
//! no AMD prefix check. The probe does not apply either check. This crate
//! does not sleep and does not open a bus.

#![forbid(unsafe_code)]

mod cards;

pub use cards::CARDS;

use std::fmt;

use openrustygb_domain::Rgb8;

/// NVIDIA vendor.
pub const NVIDIA_VENDOR: u16 = 0x10DE;
/// AMD `GPU` vendor.
pub const AMD_VENDOR: u16 = 0x1002;
/// MSI subsystem vendor.
pub const MSI_SUBVENDOR: u16 = 0x1462;
/// Detector address for both protocols.
pub const ADDRESS: u8 = 0x68;

/// Vendor string.
pub const VENDOR: &str = "MSI";
/// V2 description. V1 uses the PCI card name.
pub const DESCRIPTION_V2: &str = "MSI GPU V2 Device";
/// `DEVICE_TYPE_GPU`.
pub const DEVICE_TYPE: i32 = 2;
/// Zone name.
pub const ZONE_NAME: &str = "GPU";
/// `ZONE_TYPE_SINGLE`.
pub const ZONE_TYPE: u32 = 0;

/// V1 LED update is skipped unless more than this many milliseconds have passed.
pub const V1_RATE_MS: u64 = 33;
/// Pause after every V2 register or block write. This crate does not wait.
pub const V2_GAP_MS: u64 = 20;

/// Brightness multiplier. The product is stored as its low byte.
pub const BRIGHTNESS_MULTI: u32 = 20;
/// V1 brightness minimum.
pub const V1_BRIGHTNESS_MIN: u8 = 0;
/// V2 brightness minimum.
pub const V2_BRIGHTNESS_MIN: u8 = 1;
/// Shared brightness maximum and default.
pub const BRIGHTNESS_MAX: u8 = 5;

/// Speed index 0 writes `0x04`. Index 2 writes `0x01`.
pub const SPEED_WIRE: [u8; 3] = [0x04, 0x02, 0x01];

/// V1 unknown register.
pub const V1_REG_UNKNOWN: u8 = 0x26;
/// Shared brightness register.
pub const REG_BRIGHTNESS: u8 = 0x36;
/// Shared speed register.
pub const REG_SPEED: u8 = 0x38;
/// Shared mode register.
pub const REG_MODE: u8 = 0x22;
/// Shared save register. V1 writes 1 and V2 writes 0.
pub const REG_SAVE: u8 = 0x3F;
/// V1 direct red.
pub const V1_REG_R1: u8 = 0x30;
/// V1 second red.
pub const V1_REG_R2: u8 = 0x27;
/// V1 third red.
pub const V1_REG_R3: u8 = 0x2A;
/// V2 unknown register.
pub const V2_REG_UNKNOWN: u8 = 0x2E;
/// V2 direction and programming register.
pub const V2_REG_CONTROL: u8 = 0x46;
/// V2 first color block. The bytes are blue, green, red.
pub const V2_REG_BLOCK1: u8 = 0x27;
/// V2 second color block.
pub const V2_REG_BLOCK2: u8 = 0x28;
/// V2 third color block.
pub const V2_REG_BLOCK3: u8 = 0x29;
/// V2 per-LED red, written as a byte rather than a block.
pub const V2_REG_R1: u8 = 0x30;

/// Right. Combined with non-RGB it stays `0x01` because right is zero.
pub const CONTROL_RIGHT: u8 = 0x00;
/// Left.
pub const CONTROL_LEFT: u8 = 0x02;
/// Programming colors.
pub const CONTROL_NON_RGB: u8 = 0x01;
/// Idle mode written before the final mode.
pub const MODE_IDLE: u8 = 0x1C;

/// V1 and V2 off.
pub const MODE_OFF: u8 = 0x01;
/// V1 and V2 static. V2 calls this Direct.
pub const MODE_STATIC: u8 = 0x13;
/// Rainbow. V2 Wave uses this value too.
pub const MODE_RAINBOW: u8 = 0x08;
/// V1 fade-in. The LED update writes colors 2 and 3 only.
pub const MODE_FADEIN: u8 = 0x14;
/// V2 magic. Color Cycle uses this value with the specific-color flag.
pub const MODE_MAGIC: u8 = 0x07;
/// V1 rhythm. V2 rhythm is `0x0C`.
pub const MODE_RHYTHM_V1: u8 = 0x0B;
/// V2 rhythm.
pub const MODE_RHYTHM_V2: u8 = 0x0C;
/// V2 breathing.
pub const MODE_BREATHING: u8 = 0x04;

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
/// `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_BRIGHTNESS: u32 = 1 << 4;
/// `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_SPECIFIC: u32 = 1 << 6;
/// `MODE_FLAG_HAS_RANDOM_COLOR`.
pub const FLAG_RANDOM: u32 = 1 << 7;
/// `MODE_FLAG_MANUAL_SAVE`.
pub const FLAG_MANUAL_SAVE: u32 = 1 << 8;

/// `MODE_DIRECTION_LEFT`. An unset direction is also 0, so it selects left.
pub const DIRECTION_LEFT: u32 = 0;
/// `MODE_DIRECTION_RIGHT`.
pub const DIRECTION_RIGHT: u32 = 1;

/// AMD `GPU` `I2C` bus prefixes. The match is a case-sensitive prefix.
pub const AMD_BUS_PREFIXES: [&str; 3] = [
    "AMD ADL",
    "AMDGPU DM i2c OEM bus",
    "AMDGPU i2c bit bus OEM 0x97",
];

/// V2 cards that do not register Stack or Rhythm.
pub const V2_NO_STACK: [(u16, u16); 6] = [
    (0x2805, 0x5171),
    (0x2783, 0x513F),
    (0x2705, 0x5139),
    (0x2702, 0x5111),
    (0x2704, 0x511A),
    (0x2702, 0x511A),
];

/// Which detector file produced the row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    /// `MSIGPUController`.
    V1,
    /// `MSIGPUv2Controller`.
    V2,
}

/// One PCI row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciCard {
    /// Detector name.
    pub name: &'static str,
    /// PCI vendor.
    pub vendor: u16,
    /// PCI device.
    pub device: u16,
    /// PCI subsystem device. The subsystem vendor is always MSI.
    pub subdevice: u16,
    /// V1 or V2.
    pub protocol: Protocol,
}

/// UI mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// CLI token.
    pub token: &'static str,
    /// UI name.
    pub name: &'static str,
    /// Wire mode.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// Default color mode.
    pub color_mode: u32,
    /// Speed minimum.
    pub speed_min: u8,
    /// Speed default.
    pub speed: u8,
    /// Speed maximum.
    pub speed_max: u8,
    /// Brightness minimum.
    pub brightness_min: u8,
    /// Brightness default.
    pub brightness: u8,
    /// Brightness maximum.
    pub brightness_max: u8,
    /// Minimum colors.
    pub colors_min: u8,
    /// Maximum colors.
    pub colors_max: u8,
    /// True for V2 Stack and Rhythm.
    pub stack_only: bool,
    /// Protocol.
    pub protocol: Protocol,
}

/// One recorded transfer or pause.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BusOp {
    /// `i2c_smbus_write_byte_data`.
    WriteByte {
        /// Register.
        register: u8,
        /// Data.
        value: u8,
    },
    /// `i2c_smbus_write_i2c_block_data`. Three bytes, blue then green then red.
    WriteBlock {
        /// Register.
        register: u8,
        /// Blue, green, red.
        data: [u8; 3],
    },
    /// Native pause. This crate does not wait.
    Delay {
        /// Milliseconds.
        ms: u64,
    },
}

/// Rejected before a register byte is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Speed index is outside 0 through 2.
    Speed,
    /// The color list is shorter than the mode indexes.
    ColorCount,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Speed => "MSI GPU speed index is outside 0 through 2",
            Self::ColorCount => "MSI GPU update needs more colors",
        })
    }
}

impl std::error::Error for PrepareError {}

macro_rules! mode {
    ($token:literal, $name:literal, $value:expr, $flags:expr, $color:expr, $smin:expr, $speed:expr, $smax:expr, $bmin:expr, $cmin:expr, $cmax:expr, $stack:expr, $protocol:expr) => {
        ModeSpec {
            token: $token,
            name: $name,
            value: $value,
            flags: $flags,
            color_mode: $color,
            speed_min: $smin,
            speed: $speed,
            speed_max: $smax,
            brightness_min: $bmin,
            brightness: BRIGHTNESS_MAX,
            brightness_max: BRIGHTNESS_MAX,
            colors_min: $cmin,
            colors_max: $cmax,
            stack_only: $stack,
            protocol: $protocol,
        }
    };
}

const SPEED_BRIGHT_SAVE: u32 = FLAG_SPEED | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE;
const PER_LED: u32 = SPEED_BRIGHT_SAVE | FLAG_PER_LED;

/// V1 modes, in registration order. Off is last and has no brightness flag.
pub const V1_MODES: [ModeSpec; 20] = [
    mode!(
        "direct",
        "Direct",
        MODE_STATIC,
        FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE,
        COLOR_PER_LED,
        0,
        0,
        0,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "rainbow",
        "Rainbow",
        MODE_RAINBOW,
        SPEED_BRIGHT_SAVE,
        COLOR_NONE,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "raindrop",
        "Raindrop",
        0x1A,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "magic",
        "Magic",
        MODE_MAGIC,
        SPEED_BRIGHT_SAVE,
        COLOR_NONE,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "patrolling",
        "Patrolling",
        0x05,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "streaming",
        "Streaming",
        0x06,
        SPEED_BRIGHT_SAVE,
        COLOR_NONE,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "lightning",
        "Lightning",
        0x15,
        SPEED_BRIGHT_SAVE,
        COLOR_NONE,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "wave",
        "Wave",
        0x1F,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "meteor",
        "Meteor",
        0x16,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "stack",
        "Stack",
        0x0D,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "rhythm",
        "Rhythm",
        MODE_RHYTHM_V1,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "flowing",
        "Flowing",
        0x09,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "whirling",
        "Whirling",
        0x0F,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "twisting",
        "Twisting",
        0x11,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "laminating",
        "Laminating",
        0x1D,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "fadein",
        "Fadein",
        MODE_FADEIN,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "breathing",
        "Breathing",
        MODE_BREATHING,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "flashing",
        "Flashing",
        0x02,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "doubleflashing",
        "Doubleflashing",
        0x03,
        PER_LED,
        COLOR_PER_LED,
        0,
        0,
        2,
        V1_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V1
    ),
    mode!(
        "off",
        "Off",
        MODE_OFF,
        FLAG_MANUAL_SAVE,
        COLOR_NONE,
        0,
        0,
        0,
        0,
        0,
        0,
        false,
        Protocol::V1
    ),
];

/// V2 modes. Stack and Rhythm are omitted for six PCI ids.
pub const V2_MODES: [ModeSpec; 18] = [
    mode!(
        "off",
        "Off",
        MODE_OFF,
        FLAG_MANUAL_SAVE,
        COLOR_NONE,
        0,
        0,
        0,
        0,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "direct",
        "Direct",
        MODE_STATIC,
        FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE,
        COLOR_PER_LED,
        0,
        0,
        0,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "rainbow-wave",
        "Rainbow Wave",
        MODE_RAINBOW,
        SPEED_BRIGHT_SAVE | FLAG_DIRECTION_LR | FLAG_RANDOM,
        COLOR_RANDOM,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "magic",
        "Magic",
        MODE_MAGIC,
        SPEED_BRIGHT_SAVE | FLAG_RANDOM,
        COLOR_RANDOM,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "color-cycle",
        "Color Cycle",
        MODE_MAGIC,
        SPEED_BRIGHT_SAVE | FLAG_SPECIFIC,
        COLOR_SPECIFIC,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        1,
        3,
        false,
        Protocol::V2
    ),
    mode!(
        "patrolling",
        "Patrolling",
        0x05,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "streaming",
        "Streaming",
        0x06,
        SPEED_BRIGHT_SAVE | FLAG_RANDOM,
        COLOR_RANDOM,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "lightning",
        "Lightning",
        0x15,
        SPEED_BRIGHT_SAVE | FLAG_RANDOM,
        COLOR_RANDOM,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "wave",
        "Wave",
        MODE_RAINBOW,
        SPEED_BRIGHT_SAVE | FLAG_SPECIFIC | FLAG_DIRECTION_LR,
        COLOR_SPECIFIC,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        1,
        3,
        false,
        Protocol::V2
    ),
    mode!(
        "meteor",
        "Meteor",
        0x16,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "stack",
        "Stack",
        0x0D,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        true,
        Protocol::V2
    ),
    mode!(
        "rhythm",
        "Rhythm",
        MODE_RHYTHM_V2,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        true,
        Protocol::V2
    ),
    mode!(
        "flowing",
        "Flowing",
        0x09,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "whirling",
        "Whirling",
        0x0F,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "fade-in",
        "Fade In",
        MODE_FADEIN,
        SPEED_BRIGHT_SAVE | FLAG_SPECIFIC,
        COLOR_SPECIFIC,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        1,
        2,
        false,
        Protocol::V2
    ),
    mode!(
        "breathing",
        "Breathing",
        MODE_BREATHING,
        SPEED_BRIGHT_SAVE | FLAG_SPECIFIC,
        COLOR_SPECIFIC,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        1,
        2,
        false,
        Protocol::V2
    ),
    mode!(
        "flashing",
        "Flashing",
        0x02,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
    mode!(
        "double-flashing",
        "Double Flashing",
        0x03,
        PER_LED,
        COLOR_PER_LED,
        0,
        1,
        2,
        V2_BRIGHTNESS_MIN,
        0,
        0,
        false,
        Protocol::V2
    ),
];

/// PCI match. The subsystem vendor must be MSI. The first row wins.
#[must_use]
pub fn match_pci(
    vendor: u16,
    device: u16,
    subvendor: u16,
    subdevice: u16,
) -> Option<&'static PciCard> {
    if subvendor != MSI_SUBVENDOR {
        return None;
    }
    CARDS
        .iter()
        .find(|card| card.vendor == vendor && card.device == device && card.subdevice == subdevice)
}

/// Case-sensitive AMD `GPU` bus prefix.
#[must_use]
pub fn amd_bus(name: &str) -> bool {
    AMD_BUS_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// V1 runtime gate. NVIDIA requires port 1. AMD requires the bus prefix.
#[must_use]
pub const fn v1_runtime_allowed(vendor: u16, port_id: i32, amd_prefix: bool) -> bool {
    (vendor != NVIDIA_VENDOR || port_id == 1) && (vendor != AMD_VENDOR || amd_prefix)
}

/// V2 runtime gate. NVIDIA requires port 1. There is no AMD prefix check.
#[must_use]
pub const fn v2_runtime_allowed(vendor: u16, port_id: i32) -> bool {
    vendor != NVIDIA_VENDOR || port_id == 1
}

/// Stack and Rhythm are present unless the PCI id is one of the six omissions.
#[must_use]
pub fn v2_has_stack(device: u16, subdevice: u16) -> bool {
    !V2_NO_STACK.contains(&(device, subdevice))
}

/// Modes for a protocol. V2 can omit Stack and Rhythm.
#[must_use]
pub fn modes(protocol: Protocol, has_stack: bool) -> Vec<&'static ModeSpec> {
    let table: &[ModeSpec] = match protocol {
        Protocol::V1 => &V1_MODES,
        Protocol::V2 => &V2_MODES,
    };
    table
        .iter()
        .filter(|mode| has_stack || !mode.stack_only)
        .collect()
}

/// CLI token within one protocol.
#[must_use]
pub fn mode_from_token(protocol: Protocol, token: &str) -> Option<&'static ModeSpec> {
    modes(protocol, true)
        .into_iter()
        .find(|mode| mode.token == token)
}

/// Native location string.
#[must_use]
pub fn location(bus_name: &str, address: u8) -> String {
    format!("I2C: {bus_name}, address 0x{address:02X}")
}

/// V1 description is the detector name.
#[must_use]
pub fn v1_description(name: &str) -> &str {
    name
}

/// Brightness times 20, low byte only.
#[must_use]
pub const fn brightness_wire(brightness: u32) -> u8 {
    brightness.wrapping_mul(BRIGHTNESS_MULTI).to_le_bytes()[0]
}

/// Speed wire byte. An index outside the table is rejected.
///
/// # Errors
///
/// Returns [`PrepareError::Speed`] when `index` is greater than 2.
pub fn speed_wire(index: u8) -> Result<u8, PrepareError> {
    SPEED_WIRE
        .get(usize::from(index))
        .copied()
        .ok_or(PrepareError::Speed)
}

/// UI speed index for a wire byte. An unknown byte is 0.
#[must_use]
pub fn speed_index(byte: u8) -> u8 {
    match SPEED_WIRE.iter().position(|value| *value == byte) {
        Some(index) => low_u8(index),
        None => 0,
    }
}

/// Mode index from a register read. The read keeps its low byte. No match stays 0.
#[must_use]
pub fn mode_index(values: &[u8], read: i32) -> usize {
    let byte = read.to_le_bytes()[0];
    values.iter().position(|value| *value == byte).unwrap_or(0)
}

/// Brightness read divided by 20. The register value is the low byte of the read.
#[must_use]
pub fn brightness_index(read: i32) -> u32 {
    u32::from(read.to_le_bytes()[0]) / BRIGHTNESS_MULTI
}

/// V1 LED update. Elapsed time of 33 ms or less writes nothing.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before any byte when Fadein has fewer
/// than three colors, or any other mode has no color.
pub fn v1_leds(mode: u8, colors: &[Rgb8], elapsed_ms: u64) -> Result<Vec<BusOp>, PrepareError> {
    if elapsed_ms <= V1_RATE_MS {
        return Ok(Vec::new());
    }
    if mode == MODE_FADEIN {
        if colors.len() < 3 {
            return Err(PrepareError::ColorCount);
        }
    } else if colors.is_empty() {
        return Err(PrepareError::ColorCount);
    }
    let mut steps = vec![BusOp::WriteByte {
        register: V1_REG_UNKNOWN,
        value: 0,
    }];
    if mode == MODE_FADEIN {
        push_rgb(&mut steps, V1_REG_R2, colors[1]);
        push_rgb(&mut steps, V1_REG_R3, colors[2]);
    } else {
        push_rgb(&mut steps, V1_REG_R1, colors[0]);
    }
    Ok(steps)
}

/// V1 mode update. Off writes nothing because it has no brightness flag.
///
/// # Errors
///
/// Returns [`PrepareError::Speed`] before any byte when a speed mode's index
/// is outside 0 through 2.
pub fn v1_mode(spec: &ModeSpec, brightness: u32, speed: u8) -> Result<Vec<BusOp>, PrepareError> {
    if spec.flags & FLAG_BRIGHTNESS == 0 {
        return Ok(Vec::new());
    }
    let speed_byte = if spec.flags & FLAG_SPEED == 0 {
        None
    } else {
        Some(speed_wire(speed)?)
    };
    let mut steps = vec![BusOp::WriteByte {
        register: REG_BRIGHTNESS,
        value: brightness_wire(brightness),
    }];
    if let Some(value) = speed_byte {
        steps.push(BusOp::WriteByte {
            register: REG_SPEED,
            value,
        });
    }
    steps.push(BusOp::WriteByte {
        register: REG_MODE,
        value: spec.value,
    });
    Ok(steps)
}

/// V1 save. The data byte is 1.
#[must_use]
pub fn v1_save() -> Vec<BusOp> {
    vec![BusOp::WriteByte {
        register: REG_SAVE,
        value: 0x01,
    }]
}

/// V2 combined update. A single-LED update is not this function and writes nothing.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] or [`PrepareError::Speed`] before any
/// byte when the mode indexes a missing color or an out-of-range speed.
pub fn v2_update(
    spec: &ModeSpec,
    direction: u32,
    mode_colors: &[Rgb8],
    led_colors: &[Rgb8],
    brightness: u32,
    speed: u8,
) -> Result<Vec<BusOp>, PrepareError> {
    let speed_byte = if spec.flags & FLAG_SPEED == 0 {
        None
    } else {
        Some(speed_wire(speed)?)
    };
    if !v2_colors_fit(spec, mode_colors, led_colors) {
        return Err(PrepareError::ColorCount);
    }
    let mut steps = Vec::new();
    v2_preamble(&mut steps, spec, direction, mode_colors, led_colors);
    if spec.flags & FLAG_BRIGHTNESS != 0 {
        v2_byte(&mut steps, REG_BRIGHTNESS, brightness_wire(brightness));
        if let Some(value) = speed_byte {
            v2_byte(&mut steps, REG_SPEED, value);
        }
    }
    v2_byte(&mut steps, REG_MODE, spec.value);
    Ok(steps)
}

/// V2 `DeviceUpdateSingleLED` writes nothing.
#[must_use]
pub fn v2_single_led() -> Vec<BusOp> {
    Vec::new()
}

/// V2 save. The data byte is 0.
#[must_use]
pub fn v2_save() -> Vec<BusOp> {
    vec![v2_saved_op()]
}

fn v2_saved_op() -> BusOp {
    BusOp::WriteByte {
        register: REG_SAVE,
        value: 0x00,
    }
}

fn v2_colors_fit(spec: &ModeSpec, mode_colors: &[Rgb8], led_colors: &[Rgb8]) -> bool {
    match spec.value {
        MODE_RAINBOW | MODE_MAGIC if spec.flags & FLAG_SPECIFIC != 0 => mode_colors.len() >= 3,
        MODE_BREATHING | MODE_FADEIN => mode_colors.len() >= 2,
        0x09 | 0x0F | 0x05 | 0x02 | 0x03 | MODE_STATIC | MODE_RHYTHM_V2 | 0x0D | 0x16 => {
            !led_colors.is_empty()
        }
        _ => true,
    }
}

fn v2_preamble(
    steps: &mut Vec<BusOp>,
    spec: &ModeSpec,
    direction: u32,
    mode_colors: &[Rgb8],
    led_colors: &[Rgb8],
) {
    let specific = spec.flags & FLAG_SPECIFIC != 0;
    let left = direction == DIRECTION_LEFT;
    match spec.value {
        MODE_RAINBOW => {
            let control = if specific {
                if left {
                    CONTROL_LEFT | CONTROL_NON_RGB
                } else {
                    CONTROL_RIGHT | CONTROL_NON_RGB
                }
            } else if left {
                CONTROL_LEFT
            } else {
                CONTROL_RIGHT
            };
            v2_byte(steps, V2_REG_CONTROL, control);
            v2_idle(steps);
            if specific {
                v2_block(steps, V2_REG_BLOCK1, mode_colors[0]);
                v2_block(steps, V2_REG_BLOCK2, mode_colors[1]);
                v2_block(steps, V2_REG_BLOCK3, mode_colors[2]);
            }
        }
        MODE_MAGIC => {
            v2_idle(steps);
            if specific {
                v2_byte(steps, V2_REG_CONTROL, CONTROL_NON_RGB);
                v2_block(steps, V2_REG_BLOCK1, mode_colors[0]);
                v2_block(steps, V2_REG_BLOCK2, mode_colors[1]);
                v2_block(steps, V2_REG_BLOCK3, mode_colors[2]);
            } else {
                v2_byte(steps, V2_REG_CONTROL, CONTROL_RIGHT);
            }
        }
        MODE_BREATHING | MODE_FADEIN => {
            v2_idle(steps);
            v2_block(steps, V2_REG_BLOCK1, mode_colors[0]);
            v2_block(steps, V2_REG_BLOCK2, mode_colors[1]);
        }
        0x09 | 0x0F | 0x05 | 0x02 | 0x03 | MODE_STATIC | MODE_RHYTHM_V2 | 0x0D | 0x16 => {
            v2_idle(steps);
            push_rgb_v2(steps, led_colors[0]);
        }
        0x06 | 0x15 | MODE_OFF => v2_idle(steps),
        _ => {
            v2_idle(steps);
            v2_byte(steps, REG_MODE, MODE_OFF);
        }
    }
}

fn v2_idle(steps: &mut Vec<BusOp>) {
    v2_byte(steps, V2_REG_UNKNOWN, 0);
    v2_byte(steps, REG_MODE, MODE_IDLE);
}

fn v2_byte(steps: &mut Vec<BusOp>, register: u8, value: u8) {
    steps.push(BusOp::WriteByte { register, value });
    steps.push(BusOp::Delay { ms: V2_GAP_MS });
}

fn v2_block(steps: &mut Vec<BusOp>, register: u8, color: Rgb8) {
    steps.push(BusOp::WriteBlock {
        register,
        data: [color.b, color.g, color.r],
    });
    steps.push(BusOp::Delay { ms: V2_GAP_MS });
}

fn push_rgb(steps: &mut Vec<BusOp>, red_register: u8, color: Rgb8) {
    steps.push(BusOp::WriteByte {
        register: red_register,
        value: color.r,
    });
    steps.push(BusOp::WriteByte {
        register: red_register.wrapping_add(1),
        value: color.g,
    });
    steps.push(BusOp::WriteByte {
        register: red_register.wrapping_add(2),
        value: color.b,
    });
}

fn push_rgb_v2(steps: &mut Vec<BusOp>, color: Rgb8) {
    v2_byte(steps, V2_REG_R1, color.r);
    v2_byte(steps, V2_REG_R1.wrapping_add(1), color.g);
    v2_byte(steps, V2_REG_R1.wrapping_add(2), color.b);
}

fn low_u8(value: usize) -> u8 {
    value.to_le_bytes()[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(steps: &[BusOp], register: u8) -> Vec<u8> {
        steps
            .iter()
            .filter_map(|step| match step {
                BusOp::WriteByte {
                    register: found,
                    value,
                } if *found == register => Some(*value),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn pci_rows_and_runtime_gates() {
        assert_eq!(CARDS.len(), 125);
        assert_eq!(
            CARDS
                .iter()
                .filter(|card| card.protocol == Protocol::V1)
                .count(),
            82
        );
        assert_eq!(
            CARDS
                .iter()
                .filter(|card| card.protocol == Protocol::V2)
                .count(),
            43
        );
        assert!(
            CARDS
                .iter()
                .all(|card| card.vendor == NVIDIA_VENDOR || card.vendor == AMD_VENDOR)
        );
        let first = match_pci(0x10DE, 0x1B81, MSI_SUBVENDOR, 0x3306).unwrap();
        assert_eq!(first.name, "MSI GeForce GTX 1070 Gaming X");
        assert_eq!(first.protocol, Protocol::V1);
        let last = match_pci(0x10DE, 0x2B85, MSI_SUBVENDOR, 0x5300).unwrap();
        assert_eq!(last.name, "MSI GeForce RTX 5090 SUPRIM LIQUID SOC");
        assert_eq!(last.protocol, Protocol::V2);
        assert!(match_pci(0x10DE, 0x1B81, 0, 0x3306).is_none());
        assert!(match_pci(0x1234, 0x5678, MSI_SUBVENDOR, 0x0001).is_none());
        assert!(v1_runtime_allowed(NVIDIA_VENDOR, 1, false));
        assert!(!v1_runtime_allowed(NVIDIA_VENDOR, 0, false));
        assert!(v1_runtime_allowed(AMD_VENDOR, 0, true));
        assert!(!v1_runtime_allowed(AMD_VENDOR, 1, false));
        assert!(v1_runtime_allowed(0x1234, 0, false));
        assert!(amd_bus("AMD ADL bus"));
        assert!(amd_bus("AMDGPU DM i2c OEM bus 1"));
        assert!(amd_bus("AMDGPU i2c bit bus OEM 0x97 extra"));
        assert!(!amd_bus("xAMD ADL"));
        assert!(!amd_bus("amd adl"));
        assert!(v2_runtime_allowed(NVIDIA_VENDOR, 1));
        assert!(!v2_runtime_allowed(NVIDIA_VENDOR, 0));
        assert!(v2_runtime_allowed(AMD_VENDOR, 0));
        assert!(!v2_has_stack(0x2805, 0x5171));
        assert!(!v2_has_stack(0x2702, 0x511A));
        assert!(v2_has_stack(0x2882, 0x5160));
        assert_eq!(modes(Protocol::V1, true).len(), 20);
        assert_eq!(modes(Protocol::V2, true).len(), 18);
        assert_eq!(modes(Protocol::V2, false).len(), 16);
        assert!(
            modes(Protocol::V2, false)
                .iter()
                .all(|mode| mode.name != "Stack" && mode.name != "Rhythm")
        );
        assert_eq!(
            mode_from_token(Protocol::V1, "fadein").unwrap().name,
            "Fadein"
        );
        assert_eq!(
            mode_from_token(Protocol::V2, "fade-in").unwrap().name,
            "Fade In"
        );
        assert_eq!(
            mode_from_token(Protocol::V1, "doubleflashing")
                .unwrap()
                .speed,
            0
        );
        assert_eq!(
            mode_from_token(Protocol::V1, "rhythm").unwrap().value,
            MODE_RHYTHM_V1
        );
        assert_eq!(
            mode_from_token(Protocol::V2, "rhythm").unwrap().value,
            MODE_RHYTHM_V2
        );
        assert_eq!(
            mode_from_token(Protocol::V2, "rainbow-wave").unwrap().value,
            MODE_RAINBOW
        );
        assert_eq!(
            mode_from_token(Protocol::V2, "wave").unwrap().value,
            MODE_RAINBOW
        );
        assert_eq!(V1_MODES[0].brightness_min, 0);
        assert_eq!(V2_MODES[1].brightness_min, 1);
        assert_eq!(location("SMBus", ADDRESS), "I2C: SMBus, address 0x68");
        assert_eq!(v1_description(first.name), first.name);
        assert_eq!(DESCRIPTION_V2, "MSI GPU V2 Device");
        assert_eq!(ZONE_TYPE, 0);
        assert_eq!(DEVICE_TYPE, 2);
    }

    #[test]
    fn v1_packets_keep_rate_limit_and_fadein_order() {
        let red = Rgb8::new(1, 2, 3);
        let green = Rgb8::new(4, 5, 6);
        let blue = Rgb8::new(7, 8, 9);
        assert!(v1_leds(MODE_STATIC, &[red], 33).unwrap().is_empty());
        let direct = v1_leds(MODE_STATIC, &[red, green, blue], 34).unwrap();
        assert_eq!(values(&direct, V1_REG_UNKNOWN), vec![0]);
        assert_eq!(values(&direct, V1_REG_R1), vec![1]);
        assert_eq!(values(&direct, V1_REG_R1 + 1), vec![2]);
        assert_eq!(values(&direct, V1_REG_R1 + 2), vec![3]);
        assert!(values(&direct, V1_REG_R2).is_empty());
        let fade = v1_leds(MODE_FADEIN, &[red, green, blue], 34).unwrap();
        assert!(values(&fade, V1_REG_R1).is_empty());
        assert_eq!(values(&fade, V1_REG_R2), vec![4]);
        assert_eq!(values(&fade, V1_REG_R3), vec![7]);
        assert_eq!(
            v1_leds(MODE_FADEIN, &[red, green], 100).unwrap_err(),
            PrepareError::ColorCount
        );
        assert_eq!(
            v1_leds(MODE_STATIC, &[], 100).unwrap_err(),
            PrepareError::ColorCount
        );

        let rainbow = mode_from_token(Protocol::V1, "rainbow").unwrap();
        let mode = v1_mode(rainbow, 5, 1).unwrap();
        assert_eq!(values(&mode, REG_BRIGHTNESS), vec![100]);
        assert_eq!(values(&mode, REG_SPEED), vec![0x02]);
        assert_eq!(values(&mode, REG_MODE), vec![MODE_RAINBOW]);
        assert_eq!(brightness_wire(13), 4);
        assert_eq!(
            values(&v1_mode(rainbow, 13, 2).unwrap(), REG_BRIGHTNESS),
            vec![4]
        );
        assert_eq!(
            values(&v1_mode(rainbow, 5, 0).unwrap(), REG_SPEED),
            vec![0x04]
        );
        assert_eq!(v1_mode(rainbow, 5, 3).unwrap_err(), PrepareError::Speed);
        let direct_mode = mode_from_token(Protocol::V1, "direct").unwrap();
        let direct_regs = v1_mode(direct_mode, 5, 9).unwrap();
        assert!(values(&direct_regs, REG_SPEED).is_empty());
        assert_eq!(values(&direct_regs, REG_MODE), vec![MODE_STATIC]);
        assert!(
            v1_mode(mode_from_token(Protocol::V1, "off").unwrap(), 5, 0)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            v1_save(),
            vec![BusOp::WriteByte {
                register: REG_SAVE,
                value: 0x01
            }]
        );
        assert_eq!(mode_index(&V1_MODES.map(|mode| mode.value), 0x08), 1);
        assert_eq!(mode_index(&V1_MODES.map(|mode| mode.value), -1), 0);
        assert_eq!(speed_index(0x01), 2);
        assert_eq!(speed_index(0x00), 0);
        assert_eq!(brightness_index(100), 5);
        assert_eq!(brightness_index(-1), 12);
    }

    #[test]
    fn v2_packets_use_block_order_and_idle_before_the_mode() {
        let wave = mode_from_token(Protocol::V2, "wave").unwrap();
        let colors = [
            Rgb8::new(0x11, 0x22, 0x33),
            Rgb8::new(0x44, 0x55, 0x66),
            Rgb8::new(0x77, 0x88, 0x99),
        ];
        let left = v2_update(wave, DIRECTION_LEFT, &colors, &[], 5, 1).unwrap();
        assert_eq!(
            values(&left, V2_REG_CONTROL),
            vec![CONTROL_LEFT | CONTROL_NON_RGB]
        );
        assert_eq!(values(&left, REG_MODE), vec![MODE_IDLE, MODE_RAINBOW]);
        assert_eq!(
            left.iter().find_map(|step| match step {
                BusOp::WriteBlock { register, data } if *register == V2_REG_BLOCK1 => Some(*data),
                _ => None,
            }),
            Some([0x33, 0x22, 0x11])
        );
        assert!(
            left.iter()
                .any(|step| matches!(step, BusOp::Delay { ms: 20 }))
        );
        let right = v2_update(wave, DIRECTION_RIGHT, &colors, &[], 5, 0).unwrap();
        assert_eq!(
            values(&right, V2_REG_CONTROL),
            vec![CONTROL_RIGHT | CONTROL_NON_RGB]
        );
        assert_eq!(
            v2_update(wave, DIRECTION_LEFT, &colors[..2], &[], 5, 1).unwrap_err(),
            PrepareError::ColorCount
        );

        let rainbow = mode_from_token(Protocol::V2, "rainbow-wave").unwrap();
        let plain = v2_update(rainbow, DIRECTION_LEFT, &[], &[], 5, 1).unwrap();
        assert_eq!(values(&plain, V2_REG_CONTROL), vec![CONTROL_LEFT]);
        assert!(
            plain
                .iter()
                .all(|step| !matches!(step, BusOp::WriteBlock { .. }))
        );

        let cycle = mode_from_token(Protocol::V2, "color-cycle").unwrap();
        let magic = v2_update(cycle, DIRECTION_RIGHT, &colors, &[], 1, 2).unwrap();
        assert_eq!(values(&magic, V2_REG_CONTROL), vec![CONTROL_NON_RGB]);
        assert_eq!(values(&magic, REG_SPEED), vec![0x01]);
        assert_eq!(values(&magic, REG_MODE), vec![MODE_IDLE, MODE_MAGIC]);

        let breath = mode_from_token(Protocol::V2, "breathing").unwrap();
        let breathing = v2_update(breath, DIRECTION_LEFT, &colors[..2], &[], 5, 1).unwrap();
        assert!(breathing.iter().any(|step| matches!(
            step,
            BusOp::WriteBlock {
                register: V2_REG_BLOCK2,
                ..
            }
        )));
        assert!(breathing.iter().all(|step| !matches!(
            step,
            BusOp::WriteBlock {
                register: V2_REG_BLOCK3,
                ..
            }
        )));

        let direct = mode_from_token(Protocol::V2, "direct").unwrap();
        let led = v2_update(direct, DIRECTION_LEFT, &[], &[Rgb8::new(9, 8, 7)], 5, 9).unwrap();
        assert_eq!(values(&led, V2_REG_R1), vec![9]);
        assert_eq!(values(&led, V2_REG_R1 + 1), vec![8]);
        assert_eq!(values(&led, V2_REG_R1 + 2), vec![7]);
        assert!(values(&led, REG_SPEED).is_empty());
        assert_eq!(
            v2_update(direct, 0, &[], &[], 5, 0).unwrap_err(),
            PrepareError::ColorCount
        );

        let off = mode_from_token(Protocol::V2, "off").unwrap();
        let dark = v2_update(off, 0, &[], &[], 5, 0).unwrap();
        assert_eq!(values(&dark, REG_MODE), vec![MODE_IDLE, MODE_OFF]);
        assert!(values(&dark, REG_BRIGHTNESS).is_empty());
        assert!(v2_single_led().is_empty());
        assert_eq!(
            v2_save(),
            vec![BusOp::WriteByte {
                register: REG_SAVE,
                value: 0x00
            }]
        );
        assert_eq!(
            v2_update(rainbow, DIRECTION_LEFT, &[], &[], 5, 3).unwrap_err(),
            PrepareError::Speed
        );
    }
}
