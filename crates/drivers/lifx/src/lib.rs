#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};

pub const SETTINGS_KEY: &str = "LIFXDevices";
pub const UDP_PORT: u16 = 56_700;
pub const MANUFACTURER: &str = "LIFX";
pub const PROTOCOL: u16 = 1024;
pub const DEFAULT_KELVIN: u16 = 3500;
pub const HEADER_LEN: usize = 36;
pub const SET_COLOR_LEN: usize = 13;
pub const SET_COLOR_ZONES_LEN: usize = 15;
pub const GET_COLOR_ZONES_LEN: usize = 2;
pub const STATE_ZONE_LEN: usize = 10;
pub const SET_EXTENDED_COLOR_ZONES_LEN: usize = 664;
pub const MAX_EXTENDED_COLORS: usize = 82;

pub const TYPE_SET_COLOR: u16 = 102;
pub const TYPE_SET_COLOR_ZONES: u16 = 501;
pub const TYPE_GET_COLOR_ZONES: u16 = 502;
pub const TYPE_STATE_ZONE: u16 = 503;
pub const TYPE_SET_EXTENDED_COLOR_ZONES: u16 = 510;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfiguredDevice {
    pub ip: String,
    pub name: String,
    pub multizone: bool,
    pub extended_multizone: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidConfiguration {
    EmptyIp,
    ExtendedWithoutMultizone,
}

impl fmt::Display for InvalidConfiguration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIp => f.write_str("LIFX IP address must not be empty"),
            Self::ExtendedWithoutMultizone => f.write_str("extended_multizone requires multizone"),
        }
    }
}

impl std::error::Error for InvalidConfiguration {}

impl ConfiguredDevice {
    /// Builds one settings-defined LIFX target.
    ///
    /// # Errors
    /// Returns an error for an empty address or inconsistent extended-multizone flags.
    pub fn new(
        ip: impl Into<String>,
        name: impl Into<String>,
        multizone: bool,
        extended_multizone: bool,
    ) -> Result<Self, InvalidConfiguration> {
        let device = Self {
            ip: ip.into(),
            name: name.into(),
            multizone,
            extended_multizone,
        };
        if device.ip.is_empty() {
            return Err(InvalidConfiguration::EmptyIp);
        }
        if device.extended_multizone && !device.multizone {
            return Err(InvalidConfiguration::ExtendedWithoutMultizone);
        }
        Ok(device)
    }

