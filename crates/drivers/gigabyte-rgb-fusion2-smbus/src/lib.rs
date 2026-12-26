//! Gigabyte RGB Fusion 2 `SMBus` motherboard lighting.
//!
//! The detector matches a built-in board list, an `IF_MOBO_SMBUS` controller
//! with Gigabyte subsystem `1458`, and a bus name that does not contain
//! `dmdc`. It does not write settings. Lighting uses address `0x68`. This
//! crate does not open `SMBus`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// Controller address. Writes ignore any other address passed to the constructor.
pub const ADDRESS: u8 = 0x68;
/// Quick-write value `I2C_SMBUS_WRITE`.
pub const SMBUS_WRITE: u8 = 0x00;
/// Apply register.
pub const APPLY_REGISTER: u8 = 0x17;
/// Apply word `0x01FF`.
pub const APPLY_WORD: u16 = 0x01FF;
/// First paired LED register. Pairs step by 2.
pub const LED_START: u8 = 0x20;
/// Protocol slot count.
pub const LED_COUNT: usize = 10;
/// Bytes in one slot.
pub const SLOT_LEN: usize = 16;
/// Bytes written for a slot pair.
pub const BLOCK_LEN: usize = 32;
/// Gigabyte subsystem vendor.
pub const GIGABYTE_SUBSYSTEM: u16 = 0x1458;
/// DMI manufacturer.
pub const MANUFACTURER: &str = "Gigabyte Technology Co., Ltd.";
/// Product vendor string.
pub const VENDOR: &str = "Gigabyte";
/// Device description.
pub const DESCRIPTION: &str = "RGB Fusion 2 SMBus";
/// `GetDeviceMode` result. The constructor stores it as the active mode.
pub const ACTIVE_MODE: usize = 0;

/// Pulse.
pub const MODE_PULSE: u8 = 0x01;
/// Music. The effect switch does not special-case it.
pub const MODE_MUSIC: u8 = 0x02;
/// Color cycle.
pub const MODE_COLOR_CYCLE: u8 = 0x03;
/// Static, labeled Direct.
pub const MODE_STATIC: u8 = 0x04;
/// Flashing.
pub const MODE_FLASHING: u8 = 0x05;
/// Transition. The effect switch does not special-case it.
pub const MODE_TRANSITION: u8 = 0x09;
/// Digital wave.
pub const MODE_DIGITAL_WAVE: u8 = 0x0A;
/// Digital A.
pub const MODE_DIGITAL_A: u8 = 0x0B;
/// Digital B.
pub const MODE_DIGITAL_B: u8 = 0x0C;
/// Digital C.
pub const MODE_DIGITAL_C: u8 = 0x0D;
/// Digital D.
pub const MODE_DIGITAL_D: u8 = 0x0F;
/// Digital E.
pub const MODE_DIGITAL_E: u8 = 0x10;
/// Digital F.
pub const MODE_DIGITAL_F: u8 = 0x11;
/// Digital G.
pub const MODE_DIGITAL_G: u8 = 0x12;

/// Pulse and color-cycle fast speed. Also the maximum in that inverted range.
pub const SPEED_FAST: u16 = 0x01;
/// Pulse and color-cycle default speed.
pub const SPEED_NORMAL: u16 = 0x02;
/// Pulse and color-cycle slow speed. Also the minimum in that inverted range.
pub const SPEED_SLOW: u16 = 0x04;
/// Shared digital default speed.
pub const DIGITAL_SPEED: u16 = 0x91;
/// Shared digital minimum. Larger than the maximum.
pub const DIGITAL_SPEED_MIN: u16 = 0xE6;
/// Shared digital maximum.
pub const DIGITAL_SPEED_MAX: u16 = 0x32;
/// Brightness maximum.
pub const BRIGHTNESS_MAX: u8 = 0x64;
/// Brightness minimum.
pub const BRIGHTNESS_MIN: u8 = 0x0F;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_HAS_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_HAS_BRIGHTNESS: u32 = 1 << 4;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;

