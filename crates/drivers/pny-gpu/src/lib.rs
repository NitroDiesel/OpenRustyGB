//! PNY Turing GPU lighting (native `PNYGPUController`).
//!
//! Forty-four PCI rows share I2C address `0x49` and GPU port 1. Cards are
//! `PNY`, `Palit`, and `NVIDIA` reference boards that use this register map.
//! Direct writes blue before green. Cycle and strobe are byte writes starting
//! at `0xE0`. Native `GetMode` reads register `0x00`, not the mode register.
//! This crate does not open `SMBus`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::SmbusByte;

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const PNY_SUBSYSTEM_VENDOR: u16 = 0x196E;
pub const PALIT_SUBSYSTEM_VENDOR: u16 = 0x1569;
pub const I2C_ADDRESS: u8 = 0x49;
pub const GPU_I2C_PORT: u8 = 1;
pub const LED_COUNT: usize = 1;

pub const REG_CONTROL: u8 = 0xE0;
pub const REG_MODE: u8 = 0x60;
pub const REG_RED: u8 = 0x6C;
pub const REG_GREEN: u8 = 0x6D;
pub const REG_BLUE: u8 = 0x6E;
pub const REG_BRIGHTNESS: u8 = 0x6F;
/// Native `GetMode` reads this register. It is `PNY_GPU_MODE_OFF`, not [`REG_MODE`].
pub const MODE_READ_REGISTER: u8 = 0x00;

pub const MODE_OFF: u8 = 0x00;
pub const MODE_DIRECT: u8 = 0x01;
pub const MODE_CYCLE: u8 = 0x02;
pub const MODE_STROBE: u8 = 0x03;

pub const DIRECT_BRIGHTNESS_DEFAULT: u8 = 255;
pub const DIRECT_BRIGHTNESS_MAX: u8 = 100;
pub const CYCLE_SPEED_DEFAULT: u8 = 3;
pub const CYCLE_SPEED_MAX: u8 = 100;
pub const STROBE_SPEED_DEFAULT: u8 = 2;
pub const STROBE_SPEED_MAX: u8 = 255;
pub const STROBE_BRIGHTNESS_DEFAULT: u8 = 255;
pub const STROBE_BRIGHTNESS_MAX: u8 = 100;
pub const STROBE_FADE: u8 = 0x05;
pub const CYCLE_SPEED_TAIL: u8 = 0x1F;

pub const ZONE_NAME: &str = "GPU Zone";
pub const LED_NAME: &str = "GPU LED";
pub const DESCRIPTION: &str = "PNY/Palit RGB GPU Device";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
    pub i2c_address: u8,
}

const fn detector(
    name: &'static str,
    device: u16,
    subsystem_vendor: u16,
    subsystem_device: u16,
) -> Detector {
    Detector {
        name,
        vendor: NVIDIA_VENDOR,
        device,
        subsystem_vendor,
        subsystem_device,
        i2c_address: I2C_ADDRESS,
    }
}