    #[must_use]
    pub fn location(&self) -> String {
        format!("IP: {}", self.ip)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Hsbk {
    pub hue: u16,
    pub saturation: u16,
    pub brightness: u16,
    pub kelvin: u16,
}

impl Hsbk {
    #[must_use]
    pub fn from_rgb(color: Rgb8) -> Self {
        let (hue, saturation, value) = native_hsv(color);
        let scaled_hue = hue.wrapping_mul(u32::from(u16::MAX / 360));
        let scaled_hue_bytes = scaled_hue.to_le_bytes();
        Self {
            hue: u16::from_le_bytes([scaled_hue_bytes[0], scaled_hue_bytes[1]]),
            saturation: u16::from(saturation) * (u16::MAX / 256),
            brightness: u16::from(value) * (u16::MAX / 256),
            kelvin: DEFAULT_KELVIN,
        }
    }

    fn write_le(self, target: &mut [u8]) {
        target[0..2].copy_from_slice(&self.hue.to_le_bytes());
        target[2..4].copy_from_slice(&self.saturation.to_le_bytes());
        target[4..6].copy_from_slice(&self.brightness.to_le_bytes());
        target[6..8].copy_from_slice(&self.kelvin.to_le_bytes());
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PacketBuilder {
    sequence: u8,
}

impl Default for PacketBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl PacketBuilder {
    #[must_use]
    pub const fn new() -> Self {
        Self { sequence: 0 }
    }

    fn next_header(&mut self, size: usize, packet_type: u16) -> Vec<u8> {
        self.sequence = self.sequence.wrapping_add(1);
        let mut data = vec![0_u8; size];
        let size = u16::try_from(size).expect("all LIFX packet sizes fit u16");
        data[0..2].copy_from_slice(&size.to_le_bytes());
        data[2] = (PROTOCOL & 0xFF) as u8;
        data[3] = 0x10 | ((PROTOCOL >> 8) as u8 & 0x0F);
        data[4..8].copy_from_slice(&2_u32.to_le_bytes());
        data[23] = self.sequence;
        data[32..34].copy_from_slice(&packet_type.to_le_bytes());
        data
    }

    #[must_use]
    pub fn get_color_zones(&mut self) -> Vec<u8> {
        self.next_header(HEADER_LEN + GET_COLOR_ZONES_LEN, TYPE_GET_COLOR_ZONES)
    }

    #[must_use]
    pub fn set_color(&mut self, color: Rgb8) -> Vec<u8> {
        let mut data = self.next_header(HEADER_LEN + SET_COLOR_LEN, TYPE_SET_COLOR);
        Hsbk::from_rgb(color).write_le(&mut data[37..45]);
        data
    }

    #[must_use]
    pub fn set_zone_color(&mut self, zone: u8, color: Rgb8) -> Vec<u8> {
        let mut data = self.next_header(HEADER_LEN + SET_COLOR_ZONES_LEN, TYPE_SET_COLOR_ZONES);
        data[36] = zone;
        data[37] = zone;
        Hsbk::from_rgb(color).write_le(&mut data[38..46]);
        data[50] = 1;
        data
    }

    /// Builds the native fixed-size extended-multizone packet.
    ///
    /// # Errors
    /// Returns [`TooManyColors`] when more than the native 82-color payload can hold.
    pub fn set_extended_colors(&mut self, colors: &[Rgb8]) -> Result<Vec<u8>, TooManyColors> {
        if colors.len() > MAX_EXTENDED_COLORS {
            return Err(TooManyColors(colors.len()));
        }
        let mut data = self.next_header(
            HEADER_LEN + SET_EXTENDED_COLOR_ZONES_LEN,
            TYPE_SET_EXTENDED_COLOR_ZONES,
        );
        data[40] = 1;
        data[43] = u8::try_from(colors.len()).unwrap_or(u8::MAX);
        for (index, color) in colors.iter().copied().enumerate() {
            let offset = 44 + index * 8;
            Hsbk::from_rgb(color).write_le(&mut data[offset..offset + 8]);
        }
        Ok(data)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TooManyColors(pub usize);

impl fmt::Display for TooManyColors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "LIFX extended multizone packet supports at most {MAX_EXTENDED_COLORS} colors, got {}",
            self.0
        )
    }
}

impl std::error::Error for TooManyColors {}

#[must_use]
pub fn parse_state_zone_count(packet: &[u8]) -> Option<u8> {
    if packet.len() != HEADER_LEN + STATE_ZONE_LEN {
        return None;
    }
    let declared_size = u16::from_le_bytes([packet[0], packet[1]]) as usize;
    let protocol = u16::from(packet[2]) | (u16::from(packet[3] & 0x0F) << 8);
    let packet_type = u16::from_le_bytes([packet[32], packet[33]]);
    (declared_size == packet.len() && protocol == PROTOCOL && packet_type == TYPE_STATE_ZONE)
        .then_some(packet[36])
}

#[must_use]
pub fn description(device: &ConfiguredDevice, zone_count: usize) -> ControllerDescription {
    let count = zone_count.max(1);
    let (zone_name, led_names) = if count <= 1 {
        ("RGB Light".to_string(), vec!["RGB Light".to_string()])
    } else {
        (
            "RGB Light Strip".to_string(),
            (0..count).map(|index| format!("LED {index}")).collect(),
        )
    };
    ControllerDescription {
        name: format!("{MANUFACTURER} {}", device.name),
        vendor: MANUFACTURER.into(),
        description: "LIFX Device".into(),
        device_type: DeviceType::Light,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec![zone_name],
        led_names,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

fn native_hsv(color: Rgb8) -> (u32, u8, u8) {
    let r = i32::from(color.r);
    let g = i32::from(color.g);
    let b = i32::from(color.b);
    let min = r.min(g).min(b);
    let max = r.max(g).max(b);
    let delta = max - min;
    if delta == 0 {
        return (u32::MAX, 0, color.r);
    }
    let mut hue = if r == max {
        (g - b) * 60 / delta
    } else if g == max {
        (b - r) * 60 / delta + 120
    } else {
        (r - g) * 60 / delta + 240
    };
    if hue < 0 {
        hue += 360;
    }
    let saturation = u8::try_from(((256 * delta - 8) / max).clamp(0, 255)).unwrap_or(255);
    let hue = u32::try_from(hue).unwrap_or_default();
    let value = u8::try_from(max).unwrap_or(255);
    (hue, saturation, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_model_and_location_are_preserved() {
        let device = ConfiguredDevice::new("192.0.2.1", "Strip", true, true).unwrap();
        assert_eq!(SETTINGS_KEY, "LIFXDevices");
        assert_eq!(device.location(), "IP: 192.0.2.1");
        assert_eq!(UDP_PORT, 56_700);
    }

    #[test]
    fn packet_header_matches_native_defaults_and_sequence() {
        let mut builder = PacketBuilder::new();
        let first = builder.get_color_zones();
        assert_eq!(first.len(), 38);
        assert_eq!(&first[0..4], &[38, 0, 0, 0x14]);
        assert_eq!(&first[4..8], &[2, 0, 0, 0]);
        assert_eq!(first[23], 1);
        assert_eq!(&first[32..34], &TYPE_GET_COLOR_ZONES.to_le_bytes());
        assert_eq!(builder.set_color(Rgb8::BLACK)[23], 2);
    }

    #[test]
    fn rgb_to_hsbk_uses_native_integer_scaling() {
        assert_eq!(
            Hsbk::from_rgb(Rgb8::new(255, 0, 0)),
            Hsbk {
                hue: 0,
                saturation: 65_025,
                brightness: 65_025,
                kelvin: 3500,
            }
        );
        assert_eq!(Hsbk::from_rgb(Rgb8::new(0, 255, 0)).hue, 21_840);
        assert_eq!(Hsbk::from_rgb(Rgb8::new(42, 42, 42)).hue, 65_354);
    }

    #[test]
    fn single_color_packet_offsets_are_exact() {
        let mut builder = PacketBuilder::new();
        let packet = builder.set_color(Rgb8::new(255, 0, 0));
        assert_eq!(packet.len(), 49);
        assert_eq!(&packet[32..34], &TYPE_SET_COLOR.to_le_bytes());
        assert_eq!(&packet[37..45], &[0, 0, 1, 254, 1, 254, 0xAC, 0x0D]);
        assert_eq!(&packet[45..49], &[0, 0, 0, 0]);
    }

    #[test]
    fn legacy_zone_packet_offsets_are_exact() {
        let mut builder = PacketBuilder::new();
        let packet = builder.set_zone_color(7, Rgb8::new(0, 0, 255));
        assert_eq!(packet.len(), 51);
        assert_eq!(packet[36], 7);
        assert_eq!(packet[37], 7);
        assert_eq!(packet[50], 1);
        assert_eq!(&packet[32..34], &TYPE_SET_COLOR_ZONES.to_le_bytes());
    }

    #[test]
    fn extended_packet_is_fixed_size_and_bounds_checked() {
        let mut builder = PacketBuilder::new();
        let packet = builder
            .set_extended_colors(&[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)])
            .unwrap();
        assert_eq!(packet.len(), 700);
        assert_eq!(packet[40], 1);
        assert_eq!(packet[41..43], [0, 0]);
        assert_eq!(packet[43], 2);
        assert!(
            builder
                .set_extended_colors(&vec![Rgb8::BLACK; MAX_EXTENDED_COLORS + 1])
                .is_err()
        );
    }

    #[test]
    fn state_zone_response_validation_is_strict() {
        let mut packet = vec![0_u8; 46];
        packet[0..2].copy_from_slice(&46_u16.to_le_bytes());
        packet[2] = 0;
        packet[3] = 0x04;
        packet[32..34].copy_from_slice(&TYPE_STATE_ZONE.to_le_bytes());
        packet[36] = 16;
        assert_eq!(parse_state_zone_count(&packet), Some(16));
        packet[32] = 0;
        assert_eq!(parse_state_zone_count(&packet), None);
    }

    #[test]
    fn model_shape_tracks_zone_count() {
        let single = ConfiguredDevice::new("host", "Bulb", false, false).unwrap();
        let single_model = description(&single, 1);
        assert_eq!(single_model.name, "LIFX Bulb");
        assert_eq!(single_model.zone_names, ["RGB Light"]);
        assert_eq!(single_model.led_names, ["RGB Light"]);
        let strip = ConfiguredDevice::new("host", "Strip", true, false).unwrap();
        let strip_model = description(&strip, 3);
        assert_eq!(strip_model.zone_names, ["RGB Light Strip"]);
        assert_eq!(strip_model.led_names, ["LED 0", "LED 1", "LED 2"]);
    }
}
