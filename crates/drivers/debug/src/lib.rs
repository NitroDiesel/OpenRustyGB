//! Settings-backed Debug family (native `DebugController`).
//!
//! Devices come from the `DebugDevices` settings object. Direct updates are
//! in-memory: native `DeviceUpdateLEDs` is empty, so apply only validates the
//! LED count. This crate does not open hardware.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use serde_json::Value;

pub const SETTINGS_KEY: &str = "DebugDevices";
pub const DETECTOR_NAME: &str = "Debug Controllers";
pub const LINEAR_LED_COUNT: usize = 10;
pub const UNDERGLOW_LED_COUNT: usize = 30;
pub const UNDERGLOW_ROWS: usize = 3;
pub const UNDERGLOW_COLS: usize = 10;
/// Native `KeyboardLayoutManager` default FULL size (main+fn+extras+numpad).
pub const DEFAULT_FULL_KEYBOARD_KEYS: usize = 106;

/// Native `debug_keyboard_underglow_map[3][10]`.
pub const UNDERGLOW_MAP: [[u32; UNDERGLOW_COLS]; UNDERGLOW_ROWS] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [10, 11, 12, 13, 14, 15, 16, 17, 18, 19],
    [20, 21, 22, 23, 24, 25, 26, 27, 28, 29],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ZoneKind {
    Single,
    Linear,
    Matrix,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Zone {
    pub name: String,
    pub kind: ZoneKind,
    pub leds_min: usize,
    pub leds_max: usize,
    pub leds_count: usize,
    pub led_names: Vec<String>,
    pub matrix: Option<MatrixMap>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MatrixMap {
    pub width: usize,
    pub height: usize,
    pub map: Vec<u32>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DebugDevice {
    pub custom: bool,
    pub name: String,
    pub vendor: String,
    pub description: String,
    pub location: String,
    pub version: String,
    pub serial: String,
    pub device_type: DeviceType,
    pub zones: Vec<Zone>,
}

impl DebugDevice {
    #[must_use]
    pub fn led_count(&self) -> usize {
        self.zones.iter().map(|zone| zone.leds_count).sum()
    }

    #[must_use]
    pub fn description(&self) -> ControllerDescription {
        ControllerDescription {
            name: self.name.clone(),
            vendor: self.vendor.clone(),
            description: self.description.clone(),
            device_type: self.device_type,
            modes: vec![ModeDescription {
                name: "Direct".into(),
                value: 0,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: None,
            }],
            zone_names: self.zones.iter().map(|zone| zone.name.clone()).collect(),
            led_names: self
                .zones
                .iter()
                .flat_map(|zone| zone.led_names.iter().cloned())
                .collect(),
            capabilities: ControllerCapabilities::DIRECT_COLOR
                .union(ControllerCapabilities::PER_LED_COLOR),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseError {
    RootNotObject,
    DevicesNotArray,
    CustomDevicesNotArray,
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RootNotObject => formatter.write_str("DebugDevices settings must be an object"),
            Self::DevicesNotArray => formatter.write_str("DebugDevices.devices must be an array"),
            Self::CustomDevicesNotArray => {
                formatter.write_str("DebugDevices.CustomDevices must be an array")
            }
        }
    }
}

impl std::error::Error for ParseError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyError {
    ColorCount { expected: usize, actual: usize },
}

impl fmt::Display for ApplyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => write!(
                formatter,
                "Debug Direct requires {expected} colors, got {actual}"
            ),
        }
    }
}

impl std::error::Error for ApplyError {}

/// Parses the native `DebugDevices` settings object.
///
/// # Errors
///
/// Returns [`ParseError`] when `devices` or `CustomDevices` is present and not an array.
pub fn parse_settings(root: &Value) -> Result<Vec<DebugDevice>, ParseError> {
    if !root.is_object() {
        return Err(ParseError::RootNotObject);
    }
    let mut devices = Vec::new();
    if let Some(entries) = root.get("devices") {
        let Value::Array(entries) = entries else {
            return Err(ParseError::DevicesNotArray);
        };
        for entry in entries {
            devices.push(preset_device(entry));
        }
    }
    if let Some(entries) = root.get("CustomDevices") {
        let Value::Array(entries) = entries else {
            return Err(ParseError::CustomDevicesNotArray);
        };
        for entry in entries {
            if let Some(device) = custom_device(entry) {
                devices.push(device);
            }
        }
    }
    Ok(devices)
}

/// Parses a JSON text blob as `DebugDevices`.
///
/// # Errors
///
/// Returns JSON syntax errors or [`ParseError`].
pub fn parse_settings_str(text: &str) -> Result<Vec<DebugDevice>, Box<dyn std::error::Error>> {
    let value: Value = serde_json::from_str(text)?;
    Ok(parse_settings(&value)?)
}

/// Native Direct is a no-op write. This checks the LED count before succeeding.
///
/// # Errors
///
/// Returns [`ApplyError::ColorCount`] when `colors.len()` does not match the device.
pub fn apply_direct(device: &DebugDevice, colors: &[Rgb8]) -> Result<(), ApplyError> {
    let expected = device.led_count();
    if colors.len() != expected {
        return Err(ApplyError::ColorCount {
            expected,
            actual: colors.len(),
        });
    }
    Ok(())
}

fn json_string<'a>(value: &'a Value, key: &str, default: &'a str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or(default)
}

