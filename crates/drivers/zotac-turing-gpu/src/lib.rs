//! ZOTAC Turing GPU lighting (native `ZotacTuringGPUController`).
//!
//! Four PCI rows share NVIDIA vendor `10DE`, ZOTAC subsystem vendor `19DA`,
//! and I2C address `0x49`. Mode updates are one raw 8-byte write followed by
//! a read-back. The enable probe writes `A0 F1 01`. This crate does not open
//! a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::I2cRaw;

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const ZOTAC_SUBSYSTEM_VENDOR: u16 = 0x19DA;
pub const I2C_ADDRESS: u8 = 0x49;
pub const LED_COUNT: usize = 1;
pub const REGISTER: u8 = 0xA0;
pub const READ_LEN: usize = 32;
pub const PACKET_LEN: usize = 8;

pub const MODE_STATIC: u8 = 0x00;
pub const MODE_STROBE: u8 = 0x01;
pub const MODE_WAVE: u8 = 0x02;
pub const MODE_BREATHING: u8 = 0x03;
pub const MODE_COLOR_CYCLE: u8 = 0x04;

pub const SPEED_SLOWEST: u8 = 0x09;
pub const SPEED_NORMAL: u8 = 0x04;
pub const SPEED_FASTEST: u8 = 0x00;

pub const ENABLE_PACKET: [u8; PACKET_LEN] = [REGISTER, 0xF1, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Static,
    Strobe,
    Wave,
    Breathing,
    ColorCycle,
}

impl Mode {
    #[must_use]
    pub const fn value(self) -> u8 {
        match self {
            Self::Static => MODE_STATIC,
            Self::Strobe => MODE_STROBE,
            Self::Wave => MODE_WAVE,
            Self::Breathing => MODE_BREATHING,
            Self::ColorCycle => MODE_COLOR_CYCLE,
        }
    }