const IDX_MODE: usize = 0x01;
const IDX_BRIGHTNESS: usize = 0x02;
const IDX_BLUE: usize = 0x04;
const IDX_GREEN: usize = 0x05;
const IDX_RED: usize = 0x06;
const IDX_TIMER_1_LSB: usize = 0x08;
const IDX_TIMER_1_MSB: usize = 0x09;
const IDX_TIMER_2_LSB: usize = 0x0A;
const IDX_TIMER_2_MSB: usize = 0x0B;
const IDX_TIMER_3_LSB: usize = 0x0C;
const IDX_TIMER_3_MSB: usize = 0x0D;
const IDX_OPT_1: usize = 0x0E;
const IDX_OPT_2: usize = 0x0F;

/// Built-in motherboard names. Matching is exact.
pub const BOARDS: [&str; 21] = [
    "B450 AORUS ELITE",
    "B450 AORUS ELITE V2",
    "B450 AORUS M",
    "B450 AORUS PRO WIFI-CF",
    "B450 AORUS PRO-CF",
    "B450 AORUS PRO-CF4",
    "B450 I AORUS PRO WIFI-CF",
    "B450M DS3H-CF",
    "X299 DESIGNARE EX-CF",
    "X399 AORUS XTREME-CF",
    "X399 DESIGNARE EX-CF",
    "X470 AORUS GAMING 5 WIFI",
    "X470 AORUS GAMING 5 WIFI-CF",
    "X470 AORUS GAMING 7 WIFI-CF",
    "X470 AORUS GAMING 7 WIFI-50-CF",
    "X470 AORUS ULTRA GAMING",
    "X470 AORUS ULTRA GAMING-CF",
    "B360M AORUS Gaming 3-CF",
    "B360 AORUS GAMING 3 WIFI-CF",
    "Z370 AORUS Gaming 5-CF",
    "Z370 AORUS Ultra Gaming-CF",
];

/// Zone and LED labels. Repeated `???` entries are separate slots.
pub const ZONE_NAMES: [&str; LED_COUNT] = [
    "CPU",
    "???",
    "Motherboard Logo",
    "Case Rear",
    "Case",
    "???",
    "???",
    "ARGB Header 1",
    "ARGB Header 2",
    "???",
];

/// `IF_MOBO_SMBUS` device ids, excluding vendor `0` and `FFFF/FFFF`.
pub const MOBO_SMBUS: [(u16, u16); 12] = [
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

/// UI mode metadata.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// Wire mode.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// Speed minimum.
    pub speed_min: u16,
    /// Speed default. Direct leaves this at 0.
    pub speed: u16,
    /// Speed maximum.
    pub speed_max: u16,
    /// Brightness minimum. Modes without the field leave this at 0.
    pub brightness_min: u8,
    /// Brightness default.
    pub brightness: u8,
    /// Brightness maximum.
    pub brightness_max: u8,
}

/// One `SMBus` transfer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Transfer {
    /// 32-byte block at a pair register.
    Block {
        /// Register.
        command: u8,
        /// Pair payload. The even slot is first.
        data: [u8; BLOCK_LEN],
    },
    /// Apply word.
    Word {
        /// Register.
        command: u8,
        /// Little-endian word value.
        value: u16,
    },
}

/// Ten 16-byte slots. Native starts them at zero.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LedBank {
    slots: [[u8; SLOT_LEN]; LED_COUNT],
}

impl Default for LedBank {
    fn default() -> Self {
        Self {
            slots: [[0; SLOT_LEN]; LED_COUNT],
        }
    }
}

/// Rejected before a transfer is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Slot index is outside 0 through 9.
    Slot,
    /// More than ten colors would write past the slot array.
    ColorCount,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Slot => "RGB Fusion 2 SMBus slot is outside 0 through 9",
            Self::ColorCount => "RGB Fusion 2 SMBus update has more than 10 colors",
        })
    }
}

