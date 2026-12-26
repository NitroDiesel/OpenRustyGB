#![forbid(unsafe_code)]

use std::fmt;
use std::io;
use std::net::{Ipv4Addr, UdpSocket};
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};

pub const DEFAULT_PORT: u16 = 4048;
pub const HEADER_SIZE: usize = 10;
pub const MAX_DATA_SIZE: usize = 1440;
pub const DEFAULT_KEEPALIVE: Duration = Duration::from_secs(1);
pub const KEEPALIVE_POLL_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DdpDevice {
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub num_leds: u32,
}

impl DdpDevice {
    #[must_use]
    pub fn new(name: impl Into<String>, ip: impl Into<String>, num_leds: u32) -> Self {
        Self {
            name: name.into(),
            ip: ip.into(),
            port: DEFAULT_PORT,
            num_leds,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidConfiguration {
    EmptyGroup,
    EmptyIp { device: usize },
    NoLeds { device: usize },
    ColorCount { expected: usize, actual: usize },
    Brightness(u8),
    LedCountOverflow,
}

impl fmt::Display for InvalidConfiguration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGroup => write!(f, "DDP controller group must contain at least one device"),
            Self::EmptyIp { device } => {
                write!(f, "DDP device {device} requires a destination IP/host")
            }
            Self::NoLeds { device } => {
                write!(f, "DDP device {device} must contain at least one LED")
            }
            Self::ColorCount { expected, actual } => write!(
                f,
                "DDP update requires exactly {expected} colors, got {actual}"
            ),
            Self::Brightness(value) => write!(f, "DDP brightness must be 0..=100, got {value}"),
            Self::LedCountOverflow => write!(f, "DDP LED count does not fit in memory"),
        }
    }
}

impl std::error::Error for InvalidConfiguration {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Datagram {
    pub host: String,
    pub port: u16,
    pub bytes: Vec<u8>,
}

/// Groups settings-defined devices exactly as the native detector: identical host and port.
#[must_use]
pub fn group_devices(devices: &[DdpDevice]) -> Vec<Vec<DdpDevice>> {
    let mut groups: Vec<Vec<DdpDevice>> = Vec::new();
    for device in devices
        .iter()
        .filter(|d| !d.ip.is_empty() && d.num_leds != 0)
    {
        if let Some(group) = groups
            .iter_mut()
            .find(|g| g[0].ip == device.ip && g[0].port == device.port)
        {
            group.push(device.clone());
        } else {
            groups.push(vec![device.clone()]);
        }
    }
    groups
}

#[derive(Clone, Debug)]
pub struct DdpController {
    devices: Vec<DdpDevice>,
    led_count: usize,
    sequence: u8,
    keepalive: Duration,
    last_datagrams: Vec<Datagram>,
}

impl DdpController {
    /// # Errors
    /// Rejects invalid groups and arithmetic overflow before any socket is opened.
    pub fn new(devices: Vec<DdpDevice>) -> Result<Self, InvalidConfiguration> {
        if devices.is_empty() {
            return Err(InvalidConfiguration::EmptyGroup);
        }
        let mut count = 0_u32;
        for (index, device) in devices.iter().enumerate() {
            if device.ip.is_empty() {
                return Err(InvalidConfiguration::EmptyIp { device: index });
            }
            if device.num_leds == 0 {
                return Err(InvalidConfiguration::NoLeds { device: index });
            }
            count = count
                .checked_add(device.num_leds)
                .ok_or(InvalidConfiguration::LedCountOverflow)?;
        }
        let led_count =
            usize::try_from(count).map_err(|_| InvalidConfiguration::LedCountOverflow)?;
        Ok(Self {
            devices,
            led_count,
            sequence: 0,
            keepalive: DEFAULT_KEEPALIVE,
            last_datagrams: Vec::new(),
        })
    }

    #[must_use]
    pub const fn led_count(&self) -> usize {
        self.led_count
    }
    #[must_use]
    pub const fn sequence(&self) -> u8 {
        self.sequence
    }
    #[must_use]
    pub const fn keepalive_time(&self) -> Duration {
        self.keepalive
    }
    #[must_use]
    pub const fn keepalive_poll_interval(&self) -> Duration {
        KEEPALIVE_POLL_INTERVAL
    }
    pub fn set_keepalive_time(&mut self, time_ms: u32) {
        self.keepalive = Duration::from_millis(u64::from(time_ms));
    }

