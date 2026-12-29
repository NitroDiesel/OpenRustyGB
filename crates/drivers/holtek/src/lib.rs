//! Holtek A070 gaming mouse and A1FA mousemat.
//!
//! Both devices send one HID feature report per update. The native send path
//! has no checksum and no delay. A070 color does not persist across power
//! cycle (`SET RGB` save byte stays `0x00`). A1FA brightness is fixed at `0x20`.

#![forbid(unsafe_code)]

pub mod v70;

/// A1E8 lighting changes require a profile read and write.
/// Keep these endpoints out of the standard family writer.
pub const DEDICATED_LIGHTING: &[(HidDeviceMatch, &str)] = &[(
    HidDeviceMatch {
        vendor_id: HOLTEK_VID,
        product_id: 0xA1E8,
        interface_number: Some(2),
        usage_page: Some(0xFF00),
        usage: Some(0xFF00),
    },
    "Motospeed V70",
)];

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const HOLTEK_VID: u16 = 0x04D9;
pub const A070_PID: u16 = 0xA070;
pub const A1FA_PID: u16 = 0xA1FA;

/// `REGISTER_HID_DETECTOR_IPU` interface `1`, usage page `0xFF00`, usage `2`.
pub const A070_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: HOLTEK_VID,
    product_id: A070_PID,
    interface_number: Some(1),
    usage_page: Some(0xFF00),
    usage: Some(2),
};

// The wrapped Linux and macOS detector matches the lighting interface alone.
// Its usage fields can be absent, especially on interfaces without endpoints.
const A1FA_INTERFACE: HidDeviceMatch = HidDeviceMatch {
    vendor_id: HOLTEK_VID,
    product_id: A1FA_PID,
    interface_number: Some(2),
    usage_page: None,
    usage: None,
};
const A1FA_WINDOWS: HidDeviceMatch = HidDeviceMatch {
    usage_page: Some(0xFF00),
    usage: Some(0xFF00),
    ..A1FA_INTERFACE
};

/// Match the platform's A1FA collection while preserving the Windows usage checks.
pub const A1FA_MATCH: HidDeviceMatch = if cfg!(windows) {
    A1FA_WINDOWS
} else {
    A1FA_INTERFACE
};

pub const MATCHES: [HidDeviceMatch; 2] = [A070_MATCH, A1FA_MATCH];

pub const A070_FEATURE_REPORT_LEN: usize = 8;
pub const A1FA_FEATURE_REPORT_LEN: usize = 9;
pub const LED_COUNT: usize = 1;
/// Static and Breathing each `colors.resize(7)`. Neon and Rainbow leave the
/// mode-color vector empty (`colors_max` stays 0).
pub const A1FA_MODE_COLOR_SLOTS: usize = 7;

pub const A070_PACKET_SIZE: u8 = 0x07;
pub const A070_SET_RGB: u8 = 0x0A;
pub const A070_SET_MODE: u8 = 0x0B;
pub const A070_COLOR_SAVE: u8 = 0x00;
pub const A070_MODE_SAVE: u8 = 0x01;

pub const A070_MODE_STATIC: u8 = 0x01;
pub const A070_MODE_BREATHING_SLOW: u8 = 0x02;
pub const A070_MODE_BREATHING_MEDIUM: u8 = 0x03;
pub const A070_MODE_BREATHING_FAST: u8 = 0x04;

pub const A1FA_REPORT_ID: u8 = 0x00;
pub const A1FA_COMMAND: u8 = 0x08;
pub const A1FA_BRIGHTNESS: u8 = 0x20;
pub const A1FA_PRESET_SELECTED: u8 = 0x00;
pub const A1FA_PRESET_RANDOM: u8 = 0x70;

pub const A1FA_MODE_STATIC: u8 = 0x00;
pub const A1FA_MODE_BREATHING: u8 = 0x01;
pub const A1FA_MODE_NEON: u8 = 0x02;
pub const A1FA_MODE_RAINBOW: u8 = 0x03;