impl std::error::Error for PrepareError {}

/// `SMBus` bus. Quick write returns the native `s32`.
pub trait FusionSmbus {
    /// Transport error. A failed transfer does not stop later transfers.
    type Error: Send + Sync + 'static;

    /// `i2c_smbus_write_quick`.
    fn write_quick(&mut self, address: u8, value: u8) -> i32;

    /// Write a block.
    ///
    /// # Errors
    /// Returns the bus error. Apply still runs.
    fn write_block(
        &mut self,
        address: u8,
        command: u8,
        data: &[u8; BLOCK_LEN],
    ) -> Result<(), Self::Error>;

    /// Write a word.
    ///
    /// # Errors
    /// Returns the bus error.
    fn write_word(&mut self, address: u8, command: u8, value: u16) -> Result<(), Self::Error>;
}

const fn speed_mode(
    name: &'static str,
    value: u8,
    flags: u32,
    speed_min: u16,
    speed: u16,
    speed_max: u16,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        speed_min,
        speed,
        speed_max,
        brightness_min: 0,
        brightness: 0,
        brightness_max: 0,
    }
}

const fn bright_mode(
    name: &'static str,
    value: u8,
    flags: u32,
    speed_min: u16,
    speed: u16,
    speed_max: u16,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        speed_min,
        speed,
        speed_max,
        brightness_min: BRIGHTNESS_MIN,
        brightness: BRIGHTNESS_MAX,
        brightness_max: BRIGHTNESS_MAX,
    }
}

/// UI modes in registration order.
pub const MODES: [ModeSpec; 12] = [
    speed_mode("Direct", MODE_STATIC, FLAG_HAS_PER_LED_COLOR, 0, 0, 0),
    speed_mode(
        "Pulse",
        MODE_PULSE,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR,
        SPEED_SLOW,
        SPEED_NORMAL,
        SPEED_FAST,
    ),
    speed_mode(
        "Flashing",
        MODE_FLASHING,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR,
        0x01,
        0x02,
        0x04,
    ),
    bright_mode(
        "Color Cycle",
        MODE_COLOR_CYCLE,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR | FLAG_HAS_BRIGHTNESS,
        SPEED_SLOW,
        SPEED_NORMAL,
        SPEED_FAST,
    ),
    bright_mode(
        "Digital Wave",
        MODE_DIGITAL_WAVE,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR | FLAG_HAS_BRIGHTNESS,
        0xFF,
        0xC1,
        0x49,
    ),
    speed_mode(
        "Digital A",
        MODE_DIGITAL_A,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR,
        DIGITAL_SPEED_MIN,
        DIGITAL_SPEED,
        DIGITAL_SPEED_MAX,
    ),
    speed_mode(
        "Digital B",
        MODE_DIGITAL_B,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR,
        0xF0,
        0xA0,
        0x3C,
    ),
    speed_mode(
        "Digital C",
        MODE_DIGITAL_C,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR,
        DIGITAL_SPEED_MIN,
        DIGITAL_SPEED,
        DIGITAL_SPEED_MAX,
    ),
    bright_mode(
        "Digital D",
        MODE_DIGITAL_D,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR | FLAG_HAS_BRIGHTNESS,
        DIGITAL_SPEED_MIN,
        DIGITAL_SPEED,
        DIGITAL_SPEED_MAX,
    ),
    speed_mode(
        "Digital E",
        MODE_DIGITAL_E,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR,
        0x96,
        0x6E,
        DIGITAL_SPEED_MAX,
    ),
    bright_mode(
        "Digital F",
        MODE_DIGITAL_F,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR | FLAG_HAS_BRIGHTNESS,
        DIGITAL_SPEED_MIN,
        DIGITAL_SPEED,
        DIGITAL_SPEED_MAX,
    ),
    bright_mode(
        "Digital G",
        MODE_DIGITAL_G,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR | FLAG_HAS_BRIGHTNESS,
        0x8C,
        0x6E,
        0x46,
    ),
];

