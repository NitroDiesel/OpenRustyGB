//! Sapphire Nitro Glow `GPU` (native `SapphireGPUController`).
//!
//! Thirty-two `REGISTER_I2C_PCI_DETECTOR` rows. V1 is address `0x55`. V3 is
//! address `0x28`. Identity is one `SMBus` receive-byte. An `AMD` card whose
//! bus name does not start with a recognized `OEM` prefix is rejected before
//! that read. This crate does not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// `AMD` `GPU` vendor.
pub const AMD_VENDOR: u16 = 0x1002;
/// Current Sapphire subsystem vendor.
pub const SAPPHIRE_SUBVENDOR: u16 = 0x1DA2;
/// Legacy Sapphire subsystem vendor. Only the RX 470/480 row uses it.
pub const SAPPHIRE_LEGACY_SUBVENDOR: u16 = 0x174B;
/// Nitro Glow V1 address.
pub const ADDRESS_V1: u8 = 0x55;
/// Nitro Glow V3 address.
pub const ADDRESS_V3: u8 = 0x28;
/// Vendor string.
pub const VENDOR: &str = "Sapphire";
/// V1 description.
pub const DESCRIPTION_V1: &str = "Sapphire Nitro Glow V1 Device";
/// V3 description.
pub const DESCRIPTION_V3: &str = "Sapphire Nitro Glow V3 Device";
/// Zone name.
pub const ZONE_NAME: &str = "GPU Zone";
/// LED name.
pub const LED_NAME: &str = "GPU LED";

/// V1 mode register.
pub const V1_REG_MODE: u8 = 0x00;
/// V1 brightness register.
pub const V1_REG_BRIGHTNESS: u8 = 0x01;
/// V1 red register.
pub const V1_REG_RED: u8 = 0x03;

/// The misspelled `SAPPHITE` macro. Minimum is 2.
pub const V1_BRIGHTNESS_MIN: u8 = 2;
/// The misspelled macro's maximum is 0, and that is also the default.
pub const V1_BRIGHTNESS_MAX: u8 = 0;

/// V3 external-control register.
pub const V3_REG_EXTERNAL: u8 = 0x0F;
/// V3 mode register.
pub const V3_REG_MODE: u8 = 0x10;
/// V3 runway speed. The repeat-count register is not written by a mode update.
pub const V3_REG_RUNWAY_SPEED: u8 = 0x11;
/// V3 runway repeat count.
pub const V3_REG_RUNWAY_REPEAT: u8 = 0x12;
/// V3 spectrum-cycle speed.
pub const V3_REG_CYCLE_SPEED: u8 = 0x13;
/// V3 rainbow speed.
pub const V3_REG_RAINBOW_SPEED: u8 = 0x15;
/// V3 serial speed.
pub const V3_REG_SERIAL_SPEED: u8 = 0x16;
/// V3 red register.
pub const V3_REG_RED: u8 = 0x1A;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_BRIGHTNESS: u32 = 1 << 4;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;

/// Bus names that may carry `AMD` `GPU` lighting. Match is a prefix.
pub const AMD_BUS_PREFIXES: [&str; 3] = [
    "AMD ADL",
    "AMDGPU DM i2c OEM bus",
    "AMDGPU i2c bit bus OEM 0x97",
];

/// One `SMBus` byte-data write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteWrite {
    /// Register.
    pub register: u8,
    /// Data byte.
    pub value: u8,
}

/// V1 or V3.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    /// Address `0x55`.
    V1,
    /// Address `0x28`.
    V3,
}

/// One detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciCard {
    /// Detector name.
    pub name: &'static str,
    /// PCI device.
    pub device: u16,
    /// PCI subsystem vendor.
    pub subvendor: u16,
    /// PCI subsystem device.
    pub subdevice: u16,
    /// Protocol.
    pub protocol: Protocol,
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
    /// Brightness minimum. V1 modes that have the flag use 2.
    pub brightness_min: u8,
    /// Brightness maximum. V1 modes that have the flag use 0.
    pub brightness_max: u8,
    /// Brightness default.
    pub brightness: u8,
    /// Speed minimum. Zero when the mode has no speed flag.
    pub speed_min: u8,
    /// Speed maximum.
    pub speed_max: u8,
}