pub const A1FA_SPEED_SLOWEST: u8 = 0x00;
pub const A1FA_SPEED_SLOWER: u8 = 0x01;
pub const A1FA_SPEED_SLOW: u8 = 0x02;
pub const A1FA_SPEED_NORMAL: u8 = 0x03;
pub const A1FA_SPEED_FAST: u8 = 0x04;
pub const A1FA_SPEED_FASTEST: u8 = 0x05;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    /// Holtek USB gaming mouse, PID `0xA070`.
    Mouse,
    /// Holtek mousemat, PID `0xA1FA`.
    Mousemat,
}

impl Model {
    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        match self {
            Self::Mouse => A070_MATCH,
            Self::Mousemat => A1FA_MATCH,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    ColorCount {
        expected: usize,
        actual: usize,
    },
    Mode(u8),
    Speed {
        mode: u8,
        speed: u8,
    },
    /// Random color is only a Breathing flag. Other modes keep preset `0x00`.
    RandomColor {
        mode: u8,
    },
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => {
                write!(f, "expected {expected} Holtek colors, got {actual}")
            }
            Self::Mode(mode) => write!(f, "invalid Holtek mode {mode:#04x}"),
            Self::Speed { mode, speed } => write!(
                f,
                "speed {speed:#04x} is outside the native range for Holtek mode {mode:#04x}"
            ),
            Self::RandomColor { mode } => write!(
                f,
                "random color is only valid for Holtek A1FA breathing, not mode {mode:#04x}"
            ),
        }
    }
}

impl std::error::Error for ReportError {}

#[derive(Debug)]
pub enum WriteError<E> {
    Report(ReportError),
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for WriteError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(f, "{error}"),
            Self::Transport(error) => write!(f, "Holtek feature report failed: {error}"),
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

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    if A070_MATCH.matches(endpoint) {
        Some(Model::Mouse)
    } else if A1FA_MATCH.matches(endpoint) {
        Some(Model::Mousemat)
    } else {
        None
    }
}

/// Native `mode.value` for the A070 stays 0. `DeviceUpdateMode` sends
/// `mode.speed` (`0x01` for Static, `0x02`..=`0x04` for Breathing).
/// Brightness is flagged but `brightness_min`/`brightness_max` stay 0, and the
/// report has no brightness field.
#[must_use]
pub fn description(model: Model) -> ControllerDescription {
    match model {
        Model::Mouse => mouse_description(),
        Model::Mousemat => mousemat_description(),
    }
}

/// A070 `SendCustomColor`: 8-byte feature report, one zone color.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] when `colors` is not exactly one LED.
pub fn a070_color_report(
    colors: &[Rgb8],
) -> Result<OutputReport<A070_FEATURE_REPORT_LEN>, ReportError> {
    let color = one_zone_color(colors)?;
    Ok(OutputReport::from_array([
        A070_PACKET_SIZE,
        A070_SET_RGB,
        A070_COLOR_SAVE,
        color.r,
        color.g,
        color.b,
        0x00,
        0x00,
    ]))
}

/// A070 `SendMode`: 8-byte feature report. `mode` is the native speed field.
///
/// # Errors
///
/// Returns [`ReportError::Mode`] unless `mode` is `0x01`, `0x02`, `0x03`, or `0x04`.
pub fn a070_mode_report(mode: u8) -> Result<OutputReport<A070_FEATURE_REPORT_LEN>, ReportError> {
    let mode = require_a070_mode(mode)?;
    Ok(OutputReport::from_array([
        A070_PACKET_SIZE,
        A070_SET_MODE,
        A070_MODE_SAVE,
        mode,
        0x00,
        0x00,
        0x00,
        0x00,
    ]))
}