/// Exact DMI manufacturer and board-name match.
#[must_use]
pub fn board_supported(manufacturer: &str, board: &str) -> bool {
    manufacturer == MANUFACTURER && BOARDS.contains(&board)
}

/// `IF_MOBO_SMBUS`, including vendor `0` and `FFFF/FFFF`.
#[must_use]
pub const fn mobo_smbus(vendor: u16, device: u16) -> bool {
    if vendor == 0 || (vendor == 0xFFFF && device == 0xFFFF) {
        return true;
    }
    let mut index = 0;
    while index < MOBO_SMBUS.len() {
        if MOBO_SMBUS[index].0 == vendor && MOBO_SMBUS[index].1 == device {
            return true;
        }
        index += 1;
    }
    false
}

/// PCI and bus-name gate. A name containing `dmdc` does not reach the quick write.
#[must_use]
pub fn pci_candidate(vendor: u16, device: u16, subsystem_vendor: u16, device_name: &str) -> bool {
    subsystem_vendor == GIGABYTE_SUBSYSTEM
        && mobo_smbus(vendor, device)
        && !device_name.contains("dmdc")
}

/// CLI mode name.
#[must_use]
pub fn mode_from_name(name: &str) -> Option<u8> {
    match name {
        "direct" => Some(MODE_STATIC),
        "pulse" => Some(MODE_PULSE),
        "flashing" => Some(MODE_FLASHING),
        "color-cycle" => Some(MODE_COLOR_CYCLE),
        "digital-wave" => Some(MODE_DIGITAL_WAVE),
        "digital-a" => Some(MODE_DIGITAL_A),
        "digital-b" => Some(MODE_DIGITAL_B),
        "digital-c" => Some(MODE_DIGITAL_C),
        "digital-d" => Some(MODE_DIGITAL_D),
        "digital-e" => Some(MODE_DIGITAL_E),
        "digital-f" => Some(MODE_DIGITAL_F),
        "digital-g" => Some(MODE_DIGITAL_G),
        _ => None,
    }
}

/// Quick-write result. Zero and positive values pass. Negative values do not.
#[must_use]
pub const fn quick_passes(result: i32) -> bool {
    result >= 0
}

/// Identity quick write. The caller has already passed the DMI and PCI gates.
#[must_use]
pub fn identity_present<B: FusionSmbus>(bus: &mut B, address: u8) -> bool {
    quick_passes(bus.write_quick(address, SMBUS_WRITE))
}

/// `DeviceUpdateMode` writes nothing.
#[must_use]
pub fn mode_update() -> Vec<Transfer> {
    Vec::new()
}

/// Apply word.
#[must_use]
pub const fn apply_word() -> Transfer {
    Transfer::Word {
        command: APPLY_REGISTER,
        value: APPLY_WORD,
    }
}

/// `SetLEDEffect` for one slot, including its pair block.
///
/// # Errors
/// Slot 10 or above is rejected before the bank changes.
pub fn set_effect(
    bank: &mut LedBank,
    slot: usize,
    mode: u8,
    brightness: u32,
    speed: u32,
    color: Rgb8,
) -> Result<Transfer, PrepareError> {
    if slot >= LED_COUNT {
        return Err(PrepareError::Slot);
    }
    fill_slot(&mut bank.slots[slot], mode, brightness, speed, color);
    Ok(bank.pair_block(slot))
}

