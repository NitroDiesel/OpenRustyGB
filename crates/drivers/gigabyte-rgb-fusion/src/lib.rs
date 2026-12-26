//! Gigabyte RGB Fusion 1.0 motherboard lighting (native `GigabyteRGBFusionController`).
//!
//! The detector accepts an `IF_MOBO_SMBUS` controller, including vendor `0` and
//! `FFFF/FFFF`, whose subsystem vendor is Gigabyte `1458`. Identity is a quick
//! write at `0x28`, then byte `F2` must be `C4`. Colors are byte-data on bank 1.
//! The mode register is then read and written back plus `0x10`. A failed read
//! returns `-1`, so that write-back byte is `0x0F`. This crate does not open
//! `SMBus`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

pub const SMBUS_ADDRESS: u8 = 0x28;
pub const GIGABYTE_SUB_VENDOR: u16 = 0x1458;
pub const LED_COUNT: usize = 2;
pub const BANK_SWITCH: u8 = 0xF0;
pub const IDENTITY_REG: u8 = 0xF2;
pub const IDENTITY_VALUE: u8 = 0xC4;
pub const ENABLE_REG: u8 = 0x02;
pub const ENABLE_VALUE: u8 = 0x09;
pub const WRITE_MODE_OFFSET: u8 = 0x10;
pub const READ_FAIL_BYTE: u8 = 0xFF;

pub const REG_CH0_MODE: u8 = 0x03;
pub const REG_CH1_MODE: u8 = 0x13;
pub const COMMIT_CH0: u8 = 0x03;
pub const COMMIT_CH1: u8 = 0x0B;
pub const COMMIT_VALUE: u8 = 0x01;

pub const MODE_STATIC: u8 = 0x00;
pub const MODE_BREATHING: u8 = 0x01;
pub const MODE_FLASHING: u8 = 0x02;
pub const SPEED_SLOW: u8 = 0x00;
pub const SPEED_NORMAL: u8 = 0x01;
pub const SPEED_FAST: u8 = 0x02;

pub const SPEED_TIMER_0: [u16; 3] = [0x01E0, 0x00F0, 0x0078];
pub const SPEED_TIMER_1: [u16; 3] = [0x4000, 0x2000, 0x1000];

