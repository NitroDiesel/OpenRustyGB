#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::InterruptOut;

pub const VENDOR_ID: u16 = 0x0471;
pub const PRODUCT_ID: u16 = 0x083F;
pub const ENDPOINT_OUT: u8 = 0x02;
pub const PACKET_LEN: usize = 6;
pub const LED_COUNT: usize = 5;
pub const LED_IDS: [u8; LED_COUNT] = [0x0B, 0x1B, 0x2B, 0x3B, 0x4B];
pub const PACKET_HEADER: u8 = 0xA1;
pub const SET_COLOR: u8 = 0x03;
pub const PACKET_DELAY: Duration = Duration::from_millis(2);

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
                write!(formatter, "Philips amBX USB transport failed: {error}")
            }
            Self::ShortWrite { expected, actual } => {
                write!(
                    formatter,
                    "short amBX write: expected {expected}, got {actual}"
                )
            }
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "Philips amBX requires {LED_COUNT} colors, got {count}"
                )
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

#[must_use]
pub const fn color_packet(led: u8, color: Rgb8) -> [u8; PACKET_LEN] {
    [PACKET_HEADER, led, SET_COLOR, color.r, color.g, color.b]
}

/// Sends the native per-light interrupt packets in Left, Right, Wall Left, Wall Center, Wall Right order.
///
/// The one-shot caller must not append the native process-exit blackout. `OpenRGB` sends that blackout
/// from the controller destructor because it keeps the device open. Doing it here would erase the write
/// as soon as the command process exits.
///
/// # Errors
///
/// Returns a color-count error, a transport error, or a short write.
pub fn apply_colors<W: InterruptOut>(io: &mut W, colors: &[Rgb8]) -> Result<(), Error<W::Error>> {
    if colors.len() != LED_COUNT {
        return Err(Error::ColorCount(colors.len()));
    }
    for (led, color) in LED_IDS.into_iter().zip(colors.iter().copied()) {
        let packet = color_packet(led, color);
        let written = io
            .write_interrupt(ENDPOINT_OUT, &packet)
            .map_err(Error::Transport)?;
        if written != PACKET_LEN {
            return Err(Error::ShortWrite {
                expected: PACKET_LEN,
                actual: written,
            });
        }
        thread::sleep(PACKET_DELAY);
    }
    Ok(())
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "Philips amBX".into(),
        vendor: "Philips".into(),
        description: "Philips amBX Gaming Device".into(),
        device_type: DeviceType::Accessory,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Side Lights".into(), "Wallwasher".into()],
        led_names: vec![
            "Left".into(),
            "Right".into(),
            "Wall Left".into(),
            "Wall Center".into(),
            "Wall Right".into(),
        ],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Recorder {
        packets: Vec<(u8, Vec<u8>)>,
        short: bool,
    }

    impl InterruptOut for Recorder {
        type Error = std::io::Error;

        fn write_interrupt(&mut self, endpoint: u8, data: &[u8]) -> Result<usize, Self::Error> {
            self.packets.push((endpoint, data.to_vec()));
            Ok(if self.short { 1 } else { data.len() })
        }
    }

    #[test]
    fn packet_matches_native_layout() {
        let packet = color_packet(LED_IDS[0], Rgb8::new(1, 2, 3));
        assert_eq!(packet, [0xA1, 0x0B, 0x03, 1, 2, 3]);
    }

    #[test]
    fn apply_writes_five_lights_in_native_order() {
        let colors = [
            Rgb8::new(1, 0, 0),
            Rgb8::new(0, 1, 0),
            Rgb8::new(0, 0, 1),
            Rgb8::new(2, 2, 2),
            Rgb8::new(3, 3, 3),
        ];
        let mut recorder = Recorder {
            packets: Vec::new(),
            short: false,
        };
        apply_colors(&mut recorder, &colors).unwrap();
        assert_eq!(recorder.packets.len(), 5);
        for (index, (endpoint, packet)) in recorder.packets.iter().enumerate() {
            assert_eq!(*endpoint, ENDPOINT_OUT);
            assert_eq!(packet[0], PACKET_HEADER);
            assert_eq!(packet[1], LED_IDS[index]);
            assert_eq!(packet[2], SET_COLOR);
        }
    }

    #[test]
    fn apply_rejects_the_wrong_color_count_before_any_transfer() {
        let mut recorder = Recorder {
            packets: Vec::new(),
            short: false,
        };
        let error = apply_colors(&mut recorder, &[Rgb8::BLACK]).unwrap_err();
        assert!(matches!(error, Error::ColorCount(1)));
        assert!(recorder.packets.is_empty());
    }

    #[test]
    fn apply_stops_on_a_short_write() {
        let mut recorder = Recorder {
            packets: Vec::new(),
            short: true,
        };
        let error = apply_colors(&mut recorder, &[Rgb8::BLACK; 5]).unwrap_err();
        assert!(matches!(
            error,
            Error::ShortWrite {
                expected: 6,
                actual: 1
            }
        ));
        assert_eq!(recorder.packets.len(), 1);
    }
}
