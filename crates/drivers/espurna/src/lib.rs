#![forbid(unsafe_code)]

use std::fmt;
use std::io::{self, Write};

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};

pub const SETTINGS_KEY: &str = "EspurnaDevices";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfiguredDevice {
    pub host: String,
    pub port: String,
    pub api_key: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidConfiguration {
    EmptyHost,
    EmptyPort,
    EmptyApiKey,
}

impl fmt::Display for InvalidConfiguration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyHost => f.write_str("Espurna host must not be empty"),
            Self::EmptyPort => f.write_str("Espurna port must not be empty"),
            Self::EmptyApiKey => f.write_str("Espurna API key must not be empty"),
        }
    }
}

impl std::error::Error for InvalidConfiguration {}

impl ConfiguredDevice {
    /// Creates one configured Espurna target.
    ///
    /// # Errors
    /// Returns an error when a native-required field is absent. Upstream would
    /// otherwise pass a null/empty C string into its parser or TCP helper.
    pub fn new(
        host: impl Into<String>,
        port: impl Into<String>,
        api_key: impl Into<String>,
    ) -> Result<Self, InvalidConfiguration> {
        let device = Self {
            host: host.into(),
            port: port.into(),
            api_key: api_key.into(),
        };
        if device.host.is_empty() {
            return Err(InvalidConfiguration::EmptyHost);
        }
        if device.port.is_empty() {
            return Err(InvalidConfiguration::EmptyPort);
        }
        if device.api_key.is_empty() {
            return Err(InvalidConfiguration::EmptyApiKey);
        }
        Ok(device)
    }

    #[must_use]
    pub fn location(&self) -> String {
        format!("TCP: {}:{}", self.host, self.port)
    }

    #[must_use]
    pub fn socket_target(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorUpdate(pub Rgb8);

impl ColorUpdate {
    #[must_use]
    pub fn request(self, device: &ConfiguredDevice) -> Vec<u8> {
        format!(
            "GET /api/rgb?apikey={}&value=%23{:02X}{:02X}{:02X} HTTP/1.1\r\nHost: {}\r\n\r\n",
            device.api_key, self.0.r, self.0.g, self.0.b, device.host
        )
        .into_bytes()
    }

    /// Writes the exact native request to an already-connected stream.
    ///
    /// # Errors
    /// Returns the underlying stream error.
    pub fn apply<W: Write>(self, writer: &mut W, device: &ConfiguredDevice) -> io::Result<()> {
        writer.write_all(&self.request(device))
    }
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "Espurna".into(),
        vendor: String::new(),
        description: "Espurna Device".into(),
        device_type: DeviceType::Light,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["RGB Light".into()],
        led_names: vec!["RGB Light".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configured_device_preserves_native_location_shape() {
        let device = ConfiguredDevice::new("espurna.local", "80", "secret").unwrap();
        assert_eq!(device.location(), "TCP: espurna.local:80");
        assert_eq!(device.socket_target(), "espurna.local:80");
        assert_eq!(SETTINGS_KEY, "EspurnaDevices");
    }

    #[test]
    fn malformed_native_required_fields_are_rejected() {
        assert_eq!(
            ConfiguredDevice::new("", "80", "key").unwrap_err(),
            InvalidConfiguration::EmptyHost
        );
        assert_eq!(
            ConfiguredDevice::new("host", "", "key").unwrap_err(),
            InvalidConfiguration::EmptyPort
        );
        assert_eq!(
            ConfiguredDevice::new("host", "80", "").unwrap_err(),
            InvalidConfiguration::EmptyApiKey
        );
    }

    #[test]
    fn http_request_matches_native_bytes_exactly() {
        let device = ConfiguredDevice::new("192.0.2.10", "8080", "abc123").unwrap();
        let request = ColorUpdate(Rgb8::new(0x0A, 0xB0, 0xFF)).request(&device);
        assert_eq!(
            request,
            b"GET /api/rgb?apikey=abc123&value=%230AB0FF HTTP/1.1\r\nHost: 192.0.2.10\r\n\r\n"
        );
    }

    #[test]
    fn apply_propagates_transport_failure() {
        struct FailingWriter;
        impl Write for FailingWriter {
            fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "test"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let device = ConfiguredDevice::new("host", "80", "key").unwrap();
        let error = ColorUpdate(Rgb8::BLACK)
            .apply(&mut FailingWriter, &device)
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    }

    #[test]
    fn model_preserves_native_single_direct_light() {
        let model = description();
        assert_eq!(model.name, "Espurna");
        assert_eq!(model.vendor, "");
        assert_eq!(model.device_type, DeviceType::Light);
        assert_eq!(model.modes.len(), 1);
        assert_eq!(model.modes[0].name, "Direct");
        assert_eq!(model.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(model.zone_names, ["RGB Light"]);
        assert_eq!(model.led_names, ["RGB Light"]);
    }
}