/// `DeviceUpdateLEDs`. An empty list still applies. More than ten colors do not.
///
/// # Errors
/// More than ten colors is rejected before the bank changes.
pub fn update_leds(
    bank: &mut LedBank,
    mode: u8,
    brightness: u32,
    speed: u32,
    colors: &[Rgb8],
) -> Result<Vec<Transfer>, PrepareError> {
    if colors.len() > LED_COUNT {
        return Err(PrepareError::ColorCount);
    }
    let mut transfers = Vec::new();
    for (slot, color) in colors.iter().copied().enumerate() {
        transfers.push(set_effect(bank, slot, mode, brightness, speed, color)?);
    }
    transfers.push(apply_word());
    Ok(transfers)
}

/// `DeviceUpdateZoneLEDs`.
///
/// # Errors
/// The zone must be below 10.
pub fn update_zone(
    bank: &mut LedBank,
    zone: usize,
    mode: u8,
    brightness: u32,
    speed: u32,
    color: Rgb8,
) -> Result<Vec<Transfer>, PrepareError> {
    let block = set_effect(bank, zone, mode, brightness, speed, color)?;
    Ok(vec![block, apply_word()])
}

/// Apply every transfer. A failed block does not stop the apply word.
pub fn apply_transfers<B: FusionSmbus>(bus: &mut B, transfers: &[Transfer]) -> usize {
    let mut attempts = 0;
    for transfer in transfers {
        match transfer {
            Transfer::Block { command, data } => {
                let _ = bus.write_block(ADDRESS, *command, data);
            }
            Transfer::Word { command, value } => {
                let _ = bus.write_word(ADDRESS, *command, *value);
            }
        }
        attempts += 1;
    }
    attempts
}

impl LedBank {
    fn pair_block(&self, slot: usize) -> Transfer {
        let pair = slot / 2;
        let command = LED_START + u8::try_from(pair * 2).unwrap_or(0);
        let even = slot & !1;
        let mut data = [0; BLOCK_LEN];
        data[..SLOT_LEN].copy_from_slice(&self.slots[even]);
        data[SLOT_LEN..].copy_from_slice(&self.slots[even + 1]);
        Transfer::Block { command, data }
    }
}

fn fill_slot(slot: &mut [u8; SLOT_LEN], mode: u8, brightness: u32, speed: u32, color: Rgb8) {
    slot[IDX_MODE] = mode;
    slot[IDX_RED] = color.r;
    slot[IDX_GREEN] = color.g;
    slot[IDX_BLUE] = color.b;
    slot[IDX_BRIGHTNESS] = BRIGHTNESS_MAX;
    match mode {
        MODE_PULSE => {
            let lsb = low(speed.wrapping_mul(0x20));
            let msb = low(speed.wrapping_mul(0x03));
            slot[IDX_TIMER_1_LSB] = lsb;
            slot[IDX_TIMER_1_MSB] = msb;
            slot[IDX_TIMER_2_LSB] = lsb;
            slot[IDX_TIMER_2_MSB] = msb;
        }
        MODE_DIGITAL_WAVE => wave_timer(slot, speed, brightness),
        MODE_DIGITAL_A => {
            timer_lsb(slot, speed);
            slot[IDX_OPT_1] = 0x01;
        }
        MODE_DIGITAL_B => {
            timer_lsb(slot, speed);
            slot[IDX_OPT_1] = trail(speed, 60);
        }
        MODE_DIGITAL_C => {
            timer_lsb(slot, speed);
            slot[IDX_OPT_1] = 0x04;
        }
        MODE_DIGITAL_D | MODE_DIGITAL_F | MODE_DIGITAL_G => {
            timer_lsb(slot, speed);
            slot[IDX_OPT_1] = 0x04;
            slot[IDX_BRIGHTNESS] = low(brightness);
        }
        MODE_DIGITAL_E => {
            timer_lsb(slot, speed);
            slot[IDX_OPT_1] = trail(speed, 50);
        }
        MODE_COLOR_CYCLE => {
            slot[IDX_TIMER_1_LSB] = 0x00;
            slot[IDX_TIMER_1_MSB] = low(speed.wrapping_mul(0x03));
            slot[IDX_OPT_1] = 0x07;
            slot[IDX_OPT_2] = 0x00;
            slot[IDX_BRIGHTNESS] = low(brightness);
        }
        MODE_FLASHING => {
            slot[IDX_TIMER_1_LSB] = 0x64;
            slot[IDX_TIMER_1_MSB] = 0x00;
            slot[IDX_TIMER_2_LSB] = 0xC8;
            slot[IDX_TIMER_2_MSB] = 0x00;
            slot[IDX_TIMER_3_LSB] = 0xD0;
            slot[IDX_TIMER_3_MSB] = 0x07;
            slot[IDX_OPT_1] = low(speed);
        }
        _ => {}
    }
}

