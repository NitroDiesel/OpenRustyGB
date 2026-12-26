//! Retroid and AYN handheld stick LEDs (`/sys/class/leds/rgb:*`).
//!
//! The devicetree model gates detection. Direct colors are decimal triplets in
//! `multi_intensity`, ordered by each LED's `multi_index`. Mode brightness goes
//! to every LED's `brightness` attribute.

#![forbid(unsafe_code)]

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};

pub const DETECTOR_NAME: &str = "Retroid/AYN RGB";
pub const VENDOR_NAME: &str = "Retroid/AYN";
pub const DEVICE_DESCRIPTION: &str = "Retroid/AYN RGB LED Device";
pub const MODEL_PATH: &str = "/sys/firmware/devicetree/base/model";
pub const LEDS_CLASS: &str = "/sys/class/leds";
pub const LED_NAME_PREFIX: &str = "rgb:";
pub const LEFT_ZONE_NAME: &str = "Left Stick";
pub const RIGHT_ZONE_NAME: &str = "Right Stick";

/// Native model test: a case-insensitive `retroid` or `ayn` substring.
#[must_use]
pub fn matches_model(model: &str) -> bool {
    let model = model.to_ascii_lowercase();
    model.contains("retroid") || model.contains("ayn")
}

#[must_use]
pub fn matches_led_name(name: &str) -> bool {
    name.starts_with(LED_NAME_PREFIX)
}

fn invalid_data(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn invalid_input(message: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Channel {
    Red,
    Green,
    Blue,
}

/// Position of each color channel in `multi_intensity`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChannelOrder([Channel; 3]);

impl ChannelOrder {
    pub const RGB: Self = Self([Channel::Red, Channel::Green, Channel::Blue]);

    /// Parses a `multi_index` line such as `blue green red`. A blank line means
    /// red, green, blue.
    ///
    /// # Errors
    ///
    /// Returns `InvalidData` unless red, green and blue each appear exactly
    /// once. Native indexes past its color array for some other lists.
    pub fn parse(line: &str) -> io::Result<Self> {
        let names: Vec<_> = line.split_whitespace().collect();
        if names.is_empty() {
            return Ok(Self::RGB);
        }
        let unsupported = || invalid_data(format!("unsupported multi_index channels {line:?}"));
        let channel = |name: &str| match name {
            "red" => Some(Channel::Red),
            "green" => Some(Channel::Green),
            "blue" => Some(Channel::Blue),
            _ => None,
        };
        let [first, second, third] = names[..] else {
            return Err(unsupported());
        };
        let (Some(first), Some(second), Some(third)) =
            (channel(first), channel(second), channel(third))
        else {
            return Err(unsupported());
        };
        if first == second || first == third || second == third {
            return Err(unsupported());
        }
        Ok(Self([first, second, third]))
    }

    /// Formats a `multi_intensity` value in this channel order.
    #[must_use]
    pub fn payload(self, color: Rgb8) -> String {
        let [first, second, third] = self.0.map(|channel| match channel {
            Channel::Red => color.r,
            Channel::Green => color.g,
            Channel::Blue => color.b,
        });
        format!("{first} {second} {third}")
    }

    /// Decodes a `multi_intensity` line. Fewer than three values are black and
    /// each value keeps its low byte, as in native.
    ///
    /// # Errors
    ///
    /// Returns `InvalidData` for a value that is not an unsigned integer.
    pub fn decode(self, line: &str) -> io::Result<Rgb8> {
        let values = line
            .split_whitespace()
            .map(|value| parse_number(value).map(|number| number.to_le_bytes()[0]))
            .collect::<io::Result<Vec<_>>>()?;
        let mut color = Rgb8::BLACK;
        if values.len() >= 3 {
            for (channel, value) in self.0.into_iter().zip(values) {
                match channel {
                    Channel::Red => color.r = value,
                    Channel::Green => color.g = value,
                    Channel::Blue => color.b = value,
                }
            }
        }
        Ok(color)
    }
}

fn parse_number(value: &str) -> io::Result<u32> {
    value
        .parse()
        .map_err(|_| invalid_data(format!("expected an unsigned integer, got {value:?}")))
}

/// First line of an attribute, or `None` when the attribute does not exist.
fn read_line(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(contents) => Ok(Some(contents.lines().next().unwrap_or_default().to_owned())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Reads an integer attribute. Missing or blank attributes are zero.
fn read_number(path: &Path) -> io::Result<u32> {
    match read_line(path)?.as_deref().map(str::trim) {
        None | Some("") => Ok(0),
        Some(value) => parse_number(value),
    }
}

/// Reads the devicetree model up to its first NUL.
fn read_model(path: &Path) -> io::Result<String> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(String::new()),
        Err(error) => return Err(error),
    };
    let model = bytes.split(|byte| *byte == 0).next().unwrap_or_default();
    Ok(String::from_utf8_lossy(model).into_owned())
}

/// Lists LED directories that match by name and have `multi_intensity`, sorted
/// so that `l1..l4` precede `r1..r4`.
fn led_directories(class: &Path, matches_name: fn(&str) -> bool) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(class) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut directories = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if matches_name(&entry.file_name().to_string_lossy())
            && path.join("multi_intensity").try_exists()?
        {
            directories.push(path);
        }
    }
    directories.sort();
    Ok(directories)
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Led {
    directory: PathBuf,
    order: ChannelOrder,
}

/// One detected handheld with at least one LED.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetroidAyn {
    model: String,
    leds: Vec<Led>,
}

