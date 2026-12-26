#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};
use openrustygb_driver_api::SerialIo;

pub const BAUD_RATE: u32 = 250_000;
pub const DMX_CHANNELS: usize = 512;
pub const FRAME_LEN: usize = DMX_CHANNELS + 1;
pub const BREAK_DURATION: Duration = Duration::from_millis(1);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DmxDevice {
    pub name: String,
    pub port: String,
    pub keepalive_time_ms: u64,
    pub red_channel: u16,
    pub green_channel: u16,
    pub blue_channel: u16,
    pub brightness_channel: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DmxError<E> {
    EmptyDeviceList,
    ColorCount { expected: usize, actual: usize },
    ChannelOutOfRange(u16),
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
}

impl<E: fmt::Display> fmt::Display for DmxError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceList => f.write_str("DMX device list must not be empty"),
            Self::ColorCount { expected, actual } => {
                write!(f, "expected {expected} DMX device colors, got {actual}")
            }
            Self::ChannelOutOfRange(channel) => {
                write!(f, "DMX channel {channel} exceeds 512")
            }
            Self::Transport(error) => write!(f, "DMX serial transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short DMX serial write: expected {expected} bytes, wrote {actual}"
                )
            }
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for DmxError<E> {}

fn validate_device<E>(device: &DmxDevice) -> Result<(), DmxError<E>> {
    for channel in [
        device.red_channel,
        device.green_channel,
        device.blue_channel,
        device.brightness_channel,
    ] {
        if usize::from(channel) > DMX_CHANNELS {
            return Err(DmxError::ChannelOutOfRange(channel));
        }
    }
    Ok(())
}

#[must_use]
pub fn grouped_devices(devices: &[DmxDevice]) -> Vec<Vec<DmxDevice>> {
    if devices.is_empty() {
        Vec::new()
    } else {
        vec![devices.to_vec()]
    }
}

/// Builds the native 513-byte DMX universe: start code zero followed by 512
/// channel bytes populated from the configured device mappings.
///
/// # Errors
/// Returns an error for an empty device list, mismatched color count, or a
/// configured channel outside `0..=512`.
pub fn frame<E>(
    devices: &[DmxDevice],
    colors: &[Rgb8],
    brightness: u8,
) -> Result<[u8; FRAME_LEN], DmxError<E>> {
    if devices.is_empty() {
        return Err(DmxError::EmptyDeviceList);
    }
    if colors.len() != devices.len() {
        return Err(DmxError::ColorCount {
            expected: devices.len(),
            actual: colors.len(),
        });
    }
    let mut bytes = [0; FRAME_LEN];
    for (device, color) in devices.iter().zip(colors) {
        validate_device(device)?;
        if device.brightness_channel > 0 {
            bytes[usize::from(device.brightness_channel)] = brightness;
        }
        if device.red_channel > 0 {
            bytes[usize::from(device.red_channel)] = color.r;
        }
        if device.green_channel > 0 {
            bytes[usize::from(device.green_channel)] = color.g;
        }
        if device.blue_channel > 0 {
            bytes[usize::from(device.blue_channel)] = color.b;
        }
    }
    Ok(bytes)
}

/// Clears RTS once after opening the `OpenDMX` port, matching the native
/// RS-485 drive-enable setup.
///
/// # Errors
/// Returns the serial transport control-line error.
pub fn prepare_port<T: SerialIo>(transport: &mut T) -> Result<(), DmxError<T::Error>> {
    transport.set_serial_rts(false).map_err(DmxError::Transport)
}

/// Sends one DMX frame by emitting BREAK and then writing all 513 bytes.
///
/// # Errors
/// Returns the serial BREAK/write error or a short-write error.
pub fn apply_frame<T: SerialIo>(
    transport: &mut T,
    bytes: &[u8; FRAME_LEN],
) -> Result<(), DmxError<T::Error>> {
    transport.send_serial_break().map_err(DmxError::Transport)?;
    let actual = transport.write_serial(bytes).map_err(DmxError::Transport)?;
    if actual != bytes.len() {
        return Err(DmxError::ShortWrite {
            expected: bytes.len(),
            actual,
        });
    }
    Ok(())
}

