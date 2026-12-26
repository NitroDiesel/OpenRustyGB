//! EVGA Turing GPU lighting (native `EVGATuringGPUController`).
//!
//! The detector registers only when the GPU `I2C` port is 1. Lighting is
//! `SMBus` byte data at address `0x49`. This crate does not open `SMBus`.

#![forbid(unsafe_code)]

mod detectors;

pub use detectors::{DETECTORS, Detector};

use std::fmt;

use openrustygb_domain::Rgb8;

/// `SMBus` address on every detector row.
pub const ADDRESS: u8 = 0x49;
/// Product vendor string.
pub const VENDOR: &str = "EVGA";
/// Device description from the RGB controller.
pub const DESCRIPTION: &str = "EVGA Turing RGB GPU Device";
/// Single zone name.
pub const ZONE_NAME: &str = "GPU Zone";
/// Single LED name.
pub const LED_NAME: &str = "GPU LED";
/// Zone LED count. Minimum and maximum are the same.
pub const LED_COUNT: usize = 1;

/// UI mode Off.
pub const RGB_OFF: u8 = 0x00;
/// UI mode Static, labeled Direct.
pub const RGB_STATIC: u8 = 0x01;
/// UI mode Rainbow, labeled Spectrum Cycle.
pub const RGB_RAINBOW: u8 = 0x02;
/// UI mode Breathing.
pub const RGB_BREATHING: u8 = 0x03;
/// UI mode Pulse, labeled Flashing.
pub const RGB_PULSE: u8 = 0x04;

/// Wire mode register value for Off.
pub const WIRE_OFF: u8 = 0x00;
/// Wire mode register value for Static.
pub const WIRE_STATIC: u8 = 0x01;
/// Wire mode register value for Rainbow. This is not the UI value `0x02`.
pub const WIRE_RAINBOW: u8 = 0x0F;
/// Wire mode register value shared by Breathing and Pulse.
pub const WIRE_BREATHING: u8 = 0x22;

/// Mode register.
pub const REG_MODE: u8 = 0x60;
/// Color A red. Green, blue, and brightness follow at `0x6D`, `0x6E`, and `0x6F`.
pub const REG_COLOR_A: u8 = 0x6C;
/// Color A brightness.
pub const REG_BRIGHTNESS_A: u8 = 0x6F;
/// Color B red. Green, blue, and brightness follow at `0x71`, `0x72`, and `0x73`.
pub const REG_COLOR_B: u8 = 0x70;
/// B-to-A speed least significant byte. The next register is the high byte.
pub const REG_B_TO_A_LSB: u8 = 0x64;
/// Color A on-time least significant byte. `GetSpeed` reads this pair.
pub const REG_A_ON_LSB: u8 = 0x66;
/// Rainbow auxiliary register written after brightness.
pub const RAINBOW_AUX: u8 = 0x19;
/// Value written to the rainbow auxiliary register.
pub const RAINBOW_AUX_VALUE: u8 = 0x11;

/// Native `SPEED_MULTIPLIER`.
pub const SPEED_MULTIPLIER: u16 = 10;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_HAS_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_HAS_BRIGHTNESS: u32 = 1 << 4;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_HAS_MODE_SPECIFIC_COLOR: u32 = 1 << 6;
/// `OpenRGB` `MODE_FLAG_MANUAL_SAVE`.
pub const FLAG_MANUAL_SAVE: u32 = 1 << 8;

/// Brightness minimum from the UI. Writes are not clamped to it.
pub const BRIGHTNESS_MIN: u8 = 0x01;
/// Brightness default.
pub const BRIGHTNESS_DEFAULT: u8 = 0x64;
/// Brightness maximum from the UI. Writes are not clamped to it.
pub const BRIGHTNESS_MAX: u8 = 0x64;

/// Breathing slowest speed. The UI minimum is the larger value.
pub const BREATHING_SLOWEST: u8 = 0x7D;
/// Breathing default speed.
pub const BREATHING_NORMAL: u8 = 0x4B;
/// Breathing fastest speed. The UI maximum is the smaller value.
pub const BREATHING_FASTEST: u8 = 0x19;
/// Pulse slowest speed.
pub const PULSE_SLOWEST: u8 = 0xFA;
/// Pulse default speed.
pub const PULSE_NORMAL: u8 = 0x96;
/// Pulse fastest speed.
pub const PULSE_FASTEST: u8 = 0x32;