/// Native `REGISTER_I2C_PCI_DETECTOR` rows, in source order.
pub const DETECTORS: [Detector; 44] = [
    detector(
        "PNY GeForce RTX 2060 XLR8 OC EDITION",
        0x1E89,
        0x196E,
        0x1363,
    ),
    detector(
        "PNY GeForce RTX 3060 XLR8 Revel EPIC-X",
        0x2503,
        0x196E,
        0x138E,
    ),
    detector(
        "PNY GeForce RTX 3070 XLR8 Revel EPIC-X",
        0x2484,
        0x196E,
        0x136E,
    ),
    detector(
        "PNY GeForce RTX 3070 XLR8 Revel EPIC-X LHR",
        0x2488,
        0x196E,
        0x138A,
    ),
    detector(
        "PNY GeForce RTX 3080 XLR8 Revel EPIC-X",
        0x2206,
        0x196E,
        0x136B,
    ),
    detector(
        "PNY GeForce RTX 3080 Ti XLR8 Revel EPIC-X",
        0x2208,
        0x196E,
        0x1385,
    ),
    detector(
        "PNY GeForce RTX 3090 XLR8 Revel EPIC-X",
        0x2204,
        0x196E,
        0x136A,
    ),
    detector(
        "Palit GeForce RTX 2070 SUPER Jetstream",
        0x1E84,
        0x10DE,
        0x1E84,
    ),
    detector("Palit GeForce RTX 3060", 0x2503, 0x1569, 0x2503),
    detector("Palit GeForce RTX 3060 LHR", 0x2504, 0x1569, 0x2504),
    detector("Palit GeForce RTX 3060 Ti", 0x2486, 0x1569, 0x2486),
    detector("Palit GeForce RTX 3060 Ti LHR", 0x2489, 0x1569, 0x2489),
    detector("Palit GeForce RTX 3060 Ti Dual", 0x2486, 0x10DE, 0x2486),
    detector("Palit GeForce RTX 3070", 0x2484, 0x1569, 0x2484),
    detector("Palit GeForce RTX 3070 LHR", 0x2488, 0x1569, 0x2488),
    detector(
        "Palit GeForce RTX 3070 Gamerock LHR",
        0x2488,
        0x1569,
        0xF278,
    ),
    detector("Palit GeForce RTX 3070 Ti", 0x2482, 0x1569, 0xF278),
    detector(
        "Palit GeForce RTX 3070 Ti GamingPro",
        0x2482,
        0x1569,
        0x2482,
    ),
    detector("Palit GeForce RTX 3080", 0x2206, 0x1569, 0x2206),
    detector("Palit GeForce RTX 3080 LHR", 0x2216, 0x1569, 0x2216),
    detector("Palit GeForce RTX 3080 Gamerock", 0x2206, 0x1569, 0xF278),
    detector(
        "Palit GeForce RTX 3080 Gamerock LHR",
        0x2216,
        0x1569,
        0xF278,
    ),
    detector(
        "Palit GeForce RTX 3080 12GB GamingPro",
        0x220A,
        0x1569,
        0x220A,
    ),
    detector("Palit GeForce RTX 3080 Ti", 0x2208, 0x1569, 0x2208),
    detector("Palit GeForce RTX 3080 Ti Gamerock", 0x2208, 0x1569, 0xF278),
    detector("Palit GeForce RTX 3090", 0x2204, 0x1569, 0x2204),
    detector("Palit GeForce RTX 3090 Gamerock", 0x2204, 0x1569, 0xF278),
    detector("Palit GeForce RTX 3090 Ti Gamerock", 0x2203, 0x1569, 0xF294),
    detector("Palit GeForce RTX 4070 Ti", 0x2782, 0x1569, 0xF296),
    detector("Palit GeForce RTX 4070 Ti Gamerock", 0x2782, 0x1569, 0xF294),
    detector(
        "Palit GeForce RTX 4070 Ti SUPER GamingPro",
        0x2705,
        0x1569,
        0xF298,
    ),
    detector("Palit GeForce RTX 4080 GamingPro", 0x2704, 0x1569, 0xF298),
    detector(
        "Palit GeForce RTX 4080 SUPER GamingPro",
        0x2702,
        0x1569,
        0xF298,
    ),
    detector("Palit GeForce RTX 4090 Gamerock", 0x2684, 0x1569, 0xF296),
    detector(
        "Palit GeForce RTX 5060 Ti White OC 16GB",
        0x2D04,
        0x1569,
        0xF330,
    ),
    detector("Palit GeForce RTX 5070 GamingPro", 0x2F04, 0x1569, 0xF324),
    detector("Palit GeForce RTX 5070 Ti GameRock", 0x2C05, 0x1569, 0xF320),
    detector(
        "Palit GeForce RTX 5070 Ti GamingPro",
        0x2C05,
        0x1569,
        0xF322,
    ),
    detector(
        "Palit GeForce RTX 5070 Ti GamingPro-S",
        0x2C05,
        0x1569,
        0xF332,
    ),
    detector("Palit GeForce RTX 5080 GameRock", 0x2C02, 0x1569, 0xF320),
    detector("Palit GeForce RTX 5080 GamingPro", 0x2C02, 0x1569, 0xF322),
    detector("Palit GeForce RTX 5090 Gamerock", 0x2B85, 0x1569, 0xF318),
    detector("NVIDIA GeForce RTX 2060 SUPER", 0x1F08, 0x10DE, 0x1F08),
    detector("NVIDIA GeForce RTX 2080 SUPER", 0x1E81, 0x10DE, 0x1E81),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciIds {
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
}

#[derive(Debug)]
pub enum Error<E> {
    Port(u8),
    Address(u8),
    ColorCount(usize),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Port(port) => write!(formatter, "PNY GPU accepts only I2C port {port}"),
            Self::Address(address) => {
                write!(formatter, "PNY GPU accepts only I2C address {address:#04X}")
            }
            Self::ColorCount(count) => {
                write!(formatter, "PNY GPU requires {LED_COUNT} color, got {count}")
            }
            Self::Bus(error) => write!(formatter, "PNY GPU SMBus transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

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

#[must_use]
pub fn vendor_from_name(name: &str) -> &str {
    name.split_once(' ').map_or(name, |(vendor, _)| vendor)
}

#[must_use]
pub const fn off_writes() -> [(u8, u8); 2] {
    [(REG_CONTROL, 0x00), (REG_MODE, MODE_OFF)]
}

#[must_use]
pub const fn direct_writes(color: Rgb8, brightness: u8) -> [(u8, u8); 6] {
    [
        (REG_CONTROL, 0x00),
        (REG_MODE, MODE_DIRECT),
        (REG_RED, color.r),
        (REG_BLUE, color.b),
        (REG_GREEN, color.g),
        (REG_BRIGHTNESS, brightness),
    ]
}

#[must_use]
pub const fn cycle_writes(speed: u8) -> [(u8, u8); 4] {
    [
        (REG_CONTROL, MODE_DIRECT),
        (REG_CONTROL + 1, 0x00),
        (REG_CONTROL + 2, speed),
        (REG_CONTROL + 3, CYCLE_SPEED_TAIL),
    ]
}

#[must_use]
pub const fn strobe_writes(color: Rgb8, speed: u8, brightness: u8) -> [(u8, u8); 9] {
    [
        (REG_CONTROL, MODE_CYCLE),
        (REG_CONTROL + 1, 0x00),
        (REG_CONTROL + 2, speed),
        (REG_CONTROL + 3, 0x00),
        (REG_CONTROL + 4, color.r),
        (REG_CONTROL + 5, color.g),
        (REG_CONTROL + 6, color.b),
        (REG_CONTROL + 7, brightness),
        (REG_CONTROL + 8, STROBE_FADE),
    ]
}

/// # Errors
///
/// Returns [`Error::Address`] before a read when `address` is not `0x49`.
/// Returns [`Error::Bus`] when the register read fails. The register is
/// [`MODE_READ_REGISTER`].
pub fn read_mode<B: SmbusByte>(bus: &mut B, address: u8) -> Result<u8, Error<B::Error>> {
    if address != I2C_ADDRESS {
        return Err(Error::Address(I2C_ADDRESS));
    }
    bus.read_byte_data(address, MODE_READ_REGISTER)
        .map_err(Error::Bus)
}

/// # Errors
///
/// Returns [`Error::Port`] or [`Error::Address`] before any write.
pub fn apply_off<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    address: u8,
) -> Result<(), Error<B::Error>> {
    require_endpoint(port_id, address)?;
    write_all(bus, address, off_writes())
}

/// # Errors
///
/// Returns [`Error::Port`], [`Error::Address`], or [`Error::ColorCount`] before
/// any write. Brightness is not clamped to [`DIRECT_BRIGHTNESS_MAX`].
pub fn apply_direct<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    colors: &[Rgb8],
    brightness: u8,
) -> Result<(), Error<B::Error>> {
    require_endpoint(port_id, address)?;
    let color = require_color(colors)?;
    write_all(bus, address, direct_writes(color, brightness))
}

/// # Errors
///
/// Returns [`Error::Port`] or [`Error::Address`] before any write. Speed is not
/// clamped to [`CYCLE_SPEED_MAX`].
pub fn apply_cycle<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    speed: u8,
) -> Result<(), Error<B::Error>> {
    require_endpoint(port_id, address)?;
    write_all(bus, address, cycle_writes(speed))
}

