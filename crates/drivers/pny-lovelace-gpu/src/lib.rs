//! PNY Lovelace GPU lighting (native `PNYLovelaceGPUController`).
//!
//! Twelve PCI rows share NVIDIA vendor `10DE`, PNY subsystem vendor `196E`,
//! I2C address `0x60`, and GPU port 1. Every update is a 7-byte `SMBus` block
//! at register `0x02`. Effect speeds are subtracted from a mode maximum.
//! This crate does not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::I2cBlock;

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const PNY_SUBSYSTEM_VENDOR: u16 = 0x196E;
pub const I2C_ADDRESS: u8 = 0x60;
pub const GPU_I2C_PORT: u8 = 1;
pub const LED_COUNT: usize = 3;
pub const REGISTER: u8 = 0x02;
pub const PACKET_LEN: usize = 7;

pub const MODE_OFF: u8 = 0x00;
pub const MODE_BREATH: u8 = 0x02;
pub const MODE_CYCLE: u8 = 0x03;
pub const MODE_WAVE: u8 = 0x04;
pub const MODE_FLASH: u8 = 0x05;
pub const MODE_STATIC: u8 = 0x06;

pub const CYCLE_SPEED_MAX: u8 = 0xB2;
pub const BREATH_SPEED_MAX: u8 = 0x19;
pub const WAVE_SPEED_MAX: u8 = 0xBF;
pub const FLASH_SPEED_MAX: u8 = 0x4D;
pub const CYCLE_SPEED_DEFAULT: u8 = 0x89;
pub const BREATH_SPEED_DEFAULT: u8 = 0x09;
pub const WAVE_SPEED_DEFAULT: u8 = 0x60;
pub const FLASH_SPEED_DEFAULT: u8 = 0x27;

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
        subsystem_vendor: PNY_SUBSYSTEM_VENDOR,
        subsystem_device,
        i2c_address: I2C_ADDRESS,
    }
}