/// One `SMBus` byte-data write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteWrite {
    /// Register.
    pub register: u8,
    /// Data byte.
    pub value: u8,
}

/// Mode metadata copied from the RGB controller constructor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// UI mode value passed to `SetMode`.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// Brightness minimum stored on the mode. Off leaves this at 0.
    pub brightness_min: u8,
    /// Brightness default stored on the mode.
    pub brightness: u8,
    /// Brightness maximum stored on the mode.
    pub brightness_max: u8,
    /// Speed minimum. Larger means slower for Breathing and Pulse.
    pub speed_min: u8,
    /// Speed default.
    pub speed: u8,
    /// Speed maximum. Smaller means faster for Breathing and Pulse.
    pub speed_max: u8,
    /// Minimum color count.
    pub colors_min: u8,
    /// Maximum color count.
    pub colors_max: u8,
}

/// Rejected before any write is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// `DeviceUpdateLEDs` or a non-mode-specific update indexed an empty zone.
    EmptyZone,
    /// Breathing or Pulse indexed an empty mode-color list.
    EmptyModeColor,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyZone => "EVGA Turing update needs the zone color",
            Self::EmptyModeColor => "EVGA Turing breathing and flashing need a mode color",
        })
    }
}

impl std::error::Error for PrepareError {}

/// UI modes in registration order.
pub const MODES: [ModeSpec; 5] = [
    ModeSpec {
        name: "Off",
        value: RGB_OFF,
        flags: 0,
        brightness_min: 0,
        brightness: 0,
        brightness_max: 0,
        speed_min: 0,
        speed: 0,
        speed_max: 0,
        colors_min: 0,
        colors_max: 0,
    },
    ModeSpec {
        name: "Direct",
        value: RGB_STATIC,
        flags: FLAG_HAS_BRIGHTNESS | FLAG_HAS_PER_LED_COLOR | FLAG_MANUAL_SAVE,
        brightness_min: BRIGHTNESS_MIN,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_MAX,
        speed_min: 0,
        speed: 0,
        speed_max: 0,
        colors_min: 1,
        colors_max: 1,
    },
    ModeSpec {
        name: "Spectrum Cycle",
        value: RGB_RAINBOW,
        flags: FLAG_HAS_BRIGHTNESS | FLAG_MANUAL_SAVE,
        brightness_min: BRIGHTNESS_MIN,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_MAX,
        speed_min: 0,
        speed: 0,
        speed_max: 0,
        colors_min: 0,
        colors_max: 0,
    },
    ModeSpec {
        name: "Breathing",
        value: RGB_BREATHING,
        flags: FLAG_HAS_SPEED | FLAG_HAS_MODE_SPECIFIC_COLOR | FLAG_MANUAL_SAVE,
        brightness_min: BRIGHTNESS_MIN,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_MAX,
        speed_min: BREATHING_SLOWEST,
        speed: BREATHING_NORMAL,
        speed_max: BREATHING_FASTEST,
        colors_min: 1,
        colors_max: 2,
    },
    ModeSpec {
        name: "Flashing",
        value: RGB_PULSE,
        flags: FLAG_HAS_SPEED | FLAG_HAS_MODE_SPECIFIC_COLOR | FLAG_MANUAL_SAVE,
        brightness_min: BRIGHTNESS_MIN,
        brightness: BRIGHTNESS_DEFAULT,
        brightness_max: BRIGHTNESS_MAX,
        speed_min: PULSE_SLOWEST,
        speed: PULSE_NORMAL,
        speed_max: PULSE_FASTEST,
        colors_min: 1,
        colors_max: 2,
    },
];

const UNLOCK: [ByteWrite; 4] = [
    ByteWrite {
        register: 0x0E,
        value: 0xE5,
    },
    ByteWrite {
        register: 0x0E,
        value: 0xE9,
    },
    ByteWrite {
        register: 0x0E,
        value: 0xF5,
    },
    ByteWrite {
        register: 0x0E,
        value: 0xF9,
    },
];

const LOCK: [ByteWrite; 3] = [
    ByteWrite {
        register: 0x08,
        value: 0x01,
    },
    ByteWrite {
        register: 0x0E,
        value: 0xF0,
    },
    ByteWrite {
        register: 0x0E,
        value: 0xE0,
    },
];

