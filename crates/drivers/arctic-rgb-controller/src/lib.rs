#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::SerialIo;

pub const USB_VENDOR_ID: u16 = 0x1A86;
pub const USB_PRODUCT_ID: u16 = 0x7523;
pub const BAUD_RATE: u32 = 250_000;
pub const CHANNEL_COUNT: usize = 4;
pub const IDENTIFY_DELAY: Duration = Duration::from_millis(100);
pub const KEEPALIVE_PERIOD: Duration = Duration::from_millis(500);
pub const KEEPALIVE_SLEEP_THRESHOLD: Duration = Duration::from_millis(100);

const HEADER: [u8; 8] = [0x01, 0x02, 0x03, 0xFF, 0x05, 0xFF, 0x02, 0x03];
const IDENTIFY_COMMAND: u8 = 0x5C;
const SET_RGB_COMMAND: u8 = 0x00;
const IDENTIFY_PAYLOAD: [u8; 4] = [0x01, 0xFE, 0x01, 0xFE];
pub const IDENTIFY_REQUEST_LEN: usize = 13;
pub const IDENTIFY_RESPONSE_LEN: usize = 15;
pub const RGB_REQUEST_LEN: usize = 21;

#[derive(Debug, Eq, PartialEq)]
pub enum ArcticError<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    ShortRead { expected: usize, actual: usize },
    WrongIdentifyCommand(u8),
    InvalidXorChecksum { expected: u8, actual: u8 },
    InvalidAddChecksum { expected: u8, actual: u8 },
    ColorCount(usize),
}

impl<E: fmt::Display> fmt::Display for ArcticError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "serial transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short serial write: expected {expected} bytes, wrote {actual}"
                )
            }
            Self::ShortRead { expected, actual } => {
                write!(
                    f,
                    "short serial read: expected {expected} bytes, read {actual}"
                )
            }
            Self::WrongIdentifyCommand(command) => {
                write!(
                    f,
                    "unexpected Arctic identify response command {command:02X}"
                )
            }
            Self::InvalidXorChecksum { expected, actual } => write!(
                f,
                "invalid Arctic identify XOR checksum: expected {expected:02X}, got {actual:02X}"
            ),
            Self::InvalidAddChecksum { expected, actual } => write!(
                f,
                "invalid Arctic identify additive checksum: expected {expected:02X}, got {actual:02X}"
            ),
            Self::ColorCount(count) => {
                write!(f, "expected four Arctic channel colors, got {count}")
            }
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ArcticError<E> {}

#[must_use]
pub fn identify_request() -> [u8; IDENTIFY_REQUEST_LEN] {
    let mut bytes = [0; IDENTIFY_REQUEST_LEN];
    bytes[..HEADER.len()].copy_from_slice(&HEADER);
    bytes[HEADER.len()] = IDENTIFY_COMMAND;
    bytes[HEADER.len() + 1..].copy_from_slice(&IDENTIFY_PAYLOAD);
    bytes
}

/// Validates the native 15-byte identify response and both checksums.
///
/// # Errors
/// Rejects a wrong command byte or either invalid checksum.
pub fn validate_identify_response<E>(
    response: &[u8; IDENTIFY_RESPONSE_LEN],
) -> Result<(), ArcticError<E>> {
    if response[0] != IDENTIFY_COMMAND {
        return Err(ArcticError::WrongIdentifyCommand(response[0]));
    }
    let data = &response[1..13];
    let xor = data.iter().fold(0u8, |sum, byte| sum ^ byte);
    if response[13] != xor {
        return Err(ArcticError::InvalidXorChecksum {
            expected: xor,
            actual: response[13],
        });
    }
    let add = data.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte));
    if response[14] != add {
        return Err(ArcticError::InvalidAddChecksum {
            expected: add,
            actual: response[14],
        });
    }
    Ok(())
}

/// Performs the native identify exchange after the port is opened.
///
/// # Errors
/// Returns transport, short-transfer, command, or checksum failures.
pub fn identify<T: SerialIo>(transport: &mut T) -> Result<(), ArcticError<T::Error>> {
    transport
        .clear_serial_input()
        .map_err(ArcticError::Transport)?;
    let request = identify_request();
    let written = transport
        .write_serial(&request)
        .map_err(ArcticError::Transport)?;
    if written != request.len() {
        return Err(ArcticError::ShortWrite {
            expected: request.len(),
            actual: written,
        });
    }
    std::thread::sleep(IDENTIFY_DELAY);
    let mut response = [0; IDENTIFY_RESPONSE_LEN];
    let read = transport
        .read_serial(&mut response)
        .map_err(ArcticError::Transport)?;
    if read != response.len() {
        return Err(ArcticError::ShortRead {
            expected: response.len(),
            actual: read,
        });
    }
    validate_identify_response(&response)
}

/// Builds the intended native RGB packet for all four controller channels.
///
/// Upstream allocates this 21-byte packet correctly but accidentally passes
/// `sizeof(pointer)` to the serial write. Rust emits the complete intended
/// packet so all four channels can function while retaining the wire format.
///
/// # Errors
/// Requires exactly four channel colors.
pub fn rgb_request(
    colors: &[Rgb8],
) -> Result<[u8; RGB_REQUEST_LEN], ArcticError<std::convert::Infallible>> {
    if colors.len() != CHANNEL_COUNT {
        return Err(ArcticError::ColorCount(colors.len()));
    }
    let mut bytes = [0; RGB_REQUEST_LEN];
    bytes[..HEADER.len()].copy_from_slice(&HEADER);
    bytes[HEADER.len()] = SET_RGB_COMMAND;
    for (index, color) in colors.iter().enumerate() {
        let offset = HEADER.len() + 1 + index * 3;
        bytes[offset] = color.r.min(254);
        bytes[offset + 1] = color.g.min(254);
        bytes[offset + 2] = color.b.min(254);
    }
    Ok(bytes)
}

