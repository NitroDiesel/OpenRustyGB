//! Patriot Viper Steel RGB DRAM (native `PatriotViperSteelController`).
//!
//! The detector is JEDEC `FF7E` and SPD type 12. Address `0x77` must accept a
//! quick write, and at least one SPD slot must start with `PDA1` plus four
//! zero bytes. Direct color is two `SMBus` byte writes per LED. The second
//! write uses green as the register and blue as the value. This crate does
//! not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::SmbusByte;

pub const DETECTOR_NAME: &str = "Patriot Viper Steel";
pub const DEVICE_NAME: &str = "Patriot Viper Steel RGB";
pub const JEDEC_ID: u16 = 0xFF7E;
pub const SPD_DDR4: u8 = 12;
pub const I2C_ADDRESS: u8 = 0x77;
pub const LED_COUNT: usize = 5;
pub const LED0_REGISTER: u8 = 0x17;
pub const MODULE_ID: [u8; 8] = [0x50, 0x44, 0x41, 0x31, 0x00, 0x00, 0x00, 0x00];

#[must_use]
pub const fn accepts_module(jedec: u16, spd_type: u8) -> bool {
    jedec == JEDEC_ID && spd_type == SPD_DDR4
}

#[must_use]
pub fn module_id_matches(bytes: &[u8]) -> bool {
    bytes.len() >= MODULE_ID.len() && bytes[..MODULE_ID.len()] == MODULE_ID
}

/// Quick-write probe at `0x77`. A failed write means the controller is absent.
pub fn probe_address<B: SmbusByte>(bus: &mut B, address: u8) -> bool {
    bus.write_quick(address).is_ok()
}