/// Byte-data bus. Failed reads are treated as `0xFF`, matching a `-1` stored in `unsigned char`.
pub trait TuringBus {
    /// Transport error. Failed writes are ignored and later writes still run.
    type Error: Send + Sync + 'static;

    /// Write one register.
    ///
    /// # Errors
    /// Returns the bus error. Callers that apply a packet keep going.
    fn write_byte_data(&mut self, address: u8, register: u8, value: u8) -> Result<(), Self::Error>;

    /// Read one register.
    ///
    /// # Errors
    /// Returns the bus error. Mode and speed reads turn that into `0xFF`.
    fn read_byte_data(&mut self, address: u8, register: u8) -> Result<u8, Self::Error>;
}

/// `true` only for GPU `I2C` port 1, which is the detector gate.
#[must_use]
pub const fn accepts_i2c_port(port: u8) -> bool {
    port == 1
}

/// First detector row with this PCI 4-tuple.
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

/// `getModeIndex`. An unknown value returns 0.
#[must_use]
pub const fn mode_index(value: u8) -> usize {
    let mut index = 0;
    while index < MODES.len() {
        if MODES[index].value == value {
            return index;
        }
        index += 1;
    }
    0
}

/// CLI mode name. Spectrum is Rainbow. Flashing is Pulse. Direct is Static.
#[must_use]
pub fn mode_from_name(name: &str) -> Option<u8> {
    match name {
        "off" => Some(RGB_OFF),
        "direct" => Some(RGB_STATIC),
        "spectrum" => Some(RGB_RAINBOW),
        "breathing" => Some(RGB_BREATHING),
        "flashing" => Some(RGB_PULSE),
        _ => None,
    }
}

/// `SaveSettings`. Seven writes. The last `0xE0` is written twice. Mode is not resent.
#[must_use]
pub const fn save_settings() -> [ByteWrite; 7] {
    [
        ByteWrite {
            register: 0x0E,
            value: 0xE5,
        },
        ByteWrite {
            register: 0x0E,
            value: 0xE9,
        },
        ByteWrite {
            register: 0x0E,
            value: 0xF0,
        },
        ByteWrite {
            register: 0x1F,
            value: 0xE5,
        },
        ByteWrite {
            register: 0x23,
            value: 0xE5,
        },
        ByteWrite {
            register: 0x0E,
            value: 0xE0,
        },
        ByteWrite {
            register: 0x0E,
            value: 0xE0,
        },
    ]
}

/// `SetColor`. Color B is whatever the caller passes, including the black used by a direct LED update.
#[must_use]
pub fn set_color(primary: Rgb8, secondary: Rgb8, brightness: u8) -> Vec<ByteWrite> {
    let mut writes = Vec::with_capacity(UNLOCK.len() + 8 + LOCK.len());
    writes.extend(UNLOCK);
    push_color(&mut writes, REG_COLOR_A, primary, brightness);
    push_color(&mut writes, REG_COLOR_B, secondary, brightness);
    writes.extend(LOCK);
    writes
}

/// `DeviceUpdateLEDs`. Needs one zone color. Color B is black and keeps the same brightness byte.
///
/// # Errors
/// An empty list is rejected before any write is built.
pub fn direct_update(colors: &[Rgb8], brightness: u8) -> Result<Vec<ByteWrite>, PrepareError> {
    let Some(primary) = colors.first().copied() else {
        return Err(PrepareError::EmptyZone);
    };
    Ok(set_color(primary, Rgb8::BLACK, brightness))
}