/// Rejected before any write is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// The named mode is not in this protocol's UI list.
    Mode,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Mode => "Sapphire Nitro Glow mode is not registered",
        })
    }
}

impl std::error::Error for PrepareError {}

/// Byte-data bus. A failed byte does not stop the next byte.
pub trait SapphireBus {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// `i2c_smbus_write_byte_data`.
    ///
    /// # Errors
    /// Returns the bus error. Later writes still run.
    fn write_byte_data(&mut self, address: u8, register: u8, value: u8) -> Result<(), Self::Error>;
}

const fn card(
    name: &'static str,
    device: u16,
    subvendor: u16,
    subdevice: u16,
    protocol: Protocol,
) -> PciCard {
    PciCard {
        name,
        device,
        subvendor,
        subdevice,
        protocol,
    }
}

const fn v1_row(name: &'static str, value: u8, flags: u32, color_mode: u32) -> ModeSpec {
    let bright = (flags & FLAG_BRIGHTNESS) != 0;
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        brightness_min: if bright { V1_BRIGHTNESS_MIN } else { 0 },
        brightness_max: if bright { V1_BRIGHTNESS_MAX } else { 0 },
        brightness: if bright { V1_BRIGHTNESS_MAX } else { 0 },
        speed_min: 0,
        speed_max: 0,
    }
}

const fn v3_row(
    name: &'static str,
    value: u8,
    flags: u32,
    color_mode: u32,
    speed_min: u8,
    speed_max: u8,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        brightness_min: 0,
        brightness_max: 0,
        brightness: 0,
        speed_min,
        speed_max,
    }
}

/// V1 UI modes. Brightness minimum is 2 and maximum is 0.
pub const V1_MODES: [ModeSpec; 6] = [
    v1_row("Sapphire Blue", 0x00, FLAG_BRIGHTNESS, COLOR_NONE),
    v1_row("Rainbow Wave", 0x01, FLAG_BRIGHTNESS, COLOR_NONE),
    v1_row("PCB Temperature", 0x02, FLAG_BRIGHTNESS, COLOR_NONE),
    v1_row("Fan Speed", 0x03, FLAG_BRIGHTNESS, COLOR_NONE),
    v1_row(
        "Static",
        0x04,
        FLAG_PER_LED | FLAG_BRIGHTNESS,
        COLOR_PER_LED,
    ),
    v1_row("Off", 0x05, 0, COLOR_NONE),
];

/// V3 UI modes. Sapphire Blue and audio visualization are not registered.
pub const V3_MODES: [ModeSpec; 7] = [
    v3_row("Static", 0x06, FLAG_PER_LED, COLOR_PER_LED, 0, 0),
    v3_row("Rainbow Wave", 0x00, FLAG_SPEED, COLOR_NONE, 10, 250),
    v3_row("Runway", 0x01, FLAG_SPEED, COLOR_NONE, 5, 50),
    v3_row("Spectrum Cycle", 0x02, FLAG_SPEED, COLOR_NONE, 30, 1),
    v3_row("Serial", 0x03, FLAG_SPEED, COLOR_NONE, 255, 5),
    v3_row("External Control", 0xFF, 0, COLOR_NONE, 0, 0),
    v3_row("Off", 0x07, 0, COLOR_NONE, 0, 0),
];

