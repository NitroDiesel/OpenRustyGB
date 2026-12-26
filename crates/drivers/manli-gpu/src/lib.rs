//! Manli Gallardo GPU lighting (native `ManliGPUController`).
//!
//! One PCI row uses NVIDIA `10DE:2684`, NVIDIA subsystem vendor `10DE`,
//! subsystem device `167C`, and `I2C` address `0x49`. The detector does not
//! filter the GPU port. A raw 8-byte version query must answer `N675M-1018`
//! or the controller is not registered. Mode updates are a 30-byte `SMBus`
//! block at register `A0` and save on the device. This crate does not open `I2C`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{I2cBlock, I2cRaw};

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const DEVICE_ID: u16 = 0x2684;
pub const SUBSYSTEM_DEVICE: u16 = 0x167C;
pub const I2C_ADDRESS: u8 = 0x49;
pub const REG_RGB: u8 = 0xA0;
pub const PACKET_LEN: usize = 30;
pub const VERSION_READ_LEN: usize = 32;
pub const VERSION_GALLARDO: &str = "N675M-1018";
pub const DETECTOR_NAME: &str = "MANLI GeForce RTX 4090 Gallardo";

pub const MODE_STATIC: u8 = 0x00;
pub const MODE_BREATHING: u8 = 0x01;
pub const MODE_WAVE: u8 = 0x02;
pub const MODE_STROBING: u8 = 0x03;
pub const MODE_RAINBOW: u8 = 0x08;
pub const MODE_COLOR_CYCLE: u8 = 0x10;
pub const CYCLE_WIRE_MODE: u8 = MODE_BREATHING;
pub const CYCLE_FLAG: u8 = 0x07;

pub const BRIGHTNESS_MAX: u8 = 100;
pub const SPEED_MAX: u8 = 100;
pub const BRIGHTNESS_DEFAULT: u8 = 100;
pub const SPEED_DEFAULT: u8 = 50;
pub const STATIC_COLOR_DEFAULT: Rgb8 = Rgb8::new(0, 0, 255);

pub const VENDOR: &str = "MANLI";
pub const ZONE_NAME: &str = "GPU Zone";
pub const LED_NAME: &str = "GPU LED";
pub const LED_COUNT: usize = 1;

const IDX_ON: usize = 0;
const IDX_MODE: usize = 6;
const IDX_RED: usize = 7;
const IDX_GREEN: usize = 8;
const IDX_BLUE: usize = 9;
const IDX_SPEED: usize = 10;
const IDX_BRIGHTNESS: usize = 11;
const IDX_CYCLE_FLAG: usize = 13;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
    pub i2c_address: u8,
}

