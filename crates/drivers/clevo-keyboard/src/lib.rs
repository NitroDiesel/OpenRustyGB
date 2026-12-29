//! Clevo ITE 8291 / 829x per-key RGB keyboard.
//!
//! Packet builders follow native `ClevoKeyboardController`. This crate does
//! not open HID devices.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter,
    send_feature, write_exact,
};

mod layout;
mod protocol;

pub use layout::{KEYS_829X, KEYS_8291, Key};
pub use protocol::{
    BRIGHTNESS_MAX_829X, BRIGHTNESS_MAX_8291, BRIGHTNESS_MIN, BUFFER_MAP_LEN_829X, CMD_829X_ANIM,
    CMD_829X_BRIGHTNESS, CMD_829X_CLEAR, CMD_829X_RANDOM_COLOR, CMD_829X_SAVE_BIOS,
    CMD_829X_SCAN_COLOR, CMD_829X_SET_LED, CMD_829X_SNAKE_COLOR, CMD_829X_STOP_ANIM,
    CMD_829X_WAVE_COLOR, CMD_8291_COLOR, CMD_8291_MODE, CMD_8291_ROW, COLOR_CUSTOM_829X,
    COLOR_SLOT_BASE_829X, COLS_829X, COLS_8291, DIRECT_MODE, Direct829x, Direct8291,
    Effect829xRequest, LEDS_829X, LEDS_8291, MODE_829X_BLINK, MODE_829X_BREATH, MODE_829X_FN_COLOR,
    MODE_829X_RAINBOW_CYCLE, MODE_829X_RAINBOW_GRAD, MODE_829X_RANDOM, MODE_829X_SCAN,
    MODE_829X_SNAKE, MODE_829X_WAVE, MODE_8291_AURORA, MODE_8291_BREATH, MODE_8291_MARQUEE,
    MODE_8291_RAINBOW, MODE_8291_RAINDROP, MODE_8291_REACTIVE, MODE_8291_RIPPLE, MODE_8291_SPARK,
    MODE_8291_WAVE, MODE_FLAG_8291, OFF_MODE, POWER_OFF_8291, POWER_ON_8291, PRESET_SLOT_BASE_829X,
    REPORT_829X_LEN, REPORT_8291_LEN, REPORT_ID_829X, ROW_8291_LEN, ROWS, SPEED_DEFAULT, SPEED_MAX,
    SPEED_MIN, brightness_speed_829x, brightness_speed_829x_if_changed, clamp_brightness_829x,
    clamp_brightness_8291, clear_bios_829x, command_829x, direct_mode_8291, effect_829x,
    led_id_829x, mode_8291, mode_color_8291, off_829x, off_8291, row_data_8291, row_select_8291,
    save_bios_829x, stop_animation_829x, wave_behaviour_8291,
};

pub const ITE_VID: u16 = 0x048D;
pub const PID_8291: u16 = 0x600B;
pub const PID_829X: u16 = 0x8910;

/// `REGISTER_HID_DETECTOR_PU` usage page `0xFF03`, usage `0x01`.
pub const MATCH_8291: HidDeviceMatch = HidDeviceMatch {
    vendor_id: ITE_VID,
    product_id: PID_8291,
    interface_number: None,
    usage_page: Some(0xFF03),
    usage: Some(0x01),
};

/// `REGISTER_HID_DETECTOR_PU` usage page `0xFF89`, usage `0xCC`.
pub const MATCH_829X: HidDeviceMatch = HidDeviceMatch {
    vendor_id: ITE_VID,
    product_id: PID_829X,
    interface_number: None,
    usage_page: Some(0xFF89),
    usage: Some(0xCC),
};

pub const MATCHES: [HidDeviceMatch; 2] = [MATCH_8291, MATCH_829X];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyboardKind {
    Ite8291,
    Ite829x,
}

