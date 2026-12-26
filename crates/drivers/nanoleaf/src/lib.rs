#![forbid(unsafe_code)]

use std::fmt;
use std::fmt::Write as _;
use std::io::{self, BufRead, BufReader, Read, Write};

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};
use serde_json::{Value, json};

pub const SETTINGS_KEY: &str = "NanoleafDevices";
pub const DIRECT_EFFECT_NAME: &str = "*Dynamic*";
pub const LIGHT_PANELS_MODEL: &str = "NL22";
pub const CANVAS_MODEL: &str = "NL29";
pub const SHAPES_MODEL: &str = "NL42";
pub const LINES_MODEL: &str = "NL59";
pub const V2_EXTERNAL_CONTROL_PORT: u16 = 60_222;
// Bound the entire HTTP response, including headers, independently of the
// device's advertised content length. The transport also sets an I/O timeout.
const MAX_HTTP_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfiguredDevice {
    pub address: String,
    pub port: u16,
    pub auth_token: String,
}

impl ConfiguredDevice {
    /// Creates a settings-defined Nanoleaf target.
    ///
    /// # Errors
    /// Returns an error when the address or token is empty, or the port is zero.
    pub fn new(
        address: impl Into<String>,
        port: u16,
        auth_token: impl Into<String>,
    ) -> Result<Self, InvalidConfiguration> {
        let address = address.into();
        let auth_token = auth_token.into();
        if address.is_empty() {
            return Err(InvalidConfiguration::EmptyAddress);
        }
        if port == 0 {
            return Err(InvalidConfiguration::ZeroPort);
        }
        if auth_token.is_empty() {
            return Err(InvalidConfiguration::EmptyAuthToken);
        }
        Ok(Self {
            address,
            port,
            auth_token,
        })
    }

    #[must_use]
    pub fn location(&self) -> String {
        format!("{}:{}", self.address, self.port)
    }

    #[must_use]
    pub fn api_root(&self) -> String {
        format!("/api/v1/{}", self.auth_token)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidConfiguration {
    EmptyAddress,
    ZeroPort,
    EmptyAuthToken,
}

impl fmt::Display for InvalidConfiguration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAddress => f.write_str("Nanoleaf address cannot be empty"),
            Self::ZeroPort => f.write_str("Nanoleaf port cannot be zero"),
            Self::EmptyAuthToken => f.write_str("Nanoleaf auth token cannot be empty"),
        }
    }
}

impl std::error::Error for InvalidConfiguration {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    LightPanels,
    Canvas,
    Shapes,
    Lines,
    Unsupported,
}

impl Model {
    #[must_use]
    pub fn from_native_name(name: &str) -> Self {
        match name {
            LIGHT_PANELS_MODEL => Self::LightPanels,
            CANVAS_MODEL => Self::Canvas,
            SHAPES_MODEL => Self::Shapes,
            LINES_MODEL => Self::Lines,
            _ => Self::Unsupported,
        }
    }

