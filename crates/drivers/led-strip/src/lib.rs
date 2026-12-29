#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::SerialIo;

pub const SETTINGS_KEY: &str = "LEDStripDevices";
pub const DEFAULT_NAME: &str = "LED Strip";
pub const DEFAULT_BAUD: u32 = 115_200;
pub const DESCRIPTION: &str = "Serial LED Strip Device";
pub const ZONE_NAME: &str = "LED Strip";
pub const DEFAULT_PROTOCOL: Protocol = Protocol::KeyboardVisualizer;
pub const I2C_BLOCK_LEN: usize = 30;
pub const I2C_COMMIT: u8 = 0xFF;
pub const I2C_ADDRESS_MAX: u8 = 127;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    KeyboardVisualizer,
    Adalight,
    Tpm2,
    BasicI2c,
}

impl Protocol {
    #[must_use]
    pub fn from_settings(value: &str) -> Option<Self> {
        match value {
            "keyboard_visualizer" => Some(Self::KeyboardVisualizer),
            "adalight" => Some(Self::Adalight),
            "tpm2" => Some(Self::Tpm2),
            "basic_i2c" => Some(Self::BasicI2c),
            _ => None,
        }
    }

    #[must_use]
    pub const fn settings_name(self) -> &'static str {
        match self {
            Self::KeyboardVisualizer => "keyboard_visualizer",
            Self::Adalight => "adalight",
            Self::Tpm2 => "tpm2",
            Self::BasicI2c => "basic_i2c",
        }
    }
}

