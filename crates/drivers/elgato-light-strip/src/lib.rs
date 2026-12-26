#![forbid(unsafe_code)]

use std::io::{self, Write};

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};

pub const PORT: u16 = 9123;
pub const SETTINGS_KEY: &str = "ElgatoLightStripDevices";
pub const ACCESSORY_INFO_PATH: &str = "/elgato/accessory-info";
pub const LIGHTS_PATH: &str = "/elgato/lights";
pub const UPDATE_DELAY_MS: u64 = 150;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfiguredDevice {
    pub ip: String,
}

impl ConfiguredDevice {
    #[must_use]
    pub fn new(ip: impl Into<String>) -> Self {
        Self { ip: ip.into() }
    }

    #[must_use]
    pub fn location(&self) -> String {
        format!("IP: {}", self.ip)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessoryInfo {
    pub firmware_version: String,
    pub serial_number: String,
    pub display_name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessoryInfoRequest(Vec<u8>);

impl AccessoryInfoRequest {
    #[must_use]
    pub fn new() -> Self {
        let mut bytes = format!(
            "GET {ACCESSORY_INFO_PATH} HTTP/1.1\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n"
        )
        .into_bytes();
        bytes.push(0);
        Self(bytes)
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// Writes the exact native accessory-info request to an already-connected stream.
    ///
    /// # Errors
    ///
    /// Returns the underlying stream error when the request cannot be written fully.
    pub fn apply<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&self.0)
    }
}

impl Default for AccessoryInfoRequest {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LightStripUpdate {
    pub hue: u16,
    pub saturation: u8,
    pub brightness: u8,
}

impl LightStripUpdate {
    #[must_use]
    pub fn from_rgb(color: Rgb8, brightness: u8) -> Self {
        let (hue, saturation) = rgb_to_native_hsv(color);
        Self {
            hue: hue.min(360),
            saturation: saturation.min(100),
            brightness: if brightness > 100 { 100 } else { brightness },
        }
    }

    #[must_use]
    pub fn json_body(self) -> String {
        format!(
            "{{\"lights\":[{{\"brightness\":{},\"hue\":{},\"on\":1,\"saturation\":{}}}],\"numberOfLights\":1}}",
            self.brightness, self.hue, self.saturation
        )
    }

    #[must_use]
    pub fn request(self) -> Vec<u8> {
        let body = self.json_body();
        let mut bytes = format!(
            "PUT {LIGHTS_PATH} HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}\r\n\r\n",
            body.len()
        )
        .into_bytes();
        bytes.push(0);
        bytes
    }

    /// Writes the exact native light update to an already-connected stream.
    ///
    /// # Errors
    ///
    /// Returns the underlying stream error when the request cannot be written fully.
    pub fn apply<W: Write>(self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&self.request())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LightStripState {
    brightness: u8,
}

impl Default for LightStripState {
    fn default() -> Self {
        Self { brightness: 100 }
    }
}

impl LightStripState {
    #[must_use]
    pub const fn brightness(self) -> u8 {
        self.brightness
    }

    #[must_use]
    pub fn prepare_update(&mut self, color: Rgb8, next_brightness: u8) -> LightStripUpdate {
        let update = LightStripUpdate::from_rgb(color, self.brightness);
        self.brightness = next_brightness.min(100);
        update
    }
}

#[must_use]
pub fn description(name: &str) -> ControllerDescription {
    ControllerDescription {
        name: name.into(),
        vendor: "Elgato".into(),
        description: "Elgato LightStrip Device".into(),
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
        zone_names: vec!["Lightstrip".into()],
        led_names: vec!["Lightstrip".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[must_use]
pub fn parse_accessory_info_response(response: &str) -> Option<AccessoryInfo> {
    let body = response
        .split_once("\r\n\r\n")
        .map_or(response, |(_, body)| body)
        .trim_matches(['\r', '\n', '\0']);
    Some(AccessoryInfo {
        firmware_version: json_string_field(body, "firmwareVersion")?,
        serial_number: json_string_field(body, "serialNumber")?,
        display_name: json_string_field(body, "displayName")?,
    })
}

fn json_string_field(body: &str, key: &str) -> Option<String> {
    let marker = format!("\"{key}\"");
    let after_key = body.split_once(&marker)?.1;
    let after_colon = after_key.split_once(':')?.1.trim_start();
    let value = after_colon.strip_prefix('"')?;
    let end = value.find('"')?;
    Some(value[..end].to_owned())
}

fn rgb_to_native_hsv(color: Rgb8) -> (u16, u8) {
    let r = i32::from(color.r);
    let g = i32::from(color.g);
    let b = i32::from(color.b);
    let min = r.min(g).min(b);
    let max = r.max(g).max(b);
    let delta = max - min;
    if delta == 0 {
        return (u16::MAX, 0);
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
    let saturation = u8::try_from(((256 * delta - 8) / max).clamp(0, 255))
        .expect("native saturation is clamped to u8 range");
    (
        u16::try_from(hue).expect("native hue is non-negative and below 360"),
        saturation,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_device_and_settings_key_are_preserved() {
        let device = ConfiguredDevice::new("light-strip.local");
        assert_eq!(device.location(), "IP: light-strip.local");
        assert_eq!(SETTINGS_KEY, "ElgatoLightStripDevices");
        assert_eq!(PORT, 9123);
    }

    #[test]
    fn accessory_request_matches_native_shape_including_nul() {
        let expected = "GET /elgato/accessory-info HTTP/1.1\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n\0";
        assert_eq!(AccessoryInfoRequest::new().bytes(), expected.as_bytes());
    }

    #[test]
    fn accessory_response_extracts_native_metadata_fields() {
        let response = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n{\"displayName\":\"Desk Strip\",\"firmwareVersion\":\"1.2.3\",\"serialNumber\":\"ABC123\"}\r\n";
        assert_eq!(
            parse_accessory_info_response(response),
            Some(AccessoryInfo {
                firmware_version: "1.2.3".into(),
                serial_number: "ABC123".into(),
                display_name: "Desk Strip".into(),
            })
        );
        assert!(parse_accessory_info_response("HTTP/1.1 500\r\n\r\n{}").is_none());
    }

    #[test]
    fn rgb_conversion_and_native_clamps_are_preserved() {
        assert_eq!(LightStripUpdate::from_rgb(Rgb8::new(255, 0, 0), 100).hue, 0);
        assert_eq!(
            LightStripUpdate::from_rgb(Rgb8::new(0, 255, 0), 100).hue,
            120
        );
        assert_eq!(LightStripUpdate::from_rgb(Rgb8::new(1, 1, 1), 100).hue, 360);
        assert_eq!(
            LightStripUpdate::from_rgb(Rgb8::new(255, 0, 0), 100).saturation,
            100
        );
        assert_eq!(LightStripUpdate::from_rgb(Rgb8::BLACK, 255).brightness, 100);
    }

    #[test]
    fn request_is_byte_exact_and_key_sorted() {
        let update = LightStripUpdate {
            hue: 30,
            saturation: 40,
            brightness: 50,
        };
        let body = "{\"lights\":[{\"brightness\":50,\"hue\":30,\"on\":1,\"saturation\":40}],\"numberOfLights\":1}";
        let expected = format!(
            "PUT /elgato/lights HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}\r\n\r\n\0",
            body.len()
        );
        assert_eq!(update.request(), expected.into_bytes());
    }

    #[test]
    fn brightness_order_is_preserved_without_uninitialized_state() {
        let mut state = LightStripState::default();
        let first = state.prepare_update(Rgb8::new(1, 2, 3), 25);
        assert_eq!(first.brightness, 100);
        assert_eq!(state.brightness(), 25);
        let second = state.prepare_update(Rgb8::new(1, 2, 3), 80);
        assert_eq!(second.brightness, 25);
        assert_eq!(state.brightness(), 80);
    }

    #[test]
    fn model_matches_native_shape() {
        let model = description("Elgato Light Strip");
        assert_eq!(model.device_type, DeviceType::LedStrip);
        assert_eq!(model.modes.len(), 1);
        assert_eq!(model.zone_names, ["Lightstrip"]);
        assert_eq!(model.led_names, ["Lightstrip"]);
        assert_eq!(model.modes[0].brightness.unwrap().current, 100);
    }

    #[test]
    fn apply_propagates_writer_failure() {
        struct FailingWriter;
        impl Write for FailingWriter {
            fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "test"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let error = LightStripUpdate::from_rgb(Rgb8::new(1, 2, 3), 100)
            .apply(&mut FailingWriter)
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    }
}