/// Native `REGISTER_I2C_PCI_DETECTOR` rows, in source order.
pub const DETECTORS: [Detector; 13] = [
    detector("PNY GeForce RTX 4070 Ti XLR8 VERTO Epic-X", 0x2782, 0x13D4),
    detector("PNY GeForce RTX 4070 Ti XLR8 VERTO REV1", 0x2782, 0x13B1),
    detector("PNY GeForce RTX 4070 Ti XLR8 VERTO REV2", 0x2782, 0x13D5),
    detector("PNY GeForce RTX 4070 Ti XLR8 VERTO OC", 0x2782, 0x13B2),
    detector(
        "PNY GeForce RTX 4070 Ti Super XLR8 VERTO OC",
        0x2705,
        0x141C,
    ),
    detector("PNY GeForce RTX 4080 XLR8 UPRISING", 0x2704, 0x13C2),
    detector("PNY GeForce RTX 4080 XLR8 VERTO", 0x2704, 0x13BB),
    detector("PNY GeForce RTX 4080 SUPER XLR8 VERTO", 0x2702, 0x1418),
    detector("PNY GeForce RTX 4080 XLR8 Verto Epic-X", 0x2704, 0x13BC),
    detector("PNY GeForce RTX 4090 XLR8 VERTO", 0x2684, 0x13AE),
    detector("PNY GeForce RTX 4090 XLR8 Verto Epic-X", 0x2684, 0x13D8),
    detector("PNY GeForce RTX 4090 XLR8 Verto Epic-X OC", 0x2684, 0x13D9),
    detector("PNY GeForce RTX 4080 XLR8 VERTO Epic-X RGB", 0x2704, 0x13AF),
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

#[must_use]
pub const fn off_packet() -> [u8; PACKET_LEN] {
    [0; PACKET_LEN]
}

#[must_use]
pub const fn direct_packet(led: u8, color: Rgb8) -> [u8; PACKET_LEN] {
    [MODE_STATIC, 0xFF, led, 0x00, color.r, color.g, color.b]
}

#[must_use]
pub const fn cycle_packet(speed: u8, brightness: u8) -> [u8; PACKET_LEN] {
    [
        MODE_CYCLE,
        brightness,
        CYCLE_SPEED_MAX.wrapping_sub(speed),
        0x00,
        0xAA,
        0x00,
        0x00,
    ]
}

#[must_use]
pub const fn breath_packet(speed: u8, color: Rgb8) -> [u8; PACKET_LEN] {
    [
        MODE_BREATH,
        0xFF,
        BREATH_SPEED_MAX.wrapping_sub(speed),
        0x01,
        color.r,
        color.g,
        color.b,
    ]
}

#[must_use]
pub const fn wave_packet(speed: u8, brightness: u8) -> [u8; PACKET_LEN] {
    [
        MODE_WAVE,
        brightness,
        WAVE_SPEED_MAX.wrapping_sub(speed),
        0x00,
        0xAA,
        0x00,
        0x00,
    ]
}

#[must_use]
pub const fn flash_packet(speed: u8, brightness: u8, color: Rgb8) -> [u8; PACKET_LEN] {
    [
        MODE_FLASH,
        brightness,
        FLASH_SPEED_MAX.wrapping_sub(speed),
        0x00,
        color.r,
        color.g,
        color.b,
    ]
}

#[derive(Debug)]
pub enum Error<E> {
    Port(u8),
    ColorCount(usize),
    Led(u8),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Port(port) => write!(formatter, "PNY Lovelace accepts only I2C port {port}"),
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "PNY Lovelace Direct requires {LED_COUNT} colors, got {count}"
                )
            }
            Self::Led(led) => write!(formatter, "PNY Lovelace LED {led} is outside 0..3"),
            Self::Bus(error) => write!(formatter, "PNY Lovelace SMBus transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

fn require_port<E>(port_id: u8) -> Result<(), Error<E>> {
    if accepts_i2c_port(port_id) {
        Ok(())
    } else {
        Err(Error::Port(GPU_I2C_PORT))
    }
}

fn write_packet<B: I2cBlock>(
    bus: &mut B,
    address: u8,
    packet: [u8; PACKET_LEN],
) -> Result<(), Error<B::Error>> {
    bus.write_block_data(address, REGISTER, &packet)
        .map_err(Error::Bus)
}

/// Writes Off. The wrong port does not touch the bus.
///
/// # Errors
///
/// Returns [`Error::Port`] or the bus error.
pub fn apply_off<B: I2cBlock>(
    bus: &mut B,
    port_id: u8,
    address: u8,
) -> Result<(), Error<B::Error>> {
    require_port(port_id)?;
    write_packet(bus, address, off_packet())
}

/// Writes one Direct LED. An out-of-range LED or the wrong port does not write.
///
/// # Errors
///
/// Returns [`Error::Led`], [`Error::Port`], or the bus error.
pub fn apply_direct_led<B: I2cBlock>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    led: u8,
    color: Rgb8,
) -> Result<(), Error<B::Error>> {
    if led >= u8::try_from(LED_COUNT).unwrap_or(3) {
        return Err(Error::Led(led));
    }
    require_port(port_id)?;
    write_packet(bus, address, direct_packet(led, color))
}