/// Reads the model, LED list and channel orders. Nothing is written.
///
/// # Errors
///
/// Returns a read error or an unsupported `multi_index`. Missing files mean no
/// device.
pub fn detect_at(model_path: &Path, leds_class: &Path) -> io::Result<Option<RetroidAyn>> {
    detect_with(model_path, leds_class, matches_led_name)
}

fn detect_with(
    model_path: &Path,
    leds_class: &Path,
    matches_name: fn(&str) -> bool,
) -> io::Result<Option<RetroidAyn>> {
    let model = read_model(model_path)?;
    if !matches_model(&model) {
        return Ok(None);
    }
    let leds = led_directories(leds_class, matches_name)?
        .into_iter()
        .map(|directory| {
            let order = read_line(&directory.join("multi_index"))?
                .map_or(Ok(ChannelOrder::RGB), |line| ChannelOrder::parse(&line))?;
            Ok(Led { directory, order })
        })
        .collect::<io::Result<Vec<_>>>()?;
    Ok((!leds.is_empty()).then_some(RetroidAyn { model, leds }))
}

impl RetroidAyn {
    #[must_use]
    pub fn model(&self) -> &str {
        &self.model
    }

    #[must_use]
    pub fn led_count(&self) -> usize {
        self.leds.len()
    }

    pub fn led_directories(&self) -> impl Iterator<Item = &Path> {
        self.leds.iter().map(|led| led.directory.as_path())
    }

    /// The first LED directory with a trailing slash.
    #[must_use]
    pub fn location(&self) -> String {
        format!("{}/", self.leds[0].directory.display())
    }

    /// Current colors, decoded with each LED's own channel order.
    ///
    /// # Errors
    ///
    /// Returns a read error or malformed attribute.
    pub fn colors(&self) -> io::Result<Vec<Rgb8>> {
        self.leds
            .iter()
            .map(|led| {
                let line = read_line(&led.directory.join("multi_intensity"))?;
                led.order.decode(&line.unwrap_or_default())
            })
            .collect()
    }

    /// Current brightness of the first LED, which native shows for the device.
    ///
    /// # Errors
    ///
    /// Returns a read error or malformed attribute.
    pub fn brightness(&self) -> io::Result<u32> {
        read_number(&self.leds[0].directory.join("brightness"))
    }

    /// Maximum brightness of the first LED, which native uses for the device.
    ///
    /// # Errors
    ///
    /// Returns a read error or malformed attribute.
    pub fn max_brightness(&self) -> io::Result<u32> {
        read_number(&self.leds[0].directory.join("max_brightness"))
    }

