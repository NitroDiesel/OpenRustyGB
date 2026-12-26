#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, write_exact,
};

pub const VENDOR_ID: u16 = 0x041E;
pub const PRODUCT_ID: u16 = 0x3256;
pub const INTERFACE_NUMBER: i32 = 4;
pub const REPORT_LEN: usize = 64;
pub const BRIGHTNESS_MIN: u8 = 0;
pub const BRIGHTNESS_MAX: u8 = 0xFF;

pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: PRODUCT_ID,
    interface_number: Some(INTERFACE_NUMBER),
    usage_page: None,
    usage: None,
};

#[derive(Debug)]
pub enum Error<E> {
    Transport(openrustygb_driver_api::ExactWriteError<E>),
    ColorCount(usize),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(
                formatter,
                "Creative SoundBlasterX G6 HID write failed: {error}"
            ),
            Self::ColorCount(count) => {
                write!(formatter, "SoundBlasterX G6 requires 1 color, got {count}")
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn enable_report() -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x5A;
    bytes[2] = 0x3A;
    bytes[3] = 0x02;
    bytes[4] = 0x06;
    bytes[5] = 0x01;
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn prepare_report() -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x5A;
    bytes[2] = 0x3A;
    bytes[3] = 0x06;
    bytes[4] = 0x04;
    bytes[6] = 0x03;
    bytes[7] = 0x01;
    bytes[9] = 0x01;
    OutputReport::from_array(bytes)
}

/// Native `SetLedColor` payload. Wire order is brightness, blue, green, red.
#[must_use]
pub fn color_report(color: Rgb8, brightness: u8) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x5A;
    bytes[2] = 0x3A;
    bytes[3] = 0x09;
    bytes[4] = 0x0A;
    bytes[6] = 0x03;
    bytes[7] = 0x01;
    bytes[8] = 0x01;
    bytes[9] = brightness;
    bytes[10] = color.b;
    bytes[11] = color.g;
    bytes[12] = color.r;
    OutputReport::from_array(bytes)
}

/// Sends the three native 64-byte writes.
///
/// # Errors
///
/// Returns a color-count error before any write, or the first short/transport write.
pub fn apply_color<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
    brightness: u8,
) -> Result<(), Error<W::Error>> {
    let [color] = colors else {
        return Err(Error::ColorCount(colors.len()));
    };
    write_exact(writer, &enable_report()).map_err(Error::Transport)?;
    write_exact(writer, &prepare_report()).map_err(Error::Transport)?;
    write_exact(writer, &color_report(*color, brightness)).map_err(Error::Transport)?;
    Ok(())
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "Creative SoundBlasterX G6".into(),
        vendor: "Creative".into(),
        description: "Creative SoundBlasterX G6 Device".into(),
        device_type: DeviceType::Headset,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: Some(BrightnessRange {
                min: BRIGHTNESS_MIN,
                max: BRIGHTNESS_MAX,
                current: BRIGHTNESS_MAX,
            }),
        }],
        zone_names: vec!["Logo".into()],
        led_names: vec!["Logo".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

/// Creative Sound Blaster AE-5 Windows HD-Audio IOCTL payload (`AE5_LED_Command`).
pub const AE5_PCI_VENDOR_ID: u16 = 0x1102;
pub const AE5_PCI_DEVICE_ID: u16 = 0x0012;
pub const AE5_PACKET_LEN: usize = 1044;
pub const AE5_INTERNAL_LED_COUNT: usize = 5;
pub const AE5_EXTERNAL_LED_COUNT_MAX: usize = 100;
pub const AE5_INTERNAL_CMD: u8 = 0x03;
pub const AE5_EXTERNAL_CMD: u8 = 0x02;
pub const AE5_IOCTL: u32 = 0x7777_2400;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ae5ColorCount {
    pub actual: usize,
}

impl fmt::Display for Ae5ColorCount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "SoundBlaster AE-5 Direct requires {}..={} colors, got {}",
            AE5_INTERNAL_LED_COUNT,
            AE5_INTERNAL_LED_COUNT + AE5_EXTERNAL_LED_COUNT_MAX,
            self.actual
        )
    }
}

impl std::error::Error for Ae5ColorCount {}

fn ae5_command(command: u8, colors: &[Rgb8]) -> [u8; AE5_PACKET_LEN] {
    let mut bytes = [0_u8; AE5_PACKET_LEN];
    bytes[0] = command;
    bytes[12] = u8::try_from(colors.len()).unwrap_or(0);
    let data_length = u16::try_from(colors.len() * 4).unwrap_or(0);
    bytes[16..18].copy_from_slice(&data_length.to_le_bytes());
    for (index, color) in colors.iter().enumerate() {
        let offset = 20 + index * 4;
        if command == AE5_EXTERNAL_CMD {
            bytes[offset] = color.b;
            bytes[offset + 1] = color.r;
            bytes[offset + 2] = color.g;
        } else {
            bytes[offset] = color.r;
            bytes[offset + 1] = color.g;
            bytes[offset + 2] = color.b;
            bytes[offset + 3] = 0xFF;
        }
    }
    bytes
}

/// Native internal APA102 packet (`command 0x03`, RGB + alpha `0xFF`).
#[must_use]
pub fn ae5_internal_report(colors: &[Rgb8; AE5_INTERNAL_LED_COUNT]) -> [u8; AE5_PACKET_LEN] {
    ae5_command(AE5_INTERNAL_CMD, colors)
}

