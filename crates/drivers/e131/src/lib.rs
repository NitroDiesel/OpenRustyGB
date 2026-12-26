#![forbid(unsafe_code)]

use std::fmt;
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};

pub const E131_PORT: u16 = 5568;
pub const MAX_UNIVERSE: u32 = 63_999;
pub const MAX_UNIVERSE_SIZE: u32 = 512;
pub const DEFAULT_UNIVERSE_SIZE: u32 = 512;
pub const DEFAULT_START_CHANNEL: u32 = 1;
pub const DEFAULT_START_UNIVERSE: u32 = 1;

const PACKET_CAPACITY: usize = 638;
const PROP_VALUE_OFFSET: usize = 125;
const FIXED_PACKET_BYTES: usize = 126;
const ACN_PID: [u8; 12] = [
    0x41, 0x53, 0x43, 0x2D, 0x45, 0x31, 0x2E, 0x31, 0x37, 0x00, 0x00, 0x00,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct E131Device {
    pub ip: String,
    pub name: String,
    pub keepalive_time_ms: u32,
    pub num_leds: u32,
    pub start_channel: u32,
    pub start_universe: u32,
    pub universe_size: u32,
}

impl E131Device {
    #[must_use]
    pub fn new(name: impl Into<String>, ip: impl Into<String>, num_leds: u32) -> Self {
        Self {
            ip: ip.into(),
            name: name.into(),
            keepalive_time_ms: 0,
            num_leds,
            start_channel: DEFAULT_START_CHANNEL,
            start_universe: DEFAULT_START_UNIVERSE,
            universe_size: DEFAULT_UNIVERSE_SIZE,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidConfiguration {
    EmptyGroup,
    NoLeds {
        device: usize,
    },
    UniverseSize {
        device: usize,
        value: u32,
    },
    StartChannel {
        device: usize,
        value: u32,
        universe_size: u32,
    },
    StartUniverse {
        device: usize,
        value: u32,
    },
    UniverseOverflow {
        device: usize,
    },
    ColorCount {
        expected: usize,
        actual: usize,
    },
    LedCountOverflow,
}

impl fmt::Display for InvalidConfiguration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGroup => {
                write!(f, "E1.31 controller group must contain at least one device")
            }
            Self::NoLeds { device } => {
                write!(f, "E1.31 device {device} must contain at least one LED")
            }
            Self::UniverseSize { device, value } => write!(
                f,
                "E1.31 device {device} universe_size must be 1..={MAX_UNIVERSE_SIZE}, got {value}"
            ),
            Self::StartChannel {
                device,
                value,
                universe_size,
            } => write!(
                f,
                "E1.31 device {device} start_channel must be 1..={universe_size}, got {value}"
            ),
            Self::StartUniverse { device, value } => write!(
                f,
                "E1.31 device {device} start_universe must be 1..={MAX_UNIVERSE}, got {value}"
            ),
            Self::UniverseOverflow { device } => {
                write!(
                    f,
                    "E1.31 device {device} extends beyond universe {MAX_UNIVERSE}"
                )
            }
            Self::ColorCount { expected, actual } => {
                write!(
                    f,
                    "E1.31 update requires exactly {expected} colors, got {actual}"
                )
            }
            Self::LedCountOverflow => write!(f, "E1.31 group LED count does not fit in memory"),
        }
    }
}

impl std::error::Error for InvalidConfiguration {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Destination {
    Unicast(String),
    Multicast(Ipv4Addr),
}

impl Destination {
    #[must_use]
    pub fn display(&self) -> String {
        match self {
            Self::Unicast(host) => format!("{host}:{E131_PORT}"),
            Self::Multicast(ip) => format!("{ip}:{E131_PORT}"),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Datagram {
    pub universe: u32,
    pub destination: Destination,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
struct UniversePacket {
    universe: u32,
    bytes: [u8; PACKET_CAPACITY],
    wire_len: usize,
}

impl UniversePacket {
    fn new(universe: u32, slots: u32) -> Self {
        let mut bytes = [0_u8; PACKET_CAPACITY];
        let property_count = slots + 1;
        let dmp_length = property_count + 10;
        let frame_length = 77 + dmp_length;
        let root_length = 22 + frame_length;
        let universe_u16 = u16::try_from(universe).expect("validated E1.31 universe fits in u16");
        let property_count_u16 =
            u16::try_from(property_count).expect("validated E1.31 property count fits in u16");
        let dmp_length_u16 =
            u16::try_from(dmp_length).expect("validated E1.31 DMP length fits in u16");
        let frame_length_u16 =
            u16::try_from(frame_length).expect("validated E1.31 frame length fits in u16");
        let root_length_u16 =
            u16::try_from(root_length).expect("validated E1.31 root length fits in u16");

        put_u16(&mut bytes, 0, 0x0010);
        put_u16(&mut bytes, 2, 0x0000);
        bytes[4..16].copy_from_slice(&ACN_PID);
        put_u16(&mut bytes, 16, 0x7000 | root_length_u16);
        put_u32(&mut bytes, 18, 0x0000_0004);
        // CID bytes 22..38 intentionally remain zero, matching libe131 initialization.
        put_u16(&mut bytes, 38, 0x7000 | frame_length_u16);
        put_u32(&mut bytes, 40, 0x0000_0002);
        // Source name 44..108, reserved, sequence and options remain zero.
        bytes[108] = 0x64;
        put_u16(&mut bytes, 113, universe_u16);
        put_u16(&mut bytes, 115, 0x7000 | dmp_length_u16);
        bytes[117] = 0x02;
        bytes[118] = 0xA1;
        put_u16(&mut bytes, 119, 0x0000);
        put_u16(&mut bytes, 121, 0x0001);
        put_u16(&mut bytes, 123, property_count_u16);

        Self {
            universe,
            bytes,
            wire_len: FIXED_PACKET_BYTES + slots as usize,
        }
    }

    fn set_sequence(&mut self, sequence: u8) {
        self.bytes[111] = sequence;
    }

    fn sequence(&self) -> u8 {
        self.bytes[111]
    }

    fn increment_sequence(&mut self) {
        self.set_sequence(self.sequence().wrapping_add(1));
    }

    fn wire_bytes(&self) -> &[u8] {
        &self.bytes[..self.wire_len]
    }
}

fn put_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
}

fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}

fn total_universes(device: &E131Device) -> Result<u32, InvalidConfiguration> {
    let channels = device
        .num_leds
        .checked_mul(3)
        .and_then(|value| value.checked_add(device.start_channel))
        .ok_or(InvalidConfiguration::UniverseOverflow { device: 0 })?;
    Ok(channels.div_ceil(device.universe_size))
}

fn validate_device(device: &E131Device, index: usize) -> Result<(), InvalidConfiguration> {
    if device.num_leds == 0 {
        return Err(InvalidConfiguration::NoLeds { device: index });
    }
    if !(1..=MAX_UNIVERSE_SIZE).contains(&device.universe_size) {
        return Err(InvalidConfiguration::UniverseSize {
            device: index,
            value: device.universe_size,
        });
    }
    if !(1..=device.universe_size).contains(&device.start_channel) {
        return Err(InvalidConfiguration::StartChannel {
            device: index,
            value: device.start_channel,
            universe_size: device.universe_size,
        });
    }
    if !(1..=MAX_UNIVERSE).contains(&device.start_universe) {
        return Err(InvalidConfiguration::StartUniverse {
            device: index,
            value: device.start_universe,
        });
    }
    let universes = total_universes(device)
        .map_err(|_| InvalidConfiguration::UniverseOverflow { device: index })?;
    let end = device
        .start_universe
        .checked_add(universes.saturating_sub(1))
        .ok_or(InvalidConfiguration::UniverseOverflow { device: index })?;
    if end > MAX_UNIVERSE {
        return Err(InvalidConfiguration::UniverseOverflow { device: index });
    }
    Ok(())
}

/// Preserves the pinned detector's grouping rule: same destination IP and an overlap in the
/// hard-coded 512-channel universe span. The detector intentionally ignores `universe_size`
/// while deciding whether configured devices belong to the same controller group.
///
/// # Errors
///
/// Rejects configured devices whose channel or universe ranges are invalid.
pub fn group_devices(devices: &[E131Device]) -> Result<Vec<Vec<E131Device>>, InvalidConfiguration> {
    for (index, device) in devices.iter().enumerate() {
        validate_device(device, index)?;
    }
    let mut groups: Vec<Vec<E131Device>> = Vec::new();
    for device in devices {
        let dev_end = detector_end_universe(device)?;
        let mut target = None;
        'groups: for (group_index, group) in groups.iter().enumerate() {
            for existing in group {
                let existing_end = detector_end_universe(existing)?;
                let overlap = device.ip == existing.ip
                    && !(dev_end < existing.start_universe || existing_end < device.start_universe);
                if overlap {
                    target = Some(group_index);
                    break 'groups;
                }
            }
        }
        if let Some(index) = target {
            groups[index].push(device.clone());
        } else {
            groups.push(vec![device.clone()]);
        }
    }
    Ok(groups)
}

fn detector_end_universe(device: &E131Device) -> Result<u32, InvalidConfiguration> {
    let channels = device
        .num_leds
        .checked_mul(3)
        .and_then(|value| value.checked_add(device.start_channel))
        .and_then(|value| value.checked_sub(2))
        .ok_or(InvalidConfiguration::UniverseOverflow { device: 0 })?;
    device
        .start_universe
        .checked_add(channels / 512)
        .ok_or(InvalidConfiguration::UniverseOverflow { device: 0 })
}

#[derive(Clone, Debug)]
pub struct E131Controller {
    devices: Vec<E131Device>,
    packets: Vec<UniversePacket>,
    destination_ip: String,
    led_count: usize,
    keepalive_delay: Option<Duration>,
}

impl E131Controller {
    /// Builds one native E1.31 controller group and its persistent universe packets.
    ///
    /// # Errors
    ///
    /// Rejects configurations that would be invalid or memory-unsafe in the native path.
    pub fn new(devices: Vec<E131Device>) -> Result<Self, InvalidConfiguration> {
        if devices.is_empty() {
            return Err(InvalidConfiguration::EmptyGroup);
        }
        for (index, device) in devices.iter().enumerate() {
            validate_device(device, index)?;
        }

        let mut packets = Vec::new();
        for device in &devices {
            let count = total_universes(device)?;
            for offset in 0..count {
                let universe = device.start_universe + offset;
                if !packets
                    .iter()
                    .any(|packet: &UniversePacket| packet.universe == universe)
                {
                    packets.push(UniversePacket::new(universe, device.universe_size));
                }
            }
        }

        let led_count_u32 = devices.iter().try_fold(0_u32, |sum, device| {
            sum.checked_add(device.num_leds)
                .ok_or(InvalidConfiguration::LedCountOverflow)
        })?;
        let led_count =
            usize::try_from(led_count_u32).map_err(|_| InvalidConfiguration::LedCountOverflow)?;
        let keepalive_delay = devices
            .iter()
            .filter_map(|device| (device.keepalive_time_ms > 0).then_some(device.keepalive_time_ms))
            .min()
            .map(|milliseconds| Duration::from_millis(u64::from(milliseconds)));

        Ok(Self {
            destination_ip: devices[0].ip.clone(),
            devices,
            packets,
            led_count,
            keepalive_delay,
        })
    }

    #[must_use]
    pub const fn led_count(&self) -> usize {
        self.led_count
    }

    #[must_use]
    pub const fn keepalive_delay(&self) -> Option<Duration> {
        self.keepalive_delay
    }

    /// Returns the native keepalive resend threshold (95% of the configured delay).
    #[must_use]
    pub fn keepalive_threshold(&self) -> Option<Duration> {
        self.keepalive_delay.map(|delay| delay.mul_f32(0.95))
    }

    /// Returns the native keepalive worker's polling cadence (half the configured delay).
    #[must_use]
    pub fn keepalive_poll_interval(&self) -> Option<Duration> {
        self.keepalive_delay.map(|delay| delay.div_f32(2.0))
    }

    #[must_use]
    pub fn universes(&self) -> Vec<u32> {
        self.packets.iter().map(|packet| packet.universe).collect()
    }

    #[must_use]
    pub fn name(&self) -> String {
        if self.devices.len() == 1 {
            self.devices[0].name.clone()
        } else if self.destination_ip.is_empty() {
            "E1.31 Device Group".into()
        } else {
            format!("E1.31 Device Group ({})", self.destination_ip)
        }
    }

    #[must_use]
    pub fn location(&self) -> String {
        let prefix = if self.destination_ip.is_empty() {
            "E1.31: Multicast, ".to_owned()
        } else {
            format!("E1.31: Unicast {}, ", self.destination_ip)
        };
        let universes = self.universes();
        let label = if universes.len() > 1 {
            "Universes"
        } else {
            "Universe"
        };
        let list = universes
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        format!("{prefix}{label} {list}")
    }

    /// Maps flat zone colors into persistent universe packets exactly like the native controller.
    ///
    /// # Errors
    ///
    /// Returns an error unless one RGB value is supplied for every configured LED.
    pub fn update(&mut self, colors: &[Rgb8]) -> Result<Vec<Datagram>, InvalidConfiguration> {
        if colors.len() != self.led_count {
            return Err(InvalidConfiguration::ColorCount {
                expected: self.led_count,
                actual: colors.len(),
            });
        }

        let mut color_index = 0_usize;
        for device in &self.devices {
            let total = total_universes(device)?;
            let mut channel = device.start_channel;
            let mut led_index = 0_u32;
            let mut component = 0_u8;
            let mut done = false;
            for offset in 0..total {
                let universe = device.start_universe + offset;
                if !done {
                    let Some(packet) = self
                        .packets
                        .iter_mut()
                        .find(|packet| packet.universe == universe)
                    else {
                        return Err(InvalidConfiguration::UniverseOverflow { device: 0 });
                    };
                    while !done && channel <= device.universe_size {
                        let color = colors[color_index];
                        packet.bytes[PROP_VALUE_OFFSET + channel as usize] = match component {
                            0 => {
                                component = 1;
                                color.r
                            }
                            1 => {
                                component = 2;
                                color.g
                            }
                            _ => {
                                component = 0;
                                led_index += 1;
                                color_index += 1;
                                color.b
                            }
                        };
                        if led_index >= device.num_leds {
                            done = true;
                        }
                        channel += 1;
                    }
                }
                channel = 1;
            }
        }

        Ok(self.datagrams())
    }

    #[must_use]
    pub fn datagrams(&self) -> Vec<Datagram> {
        self.packets
            .iter()
            .map(|packet| Datagram {
                universe: packet.universe,
                destination: self.destination_for(packet.universe),
                bytes: packet.wire_bytes().to_vec(),
            })
            .collect()
    }

    fn destination_for(&self, universe: u32) -> Destination {
        if self.destination_ip.is_empty() {
            Destination::Multicast(multicast_address(universe))
        } else {
            Destination::Unicast(self.destination_ip.clone())
        }
    }

    /// Sends the currently prepared packet set once and advances every attempted packet sequence.
    ///
    /// # Errors
    ///
    /// Returns the first UDP error after attempting the same ordered send sequence as native code.
    pub fn send_current(&mut self) -> io::Result<()> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        let mut first_error = None;
        for packet in &mut self.packets {
            let result = if self.destination_ip.is_empty() {
                socket.send_to(
                    packet.wire_bytes(),
                    SocketAddrV4::new(multicast_address(packet.universe), E131_PORT),
                )
            } else {
                socket.send_to(
                    packet.wire_bytes(),
                    (self.destination_ip.as_str(), E131_PORT),
                )
            };
            packet.increment_sequence();
            if first_error.is_none() {
                first_error = result.err();
            }
        }
        first_error.map_or(Ok(()), Err)
    }
}

#[must_use]
pub fn multicast_address(universe: u32) -> Ipv4Addr {
    Ipv4Addr::new(
        239,
        255,
        ((universe >> 8) & 0xFF) as u8,
        (universe & 0xFF) as u8,
    )
}

#[must_use]
pub fn description(controller: &E131Controller) -> ControllerDescription {
    let zone_names = controller
        .devices
        .iter()
        .map(|device| device.name.clone())
        .collect();
    let led_names = controller
        .devices
        .iter()
        .flat_map(|device| {
            (0..device.num_leds).map(move |index| format!("{} LED {index}", device.name))
        })
        .collect();
    ControllerDescription {
        name: controller.name(),
        vendor: String::new(),
        description: "E1.31 Streaming ACN Device".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names,
        led_names,
        capabilities: ControllerCapabilities::PER_LED_COLOR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(
        name: &str,
        ip: &str,
        leds: u32,
        universe: u32,
        channel: u32,
        size: u32,
    ) -> E131Device {
        E131Device {
            ip: ip.into(),
            name: name.into(),
            keepalive_time_ms: 0,
            num_leds: leds,
            start_channel: channel,
            start_universe: universe,
            universe_size: size,
        }
    }

    #[test]
    fn libe131_packet_header_is_byte_exact() {
        let mut controller =
            E131Controller::new(vec![device("strip", "10.0.0.2", 1, 7, 1, 512)]).unwrap();
        let datagrams = controller.update(&[Rgb8::new(0x12, 0x34, 0x56)]).unwrap();
        let packet = &datagrams[0].bytes;
        assert_eq!(packet.len(), 638);
        assert_eq!(&packet[0..4], &[0x00, 0x10, 0x00, 0x00]);
        assert_eq!(&packet[4..16], &ACN_PID);
        assert_eq!(&packet[16..22], &[0x72, 0x6E, 0, 0, 0, 4]);
        assert_eq!(&packet[38..44], &[0x72, 0x58, 0, 0, 0, 2]);
        assert_eq!(packet[108], 100);
        assert_eq!(&packet[113..115], &[0, 7]);
        assert_eq!(&packet[115..125], &[0x72, 0x0B, 2, 0xA1, 0, 0, 0, 1, 2, 1]);
        assert_eq!(&packet[125..129], &[0, 0x12, 0x34, 0x56]);
    }

    #[test]
    fn rgb_components_spill_across_universes_without_reordering() {
        let mut controller = E131Controller::new(vec![device("spill", "", 2, 100, 3, 4)]).unwrap();
        let datagrams = controller
            .update(&[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)])
            .unwrap();
        assert_eq!(controller.universes(), [100, 101, 102]);
        assert_eq!(&datagrams[0].bytes[128..130], &[1, 2]);
        assert_eq!(&datagrams[1].bytes[126..130], &[3, 4, 5, 6]);
        assert_eq!(
            datagrams[0].destination,
            Destination::Multicast(Ipv4Addr::new(239, 255, 0, 100))
        );
    }

    #[test]
    fn overlapping_devices_share_packet_and_later_device_overwrites_channels() {
        let devices = vec![
            device("a", "192.0.2.1", 1, 1, 1, 512),
            device("b", "192.0.2.1", 1, 1, 2, 512),
        ];
        let groups = group_devices(&devices).unwrap();
        assert_eq!(groups.len(), 1);
        let mut controller = E131Controller::new(groups.into_iter().next().unwrap()).unwrap();
        let packet = controller
            .update(&[Rgb8::new(10, 20, 30), Rgb8::new(40, 50, 60)])
            .unwrap()
            .remove(0)
            .bytes;
        assert_eq!(&packet[126..130], &[10, 40, 50, 60]);
    }

    #[test]
    fn grouping_uses_native_512_channel_overlap_rule_and_ip() {
        let devices = vec![
            device("a", "host-a", 2, 10, 510, 512),
            device("b", "host-a", 1, 11, 1, 128),
            device("c", "host-b", 1, 11, 1, 512),
            device("d", "host-a", 1, 20, 1, 512),
        ];
        let groups = group_devices(&devices).unwrap();
        assert_eq!(groups.len(), 3);
        assert_eq!(
            groups[0]
                .iter()
                .map(|d| d.name.as_str())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
    }

    #[test]
    fn minimum_positive_keepalive_and_model_shape_are_preserved() {
        let mut a = device("a", "", 1, 1, 1, 512);
        a.keepalive_time_ms = 1000;
        let mut b = device("b", "", 2, 2, 1, 512);
        b.keepalive_time_ms = 250;
        let controller = E131Controller::new(vec![a, b]).unwrap();
        assert_eq!(
            controller.keepalive_delay(),
            Some(Duration::from_millis(250))
        );
        let threshold = controller.keepalive_threshold().unwrap();
        assert!(threshold >= Duration::from_micros(237_499));
        assert!(threshold <= Duration::from_micros(237_500));
        assert_eq!(
            controller.keepalive_poll_interval(),
            Some(Duration::from_millis(125))
        );
        assert_eq!(controller.location(), "E1.31: Multicast, Universes 1, 2");
        let model = description(&controller);
        assert_eq!(model.modes.len(), 1);
        assert_eq!(model.modes[0].name, "Direct");
        assert_eq!(model.zone_names, ["a", "b"]);
        assert_eq!(model.led_names.len(), 3);
    }

    #[test]
    fn invalid_ranges_and_color_counts_are_rejected() {
        assert!(matches!(
            E131Controller::new(vec![device("x", "", 1, 1, 0, 512)]),
            Err(InvalidConfiguration::StartChannel { .. })
        ));
        assert!(matches!(
            E131Controller::new(vec![device("x", "", 1, 1, 1, 513)]),
            Err(InvalidConfiguration::UniverseSize { .. })
        ));
        let mut controller = E131Controller::new(vec![device("x", "", 2, 1, 1, 512)]).unwrap();
        assert!(matches!(
            controller.update(&[Rgb8::BLACK]),
            Err(InvalidConfiguration::ColorCount {
                expected: 2,
                actual: 1
            })
        ));
    }

    #[test]
    fn multicast_address_matches_sacn_universe_mapping() {
        assert_eq!(multicast_address(1), Ipv4Addr::new(239, 255, 0, 1));
        assert_eq!(
            multicast_address(0x1234),
            Ipv4Addr::new(239, 255, 0x12, 0x34)
        );
    }

    #[test]
    fn sequence_advances_after_each_send_attempt_and_wraps() {
        let mut packet = UniversePacket::new(1, 512);
        assert_eq!(packet.sequence(), 0);
        packet.increment_sequence();
        assert_eq!(packet.sequence(), 1);
        packet.set_sequence(u8::MAX);
        packet.increment_sequence();
        assert_eq!(packet.sequence(), 0);
    }
}
