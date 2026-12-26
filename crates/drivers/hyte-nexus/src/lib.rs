#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::SerialIo;

pub const USB_VENDOR_ID: u16 = 0x3402;
pub const Q60_PRODUCT_ID: u16 = 0x0400;
pub const NP50_PRODUCT_ID: u16 = 0x0901;
pub const BAUD_RATE: u32 = 2_000_000;
pub const QUERY_DELAY: Duration = Duration::from_millis(50);
pub const KEEPALIVE_CHECK_PERIOD: Duration = Duration::from_secs(1);
pub const KEEPALIVE_IDLE_THRESHOLD: Duration = Duration::from_millis(2500);
pub const MAX_STREAM_LEN: usize = 750;
pub const MAX_STREAM_LEDS: usize = (MAX_STREAM_LEN - 7) / 3;
pub const Q60_MATRIX: [[u32; 5]; 9] = [
    [33, 32, u32::MAX, 17, 0],
    [34, 31, u32::MAX, 16, 1],
    [35, 30, u32::MAX, 15, 2],
    [36, 29, 18, 14, 3],
    [37, 28, 19, 13, 4],
    [38, 27, 20, 12, 5],
    [39, 26, 21, 11, 6],
    [40, 25, 22, 10, 7],
    [41, 24, 23, 9, 8],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Q60,
    Np50,
}

impl Model {
    #[must_use]
    pub const fn product_id(self) -> u16 {
        match self {
            Self::Q60 => Q60_PRODUCT_ID,
            Self::Np50 => NP50_PRODUCT_ID,
        }
    }
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Q60 => "HYTE THICC Q60",
            Self::Np50 => "HYTE Nexus Portal NP50",
        }
    }
    #[must_use]
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Q60 => 4,
            Self::Np50 => 3,
        }
    }
    #[must_use]
    pub const fn is_nexus_channel(self, channel: usize) -> bool {
        match self {
            Self::Q60 => channel < 2,
            Self::Np50 => channel < 3,
        }
    }
    #[must_use]
    pub const fn fixed_leds(self, channel: usize) -> usize {
        match (self, channel) {
            (Self::Q60, 2) => 42,
            (Self::Q60, 3) => 4,
            (Self::Np50, 0) => 6,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AttachedDevice {
    pub device_type: u8,
    pub hardware_version: u8,
    pub led_count: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelInfo {
    pub devices: Vec<AttachedDevice>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FirmwareVersion {
    pub major: u8,
    pub minor: u8,
    pub patch: u8,
    pub hardware: u8,
}

impl fmt::Display for FirmwareVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "FW: {}.{}.{}, HW: {}",
            self.major, self.minor, self.patch, self.hardware
        )
    }
}

#[derive(Debug)]
pub enum NexusError<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    ShortRead { expected: usize, actual: usize },
    InvalidChannel(usize),
    TooManyLeds(usize),
}
impl<E: fmt::Display> fmt::Display for NexusError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "serial transport failed: {e}"),
            Self::ShortWrite { expected, actual } => {
                write!(f, "short serial write: expected {expected}, wrote {actual}")
            }
            Self::ShortRead { expected, actual } => {
                write!(f, "short serial read: expected {expected}, read {actual}")
            }
            Self::InvalidChannel(c) => write!(f, "invalid HYTE Nexus channel {c}"),
            Self::TooManyLeds(c) => write!(
                f,
                "HYTE Nexus stream supports at most {MAX_STREAM_LEDS} LEDs, got {c}"
            ),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for NexusError<E> {}

fn write_exact<T: SerialIo>(io: &mut T, bytes: &[u8]) -> Result<(), NexusError<T::Error>> {
    let actual = io.write_serial(bytes).map_err(NexusError::Transport)?;
    if actual != bytes.len() {
        return Err(NexusError::ShortWrite {
            expected: bytes.len(),
            actual,
        });
    }
    Ok(())
}

fn query<T: SerialIo, const N: usize>(
    io: &mut T,
    request: &[u8],
    response: &mut [u8; N],
) -> Result<(), NexusError<T::Error>> {
    write_exact(io, request)?;
    std::thread::sleep(QUERY_DELAY);
    let actual = io.read_serial(response).map_err(NexusError::Transport)?;
    if actual != N {
        return Err(NexusError::ShortRead {
            expected: N,
            actual,
        });
    }
    io.clear_serial_input().map_err(NexusError::Transport)
}