/// Thirty-two PCI rows. Every vendor is `AMD`.
pub const CARDS: [PciCard; 34] = [
    card(
        "Sapphire Radeon RX 470/480 Nitro+",
        0x67DF,
        SAPPHIRE_LEGACY_SUBVENDOR,
        0xE347,
        Protocol::V1,
    ),
    card(
        "Sapphire Radeon RX 570/580/590 Nitro+",
        0x67DF,
        SAPPHIRE_SUBVENDOR,
        0xE366,
        Protocol::V1,
    ),
    card(
        "Sapphire Radeon RX 570/580/590 Nitro+",
        0x67DF,
        SAPPHIRE_SUBVENDOR,
        0xE399,
        Protocol::V1,
    ),
    card(
        "Sapphire Radeon RX 580 Nitro+ (2048SP)",
        0x6FDF,
        SAPPHIRE_SUBVENDOR,
        0xE366,
        Protocol::V1,
    ),
    card(
        "Sapphire Radeon RX Vega 56/64 Nitro+",
        0x687F,
        SAPPHIRE_SUBVENDOR,
        0xE37F,
        Protocol::V1,
    ),
    card(
        "Sapphire Radeon RX 5500 XT Nitro+",
        0x7340,
        SAPPHIRE_SUBVENDOR,
        0xE423,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 5700 XT Nitro+",
        0x731F,
        SAPPHIRE_SUBVENDOR,
        0xE409,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 5700 XT Nitro+",
        0x731F,
        SAPPHIRE_SUBVENDOR,
        0xE410,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 5700 XT Nitro+",
        0x731F,
        SAPPHIRE_SUBVENDOR,
        0x426E,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6600 XT Nitro+",
        0x73FF,
        SAPPHIRE_SUBVENDOR,
        0xE448,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6650 XT Nitro+",
        0x73EF,
        SAPPHIRE_SUBVENDOR,
        0xE448,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6700 XT Nitro+",
        0x73DF,
        SAPPHIRE_SUBVENDOR,
        0xE445,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6750 XT Nitro+",
        0x73DF,
        SAPPHIRE_SUBVENDOR,
        0xE465,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6800 Nitro+",
        0x73BF,
        SAPPHIRE_SUBVENDOR,
        0xE439,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6800 XT Nitro+ SE",
        0x73BF,
        SAPPHIRE_SUBVENDOR,
        0x438E,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6800 XT/6900 XT Nitro+",
        0x73BF,
        SAPPHIRE_SUBVENDOR,
        0xE438,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6900 XT Nitro+ SE",
        0x73BF,
        SAPPHIRE_SUBVENDOR,
        0x440E,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6900 XT Toxic",
        0x73AF,
        SAPPHIRE_SUBVENDOR,
        0xF440,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6900 XT Toxic",
        0x73BF,
        SAPPHIRE_SUBVENDOR,
        0x440F,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6900 XT Toxic Limited Edition",
        0x73BF,
        SAPPHIRE_SUBVENDOR,
        0xF441,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6950 XT Toxic",
        0x73A5,
        SAPPHIRE_SUBVENDOR,
        0xD440,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6950 XT Nitro+",
        0x73A5,
        SAPPHIRE_SUBVENDOR,
        0x441D,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 6950 XT Nitro+ Pure",
        0x73A5,
        SAPPHIRE_SUBVENDOR,
        0x440D,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 7700 XT Nitro+",
        0x747E,
        SAPPHIRE_SUBVENDOR,
        0xF475,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 7800 XT Nitro+",
        0x747E,
        SAPPHIRE_SUBVENDOR,
        0xD475,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 7900 GRE Nitro+",
        0x744C,
        SAPPHIRE_SUBVENDOR,
        0xE475,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 7900 XTX Nitro+",
        0x744C,
        SAPPHIRE_SUBVENDOR,
        0xE471,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 9060 XT Pure",
        0x7590,
        SAPPHIRE_SUBVENDOR,
        0x493E,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 9060 XT Nitro+",
        0x7590,
        SAPPHIRE_SUBVENDOR,
        0xE493,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 9070 Pure",
        0x7550,
        SAPPHIRE_SUBVENDOR,
        0x4499,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 9070 XT Nitro+",
        0x7550,
        SAPPHIRE_SUBVENDOR,
        0xE489,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 9070 XT Pure",
        0x7550,
        SAPPHIRE_SUBVENDOR,
        0x3490,
        Protocol::V3,
    ),
    card(
        "Sapphire PURE RX 7700 XT Frostpunk 2",
        0x747E,
        SAPPHIRE_SUBVENDOR,
        0xC475,
        Protocol::V3,
    ),
    card(
        "Sapphire Radeon RX 9070 XT Nitro+",
        0x7550,
        SAPPHIRE_SUBVENDOR,
        0x4892,
        Protocol::V3,
    ),
];