/// `SetMode`. Unknown modes still unlock and lock. Brightness and speed are not clamped.
#[must_use]
pub fn set_mode(
    mode: u8,
    primary: Rgb8,
    secondary: Rgb8,
    speed: u16,
    brightness: u8,
) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    writes.extend(UNLOCK);
    match mode {
        RGB_OFF => writes.push(ByteWrite {
            register: REG_MODE,
            value: WIRE_OFF,
        }),
        RGB_STATIC => {
            writes.push(ByteWrite {
                register: REG_MODE,
                value: WIRE_STATIC,
            });
            push_color(&mut writes, REG_COLOR_A, primary, brightness);
        }
        RGB_RAINBOW => {
            writes.push(ByteWrite {
                register: REG_MODE,
                value: WIRE_RAINBOW,
            });
            writes.push(ByteWrite {
                register: REG_BRIGHTNESS_A,
                value: brightness,
            });
            writes.push(ByteWrite {
                register: RAINBOW_AUX,
                value: RAINBOW_AUX_VALUE,
            });
        }
        RGB_BREATHING | RGB_PULSE => {
            writes.push(ByteWrite {
                register: REG_MODE,
                value: WIRE_BREATHING,
            });
            push_color(&mut writes, REG_COLOR_A, primary, brightness);
            push_color(&mut writes, REG_COLOR_B, secondary, brightness);
            let on_time = speed.wrapping_mul(SPEED_MULTIPLIER);
            let transition = if mode == RGB_PULSE { 0 } else { on_time };
            push_speed(&mut writes, on_time, transition);
            writes.push(ByteWrite {
                register: 0x61,
                value: 0x01,
            });
            writes.push(ByteWrite {
                register: 0x6A,
                value: 0x00,
            });
            writes.push(ByteWrite {
                register: 0x6B,
                value: 0x00,
            });
        }
        _ => {}
    }
    writes.extend(LOCK);
    writes
}

/// `DeviceUpdateMode`. The zone color is required for every mode. Mode-specific colors replace it.
///
/// A mode-color list whose length is not 2 sends black as color B. Extra colors are ignored.
/// Off and Rainbow do not put that zone color on the wire.
///
/// # Errors
/// An empty zone list, or an empty mode-color list for Breathing or Pulse, is rejected first.
pub fn mode_update(
    mode: u8,
    zone_colors: &[Rgb8],
    mode_colors: &[Rgb8],
    speed: u16,
    brightness: u8,
) -> Result<Vec<ByteWrite>, PrepareError> {
    let Some(zone_color) = zone_colors.first().copied() else {
        return Err(PrepareError::EmptyZone);
    };
    let (primary, secondary) = if mode == RGB_BREATHING || mode == RGB_PULSE {
        let Some(mode_color) = mode_colors.first().copied() else {
            return Err(PrepareError::EmptyModeColor);
        };
        let secondary = if mode_colors.len() == 2 {
            mode_colors[1]
        } else {
            Rgb8::BLACK
        };
        (mode_color, secondary)
    } else {
        (zone_color, Rgb8::BLACK)
    };
    Ok(set_mode(mode, primary, secondary, speed, brightness))
}

/// CLI `SetMode` command.
///
/// Off and spectrum build a packet with no color bytes when no color is given.
/// Direct requires one color and does not write color B. Breathing and flashing
/// require one color and write color B only when exactly two colors are given.
///
/// # Errors
/// Direct rejects an empty list. Breathing and flashing reject an empty list.
pub fn mode_command(
    mode: u8,
    colors: &[Rgb8],
    speed: u16,
    brightness: u8,
) -> Result<Vec<ByteWrite>, PrepareError> {
    match mode {
        RGB_STATIC => {
            let primary = colors.first().copied().ok_or(PrepareError::EmptyZone)?;
            Ok(set_mode(mode, primary, Rgb8::BLACK, speed, brightness))
        }
        RGB_BREATHING | RGB_PULSE => {
            if colors.is_empty() {
                return Err(PrepareError::EmptyModeColor);
            }
            mode_update(mode, &colors[..1], colors, speed, brightness)
        }
        _ => {
            if let Some(zone_color) = colors.first().copied() {
                mode_update(mode, &[zone_color], &[], speed, brightness)
            } else {
                Ok(set_mode(mode, Rgb8::BLACK, Rgb8::BLACK, speed, brightness))
            }
        }
    }
}

/// Map a wire mode byte. `0x22` with a zero B-to-A word is Pulse. Any other word is Breathing.
/// A failed read (`0xFF`) and any other wire value return Off.
#[must_use]
pub const fn decode_mode(wire: u8, b_to_a: u16) -> u8 {
    if wire == WIRE_BREATHING {
        if b_to_a == 0 {
            RGB_PULSE
        } else {
            RGB_BREATHING
        }
    } else if wire == WIRE_STATIC {
        RGB_STATIC
    } else if wire == WIRE_RAINBOW {
        RGB_RAINBOW
    } else {
        RGB_OFF
    }
}

/// `GetSpeed`: little-endian color A on-time divided by 10, then the low byte of that quotient.
#[must_use]
pub const fn decode_speed(low: u8, high: u8) -> u8 {
    let word = u16::from_le_bytes([low, high]);
    let quotient = word / SPEED_MULTIPLIER;
    quotient.to_le_bytes()[0]
}

