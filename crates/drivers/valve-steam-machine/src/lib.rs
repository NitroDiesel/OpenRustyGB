//! Valve Steam Machine `leds-valve` sysfs LEDs (`/sys/class/leds/*valve-leds*`).
//!
//! Detection is Linux-only. Direct writes `multi_intensity` as decimal `R G B`.
//! Hardware effects, `brightness_scale`, and delay live on the first LED after
//! native descending-index sort.

#![forbid(unsafe_code)]

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};

pub const SYSFS_LEDS_CLASS: &str = "/sys/class/leds";
pub const NAME_NEEDLE: &str = "valve-leds";
pub const DEVICE_NAME: &str = "Valve Steam Machine";
pub const VENDOR_NAME: &str = "Valve";
pub const DEVICE_DESCRIPTION: &str = "Valve Steam Machine Device";
pub const ZONE_NAME: &str = "Steam Machine LEDs";
pub const MANUAL_EFFECT: &str = "manual";
pub const DIRECT_MODE_NAME: &str = "Direct";
pub const SPEED_MIN: u32 = 20;
pub const SPEED_MAX: u32 = 0;
pub const BRIGHTNESS_MAX: u8 = 0xFF;

#[must_use]
pub fn with_trailing_slash(path: &str) -> String {
    if path.ends_with('/') {
        path.to_owned()
    } else {
        format!("{path}/")
    }
}

/// Native `GetLEDNumber`: last `[digits]` in the directory name, else 0.
#[must_use]
pub fn led_number(path: &str) -> i32 {
    let name = Path::new(path)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or(path);
    let Some(start) = name.rfind('[') else {
        return 0;
    };
    let Some(end) = name.rfind(']') else {
        return 0;
    };
    if end <= start {
        return 0;
    }
    let digits = &name[start + 1..end];
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return 0;
    }
    digits.parse().unwrap_or(0)
}

/// Native sort: highest bracket index first (`[16]` ... `[0]`).
pub fn sort_led_paths(paths: &mut [String]) {
    paths.sort_by_key(|path| std::cmp::Reverse(led_number(path)));
}

/// Lists `*valve-leds*` entries under a sysfs class directory. Does not write.
///
/// # Errors
///
/// Returns the directory-read error. Missing class directories yield an empty list.
pub fn discover(class_dir: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(class_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_name().to_string_lossy().contains(NAME_NEEDLE) {
            paths.push(entry.path().to_string_lossy().into_owned());
        }
    }
    sort_led_paths(&mut paths);
    Ok(paths)
}

#[must_use]
pub fn color_payload(color: Rgb8) -> String {
    format!("{} {} {}", color.r, color.g, color.b)
}

#[must_use]
pub fn led_name(index: usize) -> String {
    format!("Steam Machine LED {index}")
}

#[must_use]
pub fn mode_name(effect: &str) -> String {
    if effect == MANUAL_EFFECT {
        return DIRECT_MODE_NAME.into();
    }
    let mut chars = effect.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[must_use]
pub fn mode_color_mode(effect: &str) -> ModeColorMode {
    match effect {
        "off" => ModeColorMode::None,
        "rainbow" | "demo" => ModeColorMode::Random,
        _ => ModeColorMode::PerLed,
    }
}

#[must_use]
pub fn mode_has_speed(effect: &str) -> bool {
    matches!(effect, "breath" | "patrol" | "rainbow" | "demo")
}

/// Whitespace-separated unique tokens from `effect_index`.
#[must_use]
pub fn parse_effect_index(contents: &str) -> Vec<String> {
    let mut effects = Vec::new();
    for token in contents.split_whitespace() {
        if !effects.iter().any(|existing| existing == token) {
            effects.push(token.to_owned());
        }
    }
    effects
}

#[must_use]
pub fn description(led_count: usize, effects: &[String]) -> ControllerDescription {
    let modes = effects
        .iter()
        .enumerate()
        .map(|(index, effect)| ModeDescription {
            name: mode_name(effect),
            value: u32::try_from(index).unwrap_or(u32::MAX),
            color_mode: mode_color_mode(effect),
            speed: mode_has_speed(effect).then_some(SpeedRange {
                min: SPEED_MIN,
                max: SPEED_MAX,
                current: SPEED_MIN,
            }),
            brightness: (effect != "off").then_some(BrightnessRange {
                min: 0,
                max: BRIGHTNESS_MAX,
                current: BRIGHTNESS_MAX,
            }),
        })
        .collect();
    ControllerDescription {
        name: DEVICE_NAME.into(),
        vendor: VENDOR_NAME.into(),
        description: DEVICE_DESCRIPTION.into(),
        device_type: DeviceType::LedStrip,
        modes,
        zone_names: vec![ZONE_NAME.into()],
        led_names: (0..led_count).map(led_name).collect(),
        capabilities: ControllerCapabilities::PER_LED_COLOR.union(ControllerCapabilities::EFFECTS),
    }
}

fn write_attr(path: &Path, value: &str) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).open(path)?;
    file.write_all(value.as_bytes())?;
    file.flush()?;
    Ok(())
}

/// Writes one Direct color per LED `multi_intensity` file in native order.
///
/// # Errors
///
/// Returns a color-count mismatch as `InvalidInput`, or the first write error.
pub fn apply_colors(led_dirs: &[String], colors: &[Rgb8]) -> io::Result<()> {
    if led_dirs.len() != colors.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Valve Steam Machine requires {} colors, got {}",
                led_dirs.len(),
                colors.len()
            ),
        ));
    }
    for (dir, color) in led_dirs.iter().zip(colors) {
        let path = PathBuf::from(with_trailing_slash(dir) + "multi_intensity");
        write_attr(&path, &color_payload(*color))?;
    }
    Ok(())
}