/// Match a PCI 4-tuple. The vendor must be `AMD`.
#[must_use]
pub fn match_pci(
    vendor: u16,
    device: u16,
    subvendor: u16,
    subdevice: u16,
) -> Option<&'static PciCard> {
    if vendor != AMD_VENDOR {
        return None;
    }
    CARDS.iter().find(|row| {
        row.device == device && row.subvendor == subvendor && row.subdevice == subdevice
    })
}

/// `AMD` cards must use a recognized bus.
#[must_use]
pub fn amd_bus_allowed(vendor: u16, bus_name: &str) -> bool {
    if vendor != AMD_VENDOR {
        return true;
    }
    AMD_BUS_PREFIXES
        .iter()
        .any(|prefix| bus_name.starts_with(prefix))
}

/// Identity. A rejected bus does not read. Otherwise a zero or positive receive-byte passes.
#[must_use]
pub fn identity(vendor: u16, bus_name: &str, receive: i32) -> bool {
    if !amd_bus_allowed(vendor, bus_name) {
        return false;
    }
    receive >= 0
}

/// Address for a protocol.
#[must_use]
pub const fn address(protocol: Protocol) -> u8 {
    match protocol {
        Protocol::V1 => ADDRESS_V1,
        Protocol::V3 => ADDRESS_V3,
    }
}

fn named<'a>(modes: &'a [ModeSpec], name: &str) -> Option<&'a ModeSpec> {
    modes.iter().find(|mode| {
        let hyphenated = mode.name.to_ascii_lowercase().replace(' ', "-");
        name.eq_ignore_ascii_case(mode.name) || name.eq_ignore_ascii_case(&hyphenated)
    })
}

/// V1 UI mode. `pcb-temperature` matches `PCB Temperature`.
#[must_use]
pub fn v1_mode(name: &str) -> Option<&'static ModeSpec> {
    named(&V1_MODES, name)
}

/// V3 UI mode. `spectrum-cycle` matches `Spectrum Cycle`.
#[must_use]
pub fn v3_mode(name: &str) -> Option<&'static ModeSpec> {
    named(&V3_MODES, name)
}

/// V1 mode read. An unknown byte selects index 0.
#[must_use]
pub fn v1_active_mode(mode: u8) -> usize {
    match mode {
        0x01 => 1,
        0x02 => 2,
        0x03 => 3,
        0x04 => 4,
        0x05 => 5,
        _ => 0,
    }
}

/// V3 mode read. Any non-zero external-control byte, including a failed read, selects External and ignores the mode byte.
#[must_use]
pub fn v3_active_mode(external: i32, mode: u8) -> usize {
    if external != 0 {
        return 5;
    }
    match mode {
        0x00 => 1,
        0x01 => 2,
        0x02 => 3,
        0x03 => 4,
        0x07 => 6,
        _ => 0,
    }
}

/// V3 color read. The green channel is the blue register and the blue channel is the green register.
#[must_use]
pub const fn v3_read_color(red: u8, green: u8, blue: u8) -> Rgb8 {
    Rgb8::new(red, blue, green)
}

fn push(writes: &mut Vec<ByteWrite>, register: u8, value: u8) {
    writes.push(ByteWrite { register, value });
}

/// V1 `DeviceUpdateMode`: mode, then brightness. Off still writes brightness.
#[must_use]
pub fn v1_mode_writes(mode: u8, brightness: u8) -> Vec<ByteWrite> {
    vec![
        ByteWrite {
            register: V1_REG_MODE,
            value: mode,
        },
        ByteWrite {
            register: V1_REG_BRIGHTNESS,
            value: brightness,
        },
    ]
}

/// V1 color. Order is red, green, blue.
#[must_use]
pub fn v1_color_writes(color: Rgb8) -> Vec<ByteWrite> {
    vec![
        ByteWrite {
            register: V1_REG_RED,
            value: color.r,
        },
        ByteWrite {
            register: V1_REG_RED + 1,
            value: color.g,
        },
        ByteWrite {
            register: V1_REG_RED + 2,
            value: color.b,
        },
    ]
}

