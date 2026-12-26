#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::SerialIo;

pub const USB_VENDOR_ID: u16 = 0x04D8;
pub const USB_PRODUCT_ID: u16 = 0x00DF;
pub const BAUD_RATE: u32 = 256_000;
pub const CHANNEL_COUNT: usize = 2;
pub const MAX_LEDS_PER_CHANNEL: usize = 40;
pub const PACKET_LEN: usize = 125;
pub const TOPOLOGY_RESPONSE_LEN: usize = 5;
pub const TOPOLOGY_DELAY: Duration = Duration::from_millis(50);
pub const PACKET_DELAY: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Mode {
    Fixed = 0x00,
    Fading = 0x01,
    Spectrum = 0x02,
    Marquee = 0x03,
    CoverMarquee = 0x04,
    Alternating = 0x05,
    Pulsing = 0x06,
    Breathing = 0x07,
    Alert = 0x08,
    Candlelight = 0x09,
    Wings = 0x0C,
    Wave = 0x0D,
    Direct = 0x0E,
}

impl Mode {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fixed => "Fixed",
            Self::Fading => "Fading",
            Self::Spectrum => "Rainbow Wave",
            Self::Marquee => "Marquee",
            Self::CoverMarquee => "Cover Marquee",
            Self::Alternating => "Alternating",
            Self::Pulsing => "Pulsing",
            Self::Breathing => "Breathing",
            Self::Alert => "Alert",
            Self::Candlelight => "Candlelight",
            Self::Wings => "Wings",
            Self::Wave => "Wave",
            Self::Direct => "Direct",
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum HuePlusError<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    ShortRead { expected: usize, actual: usize },
    InvalidChannel(usize),
    TooManyColors(usize),
    Speed(u8),
}

