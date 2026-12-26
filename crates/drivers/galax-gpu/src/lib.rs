//! Galax and KFA2 GPU (native `GalaxGPUController`).
//!
//! Twelve PCI detector rows use v1 (0x23) or v2 (0x50 and 0x51).
//! Identity is `SMBus` byte data stored in an
//! `unsigned char`, so a negative read becomes `0xFF`. The probe must not read
//! those registers. This crate does not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// NVIDIA vendor and NVIDIA subsystem vendor. Both are `0x10DE`.
pub const NVIDIA_VENDOR: u16 = 0x10DE;
/// v1 address used by the eight registered Turing and Ampere rows.
pub const ADDRESS_V1: u8 = 0x23;
/// v1 address accepted by the detector and not used by any PCI row.
pub const ADDRESS_V1_LEGACY: u8 = 0x32;
/// v2 address.
pub const ADDRESS_V2: u8 = 0x51;
/// v2 address for the RTX 4080 SG cards.
pub const ADDRESS_4080: u8 = 0x50;
/// Vendor string.
pub const VENDOR: &str = "GALAX";
/// v1 description.
pub const DESCRIPTION_V1: &str = "GALAX / KFA2 RTX GPU";
/// v2 description.
pub const DESCRIPTION_V2: &str = "GALAX RTX 40+ GPU";
/// Zone and LED name.
pub const ZONE_NAME: &str = "GPU";
/// `direct` starts false and the updates do not read it.
pub const INITIAL_DIRECT: bool = false;

