#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::SerialIo;

pub const SETTINGS_KEY: &str = "FanBusDevices";
pub const BAUD_RATE: u32 = 38_400;
pub const FIRST_DEVICE_ADDRESS: u8 = 0x03;
pub const LAST_DEVICE_ADDRESS: u8 = 0xFE;
pub const LED_COUNT: usize = 4;
pub const REGISTER_APPLY: u8 = 0x0C;
pub const REGISTER_RED_0: u8 = 0x10;
pub const LED_REGISTER_BASES: [u8; LED_COUNT] = [0x10, 0x13, 0x16, 0x19];
pub const COMMAND_READ: u8 = 0x01;
pub const COMMAND_WRITE: u8 = 0x00;
pub const MESSAGE_END: u8 = 0xFF;
pub const BUS_SETTLE: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidDeviceAddress(pub u8);

impl fmt::Display for InvalidDeviceAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FanBus device address 0x{:02X} is outside 0x03..=0xFE",
            self.0
        )
    }
}

impl std::error::Error for InvalidDeviceAddress {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidColorCount(pub usize);

impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FanBus direct output requires exactly {LED_COUNT} colors, got {}",
            self.0
        )
    }
}

impl std::error::Error for InvalidColorCount {}

#[derive(Debug)]
pub enum BusError<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    InvalidDeviceAddress(InvalidDeviceAddress),
    InvalidColorCount(InvalidColorCount),
}

impl<E: fmt::Display> fmt::Display for BusError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "FanBus serial transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short FanBus serial write: expected {expected} bytes, wrote {actual}"
                )
            }
            Self::InvalidDeviceAddress(error) => error.fmt(f),
            Self::InvalidColorCount(error) => error.fmt(f),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for BusError<E> {}

#[must_use]
pub const fn read_message(device: u8, register: u8) -> [u8; 5] {
    [COMMAND_READ, register, device, 0x00, MESSAGE_END]
}

#[must_use]
pub const fn write_message(device: u8, register: u8, value: u8) -> [u8; 5] {
    [COMMAND_WRITE, register, device, value, MESSAGE_END]
}

/// Builds the native queued direct-color transaction: 12 RGB register writes
/// followed by register `0x0C = 1` to apply the frame.
///
/// # Errors
/// Returns an error unless the address is in the native detector range and
/// exactly four colors are supplied.
pub fn direct_transaction(
    device: u8,
    colors: &[Rgb8],
) -> Result<Vec<u8>, BusError<std::io::Error>> {
    validate_device(device).map_err(BusError::InvalidDeviceAddress)?;
    if colors.len() != LED_COUNT {
        return Err(BusError::InvalidColorCount(InvalidColorCount(colors.len())));
    }
    let mut bytes = Vec::with_capacity(65);
    for (&base, color) in LED_REGISTER_BASES.iter().zip(colors) {
        bytes.extend_from_slice(&write_message(device, base, color.r));
        bytes.extend_from_slice(&write_message(device, base + 1, color.g));
        bytes.extend_from_slice(&write_message(device, base + 2, color.b));
    }
    bytes.extend_from_slice(&write_message(device, REGISTER_APPLY, 1));
    Ok(bytes)
}

fn validate_device(device: u8) -> Result<(), InvalidDeviceAddress> {
    if (FIRST_DEVICE_ADDRESS..=LAST_DEVICE_ADDRESS).contains(&device) {
        Ok(())
    } else {
        Err(InvalidDeviceAddress(device))
    }
}

#[derive(Debug)]
pub struct FanBus<T> {
    io: T,
    half_duplex: bool,
}

impl<T: SerialIo> FanBus<T> {
    /// Initializes the native `FanBus` half-duplex detection sequence.
    /// Pending input is discarded, one `0xFF` marker is sent, and after the
    /// native 10 ms delay one echoed byte means half-duplex mode.
    ///
    /// # Errors
    /// Returns serial transport or short-write failures.
    pub fn new(mut io: T) -> Result<Self, BusError<T::Error>> {
        io.clear_serial_input().map_err(BusError::Transport)?;
        let actual = io
            .write_serial(&[MESSAGE_END])
            .map_err(BusError::Transport)?;
        if actual != 1 {
            return Err(BusError::ShortWrite {
                expected: 1,
                actual,
            });
        }
        thread::sleep(BUS_SETTLE);
        let mut echo = [0_u8; 1];
        let half_duplex = io.read_serial(&mut echo).map_err(BusError::Transport)? == 1;
        Ok(Self { io, half_duplex })
    }

