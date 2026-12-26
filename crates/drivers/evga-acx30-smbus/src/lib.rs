//! EVGA ACX 30 motherboard lighting (native `EVGASMBusController`).
//!
//! A motherboard `SMBus` controller with subsystem vendor `3842` is probed at
//! address `0x28`. A quick write must succeed, then register `01` must be a
//! positive odd value. Color and mode updates unlock, write, and lock. The
//! device saves each update. This crate does not open `SMBus`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::SmbusByte;

pub const EVGA_SUBSYSTEM_VENDOR: u16 = 0x3842;
pub const SMBUS_ADDRESS: u8 = 0x28;
pub const LED_COUNT: usize = 1;

pub const REG_PRESENCE: u8 = 0x01;
pub const REG_PTYPE: u8 = 0x03;
pub const REG_VER_LOW: u8 = 0x04;
pub const REG_VER_HIGH: u8 = 0x05;
pub const REG_RED: u8 = 0x09;
pub const REG_GREEN: u8 = 0x0A;
pub const REG_BLUE: u8 = 0x0B;
pub const REG_MODE: u8 = 0x0C;
pub const REG_CONTROL: u8 = 0x0E;
pub const REG_SPEED: u8 = 0x19;
pub const REG_21: u8 = 0x21;
pub const REG_22: u8 = 0x22;

pub const MODE_OFF: u8 = 0x00;
pub const MODE_STATIC: u8 = 0x01;
pub const MODE_SPECTRUM_CYCLE: u8 = 0x02;
pub const MODE_BREATHING: u8 = 0x05;
pub const SPEED_MIN: u8 = 0x00;
pub const SPEED_DEFAULT: u8 = 0x04;
pub const SPEED_MAX: u8 = 0xFF;

pub const VENDOR: &str = "EVGA";
pub const DESCRIPTION: &str = "EVGA ACX 30 LED Device";
pub const ZONE_NAME: &str = "Motherboard";
pub const LED_NAME: &str = "Motherboard";

const UNLOCK_FIRST: u8 = 0xE5;
const UNLOCK_SECOND: u8 = 0xE9;
const LOCK_VALUE: u8 = 0xE0;
const OFF_REG_21: u8 = 0xE7;
const OFF_REG_22: u8 = 0xCE;
const ON_REG_21: u8 = 0xE5;
const ON_REG_22: u8 = 0xE7;

/// `(vendor, device)` pairs from `IF_MOBO_SMBUS`, excluding the `vendor == 0`
/// and `0xFFFF/0xFFFF` wildcards.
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
pub enum Op {
    Write { register: u8, value: u8 },
    Read { register: u8 },
}

#[derive(Debug)]
pub enum Error<E> {
    Address(u8),
    ColorCount(usize),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(address) => {
                write!(
                    formatter,
                    "EVGA ACX 30 accepts only SMBus address {address:#04X}"
                )
            }
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "EVGA ACX 30 requires {LED_COUNT} color, got {count}"
                )
            }
            Self::Bus(error) => write!(formatter, "EVGA ACX 30 SMBus transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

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
    mobo_smbus(vendor, device) && subsystem_vendor == EVGA_SUBSYSTEM_VENDOR
}

#[must_use]
pub const fn presence_matches(value: i32) -> bool {
    value > 0 && (value & 1) != 0
}

#[must_use]
pub fn mode_from_name(name: &str) -> Option<u8> {
    match name {
        "off" => Some(MODE_OFF),
        "static" => Some(MODE_STATIC),
        "spectrum" => Some(MODE_SPECTRUM_CYCLE),
        "breathing" => Some(MODE_BREATHING),
        _ => None,
    }
}

#[must_use]
pub fn device_name(board_name: &str) -> String {
    format!("EVGA {board_name}")
}

#[must_use]
pub fn firmware_version(high: u8, low: u8, ptype: u8) -> String {
    let version = (u16::from(high) << 8) | u16::from(low);
    format!("0x{version:X}, ptype 0x{ptype:X}")
}

