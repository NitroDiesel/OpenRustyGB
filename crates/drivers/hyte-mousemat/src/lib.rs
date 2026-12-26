//! HYTE CNVS mousemat (`Controllers/HYTEMousematController`).
//!
//! Linux and FreeBSD send the packets with USB bulk OUT `0x01` on interface 0.
//! Windows and macOS send the same bytes over USB serial ACM at `2_000_000` baud.
//! Direct is 50 GRB colors scaled by native `72/100`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{BulkIo, SerialIo};

pub const VENDOR_ID: u16 = 0x3402;
pub const CNVS_V1_PID: u16 = 0x0B00;
pub const CNVS_V2_PID: u16 = 0x0B01;
pub const PRODUCT_IDS: [u16; 2] = [CNVS_V1_PID, CNVS_V2_PID];
pub const USB_INTERFACE: u8 = 0;
pub const ENDPOINT_OUT: u8 = 0x01;
pub const ENDPOINT_IN: u8 = 0x81;
pub const SERIAL_BAUD_RATE: u32 = 2_000_000;

pub const LED_COUNT: usize = 50;
pub const STREAM_PACKET_LEN: usize = 157;
pub const ANIMATION_PACKET_LEN: usize = 4;
pub const MAX_BRIGHTNESS: u16 = 72;
pub const DEVICE_NAME: &str = "HYTE CNVS";
pub const VENDOR_NAME: &str = "HYTE";
pub const DEVICE_DESCRIPTION: &str = "HYTE Mousemat Device";
pub const ZONE_NAME: &str = "Mousemat";

pub const MODE_DIRECT: u32 = 0;
pub const MODE_RAINBOW: u32 = 1;

#[must_use]
pub const fn matches(vendor_id: u16, product_id: u16) -> bool {
    vendor_id == VENDOR_ID && (product_id == CNVS_V1_PID || product_id == CNVS_V2_PID)
}

#[must_use]
pub fn scaled_channel(component: u8) -> u8 {
    u8::try_from((MAX_BRIGHTNESS * u16::from(component)) / 100).unwrap_or(u8::MAX)
}

#[must_use]
pub fn firmware_animation_packet(enabled: bool) -> [u8; ANIMATION_PACKET_LEN] {
    [0xFF, 0xDC, 0x05, u8::from(enabled)]
}

/// Native `StreamingCommand`: header `FF EE 02 01 00 32 00` then 50 GRB triples.
#[must_use]
pub fn streaming_packet(colors: &[Rgb8; LED_COUNT]) -> [u8; STREAM_PACKET_LEN] {
    let mut packet = [0_u8; STREAM_PACKET_LEN];
    packet[0] = 0xFF;
    packet[1] = 0xEE;
    packet[2] = 0x02;
    packet[3] = 0x01;
    packet[4] = 0x00;
    packet[5] = 0x32;
    packet[6] = 0x00;
    for (index, color) in colors.iter().enumerate() {
        let offset = 7 + index * 3;
        packet[offset] = scaled_channel(color.g);
        packet[offset + 1] = scaled_channel(color.r);
        packet[offset + 2] = scaled_channel(color.b);
    }
    packet
}

#[derive(Debug)]
pub enum Error<E> {
    ColorCount(usize),
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "HYTE CNVS requires {LED_COUNT} colors, got {count}"
                )
            }
            Self::Transport(error) => write!(formatter, "HYTE CNVS transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    formatter,
                    "short HYTE CNVS write: expected {expected}, got {actual}"
                )
            }
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(error) => Some(error),
            Self::ColorCount(_) | Self::ShortWrite { .. } => None,
        }
    }
}

fn colors_array(colors: &[Rgb8]) -> Result<[Rgb8; LED_COUNT], usize> {
    let slice: &[Rgb8; LED_COUNT] = colors.try_into().map_err(|_| colors.len())?;
    Ok(*slice)
}

/// Native Direct: `FirmwareAnimationControl(false)` then `StreamingCommand`.
///
/// # Errors
///
/// Returns a color-count error before any write, a transport error, or a short write.
pub fn apply_direct<W: BulkIo>(io: &mut W, colors: &[Rgb8]) -> Result<(), Error<W::Error>> {
    let colors = colors_array(colors).map_err(Error::ColorCount)?;
    write_bulk(io, &firmware_animation_packet(false))?;
    write_bulk(io, &streaming_packet(&colors))?;
    Ok(())
}

/// Windows/macOS ACM path: same packets as USB bulk.
///
/// # Errors
///
/// Returns a color-count error before any write, a transport error, or a short write.
pub fn apply_direct_serial<W: SerialIo>(
    io: &mut W,
    colors: &[Rgb8],
) -> Result<(), Error<W::Error>> {
    let colors = colors_array(colors).map_err(Error::ColorCount)?;
    write_serial(io, &firmware_animation_packet(false))?;
    write_serial(io, &streaming_packet(&colors))?;
    Ok(())
}

fn write_bulk<W: BulkIo>(io: &mut W, packet: &[u8]) -> Result<(), Error<W::Error>> {
    let written = io
        .write_bulk(ENDPOINT_OUT, packet)
        .map_err(Error::Transport)?;
    if written != packet.len() {
        return Err(Error::ShortWrite {
            expected: packet.len(),
            actual: written,
        });
    }
    Ok(())
}

