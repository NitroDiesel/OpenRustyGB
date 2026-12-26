#![forbid(unsafe_code)]

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use serde_json::{Value, json};

pub const SETTINGS_KEY: &str = "GoveeDevices";
pub const SCAN_MULTICAST: &str = "239.255.255.250";
pub const SCAN_SEND_PORT: u16 = 4001;
pub const SCAN_RECEIVE_PORT: u16 = 4002;
pub const DEVICE_PORT: u16 = 4003;
pub const FALLBACK_LED_COUNT: usize = 20;
pub const KEEPALIVE_AFTER_SECS: u64 = 30;
pub const KEEPALIVE_POLL_SECS: u64 = 10;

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

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ScanInfo {
    pub sku: String,
    pub ble_version_hard: String,
    pub ble_version_soft: String,
    pub wifi_version_hard: String,
    pub wifi_version_soft: String,
}

impl ScanInfo {
    #[must_use]
    pub fn parse_for_ip(body: &str, expected_ip: &str) -> Option<Self> {
        let root: Value = serde_json::from_str(body).ok()?;
        let msg = root.get("msg")?;
        if msg.get("cmd")?.as_str()? != "scan" {
            return None;
        }
        let data = msg.get("data")?;
        if data.get("ip")?.as_str()? != expected_ip {
            return None;
        }
        let text = |name: &str| {
            data.get(name)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        Some(Self {
            sku: text("sku"),
            ble_version_hard: text("bleVersionHard"),
            ble_version_soft: text("bleVersionSoft"),
            wifi_version_hard: text("wifiVersionHard"),
            wifi_version_soft: text("wifiVersionSoft"),
        })
    }

    #[must_use]
    pub fn version(&self) -> String {
        format!(
            "BLE Hardware Version: {}\r\nBLE Software Version: {}\r\nWiFi Hardware Version: {}\r\nWiFI Software Version: {}\r\n",
            self.ble_version_hard,
            self.ble_version_soft,
            self.wifi_version_hard,
            self.wifi_version_soft
        )
    }
}

#[must_use]
pub fn scan_packet() -> Vec<u8> {
    nul_terminated(json!({"msg":{"cmd":"scan","data":{"account_topic":"reserve"}}}).to_string())
}

#[must_use]
pub fn static_color_packet(color: Rgb8) -> Vec<u8> {
    nul_terminated(
        json!({
            "msg":{
                "cmd":"colorwc",
                "data":{
                    "color":{"b":color.b,"g":color.g,"r":color.r},
                    "colorTemInKelvin":"0"
                }
            }
        })
        .to_string(),
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectPacketError {
    Empty,
}

impl std::fmt::Display for DirectPacketError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Govee direct frame cannot be empty")
    }
}

impl std::error::Error for DirectPacketError {}

/// Builds the native Razer-compatible direct frame, truncating to 255 LEDs.
///
/// # Errors
/// Returns an error for an empty color frame, which native intentionally does not send.
pub fn direct_packet(colors: &[Rgb8]) -> Result<Vec<u8>, DirectPacketError> {
    if colors.is_empty() {
        return Err(DirectPacketError::Empty);
    }
    let count = u8::try_from(colors.len().min(255)).unwrap_or(255);
    let payload_len = 2u16 + 3 * u16::from(count);
    let mut raw = Vec::with_capacity(7 + 3 * usize::from(count));
    raw.push(0xBB);
    raw.extend_from_slice(&payload_len.to_be_bytes());
    raw.push(0xB0);
    raw.push(0x01);
    raw.push(count);
    for color in colors.iter().take(usize::from(count)) {
        raw.extend_from_slice(&[color.r, color.g, color.b]);
    }
    raw.push(xor_checksum(&raw));
    Ok(razer_json_packet(&raw))
}

#[must_use]
pub fn razer_enable_packet() -> Vec<u8> {
    razer_json_packet(&[0xBB, 0x00, 0x01, 0xB1, 0x01, 0x0A])
}

#[must_use]
pub fn razer_disable_packet() -> Vec<u8> {
    razer_json_packet(&[0xBB, 0x00, 0x01, 0xB1, 0x00, 0x0B])
}

#[must_use]
pub fn xor_checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |checksum, byte| checksum ^ byte)
}