impl KeyboardKind {
    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        match self {
            Self::Ite8291 => MATCH_8291,
            Self::Ite829x => MATCH_829X,
        }
    }

    #[must_use]
    pub const fn cols(self) -> usize {
        match self {
            Self::Ite8291 => COLS_8291,
            Self::Ite829x => COLS_829X,
        }
    }

    #[must_use]
    pub const fn hardware_leds(self) -> usize {
        match self {
            Self::Ite8291 => LEDS_8291,
            Self::Ite829x => LEDS_829X,
        }
    }

    #[must_use]
    pub const fn brightness_max(self) -> u8 {
        match self {
            Self::Ite8291 => BRIGHTNESS_MAX_8291,
            Self::Ite829x => BRIGHTNESS_MAX_829X,
        }
    }

    #[must_use]
    pub const fn keys(self) -> &'static [Key] {
        match self {
            Self::Ite8291 => &KEYS_8291,
            Self::Ite829x => &KEYS_829X,
        }
    }

    #[must_use]
    pub const fn buffer_map_len(self) -> usize {
        match self {
            Self::Ite8291 => LEDS_8291,
            Self::Ite829x => BUFFER_MAP_LEN_829X,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorCountError {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for ColorCountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "expected {} Clevo color bytes or LEDs, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for ColorCountError {}

#[derive(Debug)]
pub enum WriteError<E> {
    Report(ColorCountError),
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for WriteError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(f, "{error}"),
            Self::Transport(error) => write!(f, "Clevo keyboard report failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for WriteError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Report(error) => Some(error),
            Self::Transport(error) => Some(error),
        }
    }
}

#[derive(Debug)]
pub enum Direct8291WriteError<Fe, Oe> {
    Report(ColorCountError),
    Feature(Fe),
    Output(ExactWriteError<Oe>),
}

impl<Fe: fmt::Display, Oe: fmt::Display> fmt::Display for Direct8291WriteError<Fe, Oe> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(f, "{error}"),
            Self::Feature(error) => write!(f, "Clevo 8291 feature report failed: {error}"),
            Self::Output(error) => write!(f, "Clevo 8291 row output failed: {error}"),
        }
    }
}

impl<Fe: std::error::Error + 'static, Oe: std::error::Error + 'static> std::error::Error
    for Direct8291WriteError<Fe, Oe>
{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Report(error) => Some(error),
            Self::Feature(error) => Some(error),
            Self::Output(error) => Some(error),
        }
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_kind(endpoint).is_some()
}

#[must_use]
pub fn match_kind(endpoint: &HidEndpointInfo) -> Option<KeyboardKind> {
    if MATCH_8291.matches(endpoint) {
        Some(KeyboardKind::Ite8291)
    } else if MATCH_829X.matches(endpoint) {
        Some(KeyboardKind::Ite829x)
    } else {
        None
    }
}

#[must_use]
pub fn firmware_version(release_number: u16) -> String {
    format!("{}.{:02}", release_number >> 8, release_number & 0xFF)
}

/// Maps per-key colors onto the native hardware grid used by `SendColors`.
///
/// # Errors
///
/// Returns [`ColorCountError`] unless `colors` matches the `KeyboardLayoutManager`
/// LED count for `kind`.
pub fn pack_matrix_colors(kind: KeyboardKind, colors: &[Rgb8]) -> Result<Vec<u8>, ColorCountError> {
    let keys = kind.keys();
    if colors.len() != keys.len() {
        return Err(ColorCountError {
            expected: keys.len(),
            actual: colors.len(),
        });
    }
    let cols = kind.cols();
    let map_len = kind.buffer_map_len();
    let mut buffer_map = vec![Rgb8::BLACK; map_len];
    for (key, color) in keys.iter().zip(colors) {
        let value = usize::from(key.value);
        if value < map_len {
            buffer_map[value] = *color;
        }
    }
    let mut packed = vec![0_u8; kind.hardware_leds() * 3];
    for row in 0..ROWS {
        for col in 0..cols {
            let seq = row * cols + col;
            let led_id = match kind {
                KeyboardKind::Ite8291 => seq,
                KeyboardKind::Ite829x => usize::from(led_id_829x(
                    u8::try_from(row).unwrap_or(0),
                    u8::try_from(col).unwrap_or(0),
                )),
            };
            let color = buffer_map.get(led_id).copied().unwrap_or(Rgb8::BLACK);
            packed[seq * 3] = color.r;
            packed[seq * 3 + 1] = color.g;
            packed[seq * 3 + 2] = color.b;
        }
    }
    Ok(packed)
}