fn wave_timer(slot: &mut [u8; SLOT_LEN], speed: u32, brightness: u32) {
    timer_lsb(slot, speed);
    slot[IDX_BRIGHTNESS] = low(brightness);
}

fn timer_lsb(slot: &mut [u8; SLOT_LEN], speed: u32) {
    slot[IDX_TIMER_1_LSB] = low(speed);
    slot[IDX_TIMER_1_MSB] = 0x00;
}

fn trail(speed: u32, divisor: u32) -> u8 {
    low(0x05u32.wrapping_sub(speed / divisor))
}

fn low(value: u32) -> u8 {
    value.to_le_bytes()[0]
}

#[cfg(test)]
mod tests {
    use super::{
        ACTIVE_MODE, ADDRESS, APPLY_WORD, BOARDS, BRIGHTNESS_MAX, DESCRIPTION, FLAG_HAS_BRIGHTNESS,
        LED_COUNT, LedBank, MODE_DIGITAL_B, MODE_FLASHING, MODE_PULSE, MODE_STATIC, MODES,
        SMBUS_WRITE, Transfer, VENDOR, ZONE_NAMES, apply_transfers, board_supported,
        identity_present, mobo_smbus, mode_from_name, mode_update, pci_candidate, quick_passes,
        update_leds, update_zone,
    };

    use openrustygb_domain::Rgb8;

    fn color(red: u8, green: u8, blue: u8) -> Rgb8 {
        Rgb8::new(red, green, blue)
    }

    fn block(transfer: &Transfer) -> Option<(u8, &[u8; 32])> {
        match transfer {
            Transfer::Block { command, data } => Some((*command, data)),
            Transfer::Word { .. } => None,
        }
    }

    #[test]
    fn board_pci_and_identity_gates() {
        assert_eq!(BOARDS.len(), 21);
        assert!(board_supported(
            "Gigabyte Technology Co., Ltd.",
            "B450 AORUS ELITE"
        ));
        assert!(board_supported(
            "Gigabyte Technology Co., Ltd.",
            "Z370 AORUS Ultra Gaming-CF"
        ));
        assert!(!board_supported(
            "Gigabyte Technology Co., Ltd.",
            "B450 AORUS ELITE "
        ));
        assert!(!board_supported("Gigabyte", "B450 AORUS ELITE"));
        assert!(mobo_smbus(0, 0x1234));
        assert!(mobo_smbus(0xFFFF, 0xFFFF));
        assert!(!mobo_smbus(0xFFFF, 0x0001));
        assert!(mobo_smbus(0x8086, 0x7F23));
        assert!(!mobo_smbus(0x8086, 0x1234));
        assert!(pci_candidate(0x8086, 0x7AA3, 0x1458, "SMBus"));
        assert!(!pci_candidate(0x8086, 0x7AA3, 0x1458, "i2c-dmdc"));
        assert!(pci_candidate(0x8086, 0x7AA3, 0x1458, "DMDC"));
        assert!(!pci_candidate(0x8086, 0x7AA3, 0x1043, "SMBus"));
        assert!(quick_passes(0));
        assert!(quick_passes(1));
        assert!(!quick_passes(-1));
        assert_eq!(ZONE_NAMES.len(), LED_COUNT);
        assert_eq!(ZONE_NAMES[2], "Motherboard Logo");
        assert_eq!(VENDOR, "Gigabyte");
        assert_eq!(DESCRIPTION, "RGB Fusion 2 SMBus");
        assert_eq!(ACTIVE_MODE, 0);
        assert_eq!(MODES[0].flags & FLAG_HAS_BRIGHTNESS, 0);
        assert!(MODES[1].speed_min > MODES[1].speed_max);
        assert_eq!(mode_from_name("digital-b"), Some(MODE_DIGITAL_B));
        assert_eq!(mode_from_name("music"), None);
        assert!(mode_update().is_empty());

        let mut passed = Bus {
            quick: 0,
            ..Bus::default()
        };
        assert!(identity_present(&mut passed, ADDRESS));
        assert_eq!(passed.quick_values, vec![(ADDRESS, SMBUS_WRITE)]);
        let mut missed = Bus {
            quick: -1,
            ..Bus::default()
        };
        assert!(!identity_present(&mut missed, ADDRESS));
    }