    #[must_use]
    pub const fn external_version(self) -> Option<ExternalVersion> {
        match self {
            Self::LightPanels => Some(ExternalVersion::V1),
            Self::Canvas | Self::Shapes | Self::Lines => Some(ExternalVersion::V2),
            Self::Unsupported => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExternalVersion {
    V1,
    V2,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceInfo {
    pub name: String,
    pub serial: String,
    pub manufacturer: String,
    pub firmware_version: String,
    pub model_name: String,
    pub brightness: u8,
    pub selected_effect: String,
    pub effects: Vec<String>,
    pub panel_ids: Vec<u16>,
}

#[derive(Debug)]
pub enum ParseError {
    Json(serde_json::Error),
    Missing(&'static str),
    Invalid(&'static str),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "invalid Nanoleaf JSON: {error}"),
            Self::Missing(field) => write!(f, "Nanoleaf response is missing {field}"),
            Self::Invalid(field) => write!(f, "Nanoleaf response has invalid {field}"),
        }
    }
}

impl std::error::Error for ParseError {}

impl From<serde_json::Error> for ParseError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

impl DeviceInfo {
    /// Parses the fields consumed by the pinned native constructor.
    ///
    /// # Errors
    /// Returns an error when required fields are absent or have an incompatible type/range.
    pub fn from_json(body: &str) -> Result<Self, ParseError> {
        let data: Value = serde_json::from_str(body)?;
        let text = |key: &'static str| -> Result<String, ParseError> {
            data.get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or(ParseError::Missing(key))
        };
        let brightness = data
            .pointer("/state/brightness/value")
            .and_then(Value::as_u64)
            .ok_or(ParseError::Missing("state.brightness.value"))?;
        let brightness =
            u8::try_from(brightness).map_err(|_| ParseError::Invalid("state.brightness.value"))?;
        let selected_effect = data
            .pointer("/effects/select")
            .and_then(Value::as_str)
            .ok_or(ParseError::Missing("effects.select"))?
            .to_owned();
        let effects = data
            .pointer("/effects/effectsList")
            .and_then(Value::as_array)
            .ok_or(ParseError::Missing("effects.effectsList"))?
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .map(str::to_owned)
                    .ok_or(ParseError::Invalid("effects.effectsList"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let panel_ids = data
            .pointer("/panelLayout/layout/positionData")
            .and_then(Value::as_array)
            .ok_or(ParseError::Missing("panelLayout.layout.positionData"))?
            .iter()
            .map(|value| {
                let id = value
                    .get("panelId")
                    .and_then(Value::as_u64)
                    .ok_or(ParseError::Invalid("panelId"))?;
                u16::try_from(id).map_err(|_| ParseError::Invalid("panelId"))
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self {
            name: text("name")?,
            serial: text("serialNo")?,
            manufacturer: text("manufacturer")?,
            firmware_version: text("firmwareVersion")?,
            model_name: text("model")?,
            brightness,
            selected_effect,
            effects,
            panel_ids,
        })
    }

    #[must_use]
    pub fn model(&self) -> Model {
        Model::from_native_name(&self.model_name)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HttpRequest {
    pub method: &'static str,
    pub path: String,
    pub body: Option<String>,
}

impl HttpRequest {
    #[must_use]
    pub fn metadata(device: &ConfiguredDevice) -> Self {
        Self {
            method: "GET",
            path: device.api_root(),
            body: None,
        }
    }

    #[must_use]
    pub fn pair() -> Self {
        Self {
            method: "POST",
            path: "/api/v1/new".into(),
            body: None,
        }
    }

    #[must_use]
    pub fn unpair(device: &ConfiguredDevice) -> Self {
        Self {
            method: "DELETE",
            path: device.api_root(),
            body: None,
        }
    }

    #[must_use]
    pub fn start_external(device: &ConfiguredDevice, version: ExternalVersion) -> Self {
        let version = match version {
            ExternalVersion::V1 => "v1",
            ExternalVersion::V2 => "v2",
        };
        Self {
            method: "PUT",
            path: format!("{}/effects", device.api_root()),
            body: Some(
                json!({"write":{"animType":"extControl","command":"display","extControlVersion":version}})
                    .to_string(),
            ),
        }
    }

    #[must_use]
    pub fn select_effect(device: &ConfiguredDevice, effect: &str) -> Self {
        Self {
            method: "PUT",
            path: format!("{}/effects", device.api_root()),
            body: Some(json!({"select":effect}).to_string()),
        }
    }

    #[must_use]
    pub fn brightness(device: &ConfiguredDevice, brightness: u8) -> Self {
        Self {
            method: "PUT",
            path: format!("{}/state", device.api_root()),
            body: Some(json!({"brightness":{"value":brightness}}).to_string()),
        }
    }

    #[must_use]
    pub fn wire_bytes(&self, host: &str) -> Vec<u8> {
        let mut request = format!("{} {} HTTP/1.1\r\nHost: {host}\r\n", self.method, self.path);
        if let Some(body) = &self.body {
            write!(
                request,
                "Content-Type: application/json\r\nContent-Length: {}\r\n",
                body.len()
            )
            .expect("writing to String cannot fail");
        }
        request.push_str("Connection: close\r\n\r\n");
        if let Some(body) = &self.body {
            request.push_str(body);
        }
        request.into_bytes()
    }

    /// Sends a request through an already-connected stream and returns status/body.
    ///
    /// # Errors
    /// Returns an I/O error for transport failures or invalid HTTP status framing.
    pub fn apply<S: Read + Write>(&self, stream: &mut S, host: &str) -> io::Result<HttpResponse> {
        stream.write_all(&self.wire_bytes(host))?;
        HttpResponse::read(stream)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

impl HttpResponse {
    fn read(stream: impl Read) -> io::Result<Self> {
        let invalid = |message| io::Error::new(io::ErrorKind::InvalidData, message);
        let mut input = BufReader::new(stream.take(MAX_HTTP_BYTES as u64 + 1));
        let mut line = String::new();
        let mut used = input.read_line(&mut line)?;
        let mut fields = line.split_ascii_whitespace();
        if !matches!(fields.next(), Some("HTTP/1.0" | "HTTP/1.1")) {
            return Err(invalid("invalid Nanoleaf HTTP version"));
        }
        let status = fields
            .next()
            .and_then(|field| field.parse::<u16>().ok())
            .ok_or_else(|| invalid("invalid Nanoleaf HTTP status"))?;
        let mut length = None;
        loop {
            line.clear();
            used += input.read_line(&mut line)?;
            if used > MAX_HTTP_BYTES || !line.ends_with("\r\n") {
                return Err(invalid("invalid or oversized Nanoleaf HTTP headers"));
            }
            if line == "\r\n" {
                break;
            }
            let (key, value) = line
                .split_once(':')
                .ok_or_else(|| invalid("invalid HTTP header"))?;
            if key.eq_ignore_ascii_case("Content-Length") {
                let size = value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| invalid("invalid Content-Length"))?;
                if length.replace(size).is_some() || size > MAX_HTTP_BYTES - used {
                    return Err(invalid("duplicate or excessive Content-Length"));
                }
            } else if key.eq_ignore_ascii_case("Transfer-Encoding") {
                return Err(invalid("unsupported Nanoleaf transfer encoding"));
            }
        }
        // A completed response must not wait for a keep-alive socket to close.
        let mut body = String::new();
        if status != 204 && status != 304 {
            if let Some(size) = length {
                if size > MAX_HTTP_BYTES - used {
                    return Err(invalid("Nanoleaf HTTP response exceeds 1 MiB"));
                }
                input.take(size as u64).read_to_string(&mut body)?;
                if body.len() != size {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
            } else {
                input.read_to_string(&mut body)?;
                if used + body.len() > MAX_HTTP_BYTES {
                    return Err(invalid("Nanoleaf HTTP response exceeds 1 MiB"));
                }
            }
        }
        Ok(Self { status, body })
    }

    #[must_use]
    pub const fn successful(&self) -> bool {
        self.status >= 200 && self.status < 300
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExternalTarget<'a> {
    pub host: &'a str,
    pub port: u16,
}

/// Parses the v1 extControl response returned by Light Panels.
///
/// # Errors
/// Returns an error when the response lacks a stream host/port or the port is invalid.
pub fn parse_v1_external_target(body: &str) -> Result<(String, u16), ParseError> {
    let data: Value = serde_json::from_str(body)?;
    let host = data
        .get("streamControlIpAddr")
        .and_then(Value::as_str)
        .ok_or(ParseError::Missing("streamControlIpAddr"))?
        .to_owned();
    let port = data
        .get("streamControlPort")
        .and_then(Value::as_u64)
        .ok_or(ParseError::Missing("streamControlPort"))?;
    let port = u16::try_from(port).map_err(|_| ParseError::Invalid("streamControlPort"))?;
    Ok((host, port))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PacketError {
    ColorCount,
    TooManyPanels,
    V1PanelId,
}

impl fmt::Display for PacketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount => f.write_str("Nanoleaf color count must match panel count"),
            Self::TooManyPanels => f.write_str("Nanoleaf panel count exceeds protocol range"),
            Self::V1PanelId => f.write_str("Nanoleaf v1 panel IDs must fit in one byte"),
        }
    }
}

impl std::error::Error for PacketError {}

/// Serializes the native external-control UDP frame for the selected model.
///
/// # Errors
/// Returns an error for mismatched colors, unsupported sizes, or v1 IDs above 255.
pub fn external_frame(
    version: ExternalVersion,
    panel_ids: &[u16],
    colors: &[Rgb8],
) -> Result<Vec<u8>, PacketError> {
    if panel_ids.len() != colors.len() {
        return Err(PacketError::ColorCount);
    }
    match version {
        ExternalVersion::V1 => {
            let count = u8::try_from(panel_ids.len()).map_err(|_| PacketError::TooManyPanels)?;
            let mut frame = Vec::with_capacity(panel_ids.len() * 7 + 1);
            frame.push(count);
            for (&panel_id, &color) in panel_ids.iter().zip(colors) {
                frame.push(u8::try_from(panel_id).map_err(|_| PacketError::V1PanelId)?);
                frame.extend_from_slice(&[1, color.r, color.g, color.b, 0, 0]);
            }
            Ok(frame)
        }
        ExternalVersion::V2 => {
            let count = u16::try_from(panel_ids.len()).map_err(|_| PacketError::TooManyPanels)?;
            let mut frame = Vec::with_capacity(panel_ids.len() * 8 + 2);
            frame.extend_from_slice(&count.to_be_bytes());
            for (&panel_id, &color) in panel_ids.iter().zip(colors) {
                frame.extend_from_slice(&panel_id.to_be_bytes());
                frame.extend_from_slice(&[color.r, color.g, color.b, 0, 0, 0]);
            }
            Ok(frame)
        }
    }
}

#[must_use]
pub fn description(info: &DeviceInfo) -> ControllerDescription {
    let mut modes = vec![ModeDescription {
        name: "Direct".into(),
        value: 0,
        color_mode: ModeColorMode::PerLed,
        speed: None,
        brightness: None,
    }];
    modes.extend(
        info.effects
            .iter()
            .enumerate()
            .map(|(index, effect)| ModeDescription {
                name: effect.clone(),
                value: u32::try_from(index + 1).unwrap_or(u32::MAX),
                color_mode: ModeColorMode::None,
                speed: None,
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: 100,
                    current: 100,
                }),
            }),
    );
    ControllerDescription {
        name: info.name.clone(),
        vendor: info.manufacturer.clone(),
        description: info.model_name.clone(),
        device_type: DeviceType::Light,
        modes,
        zone_names: vec!["Nanoleaf Layout".into()],
        led_names: info.panel_ids.iter().map(u16::to_string).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device() -> ConfiguredDevice {
        ConfiguredDevice::new("192.0.2.40", 16021, "abc123").unwrap()
    }

    #[test]
    fn settings_model_and_location_are_preserved() {
        let device = device();
        assert_eq!(SETTINGS_KEY, "NanoleafDevices");
        assert_eq!(device.location(), "192.0.2.40:16021");
        assert_eq!(device.api_root(), "/api/v1/abc123");
        assert!(ConfiguredDevice::new("", 16021, "x").is_err());
        assert!(ConfiguredDevice::new("x", 0, "x").is_err());
        assert!(ConfiguredDevice::new("x", 16021, "").is_err());
    }

    #[test]
    fn metadata_parser_preserves_dynamic_native_fields() {
        let body = r#"{"name":"Shapes","serialNo":"SN","manufacturer":"Nanoleaf","firmwareVersion":"9.2","model":"NL42","state":{"brightness":{"value":73}},"effects":{"select":"Fire","effectsList":["Fire","Clouds"]},"panelLayout":{"layout":{"positionData":[{"panelId":258},{"panelId":7}]}}}"#;
        let info = DeviceInfo::from_json(body).unwrap();
        assert_eq!(info.model(), Model::Shapes);
        assert_eq!(info.brightness, 73);
        assert_eq!(info.effects, ["Fire", "Clouds"]);
        assert_eq!(info.panel_ids, [258, 7]);
        let model = description(&info);
        assert_eq!(model.name, "Shapes");
        assert_eq!(model.zone_names, ["Nanoleaf Layout"]);
        assert_eq!(model.led_names, ["258", "7"]);
        assert_eq!(model.modes[0].name, "Direct");
        assert_eq!(model.modes[1].brightness.unwrap().current, 100);
    }

    #[test]
    fn model_to_external_protocol_mapping_matches_native() {
        assert_eq!(
            Model::LightPanels.external_version(),
            Some(ExternalVersion::V1)
        );
        assert_eq!(Model::Canvas.external_version(), Some(ExternalVersion::V2));
        assert_eq!(Model::Shapes.external_version(), Some(ExternalVersion::V2));
        assert_eq!(Model::Lines.external_version(), Some(ExternalVersion::V2));
        assert_eq!(Model::Unsupported.external_version(), None);
    }

    #[test]
    fn v1_frame_is_byte_exact() {
        let frame = external_frame(
            ExternalVersion::V1,
            &[3, 9],
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        )
        .unwrap();
        assert_eq!(frame, [2, 3, 1, 1, 2, 3, 0, 0, 9, 1, 4, 5, 6, 0, 0]);
    }

    #[test]
    fn v2_frame_is_byte_exact() {
        let frame = external_frame(
            ExternalVersion::V2,
            &[0x0102, 0x0A0B],
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        )
        .unwrap();
        assert_eq!(
            frame,
            [0, 2, 1, 2, 1, 2, 3, 0, 0, 0, 10, 11, 4, 5, 6, 0, 0, 0]
        );
    }

    #[test]
    fn external_frame_rejects_native_unsafe_ranges() {
        assert_eq!(
            external_frame(ExternalVersion::V1, &[1], &[]).unwrap_err(),
            PacketError::ColorCount
        );
        assert_eq!(
            external_frame(ExternalVersion::V1, &[256], &[Rgb8::BLACK]).unwrap_err(),
            PacketError::V1PanelId
        );
    }

    #[test]
    fn http_requests_preserve_api_paths_and_json_semantics() {
        let device = device();
        assert_eq!(HttpRequest::metadata(&device).path, "/api/v1/abc123");
        let start = HttpRequest::start_external(&device, ExternalVersion::V2);
        assert_eq!(start.path, "/api/v1/abc123/effects");
        let body: Value = serde_json::from_str(start.body.as_ref().unwrap()).unwrap();
        assert_eq!(body["write"]["command"], "display");
        assert_eq!(body["write"]["animType"], "extControl");
        assert_eq!(body["write"]["extControlVersion"], "v2");
        assert_eq!(HttpRequest::pair().path, "/api/v1/new");
        assert_eq!(HttpRequest::unpair(&device).method, "DELETE");
    }

    #[test]
    fn v1_external_target_parser_is_strict() {
        assert_eq!(
            parse_v1_external_target(
                r#"{"streamControlIpAddr":"192.0.2.5","streamControlPort":60222}"#
            )
            .unwrap(),
            ("192.0.2.5".into(), 60222)
        );
        assert!(parse_v1_external_target("{}").is_err());
    }

    #[test]
    fn http_framing_stops_at_declared_length_and_rejects_truncation() {
        let complete = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}extra";
        assert_eq!(HttpResponse::read(&complete[..]).unwrap().body, "{}");
        let partial = b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n{}";
        assert_eq!(
            HttpResponse::read(&partial[..]).unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        let oversized = b"HTTP/1.1 200 OK\r\nContent-Length: 1048576\r\n\r\n";
        assert_eq!(
            HttpResponse::read(&oversized[..]).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }

    #[test]
    fn http_apply_sends_request_and_parses_response() {
        struct FakeStream {
            input: io::Cursor<Vec<u8>>,
            output: Vec<u8>,
        }
        impl Read for FakeStream {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.input.read(buf)
            }
        }
        impl Write for FakeStream {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.output.extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut stream = FakeStream {
            input: io::Cursor::new(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}".to_vec()),
            output: Vec::new(),
        };
        let response = HttpRequest::metadata(&device())
            .apply(&mut stream, "192.0.2.40:16021")
            .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body, "{}");
        let mut oversized = b"HTTP/1.1 200 OK\r\n\r\n".to_vec();
        oversized.resize(MAX_HTTP_BYTES + 100, b' ');
        let mut oversized = FakeStream {
            input: io::Cursor::new(oversized),
            output: Vec::new(),
        };
        let error = HttpRequest::metadata(&device())
            .apply(&mut oversized, "example.invalid")
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(oversized.input.position(), MAX_HTTP_BYTES as u64 + 1);
        assert!(
            String::from_utf8(stream.output)
                .unwrap()
                .starts_with("GET /api/v1/abc123 HTTP/1.1\r\nHost: 192.0.2.40:16021\r\n")
        );
    }
}