/// Writes one complete four-channel RGB update.
///
/// # Errors
/// Returns invalid color count, transport failure, or a short serial write.
pub fn apply_colors<T: SerialIo>(
    transport: &mut T,
    colors: &[Rgb8],
) -> Result<(), ArcticError<T::Error>> {
    let request = rgb_request(colors).map_err(|error| match error {
        ArcticError::ColorCount(count) => ArcticError::ColorCount(count),
        _ => unreachable!("infallible RGB request construction error"),
    })?;
    let written = transport
        .write_serial(&request)
        .map_err(ArcticError::Transport)?;
    if written != request.len() {
        return Err(ArcticError::ShortWrite {
            expected: request.len(),
            actual: written,
        });
    }
    Ok(())
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "Arctic RGB Controller".into(),
        vendor: "Arctic".into(),
        description: "Arctic 4-Channel RGB Controller".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: (0..CHANNEL_COUNT)
            .map(|channel| format!("LED Strip {channel}"))
            .collect(),
        led_names: (0..CHANNEL_COUNT)
            .map(|channel| format!("LED Strip {channel} LED"))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn identify_request_is_byte_exact() {
        assert_eq!(
            identify_request(),
            [1, 2, 3, 0xFF, 5, 0xFF, 2, 3, 0x5C, 1, 0xFE, 1, 0xFE]
        );
    }

    #[test]
    fn identify_response_requires_command_and_both_checksums() {
        let mut response = [0; IDENTIFY_RESPONSE_LEN];
        response[0] = IDENTIFY_COMMAND;
        for (index, byte) in response[1..13].iter_mut().enumerate() {
            *byte = u8::try_from(index).expect("twelve test bytes fit in u8") + 1;
        }
        response[13] = response[1..13].iter().fold(0, |sum, byte| sum ^ byte);
        response[14] = response[1..13]
            .iter()
            .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
        assert!(validate_identify_response::<io::Error>(&response).is_ok());
        response[13] ^= 1;
        assert!(matches!(
            validate_identify_response::<io::Error>(&response),
            Err(ArcticError::InvalidXorChecksum { .. })
        ));
    }

    #[test]
    fn rgb_packet_is_complete_and_clamps_ff_to_fe() {
        let packet = rgb_request(&[
            Rgb8::new(255, 1, 2),
            Rgb8::new(3, 255, 4),
            Rgb8::new(5, 6, 255),
            Rgb8::new(7, 8, 9),
        ])
        .unwrap();
        assert_eq!(&packet[..9], &[1, 2, 3, 0xFF, 5, 0xFF, 2, 3, 0]);
        assert_eq!(&packet[9..], &[254, 1, 2, 3, 254, 4, 5, 6, 254, 7, 8, 9]);
        assert!(rgb_request(&[Rgb8::BLACK; 3]).is_err());
    }

    #[derive(Debug)]
    struct FakeSerial {
        writes: Vec<Vec<u8>>,
        response: [u8; IDENTIFY_RESPONSE_LEN],
        clear_count: usize,
        dtr: Vec<bool>,
    }

    impl SerialIo for FakeSerial {
        type Error = io::Error;

        fn write_serial(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
            self.writes.push(bytes.to_vec());
            Ok(bytes.len())
        }

        fn read_serial(&mut self, bytes: &mut [u8]) -> Result<usize, Self::Error> {
            bytes.copy_from_slice(&self.response);
            Ok(bytes.len())
        }

        fn clear_serial_input(&mut self) -> Result<(), Self::Error> {
            self.clear_count += 1;
            Ok(())
        }

        fn set_serial_dtr(&mut self, level: bool) -> Result<(), Self::Error> {
            self.dtr.push(level);
            Ok(())
        }
        fn set_serial_rts(&mut self, _level: bool) -> Result<(), Self::Error> {
            Ok(())
        }
        fn send_serial_break(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    fn valid_response() -> [u8; IDENTIFY_RESPONSE_LEN] {
        let mut response = [0; IDENTIFY_RESPONSE_LEN];
        response[0] = IDENTIFY_COMMAND;
        response[1..13].copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        response[13] = response[1..13].iter().fold(0, |sum, byte| sum ^ byte);
        response[14] = response[1..13]
            .iter()
            .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
        response
    }

    #[test]
    fn identify_and_color_transport_order_is_testable() {
        let mut serial = FakeSerial {
            writes: Vec::new(),
            response: valid_response(),
            clear_count: 0,
            dtr: Vec::new(),
        };
        identify(&mut serial).unwrap();
        apply_colors(&mut serial, &[Rgb8::new(1, 2, 3); 4]).unwrap();
        assert_eq!(serial.clear_count, 1);
        assert_eq!(serial.writes.len(), 2);
        assert_eq!(serial.writes[0], identify_request());
        assert_eq!(serial.writes[1].len(), RGB_REQUEST_LEN);
    }

    #[test]
    fn metadata_and_keepalive_contract_match_native_shape() {
        let info = description();
        assert_eq!(
            info.zone_names,
            ["LED Strip 0", "LED Strip 1", "LED Strip 2", "LED Strip 3"]
        );
        assert_eq!(
            info.led_names,
            [
                "LED Strip 0 LED",
                "LED Strip 1 LED",
                "LED Strip 2 LED",
                "LED Strip 3 LED"
            ]
        );
        assert_eq!(KEEPALIVE_PERIOD, Duration::from_millis(500));
        assert_eq!(KEEPALIVE_SLEEP_THRESHOLD, Duration::from_millis(100));
    }
}