/// Quick write, then register `01`. A failed quick write does not read.
/// A failed read is not a match. This is the native identity test, not a CLI probe.
#[must_use]
pub fn test_identity<B: SmbusByte>(bus: &mut B, address: u8) -> bool {
    if bus.write_quick(address).is_err() {
        return false;
    }
    match bus.read_byte_data(address, REG_PRESENCE) {
        Ok(value) => presence_matches(i32::from(value)),
        Err(_) => false,
    }
}

#[must_use]
pub const fn unlock_ops() -> [Op; 3] {
    [
        Op::Write {
            register: REG_CONTROL,
            value: UNLOCK_FIRST,
        },
        Op::Write {
            register: REG_CONTROL,
            value: UNLOCK_SECOND,
        },
        Op::Read {
            register: REG_CONTROL,
        },
    ]
}

#[must_use]
pub const fn lock_ops() -> [Op; 2] {
    [
        Op::Write {
            register: REG_CONTROL,
            value: LOCK_VALUE,
        },
        Op::Read {
            register: REG_CONTROL,
        },
    ]
}

#[must_use]
pub const fn mode_ops(mode: u8) -> [Op; 3] {
    if mode == MODE_OFF {
        [
            Op::Write {
                register: REG_21,
                value: OFF_REG_21,
            },
            Op::Write {
                register: REG_22,
                value: OFF_REG_22,
            },
            Op::Write {
                register: REG_MODE,
                value: mode,
            },
        ]
    } else {
        [
            Op::Write {
                register: REG_21,
                value: ON_REG_21,
            },
            Op::Write {
                register: REG_22,
                value: ON_REG_22,
            },
            Op::Write {
                register: REG_MODE,
                value: mode,
            },
        ]
    }
}

#[must_use]
pub const fn color_update(color: Rgb8) -> [Op; 8] {
    [
        unlock_ops()[0],
        unlock_ops()[1],
        unlock_ops()[2],
        Op::Write {
            register: REG_RED,
            value: color.r,
        },
        Op::Write {
            register: REG_GREEN,
            value: color.g,
        },
        Op::Write {
            register: REG_BLUE,
            value: color.b,
        },
        lock_ops()[0],
        lock_ops()[1],
    ]
}

#[must_use]
pub const fn mode_prefix(mode: u8, speed: u8) -> [Op; 9] {
    let mode_bytes = mode_ops(mode);
    [
        unlock_ops()[0],
        unlock_ops()[1],
        unlock_ops()[2],
        mode_bytes[0],
        mode_bytes[1],
        mode_bytes[2],
        Op::Write {
            register: REG_SPEED,
            value: speed,
        },
        lock_ops()[0],
        lock_ops()[1],
    ]
}

#[must_use]
pub fn mode_update(mode: u8, speed: u8, colors: &[Rgb8]) -> Vec<Op> {
    let mut ops = Vec::from(mode_prefix(mode, speed));
    for color in colors {
        ops.extend(color_update(*color));
    }
    ops
}

/// # Errors
///
/// Returns [`Error::Address`] or [`Error::ColorCount`] before any transfer.
/// A later bus error is returned after every operation has been attempted.
pub fn apply_color<B: SmbusByte>(
    bus: &mut B,
    address: u8,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    require_address(address)?;
    let Ok([color]) = <[Rgb8; 1]>::try_from(colors) else {
        return Err(Error::ColorCount(colors.len()));
    };
    apply_ops(bus, address, &color_update(color))
}

/// # Errors
///
/// Returns [`Error::Address`] before any transfer. An empty color list still
/// writes the mode and speed. A bus error is returned after every operation
/// has been attempted.
pub fn apply_mode<B: SmbusByte>(
    bus: &mut B,
    address: u8,
    mode: u8,
    speed: u8,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    require_address(address)?;
    let ops = mode_update(mode, speed, colors);
    apply_ops(bus, address, &ops)
}

fn require_address<E>(address: u8) -> Result<(), Error<E>> {
    if address == SMBUS_ADDRESS {
        Ok(())
    } else {
        Err(Error::Address(SMBUS_ADDRESS))
    }
}