/// # Errors
///
/// Returns [`Error::Port`], [`Error::Address`], or [`Error::ColorCount`] before
/// any write. Speed and brightness are not clamped to the mode metadata maxima.
pub fn apply_strobe<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    colors: &[Rgb8],
    speed: u8,
    brightness: u8,
) -> Result<(), Error<B::Error>> {
    require_endpoint(port_id, address)?;
    let color = require_color(colors)?;
    write_all(bus, address, strobe_writes(color, speed, brightness))
}

fn require_endpoint<E>(port_id: u8, address: u8) -> Result<(), Error<E>> {
    if !accepts_i2c_port(port_id) {
        return Err(Error::Port(GPU_I2C_PORT));
    }
    if address != I2C_ADDRESS {
        return Err(Error::Address(I2C_ADDRESS));
    }
    Ok(())
}

fn require_color<E>(colors: &[Rgb8]) -> Result<Rgb8, Error<E>> {
    let Ok([color]) = <[Rgb8; 1]>::try_from(colors) else {
        return Err(Error::ColorCount(colors.len()));
    };
    Ok(color)
}

fn write_all<B: SmbusByte, const N: usize>(
    bus: &mut B,
    address: u8,
    writes: [(u8, u8); N],
) -> Result<(), Error<B::Error>> {
    let mut first = None;
    for (register, value) in writes {
        if let Err(error) = bus.write_byte_data(address, register, value)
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

    #[derive(Default)]
    struct Bus {
        writes: Vec<(u8, u8, u8)>,
        reads: Vec<(u8, u8)>,
        fail: bool,
        mode: u8,
    }

    impl SmbusByte for Bus {
        type Error = BusError;

        fn write_quick(&mut self, _address: u8) -> Result<(), Self::Error> {
            Ok(())
        }

        fn read_byte_data(&mut self, address: u8, command: u8) -> Result<u8, Self::Error> {
            self.reads.push((address, command));
            if self.fail {
                Err(BusError)
            } else {
                Ok(self.mode)
            }
        }

        fn write_byte_data(
            &mut self,
            address: u8,
            command: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            self.writes.push((address, command, value));
            if self.fail { Err(BusError) } else { Ok(()) }
        }
    }

    fn ids(device: u16, subsystem_vendor: u16, subsystem_device: u16) -> PciIds {
        PciIds {
            vendor: NVIDIA_VENDOR,
            device,
            subsystem_vendor,
            subsystem_device,
        }
    }

    #[test]
    fn detectors_match_native_rows_and_port() {
        assert_eq!(DETECTORS.len(), 44);
        assert!(DETECTORS.iter().all(|row| row.i2c_address == I2C_ADDRESS));
        assert!(DETECTORS.windows(2).all(|pair| pair[0] != pair[1]));
        let xlr8 = match_detector(ids(0x1E89, PNY_SUBSYSTEM_VENDOR, 0x1363)).expect("2060");
        assert_eq!(xlr8.name, "PNY GeForce RTX 2060 XLR8 OC EDITION");
        assert_eq!(vendor_from_name(xlr8.name), "PNY");
        let jetstream = match_detector(ids(0x1E84, NVIDIA_VENDOR, 0x1E84)).expect("jetstream");
        assert_eq!(jetstream.name, "Palit GeForce RTX 2070 SUPER Jetstream");
        assert_eq!(vendor_from_name(jetstream.name), "Palit");
        let reference = match_detector(ids(0x1E81, NVIDIA_VENDOR, 0x1E81)).expect("2080s");
        assert_eq!(reference.name, "NVIDIA GeForce RTX 2080 SUPER");
        assert_eq!(vendor_from_name(reference.name), "NVIDIA");
        assert!(match_detector(ids(0x2503, PALIT_SUBSYSTEM_VENDOR, 0x2503)).is_some());
        assert!(match_detector(ids(0x2503, PNY_SUBSYSTEM_VENDOR, 0x2503)).is_none());
        assert!(
            match_detector(ids(0x2488, PALIT_SUBSYSTEM_VENDOR, 0xF278))
                .is_some_and(|row| row.name == "Palit GeForce RTX 3070 Gamerock LHR")
        );
        assert!(
            match_detector(ids(0x2482, PALIT_SUBSYSTEM_VENDOR, 0xF278))
                .is_some_and(|row| row.name == "Palit GeForce RTX 3070 Ti")
        );
        assert!(accepts_i2c_port(GPU_I2C_PORT));
        assert!(!accepts_i2c_port(0));
        assert_eq!(DESCRIPTION, "PNY/Palit RGB GPU Device");
        assert_eq!(ZONE_NAME, "GPU Zone");
        assert_eq!(LED_NAME, "GPU LED");
        assert_eq!(DIRECT_BRIGHTNESS_DEFAULT, 255);
        assert_eq!(DIRECT_BRIGHTNESS_MAX, 100);
        assert_eq!(CYCLE_SPEED_MAX, 100);
        assert_eq!(STROBE_SPEED_MAX, 255);
    }

    #[test]
    fn packets_keep_direct_blue_before_green_and_unclamped_bytes() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(off_writes(), [(0xE0, 0x00), (0x60, 0x00)]);
        assert_eq!(
            direct_writes(color, DIRECT_BRIGHTNESS_DEFAULT),
            [
                (0xE0, 0x00),
                (0x60, 0x01),
                (0x6C, 0x11),
                (0x6E, 0x33),
                (0x6D, 0x22),
                (0x6F, 0xFF),
            ]
        );
        assert_eq!(
            cycle_writes(0x65),
            [(0xE0, 0x01), (0xE1, 0x00), (0xE2, 0x65), (0xE3, 0x1F)]
        );
        assert_eq!(
            strobe_writes(color, STROBE_SPEED_DEFAULT, 0x64),
            [
                (0xE0, 0x02),
                (0xE1, 0x00),
                (0xE2, 0x02),
                (0xE3, 0x00),
                (0xE4, 0x11),
                (0xE5, 0x22),
                (0xE6, 0x33),
                (0xE7, 0x64),
                (0xE8, 0x05),
            ]
        );
        assert_eq!(MODE_READ_REGISTER, 0x00);
        assert_ne!(MODE_READ_REGISTER, REG_MODE);
    }

    #[test]
    fn apply_rejects_bad_input_before_writing_and_keeps_going_after_bus_failure() {
        let color = [Rgb8::new(0x11, 0x22, 0x33)];
        let mut bus = Bus::default();
        assert!(matches!(
            apply_direct(&mut bus, 0, I2C_ADDRESS, &color, 1),
            Err(Error::Port(1))
        ));
        assert!(matches!(
            apply_direct(&mut bus, GPU_I2C_PORT, 0x50, &color, 1),
            Err(Error::Address(0x49))
        ));
        assert!(matches!(
            apply_direct(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &[], 1),
            Err(Error::ColorCount(0))
        ));
        assert!(matches!(
            apply_strobe(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &color[..0], 1, 1),
            Err(Error::ColorCount(0))
        ));
        assert!(bus.writes.is_empty());

        apply_direct(
            &mut bus,
            GPU_I2C_PORT,
            I2C_ADDRESS,
            &color,
            DIRECT_BRIGHTNESS_DEFAULT,
        )
        .expect("direct");
        assert_eq!(bus.writes.len(), 6);
        assert_eq!(bus.writes[3], (I2C_ADDRESS, REG_BLUE, 0x33));
        assert_eq!(bus.writes[4], (I2C_ADDRESS, REG_GREEN, 0x22));
        apply_off(&mut bus, GPU_I2C_PORT, I2C_ADDRESS).expect("off");
        apply_cycle(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, CYCLE_SPEED_MAX + 1).expect("cycle");
        assert_eq!(bus.writes[bus.writes.len() - 2].2, CYCLE_SPEED_MAX + 1);
        apply_strobe(
            &mut bus,
            GPU_I2C_PORT,
            I2C_ADDRESS,
            &color,
            STROBE_SPEED_DEFAULT,
            STROBE_BRIGHTNESS_MAX,
        )
        .expect("strobe");
        assert_eq!(
            *bus.writes.last().expect("fade"),
            (I2C_ADDRESS, 0xE8, STROBE_FADE)
        );

        read_mode(&mut bus, I2C_ADDRESS).expect("mode");
        assert_eq!(bus.reads, [(I2C_ADDRESS, MODE_READ_REGISTER)]);
        assert!(read_mode(&mut bus, 0x50).is_err());
        assert_eq!(bus.reads.len(), 1);

        bus.fail = true;
        let before = bus.writes.len();
        assert!(apply_direct(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &color, 1).is_err());
        assert_eq!(bus.writes.len() - before, 6);
        assert!(apply_strobe(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &color, 1, 1).is_err());
        assert_eq!(bus.writes.len() - before, 15);
    }
}