#[derive(Debug)]
pub enum Error<E> {
    ColorCount(usize),
    Led(usize),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => write!(
                formatter,
                "Patriot Viper Steel requires {LED_COUNT} colors, got {count}"
            ),
            Self::Led(led) => write!(formatter, "Patriot Viper Steel LED {led} is outside 0..5"),
            Self::Bus(error) => {
                write!(
                    formatter,
                    "Patriot Viper Steel SMBus transfer failed: {error}"
                )
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

/// Native `ViperRegisterWrite` for one LED: register gets red, then green is
/// the next register and blue is its value.
#[must_use]
pub fn led_writes(led: usize, color: Rgb8) -> Option<[(u8, u8); 2]> {
    let register = LED0_REGISTER.checked_add(u8::try_from(led).ok()?)?;
    if led >= LED_COUNT {
        return None;
    }
    Some([(register, color.r), (color.g, color.b)])
}

/// Five LED writes in index order.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] when `colors` is not five entries.
pub fn direct_writes(colors: &[Rgb8]) -> Result<[[(u8, u8); 2]; LED_COUNT], Error<()>> {
    let Ok(colors) = <[Rgb8; LED_COUNT]>::try_from(colors) else {
        return Err(Error::ColorCount(colors.len()));
    };
    let mut writes = [[(0, 0); 2]; LED_COUNT];
    for (led, color) in colors.into_iter().enumerate() {
        writes[led] = led_writes(led, color).ok_or(Error::Led(led))?;
    }
    Ok(writes)
}

/// Sends one LED. An out-of-range index does not touch the bus.
///
/// Both bytes are attempted. The first bus error is returned afterward.
///
/// # Errors
///
/// Returns [`Error::Led`] or the first `SMBus` write error.
pub fn apply_led<B: SmbusByte>(
    bus: &mut B,
    address: u8,
    led: usize,
    color: Rgb8,
) -> Result<(), Error<B::Error>> {
    let Some(writes) = led_writes(led, color) else {
        return Err(Error::Led(led));
    };
    write_pairs(bus, address, &writes)
}

/// Sends all five LEDs. A bad color count does not touch the bus.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] or the first `SMBus` write error.
pub fn apply_direct<B: SmbusByte>(
    bus: &mut B,
    address: u8,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    let writes = direct_writes(colors).map_err(|error| match error {
        Error::ColorCount(count) => Error::ColorCount(count),
        Error::Led(led) => Error::Led(led),
        Error::Bus(()) => Error::ColorCount(colors.len()),
    })?;
    let mut first = None;
    for pair in writes {
        if let Err(error) = write_pairs(bus, address, &pair)
            && first.is_none()
        {
            first = Some(error);
        }
    }
    match first {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

fn write_pairs<B: SmbusByte>(
    bus: &mut B,
    address: u8,
    writes: &[(u8, u8)],
) -> Result<(), Error<B::Error>> {
    let mut first = None;
    for (command, value) in writes {
        if let Err(error) = bus.write_byte_data(address, *command, *value)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Bus {
        quick: Vec<u8>,
        writes: Vec<(u8, u8, u8)>,
        fail_quick: bool,
        fail_at: Option<u8>,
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

        fn read_byte_data(&mut self, _address: u8, _command: u8) -> Result<u8, Self::Error> {
            Ok(0)
        }

        fn write_byte_data(
            &mut self,
            address: u8,
            command: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            self.writes.push((address, command, value));
            if self.fail_at == Some(command) {
                Err(BusError)
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn detector_matches_jedec_and_spd_identity() {
        assert!(accepts_module(JEDEC_ID, SPD_DDR4));
        assert!(!accepts_module(0x021D, SPD_DDR4));
        assert!(!accepts_module(JEDEC_ID, 18));
        assert!(module_id_matches(&MODULE_ID));
        let mut broken = MODULE_ID;
        broken[3] = 0x32;
        assert!(!module_id_matches(&broken));
        assert!(!module_id_matches(&[0x50, 0x44]));
        assert_eq!(I2C_ADDRESS, 0x77);
        assert_eq!(DEVICE_NAME, "Patriot Viper Steel RGB");
    }

    #[test]
    fn led_wire_is_red_then_green_register_blue_value() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(led_writes(0, color), Some([(0x17, 0x11), (0x22, 0x33)]));
        assert_eq!(led_writes(4, color), Some([(0x1B, 0x11), (0x22, 0x33)]));
        assert_eq!(led_writes(5, color), None);

        let mut bus = Bus::default();
        assert!(matches!(
            apply_led(&mut bus, I2C_ADDRESS, 5, color),
            Err(Error::Led(5))
        ));
        assert!(bus.writes.is_empty());
        apply_led(&mut bus, I2C_ADDRESS, 1, color).expect("led");
        assert_eq!(bus.writes, vec![(0x77, 0x18, 0x11), (0x77, 0x22, 0x33)]);
    }

    #[test]
    fn direct_writes_all_five_leds_and_stops_before_a_bad_count() {
        let colors = [
            Rgb8::new(1, 2, 3),
            Rgb8::new(4, 5, 6),
            Rgb8::new(7, 8, 9),
            Rgb8::new(10, 11, 12),
            Rgb8::new(13, 14, 15),
        ];
        let writes = direct_writes(&colors).expect("writes");
        assert_eq!(writes[0], [(0x17, 1), (2, 3)]);
        assert_eq!(writes[4], [(0x1B, 13), (14, 15)]);

        let mut bus = Bus::default();
        assert!(matches!(
            apply_direct(&mut bus, I2C_ADDRESS, &colors[..4]),
            Err(Error::ColorCount(4))
        ));
        assert!(bus.writes.is_empty());
        apply_direct(&mut bus, I2C_ADDRESS, &colors).expect("direct");
        assert_eq!(bus.writes.len(), 10);
        assert_eq!(bus.writes[0], (0x77, 0x17, 1));
        assert_eq!(bus.writes[9], (0x77, 14, 15));

        bus.fail_quick = true;
        assert!(!probe_address(&mut bus, I2C_ADDRESS));
        assert_eq!(bus.quick, vec![I2C_ADDRESS]);

        bus.fail_at = Some(0x19);
        let before = bus.writes.len();
        assert!(apply_direct(&mut bus, I2C_ADDRESS, &colors).is_err());
        assert_eq!(bus.writes.len() - before, 10);
    }
}
