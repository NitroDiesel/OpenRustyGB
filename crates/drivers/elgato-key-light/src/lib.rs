#![forbid(unsafe_code)]

use std::io::{self, Write};

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};

pub const PORT: u16 = 9123;
pub const SETTINGS_KEY: &str = "ElgatoKeyLightDevices";
pub const HTTP_PATH: &str = "/elgato/lights";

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeyLightUpdate {
    pub brightness: u8,
    pub temperature: u16,
}

impl KeyLightUpdate {
    #[must_use]
    pub fn from_rgb(color: Rgb8) -> Self {
        let (hue, value) = rgb_to_native_hue_and_value(color);
        Self {
            brightness: value,
            temperature: hue_to_kelvin(hue),
        }
    }

    #[must_use]
    pub fn json_body(self) -> String {
        // nlohmann::json's default object representation is key-sorted, so preserve
        // the exact native serialization order rather than insertion order.
        format!(
            "{{\"lights\":[{{\"brightness\":{},\"on\":1,\"temperature\":{}}}],\"numberOfLights\":1}}",
            self.brightness, self.temperature
        )
    }

    #[must_use]
    pub fn request(self) -> Vec<u8> {
        let body = self.json_body();
        let request = format!(
            "PUT {HTTP_PATH} HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}\r\n\r\n",
            body.len()
        );
        let mut bytes = request.into_bytes();
        // Native passes string length + 1 to tcp_client_write(), including c_str()'s NUL.
        bytes.push(0);
        bytes
    }

    /// Writes the exact upstream HTTP request to an already-connected stream.
    ///
    /// # Errors
    ///
    /// Returns the underlying stream error when the full request cannot be written.
    pub fn apply<W: Write>(self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&self.request())
    }
}

#[must_use]
pub fn hue_to_kelvin(hue: i32) -> u16 {
    match hue {
        0..=60 => 2900,
        61..=120 => 4000,
        121..=180 => 5000,
        181..=240 => 6000,
        _ => 7000,
    }
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "Elgato KeyLight".into(),
        vendor: "Elgato".into(),
        description: "Elgato KeyLight Device".into(),
        device_type: DeviceType::Light,
        modes: vec![ModeDescription {
            name: "Static".into(),
            value: 0,
            // Native sets MODE_COLORS_PER_LED despite MODE_FLAG_HAS_MODE_SPECIFIC_COLOR.
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Keylight".into()],
        led_names: vec!["Keylight".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR,
    }
}

fn rgb_to_native_hue_and_value(color: Rgb8) -> (i32, u8) {
    let r = i32::from(color.r);
    let g = i32::from(color.g);
    let b = i32::from(color.b);
    let min = r.min(g).min(b);
    let max = r.max(g).max(b);
    let delta = max - min;
    if delta == 0 {
        return (-1, color.r);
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
    (hue, u8::try_from(max).expect("RGB maximum stays within u8"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_device_preserves_settings_and_location_verbatim() {
        let device = ConfiguredDevice::new("key-light.local");
        assert_eq!(device.ip, "key-light.local");
        assert_eq!(device.location(), "IP: key-light.local");
        assert_eq!(SETTINGS_KEY, "ElgatoKeyLightDevices");
    }

    #[test]
    fn native_hue_buckets_and_achromatic_fallback_are_exact() {
        assert_eq!(
            KeyLightUpdate::from_rgb(Rgb8::new(255, 0, 0)),
            KeyLightUpdate {
                brightness: 255,
                temperature: 2900
            }
        );
        assert_eq!(
            KeyLightUpdate::from_rgb(Rgb8::new(0, 255, 0)).temperature,
            4000
        );
        assert_eq!(
            KeyLightUpdate::from_rgb(Rgb8::new(0, 255, 255)).temperature,
            5000
        );
        assert_eq!(
            KeyLightUpdate::from_rgb(Rgb8::new(0, 0, 255)).temperature,
            6000
        );
        assert_eq!(
            KeyLightUpdate::from_rgb(Rgb8::new(255, 0, 255)).temperature,
            7000
        );
        assert_eq!(
            KeyLightUpdate::from_rgb(Rgb8::new(42, 42, 42)),
            KeyLightUpdate {
                brightness: 42,
                temperature: 7000
            }
        );
    }

    #[test]
    fn hue_bucket_boundaries_match_native_ranges() {
        assert_eq!(hue_to_kelvin(0), 2900);
        assert_eq!(hue_to_kelvin(60), 2900);
        assert_eq!(hue_to_kelvin(61), 4000);
        assert_eq!(hue_to_kelvin(120), 4000);
        assert_eq!(hue_to_kelvin(121), 5000);
        assert_eq!(hue_to_kelvin(180), 5000);
        assert_eq!(hue_to_kelvin(181), 6000);
        assert_eq!(hue_to_kelvin(240), 6000);
        assert_eq!(hue_to_kelvin(241), 7000);
        assert_eq!(hue_to_kelvin(-1), 7000);
    }

    #[test]
    fn request_is_byte_for_byte_native_shape_including_trailing_nul() {
        let update = KeyLightUpdate {
            brightness: 255,
            temperature: 2900,
        };
        let body = "{\"lights\":[{\"brightness\":255,\"on\":1,\"temperature\":2900}],\"numberOfLights\":1}";
        let expected = format!(
            "PUT /elgato/lights HTTP/1.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}\r\n\r\n\0",
            body.len()
        );
        assert_eq!(update.request(), expected.into_bytes());
    }

    #[test]
    fn apply_propagates_transport_failures() {
        struct FailingWriter;
        impl Write for FailingWriter {
            fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "test failure"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let error = KeyLightUpdate::from_rgb(Rgb8::new(1, 2, 3))
            .apply(&mut FailingWriter)
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn model_preserves_native_single_static_light_shape() {
        let model = description();
        assert_eq!(model.name, "Elgato KeyLight");
        assert_eq!(model.device_type, DeviceType::Light);
        assert_eq!(model.modes.len(), 1);
        assert_eq!(model.modes[0].name, "Static");
        assert_eq!(model.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(model.zone_names, ["Keylight"]);
        assert_eq!(model.led_names, ["Keylight"]);
    }
}