fn razer_json_packet(raw: &[u8]) -> Vec<u8> {
    nul_terminated(json!({"msg":{"cmd":"razer","data":{"pt":base64_encode(raw)}}}).to_string())
}

fn nul_terminated(mut text: String) -> Vec<u8> {
    text.push('\0');
    text.into_bytes()
}

fn base64_encode(input: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        output.push(ALPHABET[(b0 >> 2) as usize] as char);
        output.push(ALPHABET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            output.push(ALPHABET[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            output.push('=');
        }
        if chunk.len() > 2 {
            output.push(ALPHABET[(b2 & 0x3F) as usize] as char);
        } else {
            output.push('=');
        }
    }
    output
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HardwareInfo {
    pub led_count: usize,
    pub matrix_row_len: usize,
    pub resizable: bool,
}

#[must_use]
pub fn hardware_info(sku: &str) -> HardwareInfo {
    match sku {
        "H6022" => HardwareInfo {
            led_count: 132,
            matrix_row_len: 12,
            resizable: false,
        },
        "H612F" => fixed_linear(12),
        "H619A" | "H70B1" => fixed_linear(20),
        "H607C" => fixed_linear(174),
        _ => HardwareInfo {
            led_count: FALLBACK_LED_COUNT,
            matrix_row_len: 0,
            resizable: true,
        },
    }
}

const fn fixed_linear(led_count: usize) -> HardwareInfo {
    HardwareInfo {
        led_count,
        matrix_row_len: 0,
        resizable: false,
    }
}

#[must_use]
pub fn matrix_map(info: &HardwareInfo) -> Vec<usize> {
    if info.matrix_row_len == 0 {
        return Vec::new();
    }
    let width = info.matrix_row_len;
    let height = info.led_count / width;
    let mut map = vec![0; info.led_count];
    for y in 0..height {
        let led_y = (height - 1) - y;
        for x in 0..width {
            let led_x = if led_y & 1 == 1 { x } else { (width - 1) - x };
            map[y * width + x] = led_y * width + led_x;
        }
    }
    map
}

#[must_use]
pub fn description(sku: &str) -> ControllerDescription {
    let info = hardware_info(sku);
    let zone = if info.matrix_row_len == 0 {
        "Govee Strip"
    } else {
        "Govee Matrix"
    };
    ControllerDescription {
        name: format!("Govee {sku}"),
        vendor: "Govee".into(),
        description: "Govee Device".into(),
        device_type: DeviceType::Light,
        modes: vec![
            ModeDescription {
                name: "Static".into(),
                value: 1,
                color_mode: ModeColorMode::ModeSpecific,
                speed: None,
                brightness: None,
            },
            ModeDescription {
                name: "Direct".into(),
                value: 0,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: None,
            },
        ],
        zone_names: vec![zone.into()],
        led_names: (0..info.led_count)
            .map(|index| format!("Govee LED {index}"))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_and_scan_contract_are_exact() {
        assert_eq!(SETTINGS_KEY, "GoveeDevices");
        assert_eq!(SCAN_MULTICAST, "239.255.255.250");
        assert_eq!(
            (SCAN_SEND_PORT, SCAN_RECEIVE_PORT, DEVICE_PORT),
            (4001, 4002, 4003)
        );
        assert_eq!(
            scan_packet(),
            b"{\"msg\":{\"cmd\":\"scan\",\"data\":{\"account_topic\":\"reserve\"}}}\0"
        );
    }

    #[test]
    fn scan_response_filters_by_ip_and_preserves_version_fields() {
        let body = r#"{"msg":{"cmd":"scan","data":{"ip":"192.0.2.4","sku":"H6022","bleVersionHard":"1","bleVersionSoft":"2","wifiVersionHard":"3","wifiVersionSoft":"4"}}}"#;
        let info = ScanInfo::parse_for_ip(body, "192.0.2.4").unwrap();
        assert_eq!(info.sku, "H6022");
        assert!(info.version().contains("WiFI Software Version: 4\r\n"));
        assert!(ScanInfo::parse_for_ip(body, "192.0.2.5").is_none());
    }

    #[test]
    fn static_color_json_is_byte_exact_and_nul_terminated() {
        assert_eq!(
            static_color_packet(Rgb8::new(1, 2, 3)),
            b"{\"msg\":{\"cmd\":\"colorwc\",\"data\":{\"color\":{\"b\":3,\"g\":2,\"r\":1},\"colorTemInKelvin\":\"0\"}}}\0"
        );
    }

    #[test]
    fn razer_enable_disable_packets_match_native_base64() {
        assert_eq!(base64_encode(&[0xBB, 0, 1, 0xB1, 1, 0x0A]), "uwABsQEK");
        assert_eq!(base64_encode(&[0xBB, 0, 1, 0xB1, 0, 0x0B]), "uwABsQAL");
        assert!(
            String::from_utf8(razer_enable_packet())
                .unwrap()
                .contains("uwABsQEK")
        );
        assert!(
            String::from_utf8(razer_disable_packet())
                .unwrap()
                .contains("uwABsQAL")
        );
    }

    #[test]
    fn direct_payload_length_rgb_and_checksum_are_exact() {
        let colors = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)];
        let mut raw = vec![0xBB, 0, 8, 0xB0, 1, 2, 1, 2, 3, 4, 5, 6];
        raw.push(xor_checksum(&raw));
        let expected = base64_encode(&raw);
        let packet = String::from_utf8(direct_packet(&colors).unwrap()).unwrap();
        assert!(packet.contains(&expected));
        assert!(packet.ends_with('\0'));
        assert!(direct_packet(&[]).is_err());
    }

    #[test]
    fn direct_frames_truncate_to_native_255_led_limit() {
        let colors = vec![Rgb8::new(1, 2, 3); 300];
        let packet = direct_packet(&colors).unwrap();
        let text = String::from_utf8(packet).unwrap();
        let raw_len: usize = 7 + 3 * 255;
        let expected_base64_len = raw_len.div_ceil(3) * 4;
        let value: Value = serde_json::from_str(text.trim_end_matches('\0')).unwrap();
        assert_eq!(
            value["msg"]["data"]["pt"].as_str().unwrap().len(),
            expected_base64_len
        );
    }

    #[test]
    fn hardware_table_fallback_and_h6022_matrix_match_native() {
        assert_eq!(hardware_info("H612F"), fixed_linear(12));
        assert_eq!(hardware_info("H607C"), fixed_linear(174));
        let fallback = hardware_info("UNKNOWN");
        assert_eq!(fallback.led_count, 20);
        assert!(fallback.resizable);
        let matrix = hardware_info("H6022");
        assert_eq!((matrix.led_count, matrix.matrix_row_len), (132, 12));
        let map = matrix_map(&matrix);
        assert_eq!(map.len(), 132);
        assert_eq!(
            &map[..12],
            &[131, 130, 129, 128, 127, 126, 125, 124, 123, 122, 121, 120]
        );
        assert_eq!(
            &map[12..24],
            &[108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119]
        );
    }

    #[test]
    fn model_preserves_static_direct_and_topology_names() {
        let model = description("H6022");
        assert_eq!(model.modes.len(), 2);
        assert_eq!(model.modes[0].name, "Static");
        assert_eq!(model.modes[1].name, "Direct");
        assert_eq!(model.zone_names, ["Govee Matrix"]);
        assert_eq!(model.led_names.len(), 132);
        assert_eq!((KEEPALIVE_AFTER_SECS, KEEPALIVE_POLL_SECS), (30, 10));
    }
}
