//! Gigabyte RGB Fusion 2 DRAM lighting (native `GigabyteRGBFusion2DRAMController`).
//!
//! The detector accepts a DRAM `SMBus` controller, then address `0x67`. A quick
//! write must succeed, byte `E1` is set to `01`, word `ED` must be `3282`, and
//! word `EB` must be `0800`. Six LEDs share one buffer. Direct mode is Pulse
//! with one LED enabled, and later Direct packets send only the first 15 bytes.
//! Speed is ignored. This crate does not open `SMBus`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

pub const SMBUS_ADDRESS: u8 = 0x67;
pub const LED_COUNT: usize = 6;
pub const LED_START: u8 = 0x20;
pub const APPLY_ADDR: u8 = 0x28;
pub const APPLY_ACTION: u8 = 0x0F;
pub const BLOCK_MAX: usize = 32;
pub const DIRECT_PREFIX: usize = 15;

pub const ENABLE_REG: u8 = 0xE1;
pub const ENABLE_VALUE: u8 = 0x01;
pub const REG_ED: u8 = 0xED;
pub const REG_EB: u8 = 0xEB;
pub const ID_ED: u16 = 0x3282;
pub const ID_EB: u16 = 0x0800;

pub const IDX_ENABLE: usize = 0x00;
pub const IDX_MODE: usize = 0x09;
pub const IDX_BRIGHTNESS: usize = 0x0A;
pub const IDX_BLUE: usize = 0x0C;
pub const IDX_GREEN: usize = 0x0D;
pub const IDX_RED: usize = 0x0E;

pub const MODE_OFF: u8 = 0x00;
pub const MODE_STATIC: u8 = 0x01;
pub const MODE_PULSE: u8 = 0x02;
pub const MODE_FLASH: u8 = 0x03;
pub const MODE_DIRECT: u8 = 0xFF;
pub const ALL_LEDS: u8 = 0x3F;

pub const BRIGHTNESS_MAX: u8 = 100;
pub const BRIGHTNESS_DEFAULT: u8 = 100;

pub const NAME: &str = "RGB Fusion 2 DRAM";
pub const VENDOR: &str = "Gigabyte";
pub const DESCRIPTION: &str = "RGB Fusion 2 DRAM Device";
pub const ZONE_NAME: &str = "DRAM";
pub const LED_NAME: &str = "DRAM LED";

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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectUpdate {
    pub block: Vec<u8>,
    pub apply: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectState {
    data: [u8; BLOCK_MAX],
    direct_initialized: bool,
}

impl Default for EffectState {
    fn default() -> Self {
        Self::new()
    }
}

impl EffectState {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            data: [0; BLOCK_MAX],
            direct_initialized: false,
        }
    }

    /// Speed is accepted by native `SetLEDEffect` and never stored.
    #[must_use]
    pub fn set_effect(
        &mut self,
        led: u32,
        mode: u8,
        brightness: u8,
        _speed: u8,
        color: Rgb8,
    ) -> EffectUpdate {
        let truncate = if mode == MODE_DIRECT {
            self.data[IDX_ENABLE] = direct_mask(led);
            self.data[16] = 1;
            self.data[22] = 2;
            self.data[29] = 1;
            self.data[30] = 1;
            let truncate = self.direct_initialized;
            self.direct_initialized = true;
            truncate
        } else {
            self.data[IDX_ENABLE] = ALL_LEDS;
            self.direct_initialized = false;
            false
        };
        self.data[IDX_MODE] = if mode == MODE_DIRECT {
            MODE_PULSE
        } else {
            mode
        };
        self.data[IDX_BRIGHTNESS] = brightness;
        self.data[IDX_BLUE] = color.b;
        self.data[IDX_GREEN] = color.g;
        self.data[IDX_RED] = color.r;
        let length = if truncate { DIRECT_PREFIX } else { BLOCK_MAX };
        EffectUpdate {
            block: self.data[..length].to_vec(),
            apply: APPLY_ACTION,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    ColorCount(usize),
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "RGB Fusion 2 DRAM Direct requires {LED_COUNT} colors, got {count}"
                )
            }
        }
    }
}

impl std::error::Error for PrepareError {}