/// A1FA `SendData`: 9-byte feature report. Byte 0 is report id `0x00`.
/// Brightness is always `0x20`. Preset is `0x70` only for Breathing random.
/// The zone LED color is sent even for Neon and Rainbow.
///
/// Static keeps speed `0`. Breathing, Neon, and Rainbow accept speed `0`..=`5`.
/// The C++ sender does not range-check speed; values outside that UI range are
/// rejected here and are not written.
///
/// # Errors
///
/// Returns [`ReportError`] for an unknown mode, a speed outside the native UI
/// range, random color on a mode that lacks the flag, or a color count other
/// than one.
pub fn a1fa_report(
    mode: u8,
    speed: u8,
    random_color: bool,
    colors: &[Rgb8],
) -> Result<OutputReport<A1FA_FEATURE_REPORT_LEN>, ReportError> {
    let mode = require_a1fa_mode(mode)?;
    require_a1fa_speed(mode, speed)?;
    if random_color && mode != A1FA_MODE_BREATHING {
        return Err(ReportError::RandomColor { mode });
    }
    let color = one_zone_color(colors)?;
    let preset = if random_color {
        A1FA_PRESET_RANDOM
    } else {
        A1FA_PRESET_SELECTED
    };
    Ok(OutputReport::from_array([
        A1FA_REPORT_ID,
        A1FA_COMMAND,
        mode,
        A1FA_BRIGHTNESS,
        speed,
        preset,
        color.r,
        color.g,
        color.b,
    ]))
}

/// Sends one A070 color feature report after validation.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the color count is wrong,
/// or [`WriteError::Transport`] when the HID feature write fails.
pub fn write_a070_color<W: FeatureWriter<A070_FEATURE_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let report = a070_color_report(colors).map_err(WriteError::Report)?;
    send_feature(writer, &report).map_err(WriteError::Transport)
}

/// Sends one A070 mode feature report after validation.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when `mode` is not a native
/// wire value, or [`WriteError::Transport`] when the HID feature write fails.
pub fn write_a070_mode<W: FeatureWriter<A070_FEATURE_REPORT_LEN>>(
    writer: &mut W,
    mode: u8,
) -> Result<(), WriteError<W::Error>> {
    let report = a070_mode_report(mode).map_err(WriteError::Report)?;
    send_feature(writer, &report).map_err(WriteError::Transport)
}

/// Sends one A1FA feature report after validation.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the mode, speed, random
/// flag, or color count is rejected, or [`WriteError::Transport`] when the HID
/// feature write fails.
pub fn write_a1fa<W: FeatureWriter<A1FA_FEATURE_REPORT_LEN>>(
    writer: &mut W,
    mode: u8,
    speed: u8,
    random_color: bool,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let report = a1fa_report(mode, speed, random_color, colors).map_err(WriteError::Report)?;
    send_feature(writer, &report).map_err(WriteError::Transport)
}

/// Copies mode-color slots the way `RGBController_HoltekA1FA::DeviceUpdateMode` does.
///
/// Native compares the mode index with `HOLTEK_A1FA_MODE_NEON` (`2`). Registered
/// order makes that index equal the mode value. Switching between Static and
/// Breathing replaces the active mode's seven color slots with the previous
/// mode's slots. Other switches leave the active slots unchanged. This vector
/// is not written to the device; the feature report uses the single zone LED.
///
/// # Errors
///
/// Returns [`ReportError::Mode`] for an unknown mode. When both modes sync,
/// returns [`ReportError::ColorCount`] unless both slices have length 7.
pub fn a1fa_mode_colors_after_switch(
    previous_mode: u8,
    active_mode: u8,
    previous_colors: &[Rgb8],
    active_colors: &[Rgb8],
) -> Result<Vec<Rgb8>, ReportError> {
    let previous = require_a1fa_mode(previous_mode)?;
    let active = require_a1fa_mode(active_mode)?;
    if previous < A1FA_MODE_NEON && active < A1FA_MODE_NEON {
        if previous_colors.len() != A1FA_MODE_COLOR_SLOTS {
            return Err(ReportError::ColorCount {
                expected: A1FA_MODE_COLOR_SLOTS,
                actual: previous_colors.len(),
            });
        }
        if active_colors.len() != A1FA_MODE_COLOR_SLOTS {
            return Err(ReportError::ColorCount {
                expected: A1FA_MODE_COLOR_SLOTS,
                actual: active_colors.len(),
            });
        }
        return Ok(previous_colors.to_vec());
    }
    Ok(active_colors.to_vec())
}