    #[must_use]
    pub const fn half_duplex(&self) -> bool {
        self.half_duplex
    }

    /// Sends one native register-read request and returns the value when the
    /// response has the exact full- or half-duplex length.
    ///
    /// # Errors
    /// Returns validation, serial transport, or short-write failures.
    pub fn read_register(
        &mut self,
        device: u8,
        register: u8,
    ) -> Result<Option<u8>, BusError<T::Error>> {
        validate_device(device).map_err(BusError::InvalidDeviceAddress)?;
        let message = read_message(device, register);
        let actual = self
            .io
            .write_serial(&message)
            .map_err(BusError::Transport)?;
        if actual != message.len() {
            return Err(BusError::ShortWrite {
                expected: message.len(),
                actual,
            });
        }
        thread::sleep(BUS_SETTLE);
        if self.half_duplex {
            let mut response = [0_u8; 6];
            let count = self
                .io
                .read_serial(&mut response)
                .map_err(BusError::Transport)?;
            Ok((count == response.len()).then_some(response[5]))
        } else {
            let mut response = [0_u8; 1];
            let count = self
                .io
                .read_serial(&mut response)
                .map_err(BusError::Transport)?;
            Ok((count == 1).then_some(response[0]))
        }
    }

    /// Scans exactly the native device-address range `0x03..0xFE`, reading
    /// register zero on each address.
    ///
    /// # Errors
    /// Returns the first transport or protocol write failure.
    pub fn detect_controllers(&mut self) -> Result<Vec<u8>, BusError<T::Error>> {
        let mut detected = Vec::new();
        for device in FIRST_DEVICE_ADDRESS..=LAST_DEVICE_ADDRESS {
            if self.read_register(device, 0)?.is_some() {
                detected.push(device);
            }
        }
        Ok(detected)
    }

    /// Sends one complete native 65-byte queued RGB transaction.
    ///
    /// # Errors
    /// Returns invalid address/color-count, transport, or short-write failures.
    pub fn set_leds(&mut self, device: u8, colors: &[Rgb8]) -> Result<(), BusError<T::Error>> {
        validate_device(device).map_err(BusError::InvalidDeviceAddress)?;
        if colors.len() != LED_COUNT {
            return Err(BusError::InvalidColorCount(InvalidColorCount(colors.len())));
        }
        let mut bytes = Vec::with_capacity(65);
        for (&base, color) in LED_REGISTER_BASES.iter().zip(colors) {
            bytes.extend_from_slice(&write_message(device, base, color.r));
            bytes.extend_from_slice(&write_message(device, base + 1, color.g));
            bytes.extend_from_slice(&write_message(device, base + 2, color.b));
        }
        bytes.extend_from_slice(&write_message(device, REGISTER_APPLY, 1));
        let actual = self.io.write_serial(&bytes).map_err(BusError::Transport)?;
        if actual != bytes.len() {
            return Err(BusError::ShortWrite {
                expected: bytes.len(),
                actual,
            });
        }
        Ok(())
    }
}

