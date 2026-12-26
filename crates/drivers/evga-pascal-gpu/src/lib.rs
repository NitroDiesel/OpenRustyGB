//! EVGA Pascal GPU lighting (native `EVGAPascalGPUController`).
//!
//! Five PCI rows share NVIDIA vendor `10DE`, EVGA subsystem vendor `3842`,
//! I2C address `0x49`, and GPU port 1. Color is three `SMBus` byte writes.
//! Saving onboard settings writes register `0x23` with `E5`. This crate does
//! not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::SmbusByte;

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const EVGA_SUBSYSTEM_VENDOR: u16 = 0x3842;
pub const I2C_ADDRESS: u8 = 0x49;
pub const GPU_I2C_PORT: u8 = 1;
pub const LED_COUNT: usize = 1;
pub const REG_RED: u8 = 0x09;
pub const REG_GREEN: u8 = 0x0A;
pub const REG_BLUE: u8 = 0x0B;
pub const REG_MODE: u8 = 0x0C;
pub const REG_SAVE: u8 = 0x23;
pub const SAVE_VALUE: u8 = 0xE5;

pub const MODE_OFF: u8 = 0x00;
pub const MODE_CUSTOM: u8 = 0x01;
pub const MODE_RAINBOW: u8 = 0x02;
pub const MODE_BREATHING: u8 = 0x05;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Off,
    Custom,
    Rainbow,
    Breathing,
}

impl Mode {
    #[must_use]
    pub const fn value(self) -> u8 {
        match self {
            Self::Off => MODE_OFF,
            Self::Custom => MODE_CUSTOM,
            Self::Rainbow => MODE_RAINBOW,
            Self::Breathing => MODE_BREATHING,
        }
    }

    #[must_use]
    pub const fn from_value(value: u8) -> Option<Self> {
        match value {
            MODE_OFF => Some(Self::Off),
            MODE_CUSTOM => Some(Self::Custom),
            MODE_RAINBOW => Some(Self::Rainbow),
            MODE_BREATHING => Some(Self::Breathing),
            _ => None,
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "off" => Some(Self::Off),
            "direct" | "custom" => Some(Self::Custom),
            "rainbow" => Some(Self::Rainbow),
            "breathing" => Some(Self::Breathing),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
    pub i2c_address: u8,
}

const fn detector(name: &'static str, device: u16, subsystem_device: u16) -> Detector {
    Detector {
        name,
        vendor: NVIDIA_VENDOR,
        device,
        subsystem_vendor: EVGA_SUBSYSTEM_VENDOR,
        subsystem_device,
        i2c_address: I2C_ADDRESS,
    }
}

/// Native `REGISTER_I2C_PCI_DETECTOR` rows, in source order.
pub const DETECTORS: [Detector; 5] = [
    detector("EVGA GeForce GTX 1070 FTW DT Gaming", 0x1B81, 0x6274),
    detector("EVGA GeForce GTX 1070 FTW", 0x1B81, 0x6276),
    detector("EVGA GeForce GTX 1070 FTW HYBRID", 0x1B81, 0x6278),
    detector("EVGA GeForce GTX 1070 Ti FTW2", 0x1B82, 0x6775),
    detector("EVGA GeForce GTX 1080 FTW", 0x1B80, 0x6286),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciIds {
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
}

#[must_use]
pub fn match_detector(ids: PciIds) -> Option<&'static Detector> {
    DETECTORS.iter().find(|detector| {
        detector.vendor == ids.vendor
            && detector.device == ids.device
            && detector.subsystem_vendor == ids.subsystem_vendor
            && detector.subsystem_device == ids.subsystem_device
    })
}

#[must_use]
pub const fn accepts_i2c_port(port_id: u8) -> bool {
    port_id == GPU_I2C_PORT
}

#[derive(Debug)]
pub enum Error<E> {
    Port(u8),
    ColorCount(usize),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Port(port) => write!(formatter, "EVGA Pascal accepts only I2C port {port}"),
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "EVGA Pascal requires {LED_COUNT} color, got {count}"
                )
            }
            Self::Bus(error) => write!(formatter, "EVGA Pascal SMBus transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

#[must_use]
pub const fn color_commands(color: Rgb8) -> [(u8, u8); 3] {
    [
        (REG_RED, color.r),
        (REG_GREEN, color.g),
        (REG_BLUE, color.b),
    ]
}

#[must_use]
pub const fn mode_command(mode: Mode) -> (u8, u8) {
    (REG_MODE, mode.value())
}

#[must_use]
pub const fn save_command() -> (u8, u8) {
    (REG_SAVE, SAVE_VALUE)
}

/// Writes red, green, and blue. A bad count or port does not touch the bus.
///
/// # Errors
///
/// Returns [`Error::ColorCount`], [`Error::Port`], or the first bus error after
/// every color register has been attempted.
pub fn apply_color<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    let [color] = colors else {
        return Err(Error::ColorCount(colors.len()));
    };
    if !accepts_i2c_port(port_id) {
        return Err(Error::Port(GPU_I2C_PORT));
    }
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

/// Writes one mode register.
///
/// # Errors
///
/// Returns [`Error::Port`] or the bus error.
pub fn apply_mode<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    mode: Mode,
) -> Result<(), Error<B::Error>> {
    if !accepts_i2c_port(port_id) {
        return Err(Error::Port(GPU_I2C_PORT));
    }
    let (command, value) = mode_command(mode);
    bus.write_byte_data(address, command, value)
        .map_err(Error::Bus)
}

/// Writes the native save sequence. This stores the current settings.
///
/// # Errors
///
/// Returns [`Error::Port`] or the bus error.
pub fn save_settings<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    address: u8,
) -> Result<(), Error<B::Error>> {
    if !accepts_i2c_port(port_id) {
        return Err(Error::Port(GPU_I2C_PORT));
    }
    let (command, value) = save_command();
    bus.write_byte_data(address, command, value)
        .map_err(Error::Bus)
}

