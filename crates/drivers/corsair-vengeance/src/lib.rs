//! Corsair Vengeance RGB DDR4 (native `CorsairVengeanceController`).
//!
//! The detector is one `DRAM` row: JEDEC `021D` and SPD type 12. Each SPD
//! slot is probed at `address + 8` and `address - 0x40 + 8`. A stick answers
//! quick-write and returns `BA` from registers `A0` through `AF`. Color is
//! five `SMBus` byte writes. Native `SetMode` ignores the requested mode and
//! always writes single-color mode. This crate does not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::SmbusByte;

pub const DETECTOR_NAME: &str = "Corsair Vengeance RGB DRAM";
pub const DEVICE_NAME: &str = "Corsair Vengeance RGB";
pub const JEDEC_CORSAIR: u16 = 0x021D;
pub const SPD_DDR4: u8 = 12;
pub const LED_COUNT: usize = 1;
pub const IDENTITY_BYTE: u8 = 0xBA;
pub const IDENTITY_START: u8 = 0xA0;
pub const IDENTITY_END: u8 = 0xB0;

pub const CMD_FADE_TIME: u8 = 0xA4;
pub const CMD_HOLD_TIME: u8 = 0xA5;
pub const CMD_MODE: u8 = 0xA6;
pub const CMD_RED: u8 = 0xB0;
pub const CMD_GREEN: u8 = 0xB1;
pub const CMD_BLUE: u8 = 0xB2;

pub const MODE_SINGLE: u8 = 0x00;
pub const MODE_FADE: u8 = 0x01;
pub const MODE_PULSE: u8 = 0x02;

#[must_use]
pub const fn accepts_module(jedec: u16, spd_type: u8) -> bool {
    jedec == JEDEC_CORSAIR && spd_type == SPD_DDR4
}

/// Native probe addresses for one SPD slot.
#[must_use]
pub const fn rgb_addresses(spd_address: u8) -> [u8; 2] {
    [
        spd_address.wrapping_add(8),
        spd_address.wrapping_sub(0x40).wrapping_add(8),
    ]
}