#[must_use]
pub fn keepalive_delay(devices: &[DmxDevice]) -> Option<Duration> {
    devices
        .iter()
        .map(|device| device.keepalive_time_ms)
        .filter(|value| *value > 0)
        .min()
        .map(Duration::from_millis)
}

#[must_use]
pub fn location(devices: &[DmxDevice]) -> Option<String> {
    devices
        .first()
        .map(|device| format!("DMX: {}", device.port))
}

#[must_use]
pub fn description(devices: &[DmxDevice]) -> Option<ControllerDescription> {
    let first = devices.first()?;
    Some(ControllerDescription {
        name: if devices.len() == 1 {
            first.name.clone()
        } else {
            "DMX Device Group".into()
        },
        vendor: "OpenDMX".into(),
        description: "DMX Device".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: Some(BrightnessRange {
                min: 0,
                max: 255,
                current: 255,
            }),
        }],
        zone_names: devices.iter().map(|device| device.name.clone()).collect(),
        led_names: devices
            .iter()
            .map(|device| format!("{} LED 0", device.name))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::BRIGHTNESS),
    })
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    fn device(name: &str, port: &str, base: u16, keepalive: u64) -> DmxDevice {
        DmxDevice {
            name: name.into(),
            port: port.into(),
            keepalive_time_ms: keepalive,
            red_channel: base,
            green_channel: base + 1,
            blue_channel: base + 2,
            brightness_channel: base + 3,
        }
    }

    #[derive(Debug, Default)]
    struct FakeSerial {
        events: Vec<String>,
        short_by: usize,
    }

    impl SerialIo for FakeSerial {
        type Error = io::Error;
        fn write_serial(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
            self.events.push(format!("write:{}", bytes.len()));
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
        fn set_serial_rts(&mut self, level: bool) -> Result<(), Self::Error> {
            self.events.push(format!("rts:{level}"));
            Ok(())
        }
        fn send_serial_break(&mut self) -> Result<(), Self::Error> {
            self.events.push("break".into());
            Ok(())
        }
    }

    #[test]
    fn native_frame_is_513_bytes_with_zero_start_code() {
        let devices = [device("one", "COM7", 1, 0), device("two", "COM8", 10, 1000)];
        let bytes =
            frame::<io::Error>(&devices, &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)], 77).unwrap();
        assert_eq!(bytes.len(), 513);
        assert_eq!(bytes[0], 0);
        assert_eq!(&bytes[1..5], &[1, 2, 3, 77]);
        assert_eq!(&bytes[10..14], &[4, 5, 6, 77]);
    }

    #[test]
    fn settings_grouping_preserves_native_all_devices_in_one_group_behavior() {
        let devices = [device("one", "COM7", 1, 0), device("two", "COM8", 10, 0)];
        let groups = grouped_devices(&devices);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0], devices);
        assert_eq!(location(&groups[0]).as_deref(), Some("DMX: COM7"));
    }

    #[test]
    fn prepare_break_then_write_matches_native_transport_order() {
        let mut serial = FakeSerial::default();
        prepare_port(&mut serial).unwrap();
        apply_frame(&mut serial, &[0; FRAME_LEN]).unwrap();
        assert_eq!(serial.events, ["rts:false", "break", "write:513"]);
    }

    #[test]
    fn channel_and_short_write_validation_are_safe() {
        let mut bad = device("bad", "COM1", 511, 0);
        bad.brightness_channel = 513;
        assert!(matches!(
            frame::<io::Error>(&[bad], &[Rgb8::BLACK], 255),
            Err(DmxError::ChannelOutOfRange(513))
        ));
        let mut serial = FakeSerial {
            short_by: 1,
            ..FakeSerial::default()
        };
        assert!(matches!(
            apply_frame(&mut serial, &[0; FRAME_LEN]),
            Err(DmxError::ShortWrite {
                expected: 513,
                actual: 512
            })
        ));
    }

    #[test]
    fn metadata_and_keepalive_match_native_shape() {
        let devices = [
            device("one", "COM7", 1, 1000),
            device("two", "COM7", 10, 250),
        ];
        let model = description(&devices).unwrap();
        assert_eq!(model.name, "DMX Device Group");
        assert_eq!(model.zone_names, ["one", "two"]);
        assert_eq!(keepalive_delay(&devices), Some(Duration::from_millis(250)));
    }
}