/// Builds ITE 8291 Direct reports from `KeyboardLayoutManager` LED colors.
///
/// # Errors
///
/// Returns [`ColorCountError`] unless `colors` has 102 entries.
pub fn direct_8291_from_leds(
    colors: &[Rgb8],
    brightness: u8,
) -> Result<Direct8291, ColorCountError> {
    Direct8291::from_packed(
        &pack_matrix_colors(KeyboardKind::Ite8291, colors)?,
        brightness,
    )
}

/// Builds ITE 829x Direct reports from `KeyboardLayoutManager` LED colors.
///
/// # Errors
///
/// Returns [`ColorCountError`] unless `colors` has 105 entries.
pub fn direct_829x_from_leds(
    colors: &[Rgb8],
    brightness: u8,
    speed: u8,
) -> Result<Direct829x, ColorCountError> {
    Direct829x::from_packed(
        &pack_matrix_colors(KeyboardKind::Ite829x, colors)?,
        brightness,
        speed,
    )
}

/// Sends native ITE 8291 Direct feature and output reports.
///
/// # Errors
///
/// Returns [`Direct8291WriteError::Report`] before any write when the color
/// count is wrong. Feature failures stop before later row output writes.
pub fn apply_direct_8291<F, O>(
    feature: &mut F,
    output: &mut O,
    colors: &[Rgb8],
    brightness: u8,
) -> Result<(), Direct8291WriteError<F::Error, O::Error>>
where
    F: FeatureWriter<REPORT_8291_LEN>,
    O: OutputWriter<ROW_8291_LEN>,
{
    let reports =
        direct_8291_from_leds(colors, brightness).map_err(Direct8291WriteError::Report)?;
    send_feature(feature, &reports.mode).map_err(Direct8291WriteError::Feature)?;
    for (select, row) in &reports.rows {
        send_feature(feature, select).map_err(Direct8291WriteError::Feature)?;
        write_exact(output, row).map_err(Direct8291WriteError::Output)?;
    }
    Ok(())
}

/// Sends native ITE 829x Direct feature reports.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the color count is
/// wrong.
pub fn apply_direct_829x<W: FeatureWriter<REPORT_829X_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
    brightness: u8,
    speed: u8,
) -> Result<(), WriteError<W::Error>> {
    let reports = direct_829x_from_leds(colors, brightness, speed).map_err(WriteError::Report)?;
    send_feature(writer, &reports.brightness).map_err(WriteError::Transport)?;
    for report in &reports.leds {
        send_feature(writer, report).map_err(WriteError::Transport)?;
    }
    Ok(())
}

/// Sends one ITE 8291 8-byte feature report.
///
/// # Errors
///
/// Returns the feature-report transport error.
pub fn apply_feature_8291<W: FeatureWriter<REPORT_8291_LEN>>(
    writer: &mut W,
    report: &OutputReport<REPORT_8291_LEN>,
) -> Result<(), W::Error> {
    send_feature(writer, report)
}

/// Sends ITE 829x feature reports in order.
///
/// # Errors
///
/// Stops on the first feature-report transport error.
pub fn apply_features_829x<W: FeatureWriter<REPORT_829X_LEN>>(
    writer: &mut W,
    reports: &[OutputReport<REPORT_829X_LEN>],
) -> Result<(), W::Error> {
    for report in reports {
        send_feature(writer, report)?;
    }
    Ok(())
}

