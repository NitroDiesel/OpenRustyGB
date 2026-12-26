//! Palit `GeForce` GTX 10-series GPU lighting (native `PalitGPUController`).
//!
//! Detection is an NVIDIA PCI ID plus `SMBus` port 1 and the `PALIT` identity
//! bytes. Direct is one I2C block write. This crate does not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::I2cBlock;

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const I2C_ADDRESS: u8 = 0x08;
pub const GPU_I2C_PORT: u8 = 1;
pub const IDENTITY_BASE: u8 = 0x07;
pub const IDENTITY: &[u8; 5] = b"PALIT";
pub const LED_REGISTER: u8 = 0x03;
pub const MODE_DIRECT: u8 = 0x00;
pub const LED_COUNT: usize = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
    pub i2c_address: u8,
}

const fn palit(name: &'static str, device: u16) -> Detector {
    Detector {
        name,
        vendor: NVIDIA_VENDOR,
        device,
        subsystem_vendor: NVIDIA_VENDOR,
        subsystem_device: device,
        i2c_address: I2C_ADDRESS,
    }
}

/// Native `REGISTER_I2C_PCI_DETECTOR` rows.
pub const DETECTORS: [Detector; 5] = [
    palit("Palit GeForce GTX 1060", 0x1C03),
    palit("Palit GeForce GTX 1070", 0x1B81),
    palit("Palit GeForce GTX 1070 Ti", 0x1B82),
    palit("Palit GeForce GTX 1080", 0x1B80),
    palit("Palit GeForce GTX 1080 Ti", 0x1B06),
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
    Identity([u8; 5]),
    ColorCount(usize),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Port(port) => write!(formatter, "Palit identity is only read on I2C port {port}"),
            Self::Identity(bytes) => write!(formatter, "Palit identity bytes were {bytes:02X?}"),
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "Palit Direct requires {LED_COUNT} color, got {count}"
                )
            }
            Self::Bus(error) => write!(formatter, "Palit SMBus transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

/// Reads the five identity bytes at `0x07`.
///
/// # Errors
///
/// Returns [`Error::Port`] before any read when `port_id` is not 1, or the first bus error.
pub fn read_identity<B: I2cBlock>(
    bus: &mut B,
    port_id: u8,
    address: u8,
) -> Result<[u8; 5], Error<B::Error>> {
    if !accepts_i2c_port(port_id) {
        return Err(Error::Port(GPU_I2C_PORT));
    }
    let mut bytes = [0; 5];
    for (index, byte) in bytes.iter_mut().enumerate() {
        let command = IDENTITY_BASE + u8::try_from(index).unwrap_or(0);
        *byte = bus.read_byte_data(address, command).map_err(Error::Bus)?;
    }
    Ok(bytes)
}

#[must_use]
pub fn identity_matches(bytes: &[u8; 5]) -> bool {
    bytes == IDENTITY
}

/// Native `SetDirect` payload: red, green, blue, then `0xFF`.
#[must_use]
pub const fn direct_block(color: Rgb8) -> [u8; 4] {
    [color.r, color.g, color.b, 0xFF]
}

/// Writes one Direct block. A bad color count does not touch the bus.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] or the `SMBus` write error.
pub fn apply_direct<B: I2cBlock>(
    bus: &mut B,
    address: u8,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    let [color] = colors else {
        return Err(Error::ColorCount(colors.len()));
    };
    let block = direct_block(*color);
    bus.write_block_data(address, LED_REGISTER, &block)
        .map_err(Error::Bus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Bus {
        reads: Vec<(u8, u8)>,
        writes: Vec<(u8, u8, Vec<u8>)>,
        identity: [u8; 5],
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

        fn read_byte_data(&mut self, address: u8, command: u8) -> Result<u8, Self::Error> {
            self.reads.push((address, command));
            if self.fail {
                return Err(BusError);
            }
            let index = usize::from(command - IDENTITY_BASE);
            Ok(self.identity[index])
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
    fn pci_rows_match_native_ids_and_reject_other_subsystem() {
        assert_eq!(DETECTORS.len(), 5);
        let gtx1080 = match_detector(PciIds {
            vendor: NVIDIA_VENDOR,
            device: 0x1B80,
            subsystem_vendor: NVIDIA_VENDOR,
            subsystem_device: 0x1B80,
        })
        .expect("1080");
        assert_eq!(gtx1080.name, "Palit GeForce GTX 1080");
        assert_eq!(gtx1080.i2c_address, I2C_ADDRESS);
        assert!(
            match_detector(PciIds {
                vendor: NVIDIA_VENDOR,
                device: 0x1B80,
                subsystem_vendor: 0x1043,
                subsystem_device: 0x1B80,
            })
            .is_none()
        );
        assert!(
            match_detector(PciIds {
                vendor: 0x1002,
                device: 0x1B80,
                subsystem_vendor: NVIDIA_VENDOR,
                subsystem_device: 0x1B80,
            })
            .is_none()
        );
    }

    #[test]
    fn identity_read_requires_port_one_and_matches_palit() {
        let mut bus = Bus {
            identity: *IDENTITY,
            ..Bus::default()
        };
        let error = read_identity(&mut bus, 0, I2C_ADDRESS).expect_err("port");
        assert!(matches!(error, Error::Port(1)));
        assert!(bus.reads.is_empty());
        let bytes = read_identity(&mut bus, GPU_I2C_PORT, I2C_ADDRESS).expect("read");
        assert!(identity_matches(&bytes));
        assert_eq!(
            bus.reads,
            vec![
                (0x08, 0x07),
                (0x08, 0x08),
                (0x08, 0x09),
                (0x08, 0x0A),
                (0x08, 0x0B)
            ]
        );
    }

    #[test]
    fn direct_block_is_rgb_plus_ff_and_wrong_count_does_not_write() {
        assert_eq!(MODE_DIRECT, 0);
        assert_eq!(
            direct_block(Rgb8::new(0xFF, 0x00, 0x00)),
            [0xFF, 0x00, 0x00, 0xFF]
        );
        let mut bus = Bus::default();
        let error = apply_direct(&mut bus, I2C_ADDRESS, &[]).expect_err("empty");
        assert!(matches!(error, Error::ColorCount(0)));
        assert!(bus.writes.is_empty());
        apply_direct(&mut bus, I2C_ADDRESS, &[Rgb8::new(1, 2, 3)]).expect("write");
        assert_eq!(bus.writes, vec![(0x08, LED_REGISTER, vec![1, 2, 3, 0xFF])]);
    }
}