const fn one_zone_color(colors: &[Rgb8]) -> Result<Rgb8, ReportError> {
    if let [color] = colors {
        Ok(*color)
    } else {
        Err(ReportError::ColorCount {
            expected: LED_COUNT,
            actual: colors.len(),
        })
    }
}

const fn require_a070_mode(mode: u8) -> Result<u8, ReportError> {
    match mode {
        A070_MODE_STATIC
        | A070_MODE_BREATHING_SLOW
        | A070_MODE_BREATHING_MEDIUM
        | A070_MODE_BREATHING_FAST => Ok(mode),
        _ => Err(ReportError::Mode(mode)),
    }
}

const fn require_a1fa_mode(mode: u8) -> Result<u8, ReportError> {
    match mode {
        A1FA_MODE_STATIC | A1FA_MODE_BREATHING | A1FA_MODE_NEON | A1FA_MODE_RAINBOW => Ok(mode),
        _ => Err(ReportError::Mode(mode)),
    }
}

const fn require_a1fa_speed(mode: u8, speed: u8) -> Result<(), ReportError> {
    let allowed = if mode == A1FA_MODE_STATIC {
        // Static has no speed flag. The field is initialized to `HOLTEK_A1FA_MODE_STATIC` (0).
        speed == A1FA_MODE_STATIC
    } else {
        speed <= A1FA_SPEED_FASTEST
    };
    if allowed {
        Ok(())
    } else {
        Err(ReportError::Speed { mode, speed })
    }
}

const fn zero_brightness() -> BrightnessRange {
    BrightnessRange {
        min: 0,
        max: 0,
        current: 0,
    }
}

fn advertised_capabilities() -> ControllerCapabilities {
    ControllerCapabilities::PER_LED_COLOR
        .union(ControllerCapabilities::EFFECTS)
        .union(ControllerCapabilities::BRIGHTNESS)
}

fn mouse_description() -> ControllerDescription {
    ControllerDescription {
        name: "Holtek USB Gaming Mouse".into(),
        vendor: "Holtek".into(),
        description: "Holtek USB Gaming Mouse Device".into(),
        device_type: DeviceType::Mouse,
        modes: vec![
            ModeDescription {
                name: "Static".into(),
                value: 0,
                color_mode: ModeColorMode::PerLed,
                speed: Some(SpeedRange {
                    min: 0,
                    max: 0,
                    current: u32::from(A070_MODE_STATIC),
                }),
                brightness: Some(zero_brightness()),
            },
            ModeDescription {
                name: "Breathing".into(),
                value: 0,
                color_mode: ModeColorMode::PerLed,
                speed: Some(SpeedRange {
                    min: u32::from(A070_MODE_BREATHING_SLOW),
                    max: u32::from(A070_MODE_BREATHING_FAST),
                    current: u32::from(A070_MODE_BREATHING_MEDIUM),
                }),
                brightness: Some(zero_brightness()),
            },
        ],
        zone_names: vec!["Mouse".into()],
        led_names: vec!["Mouse".into()],
        capabilities: advertised_capabilities(),
    }
}

