//! Colorful Turing GPU lighting (native `ColorfulTuringGPUController`).
//!
//! Two PCI rows share NVIDIA vendor `10DE`, device `1E84`, Colorful subsystem
//! vendor `7377`, I2C address `0x50`, and GPU port 1. Updates are one raw I2C
//! write. The checksum starts at 1, sums the body, and stores `256` minus that
//! sum. Direct save uses a different header from the live color write. This
//! crate does not open `I2C`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::I2cRaw;

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const COLORFUL_SUBSYSTEM_VENDOR: u16 = 0x7377;
pub const I2C_ADDRESS: u8 = 0x50;
pub const GPU_I2C_PORT: u8 = 1;
pub const LED_COUNT: usize = 1;
pub const COLOR_PACKET_LEN: usize = 8;
pub const PLAIN_PACKET_LEN: usize = 5;
pub const STATUS_LEN: usize = 0x1B;

pub const MODE_STATE_DISPLAY: u32 = 0x0001_3204;
pub const MODE_OFF: u32 = 0x0000_000A;
pub const MODE_STATIC: u32 = 0x0002_3202;
pub const MODE_RAINBOW: u32 = 0x0004_3202;
pub const MODE_BREATHING: u32 = 0x0001_3202;

pub const ZONE_NAME: &str = "GPU";
pub const LED_NAME: &str = "GPU LED";
pub const VENDOR: &str = "Colorful";

/// Mode values in native `modes` order. Unknown values resolve to index 0.
pub const MODE_VALUES: [u32; 5] = [
    MODE_OFF,
    MODE_STATIC,
    MODE_STATE_DISPLAY,
    MODE_RAINBOW,
    MODE_BREATHING,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
    pub i2c_address: u8,
}

const fn detector(subsystem_device: u16) -> Detector {
    Detector {
        name: "iGame GeForce RTX 2070 SUPER Advanced OC-V",
        vendor: NVIDIA_VENDOR,
        device: 0x1E84,
        subsystem_vendor: COLORFUL_SUBSYSTEM_VENDOR,
        subsystem_device,
        i2c_address: I2C_ADDRESS,
    }
}

/// Native `REGISTER_I2C_PCI_DETECTOR` rows, in source order.
pub const DETECTORS: [Detector; 2] = [detector(0x1401), detector(0x140A)];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciIds {
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Status {
    pub mode: u32,
    pub color: Rgb8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    Off,
    Rainbow,
    Direct { save: bool },
    StateDisplay,
    Breathing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    ColorCount(usize),
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "Colorful Turing requires {LED_COUNT} color, got {count}"
                )
            }
        }
    }
}

impl std::error::Error for PrepareError {}

#[derive(Debug)]
pub enum Error<E> {
    Port(u8),
    Address(u8),
    Prepare(PrepareError),
    ShortRead(usize),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Port(port) => write!(formatter, "Colorful Turing accepts only I2C port {port}"),
            Self::Address(address) => {
                write!(
                    formatter,
                    "Colorful Turing accepts only I2C address {address:#04X}"
                )
            }
            Self::Prepare(error) => write!(formatter, "{error}"),
            Self::ShortRead(len) => {
                write!(
                    formatter,
                    "Colorful Turing status read returned {len} bytes"
                )
            }
            Self::Bus(error) => write!(formatter, "Colorful Turing I2C transfer failed: {error}"),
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
pub fn mode_index(mode: u32) -> usize {
    MODE_VALUES
        .iter()
        .position(|value| *value == mode)
        .unwrap_or(0)
}

#[must_use]
pub fn checksum(body: &[u8]) -> u8 {
    let mut crc = u16::from(1u8);
    for byte in body {
        crc = crc.wrapping_add(u16::from(*byte));
    }
    let masked = u8::try_from(crc & 0xFF).unwrap_or(0);
    0u8.wrapping_sub(masked)
}

#[must_use]
pub fn direct_packet(color: Rgb8, save: bool) -> [u8; COLOR_PACKET_LEN] {
    if save {
        color_packet([0x88, 0x02, 0x32, 0x02], color)
    } else {
        color_packet([0x08, 0x00, 0x20, 0x10], color)
    }
}

#[must_use]
pub fn state_display_packet(color: Rgb8) -> [u8; COLOR_PACKET_LEN] {
    color_packet([0x08, 0x01, 0x32, 0x04], color)
}

#[must_use]
pub fn breathing_packet(color: Rgb8) -> [u8; COLOR_PACKET_LEN] {
    color_packet([0x88, 0x01, 0x32, 0x02], color)
}

#[must_use]
pub fn off_packet() -> [u8; PLAIN_PACKET_LEN] {
    plain_packet([0x85, 0x00, 0x00, 0x0A])
}

#[must_use]
pub fn rainbow_packet() -> [u8; PLAIN_PACKET_LEN] {
    plain_packet([0x85, 0x04, 0x32, 0x02])
}

/// # Errors
///
/// Returns [`PrepareError::ColorCount`] for Direct, State Display, and Breathing
/// when `colors` is not one color. Off and Spectrum Cycle ignore `colors`.
pub fn effect_packet(effect: Effect, colors: &[Rgb8]) -> Result<Vec<u8>, PrepareError> {
    match effect {
        Effect::Off => Ok(off_packet().to_vec()),
        Effect::Rainbow => Ok(rainbow_packet().to_vec()),
        Effect::Direct { save } => Ok(direct_packet(one_color(colors)?, save).to_vec()),
        Effect::StateDisplay => Ok(state_display_packet(one_color(colors)?).to_vec()),
        Effect::Breathing => Ok(breathing_packet(one_color(colors)?).to_vec()),
    }
}

#[must_use]
pub fn parse_status(packet: &[u8]) -> Option<Status> {
    if packet.len() < 8 {
        return None;
    }
    Some(Status {
        mode: (u32::from(packet[2]) << 16) | (u32::from(packet[3]) << 8) | u32::from(packet[4]),
        color: Rgb8::new(packet[5], packet[6], packet[7]),
    })
}

/// # Errors
///
/// Returns [`Error::Port`] or [`Error::Address`] before a read. Returns
/// [`Error::Bus`] when the transfer fails, and [`Error::ShortRead`] when fewer
/// than 8 bytes come back.
pub fn read_status<B: I2cRaw>(
    bus: &mut B,
    port_id: u8,
    address: u8,
) -> Result<Status, Error<B::Error>> {
    require_endpoint(port_id, address)?;
    let mut buffer = [0u8; STATUS_LEN];
    let length = bus.read_raw(address, &mut buffer).map_err(Error::Bus)?;
    let available = length.min(buffer.len());
    parse_status(&buffer[..available]).ok_or(Error::ShortRead(length))
}

/// # Errors
///
/// Returns [`Error::Port`], [`Error::Address`], or [`Error::Prepare`] before a
/// write. A failed write still attempted that one packet.
pub fn apply<B: I2cRaw>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    effect: Effect,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    require_endpoint(port_id, address)?;
    let packet = effect_packet(effect, colors).map_err(Error::Prepare)?;
    bus.write_raw(address, &packet).map_err(Error::Bus)
}