/// Native external WS2812 packet (`command 0x02`, BRG + alpha `0x00`).
#[must_use]
pub fn ae5_external_report(colors: &[Rgb8]) -> [u8; AE5_PACKET_LEN] {
    ae5_command(AE5_EXTERNAL_CMD, colors)
}

/// Native `SetLEDColors`: internal packet twice, then external when extra LEDs exist.
///
/// # Errors
///
/// Returns [`Ae5ColorCount`] when `colors` is outside 5..=105.
pub fn ae5_direct_packets(colors: &[Rgb8]) -> Result<Vec<[u8; AE5_PACKET_LEN]>, Ae5ColorCount> {
    if !(AE5_INTERNAL_LED_COUNT..=AE5_INTERNAL_LED_COUNT + AE5_EXTERNAL_LED_COUNT_MAX)
        .contains(&colors.len())
    {
        return Err(Ae5ColorCount {
            actual: colors.len(),
        });
    }
    let mut internal = [Rgb8 { r: 0, g: 0, b: 0 }; AE5_INTERNAL_LED_COUNT];
    internal.copy_from_slice(&colors[..AE5_INTERNAL_LED_COUNT]);
    let internal_packet = ae5_internal_report(&internal);
    let mut packets = vec![internal_packet, internal_packet];
    if colors.len() > AE5_INTERNAL_LED_COUNT {
        packets.push(ae5_external_report(&colors[AE5_INTERNAL_LED_COUNT..]));
    }
    Ok(packets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_match_native_layout() {
        let enable = enable_report();
        assert_eq!(&enable.as_bytes()[1..=5], &[0x5A, 0x3A, 0x02, 0x06, 0x01]);
        let prepare = prepare_report();
        assert_eq!(&prepare.as_bytes()[1..=4], &[0x5A, 0x3A, 0x06, 0x04]);
        assert_eq!(prepare.as_bytes()[6], 0x03);
        assert_eq!(prepare.as_bytes()[7], 0x01);
        assert_eq!(prepare.as_bytes()[9], 0x01);
        let color = color_report(Rgb8::new(1, 2, 3), 0xAA);
        assert_eq!(&color.as_bytes()[1..=4], &[0x5A, 0x3A, 0x09, 0x0A]);
        assert_eq!(&color.as_bytes()[9..=12], &[0xAA, 3, 2, 1]);
    }

    #[test]
    fn apply_rejects_the_wrong_color_count_before_any_write() {
        struct Closed;
        impl OutputWriter<REPORT_LEN> for Closed {
            type Error = std::io::Error;
            fn write_output(
                &mut self,
                _report: &OutputReport<REPORT_LEN>,
            ) -> Result<usize, Self::Error> {
                panic!("must not write")
            }
        }
        let error = apply_color(&mut Closed, &[], 1).unwrap_err();
        assert!(matches!(error, Error::ColorCount(0)));
    }

    #[test]
    fn ae5_internal_packet_is_rgba_with_alpha_ff() {
        let colors = [
            Rgb8::new(1, 2, 3),
            Rgb8::new(4, 5, 6),
            Rgb8::new(7, 8, 9),
            Rgb8::new(10, 11, 12),
            Rgb8::new(13, 14, 15),
        ];
        let packet = ae5_internal_report(&colors);
        assert_eq!(packet.len(), AE5_PACKET_LEN);
        assert_eq!(packet[0], AE5_INTERNAL_CMD);
        assert_eq!(packet[12], 5);
        assert_eq!(&packet[16..18], &20u16.to_le_bytes());
        assert_eq!(&packet[20..24], &[1, 2, 3, 0xFF]);
        assert_eq!(&packet[36..40], &[13, 14, 15, 0xFF]);
    }

    #[test]
    fn ae5_external_packet_is_brg_with_alpha_00() {
        let colors = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)];
        let packet = ae5_external_report(&colors);
        assert_eq!(packet[0], AE5_EXTERNAL_CMD);
        assert_eq!(packet[12], 2);
        assert_eq!(&packet[16..18], &8u16.to_le_bytes());
        assert_eq!(&packet[20..24], &[3, 1, 2, 0]);
        assert_eq!(&packet[24..28], &[6, 4, 5, 0]);
    }

    #[test]
    fn ae5_direct_sends_internal_twice_then_optional_external() {
        let five = [Rgb8::new(1, 0, 0); 5];
        let packets = ae5_direct_packets(&five).unwrap();
        assert_eq!(packets.len(), 2);
        assert_eq!(packets[0], packets[1]);
        assert_eq!(packets[0][0], AE5_INTERNAL_CMD);
        let mut six = five.to_vec();
        six.push(Rgb8::new(9, 8, 7));
        let with_ext = ae5_direct_packets(&six).unwrap();
        assert_eq!(with_ext.len(), 3);
        assert_eq!(with_ext[2][0], AE5_EXTERNAL_CMD);
        assert_eq!(&with_ext[2][20..24], &[7, 9, 8, 0]);
        assert!(ae5_direct_packets(&[]).is_err());
        assert!(ae5_direct_packets(&[Rgb8::new(1, 0, 0); 4]).is_err());
        assert!(ae5_direct_packets(&[Rgb8::new(1, 0, 0); 106]).is_err());
    }
}