fn json_bool(value: &Value, key: &str, default: bool) -> bool {
    value.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn json_usize(value: &Value, key: &str) -> Option<usize> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
}

fn preset_device(settings: &Value) -> DebugDevice {
    let type_setting = json_string(settings, "type", "keyboard");
    let (mut name_value, device_type) = match type_setting {
        "motherboard" => ("Debug Motherboard", DeviceType::Motherboard),
        "dram" => ("Debug DRAM", DeviceType::Dram),
        "gpu" => ("Debug GPU", DeviceType::Gpu),
        "keyboard" => ("Debug Keyboard", DeviceType::Keyboard),
        "mouse" => ("Debug Mouse", DeviceType::Mouse),
        "argb" => ("Debug ARGB Controller", DeviceType::LedStrip),
        _ => ("", DeviceType::Unknown),
    };
    let name_setting = json_string(settings, "name", "");
    if !name_setting.is_empty() {
        name_value = name_setting;
    }
    DebugDevice {
        custom: false,
        name: name_value.to_owned(),
        vendor: format!("{name_value} Vendor String"),
        description: format!("{name_value} Device"),
        location: format!("{name_value} Location String"),
        version: format!("{name_value} Version String"),
        serial: format!("{name_value} Serial String"),
        device_type,
        zones: preset_zones(settings),
    }
}

fn preset_zones(settings: &Value) -> Vec<Zone> {
    let mut zones = Vec::new();
    if json_bool(settings, "single", true) {
        zones.push(Zone {
            name: "Single Zone".into(),
            kind: ZoneKind::Single,
            leds_min: 1,
            leds_max: 1,
            leds_count: 1,
            led_names: vec!["Single LED".into()],
            matrix: None,
        });
    }
    if json_bool(settings, "linear", true) {
        zones.push(Zone {
            name: "Linear Zone".into(),
            kind: ZoneKind::Linear,
            leds_min: LINEAR_LED_COUNT,
            leds_max: LINEAR_LED_COUNT,
            leds_count: LINEAR_LED_COUNT,
            led_names: (0..LINEAR_LED_COUNT)
                .map(|idx| format!("Linear LED {idx}"))
                .collect(),
            matrix: None,
        });
    }
    if json_bool(settings, "keyboard", false) {
        zones.push(Zone {
            name: "Keyboard Zone".into(),
            kind: ZoneKind::Matrix,
            leds_min: DEFAULT_FULL_KEYBOARD_KEYS,
            leds_max: DEFAULT_FULL_KEYBOARD_KEYS,
            leds_count: DEFAULT_FULL_KEYBOARD_KEYS,
            led_names: (0..DEFAULT_FULL_KEYBOARD_KEYS)
                .map(|idx| format!("Keyboard LED {idx}"))
                .collect(),
            matrix: None,
        });
    }
    if json_bool(settings, "underglow", false) {
        let mut map = Vec::with_capacity(UNDERGLOW_LED_COUNT);
        for row in UNDERGLOW_MAP {
            map.extend(row);
        }
        zones.push(Zone {
            name: "Underglow Zone".into(),
            kind: ZoneKind::Matrix,
            leds_min: UNDERGLOW_LED_COUNT,
            leds_max: UNDERGLOW_LED_COUNT,
            leds_count: UNDERGLOW_LED_COUNT,
            led_names: (0..UNDERGLOW_LED_COUNT)
                .map(|idx| format!("Underglow LED {idx}"))
                .collect(),
            matrix: Some(MatrixMap {
                width: UNDERGLOW_COLS,
                height: UNDERGLOW_ROWS,
                map,
            }),
        });
    }
    if json_bool(settings, "resizable", false) {
        zones.push(Zone {
            name: "Resizable Zone".into(),
            kind: ZoneKind::Linear,
            leds_min: 0,
            leds_max: 100,
            leds_count: 0,
            led_names: Vec::new(),
            matrix: None,
        });
    }
    zones
}