pub const DETECTOR: Detector = Detector {
    name: DETECTOR_NAME,
    vendor: NVIDIA_VENDOR,
    device: DEVICE_ID,
    subsystem_vendor: NVIDIA_VENDOR,
    subsystem_device: SUBSYSTEM_DEVICE,
    i2c_address: I2C_ADDRESS,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciIds {
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GpuConfig {
    pub zones: u8,
    pub external_strip: bool,
}

#[derive(Debug)]
pub enum Error<E> {
    Address(u8),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(address) => {
                write!(
                    formatter,
                    "Manli GPU accepts only I2C address {address:#04X}"
                )
            }
            Self::Bus(error) => write!(formatter, "Manli GPU I2C transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

#[must_use]
pub fn match_detector(ids: PciIds) -> Option<&'static Detector> {
    (DETECTOR.vendor == ids.vendor
        && DETECTOR.device == ids.device
        && DETECTOR.subsystem_vendor == ids.subsystem_vendor
        && DETECTOR.subsystem_device == ids.subsystem_device)
        .then_some(&DETECTOR)
}

#[must_use]
pub const fn version_query() -> [u8; 8] {
    [REG_RGB, 0xF1, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
}

#[must_use]
pub fn version_from_reply(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

#[must_use]
pub fn config_for_version(version: &str) -> GpuConfig {
    if version == VERSION_GALLARDO {
        GpuConfig {
            zones: 1,
            external_strip: false,
        }
    } else {
        GpuConfig {
            zones: 0,
            external_strip: false,
        }
    }
}

#[must_use]
pub fn registers_controller(version: &str) -> bool {
    config_for_version(version).zones > 0
}

#[must_use]
pub fn device_description(version: &str) -> String {
    format!("MANLI RGB GPU Device ({version})")
}

#[must_use]
pub fn zone_count_label(zones: u8) -> String {
    format!("{zones} zones")
}

#[must_use]
pub fn mode_from_name(name: &str) -> Option<u8> {
    match name {
        "static" => Some(MODE_STATIC),
        "breathing" => Some(MODE_BREATHING),
        "wave" => Some(MODE_WAVE),
        "strobing" => Some(MODE_STROBING),
        "rainbow" => Some(MODE_RAINBOW),
        "cycle" => Some(MODE_COLOR_CYCLE),
        _ => None,
    }
}

#[must_use]
pub fn mode_uses_color(mode: u8) -> bool {
    matches!(mode, MODE_STATIC | MODE_BREATHING | MODE_STROBING)
}

#[must_use]
pub fn selected_color(colors: &[Rgb8]) -> Rgb8 {
    colors.first().copied().unwrap_or(Rgb8::BLACK)
}

#[must_use]
pub fn mode_packet(on: bool, mode: u8, color: Rgb8, speed: u8, brightness: u8) -> [u8; PACKET_LEN] {
    let mut packet = [0u8; PACKET_LEN];
    packet[IDX_ON] = u8::from(on);
    if mode == MODE_COLOR_CYCLE {
        packet[IDX_MODE] = CYCLE_WIRE_MODE;
        packet[IDX_SPEED] = speed;
        packet[IDX_BRIGHTNESS] = brightness;
        packet[IDX_CYCLE_FLAG] = CYCLE_FLAG;
    } else {
        packet[IDX_MODE] = mode;
        packet[IDX_RED] = color.r;
        packet[IDX_GREEN] = color.g;
        packet[IDX_BLUE] = color.b;
        packet[IDX_SPEED] = speed;
        packet[IDX_BRIGHTNESS] = brightness;
    }
    packet
}

#[must_use]
pub fn off_packet() -> [u8; PACKET_LEN] {
    mode_packet(false, MODE_STATIC, Rgb8::BLACK, 0, 0)
}

/// Reads the firmware string. Address `0` skips the transfer, matching the
/// native constructor. A failed query write does not read.
///
/// # Errors
///
/// Returns [`Error::Bus`] when the raw write or the following read fails.
pub fn read_version<B: I2cRaw>(
    bus: &mut B,
    address: u8,
) -> Result<Option<String>, Error<B::Error>> {
    if address == 0 {
        return Ok(None);
    }
    bus.write_raw(address, &version_query())
        .map_err(Error::Bus)?;
    let mut buffer = [0u8; VERSION_READ_LEN];
    let length = bus.read_raw(address, &mut buffer).map_err(Error::Bus)?;
    let available = length.min(buffer.len());
    Ok(Some(version_from_reply(&buffer[..available])))
}

/// # Errors
///
/// Returns [`Error::Address`] before a write when `address` is not `0x49`.
/// A failed block write is returned after that one packet was attempted.
pub fn apply_mode<B: I2cBlock>(
    bus: &mut B,
    address: u8,
    on: bool,
    mode: u8,
    colors: &[Rgb8],
    speed: u8,
    brightness: u8,
) -> Result<(), Error<B::Error>> {
    if address != I2C_ADDRESS {
        return Err(Error::Address(I2C_ADDRESS));
    }
    let packet = mode_packet(on, mode, selected_color(colors), speed, brightness);
    bus.write_block_data(address, REG_RGB, &packet)
        .map_err(Error::Bus)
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
        raw_writes: Vec<(u8, Vec<u8>)>,
        raw_reads: usize,
        blocks: Vec<(u8, u8, Vec<u8>)>,
        fail_raw_write: bool,
        fail_raw_read: bool,
        fail_block: bool,
        reply: Vec<u8>,
    }

    impl I2cRaw for Bus {
        type Error = BusError;

        fn write_raw(&mut self, address: u8, data: &[u8]) -> Result<(), Self::Error> {
            self.raw_writes.push((address, data.to_vec()));
            if self.fail_raw_write {
                Err(BusError)
            } else {
                Ok(())
            }
        }

        fn read_raw(&mut self, _address: u8, data: &mut [u8]) -> Result<usize, Self::Error> {
            self.raw_reads += 1;
            if self.fail_raw_read {
                return Err(BusError);
            }
            let length = self.reply.len().min(data.len());
            data[..length].copy_from_slice(&self.reply[..length]);
            Ok(length)
        }
    }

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
            self.blocks.push((address, command, data.to_vec()));
            if self.fail_block {
                Err(BusError)
            } else {
                Ok(())
            }
        }
    }

    fn bus() -> Bus {
        Bus {
            raw_writes: Vec::new(),
            raw_reads: 0,
            blocks: Vec::new(),
            fail_raw_write: false,
            fail_raw_read: false,
            fail_block: false,
            reply: Vec::new(),
        }
    }

    fn gallardo() -> PciIds {
        PciIds {
            vendor: NVIDIA_VENDOR,
            device: DEVICE_ID,
            subsystem_vendor: NVIDIA_VENDOR,
            subsystem_device: SUBSYSTEM_DEVICE,
        }
    }

    #[test]
    fn detector_accepts_only_gallardo_firmware() {
        let row = match_detector(gallardo()).expect("gallardo");
        assert_eq!(row.name, DETECTOR_NAME);
        assert_eq!(row.i2c_address, I2C_ADDRESS);
        assert!(
            match_detector(PciIds {
                subsystem_device: 0x167D,
                ..gallardo()
            })
            .is_none()
        );
        assert!(
            match_detector(PciIds {
                subsystem_vendor: 0x1569,
                ..gallardo()
            })
            .is_none()
        );
        assert!(registers_controller(VERSION_GALLARDO));
        assert_eq!(
            config_for_version(VERSION_GALLARDO),
            GpuConfig {
                zones: 1,
                external_strip: false
            }
        );
        assert!(!registers_controller(""));
        assert!(!registers_controller("N675M-10180"));
        assert!(!registers_controller("n675m-1018"));
        assert_eq!(version_from_reply(b"N675M-1018\0junk"), VERSION_GALLARDO);
        assert_eq!(version_from_reply(b"N675M-1018"), VERSION_GALLARDO);
        assert!(!registers_controller(&version_from_reply(&[0xFF, 0x00])));
        assert_eq!(
            device_description(VERSION_GALLARDO),
            "MANLI RGB GPU Device (N675M-1018)"
        );
        assert_eq!(zone_count_label(1), "1 zones");
        assert_eq!(ZONE_NAME, "GPU Zone");
        assert_eq!(LED_NAME, "GPU LED");
        assert_eq!(VENDOR, "MANLI");
        assert_eq!(mode_from_name("cycle"), Some(MODE_COLOR_CYCLE));
        assert_eq!(mode_from_name("fade"), None);
        assert!(mode_uses_color(MODE_STATIC));
        assert!(!mode_uses_color(MODE_WAVE));
        assert!(!mode_uses_color(MODE_COLOR_CYCLE));
    }

    #[test]
    fn packets_keep_cycle_flag_and_do_not_clamp_speed() {
        assert_eq!(version_query(), [0xA0, 0xF1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(off_packet(), [0u8; PACKET_LEN]);
        let blue = mode_packet(
            true,
            MODE_STATIC,
            STATIC_COLOR_DEFAULT,
            0,
            BRIGHTNESS_DEFAULT,
        );
        assert_eq!(blue[0], 1);
        assert_eq!(blue[6], MODE_STATIC);
        assert_eq!(&blue[7..10], &[0, 0, 255]);
        assert_eq!(blue[10], 0);
        assert_eq!(blue[11], 100);
        assert!(blue[12..].iter().all(|byte| *byte == 0));

        let fast = mode_packet(true, MODE_WAVE, Rgb8::new(1, 2, 3), SPEED_MAX + 1, 255);
        assert_eq!(fast[6], MODE_WAVE);
        assert_eq!(&fast[7..10], &[1, 2, 3]);
        assert_eq!(fast[10], 101);
        assert_eq!(fast[11], 255);

        let cycle = mode_packet(
            true,
            MODE_COLOR_CYCLE,
            Rgb8::new(0x11, 0x22, 0x33),
            SPEED_DEFAULT,
            40,
        );
        assert_eq!(cycle[0], 1);
        assert_eq!(cycle[6], MODE_BREATHING);
        assert_eq!(&cycle[7..10], &[0, 0, 0]);
        assert_eq!(cycle[10], SPEED_DEFAULT);
        assert_eq!(cycle[11], 40);
        assert_eq!(cycle[13], CYCLE_FLAG);
        assert!(!cycle.contains(&MODE_COLOR_CYCLE));

        let cycle_off = mode_packet(false, MODE_COLOR_CYCLE, Rgb8::new(9, 9, 9), 1, 2);
        assert_eq!(cycle_off[0], 0);
        assert_eq!(cycle_off[6], MODE_BREATHING);
        assert_eq!(cycle_off[13], CYCLE_FLAG);

        assert_eq!(selected_color(&[]), Rgb8::BLACK);
        assert_eq!(
            selected_color(&[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]).r,
            1
        );
        let unknown = mode_packet(true, 0x04, Rgb8::new(7, 8, 9), 3, 4);
        assert_eq!(unknown[6], 0x04);
        assert_eq!(&unknown[7..12], &[7, 8, 9, 3, 4]);
    }

    #[test]
    fn version_read_stops_before_a_failed_reply_and_mode_write_is_attempted_once() {
        let mut port = bus();
        assert!(read_version(&mut port, 0).expect("skip").is_none());
        assert!(port.raw_writes.is_empty());

        port.fail_raw_write = true;
        assert!(read_version(&mut port, I2C_ADDRESS).is_err());
        assert_eq!(port.raw_writes.len(), 1);
        assert_eq!(port.raw_writes[0].1, version_query());
        assert_eq!(port.raw_reads, 0);

        port.fail_raw_write = false;
        port.reply = b"N675M-1018\0".to_vec();
        let version = read_version(&mut port, I2C_ADDRESS)
            .expect("version")
            .expect("text");
        assert!(registers_controller(&version));
        assert_eq!(port.raw_reads, 1);

        let colors = [Rgb8::new(0x11, 0x22, 0x33), Rgb8::new(4, 5, 6)];
        assert!(matches!(
            apply_mode(&mut port, 0x50, true, MODE_STATIC, &colors, 0, 1),
            Err(Error::Address(0x49))
        ));
        assert!(port.blocks.is_empty());

        apply_mode(&mut port, I2C_ADDRESS, true, MODE_STATIC, &[], 0, 1).expect("black");
        assert_eq!(port.blocks[0].0, I2C_ADDRESS);
        assert_eq!(port.blocks[0].1, REG_RGB);
        assert_eq!(
            port.blocks[0].2,
            mode_packet(true, MODE_STATIC, Rgb8::BLACK, 0, 1)
        );

        apply_mode(&mut port, I2C_ADDRESS, true, MODE_BREATHING, &colors, 9, 8).expect("first");
        assert_eq!(
            port.blocks[1].2,
            mode_packet(true, MODE_BREATHING, colors[0], 9, 8)
        );

        port.fail_block = true;
        let before = port.blocks.len();
        assert!(
            apply_mode(
                &mut port,
                I2C_ADDRESS,
                true,
                MODE_COLOR_CYCLE,
                &colors,
                3,
                4
            )
            .is_err()
        );
        assert_eq!(port.blocks.len() - before, 1);
        assert_eq!(
            port.blocks[before].2,
            mode_packet(true, MODE_COLOR_CYCLE, colors[0], 3, 4)
        );
    }
}
