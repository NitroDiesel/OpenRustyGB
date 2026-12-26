//! Gainward GPU lighting (native `GainwardGPUController`).
//!
//! Address `0x08` is protocol v1. Address `0x49` is protocol v2. Identity for
//! v1 is a quick write whose non-zero result registers the card. This crate
//! does not open `SMBus`.

#![forbid(unsafe_code)]

mod detectors;

pub use detectors::{DETECTORS, Detector};

use std::fmt;

use openrustygb_domain::Rgb8;

/// v1 `SMBus` address.
pub const ADDRESS_V1: u8 = 0x08;
/// v2 `SMBus` address.
pub const ADDRESS_V2: u8 = 0x49;
/// Quick-write value `I2C_SMBUS_WRITE`.
pub const SMBUS_WRITE: u8 = 0x00;
/// v2 identity data register. The byte must be `0`.
pub const V2_IDENTITY_DATA: u8 = 0x00;
/// v2 identity mode register. The raw `s32` must be less than 5.
pub const V2_IDENTITY_MODE: u8 = 0xE0;

/// Product vendor.
pub const VENDOR: &str = "Gainward";
/// v1 description.
pub const DESCRIPTION_V1: &str = "Gainward GPU V1 Device";
/// v2 description.
pub const DESCRIPTION_V2: &str = "Gainward GPU V2 Device";
/// Zone and LED name for both protocols.
pub const ZONE_NAME: &str = "GPU";
/// v1 and v2 constructors leave `active_mode` at 0.
pub const ACTIVE_MODE: usize = 0;
/// `GetDeviceMode` forces this index. The constructor does not call it.
pub const V1_FORCED_MODE: usize = 1;

/// v1 Direct mode value.
pub const V1_DIRECT: u8 = 1;
/// v2 static wire mode. Breathing also writes this mode.
pub const V2_MODE_STATIC: u8 = 0x00;
/// v2 rainbow cycle wire mode.
pub const V2_MODE_CYCLE: u8 = 0x01;
/// v2 strobe wire mode.
pub const V2_MODE_STROBE: u8 = 0x02;
/// Software static control. The default third `SetMode` argument.
pub const V2_STATIC_SOFTWARE: u8 = 0x01;
/// Breathing static control.
pub const V2_STATIC_BREATHING: u8 = 0x22;
/// Speed byte written by a direct LED update and by breathing `SetMode`.
pub const V2_LED_SPEED: u8 = 0x02;

/// Primary color bank. Any register id other than secondary or tertiary uses it.
pub const COLOR_PRIMARY: u8 = 0;
/// Secondary color bank.
pub const COLOR_SECONDARY: u8 = 1;
/// Tertiary color bank.
pub const COLOR_TERTIARY: u8 = 2;