#[must_use]
pub fn description(kind: KeyboardKind) -> ControllerDescription {
    match kind {
        KeyboardKind::Ite8291 => description_8291(),
        KeyboardKind::Ite829x => description_829x(),
    }
}

fn description_8291() -> ControllerDescription {
    let brightness = brightness_range(BRIGHTNESS_MAX_8291);
    let inverted_speed = SpeedRange {
        min: u32::from(SPEED_MAX),
        max: u32::from(SPEED_MIN),
        current: u32::from(SPEED_DEFAULT),
    };
    let mut modes = vec![direct_mode(brightness)];
    modes.push(effect_mode(
        "Rainbow",
        u32::from(MODE_8291_RAINBOW),
        ModeColorMode::None,
        Some(inverted_speed),
        Some(brightness),
    ));
    for (name, value) in [
        ("Wave", MODE_8291_WAVE),
        ("Breathing", MODE_8291_BREATH),
        ("Reactive", MODE_8291_REACTIVE),
        ("Ripple", MODE_8291_RIPPLE),
        ("Marquee", MODE_8291_MARQUEE),
        ("Raindrop", MODE_8291_RAINDROP),
        ("Aurora", MODE_8291_AURORA),
        ("Spark", MODE_8291_SPARK),
    ] {
        modes.push(effect_mode(
            name,
            u32::from(value),
            ModeColorMode::ModeSpecific,
            Some(inverted_speed),
            Some(brightness),
        ));
    }
    modes.push(off_mode());
    controller("CLEVO Keyboard", modes, &KEYS_8291)
}

fn description_829x() -> ControllerDescription {
    let brightness = brightness_range(BRIGHTNESS_MAX_829X);
    let speed = SpeedRange {
        min: u32::from(SPEED_MIN),
        max: u32::from(SPEED_MAX),
        current: u32::from(SPEED_DEFAULT),
    };
    let mut modes = vec![direct_mode(brightness)];
    for (name, value, color_mode, has_speed) in [
        ("Wave", MODE_829X_WAVE, ModeColorMode::ModeSpecific, true),
        (
            "Breathing",
            MODE_829X_BREATH,
            ModeColorMode::ModeSpecific,
            true,
        ),
        (
            "Flashing",
            MODE_829X_BLINK,
            ModeColorMode::ModeSpecific,
            true,
        ),
        (
            "Random",
            MODE_829X_RANDOM,
            ModeColorMode::ModeSpecific,
            true,
        ),
        ("Scan", MODE_829X_SCAN, ModeColorMode::ModeSpecific, true),
        ("Snake", MODE_829X_SNAKE, ModeColorMode::ModeSpecific, true),
        (
            "Spectrum Cycle",
            MODE_829X_RAINBOW_CYCLE,
            ModeColorMode::None,
            true,
        ),
        (
            "Rainbow Wave",
            MODE_829X_RAINBOW_GRAD,
            ModeColorMode::None,
            true,
        ),
        (
            "Fn Highlight",
            MODE_829X_FN_COLOR,
            ModeColorMode::ModeSpecific,
            false,
        ),
    ] {
        modes.push(effect_mode(
            name,
            u32::from(value),
            color_mode,
            has_speed.then_some(speed),
            Some(brightness),
        ));
    }
    modes.push(off_mode());
    controller("CLEVO Keyboard", modes, &KEYS_829X)
}

