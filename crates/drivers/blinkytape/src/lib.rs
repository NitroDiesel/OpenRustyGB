#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::SerialIo;

pub const USB_VENDOR_ID: u16 = 0x1D50;
pub const USB_PRODUCT_ID: u16 = 0x605E;
pub const BAUD_RATE: u32 = 115_200;
pub const MAX_LED_COUNT: usize = 512;
pub const FRAME_END: u8 = 0xFF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidLedCount(pub usize);

impl fmt::Display for InvalidLedCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "BlinkyTape supports at most {MAX_LED_COUNT} LEDs, got {}",
            self.0
        )
    }
}

impl std::error::Error for InvalidLedCount {}

#[derive(Debug, Eq, PartialEq)]
pub enum BlinkyTapeError<E> {
    LedCount(InvalidLedCount),
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
}

impl<E: fmt::Display> fmt::Display for BlinkyTapeError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LedCount(error) => error.fmt(f),
            Self::Transport(error) => write!(f, "BlinkyTape serial transport failed: {error}"),
            Self::ShortWrite { expected, actual } => write!(
                f,
                "short BlinkyTape serial write: expected {expected} bytes, wrote {actual}"
            ),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for BlinkyTapeError<E> {}

/// Serializes one native `BlinkyTape` frame.
///
/// Each RGB channel is clamped to `0xFE` because `0xFF` is reserved as the
/// packet terminator. An empty LED list therefore serializes as the single
/// terminator byte, matching the native implementation.
///
/// # Errors
/// Returns [`InvalidLedCount`] when more than 512 LEDs are supplied.
pub fn frame(colors: &[Rgb8]) -> Result<Vec<u8>, InvalidLedCount> {
    if colors.len() > MAX_LED_COUNT {
        return Err(InvalidLedCount(colors.len()));
    }

    let mut bytes = Vec::with_capacity(colors.len() * 3 + 1);
    for color in colors {
        bytes.extend_from_slice(&[color.r.min(0xFE), color.g.min(0xFE), color.b.min(0xFE)]);
    }
    bytes.push(FRAME_END);
    Ok(bytes)
}

/// Writes one complete reversible `BlinkyTape` direct-color frame.
///
/// # Errors
/// Returns invalid LED count, serial transport failure, or a short write.
pub fn apply_colors<T: SerialIo>(
    transport: &mut T,
    colors: &[Rgb8],
) -> Result<(), BlinkyTapeError<T::Error>> {
    let bytes = frame(colors).map_err(BlinkyTapeError::LedCount)?;
    let written = transport
        .write_serial(&bytes)
        .map_err(BlinkyTapeError::Transport)?;
    if written != bytes.len() {
        return Err(BlinkyTapeError::ShortWrite {
            expected: bytes.len(),
            actual: written,
        });
    }
    Ok(())
}

#[must_use]
pub fn description(led_count: usize) -> ControllerDescription {
    ControllerDescription {
        name: "BlinkyTape".into(),
        vendor: "Blinkinlabs".into(),
        description: "BlinkyTape Controller Device".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Addressable RGB Header".into()],
        led_names: (0..led_count)
            .map(|index| format!("Addressable RGB Header, LED {index}"))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[derive(Debug, Default)]
    struct RecordingSerial {
        writes: Vec<Vec<u8>>,
        short_by: usize,
    }

    impl SerialIo for RecordingSerial {
        type Error = io::Error;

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

    #[test]
    fn frame_is_rgb_order_clamped_and_terminated() {
        assert_eq!(
            frame(&[Rgb8::new(1, 2, 3), Rgb8::new(255, 254, 253)]).unwrap(),
            [1, 2, 3, 254, 254, 253, 255]
        );
    }

    #[test]
    fn empty_frame_is_terminator_only() {
        assert_eq!(frame(&[]).unwrap(), [255]);
    }

    #[test]
    fn native_zone_limit_is_enforced() {
        assert!(frame(&vec![Rgb8::BLACK; MAX_LED_COUNT]).is_ok());
        assert!(frame(&vec![Rgb8::BLACK; MAX_LED_COUNT + 1]).is_err());
    }

    #[test]
    fn apply_requires_complete_serial_write() {
        let mut serial = RecordingSerial::default();
        apply_colors(&mut serial, &[Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(serial.writes, vec![vec![4, 5, 6, 255]]);

        let mut short = RecordingSerial {
            short_by: 1,
            ..RecordingSerial::default()
        };
        assert!(matches!(
            apply_colors(&mut short, &[Rgb8::new(4, 5, 6)]),
            Err(BlinkyTapeError::ShortWrite {
                expected: 4,
                actual: 3
            })
        ));
    }

    #[test]
    fn metadata_preserves_native_shape() {
        let description = description(3);
        assert_eq!(description.name, "BlinkyTape");
        assert_eq!(description.vendor, "Blinkinlabs");
        assert_eq!(description.modes.len(), 1);
        assert_eq!(description.modes[0].value, 0);
        assert_eq!(description.zone_names, ["Addressable RGB Header"]);
        assert_eq!(description.led_names.len(), 3);
        assert_eq!(description.led_names[2], "Addressable RGB Header, LED 2");
    }
}