#[derive(Debug)]
pub enum Error<E> {
    Transport(E),
    Empty,
    TooManyLeds(usize),
    ShortWrite { expected: usize, actual: usize },
    WrongTransport,
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(formatter, "LED strip transport failed: {error}"),
            Self::Empty => formatter.write_str("LED strip requires at least one color"),
            Self::TooManyLeds(count) => write!(
                formatter,
                "LED strip count {count} does not fit in one packet"
            ),
            Self::ShortWrite { expected, actual } => write!(
                formatter,
                "short LED strip serial write: expected {expected} bytes, wrote {actual}"
            ),
            Self::WrongTransport => {
                formatter.write_str("LED strip basic_i2c protocol requires SMBus, not serial")
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

fn high_byte(value: u16) -> u8 {
    u8::try_from(value >> 8).unwrap_or(u8::MAX)
}

fn low_byte(value: u16) -> u8 {
    u8::try_from(value & 0x00FF).unwrap_or(0)
}

#[must_use]
pub fn serial_location(port: &str) -> String {
    format!("COM: {port}")
}

#[must_use]
pub fn udp_location(client: &str, port: &str) -> String {
    format!("UDP: {client}:{port}")
}

#[must_use]
pub fn i2c_location(device_name: &str, address: u8) -> String {
    format!("I2C: {device_name}, Address {address}")
}

#[must_use]
pub fn description(name: &str, led_count: usize) -> ControllerDescription {
    ControllerDescription {
        name: name.to_owned(),
        vendor: String::new(),
        description: DESCRIPTION.into(),
        device_type: DeviceType::LedStrip,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec![ZONE_NAME.into()],
        led_names: (0..led_count)
            .map(|index| format!("{ZONE_NAME}, LED {index}"))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[must_use]
pub fn keyboard_visualizer_packet(colors: &[Rgb8]) -> Vec<u8> {
    let mut packet = Vec::with_capacity(colors.len() * 3 + 3);
    packet.push(0xAA);
    for color in colors {
        packet.extend_from_slice(&[color.r, color.g, color.b]);
    }
    let sum = packet
        .iter()
        .fold(0_u16, |sum, byte| sum.wrapping_add(u16::from(*byte)));
    packet.push(high_byte(sum));
    packet.push(low_byte(sum));
    packet
}

/// Builds an Adalight packet.
///
/// # Errors
///
/// Returns an error when the LED count does not fit in 16 bits.
pub fn adalight_packet(colors: &[Rgb8]) -> Result<Vec<u8>, Error<std::io::Error>> {
    let count = u16::try_from(colors.len()).map_err(|_| Error::TooManyLeds(colors.len()))?;
    let msb = high_byte(count);
    let lsb = low_byte(count);
    let mut packet = vec![0x41, 0x64, 0x61, msb, lsb, msb ^ lsb ^ 0x55];
    for color in colors {
        packet.extend_from_slice(&[color.r, color.g, color.b]);
    }
    Ok(packet)
}

/// Builds a TPM2 data packet.
///
/// # Errors
///
/// Returns an error when the RGB payload does not fit in 16 bits.
pub fn tpm2_packet(colors: &[Rgb8]) -> Result<Vec<u8>, Error<std::io::Error>> {
    let payload = colors
        .len()
        .checked_mul(3)
        .ok_or(Error::TooManyLeds(colors.len()))?;
    let size = u16::try_from(payload).map_err(|_| Error::TooManyLeds(colors.len()))?;
    let mut packet = vec![0xC9, 0xDA, high_byte(size), low_byte(size)];
    for color in colors {
        packet.extend_from_slice(&[color.r, color.g, color.b]);
    }
    packet.push(0x36);
    Ok(packet)
}

pub trait SmbusBlock {
    type Error: std::error::Error + Send + Sync + 'static;

    /// Writes one `SMBus` block.
    ///
    /// # Errors
    ///
    /// Returns the bus error.
    fn write_block(&mut self, address: u8, command: u8, data: &[u8]) -> Result<(), Self::Error>;

    /// Writes one `SMBus` byte.
    ///
    /// # Errors
    ///
    /// Returns the bus error.
    fn write_byte(&mut self, address: u8, value: u8) -> Result<(), Self::Error>;
}

/// Splits RGB data into native 30-byte `SMBus` blocks and ends with the `0xFF` commit byte.
///
/// # Errors
///
/// Returns an empty-strip error or the first `SMBus` error.
pub fn apply_basic_i2c<B: SmbusBlock>(
    bus: &mut B,
    address: u8,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    if colors.is_empty() {
        return Err(Error::Empty);
    }
    let mut block = [0_u8; I2C_BLOCK_LEN];
    let mut index = 0_usize;
    let mut offset = 0_u8;
    for color in colors {
        block[index] = color.r;
        block[index + 1] = color.g;
        block[index + 2] = color.b;
        index += 3;
        if index == I2C_BLOCK_LEN {
            bus.write_block(address, offset, &block)
                .map_err(Error::Transport)?;
            offset = offset.wrapping_add(u8::try_from(I2C_BLOCK_LEN).unwrap_or(u8::MAX));
            index = 0;
        }
    }
    if index > 0 {
        bus.write_block(address, offset, &block[..index])
            .map_err(Error::Transport)?;
    }
    bus.write_byte(address, I2C_COMMIT)
        .map_err(Error::Transport)?;
    Ok(())
}

/// Writes one serial protocol packet.
///
/// # Errors
///
/// Returns a packet-size error, a short write, a protocol/transport mismatch,
/// or the serial transport error.
pub fn apply_serial<S: SerialIo>(
    port: &mut S,
    protocol: Protocol,
    colors: &[Rgb8],
) -> Result<(), Error<S::Error>> {
    if colors.is_empty() {
        return Err(Error::Empty);
    }
    let packet = match protocol {
        Protocol::KeyboardVisualizer => keyboard_visualizer_packet(colors),
        Protocol::Adalight => {
            adalight_packet(colors).map_err(|_| Error::TooManyLeds(colors.len()))?
        }
        Protocol::Tpm2 => tpm2_packet(colors).map_err(|_| Error::TooManyLeds(colors.len()))?,
        Protocol::BasicI2c => return Err(Error::WrongTransport),
    };
    let written = port.write_serial(&packet).map_err(Error::Transport)?;
    if written != packet.len() {
        return Err(Error::ShortWrite {
            expected: packet.len(),
            actual: written,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct RecordingSerial {
        writes: Vec<Vec<u8>>,
        short_by: usize,
    }

    impl SerialIo for RecordingSerial {
        type Error = std::io::Error;

        fn write_serial(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
            self.writes.push(bytes.to_vec());
            Ok(bytes.len().saturating_sub(self.short_by))
        }

        fn read_serial(&mut self, _bytes: &mut [u8]) -> Result<usize, Self::Error> {
            Ok(0)
        }

        fn clear_serial_input(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }

        fn set_serial_dtr(&mut self, _level: bool) -> Result<(), Self::Error> {
            Ok(())
        }

        fn set_serial_rts(&mut self, _level: bool) -> Result<(), Self::Error> {
            Ok(())
        }

        fn send_serial_break(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    #[derive(Default)]
    struct RecordingBus {
        address: Option<u8>,
        blocks: Vec<(u8, Vec<u8>)>,
        commit: Option<u8>,
    }

    impl SmbusBlock for RecordingBus {
        type Error = std::io::Error;

        fn write_block(
            &mut self,
            address: u8,
            command: u8,
            data: &[u8],
        ) -> Result<(), Self::Error> {
            self.address = Some(address);
            self.blocks.push((command, data.to_vec()));
            Ok(())
        }

        fn write_byte(&mut self, address: u8, value: u8) -> Result<(), Self::Error> {
            self.address = Some(address);
            self.commit = Some(value);
            Ok(())
        }
    }

    #[test]
    fn keyboard_visualizer_checksum_covers_header_and_rgb() {
        let packet = keyboard_visualizer_packet(&[Rgb8::new(1, 2, 3)]);
        assert_eq!(&packet[..4], &[0xAA, 1, 2, 3]);
        let sum = 0xAA_u16 + 1 + 2 + 3;
        assert_eq!(packet[4], high_byte(sum));
        assert_eq!(packet[5], low_byte(sum));
        assert_eq!(packet.len(), 6);
    }

    #[test]
    fn adalight_header_matches_native_xor() {
        let packet = adalight_packet(&[Rgb8::new(9, 8, 7), Rgb8::BLACK]).unwrap();
        assert_eq!(&packet[..6], &[b'A', b'd', b'a', 0, 2, 2 ^ 0x55]);
        assert_eq!(&packet[6..], &[9, 8, 7, 0, 0, 0]);
    }

    #[test]
    fn tpm2_frames_the_payload() {
        let packet = tpm2_packet(&[Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(packet, vec![0xC9, 0xDA, 0x00, 0x03, 4, 5, 6, 0x36]);
    }

    #[test]
    fn apply_serial_writes_keyboard_visualizer_golden() {
        let colors = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)];
        let mut serial = RecordingSerial::default();
        apply_serial(&mut serial, Protocol::KeyboardVisualizer, &colors).unwrap();
        let expected = keyboard_visualizer_packet(&colors);
        assert_eq!(expected[0], 0xAA);
        let sum = 0xAA_u16 + 1 + 2 + 3 + 4 + 5 + 6;
        assert_eq!(expected[7], high_byte(sum));
        assert_eq!(expected[8], low_byte(sum));
        assert_eq!(serial.writes, vec![expected]);
    }

    #[test]
    fn apply_serial_writes_adalight_golden() {
        let colors = [Rgb8::new(9, 8, 7)];
        let mut serial = RecordingSerial::default();
        apply_serial(&mut serial, Protocol::Adalight, &colors).unwrap();
        assert_eq!(
            serial.writes,
            vec![vec![b'A', b'd', b'a', 0, 1, 0x54, 9, 8, 7]]
        );
    }

    #[test]
    fn apply_serial_writes_tpm2_golden() {
        let colors = [Rgb8::new(4, 5, 6)];
        let mut serial = RecordingSerial::default();
        apply_serial(&mut serial, Protocol::Tpm2, &colors).unwrap();
        assert_eq!(
            serial.writes,
            vec![vec![0xC9, 0xDA, 0x00, 0x03, 4, 5, 6, 0x36]]
        );
    }

    #[test]
    fn apply_serial_rejects_empty_strip() {
        let mut serial = RecordingSerial::default();
        assert!(matches!(
            apply_serial(&mut serial, Protocol::KeyboardVisualizer, &[]),
            Err(Error::Empty)
        ));
        assert_eq!(serial.writes.len(), 0);
    }

    #[test]
    fn apply_basic_i2c_rejects_empty_strip() {
        let mut bus = RecordingBus::default();
        assert!(matches!(
            apply_basic_i2c(&mut bus, 0x30, &[]),
            Err(Error::Empty)
        ));
        assert_eq!(bus.blocks, []);
        assert_eq!(bus.commit, None);
    }

    #[test]
    fn adalight_rejects_led_count_over_u16() {
        let colors = vec![Rgb8::BLACK; usize::from(u16::MAX) + 1];
        assert!(matches!(
            adalight_packet(&colors),
            Err(Error::TooManyLeds(count)) if count == colors.len()
        ));
        let mut serial = RecordingSerial::default();
        assert!(matches!(
            apply_serial(&mut serial, Protocol::Adalight, &colors),
            Err(Error::TooManyLeds(count)) if count == colors.len()
        ));
        assert_eq!(serial.writes.len(), 0);
    }

    #[test]
    fn tpm2_rejects_payload_over_u16() {
        let too_many = usize::from(u16::MAX) / 3 + 1;
        let colors = vec![Rgb8::BLACK; too_many];
        assert!(matches!(
            tpm2_packet(&colors),
            Err(Error::TooManyLeds(count)) if count == too_many
        ));
        let mut serial = RecordingSerial::default();
        assert!(matches!(
            apply_serial(&mut serial, Protocol::Tpm2, &colors),
            Err(Error::TooManyLeds(count)) if count == too_many
        ));
        assert_eq!(serial.writes.len(), 0);
        assert!(tpm2_packet(&vec![Rgb8::BLACK; usize::from(u16::MAX) / 3]).is_ok());
    }

    #[test]
    fn apply_serial_rejects_basic_i2c() {
        let mut serial = RecordingSerial::default();
        assert!(matches!(
            apply_serial(&mut serial, Protocol::BasicI2c, &[Rgb8::new(1, 2, 3)]),
            Err(Error::WrongTransport)
        ));
        assert_eq!(serial.writes.len(), 0);
    }

    #[test]
    fn basic_i2c_flushes_every_ten_leds_and_commits() {
        let colors = vec![Rgb8::new(1, 2, 3); 11];
        let mut bus = RecordingBus::default();
        apply_basic_i2c(&mut bus, 0x30, &colors).unwrap();
        assert_eq!(bus.address, Some(0x30));
        assert_eq!(bus.blocks[0].0, 0);
        assert_eq!(bus.blocks[0].1.len(), I2C_BLOCK_LEN);
        assert_eq!(bus.blocks[0].1[..3], [1, 2, 3]);
        assert_eq!(bus.blocks[1].0, 30);
        assert_eq!(bus.blocks[1].1, vec![1, 2, 3]);
        assert_eq!(bus.commit, Some(I2C_COMMIT));
    }

    #[test]
    fn description_matches_native_direct_strip() {
        let description = description(DEFAULT_NAME, 3);
        assert_eq!(description.name, "LED Strip");
        assert_eq!(description.vendor, "");
        assert_eq!(description.description, DESCRIPTION);
        assert_eq!(description.device_type, DeviceType::LedStrip);
        assert_eq!(description.modes.len(), 1);
        assert_eq!(description.modes[0].name, "Direct");
        assert_eq!(description.modes[0].value, 0);
        assert_eq!(description.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(description.zone_names, [ZONE_NAME]);
        assert_eq!(
            description.led_names,
            ["LED Strip, LED 0", "LED Strip, LED 1", "LED Strip, LED 2"]
        );
        assert!(
            description
                .capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        assert!(
            description
                .capabilities
                .contains(ControllerCapabilities::PER_LED_COLOR)
        );
    }

    #[test]
    fn protocol_from_settings_matches_native_detector() {
        assert_eq!(
            Protocol::from_settings("keyboard_visualizer"),
            Some(Protocol::KeyboardVisualizer)
        );
        assert_eq!(
            Protocol::from_settings("adalight"),
            Some(Protocol::Adalight)
        );
        assert_eq!(Protocol::from_settings("tpm2"), Some(Protocol::Tpm2));
        assert_eq!(
            Protocol::from_settings("basic_i2c"),
            Some(Protocol::BasicI2c)
        );
        assert_eq!(Protocol::from_settings("udp"), None);
        assert_eq!(DEFAULT_PROTOCOL, Protocol::KeyboardVisualizer);
        assert_eq!(
            Protocol::KeyboardVisualizer.settings_name(),
            "keyboard_visualizer"
        );
    }

    #[test]
    fn locations_match_native_prefixes() {
        assert_eq!(serial_location("COM3"), "COM: COM3");
        assert_eq!(udp_location("127.0.0.1", "1234"), "UDP: 127.0.0.1:1234");
        assert_eq!(i2c_location("i2c-1", 0x30), "I2C: i2c-1, Address 48");
    }
}