/// `OpenRGB` `MODE_FLAG_HAS_SPEED` (`1 << 0`).
pub const MODE_FLAG_HAS_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR` (`1 << 5`).
pub const MODE_FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;

pub const NAME: &str = "Gigabyte Motherboard";
pub const VENDOR: &str = "Gigabyte";
pub const DESCRIPTION: &str = "RGB Fusion 1.0";
pub const ZONE_NAMES: [&str; 2] = ["Motherboard", "RGB Header"];

/// `(vendor, device)` pairs from `IF_MOBO_SMBUS`, excluding the wildcards.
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteWrite {
    pub register: u8,
    pub value: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FusionMode {
    Direct,
    Breathing,
    Flashing,
}

impl FusionMode {
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "direct" => Some(Self::Direct),
            "breathing" => Some(Self::Breathing),
            "flashing" => Some(Self::Flashing),
            _ => None,
        }
    }

    #[must_use]
    pub const fn value(self) -> u8 {
        match self {
            Self::Direct => MODE_STATIC,
            Self::Breathing => MODE_BREATHING,
            Self::Flashing => MODE_FLASHING,
        }
    }

    /// Direct has no speed field, so it stays `0` and indexes the slow timers.
    #[must_use]
    pub const fn default_speed(self) -> u8 {
        match self {
            Self::Direct => SPEED_SLOW,
            Self::Breathing | Self::Flashing => SPEED_NORMAL,
        }
    }

    #[must_use]
    pub const fn flags(self) -> u32 {
        match self {
            Self::Direct => MODE_FLAG_HAS_PER_LED_COLOR,
            Self::Breathing | Self::Flashing => MODE_FLAG_HAS_SPEED | MODE_FLAG_HAS_PER_LED_COLOR,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    Speed(u8),
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Speed(speed) => {
                write!(formatter, "RGB Fusion speed {speed} is outside 0 through 2")
            }
        }
    }
}

impl std::error::Error for PrepareError {}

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

#[must_use]
pub const fn bus_matches(vendor: u16, device: u16, subsystem_vendor: u16) -> bool {
    subsystem_vendor == GIGABYTE_SUB_VENDOR && mobo_smbus(vendor, device)
}

#[must_use]
pub const fn wire_mode(mode: u8) -> u8 {
    mode.wrapping_add(WRITE_MODE_OFFSET)
}

/// `GetDeviceMode` compares the raw register with the unoffset mode values.
/// Direct is first, so register `0` selects Direct rather than a later Static
/// entry. A written mode such as `0x10` matches nothing and returns `0`.
#[must_use]
pub const fn mode_index(register: u8) -> usize {
    if register == MODE_STATIC {
        0
    } else if register == MODE_BREATHING {
        1
    } else if register == MODE_FLASHING {
        2
    } else {
        0
    }
}

fn write(register: u8, value: u8) -> ByteWrite {
    ByteWrite { register, value }
}

fn push_timer(writes: &mut Vec<ByteWrite>, msb: u8, lsb_reg: u8, timer: u16) {
    let bytes = timer.to_be_bytes();
    writes.push(write(msb, bytes[0]));
    writes.push(write(lsb_reg, bytes[1]));
}

/// Constructor enable. Not part of `SetLEDColor` or `SetMode`.
#[must_use]
pub fn enable_transfers() -> Vec<ByteWrite> {
    vec![write(BANK_SWITCH, 0x00), write(ENABLE_REG, ENABLE_VALUE)]
}

fn color_channel(led: u8, color: Rgb8) -> Vec<ByteWrite> {
    let (red, green, blue, commit) = if led == 0 {
        (0x00, 0x01, 0x02, COMMIT_CH0)
    } else {
        (0x08, 0x09, 0x0A, COMMIT_CH1)
    };
    vec![
        write(BANK_SWITCH, 0x01),
        write(red, color.r),
        write(green, color.g),
        write(blue, color.b),
        write(commit, COMMIT_VALUE),
        write(BANK_SWITCH, 0x00),
    ]
}

/// `SetLEDColor`, including the mode write-back `raw_mode + 0x10`.
///
/// LED indexes other than 0 and 1 produce no writes. `raw_mode` is the byte a
/// mode-register read would return. This function does not perform that read.
#[must_use]
pub fn led_color_transfers(led: u8, color: Rgb8, raw_mode: u8) -> Vec<ByteWrite> {
    if led > 1 {
        return Vec::new();
    }
    let mode_reg = if led == 0 { REG_CH0_MODE } else { REG_CH1_MODE };
    let mut writes = color_channel(led, color);
    writes.push(write(mode_reg, wire_mode(raw_mode)));
    writes
}

/// `SetAllColors`. One bank switch covers both channels, then each mode
/// register is written back. This is not two `SetLEDColor` calls.
#[must_use]
pub fn all_colors_transfers(color: Rgb8, raw_ch0: u8, raw_ch1: u8) -> Vec<ByteWrite> {
    let mut writes = vec![write(BANK_SWITCH, 0x01)];
    writes.extend(color_channel(0, color).into_iter().skip(1).take(4));
    writes.extend(color_channel(1, color).into_iter().skip(1).take(4));
    writes.push(write(BANK_SWITCH, 0x00));
    writes.push(write(REG_CH0_MODE, wire_mode(raw_ch0)));
    writes.push(write(REG_CH1_MODE, wire_mode(raw_ch1)));
    writes
}

/// `DeviceUpdateLEDs`: one `SetLEDColor` per color. Extra colors past LED 1
/// add nothing. An empty list writes nothing.
#[must_use]
pub fn update_leds_transfers(colors: &[Rgb8], raw_modes: &[u8]) -> Vec<ByteWrite> {
    let mut writes = Vec::new();
    for (led, color) in colors.iter().enumerate() {
        let raw = raw_modes.get(led).copied().unwrap_or(0);
        let Ok(led) = u8::try_from(led) else {
            break;
        };
        writes.extend(led_color_transfers(led, *color, raw));
    }
    writes
}

/// # Errors
///
/// Returns [`PrepareError::Speed`] before any write when `speed` is above 2.
/// Native indexes `speed_table` with no check.
pub fn mode_transfers(mode: u8, speed: u8) -> Result<Vec<ByteWrite>, PrepareError> {
    let Some(timer0) = SPEED_TIMER_0.get(usize::from(speed)).copied() else {
        return Err(PrepareError::Speed(speed));
    };
    let timer1 = SPEED_TIMER_1[usize::from(speed)];
    let wire = wire_mode(mode);
    let mut writes = vec![write(BANK_SWITCH, 0x00), write(REG_CH0_MODE, wire)];
    push_timer(&mut writes, 0x06, 0x07, timer0);
    push_timer(&mut writes, 0x08, 0x09, timer1);
    writes.push(write(REG_CH1_MODE, wire));
    push_timer(&mut writes, 0x16, 0x17, timer0);
    push_timer(&mut writes, 0x18, 0x19, timer1);
    Ok(writes)
}

pub trait FusionBus {
    type Error;

    /// # Errors
    ///
    /// Returns the bus error when the quick write fails.
    fn write_quick(&mut self, address: u8) -> Result<(), Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the byte-data read fails.
    fn read_byte_data(&mut self, address: u8, register: u8) -> Result<u8, Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the byte-data write fails.
    fn write_byte_data(&mut self, address: u8, register: u8, value: u8) -> Result<(), Self::Error>;
}

fn send_writes<B: FusionBus>(
    bus: &mut B,
    address: u8,
    writes: &[ByteWrite],
) -> Result<(), B::Error> {
    let mut failure = None;
    for transfer in writes {
        if let Err(error) = bus.write_byte_data(address, transfer.register, transfer.value)
            && failure.is_none()
        {
            failure = Some(error);
        }
    }
    match failure {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// # Errors
///
/// Returns the first bus error after every write has been attempted.
/// LED indexes other than 0 and 1 perform no transfer.
pub fn apply_led_color<B: FusionBus>(
    bus: &mut B,
    address: u8,
    led: u8,
    color: Rgb8,
) -> Result<(), B::Error> {
    if led > 1 {
        return Ok(());
    }
    let mode_reg = if led == 0 { REG_CH0_MODE } else { REG_CH1_MODE };
    let mut failure = send_writes(bus, address, &color_channel(led, color)).err();
    let raw = match bus.read_byte_data(address, mode_reg) {
        Ok(value) => value,
        Err(error) => {
            if failure.is_none() {
                failure = Some(error);
            }
            READ_FAIL_BYTE
        }
    };
    if let Err(error) = bus.write_byte_data(address, mode_reg, wire_mode(raw))
        && failure.is_none()
    {
        failure = Some(error);
    }
    match failure {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// # Errors
///
/// Returns [`PrepareError::Speed`] before any write when `speed` is above 2,
/// or the first bus error after every mode byte has been attempted.
pub fn apply_mode<B: FusionBus>(
    bus: &mut B,
    address: u8,
    mode: u8,
    speed: u8,
) -> Result<(), ApplyError<B::Error>> {
    let writes = mode_transfers(mode, speed).map_err(ApplyError::Prepare)?;
    send_writes(bus, address, &writes).map_err(ApplyError::Bus)
}

#[derive(Debug)]
pub enum ApplyError<E> {
    Prepare(PrepareError),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prepare(error) => write!(formatter, "{error}"),
            Self::Bus(error) => write!(formatter, "RGB Fusion SMBus transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for ApplyError<E> {}

/// Native `TestForGigabyteRGBFusionController`.
///
/// A failed quick write stops before the `F2` read. The read must return `C4`.
#[must_use]
pub fn test_for_controller<B: FusionBus>(bus: &mut B, address: u8) -> bool {
    if bus.write_quick(address).is_err() {
        return false;
    }
    matches!(
        bus.read_byte_data(address, IDENTITY_REG),
        Ok(IDENTITY_VALUE)
    )
}

#[cfg(test)]
mod tests {
    use super::{
        ApplyError, BANK_SWITCH, ByteWrite, DESCRIPTION, ENABLE_REG, ENABLE_VALUE, FusionBus,
        FusionMode, GIGABYTE_SUB_VENDOR, IDENTITY_REG, IDENTITY_VALUE, LED_COUNT,
        MODE_FLAG_HAS_PER_LED_COLOR, MODE_FLAG_HAS_SPEED, NAME, PrepareError, SMBUS_ADDRESS,
        SPEED_FAST, SPEED_NORMAL, SPEED_SLOW, VENDOR, ZONE_NAMES, all_colors_transfers,
        apply_led_color, apply_mode, bus_matches, enable_transfers, led_color_transfers,
        mode_index, mode_transfers, test_for_controller, update_leds_transfers, wire_mode,
    };
    use openrustygb_domain::Rgb8;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Op {
        Quick,
        Read { register: u8 },
        Write { register: u8, value: u8 },
    }

    struct Bus {
        ops: Vec<Op>,
        fail_writes: Option<usize>,
        writes: usize,
        quick_ok: bool,
        read: Result<u8, &'static str>,
    }

    impl Bus {
        fn ok(read: u8) -> Self {
            Self {
                ops: Vec::new(),
                fail_writes: None,
                writes: 0,
                quick_ok: true,
                read: Ok(read),
            }
        }

        fn writes(&self) -> Vec<ByteWrite> {
            self.ops
                .iter()
                .filter_map(|op| match op {
                    Op::Write { register, value } => Some(ByteWrite {
                        register: *register,
                        value: *value,
                    }),
                    _ => None,
                })
                .collect()
        }
    }

    impl FusionBus for Bus {
        type Error = &'static str;

        fn write_quick(&mut self, _address: u8) -> Result<(), Self::Error> {
            self.ops.push(Op::Quick);
            if self.quick_ok { Ok(()) } else { Err("nack") }
        }

        fn read_byte_data(&mut self, _address: u8, register: u8) -> Result<u8, Self::Error> {
            self.ops.push(Op::Read { register });
            self.read
        }

        fn write_byte_data(
            &mut self,
            _address: u8,
            register: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            let index = self.writes;
            self.writes += 1;
            self.ops.push(Op::Write { register, value });
            if self.fail_writes.is_some_and(|start| index >= start) {
                Err("nack")
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn color_echo_and_mode_bytes_match_native() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            led_color_transfers(0, color, 0x05),
            vec![
                ByteWrite {
                    register: BANK_SWITCH,
                    value: 0x01
                },
                ByteWrite {
                    register: 0x00,
                    value: 0x11
                },
                ByteWrite {
                    register: 0x01,
                    value: 0x22
                },
                ByteWrite {
                    register: 0x02,
                    value: 0x33
                },
                ByteWrite {
                    register: 0x03,
                    value: 0x01
                },
                ByteWrite {
                    register: BANK_SWITCH,
                    value: 0x00
                },
                ByteWrite {
                    register: 0x03,
                    value: 0x15
                },
            ]
        );
        assert_eq!(
            led_color_transfers(1, color, 0xF0),
            vec![
                ByteWrite {
                    register: BANK_SWITCH,
                    value: 0x01
                },
                ByteWrite {
                    register: 0x08,
                    value: 0x11
                },
                ByteWrite {
                    register: 0x09,
                    value: 0x22
                },
                ByteWrite {
                    register: 0x0A,
                    value: 0x33
                },
                ByteWrite {
                    register: 0x0B,
                    value: 0x01
                },
                ByteWrite {
                    register: BANK_SWITCH,
                    value: 0x00
                },
                ByteWrite {
                    register: 0x13,
                    value: 0x00
                },
            ]
        );
        assert!(led_color_transfers(2, color, 0).is_empty());
        assert!(update_leds_transfers(&[], &[]).is_empty());
        let both = update_leds_transfers(&[color, color], &[0x00, 0x02]);
        let all = all_colors_transfers(color, 0x00, 0x02);
        assert_ne!(both, all);
        assert_eq!(all[0].value, 0x01);
        assert_eq!(
            all[all.len() - 2],
            ByteWrite {
                register: 0x03,
                value: wire_mode(0x00)
            }
        );
        assert_eq!(
            all[all.len() - 1],
            ByteWrite {
                register: 0x13,
                value: wire_mode(0x02)
            }
        );
    }

    #[test]
    fn mode_bytes_use_the_speed_table_and_offset() {
        let slow = mode_transfers(FusionMode::Direct.value(), SPEED_SLOW).unwrap();
        assert_eq!(
            slow[0],
            ByteWrite {
                register: BANK_SWITCH,
                value: 0x00
            }
        );
        assert_eq!(
            slow[1],
            ByteWrite {
                register: 0x03,
                value: 0x10
            }
        );
        assert_eq!(
            slow[2],
            ByteWrite {
                register: 0x06,
                value: 0x01
            }
        );
        assert_eq!(
            slow[3],
            ByteWrite {
                register: 0x07,
                value: 0xE0
            }
        );
        assert_eq!(
            slow[4],
            ByteWrite {
                register: 0x08,
                value: 0x40
            }
        );
        assert_eq!(
            slow[5],
            ByteWrite {
                register: 0x09,
                value: 0x00
            }
        );
        assert_eq!(
            slow[6],
            ByteWrite {
                register: 0x13,
                value: 0x10
            }
        );
        let normal = mode_transfers(FusionMode::Breathing.value(), SPEED_NORMAL).unwrap();
        assert_eq!(normal[1].value, 0x11);
        assert_eq!(normal[2].value, 0x00);
        assert_eq!(normal[3].value, 0xF0);
        assert_eq!(normal[4].value, 0x20);
        assert_eq!(normal[5].value, 0x00);
        let fast = mode_transfers(FusionMode::Flashing.value(), SPEED_FAST).unwrap();
        assert_eq!(fast[1].value, 0x12);
        assert_eq!(fast[3].value, 0x78);
        assert_eq!(fast[5].value, 0x00);
        assert!(matches!(
            mode_transfers(0, 3).unwrap_err(),
            PrepareError::Speed(3)
        ));
        assert_eq!(
            enable_transfers(),
            vec![
                ByteWrite {
                    register: BANK_SWITCH,
                    value: 0x00
                },
                ByteWrite {
                    register: ENABLE_REG,
                    value: ENABLE_VALUE
                },
            ]
        );
        assert_eq!(FusionMode::Direct.default_speed(), SPEED_SLOW);
        assert_eq!(FusionMode::Breathing.default_speed(), SPEED_NORMAL);
        assert_eq!(FusionMode::Direct.flags(), MODE_FLAG_HAS_PER_LED_COLOR);
        assert_eq!(
            FusionMode::Flashing.flags(),
            MODE_FLAG_HAS_SPEED | MODE_FLAG_HAS_PER_LED_COLOR
        );
        assert!(FusionMode::from_name("static").is_none());
        assert_eq!(mode_index(0x00), 0);
        assert_eq!(mode_index(0x10), 0);
        assert_eq!(mode_index(0x01), 1);
        assert_eq!(mode_index(0x02), 2);
        assert_eq!(NAME, "Gigabyte Motherboard");
        assert_eq!(VENDOR, "Gigabyte");
        assert_eq!(DESCRIPTION, "RGB Fusion 1.0");
        assert_eq!(ZONE_NAMES, ["Motherboard", "RGB Header"]);
        assert_eq!(LED_COUNT, 2);
        assert_eq!(SMBUS_ADDRESS, 0x28);
    }

    #[test]
    fn matcher_requires_gigabyte_subsystem_and_identity_stops() {
        assert!(bus_matches(0x0000, 0x1234, GIGABYTE_SUB_VENDOR));
        assert!(bus_matches(0xFFFF, 0xFFFF, GIGABYTE_SUB_VENDOR));
        assert!(bus_matches(0x8086, 0x7F23, GIGABYTE_SUB_VENDOR));
        assert!(bus_matches(0x1022, 0x790B, GIGABYTE_SUB_VENDOR));
        assert!(!bus_matches(0xFFFF, 0x0000, GIGABYTE_SUB_VENDOR));
        assert!(!bus_matches(0x0000, 0x1234, 0x1043));
        assert!(!bus_matches(0x10DE, 0x1C81, GIGABYTE_SUB_VENDOR));
        assert!(!bus_matches(0x8086, 0x0001, GIGABYTE_SUB_VENDOR));

        let mut dead = Bus {
            quick_ok: false,
            ..Bus::ok(IDENTITY_VALUE)
        };
        assert!(!test_for_controller(&mut dead, SMBUS_ADDRESS));
        assert_eq!(dead.ops, vec![Op::Quick]);

        let mut good = Bus::ok(IDENTITY_VALUE);
        assert!(test_for_controller(&mut good, SMBUS_ADDRESS));
        assert_eq!(
            good.ops,
            vec![
                Op::Quick,
                Op::Read {
                    register: IDENTITY_REG
                }
            ]
        );

        let mut wrong = Bus::ok(0x00);
        assert!(!test_for_controller(&mut wrong, SMBUS_ADDRESS));
        assert_eq!(wrong.ops.len(), 2);

        let mut broken = Bus {
            read: Err("nack"),
            ..Bus::ok(0)
        };
        assert!(!test_for_controller(&mut broken, SMBUS_ADDRESS));
        assert_eq!(broken.ops.len(), 2);
    }

    #[test]
    fn failed_color_write_still_echoes_and_failed_read_writes_0f() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        let mut bus = Bus {
            fail_writes: Some(0),
            ..Bus::ok(0x05)
        };
        assert_eq!(
            apply_led_color(&mut bus, SMBUS_ADDRESS, 0, color).unwrap_err(),
            "nack"
        );
        assert_eq!(bus.writes(), led_color_transfers(0, color, 0x05));
        assert!(
            bus.ops
                .iter()
                .any(|op| matches!(op, Op::Read { register: 0x03 }))
        );

        let mut failed_read = Bus {
            read: Err("nack"),
            ..Bus::ok(0)
        };
        assert_eq!(
            apply_led_color(&mut failed_read, SMBUS_ADDRESS, 1, color).unwrap_err(),
            "nack"
        );
        assert_eq!(
            failed_read.writes().last().copied(),
            Some(ByteWrite {
                register: 0x13,
                value: 0x0F
            })
        );

        let mut skipped = Bus::ok(0x05);
        assert!(apply_led_color(&mut skipped, SMBUS_ADDRESS, 2, color).is_ok());
        assert!(skipped.ops.is_empty());

        let mut bad_speed = Bus::ok(0);
        assert!(matches!(
            apply_mode(&mut bad_speed, SMBUS_ADDRESS, 0, 9).unwrap_err(),
            ApplyError::Prepare(PrepareError::Speed(9))
        ));
        assert!(bad_speed.ops.is_empty());
    }
}
