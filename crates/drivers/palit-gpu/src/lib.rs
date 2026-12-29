//! Palit, Gainward and partner GPU lighting.
//!
//! Both versions require port 1. Only V1 uses the `PALIT` identity check
//! and block write. V2 uses ordered byte writes at a different address.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::I2cBlock;

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const I2C_ADDRESS: u8 = 0x08;
pub const V2_ADDRESS: u8 = 0x49;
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

const fn board(
    name: &'static str,
    device: u16,
    subsystem_vendor: u16,
    subsystem_device: u16,
    i2c_address: u8,
) -> Detector {
    Detector {
        name,
        vendor: NVIDIA_VENDOR,
        device,
        subsystem_vendor,
        subsystem_device,
        i2c_address,
    }
}

/// Native `REGISTER_I2C_PCI_DETECTOR` rows.
pub const DETECTORS: [Detector; 69] = [
    palit("Palit GeForce GTX 1060", 0x1C03),
    palit("Palit GeForce GTX 1070", 0x1B81),
    palit("Palit GeForce GTX 1070 Ti", 0x1B82),
    palit("Palit GeForce GTX 1080", 0x1B80),
    palit("Palit GeForce GTX 1080 Ti", 0x1B06),
    board(
        "Gainward GeForce GTX 1080 Phoenix",
        0x1B80,
        0x10B0,
        0x1B80,
        0x08,
    ),
    board(
        "Gainward GeForce GTX 1080 Ti Phoenix",
        0x1B06,
        0x10B0,
        0x1B06,
        0x08,
    ),
    board(
        "Gainward GeForce GTX 1660 SUPER Ghost",
        0x21C4,
        0x10DE,
        0x21C4,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 2070 SUPER Phantom",
        0x1E84,
        0x10B0,
        0x1E84,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 2080 Phoenix GS",
        0x1E82,
        0x10B0,
        0x1E87,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 3060 Pegasus 12G",
        0x2503,
        0x10DE,
        0x2503,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 3070 Phantom",
        0x2484,
        0x10B0,
        0xF279,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 3070 Phoenix",
        0x2484,
        0x10B0,
        0x2484,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 3070 Ti Phoenix",
        0x2482,
        0x10B0,
        0x2482,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 3080 Phoenix",
        0x2206,
        0x10B0,
        0x2206,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 3080 Ti Phoenix",
        0x2208,
        0x10B0,
        0x2208,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 3090 Phoenix",
        0x2204,
        0x10B0,
        0x2204,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 3090 Ti Phantom",
        0x2203,
        0x10B0,
        0xF295,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 4080 Phantom GS",
        0x2704,
        0x10B0,
        0xF297,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 4090 Phantom",
        0x2684,
        0x10B0,
        0xF297,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 5070 Ti Phoenix",
        0x2C05,
        0x10B0,
        0xF323,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 5070 Ti Phoenix-S",
        0x2C05,
        0x10B0,
        0xF333,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 5080 Phoenix",
        0x2C02,
        0x10B0,
        0xF323,
        0x49,
    ),
    board(
        "Gainward GeForce RTX 5090 Phantom GS",
        0x2B85,
        0x10B0,
        0xF319,
        0x49,
    ),
    board(
        "NVIDIA GeForce RTX 2060 SUPER",
        0x1F08,
        0x10DE,
        0x1F08,
        0x49,
    ),
    board(
        "NVIDIA GeForce RTX 2080 SUPER",
        0x1E81,
        0x10DE,
        0x1E81,
        0x49,
    ),
    board(
        "PNY GeForce RTX 2060 XLR8 OC EDITION",
        0x1E89,
        0x196E,
        0x1363,
        0x49,
    ),
    board(
        "PNY GeForce RTX 3060 XLR8 Revel EPIC-X",
        0x2503,
        0x196E,
        0x138E,
        0x49,
    ),
    board(
        "PNY GeForce RTX 3070 Ti XLR8 Gaming REVEL EPIC-X",
        0x2482,
        0x196E,
        0x138C,
        0x49,
    ),
    board(
        "PNY GeForce RTX 3070 XLR8 Revel EPIC-X",
        0x2484,
        0x196E,
        0x136E,
        0x49,
    ),
    board(
        "PNY GeForce RTX 3070 XLR8 Revel EPIC-X LHR",
        0x2488,
        0x196E,
        0x138A,
        0x49,
    ),
    board(
        "PNY GeForce RTX 3080 Ti XLR8 Revel EPIC-X",
        0x2208,
        0x196E,
        0x1385,
        0x49,
    ),
    board(
        "PNY GeForce RTX 3080 XLR8 Revel EPIC-X",
        0x2206,
        0x196E,
        0x136B,
        0x49,
    ),
    board(
        "PNY GeForce RTX 3090 XLR8 Revel EPIC-X",
        0x2204,
        0x196E,
        0x136A,
        0x49,
    ),
    board(
        "Palit GeForce RTX 2070 SUPER Jetstream",
        0x1E84,
        0x10DE,
        0x1E84,
        0x49,
    ),
    board("Palit GeForce RTX 3060", 0x2503, 0x1569, 0x2503, 0x49),
    board("Palit GeForce RTX 3060 LHR", 0x2504, 0x1569, 0x2504, 0x49),
    board("Palit GeForce RTX 3060 Ti", 0x2486, 0x1569, 0x2486, 0x49),
    board(
        "Palit GeForce RTX 3060 Ti Dual",
        0x2486,
        0x10DE,
        0x2486,
        0x49,
    ),
    board(
        "Palit GeForce RTX 3060 Ti LHR",
        0x2489,
        0x1569,
        0x2489,
        0x49,
    ),
    board("Palit GeForce RTX 3070", 0x2484, 0x1569, 0x2484, 0x49),
    board(
        "Palit GeForce RTX 3070 Gamerock LHR",
        0x2488,
        0x1569,
        0xF278,
        0x49,
    ),
    board("Palit GeForce RTX 3070 LHR", 0x2488, 0x1569, 0x2488, 0x49),
    board("Palit GeForce RTX 3070 Ti", 0x2482, 0x1569, 0xF278, 0x49),
    board(
        "Palit GeForce RTX 3070 Ti GamingPro",
        0x2482,
        0x1569,
        0x2482,
        0x49,
    ),
    board("Palit GeForce RTX 3080", 0x2206, 0x1569, 0x2206, 0x49),
    board(
        "Palit GeForce RTX 3080 12GB GamingPro",
        0x220A,
        0x1569,
        0x220A,
        0x49,
    ),
    board(
        "Palit GeForce RTX 3080 Gamerock",
        0x2206,
        0x1569,
        0xF278,
        0x49,
    ),
    board(
        "Palit GeForce RTX 3080 Gamerock LHR",
        0x2216,
        0x1569,
        0xF278,
        0x49,
    ),
    board("Palit GeForce RTX 3080 LHR", 0x2216, 0x1569, 0x2216, 0x49),
    board("Palit GeForce RTX 3080 Ti", 0x2208, 0x1569, 0x2208, 0x49),
    board(
        "Palit GeForce RTX 3080 Ti Gamerock",
        0x2208,
        0x1569,
        0xF278,
        0x49,
    ),
    board("Palit GeForce RTX 3090", 0x2204, 0x1569, 0x2204, 0x49),
    board(
        "Palit GeForce RTX 3090 Gamerock",
        0x2204,
        0x1569,
        0xF278,
        0x49,
    ),
    board(
        "Palit GeForce RTX 3090 Ti Gamerock",
        0x2203,
        0x1569,
        0xF294,
        0x49,
    ),
    board("Palit GeForce RTX 4070 Ti", 0x2782, 0x1569, 0xF296, 0x49),
    board(
        "Palit GeForce RTX 4070 Ti Gamerock",
        0x2782,
        0x1569,
        0xF294,
        0x49,
    ),
    board(
        "Palit GeForce RTX 4070 Ti SUPER GamingPro",
        0x2705,
        0x1569,
        0xF298,
        0x49,
    ),
    board(
        "Palit GeForce RTX 4080 GamingPro",
        0x2704,
        0x1569,
        0xF298,
        0x49,
    ),
    board(
        "Palit GeForce RTX 4080 SUPER GamingPro",
        0x2702,
        0x1569,
        0xF298,
        0x49,
    ),
    board(
        "Palit GeForce RTX 4090 Gamerock",
        0x2684,
        0x1569,
        0xF296,
        0x49,
    ),
    board(
        "Palit GeForce RTX 5060 Ti White OC 16GB",
        0x2D04,
        0x1569,
        0xF330,
        0x49,
    ),
    board(
        "Palit GeForce RTX 5070 GamingPro",
        0x2F04,
        0x1569,
        0xF324,
        0x49,
    ),
    board(
        "Palit GeForce RTX 5070 Ti GameRock",
        0x2C05,
        0x1569,
        0xF320,
        0x49,
    ),
    board(
        "Palit GeForce RTX 5070 Ti GamingPro",
        0x2C05,
        0x1569,
        0xF322,
        0x49,
    ),
    board(
        "Palit GeForce RTX 5070 Ti GamingPro-S",
        0x2C05,
        0x1569,
        0xF332,
        0x49,
    ),
    board(
        "Palit GeForce RTX 5080 GameRock",
        0x2C02,
        0x1569,
        0xF320,
        0x49,
    ),
    board(
        "Palit GeForce RTX 5080 GamingPro",
        0x2C02,
        0x1569,
        0xF322,
        0x49,
    ),
    board(
        "Palit GeForce RTX 5090 Gamerock",
        0x2B85,
        0x1569,
        0xF318,
        0x49,
    ),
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

/// Register/value pairs, in wire order, for V2 software-controlled static RGB.
#[must_use]
pub const fn v2_direct(color: Rgb8) -> [(u8, u8); 6] {
    [
        (0x6C, color.r),
        (0x6D, color.g),
        (0x6E, color.b),
        (0xE0, 0),
        (0x60, 1),
        (0xE2, 2),
    ]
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
    fn v2_uses_byte_registers_and_does_not_share_v1_identity() {
        let card = match_detector(PciIds {
            vendor: NVIDIA_VENDOR,
            device: 0x21C4,
            subsystem_vendor: NVIDIA_VENDOR,
            subsystem_device: 0x21C4,
        })
        .unwrap();
        assert_eq!(card.i2c_address, V2_ADDRESS);
        assert_eq!(
            v2_direct(Rgb8::new(4, 5, 6)),
            [(108, 4), (109, 5), (110, 6), (224, 0), (96, 1), (226, 2)]
        );
    }

    #[test]
    fn pci_rows_match_native_ids_and_reject_other_subsystem() {
        assert_eq!(DETECTORS.len(), 69);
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
        assert_eq!(bus.reads, []);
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
        assert_eq!(bus.writes, []);
        apply_direct(&mut bus, I2C_ADDRESS, &[Rgb8::new(1, 2, 3)]).expect("write");
        assert_eq!(bus.writes, vec![(0x08, LED_REGISTER, vec![1, 2, 3, 0xFF])]);
    }
}