/// Writes Direct for the fan, right, and left LEDs.
///
/// A bad color count or port does not touch the bus. All three packets are
/// attempted. The first bus error is returned afterward.
///
/// # Errors
///
/// Returns [`Error::ColorCount`], [`Error::Port`], or the first bus error.
pub fn apply_direct<B: I2cBlock>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    let Ok(colors) = <[Rgb8; LED_COUNT]>::try_from(colors) else {
        return Err(Error::ColorCount(colors.len()));
    };
    require_port(port_id)?;
    let mut first = None;
    for (led, color) in colors.into_iter().enumerate() {
        let led = u8::try_from(led).unwrap_or(0);
        if let Err(error) = write_packet(bus, address, direct_packet(led, color))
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

/// Writes Cycle, Breath, Wave, or Flash.
///
/// # Errors
///
/// Returns [`Error::Port`] or the bus error. Breath and Flash require one color.
pub fn apply_effect<B: I2cBlock>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    effect: Effect,
) -> Result<(), Error<B::Error>> {
    require_port(port_id)?;
    let packet = match effect {
        Effect::Cycle { speed, brightness } => cycle_packet(speed, brightness),
        Effect::Breath { speed, color } => breath_packet(speed, color),
        Effect::Wave { speed, brightness } => wave_packet(speed, brightness),
        Effect::Flash {
            speed,
            brightness,
            color,
        } => flash_packet(speed, brightness, color),
    };
    write_packet(bus, address, packet)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    Cycle {
        speed: u8,
        brightness: u8,
    },
    Breath {
        speed: u8,
        color: Rgb8,
    },
    Wave {
        speed: u8,
        brightness: u8,
    },
    Flash {
        speed: u8,
        brightness: u8,
        color: Rgb8,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Bus {
        writes: Vec<(u8, u8, Vec<u8>)>,
        fail: bool,
    }

    #[derive(Debug)]
    struct BusError;

    impl fmt::Display for BusError {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("bus")
        }
    }

    impl std::error::Error for BusError {}

    impl I2cBlock for Bus {
        type Error = BusError;

        fn read_byte_data(&mut self, _address: u8, _command: u8) -> Result<u8, Self::Error> {
            Ok(0)
        }

        fn write_block_data(
            &mut self,
            address: u8,
            command: u8,
            data: &[u8],
        ) -> Result<(), Self::Error> {
            self.writes.push((address, command, data.to_vec()));
            if self.fail { Err(BusError) } else { Ok(()) }
        }
    }

    #[test]
    fn detectors_match_native_rows() {
        assert_eq!(DETECTORS.len(), 13);
        assert!(DETECTORS.iter().all(|row| row.i2c_address == I2C_ADDRESS));
        let epic = match_detector(PciIds {
            vendor: NVIDIA_VENDOR,
            device: 0x2782,
            subsystem_vendor: PNY_SUBSYSTEM_VENDOR,
            subsystem_device: 0x13D4,
        })
        .expect("epic");
        assert_eq!(epic.name, "PNY GeForce RTX 4070 Ti XLR8 VERTO Epic-X");
        assert!(
            match_detector(PciIds {
                vendor: NVIDIA_VENDOR,
                device: 0x2782,
                subsystem_vendor: 0x1043,
                subsystem_device: 0x13D4,
            })
            .is_none()
        );
        assert!(accepts_i2c_port(1));
        assert!(!accepts_i2c_port(0));
    }

    #[test]
    fn packets_match_native_bytes_including_speed_inversion() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(off_packet(), [0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(
            direct_packet(1, color),
            [0x06, 0xFF, 0x01, 0x00, 0x11, 0x22, 0x33]
        );
        assert_eq!(
            cycle_packet(CYCLE_SPEED_DEFAULT, 0xFF),
            [0x03, 0xFF, 0x29, 0x00, 0xAA, 0x00, 0x00]
        );
        assert_eq!(
            breath_packet(BREATH_SPEED_DEFAULT, color),
            [0x02, 0xFF, 0x10, 0x01, 0x11, 0x22, 0x33]
        );
        assert_eq!(
            wave_packet(WAVE_SPEED_DEFAULT, 0xFF),
            [0x04, 0xFF, 0x5F, 0x00, 0xAA, 0x00, 0x00]
        );
        assert_eq!(
            flash_packet(FLASH_SPEED_DEFAULT, 0xFF, color),
            [0x05, 0xFF, 0x26, 0x00, 0x11, 0x22, 0x33]
        );
        assert_eq!(cycle_packet(0xB3, 0x01)[2], 0xFF);
    }

    #[test]
    fn apply_rejects_bad_input_before_writing_and_sends_three_direct_packets() {
        let colors = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6), Rgb8::new(7, 8, 9)];
        let mut bus = Bus::default();
        assert!(matches!(
            apply_direct(&mut bus, 0, I2C_ADDRESS, &colors),
            Err(Error::Port(1))
        ));
        assert!(matches!(
            apply_direct(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &colors[..2]),
            Err(Error::ColorCount(2))
        ));
        assert!(matches!(
            apply_direct_led(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, 3, colors[0]),
            Err(Error::Led(3))
        ));
        assert_eq!(bus.writes, []);

        apply_direct(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &colors).expect("direct");
        assert_eq!(bus.writes.len(), 3);
        assert_eq!(bus.writes[0].0, I2C_ADDRESS);
        assert_eq!(bus.writes[0].1, REGISTER);
        assert_eq!(bus.writes[0].2, direct_packet(0, colors[0]));
        assert_eq!(bus.writes[2].2, direct_packet(2, colors[2]));

        apply_off(&mut bus, GPU_I2C_PORT, I2C_ADDRESS).expect("off");
        assert_eq!(bus.writes[3].2, off_packet());
        apply_effect(
            &mut bus,
            GPU_I2C_PORT,
            I2C_ADDRESS,
            Effect::Breath {
                speed: BREATH_SPEED_DEFAULT,
                color: colors[0],
            },
        )
        .expect("breath");
        assert_eq!(
            bus.writes[4].2,
            breath_packet(BREATH_SPEED_DEFAULT, colors[0])
        );

        bus.fail = true;
        let before = bus.writes.len();
        assert!(apply_direct(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &colors).is_err());
        assert_eq!(bus.writes.len() - before, 3);
    }
}
