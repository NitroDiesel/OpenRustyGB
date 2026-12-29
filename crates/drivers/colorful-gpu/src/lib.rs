//! Colorful iGame GPU lighting (native `ColorfulGPUController`).
//!
//! Each detector is an NVIDIA PCI ID with Colorful subsystem vendor `7377`
//! and I2C address `0x61`. Direct is one raw I2C write. Vulcan `1200` and
//! Neptune `1301` use the 122-byte packet. Every other row uses 11 bytes.
//! This crate does not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::I2cRaw;

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const COLORFUL_SUBSYSTEM_VENDOR: u16 = 0x7377;
pub const I2C_ADDRESS: u8 = 0x61;
pub const V1_LEN: usize = 11;
pub const V2_LEN: usize = 122;
pub const LED_COUNT: usize = 1;
pub const VULCAN_SUBSYSTEM: u16 = 0x1200;
pub const NEPTUNE_SUBSYSTEM: u16 = 0x1301;
pub const HANDSHAKE: [u8; 6] = [0xAA, 0xEF, 0x81, 0x02, 0x1C, 0x02];
pub const HANDSHAKE_READ_LEN: usize = 0x40;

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
        subsystem_vendor: COLORFUL_SUBSYSTEM_VENDOR,
        subsystem_device,
        i2c_address: I2C_ADDRESS,
    }
}