fn mousemat_description() -> ControllerDescription {
    let effect_speed = SpeedRange {
        min: u32::from(A1FA_SPEED_SLOWEST),
        max: u32::from(A1FA_SPEED_FASTEST),
        current: u32::from(A1FA_SPEED_NORMAL),
    };
    ControllerDescription {
        name: "Holtek Mousemat".into(),
        vendor: "Holtek".into(),
        description: "Holtek Mousemat Device".into(),
        device_type: DeviceType::MouseMat,
        modes: vec![
            ModeDescription {
                name: "Static".into(),
                value: u32::from(A1FA_MODE_STATIC),
                color_mode: ModeColorMode::PerLed,
                speed: Some(SpeedRange {
                    min: 0,
                    max: 0,
                    current: u32::from(A1FA_MODE_STATIC),
                }),
                brightness: Some(zero_brightness()),
            },
            ModeDescription {
                name: "Breathing".into(),
                value: u32::from(A1FA_MODE_BREATHING),
                color_mode: ModeColorMode::PerLed,
                speed: Some(effect_speed),
                brightness: Some(zero_brightness()),
            },
            ModeDescription {
                name: "Neon".into(),
                value: u32::from(A1FA_MODE_NEON),
                color_mode: ModeColorMode::None,
                speed: Some(effect_speed),
                brightness: Some(zero_brightness()),
            },
            ModeDescription {
                name: "Rainbow".into(),
                value: u32::from(A1FA_MODE_RAINBOW),
                color_mode: ModeColorMode::None,
                speed: Some(effect_speed),
                brightness: Some(zero_brightness()),
            },
        ],
        zone_names: vec!["Mousemat".into()],
        led_names: vec!["Mousemat".into()],
        capabilities: advertised_capabilities(),
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct Capture<const N: usize> {
        reports: Vec<[u8; N]>,
    }

    impl<const N: usize> FeatureWriter<N> for Capture<N> {
        type Error = Infallible;

        fn send_feature_report(&mut self, report: &OutputReport<N>) -> Result<(), Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }

    fn endpoint(product: u16, interface: i32, usage_page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"holtek-test"[..]),
            HOLTEK_VID,
            product,
            interface,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn matchers_follow_native_vid_pid_interface_and_usage() {
        let mouse = endpoint(A070_PID, 1, 0xFF00, 2);
        let mat = endpoint(A1FA_PID, 2, 0xFF00, 0xFF00);
        assert_eq!(match_model(&mouse), Some(Model::Mouse));
        assert_eq!(match_model(&mat), Some(Model::Mousemat));
        assert!(matches(&mouse));
        assert!(matches(&mat));
        assert_eq!(Model::Mouse.matcher(), A070_MATCH);
        assert_eq!(Model::Mousemat.matcher(), A1FA_MATCH);
        assert_eq!(match_model(&endpoint(A070_PID, 2, 0xFF00, 2)), None);
        assert_eq!(match_model(&endpoint(A070_PID, 1, 0xFF00, 1)), None);
        assert_eq!(match_model(&endpoint(A1FA_PID, 1, 0xFF00, 0xFF00)), None);
        assert_eq!(match_model(&endpoint(0xA071, 1, 0xFF00, 2)), None);
    }

    #[test]
    fn mousemat_usage_is_required_only_on_windows() {
        for mat in [
            endpoint(A1FA_PID, 2, 0, 0),
            endpoint(A1FA_PID, 2, 0xFF00, 2),
        ] {
            assert!(A1FA_INTERFACE.matches(&mat));
            assert!(!A1FA_WINDOWS.matches(&mat));
            assert_eq!(
                match_model(&mat),
                (!cfg!(windows)).then_some(Model::Mousemat)
            );
        }
        let wrong_interface = endpoint(A1FA_PID, 1, 0, 0);
        assert!(!A1FA_INTERFACE.matches(&wrong_interface));
        assert!(!A1FA_WINDOWS.matches(&wrong_interface));
    }

    #[test]
    fn a070_color_report_matches_native_bytes() {
        let report = a070_color_report(&[Rgb8::new(0x11, 0x22, 0x33)]).unwrap();
        assert_eq!(
            report.as_bytes(),
            &[0x07, 0x0A, 0x00, 0x11, 0x22, 0x33, 0x00, 0x00]
        );
    }

    #[test]
    fn a070_mode_report_matches_native_bytes() {
        let static_mode = a070_mode_report(A070_MODE_STATIC).unwrap();
        assert_eq!(
            static_mode.as_bytes(),
            &[0x07, 0x0B, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00]
        );
        let breathing = a070_mode_report(A070_MODE_BREATHING_FAST).unwrap();
        assert_eq!(
            breathing.as_bytes(),
            &[0x07, 0x0B, 0x01, 0x04, 0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn a070_wrong_color_count_is_rejected_before_write() {
        let mut writer = Capture::<A070_FEATURE_REPORT_LEN>::default();
        let error = write_a070_color(&mut writer, &[]).unwrap_err();
        assert!(matches!(
            error,
            WriteError::Report(ReportError::ColorCount {
                expected: 1,
                actual: 0
            })
        ));
        assert_eq!(writer.reports.len(), 0);
        let error = write_a070_color(&mut writer, &[Rgb8::BLACK, Rgb8::new(1, 2, 3)]).unwrap_err();
        assert!(matches!(
            error,
            WriteError::Report(ReportError::ColorCount {
                expected: 1,
                actual: 2
            })
        ));
        assert_eq!(writer.reports.len(), 0);
    }

    #[test]
    fn a070_invalid_mode_is_rejected_before_write() {
        let mut writer = Capture::<A070_FEATURE_REPORT_LEN>::default();
        for mode in [0x00, 0x05, 0xFF] {
            let error = write_a070_mode(&mut writer, mode).unwrap_err();
            assert!(
                matches!(error, WriteError::Report(ReportError::Mode(rejected)) if rejected == mode)
            );
        }
        assert_eq!(writer.reports.len(), 0);
        write_a070_mode(&mut writer, A070_MODE_BREATHING_MEDIUM).unwrap();
        assert_eq!(writer.reports.len(), 1);
    }

    #[test]
    fn a1fa_color_and_mode_reports_match_native_bytes() {
        let static_color = a1fa_report(
            A1FA_MODE_STATIC,
            0x00,
            false,
            &[Rgb8::new(0xAA, 0xBB, 0xCC)],
        )
        .unwrap();
        assert_eq!(
            static_color.as_bytes(),
            &[0x00, 0x08, 0x00, 0x20, 0x00, 0x00, 0xAA, 0xBB, 0xCC]
        );
        let breathing = a1fa_report(
            A1FA_MODE_BREATHING,
            A1FA_SPEED_NORMAL,
            true,
            &[Rgb8::new(0x01, 0x02, 0x03)],
        )
        .unwrap();
        assert_eq!(
            breathing.as_bytes(),
            &[0x00, 0x08, 0x01, 0x20, 0x03, 0x70, 0x01, 0x02, 0x03]
        );
        let rainbow = a1fa_report(
            A1FA_MODE_RAINBOW,
            A1FA_SPEED_FASTEST,
            false,
            &[Rgb8::new(0x10, 0x20, 0x30)],
        )
        .unwrap();
        assert_eq!(
            rainbow.as_bytes(),
            &[0x00, 0x08, 0x03, 0x20, 0x05, 0x00, 0x10, 0x20, 0x30]
        );
    }

    #[test]
    fn a1fa_invalid_mode_speed_or_color_count_is_rejected_before_write() {
        let mut writer = Capture::<A1FA_FEATURE_REPORT_LEN>::default();
        let mode_error = write_a1fa(&mut writer, 0x04, 0, false, &[Rgb8::BLACK]).unwrap_err();
        assert!(matches!(
            mode_error,
            WriteError::Report(ReportError::Mode(0x04))
        ));
        let count_error =
            write_a1fa(&mut writer, A1FA_MODE_NEON, A1FA_SPEED_NORMAL, false, &[]).unwrap_err();
        assert!(matches!(
            count_error,
            WriteError::Report(ReportError::ColorCount {
                expected: 1,
                actual: 0
            })
        ));
        let speed_error = write_a1fa(
            &mut writer,
            A1FA_MODE_BREATHING,
            0x06,
            false,
            &[Rgb8::BLACK],
        )
        .unwrap_err();
        assert!(matches!(
            speed_error,
            WriteError::Report(ReportError::Speed {
                mode: A1FA_MODE_BREATHING,
                speed: 0x06
            })
        ));
        let random_error =
            write_a1fa(&mut writer, A1FA_MODE_STATIC, 0, true, &[Rgb8::BLACK]).unwrap_err();
        assert!(matches!(
            random_error,
            WriteError::Report(ReportError::RandomColor {
                mode: A1FA_MODE_STATIC
            })
        ));
        assert_eq!(writer.reports.len(), 0);
    }

    #[test]
    fn descriptions_preserve_modes_zones_and_types() {
        let mouse = description(Model::Mouse);
        assert_eq!(mouse.name, "Holtek USB Gaming Mouse");
        assert_eq!(mouse.vendor, "Holtek");
        assert_eq!(mouse.description, "Holtek USB Gaming Mouse Device");
        assert_eq!(mouse.device_type, DeviceType::Mouse);
        assert_eq!(mouse.zone_names, ["Mouse"]);
        assert_eq!(mouse.led_names, ["Mouse"]);
        assert_eq!(mouse.modes.len(), 2);
        assert_eq!(mouse.modes[0].name, "Static");
        assert_eq!(mouse.modes[0].value, 0);
        assert_eq!(mouse.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(mouse.modes[0].speed.unwrap().current, 1);
        assert_eq!(mouse.modes[1].name, "Breathing");
        assert_eq!(mouse.modes[1].speed.unwrap().min, 2);
        assert_eq!(mouse.modes[1].speed.unwrap().max, 4);
        assert_eq!(mouse.modes[1].speed.unwrap().current, 3);
        assert!(
            !mouse
                .capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        assert!(
            mouse
                .capabilities
                .contains(ControllerCapabilities::PER_LED_COLOR)
        );
        assert!(mouse.capabilities.contains(ControllerCapabilities::EFFECTS));
        assert!(
            mouse
                .capabilities
                .contains(ControllerCapabilities::BRIGHTNESS)
        );

        let mat = description(Model::Mousemat);
        assert_eq!(mat.device_type, DeviceType::MouseMat);
        assert_eq!(mat.description, "Holtek Mousemat Device");
        assert_eq!(mat.zone_names, ["Mousemat"]);
        assert_eq!(mat.led_names, ["Mousemat"]);
        let names: Vec<&str> = mat.modes.iter().map(|mode| mode.name.as_str()).collect();
        assert_eq!(names, ["Static", "Breathing", "Neon", "Rainbow"]);
        assert_eq!(
            mat.modes.iter().map(|mode| mode.value).collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );
        assert_eq!(mat.modes[1].color_mode, ModeColorMode::PerLed);
        assert_eq!(mat.modes[2].color_mode, ModeColorMode::None);
        assert_eq!(mat.modes[3].speed.unwrap().min, 0);
        assert_eq!(mat.modes[3].speed.unwrap().max, 5);
        assert_eq!(mat.modes[3].speed.unwrap().current, 3);
        assert_eq!(mat.modes[0].brightness.unwrap(), zero_brightness());
    }

    #[test]
    fn a1fa_mode_switch_copies_only_between_static_and_breathing() {
        let previous = [
            Rgb8::new(1, 0, 0),
            Rgb8::new(2, 0, 0),
            Rgb8::new(3, 0, 0),
            Rgb8::new(4, 0, 0),
            Rgb8::new(5, 0, 0),
            Rgb8::new(6, 0, 0),
            Rgb8::new(7, 0, 0),
        ];
        let active = [Rgb8::new(9, 9, 9); 7];
        let copied = a1fa_mode_colors_after_switch(
            A1FA_MODE_STATIC,
            A1FA_MODE_BREATHING,
            &previous,
            &active,
        )
        .unwrap();
        assert_eq!(copied, previous);
        let kept =
            a1fa_mode_colors_after_switch(A1FA_MODE_NEON, A1FA_MODE_STATIC, &[], &active).unwrap();
        assert_eq!(kept, active);
        let error = a1fa_mode_colors_after_switch(
            A1FA_MODE_STATIC,
            A1FA_MODE_BREATHING,
            &previous[..6],
            &active,
        )
        .unwrap_err();
        assert!(matches!(
            error,
            ReportError::ColorCount {
                expected: 7,
                actual: 6
            }
        ));
        assert!(matches!(
            a1fa_mode_colors_after_switch(0x04, A1FA_MODE_STATIC, &previous, &active),
            Err(ReportError::Mode(0x04))
        ));
    }
}