fn custom_device(settings: &Value) -> Option<DebugDevice> {
    for key in [
        "DeviceName",
        "DeviceType",
        "DeviceDescription",
        "DeviceLocation",
        "DeviceVersion",
        "DeviceSerial",
        "DeviceZones",
    ] {
        settings.get(key)?;
    }
    let device_type = match json_string(settings, "DeviceType", "keyboard") {
        "motherboard" => DeviceType::Motherboard,
        "dram" => DeviceType::Dram,
        "gpu" => DeviceType::Gpu,
        "cooler" => DeviceType::Cooler,
        "led_strip" => DeviceType::LedStrip,
        "keyboard" => DeviceType::Keyboard,
        "mouse" => DeviceType::Mouse,
        "mousemat" => DeviceType::MouseMat,
        "headset" => DeviceType::Headset,
        "headset_stand" => DeviceType::HeadsetStand,
        "gamepad" => DeviceType::Gamepad,
        "light" => DeviceType::Light,
        "speaker" => DeviceType::Speaker,
        _ => DeviceType::Unknown,
    };
    Some(DebugDevice {
        custom: true,
        name: json_string(settings, "DeviceName", "Custom Device").to_owned(),
        vendor: String::new(),
        description: json_string(settings, "DeviceDescription", "").to_owned(),
        location: json_string(settings, "DeviceLocation", "").to_owned(),
        version: json_string(settings, "DeviceVersion", "").to_owned(),
        serial: json_string(settings, "DeviceSerial", "").to_owned(),
        device_type,
        zones: custom_zones(settings.get("DeviceZones")?),
    })
}

fn custom_zones(zones: &Value) -> Vec<Zone> {
    let Value::Array(zones) = zones else {
        return Vec::new();
    };
    let mut parsed = Vec::new();
    for (zone_id, zone_json) in zones.iter().enumerate() {
        if let Some(zone) = custom_zone(zone_id, zone_json) {
            parsed.push(zone);
        }
    }
    parsed
}

fn custom_zone(zone_id: usize, zone_json: &Value) -> Option<Zone> {
    for key in ["name", "type", "leds_min", "leds_max", "leds_count"] {
        zone_json.get(key)?;
    }
    let kind = match json_string(zone_json, "type", "") {
        "linear" => ZoneKind::Linear,
        "matrix" => ZoneKind::Matrix,
        "single" => ZoneKind::Single,
        _ => return None,
    };
    let leds_count = json_usize(zone_json, "leds_count")?;
    let matrix = if kind == ZoneKind::Matrix {
        Some(custom_matrix(zone_json)?)
    } else {
        None
    };
    let led_names = custom_led_names(zone_json, zone_id, leds_count);
    Some(Zone {
        name: json_string(zone_json, "name", "").to_owned(),
        kind,
        leds_min: json_usize(zone_json, "leds_min")?,
        leds_max: json_usize(zone_json, "leds_max")?,
        leds_count,
        led_names,
        matrix,
    })
}

fn custom_matrix(zone_json: &Value) -> Option<MatrixMap> {
    // Native names `matrix_width` as row count (H) and `matrix_height` as column count (W).
    let rows = json_usize(zone_json, "matrix_width")?;
    let cols = json_usize(zone_json, "matrix_height")?;
    let map_json = zone_json.get("matrix_map")?.as_array()?;
    if map_json.len() != rows {
        return None;
    }
    let mut map = Vec::with_capacity(rows.checked_mul(cols)?);
    for row in map_json {
        let row = row.as_array()?;
        if row.len() != cols {
            return None;
        }
        for cell in row {
            map.push(u32::try_from(cell.as_u64()?).ok()?);
        }
    }
    Some(MatrixMap {
        width: cols,
        height: rows,
        map,
    })
}