/// Writes native effect, `brightness_scale`, and delay on the first LED.
///
/// # Errors
///
/// Returns the first write error. Missing optional files are skipped only when
/// the caller omits those paths.
pub fn apply_mode(
    first_led_dir: &str,
    effect: &str,
    brightness: Option<u32>,
    delay: Option<u32>,
) -> io::Result<()> {
    let base = with_trailing_slash(first_led_dir);
    write_attr(&PathBuf::from(format!("{base}effect")), effect)?;
    if let Some(value) = brightness {
        write_attr(
            &PathBuf::from(format!("{base}brightness_scale")),
            &value.to_string(),
        )?;
    }
    if let Some(value) = delay {
        write_attr(&PathBuf::from(format!("{base}delay")), &value.to_string())?;
    }
    Ok(())
}

/// Reads whitespace-separated effect names from `effect_index`.
///
/// # Errors
///
/// Returns the file-open or read error. A missing file yields an empty list.
pub fn read_effects(first_led_dir: &str) -> io::Result<Vec<String>> {
    let path = PathBuf::from(with_trailing_slash(first_led_dir) + "effect_index");
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut contents = String::new();
    for line in BufReader::new(file).lines() {
        contents.push_str(&line?);
        contents.push(' ');
    }
    Ok(parse_effect_index(&contents))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static NEXT: AtomicU64 = AtomicU64::new(0);

    fn fixture() -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "openrustygb-valve-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn led_number_reads_last_bracket_digits() {
        assert_eq!(led_number("/sys/class/leds/valve-leds[2]"), 2);
        assert_eq!(led_number("/sys/class/leds/valve-leds[10]"), 10);
        assert_eq!(led_number("/sys/class/leds/other"), 0);
        assert_eq!(led_number("/sys/class/leds/valve-leds[x]"), 0);
    }

    #[test]
    fn sort_is_descending_index() {
        let mut paths = [
            "/sys/class/leds/valve-leds[1]".into(),
            "/sys/class/leds/valve-leds[10]".into(),
            "/sys/class/leds/valve-leds[2]".into(),
        ];
        sort_led_paths(&mut paths);
        assert_eq!(
            paths,
            [
                "/sys/class/leds/valve-leds[10]",
                "/sys/class/leds/valve-leds[2]",
                "/sys/class/leds/valve-leds[1]",
            ]
        );
    }

    #[test]
    fn discover_filters_and_sorts_valve_leds() {
        let root = fixture();
        let class = root.join("valve-leds-class");
        assert_eq!(discover(&class).unwrap().len(), 0);
        fs::create_dir(&class).unwrap();
        fs::create_dir(class.join("valve-leds[1]")).unwrap();
        fs::create_dir(class.join("valve-leds[3]")).unwrap();
        fs::create_dir(class.join("input1-capslock")).unwrap();
        let found = discover(&class).unwrap();
        assert_eq!(found.len(), 2);
        assert!(found[0].ends_with("valve-leds[3]"));
        assert!(found[1].ends_with("valve-leds[1]"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn apply_colors_writes_decimal_rgb_multi_intensity() {
        let root = fixture();
        let led0 = root.join("valve-leds[1]");
        fs::create_dir(&led0).unwrap();
        fs::write(led0.join("multi_intensity"), "").unwrap();
        apply_colors(
            &[led0.to_string_lossy().into_owned()],
            &[Rgb8::new(10, 20, 30)],
        )
        .unwrap();
        assert_eq!(
            fs::read_to_string(led0.join("multi_intensity")).unwrap(),
            "10 20 30"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn apply_colors_rejects_count_mismatch_before_write() {
        let error = apply_colors(&["/tmp/x".into()], &[Rgb8::BLACK, Rgb8::BLACK]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn apply_mode_writes_effect_brightness_and_delay() {
        let root = fixture();
        let led0 = root.join("valve-leds[0]");
        fs::create_dir(&led0).unwrap();
        fs::write(led0.join("effect"), "").unwrap();
        fs::write(led0.join("brightness_scale"), "").unwrap();
        fs::write(led0.join("delay"), "").unwrap();
        apply_mode(&led0.to_string_lossy(), "rainbow", Some(0x80), Some(5)).unwrap();
        assert_eq!(fs::read_to_string(led0.join("effect")).unwrap(), "rainbow");
        assert_eq!(
            fs::read_to_string(led0.join("brightness_scale")).unwrap(),
            "128"
        );
        assert_eq!(fs::read_to_string(led0.join("delay")).unwrap(), "5");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn mode_names_and_flags_match_native() {
        assert_eq!(mode_name("manual"), "Direct");
        assert_eq!(mode_name("rainbow"), "Rainbow");
        assert_eq!(mode_color_mode("off"), ModeColorMode::None);
        assert_eq!(mode_color_mode("demo"), ModeColorMode::Random);
        assert_eq!(mode_color_mode("manual"), ModeColorMode::PerLed);
        assert!(mode_has_speed("breath"));
        assert!(!mode_has_speed("manual"));
        assert_eq!(
            parse_effect_index("manual off rainbow manual"),
            ["manual", "off", "rainbow"]
        );
    }
}
