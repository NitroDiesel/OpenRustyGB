#![forbid(unsafe_code)]

mod layout;
mod protocol;

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, FeatureReader, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport,
    OutputWriter, send_feature, write_exact,
};

pub use layout::{EVEREST_LED_COUNT, EVEREST_LEDS, EVEREST60_LED_COUNT, EVEREST60_LEDS, Led};
pub use protocol::{
    everest_direct_reports, everest_save_report, everest60_direct_reports, everest60_save_report,
};

pub const VENDOR_ID: u16 = 0x3282;
pub const EVEREST_PID: u16 = 0x0001;
pub const EVEREST60_ANSI_PID: u16 = 0x0005;
pub const EVEREST60_ISO_PID: u16 = 0x0006;
pub const EVEREST_INTERFACE: i32 = 3;
pub const EVEREST60_INTERFACE: i32 = 2;
pub const EVEREST_USAGE_PAGE: u16 = 0xFF00;
pub const EVEREST_USAGE: u16 = 0x01;
pub const EVEREST60_USAGE_PAGE: u16 = 0xFFFF;
pub const EVEREST60_USAGE: u16 = 0x01;
pub const REPORT_LEN: usize = 65;

pub const EVEREST_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: EVEREST_PID,
    interface_number: Some(EVEREST_INTERFACE),
    usage_page: Some(EVEREST_USAGE_PAGE),
    usage: Some(EVEREST_USAGE),
};

pub const EVEREST60_ANSI_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: EVEREST60_ANSI_PID,
    interface_number: Some(EVEREST60_INTERFACE),
    usage_page: Some(EVEREST60_USAGE_PAGE),
    usage: Some(EVEREST60_USAGE),
};

pub const EVEREST60_ISO_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: EVEREST60_ISO_PID,
    interface_number: Some(EVEREST60_INTERFACE),
    usage_page: Some(EVEREST60_USAGE_PAGE),
    usage: Some(EVEREST60_USAGE),
};

pub const MATCHES: [HidDeviceMatch; 3] = [EVEREST_MATCH, EVEREST60_ANSI_MATCH, EVEREST60_ISO_MATCH];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Everest,
    Everest60,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    ColorCount { expected: usize, actual: usize },
}

impl fmt::Display for ReportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => {
                write!(
                    formatter,
                    "Mountain keyboard expected {expected} colors, got {actual}"
                )
            }
        }
    }
}

impl std::error::Error for ReportError {}

#[derive(Debug)]
pub enum Error<E> {
    Report(ReportError),
    Output(ExactWriteError<E>),
    Feature(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(formatter, "{error}"),
            Self::Output(error) => write!(formatter, "Mountain keyboard output failed: {error}"),
            Self::Feature(error) => write!(formatter, "Mountain keyboard feature failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Report(error) => Some(error),
            Self::Output(error) => Some(error),
            Self::Feature(error) => Some(error),
        }
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    if EVEREST_MATCH.matches(endpoint) {
        Some(Model::Everest)
    } else if EVEREST60_ANSI_MATCH.matches(endpoint) || EVEREST60_ISO_MATCH.matches(endpoint) {
        Some(Model::Everest60)
    } else {
        None
    }
}

fn write_outputs<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    reports: &[OutputReport<REPORT_LEN>],
) -> Result<(), Error<W::Error>> {
    for report in reports {
        write_exact(writer, report).map_err(Error::Output)?;
    }
    Ok(())
}

fn send_features<W>(
    writer: &mut W,
    reports: &[OutputReport<REPORT_LEN>],
) -> Result<(), Error<<W as FeatureWriter<REPORT_LEN>>::Error>>
where
    W: FeatureWriter<REPORT_LEN>
        + FeatureReader<REPORT_LEN, Error = <W as FeatureWriter<REPORT_LEN>>::Error>,
{
    for report in reports {
        send_feature(writer, report).map_err(Error::Feature)?;
        let mut ack = [0_u8; REPORT_LEN];
        writer
            .get_feature_report(&mut ack)
            .map_err(Error::Feature)?;
    }
    Ok(())
}