fn write_serial<W: SerialIo>(io: &mut W, packet: &[u8]) -> Result<(), Error<W::Error>> {
    let written = io.write_serial(packet).map_err(Error::Transport)?;
    if written != packet.len() {
        return Err(Error::ShortWrite {
            expected: packet.len(),
            actual: written,
        });
    }
    Ok(())
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: DEVICE_NAME.into(),
        vendor: VENDOR_NAME.into(),
        description: DEVICE_DESCRIPTION.into(),
        device_type: DeviceType::MouseMat,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: MODE_DIRECT,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec![ZONE_NAME.into()],
        led_names: (0..LED_COUNT)
            .map(|index| format!("Mousemat LED {index}"))
            .collect(),
        capabilities: ControllerCapabilities::PER_LED_COLOR,
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;

    use super::*;

    struct BulkCapture {
        writes: Vec<(u8, Vec<u8>)>,
    }

    impl BulkIo for BulkCapture {
        type Error = Infallible;

        fn write_bulk(&mut self, endpoint: u8, data: &[u8]) -> Result<usize, Self::Error> {
            self.writes.push((endpoint, data.to_vec()));
            Ok(data.len())
        }

        fn read_bulk(&mut self, _endpoint: u8, _data: &mut [u8]) -> Result<usize, Self::Error> {
            Ok(0)
        }
    }

    struct SerialCapture {
        writes: Vec<Vec<u8>>,
    }

    impl SerialIo for SerialCapture {
        type Error = Infallible;

        fn write_serial(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
            self.writes.push(bytes.to_vec());
            Ok(bytes.len())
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
    fn matcher_accepts_both_cnvs_pids_only() {
        assert!(matches(VENDOR_ID, CNVS_V1_PID));
        assert!(matches(VENDOR_ID, CNVS_V2_PID));
        assert!(!matches(VENDOR_ID, 0x0B02));
        assert!(!matches(0x1B1C, CNVS_V1_PID));
    }

    #[test]
    fn firmware_animation_matches_native_four_bytes() {
        assert_eq!(firmware_animation_packet(false), [0xFF, 0xDC, 0x05, 0]);
        assert_eq!(firmware_animation_packet(true), [0xFF, 0xDC, 0x05, 1]);
    }

    #[test]
    fn streaming_header_and_grb_scaling_match_native() {
        let mut colors = [Rgb8::BLACK; LED_COUNT];
        colors[0] = Rgb8::new(255, 100, 50);
        colors[49] = Rgb8::new(10, 20, 30);
        let packet = streaming_packet(&colors);
        assert_eq!(packet.len(), 157);
        assert_eq!(&packet[..7], &[0xFF, 0xEE, 0x02, 0x01, 0x00, 0x32, 0x00]);
        assert_eq!(packet[7], scaled_channel(100));
        assert_eq!(packet[8], scaled_channel(255));
        assert_eq!(packet[9], scaled_channel(50));
        assert_eq!(scaled_channel(255), 183);
        assert_eq!(packet[7 + 49 * 3], scaled_channel(20));
        assert_eq!(packet[8 + 49 * 3], scaled_channel(10));
        assert_eq!(packet[9 + 49 * 3], scaled_channel(30));
        assert!(packet[10..7 + 49 * 3].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn apply_direct_sends_animation_off_then_stream_on_bulk_out_01() {
        let colors = [Rgb8::new(1, 2, 3); LED_COUNT];
        let mut io = BulkCapture { writes: Vec::new() };
        apply_direct(&mut io, &colors).unwrap();
        assert_eq!(io.writes.len(), 2);
        assert_eq!(
            io.writes[0],
            (ENDPOINT_OUT, firmware_animation_packet(false).to_vec())
        );
        assert_eq!(
            io.writes[1],
            (ENDPOINT_OUT, streaming_packet(&colors).to_vec())
        );
    }

    #[test]
    fn apply_direct_serial_sends_the_same_bytes() {
        let colors = [Rgb8::new(4, 5, 6); LED_COUNT];
        let mut io = SerialCapture { writes: Vec::new() };
        apply_direct_serial(&mut io, &colors).unwrap();
        assert_eq!(io.writes[0], firmware_animation_packet(false));
        assert_eq!(io.writes[1], streaming_packet(&colors));
    }

    #[test]
    fn apply_direct_rejects_wrong_color_count_before_io() {
        let mut io = BulkCapture { writes: Vec::new() };
        let error = apply_direct(&mut io, &[Rgb8::BLACK]).unwrap_err();
        assert!(matches!(error, Error::ColorCount(1)));
        assert!(io.writes.is_empty());
    }

    #[test]
    fn description_is_direct_only_with_50_named_leds() {
        let desc = description();
        assert_eq!(desc.name, DEVICE_NAME);
        assert_eq!(desc.vendor, VENDOR_NAME);
        assert_eq!(desc.device_type, DeviceType::MouseMat);
        assert_eq!(desc.modes.len(), 1);
        assert_eq!(desc.modes[0].value, MODE_DIRECT);
        assert_eq!(desc.led_names.len(), 50);
        assert_eq!(desc.led_names[0], "Mousemat LED 0");
        assert_eq!(desc.led_names[49], "Mousemat LED 49");
        assert!(
            desc.capabilities
                .contains(ControllerCapabilities::PER_LED_COLOR)
        );
    }
}
