#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};
use serde_json::{Value, json};

pub const SETTINGS_KEY: &str = "PhilipsWizDevices";
pub const CONTROL_PORT: u16 = 38_899;
pub const UDP_PORT: u16 = CONTROL_PORT;
pub const BRIGHTNESS_MIN: u8 = 10;
pub const BRIGHTNESS_MAX: u8 = 100;
pub const SYSTEM_CONFIG_REQUEST: &[u8] = b"{\"method\":\"getSystemConfig\"}\0";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WhiteStrategy {
    Average,
    Minimum,
    None,
}

impl WhiteStrategy {
    #[must_use]
    pub fn from_native(value: &str) -> Self {
        match value {
            "Average" => Self::Average,
            "Minimum" => Self::Minimum,
            _ => Self::None,
        }
    }
}

impl AsRef<str> for WhiteStrategy {
    fn as_ref(&self) -> &str {
        match self {
            Self::Average => "Average",
            Self::Minimum => "Minimum",
            Self::None => "None",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfiguredDevice {
    pub ip: String,
    pub use_cool_white: bool,
    pub use_warm_white: bool,
    pub white_strategy: WhiteStrategy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvalidConfiguration(&'static str);

impl fmt::Display for InvalidConfiguration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for InvalidConfiguration {}

impl ConfiguredDevice {
    /// Builds one settings-defined Wiz target.
    ///
    /// # Errors
    ///
    /// Returns an error when the configured IP/host string is empty.
    pub fn new(
        ip: impl Into<String>,
        use_cool_white: bool,
        use_warm_white: bool,
        white_strategy: impl AsRef<str>,
    ) -> Result<Self, InvalidConfiguration> {
        let ip = ip.into();
        if ip.is_empty() {
            return Err(InvalidConfiguration(
                "Philips Wiz IP/host must not be empty",
            ));
        }
        Ok(Self {
            ip,
            use_cool_white,
            use_warm_white,
            white_strategy: WhiteStrategy::from_native(white_strategy.as_ref()),
        })
    }

    #[must_use]
    pub fn location(&self) -> String {
        format!("IP: {}", self.ip)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SystemConfig {
    pub firmware_version: String,
    pub module_name: String,
    pub mac: String,
}

/// Parses the native `getSystemConfig` response fields used for metadata.
///
/// # Errors
///
/// Returns the JSON parser error when the response is not valid JSON.
pub fn parse_system_config(payload: &[u8]) -> Result<SystemConfig, serde_json::Error> {
    let payload = payload.strip_suffix(&[0]).unwrap_or(payload);
    let value: Value = serde_json::from_slice(payload)?;
    if value.get("method").and_then(Value::as_str) != Some("getSystemConfig") {
        return Ok(SystemConfig::default());
    }
    let result = value.get("result").unwrap_or(&Value::Null);
    Ok(SystemConfig {
        firmware_version: result
            .get("fwVersion")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        module_name: result
            .get("moduleName")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        mac: result
            .get("mac")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum WizMode {
    Direct = 0,
    Ocean = 1,
    Romance = 2,
    Sunset = 3,
    Party = 4,
    Fireplace = 5,
    Cozy = 6,
    Forest = 7,
    PastelColors = 8,
    WakeUp = 9,
    Bedtime = 10,
    WarmWhite = 11,
    Daylight = 12,
    CoolWhite = 13,
    NightLight = 14,
    Focus = 15,
    Relax = 16,
    TrueColors = 17,
    TvTime = 18,
    Plantgrowth = 19,
    Spring = 20,
    Summer = 21,
    Fall = 22,
    Deepdive = 23,
    Jungle = 24,
    Mojito = 25,
    Club = 26,
    Christmas = 27,
    Halloween = 28,
    Candlelight = 29,
    GoldenWhite = 30,
    Pulse = 31,
    Steampunk = 32,
}

impl WizMode {
    pub const RGB_SCENES: [Self; 32] = [
        Self::WarmWhite,
        Self::Daylight,
        Self::CoolWhite,
        Self::Ocean,
        Self::Romance,
        Self::Sunset,
        Self::Party,
        Self::Fireplace,
        Self::Cozy,
        Self::Forest,
        Self::PastelColors,
        Self::WakeUp,
        Self::Bedtime,
        Self::NightLight,
        Self::Focus,
        Self::Relax,
        Self::TrueColors,
        Self::TvTime,
        Self::Plantgrowth,
        Self::Spring,
        Self::Summer,
        Self::Fall,
        Self::Deepdive,
        Self::Jungle,
        Self::Mojito,
        Self::Club,
        Self::Christmas,
        Self::Halloween,
        Self::Candlelight,
        Self::GoldenWhite,
        Self::Pulse,
        Self::Steampunk,
    ];

    #[must_use]
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::Direct => "Direct",
            Self::Ocean => "Ocean",
            Self::Romance => "Romance",
            Self::Sunset => "Sunset",
            Self::Party => "Party",
            Self::Fireplace => "Fireplace",
            Self::Cozy => "Cozy",
            Self::Forest => "Forest",
            Self::PastelColors => "Pastel Colors",
            Self::WakeUp => "Wake up",
            Self::Bedtime => "Bedtime",
            Self::WarmWhite => "Warm White",
            Self::Daylight => "Daylight",
            Self::CoolWhite => "Cool White",
            Self::NightLight => "Night light",
            Self::Focus => "Focus",
            Self::Relax => "Relax",
            Self::TrueColors => "True colors",
            Self::TvTime => "TV time",
            Self::Plantgrowth => "Plantgrowth",
            Self::Spring => "Spring",
            Self::Summer => "Summer",
            Self::Fall => "Fall",
            Self::Deepdive => "Deepdive",
            Self::Jungle => "Jungle",
            Self::Mojito => "Mojito",
            Self::Club => "Club",
            Self::Christmas => "Christmas",
            Self::Halloween => "Halloween",
            Self::Candlelight => "Candlelight",
            Self::GoldenWhite => "Golden white",
            Self::Pulse => "Pulse",
            Self::Steampunk => "Steampunk",
        }
    }

    #[must_use]
    pub fn parse_cli(value: &str) -> Option<Self> {
        Self::RGB_SCENES
            .into_iter()
            .chain([Self::Direct])
            .find(|mode| mode.native_name().eq_ignore_ascii_case(value))
    }

    #[must_use]
    pub const fn from_scene_id(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Ocean),
            2 => Some(Self::Romance),
            3 => Some(Self::Sunset),
            4 => Some(Self::Party),
            5 => Some(Self::Fireplace),
            6 => Some(Self::Cozy),
            7 => Some(Self::Forest),
            8 => Some(Self::PastelColors),
            9 => Some(Self::WakeUp),
            10 => Some(Self::Bedtime),
            11 => Some(Self::WarmWhite),
            12 => Some(Self::Daylight),
            13 => Some(Self::CoolWhite),
            14 => Some(Self::NightLight),
            15 => Some(Self::Focus),
            16 => Some(Self::Relax),
            17 => Some(Self::TrueColors),
            18 => Some(Self::TvTime),
            19 => Some(Self::Plantgrowth),
            20 => Some(Self::Spring),
            21 => Some(Self::Summer),
            22 => Some(Self::Fall),
            23 => Some(Self::Deepdive),
            24 => Some(Self::Jungle),
            25 => Some(Self::Mojito),
            26 => Some(Self::Club),
            27 => Some(Self::Christmas),
            28 => Some(Self::Halloween),
            29 => Some(Self::Candlelight),
            30 => Some(Self::GoldenWhite),
            31 => Some(Self::Pulse),
            32 => Some(Self::Steampunk),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidSettings(&'static str);

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for InvalidSettings {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorCommand {
    color: Rgb8,
    brightness: u8,
}

impl ColorCommand {
    /// Creates a direct color command using the native 10..=100 brightness range.
    ///
    /// # Errors
    ///
    /// Returns an error when brightness is outside the range exposed by `OpenRGB`.
    pub fn new(color: Rgb8, brightness: u8) -> Result<Self, InvalidSettings> {
        validate_brightness(brightness)?;
        Ok(Self { color, brightness })
    }

    #[must_use]
    pub fn packet(self, device: &ConfiguredDevice) -> Vec<u8> {
        color_command(device, self.color, self.brightness)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneCommand {
    scene: WizMode,
    brightness: u8,
}

impl SceneCommand {
    /// Creates a native scene command for scene IDs 1..=32.
    ///
    /// # Errors
    ///
    /// Returns an error for Direct/zero, unknown scene IDs, or invalid brightness.
    pub fn new(scene: u8, brightness: u8) -> Result<Self, InvalidSettings> {
        validate_brightness(brightness)?;
        let scene = WizMode::from_scene_id(scene)
            .ok_or(InvalidSettings("Philips Wiz scene must be in 1..=32"))?;
        Ok(Self { scene, brightness })
    }

    #[must_use]
    pub fn packet(self) -> Vec<u8> {
        scene_command(self.scene, self.brightness)
    }
}

fn validate_brightness(brightness: u8) -> Result<(), InvalidSettings> {
    if (BRIGHTNESS_MIN..=BRIGHTNESS_MAX).contains(&brightness) {
        Ok(())
    } else {
        Err(InvalidSettings(
            "Philips Wiz brightness must be in 10..=100",
        ))
    }
}

fn nul_json(value: &Value) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(value).expect("JSON value serialization cannot fail");
    bytes.push(0);
    bytes
}

#[must_use]
pub fn color_command(device: &ConfiguredDevice, color: Rgb8, brightness: u8) -> Vec<u8> {
    let mut red = color.r;
    let mut green = color.g;
    let mut blue = color.b;
    let white = match device.white_strategy {
        WhiteStrategy::Average => {
            u8::try_from((u16::from(red) + u16::from(green) + u16::from(blue)) / 3)
                .unwrap_or(u8::MAX)
        }
        WhiteStrategy::Minimum => {
            let white = red.min(green).min(blue);
            if device.use_cool_white || device.use_warm_white {
                red -= white;
                green -= white;
                blue -= white;
            }
            white
        }
        WhiteStrategy::None => 0,
    };
    let state = red != 0 || green != 0 || blue != 0 || white != 0;
    // Keep keys sorted so serde_json's optional preserve_order feature
    // produces identical packets in the standalone driver and the desktop.
    nul_json(&json!({
        "method": "setPilot",
        "params": {
            "b": blue,
            "c": if device.use_cool_white { white } else { 0 },
            "dimming": brightness,
            "g": green,
            "r": red,
            "state": state,
            "w": if device.use_warm_white { white } else { 0 }
        }
    }))
}

#[must_use]
pub fn scene_command(scene: WizMode, brightness: u8) -> Vec<u8> {
    nul_json(&json!({
        "method": "setPilot",
        "params": { "dimming": brightness, "sceneId": scene as u8 }
    }))
}

#[must_use]
pub fn description(module_name: &str) -> ControllerDescription {
    let brightness = Some(BrightnessRange {
        min: BRIGHTNESS_MIN,
        max: BRIGHTNESS_MAX,
        current: BRIGHTNESS_MAX,
    });
    let mut modes = vec![ModeDescription {
        name: "Direct".into(),
        value: WizMode::Direct as u32,
        color_mode: ModeColorMode::PerLed,
        speed: None,
        brightness,
    }];
    if module_name.contains("RGB") {
        modes.extend(WizMode::RGB_SCENES.map(|mode| ModeDescription {
            name: mode.native_name().into(),
            value: mode as u32,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness,
        }));
    }
    ControllerDescription {
        name: "Philips Wiz".into(),
        vendor: "Philips".into(),
        description: "Philips Wiz Device".into(),
        device_type: DeviceType::Light,
        modes,
        zone_names: vec!["RGB Light".into()],
        led_names: vec!["RGB Light".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn configuration_matches_native_defaults_and_location() {
        let device = ConfiguredDevice::new("192.0.2.8", false, false, "Average").unwrap();
        assert_eq!(device.location(), "IP: 192.0.2.8");
        assert_eq!(device.white_strategy, WhiteStrategy::Average);
        assert_eq!(SETTINGS_KEY, "PhilipsWizDevices");
        assert_eq!(CONTROL_PORT, 38899);
    }

    #[test]
    fn system_config_request_and_parser_match_native_contract() {
        assert_eq!(SYSTEM_CONFIG_REQUEST, b"{\"method\":\"getSystemConfig\"}\0");
        let parsed = parse_system_config(br#"{"method":"getSystemConfig","result":{"fwVersion":"1.2.3","moduleName":"ESP10_SHRGB_31","mac":"AA:BB"}}"#).unwrap();
        assert_eq!(parsed.firmware_version, "1.2.3");
        assert_eq!(parsed.module_name, "ESP10_SHRGB_31");
        assert_eq!(parsed.mac, "AA:BB");
    }

    #[test]
    fn average_white_serialization_is_byte_exact() {
        let device = ConfiguredDevice::new("host", true, true, "Average").unwrap();
        assert_eq!(
            color_command(&device, Rgb8::new(30, 60, 90), 75),
            b"{\"method\":\"setPilot\",\"params\":{\"b\":90,\"c\":60,\"dimming\":75,\"g\":60,\"r\":30,\"state\":true,\"w\":60}}\0"
        );
    }

    #[test]
    fn minimum_white_subtracts_rgb_only_when_white_channel_enabled() {
        let device = ConfiguredDevice::new("host", true, false, "Minimum").unwrap();
        assert_eq!(
            color_command(&device, Rgb8::new(30, 60, 90), 100),
            b"{\"method\":\"setPilot\",\"params\":{\"b\":60,\"c\":30,\"dimming\":100,\"g\":30,\"r\":0,\"state\":true,\"w\":0}}\0"
        );
    }

    #[test]
    fn black_turns_state_off_and_scene_is_byte_exact() {
        let device = ConfiguredDevice::new("host", false, false, "None").unwrap();
        assert!(
            String::from_utf8(color_command(&device, Rgb8::BLACK, 10))
                .unwrap()
                .contains("\"state\":false")
        );
        assert_eq!(
            scene_command(WizMode::Ocean, 42),
            b"{\"method\":\"setPilot\",\"params\":{\"dimming\":42,\"sceneId\":1}}\0"
        );
    }

    #[test]
    fn rgb_models_expose_all_native_modes_in_native_order() {
        let model = description("ESP10_SHRGB_31");
        assert_eq!(model.name, "Philips Wiz");
        assert_eq!(model.modes.len(), 33);
        assert_eq!(model.modes[0].name, "Direct");
        assert_eq!(model.modes[1].name, "Warm White");
        assert_eq!(model.modes[4].name, "Ocean");
        assert_eq!(model.modes[32].name, "Steampunk");
        assert_eq!(model.zone_names, ["RGB Light"]);
        assert_eq!(model.led_names, ["RGB Light"]);
    }

    #[test]
    fn non_rgb_models_expose_direct_only() {
        let model = description("ESP10_SHTW_01");
        assert_eq!(model.modes.len(), 1);
    }

    #[test]
    fn command_wrappers_validate_native_ranges() {
        let device = ConfiguredDevice::new("host", false, false, WhiteStrategy::None).unwrap();
        assert_eq!(
            ColorCommand::new(Rgb8::new(1, 2, 3), 10)
                .unwrap()
                .packet(&device),
            color_command(&device, Rgb8::new(1, 2, 3), 10)
        );
        assert!(ColorCommand::new(Rgb8::BLACK, 9).is_err());
        assert_eq!(
            SceneCommand::new(32, 100).unwrap().packet(),
            scene_command(WizMode::Steampunk, 100)
        );
        assert!(SceneCommand::new(0, 100).is_err());
        assert!(SceneCommand::new(33, 100).is_err());
        assert!(SceneCommand::new(1, 101).is_err());
    }
}