/// Reads the native seven-byte firmware response.
/// # Errors
/// Returns transport or short-transfer failures.
pub fn read_firmware<T: SerialIo>(io: &mut T) -> Result<FirmwareVersion, NexusError<T::Error>> {
    let mut response = [0; 7];
    query(io, &[0xFF, 0xDD, 0x02, 0x00], &mut response)?;
    Ok(FirmwareVersion {
        major: response[3],
        minor: response[4],
        patch: response[5],
        hardware: response[6],
    })
}

/// Performs the native device-info keepalive/read exchange.
/// # Errors
/// Returns transport or short-transfer failures.
pub fn read_device_info<T: SerialIo>(io: &mut T) -> Result<[u8; 14], NexusError<T::Error>> {
    let mut response = [0; 14];
    query(io, &[0xFF, 0xCC, 0x01, 0x00], &mut response)?;
    Ok(response)
}

/// Reads and parses one native 240-byte Nexus-channel inventory response.
/// # Errors
/// Rejects invalid channels and transport/short-transfer failures.
pub fn read_channel_info<T: SerialIo>(
    io: &mut T,
    model: Model,
    channel: usize,
) -> Result<ChannelInfo, NexusError<T::Error>> {
    if !model.is_nexus_channel(channel) {
        return Err(NexusError::InvalidChannel(channel));
    }
    let mut response = [0; 240];
    let native_channel =
        u8::try_from(channel + 1).map_err(|_| NexusError::InvalidChannel(channel))?;
    query(io, &[0xFF, 0xCC, 0x01, native_channel], &mut response)?;
    let mut devices = Vec::new();
    for device in 0..19 {
        let o = 12 * device;
        if response[o + 2] > 0 {
            devices.push(AttachedDevice {
                device_type: response[o + 3],
                hardware_version: response[o + 4],
                led_count: response[o + 5],
            });
        }
    }
    Ok(ChannelInfo { devices })
}

/// Builds the native GRB streaming frame including model-specific padding.
/// # Errors
/// Rejects invalid channels or more LEDs than the native 750-byte buffer can hold.
pub fn stream_frame(
    model: Model,
    channel: usize,
    colors: &[Rgb8],
) -> Result<Vec<u8>, NexusError<std::convert::Infallible>> {
    if channel >= model.channel_count() {
        return Err(NexusError::InvalidChannel(channel));
    }
    if colors.len() > MAX_STREAM_LEDS {
        return Err(NexusError::TooManyLeds(colors.len()));
    }
    let mut len = colors.len() * 3 + 7;
    if model == Model::Q60 && channel == 3 {
        len = len.max(90);
    }
    if model == Model::Np50 && channel == 2 {
        len = len.max(750);
    }
    let mut bytes = vec![0; len];
    bytes[0] = 0xFF;
    bytes[1] = 0xEE;
    bytes[2] = 0x01;
    bytes[3] = u8::try_from(channel + 1).map_err(|_| NexusError::InvalidChannel(channel))?;
    let count = u16::try_from(colors.len()).map_err(|_| NexusError::TooManyLeds(colors.len()))?;
    bytes[4..6].copy_from_slice(&count.to_be_bytes());
    for (i, c) in colors.iter().enumerate() {
        let o = 7 + i * 3;
        bytes[o] = c.g;
        bytes[o + 1] = c.r;
        bytes[o + 2] = c.b;
    }
    Ok(bytes)
}

/// Applies one reversible native LED-streaming transaction.
/// # Errors
/// Returns frame-validation, transport, or short-write failures.
pub fn apply_stream<T: SerialIo>(
    io: &mut T,
    model: Model,
    channel: usize,
    colors: &[Rgb8],
) -> Result<(), NexusError<T::Error>> {
    let frame = stream_frame(model, channel, colors).map_err(|e| match e {
        NexusError::InvalidChannel(v) => NexusError::InvalidChannel(v),
        NexusError::TooManyLeds(v) => NexusError::TooManyLeds(v),
        _ => unreachable!(),
    })?;
    write_exact(io, &frame)?;
    io.clear_serial_input().map_err(NexusError::Transport)
}