/// `GetMode`. A first byte of `0xFF` is read again, and the second byte is kept even if it is `0xFF`.
#[must_use]
pub fn read_mode<B: TuringBus>(bus: &mut B, address: u8) -> u8 {
    let mut wire = read_byte(bus, address, REG_MODE);
    if wire == 0xFF {
        wire = read_byte(bus, address, REG_MODE);
    }
    let b_to_a = if wire == WIRE_BREATHING {
        let low = read_byte(bus, address, REG_B_TO_A_LSB);
        let high = read_byte(bus, address, REG_B_TO_A_LSB.wrapping_add(1));
        u16::from_le_bytes([low, high])
    } else {
        0
    };
    decode_mode(wire, b_to_a)
}

/// `GetSpeed` from color A on-time. A failed read is `0xFF`.
#[must_use]
pub fn read_speed<B: TuringBus>(bus: &mut B, address: u8) -> u8 {
    let low = read_byte(bus, address, REG_A_ON_LSB);
    let high = read_byte(bus, address, REG_A_ON_LSB.wrapping_add(1));
    decode_speed(low, high)
}

/// `GetBrightnessA`. The byte is not clamped. A failed read is `0xFF`.
#[must_use]
pub fn read_brightness<B: TuringBus>(bus: &mut B, address: u8) -> u8 {
    read_byte(bus, address, REG_BRIGHTNESS_A)
}

/// Apply every write. A failed write does not stop the rest, including the lock.
pub fn apply_writes<B: TuringBus>(bus: &mut B, address: u8, writes: &[ByteWrite]) -> usize {
    let mut attempts = 0;
    for write in writes {
        let _ = bus.write_byte_data(address, write.register, write.value);
        attempts += 1;
    }
    attempts
}

fn read_byte<B: TuringBus>(bus: &mut B, address: u8, register: u8) -> u8 {
    bus.read_byte_data(address, register).unwrap_or(0xFF)
}

fn push_color(writes: &mut Vec<ByteWrite>, start: u8, color: Rgb8, brightness: u8) {
    writes.push(ByteWrite {
        register: start,
        value: color.r,
    });
    writes.push(ByteWrite {
        register: start.wrapping_add(1),
        value: color.g,
    });
    writes.push(ByteWrite {
        register: start.wrapping_add(2),
        value: color.b,
    });
    writes.push(ByteWrite {
        register: start.wrapping_add(3),
        value: brightness,
    });
}

fn push_word(writes: &mut Vec<ByteWrite>, low_register: u8, word: u16) {
    let bytes = word.to_le_bytes();
    writes.push(ByteWrite {
        register: low_register,
        value: bytes[0],
    });
    writes.push(ByteWrite {
        register: low_register.wrapping_add(1),
        value: bytes[1],
    });
}

fn push_speed(writes: &mut Vec<ByteWrite>, on_time: u16, transition: u16) {
    push_word(writes, 0x74, transition);
    push_word(writes, 0x64, transition);
    push_word(writes, 0x68, on_time);
    push_word(writes, 0x62, transition);
    push_word(writes, 0x66, on_time);
}

#[cfg(test)]
mod tests {
    use super::{
        ADDRESS, BREATHING_FASTEST, BREATHING_SLOWEST, ByteWrite, DESCRIPTION, DETECTORS,
        FLAG_HAS_BRIGHTNESS, FLAG_HAS_MODE_SPECIFIC_COLOR, FLAG_HAS_PER_LED_COLOR, FLAG_HAS_SPEED,
        FLAG_MANUAL_SAVE, LED_COUNT, LED_NAME, MODES, PULSE_FASTEST, PULSE_SLOWEST, PrepareError,
        RGB_BREATHING, RGB_OFF, RGB_PULSE, RGB_RAINBOW, RGB_STATIC, TuringBus, VENDOR,
        WIRE_BREATHING, WIRE_RAINBOW, ZONE_NAME, accepts_i2c_port, apply_writes, decode_mode,
        decode_speed, direct_update, match_detector, mode_command, mode_from_name, mode_index,
        mode_update, read_brightness, read_mode, read_speed, save_settings, set_mode,
    };

    use openrustygb_domain::Rgb8;

    fn color(red: u8, green: u8, blue: u8) -> Rgb8 {
        Rgb8::new(red, green, blue)
    }

