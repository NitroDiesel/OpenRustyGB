#![forbid(unsafe_code)]

use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::PathBuf;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};

pub const SETTINGS_KEY: &str = "LinuxLEDDevices";
pub const ZONE_NAME: &str = "RGB Light";
pub const DESCRIPTION: &str = "Linux Sysfs LED Device";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfiguredDevice {
    pub name: String,
    pub red_path: String,
    pub green_path: String,
    pub blue_path: String,
    pub rgb_path: String,
}

impl ConfiguredDevice {
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        red_path: impl Into<String>,
        green_path: impl Into<String>,
        blue_path: impl Into<String>,
        rgb_path: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            red_path: red_path.into(),
            green_path: green_path.into(),
            blue_path: blue_path.into(),
            rgb_path: rgb_path.into(),
        }
    }

    #[must_use]
    pub fn location(&self) -> String {
        if self.rgb_path.is_empty() {
            format!(
                "R: {}\r\nG: {}\r\nB: {}",
                self.red_path, self.green_path, self.blue_path
            )
        } else {
            self.rgb_path.clone()
        }
    }

    #[must_use]
    pub fn description(&self) -> ControllerDescription {
        ControllerDescription {
            name: self.name.clone(),
            vendor: String::new(),
            description: DESCRIPTION.into(),
            device_type: DeviceType::LedStrip,
            modes: vec![ModeDescription {
                name: "Direct".into(),
                value: 0,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: None,
            }],
            zone_names: vec![ZONE_NAME.into()],
            led_names: vec![ZONE_NAME.into()],
            capabilities: ControllerCapabilities::PER_LED_COLOR,
        }
    }

    #[must_use]
    pub fn writes_for(&self, color: Rgb8) -> Vec<(PathBuf, String)> {
        if self.rgb_path.is_empty() {
            let red = color.r.max(1);
            let green = color.g.max(1);
            let blue = color.b.max(1);
            vec![
                (
                    PathBuf::from(format!("{}brightness", self.red_path)),
                    red.to_string(),
                ),
                (
                    PathBuf::from(format!("{}brightness", self.green_path)),
                    green.to_string(),
                ),
                (
                    PathBuf::from(format!("{}brightness", self.blue_path)),
                    blue.to_string(),
                ),
            ]
        } else {
            vec![
                (
                    PathBuf::from(format!("{}brightness", self.rgb_path)),
                    "255".into(),
                ),
                (
                    PathBuf::from(format!("{}multi_intensity", self.rgb_path)),
                    format!("{} {} {}", color.r, color.g, color.b),
                ),
            ]
        }
    }

    /// Applies one Direct color update to the configured Linux LED sysfs attributes.
    ///
    /// # Errors
    ///
    /// Returns the first file-open, write, or flush error. No fallback path is selected.
    pub fn apply(&self, color: Rgb8) -> io::Result<()> {
        for (path, value) in self.writes_for(color) {
            let mut file = OpenOptions::new().write(true).open(path)?;
            file.write_all(value.as_bytes())?;
            file.flush()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

    fn fixture_root() -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let sequence = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "openrustygb-linux-led-{}-{unique}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        root
    }

    fn prefix(path: &std::path::Path) -> String {
        format!("{}{}", path.display(), std::path::MAIN_SEPARATOR)
    }

    #[test]
    fn separate_channel_location_and_zero_floor_match_native() {
        let device = ConfiguredDevice::new("Phone", "r/", "g/", "b/", "");
        assert_eq!(device.location(), "R: r/\r\nG: g/\r\nB: b/");
        let writes = device.writes_for(Rgb8::new(0, 2, 255));
        assert_eq!(writes[0], (PathBuf::from("r/brightness"), "1".into()));
        assert_eq!(writes[1], (PathBuf::from("g/brightness"), "2".into()));
        assert_eq!(writes[2], (PathBuf::from("b/brightness"), "255".into()));
    }

    #[test]
    fn multicolor_path_uses_full_brightness_and_direct_triplet() {
        let device = ConfiguredDevice::new("MC", "", "", "", "/sys/led/");
        assert_eq!(device.location(), "/sys/led/");
        assert_eq!(
            device.writes_for(Rgb8::new(0, 16, 255)),
            vec![
                (PathBuf::from("/sys/led/brightness"), "255".into()),
                (PathBuf::from("/sys/led/multi_intensity"), "0 16 255".into())
            ]
        );
    }

    #[test]
    fn separate_channel_apply_writes_native_decimal_values() {
        let root = fixture_root();
        let r = root.join("r");
        let g = root.join("g");
        let b = root.join("b");
        for dir in [&r, &g, &b] {
            fs::create_dir(dir).unwrap();
            fs::write(dir.join("brightness"), "").unwrap();
        }
        let device = ConfiguredDevice::new("Fixture", prefix(&r), prefix(&g), prefix(&b), "");
        device.apply(Rgb8::new(0, 17, 255)).unwrap();
        assert_eq!(fs::read_to_string(r.join("brightness")).unwrap(), "1");
        assert_eq!(fs::read_to_string(g.join("brightness")).unwrap(), "17");
        assert_eq!(fs::read_to_string(b.join("brightness")).unwrap(), "255");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn multicolor_apply_writes_brightness_then_intensity() {
        let root = fixture_root();
        fs::write(root.join("brightness"), "").unwrap();
        fs::write(root.join("multi_intensity"), "").unwrap();
        let device = ConfiguredDevice::new("Fixture", "", "", "", prefix(&root));
        device.apply(Rgb8::new(1, 2, 3)).unwrap();
        assert_eq!(fs::read_to_string(root.join("brightness")).unwrap(), "255");
        assert_eq!(
            fs::read_to_string(root.join("multi_intensity")).unwrap(),
            "1 2 3"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn model_preserves_single_direct_led() {
        let device = ConfiguredDevice::new("Configured", "r/", "g/", "b/", "");
        let model = device.description();
        assert_eq!(model.name, "Configured");
        assert!(model.vendor.is_empty());
        assert_eq!(model.description, DESCRIPTION);
        assert_eq!(model.device_type, DeviceType::LedStrip);
        assert_eq!(model.modes.len(), 1);
        assert_eq!(model.modes[0].value, 0);
        assert_eq!(model.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(model.zone_names, [ZONE_NAME]);
        assert_eq!(model.led_names, [ZONE_NAME]);
    }
}