#[derive(Debug)]
pub enum Error<E> {
    Address(u8),
    Prepare(PrepareError),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(address) => {
                write!(
                    formatter,
                    "RGB Fusion 2 DRAM accepts only SMBus address {address:#04X}"
                )
            }
            Self::Prepare(error) => write!(formatter, "{error}"),
            Self::Bus(error) => write!(
                formatter,
                "RGB Fusion 2 DRAM SMBus transfer failed: {error}"
            ),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

pub trait FusionBus {
    type Error;

    /// # Errors
    ///
    /// Returns the bus error when the quick write fails.
    fn write_quick(&mut self, address: u8) -> Result<(), Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the byte write fails.
    fn write_byte(&mut self, address: u8, command: u8, value: u8) -> Result<(), Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the word read fails.
    fn read_word(&mut self, address: u8, command: u8) -> Result<u16, Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the `SMBus` block write fails.
    fn write_block(&mut self, address: u8, command: u8, data: &[u8]) -> Result<(), Self::Error>;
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
pub fn mode_from_name(name: &str) -> Option<u8> {
    match name {
        "direct" => Some(MODE_DIRECT),
        "off" => Some(MODE_OFF),
        "static" => Some(MODE_STATIC),
        _ => None,
    }
}

/// Plans one Direct pass. The state is unchanged when `colors` is not six LEDs.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before any buffer change.
pub fn plan_direct(
    state: &mut EffectState,
    brightness: u8,
    colors: &[Rgb8],
) -> Result<Vec<EffectUpdate>, PrepareError> {
    if colors.len() != LED_COUNT {
        return Err(PrepareError::ColorCount(colors.len()));
    }
    let mut updates = Vec::with_capacity(LED_COUNT);
    for (led, color) in colors.iter().enumerate() {
        let led = u32::try_from(led).unwrap_or(0);
        updates.push(state.set_effect(led, MODE_DIRECT, brightness, 0, *color));
    }
    Ok(updates)
}

/// Identity probe. A failed quick write does not touch `E1`. A word `ED` other
/// than `3282` does not read `EB`. The enable write is attempted even when it fails.
#[must_use]
pub fn test_identity<B: FusionBus>(bus: &mut B, address: u8) -> bool {
    if bus.write_quick(address).is_err() {
        return false;
    }
    let _enable = bus.write_byte(address, ENABLE_REG, ENABLE_VALUE);
    match bus.read_word(address, REG_ED) {
        Ok(ID_ED) => matches!(bus.read_word(address, REG_EB), Ok(ID_EB)),
        _ => false,
    }
}

/// # Errors
///
/// Returns [`Error::Address`] before a transfer. A failed block write still
/// attempts the apply byte, and later LEDs are still attempted.
pub fn apply_updates<B: FusionBus>(
    bus: &mut B,
    address: u8,
    updates: &[EffectUpdate],
) -> Result<(), Error<B::Error>> {
    if address != SMBUS_ADDRESS {
        return Err(Error::Address(SMBUS_ADDRESS));
    }
    let mut first = None;
    for update in updates {
        let length = update.block.len().min(BLOCK_MAX);
        if let Err(error) = bus.write_block(address, LED_START, &update.block[..length])
            && first.is_none()
        {
            first = Some(error);
        }
        if let Err(error) = bus.write_byte(address, APPLY_ADDR, update.apply)
            && first.is_none()
        {
            first = Some(error);
        }
    }
    match first {
        Some(error) => Err(Error::Bus(error)),
        None => Ok(()),
    }
}

fn direct_mask(led: u32) -> u8 {
    if led < 8 { 1u8 << led } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Debug)]
    struct BusError;