/// Static mode index.
pub const INDEX_STATIC: usize = 0;
/// Breathing mode index.
pub const INDEX_BREATHING: usize = 1;
/// Rainbow Wave mode index.
pub const INDEX_RAINBOW: usize = 2;
/// Strobe mode index. Its body falls through into Rainbow.
pub const INDEX_STROBE: usize = 3;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_HAS_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_DIRECTION_LR`.
pub const FLAG_HAS_DIRECTION_LR: u32 = 1 << 1;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_HAS_MODE_SPECIFIC_COLOR: u32 = 1 << 6;

/// One byte-data write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteWrite {
    /// Register.
    pub register: u8,
    /// Data byte.
    pub value: u8,
}

/// Which Gainward protocol a detector address selects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    /// Address `0x08`.
    V1,
    /// Address `0x49`.
    V2,
}

/// UI mode metadata. Speed fields are `u32` because breathing's minimum is `0x1324`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// Wire mode value.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// Speed minimum. Larger than the maximum for breathing, rainbow, and strobe.
    pub speed_min: u32,
    /// Speed default. Unset fields stay 0.
    pub speed: u32,
    /// Speed maximum.
    pub speed_max: u32,
    /// Minimum mode-color count.
    pub colors_min: u8,
    /// Maximum mode-color count.
    pub colors_max: u8,
}

/// Rejected before any write is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Mode index is outside the four v2 modes.
    ModeIndex,
    /// Breathing needs two mode colors.
    BreathingColors,
    /// Strobe needs one mode color.
    StrobeColor,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ModeIndex => "Gainward v2 mode index is outside 0 through 3",
            Self::BreathingColors => "Gainward v2 breathing needs two colors",
            Self::StrobeColor => "Gainward v2 strobe needs one color",
        })
    }
}

impl std::error::Error for PrepareError {}

/// v1 Direct mode.
pub const V1_MODES: [ModeSpec; 1] = [ModeSpec {
    name: "Direct",
    value: V1_DIRECT,
    flags: FLAG_HAS_PER_LED_COLOR,
    speed_min: 0,
    speed: 0,
    speed_max: 0,
    colors_min: 0,
    colors_max: 0,
}];

/// v2 modes in registration order.
pub const V2_MODES: [ModeSpec; 4] = [
    ModeSpec {
        name: "Static",
        value: V2_MODE_STATIC,
        flags: FLAG_HAS_PER_LED_COLOR,
        speed_min: 0,
        speed: 0,
        speed_max: 0,
        colors_min: 0,
        colors_max: 0,
    },
    ModeSpec {
        name: "Breathing",
        value: V2_MODE_STATIC,
        flags: FLAG_HAS_MODE_SPECIFIC_COLOR | FLAG_HAS_SPEED,
        speed_min: 0x1324,
        speed: 0,
        speed_max: 0x000A,
        colors_min: 2,
        colors_max: 2,
    },
    ModeSpec {
        name: "Rainbow Wave",
        value: V2_MODE_CYCLE,
        flags: FLAG_HAS_SPEED | FLAG_HAS_DIRECTION_LR,
        speed_min: 0x0F,
        speed: 0,
        speed_max: 0,
        colors_min: 0,
        colors_max: 0,
    },
    ModeSpec {
        name: "Strobe",
        value: V2_MODE_STROBE,
        flags: FLAG_HAS_SPEED | FLAG_HAS_DIRECTION_LR | FLAG_HAS_MODE_SPECIFIC_COLOR,
        speed_min: 0x0F,
        speed: 0,
        speed_max: 0,
        colors_min: 1,
        colors_max: 1,
    },
];

/// Byte-data bus. Quick write returns the native `s32`.
pub trait GainwardBus {
    /// Transport error for byte reads and writes.
    type Error: Send + Sync + 'static;

    /// `i2c_smbus_write_quick`. `0` is the only result that does not register v1.
    fn write_quick(&mut self, address: u8, value: u8) -> i32;

    /// Write one register.
    ///
    /// # Errors
    /// Returns the bus error. Later writes still run.
    fn write_byte_data(&mut self, address: u8, register: u8, value: u8) -> Result<(), Self::Error>;

    /// Read one register.
    ///
    /// # Errors
    /// Returns the bus error. Identity treats that as `-1`.
    fn read_byte_data(&mut self, address: u8, register: u8) -> Result<u8, Self::Error>;
}

/// `0x08` is v1 and `0x49` is v2.
#[must_use]
pub const fn protocol(address: u8) -> Option<Protocol> {
    if address == ADDRESS_V1 {
        Some(Protocol::V1)
    } else if address == ADDRESS_V2 {
        Some(Protocol::V2)
    } else {
        None
    }
}

/// First detector row for this PCI 4-tuple.
#[must_use]
pub fn match_detector(
    vendor: u16,
    device: u16,
    subsystem_vendor: u16,
    subsystem_device: u16,
) -> Option<&'static Detector> {
    DETECTORS.iter().find(|row| {
        row.vendor == vendor
            && row.device == device
            && row.subsystem_vendor == subsystem_vendor
            && row.subsystem_device == subsystem_device
    })
}

/// CLI name for a v2 mode index.
#[must_use]
pub fn v2_mode_from_name(name: &str) -> Option<usize> {
    match name {
        "static" => Some(INDEX_STATIC),
        "breathing" => Some(INDEX_BREATHING),
        "rainbow" => Some(INDEX_RAINBOW),
        "strobe" => Some(INDEX_STROBE),
        _ => None,
    }
}

/// C++ `bool` conversion of the v1 quick-write result. Zero does not register.
#[must_use]
pub const fn v1_quick_passes(result: i32) -> bool {
    result != 0
}

/// v2 identity. Both reads always run. A failed mode read is `-1`, which is less than 5.
#[must_use]
pub fn v2_identity_passes(data: i32, mode: i32) -> bool {
    data == 0 && mode < 5
}

/// Native address switch. Other addresses do not touch the bus.
pub fn identity_present<B: GainwardBus>(bus: &mut B, address: u8) -> bool {
    match address {
        ADDRESS_V1 => v1_quick_passes(bus.write_quick(address, SMBUS_WRITE)),
        ADDRESS_V2 => {
            let data = read_i32(bus, address, V2_IDENTITY_DATA);
            let mode = read_i32(bus, address, V2_IDENTITY_MODE);
            v2_identity_passes(data, mode)
        }
        _ => false,
    }
}

/// A failed color read becomes `0xFF`.
#[must_use]
pub fn read_register<B: GainwardBus>(bus: &mut B, address: u8, register: u8) -> u8 {
    bus.read_byte_data(address, register).unwrap_or(0xFF)
}

/// v1 `SetLEDColors` for every color. An empty list writes nothing.
#[must_use]
pub fn v1_colors(colors: &[Rgb8]) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    for color in colors {
        writes.extend([
            ByteWrite {
                register: 0x03,
                value: color.r,
            },
            ByteWrite {
                register: 0x04,
                value: color.g,
            },
            ByteWrite {
                register: 0x05,
                value: color.b,
            },
            ByteWrite {
                register: 0x06,
                value: 0xFF,
            },
        ]);
    }
    writes
}

/// v1 `DeviceUpdateMode` and `SetMode` write nothing.
#[must_use]
pub fn v1_mode_update() -> Vec<ByteWrite> {
    Vec::new()
}

/// v2 direct LED update. Each color is primary, then static mode, software control, speed `0x02`.
#[must_use]
pub fn v2_leds(colors: &[Rgb8]) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    for color in colors {
        writes.extend(color_writes(COLOR_PRIMARY, *color));
        writes.extend(mode_writes(
            V2_MODE_STATIC,
            V2_LED_SPEED,
            V2_STATIC_SOFTWARE,
        ));
    }
    writes
}

/// v2 `DeviceUpdateMode`, switched on the mode index.
///
/// Strobe writes the tertiary color and then falls through into the rainbow
/// `SetMode` and `SetDirection` calls. Static does not write a color.
///
/// # Errors
/// Index 1 needs two colors. Index 3 needs one color. Any other index outside 0 through 3 is rejected.
pub fn v2_mode_update(
    index: usize,
    speed: u32,
    direction: u32,
    colors: &[Rgb8],
) -> Result<Vec<ByteWrite>, PrepareError> {
    let mut writes = Vec::new();
    match index {
        INDEX_BREATHING => {
            let (primary, secondary) = breathing_colors(colors)?;
            writes.extend(breathing_speed(speed));
            writes.extend(color_writes(COLOR_PRIMARY, primary));
            writes.extend(color_writes(COLOR_SECONDARY, secondary));
            writes.extend(mode_writes(
                V2_MODE_STATIC,
                V2_LED_SPEED,
                V2_STATIC_BREATHING,
            ));
        }
        INDEX_STROBE => {
            let Some(color) = colors.first().copied() else {
                return Err(PrepareError::StrobeColor);
            };
            writes.extend(color_writes(COLOR_TERTIARY, color));
            writes.extend(effect_mode(V2_MODE_STROBE, speed, direction));
        }
        INDEX_RAINBOW => writes.extend(effect_mode(V2_MODE_CYCLE, speed, direction)),
        INDEX_STATIC => writes.extend(mode_writes(
            V2_MODE_STATIC,
            low_byte(speed),
            V2_STATIC_SOFTWARE,
        )),
        _ => return Err(PrepareError::ModeIndex),
    }
    Ok(writes)
}

/// Apply every write. A failed write does not stop the rest.
pub fn apply_writes<B: GainwardBus>(bus: &mut B, address: u8, writes: &[ByteWrite]) -> usize {
    let mut attempts = 0;
    for write in writes {
        let _ = bus.write_byte_data(address, write.register, write.value);
        attempts += 1;
    }
    attempts
}

fn read_i32<B: GainwardBus>(bus: &mut B, address: u8, register: u8) -> i32 {
    match bus.read_byte_data(address, register) {
        Ok(value) => i32::from(value),
        Err(_) => -1,
    }
}

fn low_byte(value: u32) -> u8 {
    value.to_le_bytes()[0]
}

fn color_writes(bank: u8, color: Rgb8) -> [ByteWrite; 3] {
    let registers: [u8; 3] = match bank {
        COLOR_SECONDARY => [0x70, 0x71, 0x72],
        COLOR_TERTIARY => [0xE4, 0xE5, 0xE6],
        _ => [0x6C, 0x6D, 0x6E],
    };
    [
        ByteWrite {
            register: registers[0],
            value: color.r,
        },
        ByteWrite {
            register: registers[1],
            value: color.g,
        },
        ByteWrite {
            register: registers[2],
            value: color.b,
        },
    ]
}

fn mode_writes(mode: u8, speed: u8, static_mode: u8) -> [ByteWrite; 3] {
    [
        ByteWrite {
            register: 0xE0,
            value: mode,
        },
        ByteWrite {
            register: 0x60,
            value: static_mode,
        },
        ByteWrite {
            register: 0xE2,
            value: speed,
        },
    ]
}

fn breathing_speed(speed: u32) -> [ByteWrite; 4] {
    let bytes = speed.to_le_bytes();
    [
        ByteWrite {
            register: 0x62,
            value: bytes[0],
        },
        ByteWrite {
            register: 0x64,
            value: bytes[0],
        },
        ByteWrite {
            register: 0x63,
            value: bytes[1],
        },
        ByteWrite {
            register: 0x65,
            value: bytes[1],
        },
    ]
}

fn effect_mode(mode: u8, speed: u32, direction: u32) -> [ByteWrite; 4] {
    [
        ByteWrite {
            register: 0xE0,
            value: mode,
        },
        ByteWrite {
            register: 0x60,
            value: V2_STATIC_SOFTWARE,
        },
        ByteWrite {
            register: 0xE2,
            value: low_byte(speed),
        },
        ByteWrite {
            register: 0xE1,
            value: low_byte(direction),
        },
    ]
}

fn breathing_colors(colors: &[Rgb8]) -> Result<(Rgb8, Rgb8), PrepareError> {
    let Some(primary) = colors.first().copied() else {
        return Err(PrepareError::BreathingColors);
    };
    let Some(secondary) = colors.get(1).copied() else {
        return Err(PrepareError::BreathingColors);
    };
    Ok((primary, secondary))
}

#[cfg(test)]
mod tests {
    use super::{
        ACTIVE_MODE, ADDRESS_V1, ADDRESS_V2, DESCRIPTION_V1, DESCRIPTION_V2, DETECTORS,
        FLAG_HAS_PER_LED_COLOR, GainwardBus, INDEX_BREATHING, V1_FORCED_MODE, V1_MODES,
        V2_LED_SPEED, V2_MODES, V2_STATIC_BREATHING, V2_STATIC_SOFTWARE, VENDOR, ZONE_NAME,
        apply_writes, identity_present, match_detector, protocol, read_register, v1_colors,
        v1_mode_update, v1_quick_passes, v2_identity_passes, v2_leds, v2_mode_from_name,
        v2_mode_update,
    };

    use openrustygb_domain::Rgb8;

    const PROTOCOL_COUNT_HINT: usize = 14;

    fn color(red: u8, green: u8, blue: u8) -> Rgb8 {
        Rgb8::new(red, green, blue)
    }

    fn at(write: super::ByteWrite, register: u8, value: u8) {
        assert_eq!((write.register, write.value), (register, value));
    }

    #[test]
    fn detectors_and_identity_follow_the_address_switch() {
        assert_eq!(DETECTORS.len(), PROTOCOL_COUNT_HINT);
        assert_eq!(DETECTORS[0].name, "Gainward GeForce GTX 1080 Phoenix");
        assert_eq!(
            (
                DETECTORS[0].vendor,
                DETECTORS[0].device,
                DETECTORS[0].address
            ),
            (0x10DE, 0x1B80, ADDRESS_V1)
        );
        let last = DETECTORS.last().unwrap();
        assert_eq!(last.name, "Gainward GeForce RTX 4080 Phantom GS");
        assert_eq!(
            (last.device, last.subsystem_device, last.address),
            (0x2704, 0xF297, ADDRESS_V2)
        );
        let mut seen = Vec::new();
        for row in DETECTORS {
            let key = (
                row.vendor,
                row.device,
                row.subsystem_vendor,
                row.subsystem_device,
            );
            assert!(!seen.contains(&key));
            seen.push(key);
            assert!(protocol(row.address).is_some());
            assert!(row.subsystem_vendor == 0x10B0 || row.subsystem_vendor == 0x10DE);
        }
        assert_eq!(
            match_detector(0x10DE, 0x1B80, 0x10B0, 0x1B80).map(|row| row.address),
            Some(ADDRESS_V1)
        );
        assert_eq!(match_detector(0x10DE, 0x1B80, 0x10B0, 0x0000), None);
        assert!(v1_quick_passes(-1));
        assert!(v1_quick_passes(1));
        assert!(!v1_quick_passes(0));
        assert!(v2_identity_passes(0, 4));
        assert!(v2_identity_passes(0, -1));
        assert!(!v2_identity_passes(0, 5));
        assert!(!v2_identity_passes(-1, 0));
        assert_eq!(VENDOR, "Gainward");
        assert_eq!(DESCRIPTION_V1, "Gainward GPU V1 Device");
        assert_eq!(DESCRIPTION_V2, "Gainward GPU V2 Device");
        assert_eq!(ZONE_NAME, "GPU");
        assert_eq!(ACTIVE_MODE, 0);
        assert_eq!(V1_FORCED_MODE, 1);
        assert_eq!(V1_MODES[0].flags, FLAG_HAS_PER_LED_COLOR);
        assert!(V2_MODES[INDEX_BREATHING].speed_min > V2_MODES[INDEX_BREATHING].speed_max);
        assert_eq!(v2_mode_from_name("rainbow"), Some(2));
        assert_eq!(v2_mode_from_name("cycle"), None);

        let mut absent = Bus {
            quick: 0,
            ..Bus::default()
        };
        assert!(!identity_present(&mut absent, ADDRESS_V1));
        assert_eq!(absent.quick_values, vec![0]);
        assert!(absent.reads.is_empty());
        let mut present = Bus {
            quick: -1,
            ..Bus::default()
        };
        assert!(identity_present(&mut present, ADDRESS_V1));
        let mut other = Bus::default();
        assert!(!identity_present(&mut other, 0x50));
        assert!(other.quick_values.is_empty());
        assert!(other.reads.is_empty());

        let mut v2 = Bus {
            script: vec![Ok(0x00), Ok(0x04)],
            ..Bus::default()
        };
        assert!(identity_present(&mut v2, ADDRESS_V2));
        assert_eq!(v2.reads, vec![0x00, 0xE0]);
        let mut failed_mode = Bus {
            script: vec![Ok(0x00), Err("nack")],
            ..Bus::default()
        };
        assert!(identity_present(&mut failed_mode, ADDRESS_V2));
        assert_eq!(failed_mode.reads, vec![0x00, 0xE0]);
        let mut failed_data = Bus {
            script: vec![Err("nack"), Ok(0x00)],
            ..Bus::default()
        };
        assert!(!identity_present(&mut failed_data, ADDRESS_V2));
        assert_eq!(failed_data.reads, vec![0x00, 0xE0]);
        let mut bright = Bus {
            script: vec![Err("nack")],
            ..Bus::default()
        };
        assert_eq!(read_register(&mut bright, ADDRESS_V1, 0x03), 0xFF);
    }

    #[test]
    fn v1_colors_and_v2_modes_keep_native_order() {
        let primary = color(0x11, 0x22, 0x33);
        let secondary = color(0x44, 0x55, 0x66);
        let v1 = v1_colors(&[primary, secondary]);
        assert_eq!(v1.len(), 8);
        at(v1[0], 0x03, 0x11);
        at(v1[3], 0x06, 0xFF);
        at(v1[4], 0x03, 0x44);
        assert!(v1_colors(&[]).is_empty());
        assert!(v1_mode_update().is_empty());

        let leds = v2_leds(&[primary]);
        assert_eq!(leds.len(), 6);
        at(leds[0], 0x6C, 0x11);
        at(leds[3], 0xE0, 0x00);
        at(leds[4], 0x60, V2_STATIC_SOFTWARE);
        at(leds[5], 0xE2, V2_LED_SPEED);
        assert!(v2_leds(&[]).is_empty());

        let breathing =
            v2_mode_update(1, 0x1324, 1, &[primary, secondary, color(1, 1, 1)]).unwrap();
        assert_eq!(
            &breathing[..4],
            &[
                super::ByteWrite {
                    register: 0x62,
                    value: 0x24
                },
                super::ByteWrite {
                    register: 0x64,
                    value: 0x24
                },
                super::ByteWrite {
                    register: 0x63,
                    value: 0x13
                },
                super::ByteWrite {
                    register: 0x65,
                    value: 0x13
                },
            ]
        );
        at(breathing[4], 0x6C, 0x11);
        at(breathing[7], 0x70, 0x44);
        at(breathing[10], 0xE0, 0x00);
        at(breathing[11], 0x60, V2_STATIC_BREATHING);
        at(breathing[12], 0xE2, 0x02);
        let wide = v2_mode_update(1, 0x1_0000, 0, &[primary, secondary]).unwrap();
        at(wide[0], 0x62, 0x00);
        at(wide[2], 0x63, 0x00);

        let rainbow = v2_mode_update(2, 0x1324, 0x101, &[]).unwrap();
        at(rainbow[0], 0xE0, 0x01);
        at(rainbow[2], 0xE2, 0x24);
        at(rainbow[3], 0xE1, 0x01);
        assert!(rainbow.iter().all(|write| write.register != 0x6C));

        let strobe = v2_mode_update(3, 0x0F, 0, &[primary, secondary]).unwrap();
        at(strobe[0], 0xE4, 0x11);
        at(strobe[3], 0xE0, 0x02);
        at(strobe[5], 0xE2, 0x0F);
        at(strobe[6], 0xE1, 0x00);
        let static_mode = v2_mode_update(0, 0, 1, &[primary]).unwrap();
        assert_eq!(static_mode.len(), 3);
        at(static_mode[2], 0xE2, 0x00);
        assert!(
            static_mode
                .iter()
                .all(|write| write.register != 0xE1 && write.register != 0x6C)
        );
        assert_eq!(
            v2_mode_update(1, 0, 0, &[primary]),
            Err(super::PrepareError::BreathingColors)
        );
        assert_eq!(
            v2_mode_update(3, 0, 0, &[]),
            Err(super::PrepareError::StrobeColor)
        );
        assert_eq!(
            v2_mode_update(4, 0, 0, &[]),
            Err(super::PrepareError::ModeIndex)
        );
    }

    #[derive(Default)]
    struct Bus {
        quick: i32,
        quick_values: Vec<u8>,
        script: Vec<Result<u8, &'static str>>,
        cursor: usize,
        reads: Vec<u8>,
        writes: Vec<(u8, u8)>,
        fail_writes: bool,
    }

    impl GainwardBus for Bus {
        type Error = &'static str;

        fn write_quick(&mut self, address: u8, value: u8) -> i32 {
            assert_eq!(address, ADDRESS_V1);
            self.quick_values.push(value);
            self.quick
        }

        fn write_byte_data(
            &mut self,
            address: u8,
            register: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            assert_eq!(address, ADDRESS_V1);
            self.writes.push((register, value));
            if self.fail_writes {
                Err("nack")
            } else {
                Ok(())
            }
        }

        fn read_byte_data(&mut self, address: u8, register: u8) -> Result<u8, Self::Error> {
            let _ = address;
            self.reads.push(register);
            let next = self.cursor;
            self.cursor += 1;
            self.script.get(next).copied().unwrap_or(Err("empty"))
        }
    }

    #[test]
    fn failed_color_writes_still_finish_the_sequence() {
        let packet = v1_colors(&[color(1, 2, 3)]);
        let mut bus = Bus {
            fail_writes: true,
            ..Bus::default()
        };
        let attempts = apply_writes(&mut bus, ADDRESS_V1, &packet);
        assert_eq!(attempts, 4);
        assert_eq!(
            bus.writes,
            vec![(0x03, 1), (0x04, 2), (0x05, 3), (0x06, 0xFF)]
        );
    }
}