impl<E: fmt::Display> fmt::Display for HuePlusError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "serial transport failed: {error}"),
            Self::ShortWrite { expected, actual } => write!(
                f,
                "short serial write: expected {expected} bytes, wrote {actual}"
            ),
            Self::ShortRead { expected, actual } => write!(
                f,
                "short serial read: expected {expected} bytes, read {actual}"
            ),
            Self::InvalidChannel(channel) => write!(f, "invalid NZXT Hue+ channel {channel}"),
            Self::TooManyColors(count) => {
                write!(f, "NZXT Hue+ supports at most 40 colors, got {count}")
            }
            Self::Speed(speed) => write!(f, "NZXT Hue+ speed must be 0..=4, got {speed}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for HuePlusError<E> {}

fn write_exact<T: SerialIo>(io: &mut T, bytes: &[u8]) -> Result<(), HuePlusError<T::Error>> {
    let actual = io.write_serial(bytes).map_err(HuePlusError::Transport)?;
    if actual != bytes.len() {
        return Err(HuePlusError::ShortWrite {
            expected: bytes.len(),
            actual,
        });
    }
    Ok(())
}

/// Queries the native channel topology using the two-byte `0x8D` request.
///
/// # Errors
/// Returns invalid-channel, serial transport, short-write, or short-read errors.
pub fn query_channel_leds<T: SerialIo>(
    io: &mut T,
    channel: usize,
) -> Result<usize, HuePlusError<T::Error>> {
    if channel >= CHANNEL_COUNT {
        return Err(HuePlusError::InvalidChannel(channel));
    }
    let native_channel =
        u8::try_from(channel + 1).map_err(|_| HuePlusError::InvalidChannel(channel))?;
    io.clear_serial_input().map_err(HuePlusError::Transport)?;
    write_exact(io, &[0x8D, native_channel])?;
    std::thread::sleep(TOPOLOGY_DELAY);
    let mut response = [0u8; TOPOLOGY_RESPONSE_LEN];
    let actual = io
        .read_serial(&mut response)
        .map_err(HuePlusError::Transport)?;
    if actual != response.len() {
        return Err(HuePlusError::ShortRead {
            expected: response.len(),
            actual,
        });
    }
    let leds = if response[3] == 0x01 {
        usize::from(response[4]) * 8
    } else {
        usize::from(response[4]) * 10
    };
    Ok(leds.min(MAX_LEDS_PER_CHANNEL))
}

/// Serializes one native 125-byte Hue+ lighting packet.
///
/// # Errors
/// Rejects an invalid channel, more than 40 colors, or speed outside `0..=4`.
pub fn packet(
    channel: usize,
    mode: Mode,
    speed: u8,
    direction_left: bool,
    color_index: u8,
    colors: &[Rgb8],
) -> Result<[u8; PACKET_LEN], HuePlusError<std::convert::Infallible>> {
    if channel >= CHANNEL_COUNT {
        return Err(HuePlusError::InvalidChannel(channel));
    }
    if colors.len() > MAX_LEDS_PER_CHANNEL {
        return Err(HuePlusError::TooManyColors(colors.len()));
    }
    if speed > 4 {
        return Err(HuePlusError::Speed(speed));
    }
    let mut bytes = [0u8; PACKET_LEN];
    bytes[0] = 0x4B;
    bytes[1] = u8::try_from(channel + 1).map_err(|_| HuePlusError::InvalidChannel(channel))?;
    bytes[2] = mode as u8;
    bytes[3] = if direction_left { 1 << 4 } else { 0 };
    bytes[4] = (color_index << 5) | speed;
    for (index, color) in colors.iter().enumerate() {
        let offset = 5 + index * 3;
        bytes[offset] = color.g;
        bytes[offset + 1] = color.r;
        bytes[offset + 2] = color.b;
    }
    Ok(bytes)
}

/// Applies one complete native Direct packet for a channel.
///
/// # Errors
/// Returns packet validation, serial transport, or short-write errors.
pub fn apply_direct<T: SerialIo>(
    io: &mut T,
    channel: usize,
    colors: &[Rgb8],
) -> Result<(), HuePlusError<T::Error>> {
    let bytes =
        packet(channel, Mode::Direct, 0, false, 0, colors).map_err(|error| match error {
            HuePlusError::InvalidChannel(value) => HuePlusError::InvalidChannel(value),
            HuePlusError::TooManyColors(value) => HuePlusError::TooManyColors(value),
            HuePlusError::Speed(value) => HuePlusError::Speed(value),
            _ => unreachable!("packet construction is otherwise infallible"),
        })?;
    write_exact(io, &bytes)?;
    std::thread::sleep(PACKET_DELAY);
    Ok(())
}

/// Applies one native effect transaction, including indexed-color packet expansion.
///
/// # Errors
/// Returns packet validation, serial transport, or short-write errors.
pub fn apply_effect<T: SerialIo>(
    io: &mut T,
    channel: usize,
    mode: Mode,
    speed: u8,
    direction_left: bool,
    colors: &[Rgb8],
) -> Result<(), HuePlusError<T::Error>> {
    if colors.len() <= 8 {
        if colors.is_empty() {
            let bytes =
                packet(channel, mode, speed, direction_left, 0, &[]).map_err(map_infallible)?;
            write_exact(io, &bytes)?;
            std::thread::sleep(PACKET_DELAY);
            return Ok(());
        }
        for (index, color) in colors.iter().enumerate() {
            let repeated = [*color; MAX_LEDS_PER_CHANNEL];
            let color_index =
                u8::try_from(index).map_err(|_| HuePlusError::TooManyColors(colors.len()))?;
            let bytes = packet(channel, mode, speed, direction_left, color_index, &repeated)
                .map_err(map_infallible)?;
            write_exact(io, &bytes)?;
            std::thread::sleep(PACKET_DELAY);
        }
    } else {
        let bytes =
            packet(channel, mode, speed, direction_left, 0, colors).map_err(map_infallible)?;
        write_exact(io, &bytes)?;
        std::thread::sleep(PACKET_DELAY);
    }
    Ok(())
}

#[allow(clippy::needless_pass_by_value)]
fn map_infallible<E>(error: HuePlusError<std::convert::Infallible>) -> HuePlusError<E> {
    match error {
        HuePlusError::InvalidChannel(value) => HuePlusError::InvalidChannel(value),
        HuePlusError::TooManyColors(value) => HuePlusError::TooManyColors(value),
        HuePlusError::Speed(value) => HuePlusError::Speed(value),
        HuePlusError::Transport(value) => match value {},
        HuePlusError::ShortWrite { .. } | HuePlusError::ShortRead { .. } => {
            unreachable!("packet construction cannot perform I/O")
        }
    }
}

#[must_use]
pub fn description(channel_leds: [usize; CHANNEL_COUNT]) -> ControllerDescription {
    let mut zone_names = Vec::with_capacity(CHANNEL_COUNT);
    let mut led_names = Vec::new();
    for (channel, count) in channel_leds.into_iter().enumerate() {
        let zone = format!("NZXT Hue+ RGB Header {}", channel + 1);
        zone_names.push(zone.clone());
        led_names.extend((1..=count).map(|led| format!("{zone}, LED {led}")));
    }
    ControllerDescription {
        name: "NZXT Hue+".into(),
        vendor: "NZXT".into(),
        description: "NZXT Hue+ Device".into(),
        device_type: DeviceType::LedStrip,
        modes: [
            Mode::Direct,
            Mode::Fading,
            Mode::Spectrum,
            Mode::Marquee,
            Mode::CoverMarquee,
            Mode::Alternating,
            Mode::Pulsing,
            Mode::Breathing,
            Mode::Alert,
            Mode::Candlelight,
            Mode::Wings,
            Mode::Wave,
        ]
        .into_iter()
        .map(|mode| ModeDescription {
            name: mode.name().into(),
            value: mode as u32,
            color_mode: if mode == Mode::Direct || mode == Mode::Wave {
                ModeColorMode::PerLed
            } else if matches!(mode, Mode::Spectrum | Mode::Alert) {
                ModeColorMode::None
            } else {
                ModeColorMode::ModeSpecific
            },
            speed: None,
            brightness: None,
        })
        .collect(),
        zone_names,
        led_names,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[derive(Debug, Default)]
    struct FakeSerial {
        writes: Vec<Vec<u8>>,
        response: Vec<u8>,
        clears: usize,
    }

    impl SerialIo for FakeSerial {
        type Error = io::Error;

        fn write_serial(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
            self.writes.push(bytes.to_vec());
            Ok(bytes.len())
        }

        fn read_serial(&mut self, bytes: &mut [u8]) -> Result<usize, Self::Error> {
            let count = self.response.len().min(bytes.len());
            bytes[..count].copy_from_slice(&self.response[..count]);
            Ok(count)
        }

        fn clear_serial_input(&mut self) -> Result<(), Self::Error> {
            self.clears += 1;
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
    fn topology_queries_match_native_two_byte_request_and_scaling() {
        let mut io = FakeSerial {
            response: vec![0, 0, 0, 1, 3],
            ..Default::default()
        };
        assert_eq!(query_channel_leds(&mut io, 0).unwrap(), 24);
        assert_eq!(io.writes, vec![vec![0x8D, 0x01]]);
        io.response = vec![0, 0, 0, 0, 4];
        assert_eq!(query_channel_leds(&mut io, 1).unwrap(), 40);
        assert_eq!(io.writes[1], vec![0x8D, 0x02]);
    }

    #[test]
    fn direct_packet_is_125_bytes_and_grb_ordered() {
        let bytes = packet(0, Mode::Direct, 0, false, 0, &[Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(bytes.len(), 125);
        assert_eq!(&bytes[..8], &[0x4B, 1, 0x0E, 0, 0, 2, 1, 3]);
    }

    #[test]
    fn direction_and_index_share_native_option_bytes() {
        let bytes = packet(1, Mode::Marquee, 4, true, 3, &[]).unwrap();
        assert_eq!(&bytes[..5], &[0x4B, 2, 0x03, 0x10, 0x64]);
    }

    #[test]
    fn indexed_effect_repeats_each_color_across_40_pixels() {
        let mut io = FakeSerial::default();
        apply_effect(
            &mut io,
            0,
            Mode::Fading,
            2,
            false,
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        )
        .unwrap();
        assert_eq!(io.writes.len(), 2);
        assert_eq!(&io.writes[0][5..11], &[2, 1, 3, 2, 1, 3]);
        assert_eq!(io.writes[1][4], 0x22);
    }

    #[test]
    fn model_preserves_two_dynamic_zones_and_mode_set() {
        let info = description([8, 20]);
        assert_eq!(
            info.zone_names,
            ["NZXT Hue+ RGB Header 1", "NZXT Hue+ RGB Header 2"]
        );
        assert_eq!(info.led_names.len(), 28);
        assert_eq!(info.modes.len(), 12);
        assert_eq!(PACKET_DELAY, Duration::from_millis(5));
        assert_eq!(TOPOLOGY_DELAY, Duration::from_millis(50));
    }
}