/// v1 red register. v2 uses the same address.
pub const REG_RED: u8 = 0x02;
/// v1 mode register 1.
pub const REG_V1_MODE_1: u8 = 0x05;
/// v1 mode register 2.
pub const REG_V1_MODE_2: u8 = 0x06;
/// v2 speed registers. Both receive the same byte.
pub const REG_V2_SPEED_A: u8 = 0x21;
/// v2 second speed register.
pub const REG_V2_SPEED_B: u8 = 0x22;
/// v2 sync register.
pub const REG_V2_SYNC: u8 = 0x27;
/// v2 brightness register.
pub const REG_V2_BRIGHTNESS: u8 = 0x2D;
/// v2 mode register.
pub const REG_V2_MODE: u8 = 0x30;
/// v2 save register.
pub const REG_V2_SAVE: u8 = 0x40;
/// v2 save value.
pub const V2_SAVE: u8 = 0x5A;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_BRIGHTNESS: u32 = 1 << 4;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_MANUAL_SAVE`.
pub const FLAG_MANUAL_SAVE: u32 = 1 << 8;

/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;

/// One `SMBus` byte-data write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteWrite {
    /// Register.
    pub register: u8,
    /// Data byte.
    pub value: u8,
}

/// PCI detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciCard {
    /// Detector name.
    pub name: &'static str,
    /// PCI device.
    pub device: u16,
    /// PCI subsystem device.
    pub subdevice: u16,
    /// `I2C` address.
    pub address: u8,
}

/// v1 or v2.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    /// Addresses `0x23` and `0x32`.
    V1,
    /// Address `0x51`.
    V2,
}

/// What the detector does after a passing identity check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detection {
    /// Protocol selected by the address.
    pub protocol: Protocol,
    /// v2 pushes the controller. v1 registers it on the side and returns none.
    pub returned: bool,
}

/// UI mode shared by both protocols.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// UI value passed to `SetMode` or the v2 switch.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// `MODE_COLORS_*`.
    pub color_mode: u32,
    /// Brightness minimum. Unset modes stay 0.
    pub brightness_min: u8,
    /// Brightness maximum.
    pub brightness_max: u8,
    /// Speed minimum. v1 and v2 Direct leave this 0.
    pub speed_min: u8,
    /// Speed maximum.
    pub speed_max: u8,
}

/// Rejected before any write is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// The color command needs one color.
    ColorCount,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ColorCount => "Galax GPU color update needs one color",
        })
    }
}

impl std::error::Error for PrepareError {}

/// Byte-data bus. A failed byte does not stop the next byte.
pub trait GalaxBus {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// `i2c_smbus_write_byte_data`.
    ///
    /// # Errors
    /// Returns the bus error. Later writes still run.
    fn write_byte_data(&mut self, address: u8, register: u8, value: u8) -> Result<(), Self::Error>;
}

const fn v1_row(name: &'static str, value: u8, flags: u32, color_mode: u32) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        brightness_min: 0,
        brightness_max: 0,
        speed_min: 0,
        speed_max: 0,
    }
}

const fn v2_row(
    name: &'static str,
    value: u8,
    flags: u32,
    color_mode: u32,
    brightness: (u8, u8),
    speed: (u8, u8),
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        brightness_min: brightness.0,
        brightness_max: brightness.1,
        speed_min: speed.0,
        speed_max: speed.1,
    }
}

/// v1 UI modes. Direct's value is 1, which `SetMode` writes as static.
pub const V1_MODES: [ModeSpec; 4] = [
    v1_row("Direct", 1, FLAG_PER_LED, COLOR_PER_LED),
    v1_row("Breathing", 2, FLAG_PER_LED, COLOR_PER_LED),
    v1_row("Rainbow", 3, 0, COLOR_NONE),
    v1_row("Cycle Breathing", 4, 0, COLOR_NONE),
];

/// v2 UI modes. Direct has the speed flag and a 0/0 speed range.
pub const V2_MODES: [ModeSpec; 5] = [
    v2_row(
        "Direct",
        0,
        FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_MANUAL_SAVE,
        COLOR_PER_LED,
        (0x01, 0x03),
        (0, 0),
    ),
    v2_row(
        "Breathing",
        1,
        FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_MANUAL_SAVE,
        COLOR_PER_LED,
        (0x01, 0x03),
        (0x00, 0x09),
    ),
    v2_row(
        "Rainbow",
        2,
        FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_MANUAL_SAVE,
        COLOR_NONE,
        (0x01, 0x03),
        (0x00, 0x09),
    ),
    v2_row(
        "External Sync",
        3,
        FLAG_MANUAL_SAVE,
        COLOR_NONE,
        (0, 0),
        (0, 0),
    ),
    v2_row("Off", 4, FLAG_MANUAL_SAVE, COLOR_NONE, (0, 0), (0, 0)),
];

/// Twelve PCI rows. Subsystem vendor is NVIDIA, not a Galax id.
pub const CARDS: [PciCard; 12] = [
    PciCard {
        name: "KFA2 GeForce RTX 2070 EX",
        device: 0x1F02,
        subdevice: 0x12FE,
        address: ADDRESS_V1,
    },
    PciCard {
        name: "KFA2 GeForce RTX 2070 OC",
        device: 0x1F07,
        subdevice: 0x12FF,
        address: ADDRESS_V1,
    },
    PciCard {
        name: "GALAX GeForce RTX 2070 SUPER EX Gamer Black",
        device: 0x1E84,
        subdevice: 0x139F,
        address: ADDRESS_V1,
    },
    PciCard {
        name: "KFA2 GeForce RTX 2080 EX OC",
        device: 0x1E82,
        subdevice: 0x12B0,
        address: ADDRESS_V1,
    },
    PciCard {
        name: "KFA2 GeForce RTX 2080 SUPER EX OC",
        device: 0x1E81,
        subdevice: 0x13A1,
        address: ADDRESS_V1,
    },
    PciCard {
        name: "KFA2 GeForce RTX 2080 Ti EX OC",
        device: 0x1E04,
        subdevice: 0x1323,
        address: ADDRESS_V1,
    },
    PciCard {
        name: "GALAX GeForce RTX 3070 1-Click OC",
        device: 0x2484,
        subdevice: 0x146B,
        address: ADDRESS_V1,
    },
    PciCard {
        name: "GALAX GeForce RTX 3080 SG",
        device: 0x2206,
        subdevice: 0x1455,
        address: ADDRESS_V1,
    },
    PciCard {
        name: "KFA2 GeForce RTX 4080 SG 1-Click OC",
        device: 0x2704,
        subdevice: 0x1795,
        address: ADDRESS_4080,
    },
    PciCard {
        name: "KFA2 GeForce RTX 4080 SUPER SG 1-Click OC",
        device: 0x2702,
        subdevice: 0x18CC,
        address: ADDRESS_4080,
    },
    PciCard {
        name: "GALAX GeForce RTX 5070 Ti EX Gamer 1-Click OC",
        device: 0x2C05,
        subdevice: 0x205C,
        address: ADDRESS_V2,
    },
    PciCard {
        name: "GALAX GeForce RTX 5080 1-Click OC",
        device: 0x2C02,
        subdevice: 0x2096,
        address: ADDRESS_V2,
    },
];

fn low_i32(value: i32) -> u8 {
    value.to_le_bytes()[0]
}

fn push(writes: &mut Vec<ByteWrite>, register: u8, value: u8) {
    writes.push(ByteWrite { register, value });
}

/// Match a PCI 4-tuple. Vendor and subsystem vendor must both be NVIDIA.
#[must_use]
pub fn match_pci(
    vendor: u16,
    device: u16,
    subvendor: u16,
    subdevice: u16,
) -> Option<&'static PciCard> {
    if vendor != NVIDIA_VENDOR || subvendor != NVIDIA_VENDOR {
        return None;
    }
    CARDS
        .iter()
        .find(|card| card.device == device && card.subdevice == subdevice)
}

/// Protocol for an address. `0x32` is v1 even though no row uses it.
#[must_use]
pub const fn protocol(address: u8) -> Option<Protocol> {
    match address {
        ADDRESS_V1 | ADDRESS_V1_LEGACY => Some(Protocol::V1),
        ADDRESS_V2 | ADDRESS_4080 => Some(Protocol::V2),
        _ => None,
    }
}

/// First identity register. Other addresses read nothing.
#[must_use]
pub const fn first_register(address: u8) -> Option<u8> {
    match address {
        ADDRESS_V1 | ADDRESS_V1_LEGACY | ADDRESS_V2 | ADDRESS_4080 => Some(0x00),
        _ => None,
    }
}

/// Second identity register, conditional on the first response byte.
#[must_use]
pub fn second_register(address: u8, first: i32) -> Option<u8> {
    if address == ADDRESS_4080 {
        return (low_i32(first) == 1).then_some(1);
    }
    if address != ADDRESS_V1_LEGACY {
        return None;
    }
    let byte = low_i32(first);
    if byte == 0x27 || byte == 0x26 {
        Some(0x01)
    } else {
        None
    }
}

/// Identity check. Extra reads are ignored. A short `0x32` list fails.
#[must_use]
pub fn identity(address: u8, reads: &[i32]) -> bool {
    let Some(first) = reads.first().copied() else {
        return false;
    };
    let byte = low_i32(first);
    match address {
        ADDRESS_V1 => byte == 0x27 || byte == 0x30,
        ADDRESS_V2 => byte == 0x80,
        ADDRESS_4080 => byte == 1 && reads.get(1).is_some_and(|second| low_i32(*second) == 8),
        ADDRESS_V1_LEGACY => {
            if byte != 0x27 && byte != 0x26 {
                return false;
            }
            let Some(second) = reads.get(1).copied() else {
                return false;
            };
            let next = low_i32(second);
            next == 0x10 || next == 0x20
        }
        _ => false,
    }
}

/// Passing identity. v1 is not placed in the returned vector.
#[must_use]
pub fn detect(address: u8, reads: &[i32]) -> Option<Detection> {
    if !identity(address, reads) {
        return None;
    }
    Some(Detection {
        protocol: protocol(address)?,
        returned: matches!(address, ADDRESS_V2 | ADDRESS_4080),
    })
}

/// v1 mode. `cycle-breathing` matches `Cycle Breathing`.
#[must_use]
pub fn v1_mode(name: &str) -> Option<&'static ModeSpec> {
    named_mode(&V1_MODES, name)
}

/// v2 mode. `external-sync` matches `External Sync`.
#[must_use]
pub fn v2_mode(name: &str) -> Option<&'static ModeSpec> {
    named_mode(&V2_MODES, name)
}

fn named_mode<'a>(modes: &'a [ModeSpec], name: &str) -> Option<&'a ModeSpec> {
    modes.iter().find(|mode| {
        let hyphenated = mode.name.to_ascii_lowercase().replace(' ', "-");
        name.eq_ignore_ascii_case(mode.name) || name.eq_ignore_ascii_case(&hyphenated)
    })
}

/// v1 `GetDeviceMode`. Static hardware selects index 1. Cycle breathing selects 4.
///
/// Later comparisons overwrite earlier ones. No match keeps `current`.
#[must_use]
pub fn v1_active_mode(current: i32, first: i32, second: i32) -> i32 {
    let mode_a = low_i32(first);
    let mode_b = low_i32(second);
    let mut active = current;
    if mode_a == 0x00 && mode_b == 0x01 {
        active = 1;
    }
    if mode_a == 0x04 && mode_b == 0x00 {
        active = 2;
    }
    if mode_a == 0x84 && mode_b == 0x02 {
        active = 3;
    }
    if mode_a == 0x84 && mode_b == 0x40 {
        active = 4;
    }
    active
}

/// v2 `GetDeviceMode`. Sync `0x01` forces External Sync and ignores the mode byte.
#[must_use]
pub fn v2_active_mode(sync: i32, mode: i32) -> u8 {
    if low_i32(sync) == 0x01 {
        return 3;
    }
    match low_i32(mode) {
        0x02 => 1,
        0x16 => 2,
        0x19 => 4,
        _ => 0,
    }
}

/// `modes[active_mode].value == 1` chooses `SetLEDColorsDirect`. The bytes match the effect path.
#[must_use]
pub const fn v1_uses_direct_color_call(active_index: i32) -> bool {
    active_index == 0
}

/// v1 `SetMode`. Values other than 1 through 4 write nothing.
#[must_use]
pub fn v1_mode_writes(mode: u8) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    let pair = match mode {
        1 => Some((0x00, 0x01)),
        2 => Some((0x04, 0x00)),
        3 => Some((0x84, 0x02)),
        4 => Some((0x84, 0x40)),
        _ => None,
    };
    if let Some((first, second)) = pair {
        push(&mut writes, REG_V1_MODE_1, first);
        push(&mut writes, REG_V1_MODE_2, second);
    }
    writes
}

/// RGB registers `02`, `03`, `04`. v1 direct and effect use this same sequence.
#[must_use]
pub fn color_writes(colors: &[Rgb8]) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    for color in colors {
        push(&mut writes, REG_RED, color.r);
        push(&mut writes, REG_RED + 1, color.g);
        push(&mut writes, REG_RED + 2, color.b);
    }
    writes
}

/// v1 mode packet plus one color. A missing color builds nothing.
///
/// # Errors
/// Returns [`PrepareError::ColorCount`] before any byte is built.
pub fn v1_command(mode: u8, colors: &[Rgb8]) -> Result<Vec<ByteWrite>, PrepareError> {
    let [color] = colors else {
        return Err(PrepareError::ColorCount);
    };
    let mut writes = v1_mode_writes(mode);
    writes.extend(color_writes(&[*color]));
    Ok(writes)
}

/// v2 `DeviceUpdateMode`. Unknown values use the static default. Speed is copied to both registers.
#[must_use]
pub fn v2_mode_writes(mode: u8, speed: u8, brightness: u8) -> Vec<ByteWrite> {
    let (sync, mode_byte) = match mode {
        1 => (0x00, 0x02),
        2 => (0x00, 0x16),
        3 => (0x01, 0x01),
        4 => (0x00, 0x19),
        _ => (0x00, 0x01),
    };
    vec![
        ByteWrite {
            register: REG_V2_SYNC,
            value: sync,
        },
        ByteWrite {
            register: REG_V2_MODE,
            value: mode_byte,
        },
        ByteWrite {
            register: REG_V2_SPEED_A,
            value: speed,
        },
        ByteWrite {
            register: REG_V2_SPEED_B,
            value: speed,
        },
        ByteWrite {
            register: REG_V2_BRIGHTNESS,
            value: brightness,
        },
    ]
}

/// v2 color update. Empty and long lists build nothing.
///
/// # Errors
/// Returns [`PrepareError::ColorCount`] before any byte is built.
pub fn v2_color_command(colors: &[Rgb8]) -> Result<Vec<ByteWrite>, PrepareError> {
    let [color] = colors else {
        return Err(PrepareError::ColorCount);
    };
    Ok(color_writes(&[*color]))
}

/// `DeviceSaveMode`: the mode packet, then save `40 = 5A`. No color bytes.
#[must_use]
pub fn v2_save(mode: u8, speed: u8, brightness: u8) -> Vec<ByteWrite> {
    let mut writes = v2_mode_writes(mode, speed, brightness);
    push(&mut writes, REG_V2_SAVE, V2_SAVE);
    writes
}

/// Attempt every write. The count includes bytes whose transfer failed.
pub fn apply_writes<B: GalaxBus>(bus: &mut B, address: u8, writes: &[ByteWrite]) -> usize {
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
        ADDRESS_V1, ADDRESS_V1_LEGACY, ADDRESS_V2, ByteWrite, CARDS, COLOR_NONE, COLOR_PER_LED,
        DESCRIPTION_V1, DESCRIPTION_V2, FLAG_BRIGHTNESS, FLAG_MANUAL_SAVE, FLAG_PER_LED,
        FLAG_SPEED, NVIDIA_VENDOR, PrepareError, Protocol, REG_RED, REG_V1_MODE_1,
        REG_V2_BRIGHTNESS, REG_V2_MODE, REG_V2_SAVE, REG_V2_SPEED_A, REG_V2_SPEED_B, REG_V2_SYNC,
        V2_SAVE, VENDOR, ZONE_NAME, apply_writes, color_writes, detect, first_register, identity,
        match_pci, protocol, second_register, v1_active_mode, v1_command, v1_mode, v1_mode_writes,
        v1_uses_direct_color_call, v2_active_mode, v2_color_command, v2_mode, v2_mode_writes,
        v2_save,
    };
    use openrustygb_domain::Rgb8;

    fn at(write: ByteWrite, register: u8, value: u8) {
        assert_eq!((write.register, write.value), (register, value));
    }

    #[test]
    fn pci_identity_and_mode_indexes() {
        assert_eq!(CARDS.len(), 12);
        assert_eq!(CARDS[9].subdevice, 0x18CC);
        assert_eq!(second_register(0x50, 1), Some(1));
        assert!(detect(0x50, &[1, 8]).unwrap().returned);
        assert!(!identity(0x50, &[1]));
        assert!(!identity(0x50, &[1, 7]));
        assert_eq!(CARDS[0].address, ADDRESS_V1);
        assert_eq!((CARDS[0].device, CARDS[0].subdevice), (0x1F02, 0x12FE));
        assert_eq!(CARDS[10].address, ADDRESS_V2);
        assert_eq!((CARDS[10].device, CARDS[10].subdevice), (0x2C05, 0x205C));
        for (left, card) in CARDS.iter().enumerate() {
            for other in CARDS.iter().skip(left + 1) {
                assert_ne!(
                    (card.device, card.subdevice),
                    (other.device, other.subdevice)
                );
            }
        }
        let sg = match_pci(NVIDIA_VENDOR, 0x2206, NVIDIA_VENDOR, 0x1455).unwrap();
        assert_eq!(sg.address, ADDRESS_V1);
        assert!(match_pci(NVIDIA_VENDOR, 0x2206, 0x19DA, 0x1455).is_none());
        assert!(match_pci(0, 0x2206, NVIDIA_VENDOR, 0x1455).is_none());
        assert_eq!(protocol(ADDRESS_V1_LEGACY), Some(Protocol::V1));
        assert_eq!(protocol(ADDRESS_V2), Some(Protocol::V2));
        assert_eq!(first_register(ADDRESS_V1), Some(0x00));
        assert_eq!(first_register(0x49), None);
        assert_eq!(second_register(ADDRESS_V1, 0x27), None);
        assert_eq!(second_register(ADDRESS_V1_LEGACY, 0x27), Some(0x01));
        assert_eq!(second_register(ADDRESS_V1_LEGACY, 0x26), Some(0x01));
        assert_eq!(second_register(ADDRESS_V1_LEGACY, 0x30), None);
        assert_eq!(second_register(ADDRESS_V1_LEGACY, -1), None);

        assert!(identity(ADDRESS_V1, &[0x27]));
        assert!(identity(ADDRESS_V1, &[0x30]));
        assert!(identity(ADDRESS_V1, &[0x127]));
        assert!(!identity(ADDRESS_V1, &[0x26]));
        assert!(!identity(ADDRESS_V1, &[-1]));
        assert!(!identity(ADDRESS_V1, &[]));
        assert!(identity(ADDRESS_V1_LEGACY, &[0x27, 0x10]));
        assert!(identity(ADDRESS_V1_LEGACY, &[0x26, 0x20]));
        assert!(!identity(ADDRESS_V1_LEGACY, &[0x27, 0x11]));
        assert!(!identity(ADDRESS_V1_LEGACY, &[0x27]));
        assert!(!identity(ADDRESS_V1_LEGACY, &[0x30, 0x10]));
        assert!(identity(ADDRESS_V2, &[0x80]));
        assert!(!identity(ADDRESS_V2, &[0x81]));
        assert!(!identity(0x49, &[0x80]));

        let v1 = detect(ADDRESS_V1, &[0x27]).unwrap();
        assert_eq!(v1.protocol, Protocol::V1);
        assert!(!v1.returned);
        assert!(detect(ADDRESS_V1_LEGACY, &[0x27, 0x10]).is_some());
        assert!(!detect(ADDRESS_V1_LEGACY, &[0x27, 0x10]).unwrap().returned);
        let v2 = detect(ADDRESS_V2, &[0x80]).unwrap();
        assert!(v2.returned);
        assert!(detect(ADDRESS_V2, &[-1]).is_none());

        assert_eq!(v1_active_mode(0, 0x00, 0x01), 1);
        assert_eq!(v1_active_mode(0, 0x04, 0x00), 2);
        assert_eq!(v1_active_mode(0, 0x84, 0x02), 3);
        assert_eq!(v1_active_mode(0, 0x84, 0x40), 4);
        assert_eq!(v1_active_mode(2, 0x11, 0x22), 2);
        assert_eq!(v1_active_mode(0, 0x100, 0x101), 1);
        assert!(!v1_uses_direct_color_call(1));
        assert!(v1_uses_direct_color_call(0));
        assert_eq!(v2_active_mode(0x00, 0x01), 0);
        assert_eq!(v2_active_mode(0x00, 0x02), 1);
        assert_eq!(v2_active_mode(0x00, 0x16), 2);
        assert_eq!(v2_active_mode(0x01, 0x19), 3);
        assert_eq!(v2_active_mode(0x101, 0x02), 3);
        assert_eq!(v2_active_mode(0x00, 0x19), 4);
        assert_eq!(v2_active_mode(-1, 0x16), 2);

        let direct = v1_mode("direct").unwrap();
        assert_eq!(direct.value, 1);
        assert_eq!(direct.flags, FLAG_PER_LED);
        assert_eq!(v1_mode("cycle-breathing").unwrap().value, 4);
        assert_eq!(v1_mode("cycle-breathing").unwrap().color_mode, COLOR_NONE);
        let v2_direct = v2_mode("direct").unwrap();
        assert_eq!(v2_direct.speed_max, 0);
        assert_ne!(v2_direct.flags & FLAG_SPEED, 0);
        assert_eq!((v2_direct.brightness_min, v2_direct.brightness_max), (1, 3));
        assert_eq!(v2_mode("breathing").unwrap().speed_max, 0x09);
        assert_eq!(v2_mode("external-sync").unwrap().value, 3);
        assert_eq!(v2_mode("external-sync").unwrap().flags, FLAG_MANUAL_SAVE);
        assert_eq!(
            v2_mode("rainbow").unwrap().flags,
            FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_MANUAL_SAVE
        );
        assert_eq!(v2_mode("rainbow").unwrap().color_mode, COLOR_NONE);
        assert_eq!(v2_mode("off").unwrap().color_mode, COLOR_NONE);
        assert!(v1_mode("off").is_none());
        assert!(v2_mode("cycle-breathing").is_none());
        assert_eq!(VENDOR, "GALAX");
        assert_eq!(ZONE_NAME, "GPU");
        assert_eq!(DESCRIPTION_V1, "GALAX / KFA2 RTX GPU");
        assert_eq!(DESCRIPTION_V2, "GALAX RTX 40+ GPU");
        assert_eq!(v1_mode("direct").unwrap().color_mode, COLOR_PER_LED);
    }

    #[test]
    fn mode_and_color_bytes_match_the_native_switch() {
        let static_mode = v1_mode_writes(1);
        at(static_mode[0], REG_V1_MODE_1, 0x00);
        at(static_mode[1], 0x06, 0x01);
        at(v1_mode_writes(2)[0], REG_V1_MODE_1, 0x04);
        at(v1_mode_writes(2)[1], 0x06, 0x00);
        at(v1_mode_writes(3)[0], REG_V1_MODE_1, 0x84);
        at(v1_mode_writes(3)[1], 0x06, 0x02);
        at(v1_mode_writes(4)[0], REG_V1_MODE_1, 0x84);
        at(v1_mode_writes(4)[1], 0x06, 0x40);
        assert!(v1_mode_writes(0).is_empty());

        let color = Rgb8::new(0x11, 0x22, 0x33);
        let colors = color_writes(&[color]);
        at(colors[0], REG_RED, 0x11);
        at(colors[1], 0x03, 0x22);
        at(colors[2], 0x04, 0x33);
        let repeated = color_writes(&[color, Rgb8::new(1, 2, 3)]);
        assert_eq!(repeated.len(), 6);
        at(repeated[3], REG_RED, 1);
        assert!(color_writes(&[]).is_empty());
        let command = v1_command(3, &[color]).unwrap();
        assert_eq!(command.len(), 5);
        at(command[0], REG_V1_MODE_1, 0x84);
        at(command[4], 0x04, 0x33);
        assert_eq!(v1_command(1, &[]), Err(PrepareError::ColorCount));
        assert_eq!(v2_color_command(&[]), Err(PrepareError::ColorCount));

        let direct = v2_mode_writes(0, 0x10, 0x00);
        at(direct[0], REG_V2_SYNC, 0x00);
        at(direct[1], REG_V2_MODE, 0x01);
        at(direct[2], REG_V2_SPEED_A, 0x10);
        at(direct[3], REG_V2_SPEED_B, 0x10);
        at(direct[4], REG_V2_BRIGHTNESS, 0x00);
        at(v2_mode_writes(1, 9, 3)[1], REG_V2_MODE, 0x02);
        at(v2_mode_writes(2, 0, 1)[1], REG_V2_MODE, 0x16);
        let sync = v2_mode_writes(3, 4, 2);
        at(sync[0], REG_V2_SYNC, 0x01);
        at(sync[1], REG_V2_MODE, 0x01);
        at(v2_mode_writes(4, 0, 1)[1], REG_V2_MODE, 0x19);
        at(v2_mode_writes(9, 7, 8)[1], REG_V2_MODE, 0x01);
        let saved = v2_save(4, 0, 1);
        assert_eq!(saved.len(), 6);
        at(saved[5], REG_V2_SAVE, V2_SAVE);
        assert!(saved.iter().all(|write| write.register != REG_RED));
    }

    #[test]
    fn failed_byte_still_attempts_the_rest() {
        let packet = v1_mode_writes(1);
        let mut bus = Bus {
            fail: true,
            writes: Vec::new(),
        };
        assert_eq!(apply_writes(&mut bus, ADDRESS_V1, &packet), 2);
        assert_eq!(
            bus.writes,
            vec![(ADDRESS_V1, REG_V1_MODE_1, 0x00), (ADDRESS_V1, 0x06, 0x01)]
        );
        let saved = v2_save(0, 1, 2);
        assert_eq!(apply_writes(&mut bus, ADDRESS_V2, &saved), saved.len());
    }

    struct Bus {
        fail: bool,
        writes: Vec<(u8, u8, u8)>,
    }

    impl super::GalaxBus for Bus {
        type Error = &'static str;

        fn write_byte_data(
            &mut self,
            address: u8,
            register: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            self.writes.push((address, register, value));
            if self.fail { Err("nack") } else { Ok(()) }
        }
    }
}