    /// Describes the controller. The shared model stores brightness as `u8`, so
    /// larger sysfs limits are shown as 255.
    ///
    /// # Errors
    ///
    /// Returns a brightness read error.
    pub fn description(&self) -> io::Result<ControllerDescription> {
        let level = |value| u8::try_from(value).unwrap_or(u8::MAX);
        Ok(ControllerDescription {
            name: self.model.clone(),
            vendor: VENDOR_NAME.into(),
            description: DEVICE_DESCRIPTION.into(),
            device_type: DeviceType::Gamepad,
            modes: vec![ModeDescription {
                name: "Direct".into(),
                value: 0,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: level(self.max_brightness()?),
                    current: level(self.brightness()?),
                }),
            }],
            zone_names: vec![LEFT_ZONE_NAME.into(), RIGHT_ZONE_NAME.into()],
            led_names: (1..=self.leds.len())
                .map(|number| format!("LED {number}"))
                .collect(),
            capabilities: ControllerCapabilities::PER_LED_COLOR
                .union(ControllerCapabilities::BRIGHTNESS),
        })
    }

    /// LED ranges of the left and right zones. The right zone gets the extra
    /// LED when the count is odd.
    #[must_use]
    pub fn zones(&self) -> [Range<usize>; 2] {
        let split = self.leds.len() / 2;
        [0..split, split..self.leds.len()]
    }

    /// Writes consecutive colors from `start`. This covers whole-device, zone
    /// and single-LED updates. Every file is opened before the first write.
    ///
    /// # Errors
    ///
    /// Returns `InvalidInput` for a range outside the device, or the first open
    /// or write error. A write error can leave earlier LEDs changed.
    pub fn set_colors(&self, start: usize, colors: &[Rgb8]) -> io::Result<()> {
        let leds = start
            .checked_add(colors.len())
            .and_then(|end| self.leds.get(start..end))
            .ok_or_else(|| {
                invalid_input(format!(
                    "{} colors from LED {start} exceed the {} detected LEDs",
                    colors.len(),
                    self.leds.len()
                ))
            })?;
        let payloads = leds
            .iter()
            .zip(colors)
            .map(|(led, color)| led.order.payload(*color));
        write_attributes(leds, "multi_intensity", payloads)
    }

    /// Writes one brightness to every LED. Every file is opened before the
    /// first write.
    ///
    /// # Errors
    ///
    /// Returns `InvalidInput` above the first LED's maximum, or the first
    /// attribute error. A write error can leave earlier LEDs changed.
    pub fn set_brightness(&self, brightness: u32) -> io::Result<()> {
        let max = self.max_brightness()?;
        if brightness > max {
            return Err(invalid_input(format!(
                "brightness {brightness} exceeds the device maximum {max}"
            )));
        }
        let payloads = std::iter::repeat_n(brightness.to_string(), self.leds.len());
        write_attributes(&self.leds, "brightness", payloads)
    }
}

