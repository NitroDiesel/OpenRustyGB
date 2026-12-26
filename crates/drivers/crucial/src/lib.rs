//! Crucial Ballistix DRAM lighting (native `CrucialController`).
//!
//! The detector accepts an `IF_DRAM_SMBUS` controller, probes eight addresses,
//! and may remap modules through address `0x27`. A 16-bit register is selected
//! by a byte-swapped word write at command `0x00`. Direct mode sends three
//! 8-byte blocks. Effect mode writes one LED at a time. This crate does not
//! open `SMBus`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

pub const ADDRESSES: [u8; 8] = [0x39, 0x3A, 0x3B, 0x3C, 0x20, 0x21, 0x22, 0x23];
pub const REMAP_ADDRESS: u8 = 0x27;
pub const LED_COUNT: usize = 8;
pub const SELECT_COMMAND: u8 = 0x00;
pub const WRITE_COMMAND: u8 = 0x01;
pub const BLOCK_COMMAND: u8 = 0x03;
pub const READ_COMMAND: u8 = 0x81;
pub const EFFECT_SPEED: u8 = 0x10;
pub const DIRECT_MODE: u16 = 0xFFFF;
pub const MODE_STATIC: u8 = 0xCF;
pub const REMAP_DELAY_MS: u64 = 1;

pub const REG_VERSION: u16 = 0x1000;
pub const REG_MICRON_1: u16 = 0x1025;
pub const REG_MICRON_2: u16 = 0x1030;
pub const MICRON_LEN: usize = 16;

pub const NAME: &str = "Crucial DRAM";
pub const VENDOR: &str = "Crucial";
pub const DESCRIPTION: &str = "Crucial DRAM Device";
pub const ZONE_NAME: &str = "DRAM";
pub const ACTIVE_MODE: usize = 0;

/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR` (`1 << 5`).
pub const MODE_FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;

/// DRAM `SMBus` pairs from `IF_DRAM_SMBUS`. Vendor `0` and `FFFF/FFFF` do not match.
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegWrite {
    pub register: u16,
    pub value: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlockWrite {
    pub register: u16,
    pub data: [u8; LED_COUNT],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Transfer {
    ReadByte,
    ReadByteData { command: u8 },
    WriteWord { command: u8, value: u16 },
    WriteByte { command: u8, value: u8 },
    WriteBlock { command: u8, data: Vec<u8> },
}

#[must_use]
pub const fn register_word(register: u16) -> u16 {
    register.swap_bytes()
}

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

#[must_use]
pub fn accepts_address(address: u8) -> bool {
    ADDRESSES.contains(&address)
}

#[must_use]
pub fn mode_from_name(name: &str) -> Option<u16> {
    match name {
        "direct" => Some(DIRECT_MODE),
        "shift" => Some(0x1F),
        "gradient-shift" => Some(0x2F),
        "fill" => Some(0x3F),
        "stack" => Some(0x4F),
        "double-stack" => Some(0x5F),
        "breathing" => Some(0x6F),
        "motion-point" => Some(0x7F),
        "inside-out" => Some(0x8F),
        "color-step" => Some(0x9F),
        "water-wave" => Some(0xAF),
        "flashing" => Some(0xBF),
        "static" => Some(u16::from(MODE_STATIC)),
        _ => None,
    }
}

#[must_use]
pub fn led_name(index: usize) -> String {
    format!("DRAM LED {index}")
}

#[must_use]
pub fn micron_name(bytes: &[u8]) -> bool {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    bytes.get(..end) == Some(b"Micron".as_slice())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    ColorCount(usize),
    Address(u8),
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "Crucial DRAM requires {LED_COUNT} colors, got {count}"
                )
            }
            Self::Address(address) => {
                write!(
                    formatter,
                    "Crucial DRAM address {address:#04X} is not in the probe list"
                )
            }
        }
    }
}

impl std::error::Error for PrepareError {}

fn require_colors(colors: &[Rgb8]) -> Result<(), PrepareError> {
    if colors.len() == LED_COUNT {
        Ok(())
    } else {
        Err(PrepareError::ColorCount(colors.len()))
    }
}

/// # Errors
///
/// Returns [`PrepareError::Address`] when `text` is not one of the eight probe addresses.
pub fn parse_address(text: &str) -> Result<u8, PrepareError> {
    let hex = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    let value = u8::from_str_radix(hex, 16).map_err(|_| PrepareError::Address(0))?;
    if accepts_address(value) {
        Ok(value)
    } else {
        Err(PrepareError::Address(value))
    }
}

/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` does not hold eight colors.
pub fn direct_blocks(colors: &[Rgb8]) -> Result<[BlockWrite; 3], PrepareError> {
    require_colors(colors)?;
    let mut red = [0; LED_COUNT];
    let mut green = [0; LED_COUNT];
    let mut blue = [0; LED_COUNT];
    for (index, color) in colors.iter().enumerate() {
        red[index] = color.r;
        green[index] = color.g;
        blue[index] = color.b;
    }
    Ok([
        BlockWrite {
            register: 0x8300,
            data: red,
        },
        BlockWrite {
            register: 0x8340,
            data: green,
        },
        BlockWrite {
            register: 0x8380,
            data: blue,
        },
    ])
}