#[must_use]
pub fn channel_led_count(model: Model, channel: usize, info: Option<&ChannelInfo>) -> usize {
    model.fixed_leds(channel)
        + info.map_or(0, |i| {
            i.devices
                .iter()
                .map(|d| usize::from(d.led_count))
                .sum::<usize>()
        })
}

#[must_use]
pub fn description(model: Model, infos: &[Option<ChannelInfo>]) -> ControllerDescription {
    let counts: Vec<_> = (0..model.channel_count())
        .map(|c| channel_led_count(model, c, infos.get(c).and_then(Option::as_ref)))
        .collect();
    ControllerDescription {
        name: model.name().into(),
        vendor: "HYTE".into(),
        description: "HYTE Nexus Device".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: (0..counts.len()).map(|c| format!("Channel {c}")).collect(),
        led_names: counts
            .iter()
            .enumerate()
            .flat_map(|(c, n)| (0..*n).map(move |i| format!("Channel {c} LED {i}")))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[must_use]
pub const fn device_name(device_type: u8) -> &'static str {
    match device_type {
        1 => "LS10",
        2 => "LS30",
        3 => "FP12",
        4 => "FP12 Duo",
        5 => "FP12 Trio",
        6 => "LN4060",
        7 => "LN70",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    #[derive(Debug, Default)]
    struct Fake {
        writes: Vec<Vec<u8>>,
        reads: Vec<Vec<u8>>,
        clears: usize,
    }
    impl SerialIo for Fake {
        type Error = io::Error;
        fn write_serial(&mut self, b: &[u8]) -> Result<usize, Self::Error> {
            self.writes.push(b.to_vec());
            Ok(b.len())
        }
        fn read_serial(&mut self, b: &mut [u8]) -> Result<usize, Self::Error> {
            let r = self.reads.remove(0);
            b[..r.len()].copy_from_slice(&r);
            Ok(r.len())
        }
        fn clear_serial_input(&mut self) -> Result<(), Self::Error> {
            self.clears += 1;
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
    fn stream_is_grb_and_has_native_headers() {
        let f = stream_frame(Model::Q60, 1, &[Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(&f[..10], &[0xFF, 0xEE, 1, 2, 0, 1, 0, 2, 1, 3]);
    }
    #[test]
    fn model_specific_padding_is_exact() {
        assert_eq!(
            stream_frame(Model::Q60, 3, &[Rgb8::BLACK; 4])
                .unwrap()
                .len(),
            90
        );
        assert_eq!(
            stream_frame(Model::Np50, 2, &[Rgb8::BLACK; 6])
                .unwrap()
                .len(),
            750
        );
    }
    #[test]
    fn channel_inventory_parses_19_native_slots() {
        let mut r = vec![0; 240];
        r[2] = 1;
        r[3] = 3;
        r[4] = 2;
        r[5] = 16;
        let mut io = Fake {
            reads: vec![r],
            ..Default::default()
        };
        let i = read_channel_info(&mut io, Model::Q60, 0).unwrap();
        assert_eq!(
            i.devices,
            [AttachedDevice {
                device_type: 3,
                hardware_version: 2,
                led_count: 16
            }]
        );
        assert_eq!(io.writes[0], [0xFF, 0xCC, 1, 1]);
    }
    #[test]
    fn firmware_query_is_exact() {
        let mut io = Fake {
            reads: vec![vec![0xFF, 0xDD, 2, 1, 2, 3, 4]],
            ..Default::default()
        };
        assert_eq!(
            read_firmware(&mut io).unwrap().to_string(),
            "FW: 1.2.3, HW: 4"
        );
    }
    #[test]
    fn topology_and_names_match_native_shape() {
        let info = ChannelInfo {
            devices: vec![AttachedDevice {
                device_type: 1,
                hardware_version: 0,
                led_count: 10,
            }],
        };
        assert_eq!(channel_led_count(Model::Np50, 0, Some(&info)), 16);
        let d = description(Model::Q60, &[Some(info), None, None, None]);
        assert_eq!(d.zone_names.len(), 4);
        assert_eq!(Q60_MATRIX[0][2], u32::MAX);
        assert_eq!(device_name(4), "FP12 Duo");
    }
}