fn custom_led_names(zone_json: &Value, zone_id: usize, leds_count: usize) -> Vec<String> {
    if let Some(labels) = zone_json.get("custom_labels").and_then(Value::as_array)
        && labels.len() == leds_count
    {
        return labels
            .iter()
            .map(|label| label.as_str().unwrap_or("").to_owned())
            .collect();
    }
    (0..leds_count)
        .map(|led_id| format!("Custom LED. Zone {zone_id}, LED {led_id}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn missing_devices_yields_empty() {
        let devices = parse_settings(&json!({})).expect("empty");
        assert!(devices.is_empty());
    }

    #[test]
    fn preset_keyboard_defaults_single_and_linear() {
        let devices = parse_settings(&json!({"devices": [{}]})).expect("preset");
        assert_eq!(devices.len(), 1);
        let device = &devices[0];
        assert!(!device.custom);
        assert_eq!(device.name, "Debug Keyboard");
        assert_eq!(device.device_type, DeviceType::Keyboard);
        assert_eq!(device.vendor, "Debug Keyboard Vendor String");
        assert_eq!(device.led_count(), 11);
        assert_eq!(device.zones[0].name, "Single Zone");
        assert_eq!(device.zones[0].led_names, ["Single LED"]);
        assert_eq!(device.zones[1].name, "Linear Zone");
        assert_eq!(device.zones[1].leds_count, 10);
        apply_direct(device, &[Rgb8::BLACK; 11]).expect("count");
        let error = apply_direct(device, &[Rgb8::BLACK]).expect_err("short");
        assert!(matches!(
            error,
            ApplyError::ColorCount {
                expected: 11,
                actual: 1
            }
        ));
    }

    #[test]
    fn preset_argb_and_named_override() {
        let devices = parse_settings(&json!({
            "devices": [
                {"type": "argb", "name": "Strip", "single": false, "linear": false, "underglow": true}
            ]
        }))
        .expect("argb");
        let device = &devices[0];
        assert_eq!(device.name, "Strip");
        assert_eq!(device.device_type, DeviceType::LedStrip);
        assert_eq!(device.led_count(), 30);
        assert_eq!(device.zones[0].matrix.as_ref().unwrap().width, 10);
        assert_eq!(device.zones[0].matrix.as_ref().unwrap().height, 3);
        assert_eq!(device.zones[0].matrix.as_ref().unwrap().map[11], 11);
    }

    #[test]
    fn resizable_zone_starts_empty() {
        let devices = parse_settings(&json!({
            "devices": [{"single": false, "linear": false, "resizable": true}]
        }))
        .expect("resize");
        assert_eq!(devices[0].led_count(), 0);
        apply_direct(&devices[0], &[]).expect("empty");
    }

    #[test]
    fn custom_skips_incomplete_entries() {
        let devices = parse_settings(&json!({
            "CustomDevices": [
                {"DeviceName": "nope"},
                {
                    "DeviceName": "Pad",
                    "DeviceType": "mousemat",
                    "DeviceDescription": "desc",
                    "DeviceLocation": "loc",
                    "DeviceVersion": "1",
                    "DeviceSerial": "s",
                    "DeviceZones": [
                        {"name": "bad"},
                        {
                            "name": "Zone A",
                            "type": "linear",
                            "leds_min": 2,
                            "leds_max": 2,
                            "leds_count": 2,
                            "custom_labels": ["Left", "Right"]
                        }
                    ]
                }
            ]
        }))
        .expect("custom");
        assert_eq!(devices.len(), 1);
        assert!(devices[0].custom);
        assert_eq!(devices[0].name, "Pad");
        assert_eq!(devices[0].device_type, DeviceType::MouseMat);
        assert_eq!(devices[0].led_count(), 2);
        assert_eq!(devices[0].zones[0].led_names, ["Left", "Right"]);
    }

    #[test]
    fn custom_matrix_uses_native_width_as_rows() {
        let devices = parse_settings(&json!({
            "CustomDevices": [{
                "DeviceName": "Grid",
                "DeviceType": "keyboard",
                "DeviceDescription": "d",
                "DeviceLocation": "l",
                "DeviceVersion": "v",
                "DeviceSerial": "s",
                "DeviceZones": [{
                    "name": "Keys",
                    "type": "matrix",
                    "leds_min": 4,
                    "leds_max": 4,
                    "leds_count": 4,
                    "matrix_width": 2,
                    "matrix_height": 2,
                    "matrix_map": [[0, 1], [2, 3]]
                }]
            }]
        }))
        .expect("matrix");
        let matrix = devices[0].zones[0].matrix.as_ref().unwrap();
        assert_eq!(matrix.height, 2);
        assert_eq!(matrix.width, 2);
        assert_eq!(matrix.map, [0, 1, 2, 3]);
        apply_direct(&devices[0], &[Rgb8::new(1, 2, 3); 4]).expect("ok");
    }

    #[test]
    fn custom_matrix_rejects_ragged_map() {
        let devices = parse_settings(&json!({
            "CustomDevices": [{
                "DeviceName": "Grid",
                "DeviceType": "keyboard",
                "DeviceDescription": "d",
                "DeviceLocation": "l",
                "DeviceVersion": "v",
                "DeviceSerial": "s",
                "DeviceZones": [{
                    "name": "Keys",
                    "type": "matrix",
                    "leds_min": 3,
                    "leds_max": 3,
                    "leds_count": 3,
                    "matrix_width": 2,
                    "matrix_height": 2,
                    "matrix_map": [[0, 1], [2]]
                }]
            }]
        }))
        .expect("ragged");
        assert!(devices[0].zones.is_empty());
    }

    #[test]
    fn devices_not_array_is_error() {
        let error = parse_settings(&json!({"devices": {}})).expect_err("obj");
        assert_eq!(error, ParseError::DevicesNotArray);
    }
}