/// V3 color write. This path does not swap green and blue.
#[must_use]
pub fn v3_color_writes(color: Rgb8) -> Vec<ByteWrite> {
    vec![
        ByteWrite {
            register: V3_REG_RED,
            value: color.r,
        },
        ByteWrite {
            register: V3_REG_RED + 1,
            value: color.g,
        },
        ByteWrite {
            register: V3_REG_RED + 2,
            value: color.b,
        },
    ]
}

/// V3 runway repeat. A mode update does not call this.
#[must_use]
pub fn v3_runway_repeat(count: u8) -> ByteWrite {
    ByteWrite {
        register: V3_REG_RUNWAY_REPEAT,
        value: count,
    }
}

/// V3 `DeviceUpdateMode`. An unregistered wire value writes nothing.
///
/// # Errors
/// Returns [`PrepareError::Mode`] before any byte is built when `mode` is not a V3 UI value.
pub fn v3_mode_writes(mode: u8, speed: u8) -> Result<Vec<ByteWrite>, PrepareError> {
    if !V3_MODES.iter().any(|spec| spec.value == mode) {
        return Err(PrepareError::Mode);
    }
    let mut writes = Vec::new();
    match mode {
        0x06 => {
            push(&mut writes, V3_REG_EXTERNAL, 0);
            push(&mut writes, V3_REG_MODE, mode);
        }
        0x00 => {
            push(&mut writes, V3_REG_EXTERNAL, 0);
            push(&mut writes, V3_REG_RAINBOW_SPEED, speed);
            push(&mut writes, V3_REG_MODE, mode);
        }
        0x01 => {
            push(&mut writes, V3_REG_EXTERNAL, 0);
            push(&mut writes, V3_REG_RUNWAY_SPEED, speed);
            push(&mut writes, V3_REG_MODE, mode);
        }
        0x02 => {
            push(&mut writes, V3_REG_EXTERNAL, 0);
            push(&mut writes, V3_REG_CYCLE_SPEED, speed);
            push(&mut writes, V3_REG_MODE, mode);
        }
        0x03 => {
            push(&mut writes, V3_REG_EXTERNAL, 0);
            push(&mut writes, V3_REG_SERIAL_SPEED, speed);
            push(&mut writes, V3_REG_MODE, mode);
        }
        0xFF => push(&mut writes, V3_REG_EXTERNAL, 1),
        0x07 => {
            push(&mut writes, V3_REG_EXTERNAL, 0);
            writes.extend(v3_color_writes(Rgb8::BLACK));
            push(&mut writes, V3_REG_MODE, mode);
        }
        _ => return Err(PrepareError::Mode),
    }
    Ok(writes)
}