fn color_packet(header: [u8; 4], color: Rgb8) -> [u8; COLOR_PACKET_LEN] {
    let mut packet = [
        header[0], header[1], header[2], header[3], color.r, color.g, color.b, 0,
    ];
    packet[COLOR_PACKET_LEN - 1] = checksum(&packet[..COLOR_PACKET_LEN - 1]);
    packet
}

fn plain_packet(header: [u8; 4]) -> [u8; PLAIN_PACKET_LEN] {
    let mut packet = [header[0], header[1], header[2], header[3], 0];
    packet[PLAIN_PACKET_LEN - 1] = checksum(&packet[..PLAIN_PACKET_LEN - 1]);
    packet
}

fn one_color(colors: &[Rgb8]) -> Result<Rgb8, PrepareError> {
    let Ok([color]) = <[Rgb8; 1]>::try_from(colors) else {
        return Err(PrepareError::ColorCount(colors.len()));
    };
    Ok(color)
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
        writes: Vec<(u8, Vec<u8>)>,
        reads: Vec<usize>,
        fail_write: bool,
        fail_read: bool,
        read_len: usize,
        status: [u8; STATUS_LEN],
    }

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
            self.reads.push(data.len());
            if self.fail_read {
                return Err(BusError);
            }
            let length = self.read_len.min(data.len());
            data[..length].copy_from_slice(&self.status[..length]);
            Ok(length)
        }
    }

    fn ids(subsystem_device: u16) -> PciIds {
        PciIds {
            vendor: NVIDIA_VENDOR,
            device: 0x1E84,
            subsystem_vendor: COLORFUL_SUBSYSTEM_VENDOR,
            subsystem_device,
        }
    }

    #[test]
    fn detectors_and_mode_index_follow_native_rows() {
        assert_eq!(DETECTORS.len(), 2);
        assert!(DETECTORS.iter().all(|row| row.i2c_address == I2C_ADDRESS));
        let first = match_detector(ids(0x1401)).expect("ocv");
        let second = match_detector(ids(0x140A)).expect("ocv2");
        assert_eq!(first.name, "iGame GeForce RTX 2070 SUPER Advanced OC-V");
        assert_eq!(second.name, first.name);
        assert_ne!(first.subsystem_device, second.subsystem_device);
        assert!(match_detector(ids(0x1400)).is_none());
        assert!(
            match_detector(PciIds {
                vendor: NVIDIA_VENDOR,
                device: 0x1E84,
                subsystem_vendor: 0x1043,
                subsystem_device: 0x1401,
            })
            .is_none()
        );
        assert!(accepts_i2c_port(1));
        assert!(!accepts_i2c_port(0));
        assert_eq!(mode_index(MODE_OFF), 0);
        assert_eq!(mode_index(MODE_STATIC), 1);
        assert_eq!(mode_index(MODE_STATE_DISPLAY), 2);
        assert_eq!(mode_index(MODE_RAINBOW), 3);
        assert_eq!(mode_index(MODE_BREATHING), 4);
        assert_eq!(mode_index(0), 0);
        assert_eq!(ZONE_NAME, "GPU");
        assert_eq!(LED_NAME, "GPU LED");
        assert_eq!(VENDOR, "Colorful");
    }

    #[test]
    fn packets_match_native_headers_and_checksum() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            direct_packet(color, false),
            [0x08, 0x00, 0x20, 0x10, 0x11, 0x22, 0x33, 0x61]
        );
        assert_eq!(
            direct_packet(color, true),
            [0x88, 0x02, 0x32, 0x02, 0x11, 0x22, 0x33, 0xDB]
        );
        assert_eq!(
            state_display_packet(color),
            [0x08, 0x01, 0x32, 0x04, 0x11, 0x22, 0x33, 0x5A]
        );
        assert_eq!(
            breathing_packet(color),
            [0x88, 0x01, 0x32, 0x02, 0x11, 0x22, 0x33, 0xDC]
        );
        assert_eq!(off_packet(), [0x85, 0x00, 0x00, 0x0A, 0x70]);
        assert_eq!(rainbow_packet(), [0x85, 0x04, 0x32, 0x02, 0x42]);
        assert_eq!(
            effect_packet(Effect::Direct { save: false }, &[color]).expect("direct"),
            direct_packet(color, false)
        );
        assert!(effect_packet(Effect::Direct { save: true }, &[]).is_err());
        assert_eq!(effect_packet(Effect::Off, &[]).expect("off"), off_packet());

        let mut status = [0u8; STATUS_LEN];
        status[2] = 0x02;
        status[3] = 0x32;
        status[4] = 0x02;
        status[5] = 0x11;
        status[6] = 0x22;
        status[7] = 0x33;
        let parsed = parse_status(&status).expect("status");
        assert_eq!(parsed.mode, MODE_STATIC);
        assert_eq!(parsed.color, color);
        assert!(parse_status(&[0, 0, 0]).is_none());
    }

    #[test]
    fn apply_rejects_bad_input_before_writing_and_reports_transport_failure() {
        let color = [Rgb8::new(0x11, 0x22, 0x33)];
        let mut bus = Bus {
            writes: Vec::new(),
            reads: Vec::new(),
            fail_write: false,
            fail_read: false,
            read_len: STATUS_LEN,
            status: [0; STATUS_LEN],
        };
        assert!(matches!(
            apply(&mut bus, 0, I2C_ADDRESS, Effect::Off, &[]),
            Err(Error::Port(1))
        ));
        assert!(matches!(
            apply(&mut bus, GPU_I2C_PORT, 0x51, Effect::Rainbow, &[]),
            Err(Error::Address(0x50))
        ));
        assert!(matches!(
            apply(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, Effect::Breathing, &[]),
            Err(Error::Prepare(PrepareError::ColorCount(0)))
        ));
        assert!(bus.writes.is_empty());
        assert!(bus.reads.is_empty());

        apply(
            &mut bus,
            GPU_I2C_PORT,
            I2C_ADDRESS,
            Effect::Direct { save: false },
            &color,
        )
        .expect("direct");
        assert_eq!(bus.writes.len(), 1);
        assert_eq!(bus.writes[0].0, I2C_ADDRESS);
        assert_eq!(bus.writes[0].1, direct_packet(color[0], false));
        apply(
            &mut bus,
            GPU_I2C_PORT,
            I2C_ADDRESS,
            Effect::Direct { save: true },
            &color,
        )
        .expect("save");
        assert_eq!(bus.writes[1].1, direct_packet(color[0], true));

        bus.fail_write = true;
        let before = bus.writes.len();
        assert!(apply(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, Effect::Off, &[]).is_err());
        assert_eq!(bus.writes.len() - before, 1);
        assert_eq!(bus.writes[before].1, off_packet());

        bus.status[2] = 0x01;
        bus.status[3] = 0x32;
        bus.status[4] = 0x02;
        bus.status[5] = 0xAA;
        bus.status[6] = 0xBB;
        bus.status[7] = 0xCC;
        let status = read_status(&mut bus, GPU_I2C_PORT, I2C_ADDRESS).expect("read");
        assert_eq!(status.mode, MODE_BREATHING);
        assert_eq!(status.color, Rgb8::new(0xAA, 0xBB, 0xCC));
        assert_eq!(bus.reads, vec![STATUS_LEN]);

        bus.read_len = 4;
        assert!(matches!(
            read_status(&mut bus, GPU_I2C_PORT, I2C_ADDRESS),
            Err(Error::ShortRead(4))
        ));
        bus.fail_read = true;
        let reads = bus.reads.len();
        assert!(read_status(&mut bus, 0, I2C_ADDRESS).is_err());
        assert_eq!(bus.reads.len(), reads);
        assert!(read_status(&mut bus, GPU_I2C_PORT, I2C_ADDRESS).is_err());
        assert_eq!(bus.reads.len(), reads + 1);
    }
}