    fn has(writes: &[ByteWrite], register: u8) -> bool {
        writes.iter().any(|write| write.register == register)
    }

    fn at(write: ByteWrite, register: u8, value: u8) {
        assert_eq!((write.register, write.value), (register, value));
    }

    fn seq(writes: &[ByteWrite], start: usize, bytes: &[(u8, u8)]) {
        for (offset, (register, value)) in bytes.iter().enumerate() {
            at(writes[start + offset], *register, *value);
        }
    }

    #[test]
    fn matcher_modes_save_and_static_differ_from_direct() {
        assert_eq!(DETECTORS.len(), 26);
        assert!(accepts_i2c_port(1));
        assert!(!accepts_i2c_port(0));
        assert!(!accepts_i2c_port(2));
        let first = &DETECTORS[0];
        let last = &DETECTORS[25];
        assert_eq!(first.name, "EVGA GeForce RTX 2070 XC Black");
        assert_eq!(
            (
                first.vendor,
                first.device,
                first.subsystem_vendor,
                first.subsystem_device
            ),
            (0x10DE, 0x1F02, 0x3842, 0x2071)
        );
        assert_eq!(
            last.name,
            "EVGA GeForce RTX 2080 Ti FTW3 Ultra Hydro Copper"
        );
        assert_eq!(
            (
                last.vendor,
                last.device,
                last.subsystem_vendor,
                last.subsystem_device
            ),
            (0x10DE, 0x1E07, 0x3842, 0x2489)
        );
        let mut seen = Vec::new();
        for row in DETECTORS {
            let key = (
                row.vendor,
                row.device,
                row.subsystem_vendor,
                row.subsystem_device,
            );
            assert!(!seen.contains(&key), "duplicate {key:04X?}");
            seen.push(key);
            assert_eq!(row.address, ADDRESS);
            assert_eq!(row.vendor, 0x10DE);
            assert_eq!(row.subsystem_vendor, 0x3842);
        }
        assert_eq!(
            match_detector(0x10DE, 0x1F02, 0x3842, 0x2071).map(|row| row.name),
            Some(first.name)
        );
        assert_eq!(match_detector(0x10DE, 0x1F02, 0x3842, 0x0000), None);
        assert_eq!(mode_from_name("spectrum"), Some(RGB_RAINBOW));
        assert_eq!(mode_from_name("flashing"), Some(RGB_PULSE));
        assert_eq!(mode_from_name("rainbow"), None);
        assert_eq!(mode_index(RGB_PULSE), 4);
        assert_eq!(mode_index(WIRE_BREATHING), 0);
        assert_eq!(MODES[0].flags, 0);
        assert_eq!(MODES[0].name, "Off");
        assert_eq!(
            MODES[1].flags,
            FLAG_HAS_BRIGHTNESS | FLAG_HAS_PER_LED_COLOR | FLAG_MANUAL_SAVE
        );
        assert_eq!(MODES[2].flags, FLAG_HAS_BRIGHTNESS | FLAG_MANUAL_SAVE);
        assert_eq!(
            MODES[3].flags,
            FLAG_HAS_SPEED | FLAG_HAS_MODE_SPECIFIC_COLOR | FLAG_MANUAL_SAVE
        );
        assert_eq!(MODES[3].flags & FLAG_HAS_BRIGHTNESS, 0);
        assert_eq!(MODES[4].flags, MODES[3].flags);
        assert_eq!(MODES[3].speed_min, BREATHING_SLOWEST);
        assert_eq!(MODES[3].speed_max, BREATHING_FASTEST);
        assert_eq!(MODES[4].speed_min, PULSE_SLOWEST);
        assert_eq!(MODES[4].speed_max, PULSE_FASTEST);
        assert_eq!(VENDOR, "EVGA");
        assert_eq!(DESCRIPTION, "EVGA Turing RGB GPU Device");
        assert_eq!(ZONE_NAME, "GPU Zone");
        assert_eq!(LED_NAME, "GPU LED");
        assert_eq!(LED_COUNT, 1);
    }