#[derive(Debug)]
pub enum Error<E> {
    ColorCount(usize),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => write!(
                formatter,
                "Corsair Vengeance requires {LED_COUNT} color, got {count}"
            ),
            Self::Bus(error) => write!(
                formatter,
                "Corsair Vengeance SMBus transfer failed: {error}"
            ),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

/// Quick-write, then require `BA` at every register in `A0..AF`.
///
/// A failed quick-write returns `Ok(false)` and does not read. A later read
/// error is returned. A non-`BA` byte returns `Ok(false)` after the scan.
///
/// # Errors
///
/// Returns [`Error::Bus`] when a byte read fails.
pub fn probe_identity<B: SmbusByte>(bus: &mut B, address: u8) -> Result<bool, Error<B::Error>> {
    if bus.write_quick(address).is_err() {
        return Ok(false);
    }
    let mut command = IDENTITY_START;
    while command < IDENTITY_END {
        let byte = bus.read_byte_data(address, command).map_err(Error::Bus)?;
        if byte != IDENTITY_BYTE {
            return Ok(false);
        }
        command += 1;
    }
    Ok(true)
}

/// Native `SetLEDColor` writes, in order. The mode byte is always single.
#[must_use]
pub const fn color_commands(color: Rgb8) -> [(u8, u8); 5] {
    [
        (CMD_FADE_TIME, 0x00),
        (CMD_RED, color.r),
        (CMD_GREEN, color.g),
        (CMD_BLUE, color.b),
        (CMD_MODE, MODE_SINGLE),
    ]
}

/// Native `SetMode` discards the requested mode and writes single-color mode.
#[must_use]
pub const fn mode_command() -> (u8, u8) {
    (CMD_MODE, MODE_SINGLE)
}

/// Sends the five color writes. A bad color count does not touch the bus.
///
/// Every command is attempted. The first bus error is returned afterward.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] or the first `SMBus` write error.
pub fn apply_color<B: SmbusByte>(
    bus: &mut B,
    address: u8,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    let [color] = colors else {
        return Err(Error::ColorCount(colors.len()));
    };
    let mut first = None;
    for (command, value) in color_commands(*color) {
        if let Err(error) = bus.write_byte_data(address, command, value)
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

/// Sends the native mode write.
///
/// # Errors
///
/// Returns the `SMBus` write error.
pub fn apply_mode<B: SmbusByte>(bus: &mut B, address: u8) -> Result<(), Error<B::Error>> {
    let (command, value) = mode_command();
    bus.write_byte_data(address, command, value)
        .map_err(Error::Bus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Bus {
        quick: Vec<u8>,
        reads: Vec<(u8, u8)>,
        writes: Vec<(u8, u8, u8)>,
        identity: u8,
        fail_quick: bool,
        fail_read_at: Option<u8>,
        fail_write_at: Option<u8>,
    }

    #[derive(Debug)]
    struct BusError;

    impl fmt::Display for BusError {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("bus")
        }
    }

    impl std::error::Error for BusError {}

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

        fn read_byte_data(&mut self, address: u8, command: u8) -> Result<u8, Self::Error> {
            self.reads.push((address, command));
            if self.fail_read_at == Some(command) {
                return Err(BusError);
            }
            Ok(self.identity)
        }

        fn write_byte_data(
            &mut self,
            address: u8,
            command: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            self.writes.push((address, command, value));
            if self.fail_write_at == Some(command) {
                Err(BusError)
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn module_matcher_and_addresses_follow_the_detector() {
        assert!(accepts_module(JEDEC_CORSAIR, SPD_DDR4));
        assert!(!accepts_module(0x0117, SPD_DDR4));
        assert!(!accepts_module(JEDEC_CORSAIR, 18));
        assert_eq!(rgb_addresses(0x50), [0x58, 0x18]);
        assert_eq!(rgb_addresses(0x57), [0x5F, 0x1F]);
        assert_eq!(LED_COUNT, 1);
        assert_eq!(DEVICE_NAME, "Corsair Vengeance RGB");
    }

    #[test]
    fn identity_requires_quick_write_then_sixteen_ba_bytes() {
        let mut bus = Bus {
            identity: IDENTITY_BYTE,
            fail_quick: true,
            ..Bus::default()
        };
        assert!(!probe_identity(&mut bus, 0x58).expect("quick"));
        assert!(bus.reads.is_empty());

        let mut bus = Bus {
            identity: IDENTITY_BYTE,
            ..Bus::default()
        };
        assert!(probe_identity(&mut bus, 0x58).expect("match"));
        assert_eq!(bus.reads.len(), 16);
        assert_eq!(bus.reads[0], (0x58, 0xA0));
        assert_eq!(bus.reads[15], (0x58, 0xAF));

        bus.identity = 0x00;
        bus.reads.clear();
        assert!(!probe_identity(&mut bus, 0x58).expect("mismatch"));
        assert_eq!(bus.reads.len(), 1);

        bus.identity = IDENTITY_BYTE;
        bus.fail_read_at = Some(0xA2);
        assert!(probe_identity(&mut bus, 0x58).is_err());
    }

    #[test]
    fn color_writes_are_native_and_mode_ignores_fade() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            color_commands(color),
            [
                (CMD_FADE_TIME, 0x00),
                (CMD_RED, 0x11),
                (CMD_GREEN, 0x22),
                (CMD_BLUE, 0x33),
                (CMD_MODE, MODE_SINGLE),
            ]
        );
        assert_eq!(mode_command(), (CMD_MODE, MODE_SINGLE));
        assert_eq!(MODE_FADE, 0x01);
        assert_eq!(MODE_PULSE, 0x02);

        let mut bus = Bus::default();
        let error = apply_color(&mut bus, 0x58, &[]).expect_err("count");
        assert!(matches!(error, Error::ColorCount(0)));
        assert!(bus.writes.is_empty());

        apply_color(&mut bus, 0x58, &[color]).expect("color");
        assert_eq!(
            bus.writes,
            vec![
                (0x58, 0xA4, 0x00),
                (0x58, 0xB0, 0x11),
                (0x58, 0xB1, 0x22),
                (0x58, 0xB2, 0x33),
                (0x58, 0xA6, 0x00),
            ]
        );
        apply_mode(&mut bus, 0x18).expect("mode");
        assert_eq!(bus.writes.last(), Some(&(0x18, CMD_MODE, MODE_SINGLE)));

        bus.fail_write_at = Some(CMD_GREEN);
        let before = bus.writes.len();
        assert!(apply_color(&mut bus, 0x58, &[color]).is_err());
        assert_eq!(bus.writes.len() - before, 5);
    }
}