    #[test]
    fn pulse_static_and_effect_bytes_keep_pair_layout() {
        let mut bank = LedBank::default();
        let pulse = update_zone(
            &mut bank,
            0,
            MODE_PULSE,
            0x10,
            0x01,
            color(0x11, 0x22, 0x33),
        )
        .unwrap();
        let (command, data) = block(&pulse[0]).unwrap();
        assert_eq!(command, 0x20);
        assert_eq!(data[1], MODE_PULSE);
        assert_eq!(data[2], BRIGHTNESS_MAX);
        assert_eq!(data[4], 0x33);
        assert_eq!(data[5], 0x22);
        assert_eq!(data[6], 0x11);
        assert_eq!(data[8], 0x20);
        assert_eq!(data[9], 0x03);
        assert_eq!(data[10], 0x20);
        assert_eq!(data[11], 0x03);
        assert_eq!(&data[16..], &[0; 16]);
        assert_eq!(
            pulse[1],
            Transfer::Word {
                command: 0x17,
                value: APPLY_WORD
            }
        );

        let kept = update_zone(&mut bank, 0, MODE_STATIC, 0x10, 0, color(1, 2, 3)).unwrap();
        let (_, static_data) = block(&kept[0]).unwrap();
        assert_eq!(static_data[1], MODE_STATIC);
        assert_eq!(static_data[8], 0x20);
        assert_eq!(static_data[9], 0x03);

        let odd = update_zone(&mut bank, 1, MODE_FLASHING, 0, 0x104, color(4, 5, 6)).unwrap();
        let (odd_command, odd_data) = block(&odd[0]).unwrap();
        assert_eq!(odd_command, 0x20);
        assert_eq!(odd_data[1], MODE_STATIC);
        assert_eq!(odd_data[16 + 1], MODE_FLASHING);
        assert_eq!(odd_data[16 + 0x0E], 0x04);
        assert_eq!(odd_data[16 + 0x0C], 0xD0);
        assert_eq!(odd_data[16 + 0x0D], 0x07);
        assert_eq!(odd_data[16 + 2], BRIGHTNESS_MAX);

        let mut fresh = LedBank::default();
        let wave = update_zone(&mut fresh, 3, 0x0A, 0x164, 0xC1, color(9, 8, 7)).unwrap();
        let (wave_command, wave_data) = block(&wave[0]).unwrap();
        assert_eq!(wave_command, 0x22);
        assert_eq!(wave_data[16 + 2], 0x64);
        assert_eq!(wave_data[16 + 8], 0xC1);
        assert_eq!(wave_data[16 + 9], 0x00);

        let cycle = update_zone(&mut fresh, 2, 0x03, 0x0F, 0x04, color(1, 0, 0)).unwrap();
        let (_, cycle_data) = block(&cycle[0]).unwrap();
        assert_eq!(cycle_data[8], 0x00);
        assert_eq!(cycle_data[9], 0x0C);
        assert_eq!(cycle_data[0x0E], 0x07);
        assert_eq!(cycle_data[0x0F], 0x00);
        assert_eq!(cycle_data[2], 0x0F);

        let wide = update_zone(&mut fresh, 4, MODE_PULSE, 0, 0x100, color(0, 0, 0)).unwrap();
        let (_, wide_data) = block(&wide[0]).unwrap();
        assert_eq!(wide_data[8], 0x00);
        assert_eq!(wide_data[9], 0x00);

        let mut trail_bank = LedBank::default();
        let slow =
            update_zone(&mut trail_bank, 0, MODE_DIGITAL_B, 0, 0xF0, color(1, 1, 1)).unwrap();
        let (_, slow_data) = block(&slow[0]).unwrap();
        assert_eq!(slow_data[0x0E], 0x01);
        assert_eq!(slow_data[2], BRIGHTNESS_MAX);
        let wrapped =
            update_zone(&mut trail_bank, 0, MODE_DIGITAL_B, 0, 360, color(1, 1, 1)).unwrap();
        let (_, wrapped_data) = block(&wrapped[0]).unwrap();
        assert_eq!(wrapped_data[0x0E], 0xFF);
        let digital_e = update_zone(&mut trail_bank, 0, 0x10, 0, 0x96, color(1, 1, 1)).unwrap();
        let (_, digital_e_data) = block(&digital_e[0]).unwrap();
        assert_eq!(digital_e_data[0x0E], 0x02);

        assert_eq!(
            update_zone(&mut trail_bank, 10, MODE_STATIC, 0, 0, color(0, 0, 0)),
            Err(super::PrepareError::Slot)
        );
        let before = trail_bank.clone();
        assert_eq!(
            update_leds(&mut trail_bank, MODE_STATIC, 0, 0, &[color(1, 1, 1); 11]),
            Err(super::PrepareError::ColorCount)
        );
        assert_eq!(trail_bank, before);
        let only_apply = update_leds(&mut trail_bank, MODE_STATIC, 0, 0, &[]).unwrap();
        assert_eq!(
            only_apply,
            vec![Transfer::Word {
                command: 0x17,
                value: APPLY_WORD
            }]
        );
    }