    #[must_use]
    pub fn name(&self) -> String {
        if self.devices.len() == 1 {
            self.devices[0].name.clone()
        } else {
            format!("DDP Device Group ({})", self.devices[0].ip)
        }
    }
    #[must_use]
    pub fn location(&self) -> String {
        format!("DDP: {}:{}", self.devices[0].ip, self.devices[0].port)
    }

    /// Builds one native update and advances the four-bit sequence once for the whole update.
    /// # Errors
    /// Requires one color per configured LED and brightness in the upstream 0..=100 range.
    pub fn update(
        &mut self,
        colors: &[Rgb8],
        brightness: u8,
    ) -> Result<Vec<Datagram>, InvalidConfiguration> {
        if colors.len() != self.led_count {
            return Err(InvalidConfiguration::ColorCount {
                expected: self.led_count,
                actual: colors.len(),
            });
        }
        if brightness > 100 {
            return Err(InvalidConfiguration::Brightness(brightness));
        }
        let scale = f32::from(brightness) / 100.0;
        let mut color_index = 0;
        let mut datagrams = Vec::new();
        for device in &self.devices {
            let count = usize::try_from(device.num_leds)
                .map_err(|_| InvalidConfiguration::LedCountOverflow)?;
            let mut data = Vec::with_capacity(count * 3);
            for color in &colors[color_index..color_index + count] {
                data.extend([
                    scale_channel(color.r, scale),
                    scale_channel(color.g, scale),
                    scale_channel(color.b, scale),
                ]);
            }
            for (chunk_index, chunk) in data.chunks(MAX_DATA_SIZE).enumerate() {
                datagrams.push(Datagram {
                    host: device.ip.clone(),
                    port: device.port,
                    bytes: packet(self.sequence, chunk_index * MAX_DATA_SIZE, chunk),
                });
            }
            color_index += count;
        }
        self.sequence = self.sequence.wrapping_add(1);
        self.last_datagrams.clone_from(&datagrams);
        for datagram in &mut self.last_datagrams {
            datagram.bytes[1] = self.sequence & 0x0F;
        }
        Ok(datagrams)
    }

    /// Native keepalive rebuilds the last frame using the current sequence and does not advance it.
    #[must_use]
    pub fn keepalive_datagrams(&self) -> &[Datagram] {
        &self.last_datagrams
    }

    /// # Errors
    /// Returns the first UDP bind/send error or a short datagram write.
    pub fn send(datagrams: &[Datagram]) -> io::Result<()> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        for datagram in datagrams {
            let sent = socket.send_to(&datagram.bytes, (datagram.host.as_str(), datagram.port))?;
            if sent != datagram.bytes.len() {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "short DDP UDP write",
                ));
            }
        }
        Ok(())
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn scale_channel(channel: u8, scale: f32) -> u8 {
    // Intentional: C++ converts the scaled float back to unsigned char, truncating toward zero.
    (f32::from(channel) * scale) as u8
}

fn packet(sequence: u8, offset: usize, data: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; HEADER_SIZE + data.len()];
    bytes[0] = 0x41;
    bytes[1] = sequence & 0x0F;
    bytes[2] = 1;
    bytes[3] = 1;
    bytes[4..8].copy_from_slice(
        &u32::try_from(offset)
            .expect("DDP offset fits u32")
            .to_be_bytes(),
    );
    bytes[8..10].copy_from_slice(
        &u16::try_from(data.len())
            .expect("DDP chunk fits u16")
            .to_be_bytes(),
    );
    bytes[10..].copy_from_slice(data);
    bytes
}