fn apply_ops<B: SmbusByte>(bus: &mut B, address: u8, ops: &[Op]) -> Result<(), Error<B::Error>> {
    let mut first = None;
    for op in ops {
        let result = match *op {
            Op::Write { register, value } => bus.write_byte_data(address, register, value),
            Op::Read { register } => bus.read_byte_data(address, register).map(|_byte| ()),
        };
        if let Err(error) = result
            && first.is_none()
        {
            first = Some(Error::Bus(error));
        }
    }
    match first {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct BusError;

    impl fmt::Display for BusError {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("bus")
        }
    }

    impl std::error::Error for BusError {}

    struct Bus {
        quick: Vec<u8>,
        ops: Vec<Op>,
        fail_quick: bool,
        fail_io: bool,
        presence: u8,
    }

    impl Bus {
        fn present(presence: u8) -> Self {
            Self {
                quick: Vec::new(),
                ops: Vec::new(),
                fail_quick: false,
                fail_io: false,
                presence,
            }
        }
    }

    impl SmbusByte for Bus {
        type Error = BusError;

        fn write_quick(&mut self, address: u8) -> Result<(), Self::Error> {
            self.quick.push(address);
            if self.fail_quick {
                Err(BusError)
            } else {
                Ok(())
            }
        }

        fn read_byte_data(&mut self, _address: u8, command: u8) -> Result<u8, Self::Error> {
            self.ops.push(Op::Read { register: command });
            if self.fail_io {
                Err(BusError)
            } else {
                Ok(self.presence)
            }
        }

        fn write_byte_data(
            &mut self,
            _address: u8,
            command: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            self.ops.push(Op::Write {
                register: command,
                value,
            });
            if self.fail_io { Err(BusError) } else { Ok(()) }
        }
    }

    #[test]
    fn detector_matches_mobo_smbus_evga_and_odd_presence() {
        assert!(mobo_smbus(0, 0x1234));
        assert!(mobo_smbus(0xFFFF, 0xFFFF));
        assert!(!mobo_smbus(0xFFFF, 0xFFFE));
        assert!(mobo_smbus(0x8086, 0x7A23));
        assert!(mobo_smbus(0x1022, 0x790B));
        assert!(!mobo_smbus(0x8086, 0x1234));
        assert!(bus_matches(0x8086, 0x7AA3, EVGA_SUBSYSTEM_VENDOR));
        assert!(!bus_matches(0x8086, 0x7AA3, 0x1043));
        assert!(!bus_matches(0x10DE, 0x1B81, EVGA_SUBSYSTEM_VENDOR));
        assert!(presence_matches(1));
        assert!(presence_matches(0x81));
        assert!(!presence_matches(0));
        assert!(!presence_matches(2));
        assert!(!presence_matches(-1));
        assert!(!presence_matches(256));
        assert_eq!(mode_from_name("breathing"), Some(MODE_BREATHING));
        assert_eq!(mode_from_name("spectrum"), Some(MODE_SPECTRUM_CYCLE));
        assert_eq!(mode_from_name("fade"), None);
        assert_eq!(device_name("Z370 FTW"), "EVGA Z370 FTW");
        assert_eq!(firmware_version(0x0A, 0x0B, 0x00), "0xA0B, ptype 0x0");
        assert_eq!(ZONE_NAME, "Motherboard");
        assert_eq!(DESCRIPTION, "EVGA ACX 30 LED Device");
        assert_eq!(SPEED_DEFAULT, 0x04);

        let mut missing = Bus::present(1);
        missing.fail_quick = true;
        assert!(!test_identity(&mut missing, SMBUS_ADDRESS));
        assert!(missing.ops.is_empty());
        assert_eq!(missing.quick, vec![SMBUS_ADDRESS]);

        let mut even = Bus::present(2);
        assert!(!test_identity(&mut even, SMBUS_ADDRESS));
        assert_eq!(
            even.ops,
            vec![Op::Read {
                register: REG_PRESENCE
            }]
        );

        let mut odd = Bus::present(1);
        assert!(test_identity(&mut odd, SMBUS_ADDRESS));

        let mut broken = Bus::present(1);
        broken.fail_io = true;
        assert!(!test_identity(&mut broken, SMBUS_ADDRESS));
        assert_eq!(
            broken.ops,
            vec![Op::Read {
                register: REG_PRESENCE
            }]
        );
    }

    #[test]
    fn color_and_mode_bytes_match_native_unlock_sequence() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            color_update(color),
            [
                Op::Write {
                    register: 0x0E,
                    value: 0xE5
                },
                Op::Write {
                    register: 0x0E,
                    value: 0xE9
                },
                Op::Read { register: 0x0E },
                Op::Write {
                    register: 0x09,
                    value: 0x11
                },
                Op::Write {
                    register: 0x0A,
                    value: 0x22
                },
                Op::Write {
                    register: 0x0B,
                    value: 0x33
                },
                Op::Write {
                    register: 0x0E,
                    value: 0xE0
                },
                Op::Read { register: 0x0E },
            ]
        );
        assert_eq!(
            mode_ops(MODE_OFF),
            [
                Op::Write {
                    register: 0x21,
                    value: 0xE7
                },
                Op::Write {
                    register: 0x22,
                    value: 0xCE
                },
                Op::Write {
                    register: 0x0C,
                    value: 0x00
                },
            ]
        );
        assert_eq!(
            mode_ops(0x07),
            [
                Op::Write {
                    register: 0x21,
                    value: 0xE5
                },
                Op::Write {
                    register: 0x22,
                    value: 0xE7
                },
                Op::Write {
                    register: 0x0C,
                    value: 0x07
                },
            ]
        );
        let update = mode_update(MODE_STATIC, SPEED_DEFAULT, &[color]);
        assert_eq!(
            &update[..9],
            mode_prefix(MODE_STATIC, SPEED_DEFAULT).as_slice()
        );
        assert_eq!(&update[9..], color_update(color).as_slice());
        assert_eq!(mode_update(MODE_OFF, 0, &[]).len(), 9);
        assert!(
            mode_update(MODE_SPECTRUM_CYCLE, 0xFF, &[])
                .iter()
                .all(|op| {
                    !matches!(
                        op,
                        Op::Write {
                            register: REG_RED | REG_GREEN | REG_BLUE,
                            ..
                        }
                    )
                })
        );
        let two = mode_update(
            MODE_BREATHING,
            SPEED_MIN,
            &[color, Rgb8::new(0xAA, 0xBB, 0xCC)],
        );
        assert_eq!(two.len(), 25);
        assert_eq!(
            two[two.len() - 5],
            Op::Write {
                register: REG_RED,
                value: 0xAA
            }
        );
    }

    #[test]
    fn apply_rejects_bad_input_before_writing_and_attempts_every_op_on_failure() {
        let color = [Rgb8::new(0x11, 0x22, 0x33)];
        let mut bus = Bus::present(1);
        assert!(matches!(
            apply_color(&mut bus, 0x29, &color),
            Err(Error::Address(0x28))
        ));
        assert!(matches!(
            apply_color(&mut bus, SMBUS_ADDRESS, &[]),
            Err(Error::ColorCount(0))
        ));
        assert!(matches!(
            apply_mode(&mut bus, 0x29, MODE_OFF, 0, &color),
            Err(Error::Address(0x28))
        ));
        assert!(bus.ops.is_empty());

        apply_color(&mut bus, SMBUS_ADDRESS, &color).expect("color");
        assert_eq!(bus.ops, color_update(color[0]));
        apply_mode(&mut bus, SMBUS_ADDRESS, MODE_OFF, 0, &[]).expect("off");
        assert_eq!(bus.ops.len(), 8 + 9);

        bus.fail_io = true;
        let before = bus.ops.len();
        assert!(apply_mode(&mut bus, SMBUS_ADDRESS, MODE_STATIC, SPEED_DEFAULT, &color).is_err());
        assert_eq!(
            bus.ops.len() - before,
            mode_update(MODE_STATIC, SPEED_DEFAULT, &color).len()
        );
        assert_eq!(
            &bus.ops[before..],
            mode_update(MODE_STATIC, SPEED_DEFAULT, &color).as_slice()
        );
    }
}
