#![forbid(unsafe_code)]

use std::fmt;
use std::io::{self, Read, Write};

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};

pub const PORT: u16 = 9999;
pub const SETTINGS_KEY: &str = "KasaSmartDevices";
pub const MAX_CONNECTION_ATTEMPTS: usize = 3;
pub const RECEIVE_BUFFER_SIZE: usize = 4096;
pub const SYSTEM_INFO_QUERY: &str = "{\"system\": {\"get_sysinfo\": {}}}";
pub const RAINBOW_COMMAND: &str = "{\"smartlife.iot.lighting_effect\":{\"set_lighting_effect\":{\"custom\":0,\"direction\":1,\"duration\":0,\"enable\":1,\"expansion_strategy\":1,\"name\":\"Rainbow\",\"repeat_times\":0,\"segments\":[0],\"sequence\":[[0,100,100],[100,100,100],[200,100,100],[300,100,100]],\"spread\":12,\"transition\":1500,\"type\":\"sequence\"}}}}";

const LIGHT_OFF_COMMAND: &str = "{\"smartlife.iot.smartbulb.lightingservice\": {\"transition_light_state\": {\"transition_period\": 0, \"on_off\":0, \"mode\":\"normal\"}}}";
const STRIP_OFF_COMMAND: &str = "{\"smartlife.iot.lightStrip\": {\"set_light_state\": {\"transition\": 0, \"on_off\":0, \"mode\":\"normal\"}}}";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfiguredDevice {
    pub ip: String,
    pub name: String,
}