    #[test]
    fn save_direct_static_and_unknown_packets() {
        let saved = save_settings();
        assert_eq!(saved.len(), 7);
        at(saved[5], 0x0E, 0xE0);
        assert_eq!(saved[6], saved[5]);
        assert!(!saved.contains(&ByteWrite {
            register: 0x08,
            value: 0x01
        }));
        assert!(!saved.iter().any(|write| write.register == 0x60));

        let primary = color(0x11, 0x22, 0x33);
        let direct = direct_update(&[primary, color(0xFF, 0, 0)], 0xC8).unwrap();
        assert_eq!(direct.len(), 15);
        seq(
            &direct,
            4,
            &[
                (0x6C, 0x11),
                (0x6D, 0x22),
                (0x6E, 0x33),
                (0x6F, 0xC8),
                (0x70, 0x00),
                (0x71, 0x00),
                (0x72, 0x00),
                (0x73, 0xC8),
                (0x08, 0x01),
            ],
        );
        assert_eq!(direct_update(&[], 1), Err(PrepareError::EmptyZone));

        let static_mode = set_mode(RGB_STATIC, primary, color(9, 9, 9), 0xFFFF, 0x00);
        assert_eq!(static_mode.len(), 12);
        at(static_mode[4], 0x60, 0x01);
        at(static_mode[8], 0x6F, 0x00);
        assert!(!has(&static_mode, 0x70));
        assert_eq!(
            mode_update(RGB_OFF, &[], &[], 0, 0),
            Err(PrepareError::EmptyZone)
        );
        let off = mode_update(RGB_OFF, &[primary], &[color(1, 2, 3)], 50, 9).unwrap();
        assert_eq!(off.len(), 8);
        at(off[4], 0x60, 0x00);
        assert!(!has(&off, 0x6C));
        let unknown = set_mode(0x05, primary, primary, 1, 1);
        assert_eq!(unknown.len(), 7);
        assert!(!has(&unknown, 0x60));
        at(unknown[0], 0x0E, 0xE5);
        at(unknown[3], 0x0E, 0xF9);
        at(unknown[6], 0x0E, 0xE0);
    }

    #[test]
    fn rainbow_breathing_and_pulse_keep_native_speed_order() {
        let primary = color(0x10, 0x20, 0x30);
        let secondary = color(0x40, 0x50, 0x60);
        let rainbow = mode_command(RGB_RAINBOW, &[], 0, 0x64).unwrap();
        assert_eq!(rainbow.len(), 10);
        at(rainbow[4], 0x60, WIRE_RAINBOW);
        at(rainbow[5], 0x6F, 0x64);
        at(rainbow[6], 0x19, 0x11);
        assert!(!has(&rainbow, 0x6C));
        assert_eq!(decode_mode(0x02, 0), RGB_OFF);
        assert_eq!(decode_mode(0x00, 0), RGB_OFF);

        let breathing = mode_command(
            RGB_BREATHING,
            &[primary, secondary, color(1, 1, 1)],
            0x7D,
            0x64,
        )
        .unwrap();
        assert_eq!(breathing[4].value, WIRE_BREATHING);
        assert_eq!(breathing[5].value, 0x10);
        at(breathing[9], 0x70, 0x00);
        seq(
            &breathing,
            13,
            &[
                (0x74, 0xE2),
                (0x75, 0x04),
                (0x64, 0xE2),
                (0x65, 0x04),
                (0x68, 0xE2),
                (0x69, 0x04),
                (0x62, 0xE2),
                (0x63, 0x04),
                (0x66, 0xE2),
                (0x67, 0x04),
            ],
        );
        at(breathing[23], 0x61, 0x01);
        at(breathing[24], 0x6A, 0x00);
        at(breathing[25], 0x6B, 0x00);
    }