/// Attempt every write. The count includes bytes whose transfer failed.
pub fn apply_writes<B: SapphireBus>(bus: &mut B, address: u8, writes: &[ByteWrite]) -> usize {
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
        ADDRESS_V1, ADDRESS_V3, AMD_VENDOR, CARDS, COLOR_NONE, COLOR_PER_LED, DESCRIPTION_V1,
        DESCRIPTION_V3, FLAG_BRIGHTNESS, FLAG_PER_LED, FLAG_SPEED, LED_NAME, PrepareError,
        Protocol, SAPPHIRE_LEGACY_SUBVENDOR, SAPPHIRE_SUBVENDOR, V1_BRIGHTNESS_MAX,
        V1_BRIGHTNESS_MIN, V1_REG_BRIGHTNESS, V1_REG_MODE, V1_REG_RED, V3_REG_CYCLE_SPEED,
        V3_REG_EXTERNAL, V3_REG_MODE, V3_REG_RAINBOW_SPEED, V3_REG_RED, V3_REG_RUNWAY_REPEAT,
        V3_REG_RUNWAY_SPEED, V3_REG_SERIAL_SPEED, VENDOR, ZONE_NAME, address, amd_bus_allowed,
        apply_writes, identity, match_pci, v1_active_mode, v1_color_writes, v1_mode,
        v1_mode_writes, v3_active_mode, v3_color_writes, v3_mode, v3_mode_writes, v3_read_color,
        v3_runway_repeat,
    };
    use openrustygb_domain::Rgb8;

    fn at(write: super::ByteWrite, register: u8, value: u8) {
        assert_eq!((write.register, write.value), (register, value));
    }

    #[test]
    fn pci_rows_and_receive_byte_identity() {
        assert_eq!(CARDS.len(), 34);
        assert_eq!(CARDS[0].protocol, Protocol::V1);
        assert_eq!(CARDS[0].subvendor, SAPPHIRE_LEGACY_SUBVENDOR);
        assert_eq!((CARDS[0].device, CARDS[0].subdevice), (0x67DF, 0xE347));
        assert_eq!(CARDS[1].name, CARDS[2].name);
        assert_ne!(CARDS[1].subdevice, CARDS[2].subdevice);
        assert_eq!(CARDS[31].protocol, Protocol::V3);
        assert_eq!((CARDS[31].device, CARDS[31].subdevice), (0x7550, 0x3490));
        for (left, row) in CARDS.iter().enumerate() {
            for other in CARDS.iter().skip(left + 1) {
                assert_ne!(
                    (row.device, row.subvendor, row.subdevice),
                    (other.device, other.subvendor, other.subdevice)
                );
            }
        }
        let toxic = match_pci(AMD_VENDOR, 0x73AF, SAPPHIRE_SUBVENDOR, 0xF440).unwrap();
        assert_eq!(toxic.protocol, Protocol::V3);
        assert_eq!(address(toxic.protocol), ADDRESS_V3);
        assert!(match_pci(0x10DE, 0x67DF, SAPPHIRE_SUBVENDOR, 0xE366).is_none());
        assert!(amd_bus_allowed(0x10DE, "ignored"));
        assert!(amd_bus_allowed(AMD_VENDOR, "AMD ADL bus"));
        assert!(!amd_bus_allowed(AMD_VENDOR, "xAMD ADL"));
        assert!(!identity(AMD_VENDOR, "card", 0));
        assert!(identity(AMD_VENDOR, "AMDGPU DM i2c OEM bus", 0));
        assert!(identity(AMD_VENDOR, "AMDGPU i2c bit bus OEM 0x97", 1));
        assert!(!identity(AMD_VENDOR, "AMD ADL", -1));
        assert_eq!(address(Protocol::V1), ADDRESS_V1);
        let blue = v1_mode("sapphire-blue").unwrap();
        assert_eq!(
            (blue.brightness_min, blue.brightness_max, blue.brightness),
            (V1_BRIGHTNESS_MIN, V1_BRIGHTNESS_MAX, 0)
        );
        assert!(blue.brightness_min > blue.brightness_max);
        assert_eq!(blue.flags, FLAG_BRIGHTNESS);
        assert_eq!(
            v1_mode("static").unwrap().flags,
            FLAG_PER_LED | FLAG_BRIGHTNESS
        );
        assert_eq!(v1_mode("off").unwrap().flags, 0);
        assert_eq!(v1_mode("pcb-temperature").unwrap().value, 0x02);
        assert_eq!(v1_active_mode(0x04), 4);
        assert_eq!(v1_active_mode(0xFF), 0);
        let cycle = v3_mode("spectrum-cycle").unwrap();
        assert!(cycle.speed_min > cycle.speed_max);
        assert_eq!((cycle.speed_min, cycle.speed_max), (30, 1));
        assert_eq!(v3_mode("serial").unwrap().speed_min, 255);
        assert_eq!(v3_mode("rainbow-wave").unwrap().speed_max, 250);
        assert_eq!(v3_mode("external-control").unwrap().value, 0xFF);
        assert!(v3_mode("audio").is_none());
        assert_eq!(v3_active_mode(-1, 0x07), 5);
        assert_eq!(v3_active_mode(0, 0x07), 6);
        assert_eq!(v3_active_mode(0, 0x04), 0);
        assert_eq!(v3_read_color(0x11, 0x22, 0x33), Rgb8::new(0x11, 0x33, 0x22));
        assert_eq!(VENDOR, "Sapphire");
        assert_eq!(ZONE_NAME, "GPU Zone");
        assert_eq!(LED_NAME, "GPU LED");
        assert_eq!(DESCRIPTION_V1, "Sapphire Nitro Glow V1 Device");
        assert_eq!(DESCRIPTION_V3, "Sapphire Nitro Glow V3 Device");
        assert_eq!(v1_mode("off").unwrap().color_mode, COLOR_NONE);
        assert_eq!(v3_mode("static").unwrap().color_mode, COLOR_PER_LED);
        assert_eq!(v3_mode("rainbow-wave").unwrap().flags, FLAG_SPEED);
    }

    #[test]
    fn mode_bytes_keep_v1_brightness_and_v3_register_choice() {
        let v1 = v1_mode_writes(0x04, 0);
        at(v1[0], V1_REG_MODE, 0x04);
        at(v1[1], V1_REG_BRIGHTNESS, 0);
        let off = v1_mode_writes(0x05, 9);
        at(off[1], V1_REG_BRIGHTNESS, 9);
        let color = v1_color_writes(Rgb8::new(1, 2, 3));
        at(color[0], V1_REG_RED, 1);
        at(color[1], 0x04, 2);
        at(color[2], 0x05, 3);
        let custom = v3_mode_writes(0x06, 99).unwrap();
        at(custom[0], V3_REG_EXTERNAL, 0);
        at(custom[1], V3_REG_MODE, 0x06);
        assert_eq!(custom.len(), 2);
        let rainbow = v3_mode_writes(0x00, 10).unwrap();
        at(rainbow[1], V3_REG_RAINBOW_SPEED, 10);
        at(rainbow[2], V3_REG_MODE, 0x00);
        let runway = v3_mode_writes(0x01, 5).unwrap();
        at(runway[1], V3_REG_RUNWAY_SPEED, 5);
        assert!(
            runway
                .iter()
                .all(|write| write.register != V3_REG_RUNWAY_REPEAT)
        );
        at(v3_runway_repeat(4), V3_REG_RUNWAY_REPEAT, 4);
        let cycle = v3_mode_writes(0x02, 30).unwrap();
        at(cycle[1], V3_REG_CYCLE_SPEED, 30);
        let serial = v3_mode_writes(0x03, 255).unwrap();
        at(serial[1], V3_REG_SERIAL_SPEED, 255);
        let external = v3_mode_writes(0xFF, 1).unwrap();
        assert_eq!(external.len(), 1);
        at(external[0], V3_REG_EXTERNAL, 1);
        let dark = v3_mode_writes(0x07, 0).unwrap();
        at(dark[0], V3_REG_EXTERNAL, 0);
        at(dark[1], V3_REG_RED, 0);
        at(dark[2], 0x1B, 0);
        at(dark[3], 0x1C, 0);
        at(dark[4], V3_REG_MODE, 0x07);
        let written = v3_color_writes(Rgb8::new(0x11, 0x22, 0x33));
        at(written[1], 0x1B, 0x22);
        at(written[2], 0x1C, 0x33);
        assert_eq!(v3_mode_writes(0x04, 1), Err(PrepareError::Mode));
        assert_eq!(v3_mode_writes(0x05, 1), Err(PrepareError::Mode));
    }

    #[test]
    fn failed_byte_still_attempts_the_rest() {
        let writes = v1_color_writes(Rgb8::new(1, 2, 3));
        let mut bus = Bus {
            fail: true,
            count: 0,
        };
        assert_eq!(apply_writes(&mut bus, ADDRESS_V1, &writes), 3);
        assert_eq!(bus.count, 3);
        let mode = v3_mode_writes(0x07, 0).unwrap();
        assert_eq!(apply_writes(&mut bus, ADDRESS_V3, &mode), mode.len());
    }

    struct Bus {
        fail: bool,
        count: usize,
    }

    impl super::SapphireBus for Bus {
        type Error = &'static str;

        fn write_byte_data(
            &mut self,
            address: u8,
            _register: u8,
            _value: u8,
        ) -> Result<(), Self::Error> {
            assert!(address == ADDRESS_V1 || address == ADDRESS_V3);
            self.count += 1;
            if self.fail { Err("nack") } else { Ok(()) }
        }
    }
}