#[must_use]
pub fn location(port: &str, device: u8) -> String {
    format!("FanBus: {port}:{device}")
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "FanBus Device".into(),
        vendor: String::new(),
        description: "FanBus Device".into(),
        device_type: DeviceType::Cooler,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Fan LEDs".into()],
        led_names: (0..LED_COUNT).map(|index| format!("LED {index}")).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::io;

    use super::*;

    #[derive(Debug, Default)]
    struct FakeSerial {
        reads: VecDeque<Vec<u8>>,
        writes: Vec<Vec<u8>>,
        clear_count: usize,
        short_by: usize,
    }

    impl SerialIo for FakeSerial {
        type Error = io::Error;

        fn write_serial(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
            self.writes.push(bytes.to_vec());
            Ok(bytes.len().saturating_sub(self.short_by))
        }

        fn read_serial(&mut self, bytes: &mut [u8]) -> Result<usize, Self::Error> {
            let Some(value) = self.reads.pop_front() else {
                return Ok(0);
            };
            let count = value.len().min(bytes.len());
            bytes[..count].copy_from_slice(&value[..count]);
            Ok(count)
        }

        fn clear_serial_input(&mut self) -> Result<(), Self::Error> {
            self.clear_count += 1;
            Ok(())
        }

        fn set_serial_dtr(&mut self, _: bool) -> Result<(), Self::Error> {
            Ok(())
        }
        fn set_serial_rts(&mut self, _: bool) -> Result<(), Self::Error> {
            Ok(())
        }
        fn send_serial_break(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    #[test]
    fn constants_and_messages_match_native() {
        assert_eq!(BAUD_RATE, 38_400);
        assert_eq!(read_message(3, 0), [1, 0, 3, 0, 0xFF]);
        assert_eq!(write_message(3, 0x10, 0x7F), [0, 0x10, 3, 0x7F, 0xFF]);
    }

    #[test]
    fn direct_transaction_is_exact_queued_register_order() {
        let colors = [
            Rgb8::new(1, 2, 3),
            Rgb8::new(4, 5, 6),
            Rgb8::new(7, 8, 9),
            Rgb8::new(10, 11, 12),
        ];
        let bytes = direct_transaction(3, &colors).unwrap();
        assert_eq!(bytes.len(), 65);
        assert_eq!(
            &bytes[..15],
            &[
                0, 0x10, 3, 1, 0xFF, 0, 0x11, 3, 2, 0xFF, 0, 0x12, 3, 3, 0xFF
            ]
        );
        assert_eq!(&bytes[60..], &[0, 0x0C, 3, 1, 0xFF]);
    }

    #[test]
    fn invalid_address_and_color_count_are_rejected() {
        assert!(direct_transaction(2, &[Rgb8::BLACK; 4]).is_err());
        assert!(direct_transaction(0xFF, &[Rgb8::BLACK; 4]).is_err());
        assert!(direct_transaction(3, &[Rgb8::BLACK; 3]).is_err());
    }

    #[test]
    fn constructor_detects_full_and_half_duplex_like_native() {
        let full = FanBus::new(FakeSerial::default()).unwrap();
        assert!(!full.half_duplex());
        assert_eq!(full.io.writes, [vec![0xFF]]);
        assert_eq!(full.io.clear_count, 1);

        let fake = FakeSerial {
            reads: VecDeque::from([vec![0xFF]]),
            ..FakeSerial::default()
        };
        let half = FanBus::new(fake).unwrap();
        assert!(half.half_duplex());
    }

    #[test]
    fn full_duplex_read_returns_single_response_byte() {
        let fake = FakeSerial {
            reads: VecDeque::from([Vec::new(), vec![0x42]]),
            ..FakeSerial::default()
        };
        let mut bus = FanBus::new(fake).unwrap();
        assert_eq!(bus.read_register(3, 0).unwrap(), Some(0x42));
        assert_eq!(bus.io.writes[1], vec![1, 0, 3, 0, 0xFF]);
    }

    #[test]
    fn half_duplex_read_uses_sixth_byte() {
        let fake = FakeSerial {
            reads: VecDeque::from([vec![0xFF], vec![1, 0, 3, 0, 0xFF, 0x77]]),
            ..FakeSerial::default()
        };
        let mut bus = FanBus::new(fake).unwrap();
        assert_eq!(bus.read_register(3, 0).unwrap(), Some(0x77));
    }

    #[test]
    fn set_leds_requires_one_exact_65_byte_write() {
        let fake = FakeSerial {
            reads: VecDeque::from([Vec::new()]),
            ..FakeSerial::default()
        };
        let mut bus = FanBus::new(fake).unwrap();
        bus.set_leds(4, &[Rgb8::new(1, 2, 3); LED_COUNT]).unwrap();
        assert_eq!(bus.io.writes[1].len(), 65);
        bus.io.short_by = 1;
        assert!(matches!(
            bus.set_leds(4, &[Rgb8::BLACK; LED_COUNT]),
            Err(BusError::ShortWrite { .. })
        ));
    }

    #[test]
    fn model_shape_and_location_match_native() {
        let model = description();
        assert_eq!(model.name, "FanBus Device");
        assert_eq!(model.device_type, DeviceType::Cooler);
        assert_eq!(model.zone_names, ["Fan LEDs"]);
        assert_eq!(model.led_names, ["LED 0", "LED 1", "LED 2", "LED 3"]);
        assert_eq!(location("COM9", 3), "FanBus: COM9:3");
    }
}