/// Native `REGISTER_I2C_PCI_DETECTOR` rows, in source order.
pub const DETECTORS: [Detector; 43] = [
    detector("iGame GeForce RTX 3060 Advanced OC 12G L-V", 0x2504, 0x140A),
    detector("iGame GeForce RTX 3060 Ultra W OC 12G L-V", 0x2504, 0x150A),
    detector("iGame GeForce RTX 3060 Ultra W OC 12G L-V", 0x2503, 0x150A),
    detector("iGame GeForce RTX 3060 Ultra W OC 12G L-V", 0x2504, 0x1501),
    detector("iGame GeForce RTX 3060 Ti Ultra W OC LHR-V", 0x2489, 0x150A),
    detector("iGame GeForce RTX 3060 Ti Ultra W OC LHR-V", 0x2489, 0x1501),
    detector("iGame GeForce RTX 3060 Ti Advanced OC-V", 0x2489, 0x140A),
    detector("iGame GeForce RTX 3060 Ti Advanced OC-V", 0x2489, 0x1401),
    detector("iGame GeForce RTX 3070 Advanced OC-V", 0x2484, 0x140A),
    detector("iGame GeForce RTX 3070 Advanced OC-V", 0x2484, 0x1401),
    detector("iGame GeForce RTX 3070 Ultra W OC-V", 0x2484, 0x150A),
    detector("iGame GeForce RTX 3070 Ultra W OC LHR", 0x2488, 0x150A),
    detector("iGame GeForce RTX 3070 Ti Ultra W OC LHR", 0x2482, 0x1581),
    detector("iGame GeForce RTX 3070 Ti Advanced OC-V", 0x2482, 0x1400),
    detector("iGame GeForce RTX 3080 Advanced OC 10G-V", 0x2206, 0x1401),
    detector("iGame GeForce RTX 3080 Ti Advanced OC-V", 0x2208, 0x1401),
    detector(
        "iGame GeForce RTX 3080 Ultra W OC 10G LHR-V",
        0x2216,
        0x1501,
    ),
    detector(
        "iGame GeForce RTX 3080 Ultra W OC 10G LHR-V",
        0x2216,
        0x150A,
    ),
    detector("iGame GeForce RTX 4070 Ti Advanced OC-V", 0x2782, 0x1400),
    detector(
        "iGame GeForce RTX 4070 Ti SUPER Advanced OC-V",
        0x2689,
        0x1400,
    ),
    detector("iGame GeForce RTX 4070 Ti SUPER Ultra W", 0x2705, 0x1500),
    detector("iGame GeForce RTX 4070 SUPER Ultra W OC", 0x2783, 0x1500),
    detector("iGame GeForce RTX 4070 Vulcan OC-V", 0x2786, 0x1200),
    detector("iGame GeForce RTX 4070 Ultra W OC-V", 0x2786, 0x1500),
    detector("iGame GeForce RTX 4070 SUPER Ultra W OC-V", 0x2783, 0x1500),
    detector("iGame GeForce RTX 4080 Ultra W OC-V", 0x2704, 0x1500),
    detector("iGame GeForce RTX 4080 Ultra W OC-V", 0x2704, 0x1501),
    detector("iGame GeForce RTX 4090 Neptune OC-V", 0x2684, 0x1301),
    detector("iGame GeForce RTX 4090 Advanced OC-V", 0x2684, 0x1400),
    detector("iGame GeForce RTX 4090 Advanced OC-V", 0x2684, 0x1401),
    detector("iGame GeForce RTX 5060 Ultra W OC", 0x2D05, 0x1500),
    detector("iGame GeForce RTX 5060 Ultra W OC", 0x2D05, 0x1501),
    detector("iGame GeForce RTX 5060 Ti Ultra W DUO OC", 0x2D04, 0x1531),
    detector("iGame GeForce RTX 5060 Ti Ultra W DUO OC", 0x2D04, 0x1530),
    detector("iGame GeForce RTX 5070 Ultra W OC-V", 0x2F04, 0x1500),
    detector("iGame GeForce RTX 5070 Ultra W OC-V", 0x2F04, 0x1501),
    detector("iGame GeForce RTX 5070 Ti Ultra W OC", 0x2C05, 0x1500),
    detector("Colorful GeForce RTX 4070 Ti SUPER NB EX", 0x2705, 0x2000),
    detector("iGame GeForce RTX 3060 Ultra W OC 12G L-V", 0x2503, 0x1501),
    detector("iGame GeForce RTX 4060 Ti Advanced OC 16G", 0x2803, 0x1400),
    detector("iGame GeForce RTX 5060 Ultra W DUO OC", 0x2D05, 0x1531),
    detector("iGame GeForce RTX 5070 Ti Ultra W OC", 0x2C05, 0x1501),
    detector("iGame GeForce RTX 5080 Ultra W OC", 0x2C02, 0x1501),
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
pub const fn uses_v2(subsystem_device: u16) -> bool {
    subsystem_device == VULCAN_SUBSYSTEM || subsystem_device == NEPTUNE_SUBSYSTEM
}

#[derive(Debug)]
pub enum Error<E> {
    ColorCount(usize),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "Colorful Direct requires {LED_COUNT} color, got {count}"
                )
            }
            Self::Bus(error) => write!(formatter, "Colorful I2C transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

fn checksum(bytes: &[u8]) -> [u8; 2] {
    let sum = bytes
        .iter()
        .fold(0_u16, |total, byte| total.wrapping_add(u16::from(*byte)));
    sum.to_le_bytes()
}

/// 11-byte Direct packet. The last two bytes are the little-endian sum.
#[must_use]
pub fn direct_v1(color: Rgb8) -> [u8; V1_LEN] {
    let mut packet = [
        0xAA, 0xEF, 0x12, 0x03, 0x01, 0xFF, color.r, color.g, color.b, 0, 0,
    ];
    let crc = checksum(&packet[..V1_LEN - 2]);
    packet[V1_LEN - 2] = crc[0];
    packet[V1_LEN - 1] = crc[1];
    packet
}

/// 122-byte Direct packet used by Vulcan and Neptune cards.
#[must_use]
pub fn direct_v2(color: Rgb8) -> [u8; V2_LEN] {
    let mut packet = [0_u8; V2_LEN];
    packet[..6].copy_from_slice(&[0xAA, 0xEF, 0x01, 0x04, 0x88, 0x26]);
    let mut index = 6;
    while index < V2_LEN - 2 {
        packet[index] = color.r;
        packet[index + 1] = color.g;
        packet[index + 2] = color.b;
        index += 3;
    }
    let crc = checksum(&packet[..V2_LEN - 2]);
    packet[V2_LEN - 2] = crc[0];
    packet[V2_LEN - 1] = crc[1];
    packet
}

/// Sends the native handshake and checks the `AA EF 81` reply prefix.
///
/// # Errors
///
/// Returns [`Error::Bus`] when the write or read fails.
pub fn probe_handshake<B: I2cRaw>(bus: &mut B, address: u8) -> Result<bool, Error<B::Error>> {
    bus.write_raw(address, &HANDSHAKE).map_err(Error::Bus)?;
    let mut reply = [0_u8; HANDSHAKE_READ_LEN];
    let read = bus.read_raw(address, &mut reply).map_err(Error::Bus)?;
    Ok(read > 0 && reply[0] == 0xAA && reply[1] == 0xEF && reply[2] == 0x81)
}

/// Writes one Direct packet. A bad color count does not touch the bus.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] or the I2C write error.
pub fn apply_direct<B: I2cRaw>(
    bus: &mut B,
    address: u8,
    subsystem_device: u16,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    let [color] = colors else {
        return Err(Error::ColorCount(colors.len()));
    };
    if uses_v2(subsystem_device) {
        let packet = direct_v2(*color);
        bus.write_raw(address, &packet).map_err(Error::Bus)
    } else {
        let packet = direct_v1(*color);
        bus.write_raw(address, &packet).map_err(Error::Bus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Bus {
        writes: Vec<(u8, Vec<u8>)>,
        reply: Vec<u8>,
        fail_write: bool,
        fail_read: bool,
    }

    #[derive(Debug)]
    struct BusError;

    impl fmt::Display for BusError {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("bus")
        }
    }

    impl std::error::Error for BusError {}

    impl I2cRaw for Bus {
        type Error = BusError;

        fn write_raw(&mut self, address: u8, data: &[u8]) -> Result<(), Self::Error> {
            self.writes.push((address, data.to_vec()));
            if self.fail_write {
                Err(BusError)
            } else {
                Ok(())
            }
        }

        fn read_raw(&mut self, _address: u8, data: &mut [u8]) -> Result<usize, Self::Error> {
            if self.fail_read {
                return Err(BusError);
            }
            let n = self.reply.len().min(data.len());
            data[..n].copy_from_slice(&self.reply[..n]);
            Ok(n)
        }
    }

    #[test]
    fn detectors_follow_native_rows_and_reject_other_subsystem() {
        assert_eq!(DETECTORS.len(), 43);
        assert_eq!(DETECTORS[0].i2c_address, I2C_ADDRESS);
        let vulcan = match_detector(PciIds {
            vendor: NVIDIA_VENDOR,
            device: 0x2786,
            subsystem_vendor: COLORFUL_SUBSYSTEM_VENDOR,
            subsystem_device: VULCAN_SUBSYSTEM,
        })
        .expect("vulcan");
        assert_eq!(vulcan.name, "iGame GeForce RTX 4070 Vulcan OC-V");
        assert!(uses_v2(vulcan.subsystem_device));
        assert!(
            match_detector(PciIds {
                vendor: NVIDIA_VENDOR,
                device: 0x2786,
                subsystem_vendor: 0x1043,
                subsystem_device: VULCAN_SUBSYSTEM,
            })
            .is_none()
        );
        assert!(!uses_v2(0x1500));
        assert!(uses_v2(NEPTUNE_SUBSYSTEM));
    }

    #[test]
    fn v1_and_v2_packets_match_native_bytes() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            direct_v1(color),
            [
                0xAA, 0xEF, 0x12, 0x03, 0x01, 0xFF, 0x11, 0x22, 0x33, 0x14, 0x03
            ]
        );
        let v2 = direct_v2(color);
        assert_eq!(
            &v2[..9],
            &[0xAA, 0xEF, 0x01, 0x04, 0x88, 0x26, 0x11, 0x22, 0x33]
        );
        assert_eq!(v2[114..], [0x11, 0x22, 0x33, 0x11, 0x22, 0x33, 0x70, 0x11]);
        assert!(
            v2[6..120]
                .chunks(3)
                .all(|triple| triple == [0x11, 0x22, 0x33])
        );
    }

    #[test]
    fn handshake_and_apply_use_the_bus_only_after_validation() {
        let mut bus = Bus {
            reply: vec![0xAA, 0xEF, 0x81, 0x00],
            ..Bus::default()
        };
        assert!(probe_handshake(&mut bus, I2C_ADDRESS).expect("ok"));
        assert_eq!(bus.writes[0].1, HANDSHAKE.to_vec());
        bus.reply = vec![0x00, 0xEF, 0x81];
        assert!(!probe_handshake(&mut bus, I2C_ADDRESS).expect("reject"));
        bus.fail_read = true;
        assert!(probe_handshake(&mut bus, I2C_ADDRESS).is_err());

        let mut bus = Bus::default();
        let error = apply_direct(&mut bus, I2C_ADDRESS, 0x1500, &[]).expect_err("count");
        assert!(matches!(error, Error::ColorCount(0)));
        assert_eq!(bus.writes, []);
        apply_direct(
            &mut bus,
            I2C_ADDRESS,
            0x1500,
            &[Rgb8::new(0x11, 0x22, 0x33)],
        )
        .expect("v1");
        assert_eq!(bus.writes[0].0, I2C_ADDRESS);
        assert_eq!(bus.writes[0].1.len(), V1_LEN);
        apply_direct(
            &mut bus,
            I2C_ADDRESS,
            VULCAN_SUBSYSTEM,
            &[Rgb8::new(0x11, 0x22, 0x33)],
        )
        .expect("v2");
        assert_eq!(bus.writes[1].1.len(), V2_LEN);
        bus.fail_write = true;
        assert!(apply_direct(&mut bus, I2C_ADDRESS, 0x1500, &[Rgb8::BLACK]).is_err());
    }
}