fn controller(name: &str, modes: Vec<ModeDescription>, keys: &[Key]) -> ControllerDescription {
    ControllerDescription {
        name: name.into(),
        vendor: "CLEVO Computers".into(),
        description: "CLEVO Laptop Keyboard".into(),
        device_type: DeviceType::Keyboard,
        modes,
        zone_names: vec!["Keyboard".into()],
        led_names: keys.iter().map(|key| key.name.to_string()).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

fn direct_mode(brightness: BrightnessRange) -> ModeDescription {
    ModeDescription {
        name: "Direct".into(),
        value: u32::from(DIRECT_MODE),
        color_mode: ModeColorMode::PerLed,
        speed: None,
        brightness: Some(brightness),
    }
}

fn off_mode() -> ModeDescription {
    ModeDescription {
        name: "Off".into(),
        value: u32::from(OFF_MODE),
        color_mode: ModeColorMode::None,
        speed: None,
        brightness: None,
    }
}

fn effect_mode(
    name: &str,
    value: u32,
    color_mode: ModeColorMode,
    speed: Option<SpeedRange>,
    brightness: Option<BrightnessRange>,
) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value,
        color_mode,
        speed,
        brightness,
    }
}

const fn brightness_range(max: u8) -> BrightnessRange {
    BrightnessRange {
        min: BRIGHTNESS_MIN,
        max,
        current: max,
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct FeatureCapture<const N: usize> {
        reports: Vec<[u8; N]>,
    }

    impl<const N: usize> FeatureWriter<N> for FeatureCapture<N> {
        type Error = Infallible;

        fn send_feature_report(&mut self, report: &OutputReport<N>) -> Result<(), Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }

    #[derive(Debug, Default)]
    struct OutputCapture<const N: usize> {
        reports: Vec<[u8; N]>,
    }

    impl<const N: usize> OutputWriter<N> for OutputCapture<N> {
        type Error = Infallible;

        fn write_output(&mut self, report: &OutputReport<N>) -> Result<usize, Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(N)
        }
    }

    fn endpoint(product: u16, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"clevo-keyboard-test"[..]),
            ITE_VID,
            product,
            0,
            page,
            usage,
            None,
            None,
            None,
        )
        .with_release_number(0x0102)
    }

    #[test]
    fn matchers_follow_native_vid_pid_and_usage() {
        let legacy = endpoint(PID_8291, 0xFF03, 0x01);
        assert_eq!(match_kind(&legacy), Some(KeyboardKind::Ite8291));
        assert!(matches(&legacy));
        let current = endpoint(PID_829X, 0xFF89, 0xCC);
        assert_eq!(match_kind(&current), Some(KeyboardKind::Ite829x));
        assert!(matches(&current));
        assert_eq!(match_kind(&endpoint(PID_8291, 0xFF03, 0x02)), None);
        assert_eq!(match_kind(&endpoint(PID_829X, 0xFF03, 0xCC)), None);
        assert_eq!(match_kind(&endpoint(0x7001, 0xFF03, 0x01)), None);
        assert_eq!(match_kind(&endpoint(PID_8291, 0xFF89, 0xCC)), None);
    }

    #[test]
    fn layouts_preserve_klm_counts_and_hardware_ids() {
        assert_eq!(KEYS_8291.len(), 102);
        assert_eq!(KEYS_829X.len(), 105);
        assert_eq!(KEYS_8291[0].name, "Key: Escape");
        assert_eq!(KEYS_8291[0].value, 105);
        assert_eq!(KEYS_8291[91].name, "Key: Left Fn");
        assert_eq!(KEYS_8291[91].value, 2);
        assert_eq!(KEYS_829X[0].name, "Key: Escape");
        assert_eq!(KEYS_829X[0].value, 0);
        assert_eq!(KEYS_829X[37].name, "Key: Tab");
        assert_eq!(KEYS_829X[37].value, 0x40);
        assert_eq!(led_id_829x(5, 19), 0xB3);
        assert_eq!(BUFFER_MAP_LEN_829X, 0xB4);
        assert_eq!(firmware_version(0x0102), "1.02");
    }

    #[test]
    fn pack_matrix_uses_buffer_map_and_leaves_gaps_black() {
        let mut colors = vec![Rgb8::BLACK; KEYS_8291.len()];
        colors[0] = Rgb8::new(1, 2, 3);
        let packed = pack_matrix_colors(KeyboardKind::Ite8291, &colors).unwrap();
        assert_eq!(packed.len(), LEDS_8291 * 3);
        let escape_seq = usize::from(KEYS_8291[0].value);
        assert_eq!(&packed[escape_seq * 3..escape_seq * 3 + 3], &[1, 2, 3]);
        assert_eq!(&packed[0..3], &[0, 0, 0]);
        assert!(pack_matrix_colors(KeyboardKind::Ite8291, &[]).is_err());
    }

    #[test]
    fn direct_8291_uses_feature_then_bgr_output_rows() {
        let mut colors = vec![Rgb8::BLACK; KEYS_8291.len()];
        colors[0] = Rgb8::new(0x11, 0x22, 0x33);
        let reports = direct_8291_from_leds(&colors, 0x40).unwrap();
        assert_eq!(
            reports.mode.as_bytes(),
            &[0x08, 0x02, 0x33, 0, 0x32, 0, 0, 0]
        );
        let escape_row = usize::from(KEYS_8291[0].value) / COLS_8291;
        let escape_col = usize::from(KEYS_8291[0].value) % COLS_8291;
        assert_eq!(
            reports.rows[escape_row].0.as_bytes(),
            &[0x16, 0, u8::try_from(escape_row).unwrap(), 0, 0, 0, 0, 0]
        );
        let row = reports.rows[escape_row].1.as_bytes();
        assert_eq!(row[2 + escape_col], 0x33);
        assert_eq!(row[2 + COLS_8291 + escape_col], 0x22);
        assert_eq!(row[2 + COLS_8291 * 2 + escape_col], 0x11);
        assert_eq!(row[0], 0);
        assert_eq!(row[1], 0);
    }

    #[test]
    fn apply_direct_8291_rejects_before_any_write() {
        let mut feature = FeatureCapture::<REPORT_8291_LEN>::default();
        let mut output = OutputCapture::<ROW_8291_LEN>::default();
        let error = apply_direct_8291(&mut feature, &mut output, &[], 1).unwrap_err();
        assert!(matches!(
            error,
            Direct8291WriteError::Report(ColorCountError {
                expected: 102,
                actual: 0
            })
        ));
        assert_eq!(feature.reports.len(), 0);
        assert_eq!(output.reports.len(), 0);
    }

    #[test]
    fn apply_direct_8291_sends_feature_then_output_per_row() {
        let colors = vec![Rgb8::BLACK; KEYS_8291.len()];
        let mut feature = FeatureCapture::<REPORT_8291_LEN>::default();
        let mut output = OutputCapture::<ROW_8291_LEN>::default();
        apply_direct_8291(&mut feature, &mut output, &colors, 1).unwrap();
        assert_eq!(feature.reports.len(), 1 + ROWS);
        assert_eq!(output.reports.len(), ROWS);
        assert_eq!(feature.reports[0][0], CMD_8291_MODE);
        assert_eq!(feature.reports[1][0], CMD_8291_ROW);
        assert_eq!(feature.reports[1][2], 0);
        assert_eq!(output.reports[0].len(), ROW_8291_LEN);
    }

    #[test]
    fn direct_829x_sends_brightness_then_led_id_keys() {
        let mut colors = vec![Rgb8::BLACK; KEYS_829X.len()];
        colors[37] = Rgb8::new(9, 8, 7);
        let reports = direct_829x_from_leds(&colors, 0x0F, 0x03).unwrap();
        assert_eq!(
            reports.brightness.as_bytes(),
            &[0xCC, 0x09, 0x0A, 0x03, 0, 0]
        );
        assert_eq!(reports.leds.len(), LEDS_829X);
        let tab = reports.leds[2 * COLS_829X].as_bytes();
        assert_eq!(tab, &[0xCC, 0x01, 0x40, 9, 8, 7]);
        let first = reports.leds[0].as_bytes();
        assert_eq!(first, &[0xCC, 0x01, 0x00, 0, 0, 0]);
    }

    #[test]
    fn apply_direct_829x_rejects_before_write() {
        let mut writer = FeatureCapture::<REPORT_829X_LEN>::default();
        let error = apply_direct_829x(&mut writer, &[Rgb8::BLACK], 1, 0).unwrap_err();
        assert!(matches!(
            error,
            WriteError::Report(ColorCountError {
                expected: 105,
                actual: 1
            })
        ));
        assert_eq!(writer.reports.len(), 0);
    }

    #[test]
    fn off_and_8291_effect_packets_match_native() {
        assert_eq!(off_8291().as_bytes(), &[0x08, 0x01, 0, 0, 0, 0, 0, 0]);
        assert_eq!(off_829x().as_bytes(), &[0xCC, 0x09, 0, 0, 0, 0]);
        assert_eq!(
            mode_8291(MODE_8291_WAVE, 0x20, 0x04, wave_behaviour_8291(0)).as_bytes(),
            &[0x08, 0x02, 0x03, 0x04, 0x20, 0x08, 0x01, 0]
        );
        assert_eq!(
            mode_color_8291(1, Rgb8::new(1, 2, 3)).as_bytes(),
            &[0x14, 0, 1, 1, 2, 3, 0, 0]
        );
        assert!(brightness_speed_829x_if_changed(0xFF, 0xFF, 0x0A, 0).is_some());
        assert!(brightness_speed_829x_if_changed(0x0A, 0, 0x0A, 0).is_none());
        assert_eq!(save_bios_829x().as_bytes(), &[0xCC, 0x20, 0x01, 0, 0, 0]);
        assert_eq!(clear_bios_829x().as_bytes(), &[0xCC, 0x20, 0, 0, 0, 0]);
        assert_eq!(
            stop_animation_829x().as_bytes(),
            &[0xCC, 0x00, 0x03, 0, 0, 0]
        );
    }

    #[test]
    fn effect_829x_sends_anim_only_on_mode_change() {
        let color = [Rgb8::new(255, 0, 0)];
        let first = effect_829x(Effect829xRequest {
            mode: MODE_829X_WAVE,
            colors: &color,
            direction: 0,
            color_mode: ModeColorMode::ModeSpecific,
            previous_mode: OFF_MODE,
        });
        assert_eq!(first[0].as_bytes(), &[0xCC, 0x00, 0x04, 0, 0, 0]);
        assert_eq!(first[1].as_bytes(), &[0xCC, 0x15, 0xA7, 255, 0, 0]);
        let repeat = effect_829x(Effect829xRequest {
            mode: MODE_829X_WAVE,
            colors: &color,
            direction: 0,
            color_mode: ModeColorMode::ModeSpecific,
            previous_mode: MODE_829X_WAVE,
        });
        assert_eq!(repeat.len(), 1);
        assert_eq!(repeat[0].as_bytes(), &[0xCC, 0x15, 0xA7, 255, 0, 0]);
        let preset = effect_829x(Effect829xRequest {
            mode: MODE_829X_WAVE,
            colors: &color,
            direction: 0,
            color_mode: ModeColorMode::Random,
            previous_mode: MODE_829X_WAVE,
        });
        assert_eq!(preset[0].as_bytes(), &[0xCC, 0x15, 0x77, 0, 0, 0]);
    }

    #[test]
    fn effect_829x_covers_breath_scan_snake_and_fn() {
        let colors = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)];
        let breath = effect_829x(Effect829xRequest {
            mode: MODE_829X_BREATH,
            colors: &colors[..1],
            direction: 0,
            color_mode: ModeColorMode::ModeSpecific,
            previous_mode: OFF_MODE,
        });
        assert_eq!(breath[0].as_bytes(), &[0xCC, 0x0A, 0xAA, 1, 2, 3]);
        let scan = effect_829x(Effect829xRequest {
            mode: MODE_829X_SCAN,
            colors: &colors,
            direction: 0,
            color_mode: ModeColorMode::ModeSpecific,
            previous_mode: OFF_MODE,
        });
        assert_eq!(scan[0].as_bytes(), &[0xCC, 0x00, 0x0A, 0, 0, 0]);
        assert_eq!(scan[1].as_bytes(), &[0xCC, 0x17, 0xA1, 1, 2, 3]);
        assert_eq!(scan[2].as_bytes(), &[0xCC, 0x17, 0xA2, 4, 5, 6]);
        let snake = effect_829x(Effect829xRequest {
            mode: MODE_829X_SNAKE,
            colors: &colors[..1],
            direction: 7,
            color_mode: ModeColorMode::ModeSpecific,
            previous_mode: OFF_MODE,
        });
        assert_eq!(snake[0].as_bytes(), &[0xCC, 0x00, 0x0B, 0, 0, 0]);
        assert_eq!(snake[1].as_bytes(), &[0xCC, 0x16, 0xA2, 1, 2, 3]);
        let fn_color = effect_829x(Effect829xRequest {
            mode: MODE_829X_FN_COLOR,
            colors: &colors[..1],
            direction: 0,
            color_mode: ModeColorMode::ModeSpecific,
            previous_mode: OFF_MODE,
        });
        assert_eq!(fn_color[0].as_bytes(), &[0xCC, 0x00, 0x0C, 0, 0, 0]);
        assert_eq!(fn_color.len(), 1 + 19);
        assert_eq!(fn_color[1].as_bytes(), &[0xCC, 0x01, 0x01, 1, 2, 3]);
        assert_eq!(fn_color[19].as_bytes(), &[0xCC, 0x01, 0xA2, 1, 2, 3]);
    }

    #[test]
    fn descriptions_preserve_modes_and_led_names() {
        let legacy = description(KeyboardKind::Ite8291);
        assert_eq!(legacy.name, "CLEVO Keyboard");
        assert_eq!(legacy.vendor, "CLEVO Computers");
        assert_eq!(legacy.description, "CLEVO Laptop Keyboard");
        assert_eq!(legacy.device_type, DeviceType::Keyboard);
        assert_eq!(legacy.zone_names, ["Keyboard"]);
        assert_eq!(legacy.led_names.len(), 102);
        assert_eq!(legacy.led_names[0], "Key: Escape");
        let names: Vec<&str> = legacy.modes.iter().map(|mode| mode.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Direct",
                "Rainbow",
                "Wave",
                "Breathing",
                "Reactive",
                "Ripple",
                "Marquee",
                "Raindrop",
                "Aurora",
                "Spark",
                "Off"
            ]
        );
        assert_eq!(legacy.modes[0].value, u32::from(DIRECT_MODE));
        assert_eq!(legacy.modes[1].speed.unwrap().min, u32::from(SPEED_MAX));
        assert_eq!(legacy.modes[1].speed.unwrap().max, u32::from(SPEED_MIN));
        assert_eq!(legacy.modes[0].brightness.unwrap().max, BRIGHTNESS_MAX_8291);

        let current = description(KeyboardKind::Ite829x);
        assert_eq!(current.led_names.len(), 105);
        let names: Vec<&str> = current
            .modes
            .iter()
            .map(|mode| mode.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "Direct",
                "Wave",
                "Breathing",
                "Flashing",
                "Random",
                "Scan",
                "Snake",
                "Spectrum Cycle",
                "Rainbow Wave",
                "Fn Highlight",
                "Off"
            ]
        );
        assert_eq!(current.modes[1].value, u32::from(MODE_829X_WAVE));
        assert_eq!(current.modes[9].speed, None);
        assert_eq!(
            current.modes[0].brightness.unwrap().max,
            BRIGHTNESS_MAX_829X
        );
        assert!(
            current
                .capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
    }
}