    impl fmt::Display for BusError {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("bus")
        }
    }

    impl std::error::Error for BusError {}

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Kind {
        Quick,
        Byte,
        Word,
        Block,
    }

    struct Bus {
        log: Vec<(Kind, u8, u8, Vec<u8>)>,
        fail_quick: bool,
        fail_enable: bool,
        fail_block: bool,
        ed: Result<u16, BusError>,
        eb: Result<u16, BusError>,
    }

    impl Bus {
        fn matched() -> Self {
            Self {
                log: Vec::new(),
                fail_quick: false,
                fail_enable: false,
                fail_block: false,
                ed: Ok(ID_ED),
                eb: Ok(ID_EB),
            }
        }
    }

    impl FusionBus for Bus {
        type Error = BusError;

        fn write_quick(&mut self, address: u8) -> Result<(), Self::Error> {
            self.log.push((Kind::Quick, address, 0, Vec::new()));
            if self.fail_quick {
                Err(BusError)
            } else {
                Ok(())
            }
        }

        fn write_byte(&mut self, address: u8, command: u8, value: u8) -> Result<(), Self::Error> {
            self.log.push((Kind::Byte, address, command, vec![value]));
            if command == ENABLE_REG && self.fail_enable {
                Err(BusError)
            } else {
                Ok(())
            }
        }

        fn read_word(&mut self, address: u8, command: u8) -> Result<u16, Self::Error> {
            self.log.push((Kind::Word, address, command, Vec::new()));
            if command == REG_ED { self.ed } else { self.eb }
        }

        fn write_block(
            &mut self,
            address: u8,
            command: u8,
            data: &[u8],
        ) -> Result<(), Self::Error> {
            self.log
                .push((Kind::Block, address, command, data.to_vec()));
            if self.fail_block {
                Err(BusError)
            } else {
                Ok(())
            }
        }
    }

    fn color(index: u8) -> Rgb8 {
        Rgb8::new(index, index.wrapping_add(0x10), index.wrapping_add(0x20))
    }

    #[test]
    fn dram_bus_and_identity_follow_the_native_probe() {
        assert!(dram_smbus(0x1022, 0x790B));
        assert!(dram_smbus(0x8086, 0x7A23));
        assert!(!dram_smbus(0, 0x790B));
        assert!(!dram_smbus(0xFFFF, 0xFFFF));
        assert!(!dram_smbus(0x8086, 0x1234));
        assert_eq!(NAME, "RGB Fusion 2 DRAM");
        assert_eq!(VENDOR, "Gigabyte");
        assert_eq!(ZONE_NAME, "DRAM");
        assert_eq!(LED_NAME, "DRAM LED");
        assert_eq!(LED_COUNT, 6);
        assert_eq!(mode_from_name("static"), Some(MODE_STATIC));
        assert_eq!(mode_from_name("pulse"), None);

        let mut missing = Bus::matched();
        missing.fail_quick = true;
        assert!(!test_identity(&mut missing, SMBUS_ADDRESS));
        assert_eq!(missing.log.len(), 1);
        assert_eq!(missing.log[0].0, Kind::Quick);

        let mut wrong_ed = Bus::matched();
        wrong_ed.ed = Ok(0x1111);
        assert!(!test_identity(&mut wrong_ed, SMBUS_ADDRESS));
        assert!(wrong_ed.log.iter().any(|entry| entry.2 == ENABLE_REG));
        assert!(
            wrong_ed
                .log
                .iter()
                .any(|entry| entry.0 == Kind::Word && entry.2 == REG_ED)
        );
        assert!(wrong_ed.log.iter().all(|entry| entry.2 != REG_EB));

        let mut low_word = Bus::matched();
        low_word.eb = Ok(0x0801);
        assert!(!test_identity(&mut low_word, SMBUS_ADDRESS));
        assert!(low_word.log.iter().any(|entry| entry.2 == REG_EB));

        let mut enabled = Bus::matched();
        enabled.fail_enable = true;
        assert!(test_identity(&mut enabled, SMBUS_ADDRESS));
        assert!(
            enabled
                .log
                .iter()
                .any(|entry| entry.0 == Kind::Byte && entry.2 == ENABLE_REG)
        );
    }

    #[test]
    fn direct_truncates_after_the_first_led_and_static_keeps_stale_bytes() {
        let mut state = EffectState::new();
        let colors = [color(1), color(2), color(3), color(4), color(5), color(6)];
        assert!(matches!(
            plan_direct(&mut state, 100, &colors[..5]),
            Err(PrepareError::ColorCount(5))
        ));
        assert!(!state.direct_initialized);

        let first = state.set_effect(0, MODE_DIRECT, 100, 9, colors[0]);
        let mut expected = [0u8; 32];
        expected[0] = 0x01;
        expected[0x09] = MODE_PULSE;
        expected[0x0A] = 100;
        expected[0x0C] = colors[0].b;
        expected[0x0D] = colors[0].g;
        expected[0x0E] = colors[0].r;
        expected[16] = 1;
        expected[22] = 2;
        expected[29] = 1;
        expected[30] = 1;
        assert_eq!(first.block, expected);
        assert_eq!(first.apply, APPLY_ACTION);
        assert_eq!(
            state.set_effect(0, MODE_DIRECT, 255, 1, colors[0]).block,
            state.set_effect(0, MODE_DIRECT, 255, 99, colors[0]).block
        );

        let second = state.set_effect(1, MODE_DIRECT, BRIGHTNESS_DEFAULT, 0, colors[1]);
        assert_eq!(second.block.len(), DIRECT_PREFIX);
        assert_eq!(second.block[0], 0x02);
        assert_eq!(second.block[IDX_MODE], MODE_PULSE);
        assert_eq!(second.block[IDX_RED], colors[1].r);

        let after_direct = state.set_effect(0, MODE_STATIC, 50, 0, Rgb8::new(0xAA, 0, 0));
        assert_eq!(after_direct.block.len(), BLOCK_MAX);
        assert_eq!(after_direct.block[0], ALL_LEDS);
        assert_eq!(after_direct.block[IDX_MODE], MODE_STATIC);
        assert_eq!(after_direct.block[IDX_RED], 0xAA);
        assert_eq!(after_direct.block[16], 1);
        assert_eq!(after_direct.block[22], 2);
        assert_eq!(after_direct.block[29], 1);
        assert_eq!(after_direct.block[30], 1);

        let mut fresh = EffectState::new();
        let off = fresh.set_effect(3, MODE_OFF, 0, 4, Rgb8::BLACK);
        assert_eq!(off.block[0], ALL_LEDS);
        assert_eq!(off.block[IDX_MODE], MODE_OFF);
        assert_eq!(off.block[16], 0);
        assert_eq!(off.block.len(), BLOCK_MAX);
        let flash = fresh.set_effect(0, MODE_FLASH, BRIGHTNESS_MAX, 0, colors[0]);
        assert_eq!(flash.block[IDX_MODE], MODE_FLASH);
        assert_eq!(flash.block[0], ALL_LEDS);
    }

    #[test]
    fn apply_sends_the_block_and_the_apply_byte_when_the_block_fails() {
        let mut state = EffectState::new();
        let colors = [color(1), color(2), color(3), color(4), color(5), color(6)];
        let updates = plan_direct(&mut state, BRIGHTNESS_DEFAULT, &colors).expect("plan");
        assert_eq!(updates.len(), LED_COUNT);
        assert_eq!(updates[0].block.len(), BLOCK_MAX);
        assert_eq!(updates[1].block.len(), DIRECT_PREFIX);
        assert_eq!(updates[5].block[0], 1u8 << 5);

        let mut bus = Bus::matched();
        assert!(matches!(
            apply_updates(&mut bus, 0x66, &updates),
            Err(Error::Address(0x67))
        ));
        assert!(bus.log.iter().all(|entry| entry.0 != Kind::Block));

        apply_updates(&mut bus, SMBUS_ADDRESS, &updates[..1]).expect("one");
        assert_eq!(bus.log.last().expect("apply").0, Kind::Byte);
        assert_eq!(bus.log.last().expect("apply").2, APPLY_ADDR);
        assert_eq!(bus.log.last().expect("apply").3, vec![APPLY_ACTION]);

        bus.fail_block = true;
        let before = bus.log.len();
        assert!(apply_updates(&mut bus, SMBUS_ADDRESS, &updates[1..2]).is_err());
        let added = &bus.log[before..];
        assert_eq!(added.len(), 2);
        assert_eq!(added[0].0, Kind::Block);
        assert_eq!(added[0].2, LED_START);
        assert_eq!(added[0].3, updates[1].block);
        assert_eq!(added[1].2, APPLY_ADDR);
    }
}