fn write_attributes(
    leds: &[Led],
    attribute: &str,
    payloads: impl Iterator<Item = String>,
) -> io::Result<()> {
    let files = leds
        .iter()
        .map(|led| {
            OpenOptions::new()
                .write(true)
                .truncate(true)
                .open(led.directory.join(attribute))
        })
        .collect::<io::Result<Vec<File>>>()?;
    for (mut file, payload) in files.into_iter().zip(payloads) {
        file.write_all(payload.as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    /// Windows cannot create `rgb:` directories, so fixtures use `rgb-`.
    fn fixture_name(name: &str) -> bool {
        name.starts_with("rgb-")
    }

    fn fixture(model: &[u8], leds: &[(&str, &str)]) -> TempDir {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("model"), model).unwrap();
        for (name, order) in leds {
            let led = root.path().join("leds").join(name);
            fs::create_dir_all(&led).unwrap();
            fs::write(led.join("multi_index"), format!("{order}\n")).unwrap();
            fs::write(led.join("multi_intensity"), "10 20 30\n").unwrap();
            fs::write(led.join("brightness"), "100\n").unwrap();
            fs::write(led.join("max_brightness"), "255\n").unwrap();
        }
        root
    }

    fn detect(root: &TempDir) -> io::Result<Option<RetroidAyn>> {
        let root = root.path();
        detect_with(&root.join("model"), &root.join("leds"), fixture_name)
    }

    fn attribute(root: &TempDir, led: &str, name: &str) -> String {
        fs::read_to_string(root.path().join("leds").join(led).join(name)).unwrap()
    }

    const MODEL: &[u8] = b"Retroid Pocket Nova\0";

    #[test]
    fn model_and_led_name_rules_match_native() {
        for model in ["Retroid Pocket Nova", "AYN Odin 2", "ayn thor", "x RETROID"] {
            assert!(matches_model(model), "{model}");
        }
        for model in ["", "Raspberry Pi 5", "Retro Handheld"] {
            assert!(!matches_model(model), "{model}");
        }
        assert!(matches_led_name("rgb:l1"));
        for name in ["", "rgb", "RGB:l1", "white:rgb:l1", "input1::capslock"] {
            assert!(!matches_led_name(name), "{name}");
        }
    }

    #[test]
    fn detection_requires_model_and_multicolor_leds() {
        let other = fixture(b"Other Handheld\0", &[("rgb-l1", "red green blue")]);
        assert_eq!(detect(&other).unwrap(), None);

        let empty = fixture(MODEL, &[]);
        assert_eq!(detect(&empty).unwrap(), None);
        fs::remove_file(empty.path().join("model")).unwrap();
        assert_eq!(detect(&empty).unwrap(), None);

        let order = "red green blue";
        let root = fixture(
            MODEL,
            &[("rgb-r1", order), ("rgb-l2", order), ("rgb-l1", order)],
        );
        let leds = root.path().join("leds");
        fs::create_dir(leds.join("rgb-plain")).unwrap();
        fs::create_dir(leds.join("capslock")).unwrap();
        fs::write(leds.join("capslock").join("multi_intensity"), "").unwrap();

        let device = detect(&root).unwrap().unwrap();
        assert_eq!(device.model(), "Retroid Pocket Nova");
        let names: Vec<_> = device
            .led_directories()
            .map(|path| path.file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(names, ["rgb-l1", "rgb-l2", "rgb-r1"]);
        assert!(device.location().ends_with("rgb-l1/"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn public_detector_uses_the_sysfs_led_prefix() {
        let order = "red green blue";
        let root = fixture(MODEL, &[("rgb:l1", order), ("rgb-l2", order)]);
        let device = detect_at(&root.path().join("model"), &root.path().join("leds"))
            .unwrap()
            .unwrap();
        assert_eq!(device.led_count(), 1);
    }

    #[test]
    fn channel_order_round_trips_every_permutation() {
        let color = Rgb8::new(1, 2, 3);
        for (order, payload) in [
            ("", "1 2 3"),
            ("red green blue", "1 2 3"),
            ("red blue green", "1 3 2"),
            ("green red blue", "2 1 3"),
            ("blue green red", "3 2 1"),
            ("green blue red", "2 3 1"),
            ("blue red green", "3 1 2"),
        ] {
            let order = ChannelOrder::parse(order).unwrap();
            assert_eq!(order.payload(color), payload);
            assert_eq!(order.decode(payload).unwrap(), color);
        }
    }

    #[test]
    fn unsupported_channel_lists_are_rejected() {
        for order in [
            "red",
            "red green",
            "white red green blue",
            "red red blue",
            "a b c",
        ] {
            let error = ChannelOrder::parse(order).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData, "{order}");
        }
        let root = fixture(MODEL, &[("rgb-l1", "red green blue white")]);
        assert!(detect(&root).is_err());
    }

    #[test]
    fn missing_channel_index_defaults_to_rgb() {
        let root = fixture(MODEL, &[("rgb-l1", "")]);
        fs::remove_file(root.path().join("leds/rgb-l1/multi_index")).unwrap();
        let device = detect(&root).unwrap().unwrap();
        assert_eq!(device.colors().unwrap(), [Rgb8::new(10, 20, 30)]);
    }

    #[test]
    fn state_reads_follow_native_integer_rules() {
        let order = ChannelOrder::RGB;
        assert_eq!(order.decode("1 2").unwrap(), Rgb8::BLACK);
        assert_eq!(order.decode("256 257 2").unwrap(), Rgb8::new(0, 1, 2));
        assert!(order.decode("1 x 3").is_err());

        let root = fixture(
            MODEL,
            &[("rgb-l1", "red green blue"), ("rgb-r1", "blue green red")],
        );
        let device = detect(&root).unwrap().unwrap();
        assert_eq!(
            device.colors().unwrap(),
            [Rgb8::new(10, 20, 30), Rgb8::new(30, 20, 10)]
        );
        assert_eq!(device.brightness().unwrap(), 100);
        assert_eq!(device.max_brightness().unwrap(), 255);
        fs::remove_file(root.path().join("leds/rgb-l1/brightness")).unwrap();
        assert_eq!(device.brightness().unwrap(), 0);
    }

    #[test]
    fn description_and_zones_match_native() {
        let order = "red green blue";
        let root = fixture(
            MODEL,
            &[("rgb-l1", order), ("rgb-r1", order), ("rgb-r2", order)],
        );
        let device = detect(&root).unwrap().unwrap();
        assert_eq!(device.zones(), [0..1, 1..3]);

        fs::write(root.path().join("leds/rgb-l1/max_brightness"), "4095").unwrap();
        let model = device.description().unwrap();
        assert_eq!(model.name, "Retroid Pocket Nova");
        assert_eq!(model.vendor, "Retroid/AYN");
        assert_eq!(model.device_type, DeviceType::Gamepad);
        assert_eq!(model.zone_names, ["Left Stick", "Right Stick"]);
        assert_eq!(model.led_names, ["LED 1", "LED 2", "LED 3"]);
        assert_eq!(model.modes.len(), 1);
        assert_eq!(
            model.modes[0].brightness,
            Some(BrightnessRange {
                min: 0,
                max: 255,
                current: 100
            })
        );
    }

    #[test]
    fn color_writes_use_each_led_order_and_requested_range() {
        let root = fixture(
            MODEL,
            &[("rgb-l1", "red green blue"), ("rgb-r1", "blue green red")],
        );
        let device = detect(&root).unwrap().unwrap();
        let color = Rgb8::new(255, 0, 7);
        device.set_colors(0, &[color, color]).unwrap();
        assert_eq!(attribute(&root, "rgb-l1", "multi_intensity"), "255 0 7");
        assert_eq!(attribute(&root, "rgb-r1", "multi_intensity"), "7 0 255");

        device.set_colors(1, &[Rgb8::BLACK]).unwrap();
        assert_eq!(attribute(&root, "rgb-l1", "multi_intensity"), "255 0 7");
        assert_eq!(attribute(&root, "rgb-r1", "multi_intensity"), "0 0 0");
        assert_eq!(attribute(&root, "rgb-l1", "brightness"), "100\n");

        for (start, count) in [(0, 3), (2, 1), (usize::MAX, 1)] {
            let error = device.set_colors(start, &vec![color; count]).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        }
        assert_eq!(attribute(&root, "rgb-r1", "multi_intensity"), "0 0 0");
    }

    #[test]
    fn brightness_writes_every_led_and_respects_the_maximum() {
        let order = "red green blue";
        let root = fixture(MODEL, &[("rgb-l1", order), ("rgb-r1", order)]);
        let device = detect(&root).unwrap().unwrap();
        assert!(device.set_brightness(256).is_err());
        assert_eq!(attribute(&root, "rgb-l1", "brightness"), "100\n");
        device.set_brightness(42).unwrap();
        for led in ["rgb-l1", "rgb-r1"] {
            assert_eq!(attribute(&root, led, "brightness"), "42");
            assert_eq!(attribute(&root, led, "multi_intensity"), "10 20 30\n");
        }
    }

    #[test]
    fn a_missing_attribute_fails_without_creating_it() {
        let root = fixture(MODEL, &[("rgb-l1", "red green blue")]);
        let device = detect(&root).unwrap().unwrap();
        let path = root.path().join("leds/rgb-l1/multi_intensity");
        fs::remove_file(&path).unwrap();
        assert!(device.set_colors(0, &[Rgb8::BLACK]).is_err());
        assert!(!path.exists());
    }
}