    #[derive(Default)]
    struct Bus {
        quick: i32,
        quick_values: Vec<(u8, u8)>,
        fail_block: bool,
        blocks: Vec<u8>,
        words: Vec<(u8, u16)>,
    }

    impl super::FusionSmbus for Bus {
        type Error = &'static str;

        fn write_quick(&mut self, address: u8, value: u8) -> i32 {
            self.quick_values.push((address, value));
            self.quick
        }

        fn write_block(
            &mut self,
            address: u8,
            command: u8,
            data: &[u8; 32],
        ) -> Result<(), Self::Error> {
            assert_eq!(address, ADDRESS);
            assert_eq!(data.len(), 32);
            self.blocks.push(command);
            if self.fail_block { Err("nack") } else { Ok(()) }
        }

        fn write_word(&mut self, address: u8, command: u8, value: u16) -> Result<(), Self::Error> {
            assert_eq!(address, ADDRESS);
            self.words.push((command, value));
            Err("nack")
        }
    }

    #[test]
    fn failed_block_still_attempts_apply() {
        let mut bank = LedBank::default();
        let transfers = update_zone(&mut bank, 8, MODE_STATIC, 0, 0, color(1, 2, 3)).unwrap();
        let (command, _) = block(&transfers[0]).unwrap();
        assert_eq!(command, 0x28);
        let mut bus = Bus {
            fail_block: true,
            ..Bus::default()
        };
        let attempts = apply_transfers(&mut bus, &transfers);
        assert_eq!(attempts, 2);
        assert_eq!(bus.blocks, vec![0x28]);
        assert_eq!(bus.words, vec![(0x17, APPLY_WORD)]);
    }
}