/// Sends native Everest Direct output reports. Does not send save.
///
/// # Errors
///
/// Returns [`Error::Report`] before any write when the color count is wrong.
pub fn apply_everest_direct<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
    brightness: u8,
) -> Result<(), Error<W::Error>> {
    let reports = everest_direct_reports(colors, brightness).map_err(Error::Report)?;
    write_outputs(writer, &reports)
}

/// Sends native Everest save. Separate from Direct.
///
/// # Errors
///
/// Returns a short-write or transport error from the HID output path.
pub fn apply_everest_save<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    mode_idx: u8,
) -> Result<(), Error<W::Error>> {
    write_exact(writer, &everest_save_report(mode_idx)).map_err(Error::Output)
}

/// Sends native Everest 60 Direct feature reports. Does not send save.
///
/// # Errors
///
/// Returns [`Error::Report`] before any write when the color count is wrong.
pub fn apply_everest60_direct<W>(
    writer: &mut W,
    colors: &[Rgb8],
    brightness: u8,
) -> Result<(), Error<<W as FeatureWriter<REPORT_LEN>>::Error>>
where
    W: FeatureWriter<REPORT_LEN>
        + FeatureReader<REPORT_LEN, Error = <W as FeatureWriter<REPORT_LEN>>::Error>,
{
    let reports = everest60_direct_reports(colors, brightness).map_err(Error::Report)?;
    send_features(writer, &reports)
}

/// Sends native Everest 60 save. Separate from Direct.
///
/// # Errors
///
/// Returns the feature-report transport error.
pub fn apply_everest60_save<W>(
    writer: &mut W,
    mode_idx: u8,
) -> Result<(), Error<<W as FeatureWriter<REPORT_LEN>>::Error>>
where
    W: FeatureWriter<REPORT_LEN>
        + FeatureReader<REPORT_LEN, Error = <W as FeatureWriter<REPORT_LEN>>::Error>,
{
    send_features(writer, &[everest60_save_report(mode_idx)])
}

#[must_use]
pub fn description(model: Model) -> ControllerDescription {
    match model {
        Model::Everest => everest_description(),
        Model::Everest60 => everest60_description(),
    }
}

fn speed_range(current: u32) -> SpeedRange {
    SpeedRange {
        min: 0,
        max: 4,
        current,
    }
}

fn brightness_range(max: u8) -> BrightnessRange {
    BrightnessRange {
        min: 0,
        max,
        current: max,
    }
}

