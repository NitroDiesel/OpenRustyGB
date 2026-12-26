#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{BulkIo, ControlOut, DeviceReset};

pub const VENDOR_ID: u16 = 0x1B1C;
pub const PRODUCT_ID: u16 = 0x0C09;
pub const BULK_OUT: u8 = 0x02;
pub const BULK_IN: u8 = 0x82;
pub const WRITE_LEN: usize = 19;
pub const READ_LEN: usize = 32;

#[derive(Debug)]
pub enum Error<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    ColorCount(usize),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => {
                write!(formatter, "Corsair H100i v2 USB transport failed: {error}")
            }
            Self::ShortWrite { expected, actual } => {
                write!(
                    formatter,
                    "short H100i v2 write: expected {expected}, got {actual}"
                )
            }
            Self::ColorCount(count) => {
                write!(formatter, "Corsair H100i v2 requires 1 color, got {count}")
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

/// Builds the native 19-byte bulk color packet.
///
/// The native source names the middle channels backwards, but the bytes on the wire are R, G, B.
/// A zero color clears the enable byte so the LEDs can actually turn off.
#[must_use]
pub fn color_packet(color: Rgb8) -> [u8; WRITE_LEN] {
    let enable = u8::from(color != Rgb8::BLACK);
    let mut packet = [0_u8; WRITE_LEN];
    packet[0] = 0x10;
    packet[1] = color.r;
    packet[2] = color.g;
    packet[3] = color.b;
    packet[5] = 0xFF;
    packet[6] = 0xFF;
    packet[7] = 0xFF;
    packet[8] = 0xFF;
    packet[9] = 0xFF;
    packet[11] = 0x0A;
    packet[12] = 0x05;
    packet[13] = enable;
    packet[18] = 0x01;
    packet
}

/// Sends the four native vendor control transfers after a device reset.
///
/// # Errors
///
/// Returns the first reset or control-transfer error.
pub fn initialize<D>(device: &mut D) -> Result<(), Error<<D as ControlOut>::Error>>
where
    D: ControlOut + DeviceReset<Error = <D as ControlOut>::Error>,
{
    device.reset_device().map_err(Error::Transport)?;
    for (request, value) in [(0_u8, 0xFFFF_u16), (2, 0x0002), (1, 0x0002), (4, 0x0002)] {
        device
            .write_control(0x40, request, value, 0)
            .map_err(Error::Transport)?;
    }
    Ok(())
}

/// Writes one Direct color and reads the 32-byte reply. Reinitializes when that reply is short.
///
/// # Errors
///
/// Returns a color-count error, a short bulk write, or a transport error.
pub fn apply_color<D>(device: &mut D, colors: &[Rgb8]) -> Result<(), Error<<D as BulkIo>::Error>>
where
    D: BulkIo
        + ControlOut<Error = <D as BulkIo>::Error>
        + DeviceReset<Error = <D as BulkIo>::Error>,
{
    let [color] = colors else {
        return Err(Error::ColorCount(colors.len()));
    };
    let packet = color_packet(*color);
    let written = device
        .write_bulk(BULK_OUT, &packet)
        .map_err(Error::Transport)?;
    if written != WRITE_LEN {
        return Err(Error::ShortWrite {
            expected: WRITE_LEN,
            actual: written,
        });
    }
    let mut reply = [0_u8; READ_LEN];
    let read = device
        .read_bulk(BULK_IN, &mut reply)
        .map_err(Error::Transport)?;
    if read != READ_LEN {
        initialize(device)?;
    }
    Ok(())
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "Corsair H100i v2".into(),
        vendor: "Corsair".into(),
        description: "Corsair H100i v2".into(),
        device_type: DeviceType::Cooler,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Pump Zone".into()],
        led_names: vec!["Pump LED".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        out: Vec<Vec<u8>>,
        controls: Vec<(u8, u8, u16)>,
        resets: u8,
        read_len: usize,
    }

    impl BulkIo for Fake {
        type Error = std::io::Error;
        fn write_bulk(&mut self, _endpoint: u8, data: &[u8]) -> Result<usize, Self::Error> {
            self.out.push(data.to_vec());
            Ok(data.len())
        }
        fn read_bulk(&mut self, _endpoint: u8, data: &mut [u8]) -> Result<usize, Self::Error> {
            Ok(self.read_len.min(data.len()))
        }
    }
    impl ControlOut for Fake {
        type Error = std::io::Error;
        fn write_control(
            &mut self,
            request_type: u8,
            request: u8,
            value: u16,
            _index: u16,
        ) -> Result<(), Self::Error> {
            self.controls.push((request_type, request, value));
            Ok(())
        }
    }
    impl DeviceReset for Fake {
        type Error = std::io::Error;
        fn reset_device(&mut self) -> Result<(), Self::Error> {
            self.resets += 1;
            Ok(())
        }
    }

    #[test]
    fn color_packet_is_rgb_and_disables_black() {
        assert_eq!(color_packet(Rgb8::new(1, 2, 3))[1..4], [1, 2, 3]);
        assert_eq!(color_packet(Rgb8::new(1, 2, 3))[13], 1);
        assert_eq!(color_packet(Rgb8::BLACK)[13], 0);
        assert_eq!(color_packet(Rgb8::new(9, 8, 7))[18], 1);
    }

    #[test]
    fn short_reply_reinitializes() {
        let mut fake = Fake {
            read_len: 0,
            ..Fake::default()
        };
        apply_color(&mut fake, &[Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(fake.resets, 1);
        assert_eq!(
            fake.controls,
            [(0x40, 0, 0xFFFF), (0x40, 2, 2), (0x40, 1, 2), (0x40, 4, 2)]
        );
    }

    #[test]
    fn full_reply_does_not_reset() {
        let mut fake = Fake {
            read_len: 32,
            ..Fake::default()
        };
        apply_color(&mut fake, &[Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(fake.resets, 0);
        assert!(fake.controls.is_empty());
    }
}