/// Reads the mode and color registers.
///
/// # Errors
///
/// Returns [`Error::Port`] before any read, or the first bus error.
pub fn read_state<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    address: u8,
) -> Result<(u8, Rgb8), Error<B::Error>> {
    if !accepts_i2c_port(port_id) {
        return Err(Error::Port(GPU_I2C_PORT));
    }
    let mode = bus.read_byte_data(address, REG_MODE).map_err(Error::Bus)?;
    let red = bus.read_byte_data(address, REG_RED).map_err(Error::Bus)?;
    let green = bus.read_byte_data(address, REG_GREEN).map_err(Error::Bus)?;
    let blue = bus.read_byte_data(address, REG_BLUE).map_err(Error::Bus)?;
    Ok((mode, Rgb8::new(red, green, blue)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Bus {
        writes: Vec<(u8, u8, u8)>,
        fail_at: Option<u8>,
        mode: u8,
        color: Rgb8,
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

        fn write_quick(&mut self, _address: u8) -> Result<(), Self::Error> {
            Ok(())
        }

        fn read_byte_data(&mut self, _address: u8, command: u8) -> Result<u8, Self::Error> {
            Ok(match command {
                REG_MODE => self.mode,
                REG_RED => self.color.r,
                REG_GREEN => self.color.g,
                REG_BLUE => self.color.b,
                _ => 0,
            })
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
    fn detectors_match_native_rows_and_reject_other_vendor() {
        assert_eq!(DETECTORS.len(), 5);
        assert!(DETECTORS.iter().all(|row| row.i2c_address == I2C_ADDRESS));
        let hybrid = match_detector(PciIds {
            vendor: NVIDIA_VENDOR,
            device: 0x1B81,
            subsystem_vendor: EVGA_SUBSYSTEM_VENDOR,
            subsystem_device: 0x6278,
        })
        .expect("hybrid");
        assert_eq!(hybrid.name, "EVGA GeForce GTX 1070 FTW HYBRID");
        assert!(
            match_detector(PciIds {
                vendor: NVIDIA_VENDOR,
                device: 0x1B81,
                subsystem_vendor: 0x1043,
                subsystem_device: 0x6278,
            })
            .is_none()
        );
        assert!(accepts_i2c_port(GPU_I2C_PORT));
        assert!(!accepts_i2c_port(0));
    }

    #[test]
    fn color_mode_and_save_bytes_match_native() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            color_commands(color),
            [(REG_RED, 0x11), (REG_GREEN, 0x22), (REG_BLUE, 0x33)]
        );
        assert_eq!(mode_command(Mode::Breathing), (REG_MODE, MODE_BREATHING));
        assert_eq!(save_command(), (REG_SAVE, SAVE_VALUE));
        assert_eq!(Mode::from_value(0x02), Some(Mode::Rainbow));
        assert_eq!(Mode::from_value(0x04), None);
        assert_eq!(Mode::parse("direct"), Some(Mode::Custom));

        let mut bus = Bus::default();
        assert!(matches!(
            apply_color(&mut bus, 0, I2C_ADDRESS, &[color]),
            Err(Error::Port(1))
        ));
        assert!(bus.writes.is_empty());
        assert!(matches!(
            apply_color(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &[]),
            Err(Error::ColorCount(0))
        ));
        assert!(bus.writes.is_empty());

        apply_color(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &[color]).expect("color");
        assert_eq!(
            bus.writes,
            vec![
                (0x49, REG_RED, 0x11),
                (0x49, REG_GREEN, 0x22),
                (0x49, REG_BLUE, 0x33),
            ]
        );
        apply_mode(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, Mode::Off).expect("mode");
        save_settings(&mut bus, GPU_I2C_PORT, I2C_ADDRESS).expect("save");
        assert_eq!(
            bus.writes[3..],
            [(0x49, REG_MODE, MODE_OFF), (0x49, REG_SAVE, SAVE_VALUE)]
        );

        bus.fail_at = Some(REG_GREEN);
        let before = bus.writes.len();
        assert!(apply_color(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &[color]).is_err());
        assert_eq!(bus.writes.len() - before, 3);
    }

    #[test]
    fn read_state_uses_the_shipped_registers() {
        let mut bus = Bus {
            mode: MODE_CUSTOM,
            color: Rgb8::new(4, 5, 6),
            ..Bus::default()
        };
        assert!(matches!(
            read_state(&mut bus, 2, I2C_ADDRESS),
            Err(Error::Port(1))
        ));
        let (mode, color) = read_state(&mut bus, GPU_I2C_PORT, I2C_ADDRESS).expect("read");
        assert_eq!(mode, MODE_CUSTOM);
        assert_eq!(color, Rgb8::new(4, 5, 6));
    }
}
