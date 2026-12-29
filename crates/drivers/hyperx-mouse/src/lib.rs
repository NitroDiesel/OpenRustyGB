#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter,
    send_feature,
};

pub const FEATURE_REPORT_LEN: usize = 264;
pub const HASTE_FEATURE_REPORT_LEN: usize = 65;
pub const DART_OUTPUT_REPORT_LEN: usize = 65;
pub const SURGE_LED_COUNT: usize = 33;
pub const RAID_LED_COUNT: usize = 2;
pub const SINGLE_LED_COUNT: usize = 1;
pub const DART_LED_COUNT: usize = 2;
pub const FAST_KEEPALIVE_AFTER: Duration = Duration::from_millis(50);
pub const RAID_KEEPALIVE_AFTER: Duration = Duration::from_secs(1);
pub const KEEPALIVE_POLL_INTERVAL: Duration = Duration::from_millis(10);
pub const RAID_REPORT_DELAY: Duration = Duration::from_millis(10);
pub const DART_REPORT_DELAY: Duration = Duration::from_millis(2);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PulsefireProtocol {
    Surge,
    FpsProCore,
    Dart,
    Raid,
    Haste,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HyperXMouseModel {
    pub name: &'static str,
    pub matcher: HidDeviceMatch,
    pub protocol: PulsefireProtocol,
}

const fn model(
    name: &'static str,
    vendor_id: u16,
    product_id: u16,
    interface_number: Option<i32>,
    usage_page: Option<u16>,
    usage: Option<u16>,
    protocol: PulsefireProtocol,
) -> HyperXMouseModel {
    HyperXMouseModel {
        name,
        matcher: HidDeviceMatch {
            vendor_id,
            product_id,
            interface_number,
            usage_page,
            usage,
        },
        protocol,
    }
}

const SURGE_KINGSTON: HyperXMouseModel = model(
    "HyperX Pulsefire Surge",
    0x0951,
    0x16D3,
    Some(1),
    Some(0xFF01),
    None,
    PulsefireProtocol::Surge,
);
const SURGE_HP: HyperXMouseModel = model(
    "HyperX Pulsefire Surge (HP)",
    0x03F0,
    0x0490,
    Some(1),
    Some(0xFF01),
    None,
    PulsefireProtocol::Surge,
);
const FPS_PRO: HyperXMouseModel = model(
    "HyperX Pulsefire FPS Pro",
    0x0951,
    0x16D7,
    Some(1),
    Some(0xFF01),
    None,
    PulsefireProtocol::FpsProCore,
);
const CORE_KINGSTON: HyperXMouseModel = model(
    "HyperX Pulsefire Core",
    0x0951,
    0x16DE,
    Some(1),
    Some(0xFF01),
    None,
    PulsefireProtocol::FpsProCore,
);
const CORE_HP: HyperXMouseModel = model(
    "HyperX Pulsefire Core (HP)",
    0x03F0,
    0x0D8F,
    Some(1),
    Some(0xFF01),
    None,
    PulsefireProtocol::FpsProCore,
);
const DART_WIRELESS_KINGSTON: HyperXMouseModel = model(
    "HyperX Pulsefire Dart (Wireless)",
    0x0951,
    0x16E1,
    Some(2),
    Some(0xFF00),
    None,
    PulsefireProtocol::Dart,
);
const DART_WIRELESS_HP: HyperXMouseModel = model(
    "HyperX Pulsefire Dart (Wireless)",
    0x03F0,
    0x068E,
    Some(2),
    Some(0xFF00),
    None,
    PulsefireProtocol::Dart,
);
const DART_WIRED_KINGSTON: HyperXMouseModel = model(
    "HyperX Pulsefire Dart (Wired)",
    0x0951,
    0x16E2,
    Some(1),
    Some(0xFF13),
    None,
    PulsefireProtocol::Dart,
);
const DART_WIRED_HP: HyperXMouseModel = model(
    "HyperX Pulsefire Dart (Wired)",
    0x03F0,
    0x088E,
    Some(1),
    Some(0xFF13),
    None,
    PulsefireProtocol::Dart,
);
const RAID: HyperXMouseModel = model(
    "HyperX Pulsefire Raid",
    0x0951,
    0x16E4,
    Some(1),
    Some(0xFF01),
    Some(0x01),
    PulsefireProtocol::Raid,
);
const HASTE_HP_COMMON: HyperXMouseModel = model(
    "HyperX Pulsefire Haste",
    0x03F0,
    0x0F8F,
    Some(3),
    Some(0xFF90),
    None,
    PulsefireProtocol::Haste,
);

#[cfg(target_os = "windows")]
pub const MODELS: [HyperXMouseModel; 12] = [
    SURGE_KINGSTON,
    SURGE_HP,
    FPS_PRO,
    CORE_KINGSTON,
    CORE_HP,
    DART_WIRELESS_KINGSTON,
    DART_WIRELESS_HP,
    DART_WIRED_KINGSTON,
    DART_WIRED_HP,
    RAID,
    HASTE_HP_COMMON,
    model(
        "HyperX Pulsefire Haste",
        0x0951,
        0x1727,
        Some(3),
        Some(0xFF90),
        None,
        PulsefireProtocol::Haste,
    ),
];

#[cfg(not(target_os = "windows"))]
pub const MODELS: [HyperXMouseModel; 13] = [
    SURGE_KINGSTON,
    SURGE_HP,
    FPS_PRO,
    CORE_KINGSTON,
    CORE_HP,
    DART_WIRELESS_KINGSTON,
    DART_WIRELESS_HP,
    DART_WIRED_KINGSTON,
    DART_WIRED_HP,
    RAID,
    HASTE_HP_COMMON,
    model(
        "HyperX Pulsefire Haste",
        0x03F0,
        0x0F8F,
        Some(0),
        Some(0x0001),
        Some(0x01),
        PulsefireProtocol::Haste,
    ),
    model(
        "HyperX Pulsefire Haste",
        0x0951,
        0x1727,
        None,
        Some(1),
        Some(2),
        PulsefireProtocol::Haste,
    ),
];

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<HyperXMouseModel> {
    MODELS
        .iter()
        .copied()
        .find(|model| model.matcher.matches(endpoint))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidColorCount {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "expected exactly {} colors for this Pulsefire transaction, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for InvalidColorCount {}

fn require_colors(colors: &[Rgb8], expected: usize) -> Result<(), InvalidColorCount> {
    if colors.len() == expected {
        Ok(())
    } else {
        Err(InvalidColorCount {
            expected,
            actual: colors.len(),
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FpsProCoreDirect(OutputReport<FEATURE_REPORT_LEN>);

impl FpsProCoreDirect {
    /// Builds the native single-logo direct feature report.
    ///
    /// # Errors
    /// Returns an error unless exactly one color is supplied.
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidColorCount> {
        require_colors(colors, SINGLE_LED_COUNT)?;
        let mut report = [0; FEATURE_REPORT_LEN];
        report[0] = 0x07;
        report[1] = 0x0A;
        report[2..5].copy_from_slice(&[colors[0].r, colors[0].g, colors[0].b]);
        report[8] = 0xA0;
        Ok(Self(OutputReport::from_array(report)))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<FEATURE_REPORT_LEN> {
        &self.0
    }

    /// Sends the native feature report.
    ///
    /// # Errors
    /// Returns the HID feature transport error.
    pub fn apply<W: FeatureWriter<FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SurgeDirect(OutputReport<FEATURE_REPORT_LEN>);

impl SurgeDirect {
    /// Builds the native 32-LED strip plus logo direct report.
    ///
    /// # Errors
    /// Returns an error unless exactly 33 colors are supplied.
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidColorCount> {
        require_colors(colors, SURGE_LED_COUNT)?;
        let mut report = [0; FEATURE_REPORT_LEN];
        report[0] = 0x07;
        report[1] = 0x14;
        report[3] = 0xA0;
        for (index, color) in colors[..32].iter().enumerate() {
            report[0x08 + index] = color.r;
            report[0x28 + index] = color.g;
            report[0x48 + index] = color.b;
        }
        report[0x6C..0x6F].copy_from_slice(&[colors[32].r, colors[32].g, colors[32].b]);
        Ok(Self(OutputReport::from_array(report)))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<FEATURE_REPORT_LEN> {
        &self.0
    }

    /// Sends the native feature report.
    ///
    /// # Errors
    /// Returns the HID feature transport error.
    pub fn apply<W: FeatureWriter<FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SurgeProfileSelection(OutputReport<FEATURE_REPORT_LEN>);

impl SurgeProfileSelection {
    #[must_use]
    pub fn new(profile: u8) -> Self {
        let mut report = [0; FEATURE_REPORT_LEN];
        report[0] = 0x07;
        report[1] = 0x07;
        report[2] = profile;
        Self(OutputReport::from_array(report))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<FEATURE_REPORT_LEN> {
        &self.0
    }

    /// Sends the native profile-selection feature report.
    ///
    /// # Errors
    /// Returns the HID feature transport error.
    pub fn apply<W: FeatureWriter<FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SurgeProfileBrightness(OutputReport<FEATURE_REPORT_LEN>);

impl SurgeProfileBrightness {
    #[must_use]
    pub fn new(profile: u8, brightness: u8) -> Self {
        let mut report = [0; FEATURE_REPORT_LEN];
        report[0] = 0x07;
        report[1] = 0x03;
        report[2..7].copy_from_slice(&[profile, 1, 1, 1, brightness]);
        Self(OutputReport::from_array(report))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<FEATURE_REPORT_LEN> {
        &self.0
    }

    /// Sends the native profile-brightness feature report.
    ///
    /// # Errors
    /// Returns the HID feature transport error.
    pub fn apply<W: FeatureWriter<FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HasteDirect([OutputReport<HASTE_FEATURE_REPORT_LEN>; 2]);

impl HasteDirect {
    /// Builds the native direct setup and color reports.
    ///
    /// # Errors
    /// Returns an error unless exactly one color is supplied.
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidColorCount> {
        require_colors(colors, SINGLE_LED_COUNT)?;
        let mut setup = [0; HASTE_FEATURE_REPORT_LEN];
        setup[1] = 0x04;
        setup[2] = 0xF2;
        setup[8] = 0x02;
        let mut color = [0; HASTE_FEATURE_REPORT_LEN];
        color[1] = 0x81;
        color[2..5].copy_from_slice(&[colors[0].r, colors[0].g, colors[0].b]);
        color[8] = 0x02;
        Ok(Self([
            OutputReport::from_array(setup),
            OutputReport::from_array(color),
        ]))
    }

    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<HASTE_FEATURE_REPORT_LEN>; 2] {
        &self.0
    }

    /// Sends setup then color in native order.
    ///
    /// # Errors
    /// Returns the first HID feature transport error.
    pub fn apply<W: FeatureWriter<HASTE_FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.0 {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RaidDirect(OutputReport<FEATURE_REPORT_LEN>);

impl RaidDirect {
    /// Builds the native scroll-wheel and logo direct report.
    ///
    /// # Errors
    /// Returns an error unless exactly two colors are supplied.
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidColorCount> {
        require_colors(colors, RAID_LED_COUNT)?;
        let mut report = [0; FEATURE_REPORT_LEN];
        report[0] = 0x07;
        report[1] = 0x0A;
        for (index, color) in colors.iter().enumerate() {
            let offset = index * 3 + 2;
            report[offset..offset + 3].copy_from_slice(&[color.r, color.g, color.b]);
        }
        report[8] = 0xA0;
        Ok(Self(OutputReport::from_array(report)))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<FEATURE_REPORT_LEN> {
        &self.0
    }

    /// Sends the report and preserves the native 10 ms pacing.
    ///
    /// # Errors
    /// Returns the HID feature transport error.
    pub fn apply<W: FeatureWriter<FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        send_feature(writer, &self.0)?;
        thread::sleep(RAID_REPORT_DELAY);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DartMode {
    Direct,
    Breathing,
    SpectrumCycle,
    Reactive,
}

impl DartMode {
    #[must_use]
    pub const fn wire_value(self) -> u8 {
        match self {
            Self::Direct => 0x00,
            Self::Breathing => 0x20,
            Self::SpectrumCycle => 0x12,
            Self::Reactive => 0x30,
        }
    }

    #[must_use]
    pub const fn is_per_led(self) -> bool {
        !matches!(self, Self::SpectrumCycle)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidDartSettings {
    pub brightness: u8,
    pub speed: u8,
    pub mode: DartMode,
}

impl fmt::Display for InvalidDartSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "invalid Pulsefire Dart settings: brightness {} (0..100), speed {} (0..100; Direct requires 0), mode {:?}",
            self.brightness, self.speed, self.mode
        )
    }
}

impl std::error::Error for InvalidDartSettings {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DartModeTransaction(Vec<OutputReport<DART_OUTPUT_REPORT_LEN>>);

impl DartModeTransaction {
    /// Builds the native Dart RAM-mode reports for the selected effect.
    ///
    /// # Errors
    /// Returns an error for brightness or speed outside 0..=100, or a
    /// non-zero speed for Direct mode.
    pub fn new(
        mode: DartMode,
        colors: [Rgb8; DART_LED_COUNT],
        brightness: u8,
        speed: u8,
    ) -> Result<Self, InvalidDartSettings> {
        if brightness > 100 || speed > 100 || (mode == DartMode::Direct && speed != 0) {
            return Err(InvalidDartSettings {
                brightness,
                speed,
                mode,
            });
        }
        let reports = if mode.is_per_led() {
            vec![
                dart_report(colors[0], 0x10, mode, brightness, speed),
                dart_report(colors[1], 0x00, mode, brightness, speed),
            ]
        } else {
            vec![dart_report(colors[0], 0x20, mode, brightness, speed)]
        };
        Ok(Self(reports))
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<DART_OUTPUT_REPORT_LEN>] {
        &self.0
    }

    /// Sends every Dart output report with native 2 ms pacing.
    ///
    /// # Errors
    /// Returns the first transport failure or short HID write.
    pub fn apply<W: OutputWriter<DART_OUTPUT_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        for report in &self.0 {
            write_hid_report(writer, report)?;
            thread::sleep(DART_REPORT_DELAY);
        }
        Ok(())
    }
}

fn dart_report(
    color: Rgb8,
    led: u8,
    mode: DartMode,
    brightness: u8,
    speed: u8,
) -> OutputReport<DART_OUTPUT_REPORT_LEN> {
    let mut report = [0; DART_OUTPUT_REPORT_LEN];
    report[1] = 0xD2;
    report[2] = led;
    report[3] = mode.wire_value();
    report[4] = 0x08;
    report[5..8].copy_from_slice(&[color.r, color.g, color.b]);
    report[8..11].copy_from_slice(&[color.r, color.g, color.b]);
    report[11] = brightness;
    report[12] = speed;
    OutputReport::from_array(report)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DartSaveTransaction(OutputReport<DART_OUTPUT_REPORT_LEN>);

impl DartSaveTransaction {
    #[must_use]
    pub fn new() -> Self {
        let mut report = [0; DART_OUTPUT_REPORT_LEN];
        report[1] = 0xDE;
        report[2] = 0xFF;
        Self(OutputReport::from_array(report))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<DART_OUTPUT_REPORT_LEN> {
        &self.0
    }

    /// Sends the explicit onboard-memory save packet.
    ///
    /// # Errors
    /// Returns a transport failure or short HID write.
    pub fn apply<W: OutputWriter<DART_OUTPUT_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        write_hid_report(writer, &self.0)?;
        thread::sleep(DART_REPORT_DELAY);
        Ok(())
    }
}

impl Default for DartSaveTransaction {
    fn default() -> Self {
        Self::new()
    }
}

fn write_hid_report<W: OutputWriter<DART_OUTPUT_REPORT_LEN>>(
    writer: &mut W,
    report: &OutputReport<DART_OUTPUT_REPORT_LEN>,
) -> Result<(), ExactWriteError<W::Error>> {
    let actual = writer
        .write_output(report)
        .map_err(ExactWriteError::Transport)?;
    if actual != DART_OUTPUT_REPORT_LEN && actual != DART_OUTPUT_REPORT_LEN - 1 {
        return Err(ExactWriteError::ShortWrite {
            expected: DART_OUTPUT_REPORT_LEN - 1,
            actual,
        });
    }
    Ok(())
}

#[must_use]
pub fn description(model: HyperXMouseModel) -> ControllerDescription {
    match model.protocol {
        PulsefireProtocol::Surge => direct_description(
            model.name,
            "HyperX Pulsefire Surge Device",
            vec!["LED Strip".into(), "Logo".into()],
            (1..=32)
                .map(|index| format!("LED Strip LED {index}"))
                .chain(std::iter::once("Logo".into()))
                .collect(),
            None,
        ),
        PulsefireProtocol::FpsProCore => direct_description(
            model.name,
            "HyperX Pulsefire FPS Pro Device",
            vec!["Logo".into()],
            vec!["Logo".into()],
            None,
        ),
        PulsefireProtocol::Haste => direct_description(
            model.name,
            "HyperX Pulsefire Haste Device",
            vec!["Logo".into()],
            vec!["Logo".into()],
            None,
        ),
        PulsefireProtocol::Raid => direct_description(
            model.name,
            "HyperX Pulsefire Raid Device",
            vec!["Scroll Wheel".into(), "Logo".into()],
            vec!["Scroll Wheel".into(), "Logo".into()],
            Some(BrightnessRange {
                min: 0,
                max: 100,
                current: 100,
            }),
        ),
        PulsefireProtocol::Dart => dart_description(model.name),
    }
}

fn direct_description(
    name: &str,
    device_description: &str,
    zone_names: Vec<String>,
    led_names: Vec<String>,
    brightness: Option<BrightnessRange>,
) -> ControllerDescription {
    let mut capabilities =
        ControllerCapabilities::DIRECT_COLOR.union(ControllerCapabilities::PER_LED_COLOR);
    if brightness.is_some() {
        capabilities = capabilities.union(ControllerCapabilities::BRIGHTNESS);
    }
    ControllerDescription {
        name: name.into(),
        vendor: "HyperX".into(),
        description: device_description.into(),
        device_type: DeviceType::Mouse,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: if brightness.is_some() { 0 } else { 0xFFFF },
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness,
        }],
        zone_names,
        led_names,
        capabilities,
    }
}

fn dart_description(name: &str) -> ControllerDescription {
    let brightness = Some(BrightnessRange {
        min: 0,
        max: 100,
        current: 100,
    });
    let speed = Some(SpeedRange {
        min: 100,
        max: 0,
        current: 50,
    });
    ControllerDescription {
        name: name.into(),
        vendor: "HyperX".into(),
        description: "HyperX Pulsefire Dart Device".into(),
        device_type: DeviceType::Mouse,
        modes: vec![
            ModeDescription {
                name: "Direct".into(),
                value: 0x00,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness,
            },
            ModeDescription {
                name: "Breathing".into(),
                value: 0x20,
                color_mode: ModeColorMode::PerLed,
                speed,
                brightness,
            },
            ModeDescription {
                name: "Spectrum Cycle".into(),
                value: 0x12,
                color_mode: ModeColorMode::None,
                speed,
                brightness,
            },
            ModeDescription {
                name: "Reactive".into(),
                value: 0x30,
                color_mode: ModeColorMode::PerLed,
                speed,
                brightness,
            },
        ],
        zone_names: vec!["Scroll Wheel".into(), "Logo".into()],
        led_names: vec!["Scroll Wheel".into(), "Logo".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct FeatureRecorder<const N: usize>(Vec<[u8; N]>);

    impl<const N: usize> FeatureWriter<N> for FeatureRecorder<N> {
        type Error = Infallible;

        fn send_feature_report(&mut self, report: &OutputReport<N>) -> Result<(), Self::Error> {
            self.0.push(*report.as_bytes());
            Ok(())
        }
    }

    #[derive(Debug, Default)]
    struct OutputRecorder {
        reports: Vec<[u8; DART_OUTPUT_REPORT_LEN]>,
        next_len: Option<usize>,
    }

    impl OutputWriter<DART_OUTPUT_REPORT_LEN> for OutputRecorder {
        type Error = Infallible;

        fn write_output(
            &mut self,
            report: &OutputReport<DART_OUTPUT_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(self.next_len.take().unwrap_or(DART_OUTPUT_REPORT_LEN))
        }
    }

    fn endpoint(model: HyperXMouseModel) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"hyperx-mouse-test"[..]),
            model.matcher.vendor_id,
            model.matcher.product_id,
            model.matcher.interface_number.unwrap_or(7),
            model.matcher.usage_page.unwrap_or(0x1234),
            model.matcher.usage.unwrap_or(0x5678),
            None,
            None,
            None,
        )
    }

    #[test]
    fn every_native_detector_registration_matches_and_neighbors_fail() {
        for model in MODELS {
            let exact = endpoint(model);
            assert_eq!(match_model(&exact), Some(model));
            if model.matcher.interface_number.is_some() {
                let mut wrong = exact.clone();
                wrong.interface_number = wrong.interface_number.saturating_add(1);
                assert_ne!(match_model(&wrong), Some(model));
            }
            if model.matcher.usage_page.is_some() {
                let mut wrong = exact.clone();
                wrong.usage_page ^= 1;
                assert_ne!(match_model(&wrong), Some(model));
            }
            if model.matcher.usage.is_some() {
                let mut wrong = exact;
                wrong.usage ^= 1;
                assert_ne!(match_model(&wrong), Some(model));
            }
        }
    }

    #[test]
    fn fps_core_and_haste_packets_are_byte_exact() {
        let fps = FpsProCoreDirect::new(&[Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(
            &fps.report().as_bytes()[..9],
            &[7, 0x0A, 1, 2, 3, 0, 0, 0, 0xA0]
        );
        assert!(fps.report().as_bytes()[9..].iter().all(|byte| *byte == 0));

        let haste = HasteDirect::new(&[Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(
            &haste.reports()[0].as_bytes()[..9],
            &[0, 4, 0xF2, 0, 0, 0, 0, 0, 2]
        );
        assert_eq!(
            &haste.reports()[1].as_bytes()[..9],
            &[0, 0x81, 4, 5, 6, 0, 0, 0, 2]
        );
        let mut recorder = FeatureRecorder::<HASTE_FEATURE_REPORT_LEN>::default();
        haste.apply(&mut recorder).unwrap();
        assert_eq!(recorder.0.len(), 2);
    }

    #[test]
    fn surge_color_planes_logo_and_unused_tail_match_native() {
        let colors: Vec<_> = (0..SURGE_LED_COUNT)
            .map(|index| {
                let value = u8::try_from(index).unwrap();
                Rgb8::new(value, value.wrapping_add(40), value.wrapping_add(80))
            })
            .collect();
        let tx = SurgeDirect::new(&colors).unwrap();
        let bytes = tx.report().as_bytes();
        assert_eq!(&bytes[..4], &[7, 0x14, 0, 0xA0]);
        assert_eq!(&bytes[0x08..0x28], &(0u8..32).collect::<Vec<_>>());
        assert_eq!(bytes[0x28], 40);
        assert_eq!(bytes[0x48], 80);
        assert_eq!(&bytes[0x6C..0x6F], &[32, 72, 112]);
        assert!(bytes[0x6F..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn surge_profile_helpers_preserve_other_native_write_paths() {
        assert_eq!(
            &SurgeProfileSelection::new(2).report().as_bytes()[..3],
            &[7, 7, 2]
        );
        assert_eq!(
            &SurgeProfileBrightness::new(1, 77).report().as_bytes()[..7],
            &[7, 3, 1, 1, 1, 1, 77]
        );
        let mut recorder = FeatureRecorder::<FEATURE_REPORT_LEN>::default();
        SurgeProfileSelection::new(2).apply(&mut recorder).unwrap();
        SurgeProfileBrightness::new(1, 77)
            .apply(&mut recorder)
            .unwrap();
        assert_eq!(recorder.0.len(), 2);
    }

    #[test]
    fn raid_packet_and_keepalive_contract_are_exact() {
        let tx = RaidDirect::new(&[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(
            &tx.report().as_bytes()[..9],
            &[7, 0x0A, 1, 2, 3, 4, 5, 6, 0xA0]
        );
        assert_eq!(RAID_KEEPALIVE_AFTER, Duration::from_secs(1));
        assert_eq!(FAST_KEEPALIVE_AFTER, Duration::from_millis(50));
        assert_eq!(KEEPALIVE_POLL_INTERVAL, Duration::from_millis(10));
    }

    #[test]
    fn dart_modes_serialize_per_led_and_all_led_packets() {
        let colors = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)];
        let direct = DartModeTransaction::new(DartMode::Direct, colors, 100, 0).unwrap();
        assert_eq!(direct.reports().len(), 2);
        assert_eq!(
            &direct.reports()[0].as_bytes()[..13],
            &[0, 0xD2, 0x10, 0, 8, 1, 2, 3, 1, 2, 3, 100, 0]
        );
        assert_eq!(direct.reports()[1].as_bytes()[2], 0x00);

        let spectrum = DartModeTransaction::new(DartMode::SpectrumCycle, colors, 55, 50).unwrap();
        assert_eq!(spectrum.reports().len(), 1);
        assert_eq!(
            &spectrum.reports()[0].as_bytes()[..13],
            &[0, 0xD2, 0x20, 0x12, 8, 1, 2, 3, 1, 2, 3, 55, 50]
        );
    }

    #[test]
    fn dart_save_is_persistent_shape_but_test_never_opens_hardware() {
        let save = DartSaveTransaction::new();
        assert_eq!(&save.report().as_bytes()[..3], &[0, 0xDE, 0xFF]);
        assert!(save.report().as_bytes()[3..].iter().all(|byte| *byte == 0));
        let mut recorder = OutputRecorder::default();
        save.apply(&mut recorder).unwrap();
        assert_eq!(recorder.reports.len(), 1);
    }

    #[test]
    fn dart_rejects_invalid_settings_and_short_writes() {
        let colors = [Rgb8::BLACK; 2];
        assert!(DartModeTransaction::new(DartMode::Direct, colors, 101, 0).is_err());
        assert!(DartModeTransaction::new(DartMode::Direct, colors, 100, 1).is_err());
        assert!(DartModeTransaction::new(DartMode::Reactive, colors, 100, 101).is_err());
        let tx = DartModeTransaction::new(DartMode::Reactive, colors, 100, 50).unwrap();
        let mut recorder = OutputRecorder {
            next_len: Some(63),
            ..OutputRecorder::default()
        };
        assert_eq!(
            tx.apply(&mut recorder),
            Err(ExactWriteError::ShortWrite {
                expected: 64,
                actual: 63
            })
        );
        assert_eq!(recorder.reports.len(), 1);
    }

    #[test]
    fn descriptions_preserve_each_native_topology_and_dart_modes() {
        let surge = description(SURGE_KINGSTON);
        assert_eq!(surge.zone_names, ["LED Strip", "Logo"]);
        assert_eq!(surge.led_names.len(), 33);
        let fps = description(FPS_PRO);
        assert_eq!(fps.zone_names, ["Logo"]);
        assert_eq!(fps.description, "HyperX Pulsefire FPS Pro Device");
        let raid = description(RAID);
        assert_eq!(raid.zone_names, ["Scroll Wheel", "Logo"]);
        assert_eq!(raid.modes[0].brightness.unwrap().max, 100);
        let dart = description(DART_WIRED_KINGSTON);
        assert_eq!(dart.modes.len(), 4);
        assert_eq!(dart.modes[1].speed.unwrap().min, 100);
        assert_eq!(dart.modes[1].speed.unwrap().max, 0);
        assert_eq!(dart.modes[2].color_mode, ModeColorMode::None);
    }

    #[test]
    fn fixed_color_counts_fail_closed() {
        assert!(FpsProCoreDirect::new(&[]).is_err());
        assert!(HasteDirect::new(&[Rgb8::BLACK; 2]).is_err());
        assert!(RaidDirect::new(&[Rgb8::BLACK]).is_err());
        assert!(SurgeDirect::new(&[Rgb8::BLACK; 32]).is_err());
    }
}