#[must_use]
pub fn description(controller: &DdpController) -> ControllerDescription {
    ControllerDescription {
        name: controller.name(),
        vendor: String::new(),
        description: "Distributed Display Protocol Device".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: Some(BrightnessRange {
                min: 0,
                max: 100,
                current: 100,
            }),
        }],
        zone_names: controller.devices.iter().map(|d| d.name.clone()).collect(),
        led_names: controller
            .devices
            .iter()
            .flat_map(|d| (1..=d.num_leds).map(move |i| format!("{} LED {i}", d.name)))
            .collect(),
        capabilities: ControllerCapabilities::PER_LED_COLOR
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dev(name: &str, ip: &str, port: u16, leds: u32) -> DdpDevice {
        DdpDevice {
            name: name.into(),
            ip: ip.into(),
            port,
            num_leds: leds,
        }
    }

    #[test]
    fn grouping_matches_host_and_port_and_skips_invalid_settings_entries() {
        let groups = group_devices(&[
            dev("a", "host", 4048, 1),
            dev("b", "host", 4048, 2),
            dev("c", "host", 4049, 1),
            dev("bad", "", 4048, 1),
            dev("zero", "x", 4048, 0),
        ]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].len(), 2);
        assert_eq!(groups[1][0].name, "c");
    }
    #[test]
    fn packet_header_and_rgb_are_byte_exact() {
        let mut c = DdpController::new(vec![dev("strip", "192.0.2.1", 4048, 1)]).unwrap();
        let d = c.update(&[Rgb8::new(0x12, 0x34, 0x56)], 100).unwrap();
        assert_eq!(
            d[0].bytes,
            [0x41, 0, 1, 1, 0, 0, 0, 0, 0, 3, 0x12, 0x34, 0x56]
        );
        assert_eq!(c.sequence(), 1);
    }
    #[test]
    fn chunks_at_1440_bytes_and_offsets_share_sequence() {
        let mut c = DdpController::new(vec![dev("strip", "host", 4048, 481)]).unwrap();
        let d = c.update(&vec![Rgb8::new(1, 2, 3); 481], 100).unwrap();
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].bytes.len(), 1450);
        assert_eq!(&d[1].bytes[4..10], &[0, 0, 5, 0xA0, 0, 3]);
        assert_eq!(d[1].bytes[1], 0);
    }
    #[test]
    fn sequence_is_four_bit_on_wire_and_wraps_native_counter() {
        let mut c = DdpController::new(vec![dev("x", "host", 4048, 1)]).unwrap();
        for expected in 0..18_u8 {
            let d = c.update(&[Rgb8::BLACK], 100).unwrap();
            assert_eq!(d[0].bytes[1], expected & 0x0F);
        }
    }
    #[test]
    fn brightness_uses_native_float_scale_and_truncation() {
        let mut c = DdpController::new(vec![dev("x", "host", 4048, 1)]).unwrap();
        let d = c.update(&[Rgb8::new(255, 101, 1)], 50).unwrap();
        assert_eq!(&d[0].bytes[10..], [127, 50, 0]);
    }
    #[test]
    fn keepalive_defaults_and_reuses_last_packets_without_sequence_change() {
        let mut c = DdpController::new(vec![dev("x", "host", 4048, 1)]).unwrap();
        assert_eq!(c.keepalive_time(), Duration::from_secs(1));
        assert_eq!(c.keepalive_poll_interval(), Duration::from_millis(100));
        c.update(&[Rgb8::new(1, 2, 3)], 100).unwrap();
        assert_eq!(c.keepalive_datagrams()[0].bytes[1], 1);
        assert_eq!(c.sequence(), 1);
        c.set_keepalive_time(0);
        assert_eq!(c.keepalive_time(), Duration::ZERO);
    }
    #[test]
    fn metadata_and_validation_match_native_surface() {
        let c =
            DdpController::new(vec![dev("a", "host", 4048, 1), dev("b", "host", 4048, 2)]).unwrap();
        assert_eq!(c.name(), "DDP Device Group (host)");
        assert_eq!(c.location(), "DDP: host:4048");
        let m = description(&c);
        assert_eq!(m.zone_names, ["a", "b"]);
        assert_eq!(m.led_names, ["a LED 1", "b LED 1", "b LED 2"]);
        assert_eq!(m.modes[0].brightness.as_ref().unwrap().current, 100);
    }
}