impl ConfiguredDevice {
    #[must_use]
    pub fn new(ip: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            ip: ip.into(),
            name: name.into(),
        }
    }

    #[must_use]
    pub fn location(&self) -> String {
        format!("IP: {}", self.ip)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KasaType {
    Kl420,
    OtherLedStrip,
    Light,
}

impl KasaType {
    #[must_use]
    pub const fn device_type(self) -> DeviceType {
        match self {
            Self::Light => DeviceType::Light,
            Self::Kl420 | Self::OtherLedStrip => DeviceType::LedStrip,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SystemInfo {
    pub kasa_type: KasaType,
    pub firmware_version: String,
    pub model: String,
    pub device_id: String,
}

impl SystemInfo {
    /// Parses and validates the subset of Kasa `get_sysinfo` used by the native detector.
    ///
    /// # Errors
    ///
    /// Returns [`ParseError`] when required fields are absent, the device is not a color
    /// smart bulb, or a quoted JSON string is malformed.
    pub fn parse(json: &str) -> Result<Self, ParseError> {
        let device_type = extract_string(json, "type")
            .or_else(|| extract_string(json, "mic_type"))
            .ok_or(ParseError::Missing("type/mic_type"))?;
        if !device_type.to_ascii_lowercase().contains("smartbulb") {
            return Err(ParseError::NotSmartBulb);
        }
        if let Some(is_color) = extract_integer(json, "is_color")
            && is_color != 1
        {
            return Err(ParseError::NotColorCapable);
        }
        let model = extract_string(json, "model").ok_or(ParseError::Missing("model"))?;
        let firmware_version =
            extract_string(json, "sw_ver").ok_or(ParseError::Missing("sw_ver"))?;
        let device_id = extract_string(json, "deviceId").ok_or(ParseError::Missing("deviceId"))?;
        let kasa_type = if model.contains("KL420") {
            KasaType::Kl420
        } else if model.contains("KL4") {
            KasaType::OtherLedStrip
        } else {
            KasaType::Light
        };
        Ok(Self {
            kasa_type,
            firmware_version,
            model,
            device_id,
        })
    }

    #[must_use]
    pub fn version(&self) -> String {
        format!("{} {}", self.model, self.firmware_version)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseError {
    Missing(&'static str),
    NotSmartBulb,
    NotColorCapable,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(field) => write!(f, "missing Kasa system-info field {field}"),
            Self::NotSmartBulb => f.write_str("Kasa device type is not a smart bulb"),
            Self::NotColorCapable => f.write_str("Kasa smart bulb does not support color"),
        }
    }
}

impl std::error::Error for ParseError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KasaMode {
    Direct,
    Off,
    Rainbow,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Command {
    plaintext: String,
}

impl Command {
    #[must_use]
    pub fn system_info() -> Self {
        Self {
            plaintext: SYSTEM_INFO_QUERY.into(),
        }
    }

    #[must_use]
    pub fn off(kasa_type: KasaType) -> Self {
        let plaintext = match kasa_type {
            KasaType::Light => LIGHT_OFF_COMMAND,
            KasaType::Kl420 | KasaType::OtherLedStrip => STRIP_OFF_COMMAND,
        };
        Self {
            plaintext: plaintext.into(),
        }
    }

    #[must_use]
    pub fn rainbow() -> Self {
        Self {
            plaintext: RAINBOW_COMMAND.into(),
        }
    }

    #[must_use]
    pub fn direct(kasa_type: KasaType, color: Rgb8) -> Self {
        if color == Rgb8::BLACK {
            return Self::off(kasa_type);
        }
        let (hue, saturation_255, value_255) = rgb_to_native_hsv(color);
        let saturation = u32::from(saturation_255) * 100 / 255;
        let brightness = u32::from(value_255) * 100 / 255;
        let plaintext = match kasa_type {
            KasaType::Light => format!(
                "{{\"smartlife.iot.smartbulb.lightingservice\": {{\"transition_light_state\": {{\"transition_period\": 0, \"on_off\":1, \"mode\":\"normal\", \"hue\": {hue}, \"saturation\": {saturation}, \"brightness\": {brightness}, \"color_temp\": 0}}}}}}"
            ),
            KasaType::Kl420 | KasaType::OtherLedStrip => format!(
                "{{\"smartlife.iot.lightStrip\": {{\"set_light_state\": {{\"transition\": 0, \"on_off\":1, \"mode\":\"normal\", \"hue\": {hue}, \"saturation\": {saturation}, \"brightness\": {brightness}, \"color_temp\": 0}}}}}}"
            ),
        };
        Self { plaintext }
    }

    #[must_use]
    pub fn plaintext(&self) -> &str {
        &self.plaintext
    }

    #[must_use]
    pub fn encrypted(&self) -> Vec<u8> {
        encrypt(&self.plaintext)
    }

    /// Sends one framed Kasa command and reads/decrypts one response.
    ///
    /// # Errors
    ///
    /// Returns an I/O error for write/read failures or invalid response framing.
    ///
    /// # Panics
    ///
    /// Panics only on targets where a `u32` response length cannot fit in `usize`.
    pub fn exchange<S: Read + Write>(&self, stream: &mut S) -> io::Result<String> {
        stream.write_all(&self.encrypted())?;
        let mut prefix = [0_u8; 4];
        stream.read_exact(&mut prefix)?;
        let length = usize::try_from(u32::from_be_bytes(prefix)).expect("u32 fits usize");
        if length > RECEIVE_BUFFER_SIZE.saturating_sub(4) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Kasa response too large",
            ));
        }
        let mut encrypted = vec![0_u8; length];
        stream.read_exact(&mut encrypted)?;
        Ok(String::from_utf8_lossy(&decrypt(&encrypted)).into_owned())
    }
}

#[must_use]
/// Encrypts one Kasa plaintext command using the native rolling-XOR framing.
///
/// # Panics
///
/// Panics if a single command exceeds `u32::MAX` bytes, which cannot be represented by
/// the Kasa wire protocol's four-byte length prefix.
pub fn encrypt(request: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(request.len() + 4);
    let len = u32::try_from(request.len()).expect("Kasa request length fits u32");
    out.extend_from_slice(&len.to_be_bytes());
    let mut key = 0xAB_u8;
    for byte in request.bytes() {
        key ^= byte;
        out.push(key);
    }
    out
}

#[must_use]
pub fn decrypt(encrypted: &[u8]) -> Vec<u8> {
    let mut key = 0xAB_u8;
    encrypted
        .iter()
        .map(|&byte| {
            let plain = key ^ byte;
            key = byte;
            plain
        })
        .collect()
}

#[must_use]
pub fn description(name: &str, kasa_type: KasaType) -> ControllerDescription {
    let mut modes = vec![ModeDescription {
        name: "Direct".into(),
        value: 0,
        color_mode: ModeColorMode::PerLed,
        speed: None,
        brightness: None,
    }];
    if kasa_type == KasaType::Kl420 {
        modes.push(ModeDescription {
            name: "Rainbow".into(),
            value: 2,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        });
    }
    modes.push(ModeDescription {
        name: "Off".into(),
        value: 1,
        color_mode: ModeColorMode::None,
        speed: None,
        brightness: None,
    });
    ControllerDescription {
        name: format!("Kasa Smart {name}"),
        vendor: "Kasa Smart".into(),
        description: "Kasa Smart Device".into(),
        device_type: kasa_type.device_type(),
        modes,
        zone_names: vec!["RGB Light".into()],
        led_names: vec!["RGB Light".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS),
    }
}

fn extract_string(input: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut rest = input.get(input.find(&needle)? + needle.len()..)?;
    rest = rest.get(rest.find(':')? + 1..)?.trim_start();
    rest = rest.strip_prefix('"')?;
    let mut value = String::new();
    let mut escaped = false;
    for c in rest.chars() {
        if escaped {
            value.push(c);
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == '"' {
            return Some(value);
        } else {
            value.push(c);
        }
    }
    None
}

fn extract_integer(input: &str, key: &str) -> Option<i64> {
    let needle = format!("\"{key}\"");
    let mut rest = input.get(input.find(&needle)? + needle.len()..)?;
    rest = rest.get(rest.find(':')? + 1..)?.trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '-')
        .unwrap_or(rest.len());
    rest.get(..end)?.parse().ok()
}

fn rgb_to_native_hsv(color: Rgb8) -> (u32, u8, u8) {
    let r = i32::from(color.r);
    let g = i32::from(color.g);
    let b = i32::from(color.b);
    let min = r.min(g).min(b);
    let max = r.max(g).max(b);
    let delta = max - min;
    if delta == 0 {
        return (0, 0, color.r);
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
    let saturation = (256 * delta - 8) / max;
    (
        u32::try_from(hue).expect("native hue is non-negative"),
        u8::try_from(saturation).expect("native saturation is within u8"),
        color.r.max(color.g).max(color.b),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn configured_device_preserves_settings_fields() {
        let device = ConfiguredDevice::new("192.0.2.10", "Desk Lamp");
        assert_eq!(SETTINGS_KEY, "KasaSmartDevices");
        assert_eq!(device.location(), "IP: 192.0.2.10");
        assert_eq!(device.name, "Desk Lamp");
    }

    #[test]
    fn xor_framing_round_trips_and_matches_known_prefix() {
        let encrypted = encrypt("abc");
        assert_eq!(&encrypted[..4], &[0, 0, 0, 3]);
        assert_eq!(&encrypted[4..], &[0xCA, 0xA8, 0xCB]);
        assert_eq!(decrypt(&encrypted[4..]), b"abc");
    }

    #[test]
    fn system_info_classification_matches_native_rules() {
        let base = |model: &str, type_key: &str| {
            format!(
                "{{\"system\":{{\"get_sysinfo\":{{\"{type_key}\":\"IOT.SMARTBULB\",\"is_color\":1,\"model\":\"{model}\",\"sw_ver\":\"1.2.3\",\"deviceId\":\"abc\"}}}}}}"
            )
        };
        assert_eq!(
            SystemInfo::parse(&base("KL420L5", "type"))
                .unwrap()
                .kasa_type,
            KasaType::Kl420
        );
        assert_eq!(
            SystemInfo::parse(&base("KL430", "mic_type"))
                .unwrap()
                .kasa_type,
            KasaType::OtherLedStrip
        );
        assert_eq!(
            SystemInfo::parse(&base("KL130", "type")).unwrap().kasa_type,
            KasaType::Light
        );
    }

    #[test]
    fn system_info_rejects_non_bulb_and_non_color() {
        let non_bulb =
            "{\"type\":\"IOT.SMARTPLUG\",\"model\":\"X\",\"sw_ver\":\"1\",\"deviceId\":\"a\"}";
        assert_eq!(SystemInfo::parse(non_bulb), Err(ParseError::NotSmartBulb));
        let mono = "{\"type\":\"SMARTBULB\",\"is_color\":0,\"model\":\"X\",\"sw_ver\":\"1\",\"deviceId\":\"a\"}";
        assert_eq!(SystemInfo::parse(mono), Err(ParseError::NotColorCapable));
    }

    #[test]
    fn direct_commands_preserve_native_hsv_scaling_and_black_off_hack() {
        assert!(
            Command::direct(KasaType::Light, Rgb8::new(255, 0, 0))
                .plaintext()
                .contains("\"hue\": 0, \"saturation\": 100, \"brightness\": 100")
        );
        assert_eq!(
            Command::direct(KasaType::Light, Rgb8::BLACK),
            Command::off(KasaType::Light)
        );
        assert!(
            Command::direct(KasaType::OtherLedStrip, Rgb8::new(0, 255, 0))
                .plaintext()
                .contains("smartlife.iot.lightStrip")
        );
    }

    #[test]
    fn command_constants_and_mode_shape_are_exact() {
        assert_eq!(Command::system_info().plaintext(), SYSTEM_INFO_QUERY);
        assert_eq!(Command::rainbow().plaintext(), RAINBOW_COMMAND);
        let kl420 = description("Strip", KasaType::Kl420);
        assert_eq!(kl420.device_type, DeviceType::LedStrip);
        assert_eq!(
            kl420
                .modes
                .iter()
                .map(|m| m.name.as_str())
                .collect::<Vec<_>>(),
            ["Direct", "Rainbow", "Off"]
        );
        let light = description("Bulb", KasaType::Light);
        assert_eq!(light.device_type, DeviceType::Light);
        assert_eq!(
            light
                .modes
                .iter()
                .map(|m| m.name.as_str())
                .collect::<Vec<_>>(),
            ["Direct", "Off"]
        );
        assert_eq!(light.zone_names, ["RGB Light"]);
    }

    #[test]
    fn exchange_reads_exact_framed_response() {
        struct Duplex {
            read: Cursor<Vec<u8>>,
            written: Vec<u8>,
        }
        impl Read for Duplex {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.read.read(buf)
            }
        }
        impl Write for Duplex {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.written.extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let response = "{\"ok\":1}";
        let mut io = Duplex {
            read: Cursor::new(encrypt(response)),
            written: Vec::new(),
        };
        let command = Command::system_info();
        assert_eq!(command.exchange(&mut io).unwrap(), response);
        assert_eq!(io.written, command.encrypted());
    }

    #[test]
    fn exchange_propagates_short_response() {
        let mut cursor = Cursor::new(vec![0, 0, 0, 5, 1, 2]);
        assert_eq!(
            Command::system_info()
                .exchange(&mut cursor)
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof
        );
    }
}