    #[test]
    fn pulse_transition_words_are_zero_and_on_time_is_scaled() {
        let primary = color(0x10, 0x20, 0x30);
        let secondary = color(0x40, 0x50, 0x60);
        let pulse = mode_update(
            RGB_PULSE,
            &[color(9, 9, 9)],
            &[primary, secondary],
            0x32,
            0x01,
        )
        .unwrap();
        assert_eq!(pulse[5].value, 0x10);
        assert_eq!(pulse[9].value, 0x40);
        seq(
            &pulse,
            13,
            &[
                (0x74, 0x00),
                (0x75, 0x00),
                (0x64, 0x00),
                (0x65, 0x00),
                (0x68, 0xF4),
                (0x69, 0x01),
                (0x62, 0x00),
                (0x63, 0x00),
                (0x66, 0xF4),
                (0x67, 0x01),
            ],
        );
        let wrapped = set_mode(RGB_BREATHING, primary, secondary, 0x0100, 1);
        at(wrapped[13], 0x74, 0x00);
        at(wrapped[14], 0x75, 0x0A);
        let max_speed = set_mode(RGB_PULSE, primary, secondary, u16::MAX, 1);
        at(max_speed[17], 0x68, 0xF6);
        at(max_speed[18], 0x69, 0xFF);
        assert_eq!(
            mode_command(RGB_BREATHING, &[], 1, 1),
            Err(PrepareError::EmptyModeColor)
        );
        assert_eq!(
            mode_command(RGB_STATIC, &[], 1, 1),
            Err(PrepareError::EmptyZone)
        );
        assert_eq!(decode_mode(WIRE_BREATHING, 0), RGB_PULSE);
        assert_eq!(decode_mode(WIRE_BREATHING, 1), RGB_BREATHING);
        assert_eq!(decode_speed(0x00, 0x0A), 0x00);
        assert_eq!(decode_speed(0xFF, 0xFF), 0x99);
        assert_eq!(decode_speed(0xE2, 0x04), 0x7D);
    }

    #[derive(Default)]
    struct Bus {
        writes: Vec<(u8, u8)>,
        fail_writes: bool,
        script: Vec<Result<u8, &'static str>>,
        cursor: usize,
        read_regs: Vec<u8>,
    }

    impl TuringBus for Bus {
        type Error = &'static str;

        fn write_byte_data(
            &mut self,
            address: u8,
            register: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            assert_eq!(address, ADDRESS);
            self.writes.push((register, value));
            if self.fail_writes {
                Err("nack")
            } else {
                Ok(())
            }
        }

        fn read_byte_data(&mut self, address: u8, register: u8) -> Result<u8, Self::Error> {
            assert_eq!(address, ADDRESS);
            self.read_regs.push(register);
            let next = self.cursor;
            self.cursor += 1;
            self.script.get(next).copied().unwrap_or(Err("empty"))
        }
    }

    #[test]
    fn failed_writes_continue_and_mode_reads_retry_once() {
        let packet = direct_update(&[color(1, 2, 3)], 0x64).unwrap();
        let mut bus = Bus {
            fail_writes: true,
            ..Bus::default()
        };
        let attempts = apply_writes(&mut bus, ADDRESS, &packet);
        assert_eq!(attempts, packet.len());
        assert_eq!(bus.writes.len(), packet.len());
        assert_eq!(bus.writes[0], (0x0E, 0xE5));
        assert_eq!(bus.writes[11], (0x73, 0x64));
        assert_eq!(bus.writes[14], (0x0E, 0xE0));

        let mut retry = Bus {
            script: vec![Err("miss"), Ok(WIRE_BREATHING), Ok(0x00), Ok(0x00)],
            ..Bus::default()
        };
        assert_eq!(read_mode(&mut retry, ADDRESS), RGB_PULSE);
        assert_eq!(retry.read_regs, vec![0x60, 0x60, 0x64, 0x65]);

        let mut ready = Bus {
            script: vec![Ok(0x01), Ok(0x22)],
            ..Bus::default()
        };
        assert_eq!(read_mode(&mut ready, ADDRESS), RGB_STATIC);
        assert_eq!(ready.read_regs, vec![0x60]);

        let mut failed = Bus {
            script: vec![Ok(0xFF), Ok(0xFF)],
            ..Bus::default()
        };
        assert_eq!(read_mode(&mut failed, ADDRESS), RGB_OFF);
        assert_eq!(failed.read_regs, vec![0x60, 0x60]);

        let mut speed = Bus {
            script: vec![Ok(0xE2), Ok(0x04)],
            ..Bus::default()
        };
        assert_eq!(read_speed(&mut speed, ADDRESS), 0x7D);
        assert_eq!(speed.read_regs, vec![0x66, 0x67]);

        let mut dead_speed = Bus {
            script: vec![Err("miss"), Err("miss")],
            ..Bus::default()
        };
        assert_eq!(read_speed(&mut dead_speed, ADDRESS), 0x99);

        let mut bright = Bus {
            script: vec![Ok(0xC8)],
            ..Bus::default()
        };
        assert_eq!(read_brightness(&mut bright, ADDRESS), 0xC8);
        let mut dead_bright = Bus::default();
        assert_eq!(read_brightness(&mut dead_bright, ADDRESS), 0xFF);
    }
}