    #[must_use]
    pub const fn from_value(value: u8) -> Option<Self> {
        match value {
            MODE_STATIC => Some(Self::Static),
            MODE_STROBE => Some(Self::Strobe),
            MODE_WAVE => Some(Self::Wave),
            MODE_BREATHING => Some(Self::Breathing),
            MODE_COLOR_CYCLE => Some(Self::ColorCycle),
            _ => None,
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "direct" | "static" => Some(Self::Static),
            "flashing" | "strobe" => Some(Self::Strobe),
            "wave" => Some(Self::Wave),
            "breathing" => Some(Self::Breathing),
            "cycle" => Some(Self::ColorCycle),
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
        subsystem_vendor: ZOTAC_SUBSYSTEM_VENDOR,
        subsystem_device,
        i2c_address: I2C_ADDRESS,
    }
}

/// Native `REGISTER_I2C_PCI_DETECTOR` rows, in source order.
pub const DETECTORS: [Detector; 4] = [
    detector(
        "ZOTAC GAMING GeForce RTX 2070 SUPER Twin Fan",
        0x1E84,
        0x7500,
    ),
    detector(
        "ZOTAC GAMING GeForce RTX 2080 SUPER Twin Fan",
        0x1E81,
        0x9500,
    ),
    detector("ZOTAC GAMING GeForce RTX 2080 AMP", 0x1E87, 0x3500),
    detector("ZOTAC GAMING GeForce RTX 2080 Ti AMP", 0x1E07, 0x1503),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciIds {
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceState {
    pub mode: u8,
    pub color: Rgb8,
    pub speed: u8,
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
pub const fn mode_packet(mode: u8, color: Rgb8, speed: u8) -> [u8; PACKET_LEN] {
    [REGISTER, 0x00, mode, color.r, color.g, color.b, 0x00, speed]
}

#[must_use]
pub fn state_from_read(bytes: &[u8]) -> DeviceState {
    DeviceState {
        mode: bytes.first().copied().unwrap_or(0),
        color: Rgb8::new(
            bytes.get(1).copied().unwrap_or(0),
            bytes.get(2).copied().unwrap_or(0),
            bytes.get(3).copied().unwrap_or(0),
        ),
        speed: bytes.get(5).copied().unwrap_or(0),
    }
}

#[derive(Debug)]
pub enum Error<E> {
    ColorCount(usize),
    Mode(u8),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "ZOTAC Turing requires {LED_COUNT} color, got {count}"
                )
            }
            Self::Mode(mode) => write!(formatter, "ZOTAC Turing mode {mode:#04X} is not defined"),
            Self::Bus(error) => write!(formatter, "ZOTAC Turing I2C transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

/// Native enable probe. A failed write means the address is not this device.
pub fn probe_controller<B: I2cRaw>(bus: &mut B, address: u8) -> bool {
    bus.write_raw(address, &ENABLE_PACKET).is_ok()
}

/// Writes one mode packet, then reads the controller back.
///
/// A bad color count or unknown mode does not touch the bus. The read still
/// runs after a successful write. Native `SetMode` does this because skipping
/// the read can hang the controller.
///
/// # Errors
///
/// Returns [`Error::ColorCount`], [`Error::Mode`], or a bus error.
pub fn apply_mode<B: I2cRaw>(
    bus: &mut B,
    address: u8,
    mode: u8,
    colors: &[Rgb8],
    speed: u8,
) -> Result<DeviceState, Error<B::Error>> {
    let [color] = colors else {
        return Err(Error::ColorCount(colors.len()));
    };
    if Mode::from_value(mode).is_none() {
        return Err(Error::Mode(mode));
    }
    let packet = mode_packet(mode, *color, speed);
    bus.write_raw(address, &packet).map_err(Error::Bus)?;
    let mut reply = [0_u8; READ_LEN];
    let _read = bus.read_raw(address, &mut reply).map_err(Error::Bus)?;
    Ok(state_from_read(&reply))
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
            let count = self.reply.len().min(data.len());
            data[..count].copy_from_slice(&self.reply[..count]);
            Ok(count)
        }
    }

    #[test]
    fn detectors_match_native_rows() {
        assert_eq!(DETECTORS.len(), 4);
        assert!(DETECTORS.iter().all(|row| row.i2c_address == I2C_ADDRESS));
        let amp = match_detector(PciIds {
            vendor: NVIDIA_VENDOR,
            device: 0x1E87,
            subsystem_vendor: ZOTAC_SUBSYSTEM_VENDOR,
            subsystem_device: 0x3500,
        })
        .expect("amp");
        assert_eq!(amp.name, "ZOTAC GAMING GeForce RTX 2080 AMP");
        assert!(
            match_detector(PciIds {
                vendor: NVIDIA_VENDOR,
                device: 0x1E87,
                subsystem_vendor: 0x1043,
                subsystem_device: 0x3500,
            })
            .is_none()
        );
    }

    #[test]
    fn packets_match_native_bytes() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            ENABLE_PACKET,
            [0xA0, 0xF1, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            mode_packet(MODE_STATIC, color, SPEED_FASTEST),
            [0xA0, 0x00, 0x00, 0x11, 0x22, 0x33, 0x00, 0x00]
        );
        assert_eq!(
            mode_packet(MODE_WAVE, color, SPEED_NORMAL),
            [0xA0, 0x00, 0x02, 0x11, 0x22, 0x33, 0x00, 0x04]
        );
        assert_eq!(Mode::parse("cycle"), Some(Mode::ColorCycle));
        assert_eq!(Mode::from_value(MODE_BREATHING), Some(Mode::Breathing));
        assert_eq!(SPEED_SLOWEST, 0x09);
        let state = state_from_read(&[0x03, 0x11, 0x22, 0x33, 0x00, 0x09]);
        assert_eq!(
            state,
            DeviceState {
                mode: MODE_BREATHING,
                color,
                speed: SPEED_SLOWEST,
            }
        );
    }

    #[test]
    fn apply_writes_then_reads_and_rejects_bad_input_first() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        let mut bus = Bus::default();
        assert!(matches!(
            apply_mode(&mut bus, I2C_ADDRESS, MODE_STATIC, &[], SPEED_FASTEST),
            Err(Error::ColorCount(0))
        ));
        assert!(matches!(
            apply_mode(&mut bus, I2C_ADDRESS, 0x09, &[color], SPEED_NORMAL),
            Err(Error::Mode(0x09))
        ));
        assert!(bus.writes.is_empty());

        bus.fail_write = true;
        assert!(!probe_controller(&mut bus, I2C_ADDRESS));
        assert_eq!(bus.writes[0].1, ENABLE_PACKET.to_vec());
        bus.fail_write = false;

        bus.reply = vec![MODE_STATIC, 0x11, 0x22, 0x33, 0x00, SPEED_FASTEST];
        let state =
            apply_mode(&mut bus, I2C_ADDRESS, MODE_STATIC, &[color], SPEED_FASTEST).expect("apply");
        assert_eq!(state.mode, MODE_STATIC);
        assert_eq!(state.color, color);
        assert_eq!(state.speed, SPEED_FASTEST);
        assert_eq!(
            bus.writes.last().map(|(_address, bytes)| bytes.as_slice()),
            Some(mode_packet(MODE_STATIC, color, SPEED_FASTEST).as_slice())
        );

        bus.fail_read = true;
        let before = bus.writes.len();
        assert!(apply_mode(&mut bus, I2C_ADDRESS, MODE_STATIC, &[color], 0).is_err());
        assert_eq!(bus.writes.len(), before + 1);
    }
}