fn effect_led(index: usize, color: Rgb8) -> [RegWrite; 8] {
    let mask = 1_u8 << index;
    [
        RegWrite {
            register: 0x82E9,
            value: mask,
        },
        RegWrite {
            register: 0x82EA,
            value: 0x00,
        },
        RegWrite {
            register: 0x82EB,
            value: 0x00,
        },
        RegWrite {
            register: 0x82EC,
            value: 0x00,
        },
        RegWrite {
            register: 0x82ED,
            value: color.r,
        },
        RegWrite {
            register: 0x82EE,
            value: color.g,
        },
        RegWrite {
            register: 0x82EF,
            value: color.b,
        },
        RegWrite {
            register: 0x82F0,
            value: 0x01,
        },
    ]
}

/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` does not hold eight colors.
pub fn effect_color_writes(colors: &[Rgb8]) -> Result<Vec<RegWrite>, PrepareError> {
    require_colors(colors)?;
    let mut writes = Vec::with_capacity(LED_COUNT * 8);
    for (index, color) in colors.iter().enumerate() {
        writes.extend(effect_led(index, *color));
    }
    Ok(writes)
}

#[must_use]
pub fn effect_mode_writes(mode: u8) -> Vec<RegWrite> {
    vec![
        RegWrite {
            register: 0x820F,
            value: mode,
        },
        RegWrite {
            register: 0x82EE,
            value: 0x00,
        },
        RegWrite {
            register: 0x82EF,
            value: EFFECT_SPEED,
        },
        RegWrite {
            register: 0x82F0,
            value: 0x84,
        },
    ]
}

#[must_use]
pub fn brightness_writes(brightness: u8) -> Vec<RegWrite> {
    vec![
        RegWrite {
            register: 0x82EE,
            value: 0xFF,
        },
        RegWrite {
            register: 0x82EF,
            value: brightness,
        },
        RegWrite {
            register: 0x82F0,
            value: 0x83,
        },
    ]
}

/// `DeviceUpdateLEDs`. Direct sends only the color blocks. Static sends effect
/// colors and then the mode. Other effects send colors only.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before any register is selected.
pub fn led_update(mode: u16, colors: &[Rgb8]) -> Result<Update, PrepareError> {
    require_colors(colors)?;
    if mode == DIRECT_MODE {
        return Ok(Update::Direct(direct_blocks(colors)?));
    }
    let mut writes = effect_color_writes(colors)?;
    if mode == u16::from(MODE_STATIC) {
        writes.extend(effect_mode_writes(MODE_STATIC));
    }
    Ok(Update::Effect(writes))
}

/// `DeviceUpdateMode`. Direct sends static mode first, then effect colors.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before any register is selected.
pub fn mode_update(mode: u16, colors: &[Rgb8]) -> Result<Vec<RegWrite>, PrepareError> {
    require_colors(colors)?;
    if mode == DIRECT_MODE {
        let mut writes = effect_mode_writes(MODE_STATIC);
        writes.extend(effect_color_writes(colors)?);
        return Ok(writes);
    }
    let mut writes = effect_color_writes(colors)?;
    let wire = u8::try_from(mode).unwrap_or(0);
    writes.extend(effect_mode_writes(wire));
    Ok(writes)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Update {
    Direct([BlockWrite; 3]),
    Effect(Vec<RegWrite>),
}

#[must_use]
pub fn remap_writes(slot: u8, address: u8) -> Vec<RegWrite> {
    vec![
        RegWrite {
            register: 0x82EE,
            value: slot,
        },
        RegWrite {
            register: 0x82EF,
            value: address << 1,
        },
        RegWrite {
            register: 0x82F0,
            value: 0xF0,
        },
    ]
}

pub trait CrucialBus {
    type Error;

    /// # Errors
    ///
    /// Returns the bus error when the receive-byte fails.
    fn read_byte(&mut self, address: u8) -> Result<u8, Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the byte-data read fails.
    fn read_byte_data(&mut self, address: u8, command: u8) -> Result<u8, Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the byte-data write fails.
    fn write_byte_data(&mut self, address: u8, command: u8, value: u8) -> Result<(), Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the word-data write fails.
    fn write_word_data(&mut self, address: u8, command: u8, value: u16) -> Result<(), Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the block write fails. Native falls back only
    /// when this call returns `-1`.
    fn write_block_data(
        &mut self,
        address: u8,
        command: u8,
        data: &[u8],
    ) -> Result<(), Self::Error>;
}

fn select<B: CrucialBus>(bus: &mut B, address: u8, register: u16) {
    drop(bus.write_word_data(address, SELECT_COMMAND, register_word(register)));
}

fn write_register<B: CrucialBus>(bus: &mut B, address: u8, write: RegWrite) {
    select(bus, address, write.register);
    drop(bus.write_byte_data(address, WRITE_COMMAND, write.value));
}

/// Sends direct blocks. A failed block write falls back to command `0x01` bytes
/// and does not stop the later channels.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before any transfer.
pub fn apply_direct<B: CrucialBus>(
    bus: &mut B,
    address: u8,
    colors: &[Rgb8],
) -> Result<(), PrepareError> {
    for block in direct_blocks(colors)? {
        select(bus, address, block.register);
        if bus
            .write_block_data(address, BLOCK_COMMAND, &block.data)
            .is_err()
        {
            for byte in block.data {
                drop(bus.write_byte_data(address, WRITE_COMMAND, byte));
            }
        }
    }
    Ok(())
}

/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before any transfer.
pub fn apply_effect<B: CrucialBus>(
    bus: &mut B,
    address: u8,
    writes: &[RegWrite],
    colors: &[Rgb8],
) -> Result<(), PrepareError> {
    require_colors(colors)?;
    for write in writes {
        write_register(bus, address, *write);
    }
    Ok(())
}

fn read_register<B: CrucialBus>(bus: &mut B, address: u8, register: u16) -> u8 {
    select(bus, address, register);
    bus.read_byte_data(address, READ_COMMAND).unwrap_or(0xFF)
}

fn read_micron<B: CrucialBus>(bus: &mut B, address: u8, base: u16) -> bool {
    let mut bytes = [0; MICRON_LEN];
    for (offset, byte) in bytes.iter_mut().enumerate() {
        *byte = read_register(bus, address, base + u16::try_from(offset).unwrap_or(0));
    }
    micron_name(&bytes)
}

/// Native `TestForCrucialController`.
///
/// A failed receive-byte stops the probe. The `0xA0` through `0xAF` reads always
/// finish once that byte succeeds. The second Micron window is read only when
/// the first window does not match.
pub fn test_for_controller<B: CrucialBus>(bus: &mut B, address: u8) -> bool {
    if bus.read_byte(address).is_err() {
        return false;
    }
    let mut pass = true;
    for command in 0xA0u8..=0xAF {
        let value = bus.read_byte_data(address, command).unwrap_or(0xFF);
        if value != command - 0xA0 {
            pass = false;
        }
    }
    if !pass {
        return false;
    }
    if read_micron(bus, address, REG_MICRON_1) {
        return true;
    }
    read_micron(bus, address, REG_MICRON_2)
}

/// Native slot remap. A failed read of address `0x27` stops the remaining slots.
/// The native detector also waits 1 ms after each slot. This function does not.
pub fn remap_slots<B: CrucialBus>(bus: &mut B) {
    let mut next = 0_usize;
    for slot in 0..4_u8 {
        if bus.read_byte(REMAP_ADDRESS).is_err() {
            break;
        }
        let mut chosen = None;
        while next < ADDRESSES.len() {
            let address = ADDRESSES[next];
            next += 1;
            if bus.read_byte(address).is_err() {
                chosen = Some(address);
                break;
            }
        }
        if let Some(address) = chosen {
            for write in remap_writes(slot, address) {
                write_register(bus, REMAP_ADDRESS, write);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ACTIVE_MODE, ADDRESSES, BLOCK_COMMAND, CrucialBus, DESCRIPTION, DIRECT_MODE, DRAM_SMBUS,
        EFFECT_SPEED, LED_COUNT, MODE_FLAG_HAS_PER_LED_COLOR, MODE_STATIC, NAME, READ_COMMAND,
        REG_MICRON_1, REG_MICRON_2, REMAP_ADDRESS, SELECT_COMMAND, VENDOR, WRITE_COMMAND,
        ZONE_NAME, apply_direct, dram_smbus, effect_color_writes, effect_mode_writes, led_name,
        led_update, micron_name, mode_from_name, mode_update, register_word, remap_slots,
        remap_writes, test_for_controller,
    };
    use openrustygb_domain::Rgb8;

    #[derive(Clone, Debug, Eq, PartialEq)]
    enum Op {
        ReadByte(u8),
        ReadData(u8, u8),
        Word(u8, u16),
        Byte(u8, u8),
        Block(u8, Vec<u8>),
    }

    #[allow(clippy::struct_excessive_bools)]
    struct Bus {
        ops: Vec<Op>,
        identity_ok: bool,
        bridge_ok: bool,
        data: u8,
        data_miss: bool,
        micron: Vec<u8>,
        micron_at: usize,
        block_ok: bool,
        present: Vec<u8>,
    }

    impl Bus {
        fn idle() -> Self {
            Self {
                ops: Vec::new(),
                identity_ok: true,
                bridge_ok: false,
                data: 0,
                data_miss: false,
                micron: b"Micron\0.........".to_vec(),
                micron_at: 0,
                block_ok: true,
                present: Vec::new(),
            }
        }
    }

    impl CrucialBus for Bus {
        type Error = &'static str;

        fn read_byte(&mut self, address: u8) -> Result<u8, Self::Error> {
            self.ops.push(Op::ReadByte(address));
            if address == REMAP_ADDRESS {
                return if self.bridge_ok { Ok(0) } else { Err("nack") };
            }
            if self.present.contains(&address) || self.identity_ok {
                return Ok(0);
            }
            Err("nack")
        }

        fn read_byte_data(&mut self, _address: u8, command: u8) -> Result<u8, Self::Error> {
            self.ops.push(Op::ReadData(command, self.data));
            if command == READ_COMMAND {
                let byte = self.micron.get(self.micron_at).copied().unwrap_or(0);
                self.micron_at += 1;
                return Ok(byte);
            }
            if self.data_miss {
                return Ok(0xFF);
            }
            Ok(command.wrapping_sub(0xA0))
        }

        fn write_byte_data(
            &mut self,
            _address: u8,
            command: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            self.ops.push(Op::Byte(command, value));
            Ok(())
        }

        fn write_word_data(
            &mut self,
            _address: u8,
            command: u8,
            value: u16,
        ) -> Result<(), Self::Error> {
            self.ops.push(Op::Word(command, value));
            Ok(())
        }

        fn write_block_data(
            &mut self,
            _address: u8,
            command: u8,
            data: &[u8],
        ) -> Result<(), Self::Error> {
            self.ops.push(Op::Block(command, data.to_vec()));
            if self.block_ok { Ok(()) } else { Err("nack") }
        }
    }

    fn colors() -> [Rgb8; 8] {
        [
            Rgb8::new(0x10, 0x20, 0x30),
            Rgb8::new(0x11, 0x21, 0x31),
            Rgb8::new(0x12, 0x22, 0x32),
            Rgb8::new(0x13, 0x23, 0x33),
            Rgb8::new(0x14, 0x24, 0x34),
            Rgb8::new(0x15, 0x25, 0x35),
            Rgb8::new(0x16, 0x26, 0x36),
            Rgb8::new(0x17, 0x27, 0x37),
        ]
    }

    #[test]
    fn direct_blocks_and_effect_mode_keep_native_order() {
        let zones = colors();
        let blocks = super::direct_blocks(&zones).unwrap();
        assert_eq!(blocks[0].register, 0x8300);
        assert_eq!(
            blocks[0].data,
            [0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17]
        );
        assert_eq!(blocks[1].register, 0x8340);
        assert_eq!(blocks[1].data[0], 0x20);
        assert_eq!(blocks[2].register, 0x8380);
        assert_eq!(blocks[2].data[7], 0x37);
        assert!(super::direct_blocks(&zones[..7]).is_err());

        let effect = effect_color_writes(&zones).unwrap();
        assert_eq!(
            effect[0],
            super::RegWrite {
                register: 0x82E9,
                value: 0x01
            }
        );
        assert_eq!(
            effect[4],
            super::RegWrite {
                register: 0x82ED,
                value: 0x10
            }
        );
        assert_eq!(
            effect[5],
            super::RegWrite {
                register: 0x82EE,
                value: 0x20
            }
        );
        assert_eq!(
            effect[6],
            super::RegWrite {
                register: 0x82EF,
                value: 0x30
            }
        );
        assert_eq!(
            effect[56],
            super::RegWrite {
                register: 0x82E9,
                value: 0x80
            }
        );
        assert_eq!(register_word(0x82EE), 0xEE82);
        assert_eq!(register_word(0x8300), 0x0083);

        let mode = effect_mode_writes(MODE_STATIC);
        assert_eq!(mode[0].value, MODE_STATIC);
        assert_eq!(mode[2].value, EFFECT_SPEED);
        assert_eq!(mode[3].value, 0x84);

        let static_leds = match led_update(u16::from(MODE_STATIC), &zones).unwrap() {
            super::Update::Effect(writes) => writes,
            super::Update::Direct(_) => panic!("static is an effect update"),
        };
        assert_eq!(static_leds.len(), effect.len() + mode.len());
        assert_eq!(*static_leds.last().unwrap(), mode[3]);
        assert!(matches!(
            led_update(DIRECT_MODE, &zones).unwrap(),
            super::Update::Direct(_)
        ));

        let direct_mode = mode_update(DIRECT_MODE, &zones).unwrap();
        assert_eq!(direct_mode[0].register, 0x820F);
        assert_eq!(direct_mode[0].value, MODE_STATIC);
        assert_eq!(direct_mode[4].register, 0x82E9);
        let shift_mode = mode_update(0x1F, &zones).unwrap();
        assert_eq!(shift_mode[0].register, 0x82E9);
        assert_eq!(shift_mode[shift_mode.len() - 4].value, 0x1F);

        assert_eq!(mode_from_name("direct"), Some(DIRECT_MODE));
        assert_eq!(mode_from_name("water-wave"), Some(0xAF));
        assert!(mode_from_name("rainbow").is_none());
        assert_eq!(led_name(3), "DRAM LED 3");
        assert_eq!(NAME, "Crucial DRAM");
        assert_eq!(VENDOR, "Crucial");
        assert_eq!(DESCRIPTION, "Crucial DRAM Device");
        assert_eq!(ZONE_NAME, "DRAM");
        assert_eq!(LED_COUNT, 8);
        assert_eq!(ACTIVE_MODE, 0);
        assert_eq!(MODE_FLAG_HAS_PER_LED_COLOR, 1 << 5);
        assert!(!super::brightness_writes(40).is_empty());
    }

    #[test]
    fn identity_reads_every_aura_byte_and_micron_window() {
        assert!(micron_name(b"Micron\0extra"));
        assert!(!micron_name(b"MicronX\0"));
        assert!(dram_smbus(0x1022, 0x790B));
        assert!(dram_smbus(0x8086, 0x7F23));
        assert!(!dram_smbus(0, 0));
        assert!(!dram_smbus(0xFFFF, 0xFFFF));
        assert_eq!(DRAM_SMBUS.len(), 12);
        assert_eq!(ADDRESSES[0], 0x39);
        assert_eq!(ADDRESSES[4], 0x20);

        let mut dead = Bus {
            identity_ok: false,
            ..Bus::idle()
        };
        assert!(!test_for_controller(&mut dead, 0x39));
        assert_eq!(dead.ops, vec![Op::ReadByte(0x39)]);

        let mut miss = Bus {
            data_miss: true,
            ..Bus::idle()
        };
        assert!(!test_for_controller(&mut miss, 0x39));
        assert_eq!(
            miss.ops
                .iter()
                .filter(|op| matches!(op, Op::ReadData(_, _)))
                .count(),
            16
        );
        assert!(!miss.ops.iter().any(|op| matches!(op, Op::Word(_, _))));

        let mut first = Bus::idle();
        assert!(test_for_controller(&mut first, 0x20));
        let words = first
            .ops
            .iter()
            .filter(|op| matches!(op, Op::Word(_, _)))
            .count();
        assert_eq!(words, 16);
        assert!(first.ops.iter().any(|op| matches!(
            op,
            Op::Word(SELECT_COMMAND, word) if *word == register_word(REG_MICRON_1)
        )));

        let mut second = Bus {
            micron: b"Other\0Micron\0....".to_vec(),
            ..Bus::idle()
        };
        // The first window is not Micron, so the second window is read.
        second.micron = b"XXXXXX\0........Micron\0".to_vec();
        assert!(!micron_name(&second.micron[..16]));
        second.micron = {
            let mut bytes = vec![b'X'; 16];
            bytes.extend(b"Micron\0");
            bytes
        };
        assert!(test_for_controller(&mut second, 0x21));
        assert!(
            second
                .ops
                .iter()
                .any(|op| matches!(op, Op::Word(_, word) if *word == register_word(REG_MICRON_2)))
        );
    }

    #[test]
    fn block_failure_falls_back_and_remap_stops_on_a_missing_bridge() {
        let zones = colors();
        let mut bus = Bus {
            block_ok: false,
            ..Bus::idle()
        };
        apply_direct(&mut bus, 0x39, &zones).unwrap();
        assert_eq!(
            bus.ops
                .iter()
                .filter(|op| matches!(op, Op::Block(BLOCK_COMMAND, _)))
                .count(),
            3
        );
        let fallback = bus
            .ops
            .iter()
            .filter(|op| matches!(op, Op::Byte(WRITE_COMMAND, _)))
            .count();
        assert_eq!(fallback, 24);
        assert!(
            bus.ops
                .windows(2)
                .any(|pair| matches!(pair, [Op::Block(_, _), Op::Byte(WRITE_COMMAND, 0x10)]))
        );

        let mut quiet = Bus {
            identity_ok: false,
            bridge_ok: false,
            ..Bus::idle()
        };
        remap_slots(&mut quiet);
        assert_eq!(quiet.ops, vec![Op::ReadByte(REMAP_ADDRESS)]);

        let mut open = Bus {
            identity_ok: false,
            bridge_ok: true,
            present: vec![0x39],
            ..Bus::idle()
        };
        remap_slots(&mut open);
        let writes = remap_writes(0, 0x3A);
        assert_eq!(writes[0].value, 0);
        assert_eq!(writes[1].value, 0x3A << 1);
        assert_eq!(writes[2].value, 0xF0);
        assert!(
            open.ops
                .iter()
                .any(|op| matches!(op, Op::Byte(WRITE_COMMAND, 0x74)))
        );
    }
}