fn mode(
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

fn everest_description() -> ControllerDescription {
    let brightness = Some(brightness_range(100));
    let speed = Some(speed_range(3));
    ControllerDescription {
        name: "Mountain Everest".into(),
        vendor: "Mountain".into(),
        description: "Mountain Everest Keyboard".into(),
        device_type: DeviceType::Keyboard,
        modes: vec![
            mode("Direct", 0x06, ModeColorMode::PerLed, None, None),
            mode("Custom", 0x06, ModeColorMode::PerLed, None, brightness),
            mode("Off", 0x08, ModeColorMode::None, None, None),
            mode(
                "Static",
                0x00,
                ModeColorMode::ModeSpecific,
                None,
                brightness,
            ),
            mode(
                "Rainbow Wave",
                0x01,
                ModeColorMode::Random,
                speed,
                brightness,
            ),
            mode(
                "ColorWave",
                0x01,
                ModeColorMode::ModeSpecific,
                speed,
                brightness,
            ),
            mode(
                "Tornado",
                0x02,
                ModeColorMode::ModeSpecific,
                speed,
                brightness,
            ),
            mode(
                "Breathing",
                0x03,
                ModeColorMode::ModeSpecific,
                speed,
                brightness,
            ),
            mode(
                "Reactive",
                0x04,
                ModeColorMode::ModeSpecific,
                speed,
                brightness,
            ),
            mode(
                "Matrix",
                0x05,
                ModeColorMode::ModeSpecific,
                speed,
                brightness,
            ),
        ],
        zone_names: vec![
            "Keyboard".into(),
            "Numpad".into(),
            "Keyboard Edge".into(),
            "Numpad Edge".into(),
            "Wheel Selector".into(),
        ],
        led_names: EVEREST_LEDS.iter().map(|led| led.name.into()).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

fn everest60_description() -> ControllerDescription {
    let brightness = Some(brightness_range(4));
    let speed = Some(speed_range(2));
    ControllerDescription {
        name: "Mountain Everest 60".into(),
        vendor: "Mountain".into(),
        description: "Mountain Everest Keyboard 60% Device".into(),
        device_type: DeviceType::Keyboard,
        modes: vec![
            mode("Direct", 0x07, ModeColorMode::PerLed, None, brightness),
            mode("Off", 0x09, ModeColorMode::None, None, None),
            mode(
                "Static",
                0x01,
                ModeColorMode::ModeSpecific,
                None,
                brightness,
            ),
            mode(
                "Rainbow Wave",
                0x02,
                ModeColorMode::Random,
                speed,
                brightness,
            ),
            mode(
                "ColorWave",
                0x02,
                ModeColorMode::ModeSpecific,
                speed,
                brightness,
            ),
            mode(
                "Tornado",
                0x03,
                ModeColorMode::ModeSpecific,
                speed,
                brightness,
            ),
            mode(
                "Breathing",
                0x04,
                ModeColorMode::ModeSpecific,
                speed,
                brightness,
            ),
            mode(
                "Reactive",
                0x05,
                ModeColorMode::ModeSpecific,
                speed,
                brightness,
            ),
            mode(
                "Matrix",
                0x06,
                ModeColorMode::ModeSpecific,
                speed,
                brightness,
            ),
            mode("Yeti", 0x08, ModeColorMode::ModeSpecific, speed, brightness),
        ],
        zone_names: vec!["Mountain Everest 60".into()],
        led_names: EVEREST60_LEDS.iter().map(|led| led.name.into()).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::Arc;

    use protocol::{
        COLOR_DATA_CMD, COLOR_EDGE_CMD, EVEREST60_END_DIRECT, EVEREST60_MAP_DIRECT,
        EVEREST60_SAVE_CMD, EVEREST60_START_DIRECT, SAVE_CMD, SAVE_MAGIC, SEND_CMD,
    };

    #[derive(Default)]
    struct OutputFake {
        writes: Vec<[u8; REPORT_LEN]>,
        reject: bool,
    }

    impl OutputWriter<REPORT_LEN> for OutputFake {
        type Error = io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            assert!(!self.reject, "must not write");
            self.writes.push(*report.as_bytes());
            Ok(REPORT_LEN)
        }
    }

    #[derive(Default)]
    struct FeatureFake {
        writes: Vec<[u8; REPORT_LEN]>,
        reads: usize,
        reject: bool,
    }

    impl FeatureWriter<REPORT_LEN> for FeatureFake {
        type Error = io::Error;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            assert!(!self.reject, "must not write");
            self.writes.push(*report.as_bytes());
            Ok(())
        }
    }

    impl FeatureReader<REPORT_LEN> for FeatureFake {
        type Error = io::Error;

        fn get_feature_report(
            &mut self,
            report: &mut [u8; REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            self.reads += 1;
            *report = [0; REPORT_LEN];
            Ok(REPORT_LEN)
        }
    }

    fn endpoint(
        product_id: u16,
        interface_number: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"mountain-test"[..]),
            VENDOR_ID,
            product_id,
            interface_number,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn matcher_positives_and_negatives_preserve_detector_identity() {
        assert_eq!(
            match_model(&endpoint(
                EVEREST_PID,
                EVEREST_INTERFACE,
                EVEREST_USAGE_PAGE,
                EVEREST_USAGE
            )),
            Some(Model::Everest)
        );
        assert_eq!(
            match_model(&endpoint(
                EVEREST60_ANSI_PID,
                EVEREST60_INTERFACE,
                EVEREST60_USAGE_PAGE,
                EVEREST60_USAGE
            )),
            Some(Model::Everest60)
        );
        assert_eq!(
            match_model(&endpoint(
                EVEREST60_ISO_PID,
                EVEREST60_INTERFACE,
                EVEREST60_USAGE_PAGE,
                EVEREST60_USAGE
            )),
            Some(Model::Everest60)
        );
        assert!(
            match_model(&endpoint(
                EVEREST_PID,
                EVEREST60_INTERFACE,
                EVEREST_USAGE_PAGE,
                EVEREST_USAGE
            ))
            .is_none()
        );
        assert!(
            match_model(&endpoint(
                EVEREST60_ANSI_PID,
                EVEREST60_INTERFACE,
                EVEREST_USAGE_PAGE,
                EVEREST60_USAGE
            ))
            .is_none()
        );
        assert!(
            match_model(&endpoint(
                EVEREST_PID,
                EVEREST_INTERFACE,
                EVEREST_USAGE_PAGE,
                0x02
            ))
            .is_none()
        );
        assert!(matches(&endpoint(
            EVEREST_PID,
            EVEREST_INTERFACE,
            EVEREST_USAGE_PAGE,
            EVEREST_USAGE
        )));
        assert!(!matches(&endpoint(0x1234, 3, 0xFF00, 1)));
    }

    fn everest_colors() -> [Rgb8; EVEREST_LED_COUNT] {
        let mut colors = [Rgb8::BLACK; EVEREST_LED_COUNT];
        colors[0] = Rgb8::new(1, 2, 3);
        colors[104] = Rgb8::new(4, 5, 6);
        colors[150] = Rgb8::new(7, 8, 9);
        colors
    }

    fn everest60_colors() -> [Rgb8; EVEREST60_LED_COUNT] {
        let mut colors = [Rgb8::BLACK; EVEREST60_LED_COUNT];
        colors[0] = Rgb8::new(9, 8, 7);
        colors[24] = Rgb8::new(1, 2, 3);
        colors
    }

    #[test]
    fn everest_direct_goldens_and_apply_skip_save_and_wheel() {
        let reports = everest_direct_reports(&everest_colors(), 0).unwrap();
        assert_eq!(reports.len(), 10);
        assert!(
            reports
                .iter()
                .all(|report| report.as_bytes()[1] != SAVE_CMD)
        );
        let first = reports[0].as_bytes();
        assert_eq!(first[0], 0);
        assert_eq!(first[1], SEND_CMD);
        assert_eq!(first[2], COLOR_DATA_CMD);
        assert_eq!(first[4], 0x01);
        assert_eq!(first[5], 0);
        assert_eq!(&first[8..11], &[1, 2, 3]);
        let first_edge = reports[7].as_bytes();
        assert_eq!(first_edge[2], COLOR_EDGE_CMD);
        assert_eq!(first_edge[3], 0x0A);
        let edge_slot = usize::from(EVEREST_LEDS[104].value) * 3;
        assert_eq!(&first_edge[8 + edge_slot..8 + edge_slot + 3], &[4, 5, 6]);
        let mut wheel_only = everest_colors();
        wheel_only[150] = Rgb8::new(9, 9, 9);
        assert_eq!(everest_direct_reports(&wheel_only, 0).unwrap(), reports);
        let mut fake = OutputFake::default();
        apply_everest_direct(&mut fake, &everest_colors(), 0).unwrap();
        assert_eq!(fake.writes.len(), 10);
        apply_everest_save(&mut fake, 0x06).unwrap();
        assert_eq!(fake.writes.last().unwrap()[1], SAVE_CMD);
        assert_eq!(fake.writes.last().unwrap()[2], SAVE_MAGIC);
        assert_eq!(fake.writes.last().unwrap()[5], 0x06);
    }

    #[test]
    fn everest_rejects_wrong_color_count_before_write() {
        let mut fake = OutputFake {
            reject: true,
            writes: Vec::new(),
        };
        let error = apply_everest_direct(&mut fake, &[], 0).unwrap_err();
        assert!(matches!(
            error,
            Error::Report(ReportError::ColorCount {
                expected: EVEREST_LED_COUNT,
                actual: 0
            })
        ));
    }

    #[test]
    fn everest60_slash_and_up_arrow_have_distinct_wire_addresses() {
        let mut colors = everest60_colors();
        for (i, led) in EVEREST60_LEDS.iter().enumerate() {
            match led.name {
                "Key: /" => colors[i] = Rgb8::new(21, 22, 23),
                "Key: Up Arrow" => colors[i] = Rgb8::new(31, 32, 33),
                _ => {}
            }
        }
        let reports = everest60_direct_reports(&colors, 4).unwrap();
        let bytes = reports[1..reports.len() - 1]
            .iter()
            .flat_map(|report| &report.as_bytes()[9..])
            .copied()
            .collect::<Vec<_>>();
        let leds = bytes[..EVEREST60_LED_COUNT * 4].as_chunks::<4>().0;
        assert!(leds.contains(&[94, 21, 22, 23]));
        assert!(leds.contains(&[99, 31, 32, 33]));
        let addresses: std::collections::BTreeSet<_> = leds.iter().map(|led| led[0]).collect();
        assert_eq!(addresses.len(), EVEREST60_LED_COUNT);
    }

    #[test]
    fn everest60_direct_goldens_and_apply_skip_save() {
        let reports = everest60_direct_reports(&everest60_colors(), 4).unwrap();
        assert_eq!(reports[0].as_bytes()[1], EVEREST60_START_DIRECT);
        assert_eq!(reports[0].as_bytes()[5], 100);
        assert_eq!(reports[0].as_bytes()[6], 0xC0);
        assert!(
            reports
                .iter()
                .all(|report| report.as_bytes()[1] != EVEREST60_SAVE_CMD)
        );
        let map = reports[1].as_bytes();
        assert_eq!(map[1], EVEREST60_MAP_DIRECT);
        assert_eq!(map[5], 0x0E);
        assert_eq!(map[9], EVEREST60_LEDS[0].value);
        assert_eq!(&map[10..13], &[9, 8, 7]);
        let last_map = reports[reports.len() - 2].as_bytes();
        assert_eq!(last_map[5], 0x0A);
        assert_eq!(reports.last().unwrap().as_bytes()[1], EVEREST60_END_DIRECT);
        let mut fake = FeatureFake::default();
        apply_everest60_direct(&mut fake, &everest60_colors(), 4).unwrap();
        assert_eq!(fake.writes.len(), reports.len());
        assert_eq!(fake.reads, reports.len());
        apply_everest60_save(&mut fake, 0x07).unwrap();
        assert_eq!(fake.writes.last().unwrap()[1], EVEREST60_SAVE_CMD);
        assert_eq!(fake.writes.last().unwrap()[5], 0x07);
    }

    #[test]
    fn everest60_rejects_wrong_color_count_before_write() {
        let mut fake = FeatureFake {
            reject: true,
            ..FeatureFake::default()
        };
        let error = apply_everest60_direct(&mut fake, &[Rgb8::BLACK], 0).unwrap_err();
        assert!(matches!(
            error,
            Error::Report(ReportError::ColorCount {
                expected: EVEREST60_LED_COUNT,
                actual: 1
            })
        ));
        assert_eq!(fake.reads, 0);
    }

    #[test]
    fn descriptions_preserve_modes_layouts_and_led_counts() {
        let everest = description(Model::Everest);
        assert_eq!(everest.led_names.len(), EVEREST_LED_COUNT);
        assert_eq!(everest.zone_names.len(), 5);
        assert_eq!(everest.modes[0].name, "Direct");
        assert_eq!(everest.modes[0].value, 0x06);
        let everest60 = description(Model::Everest60);
        assert_eq!(everest60.led_names.len(), EVEREST60_LED_COUNT);
        assert_eq!(everest60.led_names[24], "Key: Escape");
        assert_eq!(everest60.modes.last().unwrap().name, "Yeti");
        assert_eq!(everest60.modes.last().unwrap().value, 0x08);
    }
}
