//! ASUS Aura Core desk devices and Aura Core Laptop.
//!
//! Detectors follow the native family. Core is VID/PID only. Laptop also
//! requires usage page `0xFF31` and usage `0x79`. This crate does not open
//! HID devices. Packet builders and `FeatureWriter` calls are the send path.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport};

mod core;
mod laptop;

pub use core::{
    BRIGHTNESS_REPORT_ID, CoreDevice, CoreUpdate, GA15DH_LED_COUNT, GA15DH_LEDS_PER_PACKET,
    GA15DH_REPORT_ID, KEYBOARD_LED_COUNT, KEYBOARD_REPORT_ID, Probe, apply_handshake,
    apply_identify, brightness_report as core_brightness_report, classify_identify,
    description as core_description, ga15dh_direct_reports, ga15dh_id_report,
    ga15dh_init_direct_reports, ga15dh_query_report, identify_request,
    set_report as core_set_report, update_report as core_update_report,
};
pub use laptop::{
    BOARDS, BRIGHTNESS_MAX, BRIGHTNESS_MIN, DIRECT_COLOR_MAX, DIRECT_COLOR_MIN, KEY_SET,
    LAYOUT_ANSI, LAYOUT_ISO, LaptopBoard, LaptopUpdate, PowerConfig, PowerStates, PowerWhen,
    REPORT_ID as LAPTOP_REPORT_ID, apply_report as laptop_apply_report,
    apply_startup as apply_laptop_startup, brightness_report as laptop_brightness_report,
    default_power_config, default_power_flags, description as laptop_description,
    direct_reports as laptop_direct_reports, init_direct_report as laptop_init_direct_report,
    keyboard_layout_byte, layout_query_report, lookup_board, pack_power_flags, power_report,
    set_report as laptop_set_report, startup_reports, update_report as laptop_update_report,
};

pub const ASUS_VID: u16 = 0x0B05;
pub const PID_1854: u16 = 0x1854;
pub const PID_1866: u16 = 0x1866;
pub const PID_1869: u16 = 0x1869;
/// `AURA_STRIX_SCAR_15_PID`.
pub const PID_SCAR_15: u16 = 0x19B6;
/// SCAR 17 uses the same PID as one Aura Core detector.
pub const PID_SCAR_17: u16 = PID_1866;

pub const LAPTOP_USAGE_PAGE: u16 = 0xFF31;
pub const LAPTOP_USAGE: u16 = 0x79;

pub const KEYBOARD_REPORT_LEN: usize = 17;
/// Native `AURA_CORE_MAX_MESSAGE_SIZE` and the laptop write size.
pub const MAX_REPORT_LEN: usize = 64;

pub const CMD_UPDATE: u8 = 0xB3;
pub const CMD_APPLY: u8 = 0xB4;
pub const CMD_SET: u8 = 0xB5;
pub const CMD_BRIGHTNESS: u8 = 0xBA;
pub const CMD_DIRECT: u8 = 0xBC;
pub const CMD_POWER: u8 = 0xBD;
/// Core `SendQuery` and laptop layout command.
pub const CMD_QUERY: u8 = 0x05;

/// Laptop Off and Static are both this byte.
pub const MODE_OFF: u8 = 0x00;
pub const MODE_STATIC: u8 = 0x00;
pub const MODE_BREATHING: u8 = 0x01;
pub const MODE_SPECTRUM: u8 = 0x02;
pub const MODE_RAINBOW: u8 = 0x03;
pub const MODE_STARRY_NIGHT: u8 = 0x04;
pub const MODE_RAIN: u8 = 0x05;
pub const MODE_REACT_FADE: u8 = 0x06;
pub const MODE_REACT_LASER: u8 = 0x07;
pub const MODE_REACT_RIPPLE: u8 = 0x08;
pub const MODE_FLASHING: u8 = 0x0A;
pub const MODE_COMET: u8 = 0x0B;
pub const MODE_FLASH_AND_DASH: u8 = 0x0C;
pub const MODE_KEYSTONE: u8 = 0x0D;
pub const MODE_IRRADIATION: u8 = 0x11;
pub const MODE_DIRECT: u8 = 0xFF;

pub const SPEED_SLOW: u8 = 0xE1;
pub const SPEED_NORMAL: u8 = 0xEB;
pub const SPEED_FAST: u8 = 0xF5;
/// `DeviceUpdateSingleLED` uses this when the mode has no speed flag.
pub const SPEED_UNSPECIFIED: u8 = 0xFF;
pub const DIRECTION_RIGHT: u8 = 0x01;

/// `REGISTER_HID_DETECTOR` for PID `0x1854`. No interface and no usage filter.
pub const MATCH_1854: HidDeviceMatch = HidDeviceMatch {
    vendor_id: ASUS_VID,
    product_id: PID_1854,
    interface_number: None,
    usage_page: None,
    usage: None,
};

/// `REGISTER_HID_DETECTOR` for PID `0x1866`.
pub const MATCH_1866: HidDeviceMatch = HidDeviceMatch {
    vendor_id: ASUS_VID,
    product_id: PID_1866,
    interface_number: None,
    usage_page: None,
    usage: None,
};

/// `REGISTER_HID_DETECTOR` for PID `0x1869`.
pub const MATCH_1869: HidDeviceMatch = HidDeviceMatch {
    vendor_id: ASUS_VID,
    product_id: PID_1869,
    interface_number: None,
    usage_page: None,
    usage: None,
};

/// `REGISTER_HID_DETECTOR_PU` for SCAR 15, usage `0xFF31:0x79`.
pub const MATCH_SCAR_15: HidDeviceMatch = HidDeviceMatch {
    vendor_id: ASUS_VID,
    product_id: PID_SCAR_15,
    interface_number: None,
    usage_page: Some(LAPTOP_USAGE_PAGE),
    usage: Some(LAPTOP_USAGE),
};

/// `REGISTER_HID_DETECTOR_PU` for SCAR 17, usage `0xFF31:0x79`.
pub const MATCH_SCAR_17: HidDeviceMatch = HidDeviceMatch {
    vendor_id: ASUS_VID,
    product_id: PID_SCAR_17,
    interface_number: None,
    usage_page: Some(LAPTOP_USAGE_PAGE),
    usage: Some(LAPTOP_USAGE),
};

pub const CORE_MATCHES: [HidDeviceMatch; 3] = [MATCH_1854, MATCH_1866, MATCH_1869];
pub const LAPTOP_MATCHES: [HidDeviceMatch; 2] = [MATCH_SCAR_15, MATCH_SCAR_17];
pub const MATCHES: [HidDeviceMatch; 5] = [
    MATCH_1854,
    MATCH_1866,
    MATCH_1869,
    MATCH_SCAR_15,
    MATCH_SCAR_17,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Core,
    Laptop,
}

impl Model {
    #[must_use]
    pub const fn detectors(self) -> &'static [HidDeviceMatch] {
        match self {
            Self::Core => &CORE_MATCHES,
            Self::Laptop => &LAPTOP_MATCHES,
        }
    }
}

/// Direct wire target. Keyboards have no Direct mode, so they are not here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectDevice {
    Ga15dh,
    Laptop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateRequest {
    Core {
        device: CoreDevice,
        update: CoreUpdate,
    },
    Laptop(LaptopUpdate),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    ColorCount {
        min: usize,
        max: usize,
        actual: usize,
    },
    ReportLength {
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { min, max, actual } if min == max => {
                write!(f, "expected {min} Aura colors, got {actual}")
            }
            Self::ColorCount { min, max, actual } => {
                write!(f, "expected {min}..={max} Aura colors, got {actual}")
            }
            Self::ReportLength { expected, actual } => {
                write!(
                    f,
                    "expected a {expected}-byte Aura feature report, got {actual}"
                )
            }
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
            Self::Transport(error) => write!(f, "Aura feature report failed: {error}"),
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

/// Laptop is tested first. PID `0x1866` is both a core detector and SCAR 17.
/// Usage `0xFF31:0x79` selects the laptop. Any other usage on that PID stays core.
#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    if LAPTOP_MATCHES.iter().any(|entry| entry.matches(endpoint)) {
        Some(Model::Laptop)
    } else if CORE_MATCHES.iter().any(|entry| entry.matches(endpoint)) {
        Some(Model::Core)
    } else {
        None
    }
}

/// `UpdateDirect` for GA15DH, or `SetLedsDirect` for a laptop.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before a write when the color count is wrong,
/// or [`WriteError::Transport`] when a feature write fails.
pub fn apply_direct<W: FeatureWriter<MAX_REPORT_LEN>>(
    writer: &mut W,
    device: DirectDevice,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    match device {
        DirectDevice::Ga15dh => core::apply_direct(writer, colors),
        DirectDevice::Laptop => laptop::apply_direct(writer, colors),
    }
}

/// One core `DeviceUpdateSingleLED`, or one laptop `SetMode`.
///
/// Core sends update, set, then apply. Laptop Direct sends brightness, then
/// init-direct. Other laptop modes send update, apply, then brightness.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before a write when `N` is not the profile's
/// buffer length, or [`WriteError::Transport`] when a feature write fails.
pub fn apply_update<const N: usize, W: FeatureWriter<N>>(
    writer: &mut W,
    request: UpdateRequest,
) -> Result<(), WriteError<W::Error>> {
    match request {
        UpdateRequest::Core { device, update } => core::apply_single_led(writer, device, update),
        UpdateRequest::Laptop(update) => laptop::apply_mode(writer, update),
    }
}

/// Per-LED non-Direct `DeviceUpdateLEDs`.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before a write when `N` or the color count is
/// wrong, or [`WriteError::Transport`] when a feature write fails.
pub fn apply_core_per_led<const N: usize, W: FeatureWriter<N>>(
    writer: &mut W,
    device: CoreDevice,
    mode: u8,
    speed: u8,
    direction: u8,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    core::apply_per_led(writer, device, mode, speed, direction, colors)
}

/// Core `SendBrightness`. Laptop brightness is part of [`apply_update`].
///
/// # Errors
///
/// Returns [`WriteError::Report`] before a write when `N` is wrong, or
/// [`WriteError::Transport`] when the feature write fails.
pub fn apply_core_brightness<const N: usize, W: FeatureWriter<N>>(
    writer: &mut W,
    device: CoreDevice,
    brightness: u8,
) -> Result<(), WriteError<W::Error>> {
    core::apply_brightness(writer, device, brightness)
}

/// GA15DH `InitDirectMode`.
///
/// # Errors
///
/// Returns the feature-report error from the first failed write.
pub fn apply_ga15dh_init_direct<W: FeatureWriter<MAX_REPORT_LEN>>(
    writer: &mut W,
) -> Result<(), W::Error> {
    core::apply_init_direct(writer)
}

pub(crate) fn require_len<const N: usize>(expected: usize) -> Result<(), ReportError> {
    if N == expected {
        Ok(())
    } else {
        Err(ReportError::ReportLength {
            expected,
            actual: N,
        })
    }
}

pub(crate) fn zero_report<const N: usize>(header: &[u8]) -> OutputReport<N> {
    debug_assert!(header.len() <= N);
    let mut bytes = [0u8; N];
    let len = header.len().min(N);
    bytes[..len].copy_from_slice(&header[..len]);
    OutputReport::from_array(bytes)
}

pub(crate) fn paint_colors(dest: &mut [u8], colors: &[Rgb8]) -> bool {
    let Some(needed) = colors.len().checked_mul(3) else {
        return false;
    };
    if needed > dest.len() {
        return false;
    }
    for (index, color) in colors.iter().enumerate() {
        let at = index * 3;
        let Some(slot) = dest.get_mut(at..at + 3) else {
            return false;
        };
        slot[0] = color.r;
        slot[1] = color.g;
        slot[2] = color.b;
    }
    true
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use openrustygb_domain::{DeviceType, ModeColorMode};
    use openrustygb_driver_api::{FeatureReader, FeatureWriter, OutputReport};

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

    struct PanicWriter<const N: usize>;

    impl<const N: usize> FeatureWriter<N> for PanicWriter<N> {
        type Error = Infallible;

        fn send_feature_report(&mut self, report: &OutputReport<N>) -> Result<(), Self::Error> {
            panic!("feature report written after rejection: {report:?}");
        }
    }

    #[derive(Clone, Copy, Debug)]
    struct TestIo;

    impl fmt::Display for TestIo {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("hid feature read failed")
        }
    }

    impl std::error::Error for TestIo {}

    struct ScriptedRead {
        steps: Vec<Result<usize, TestIo>>,
        ids: Vec<u8>,
        next: usize,
    }

    impl FeatureReader<MAX_REPORT_LEN> for ScriptedRead {
        type Error = TestIo;

        fn get_feature_report(
            &mut self,
            report: &mut [u8; MAX_REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            self.ids.push(report[0]);
            let step = self.steps.get(self.next).copied().unwrap_or(Err(TestIo));
            self.next += 1;
            step
        }
    }

    struct PanicRead;

    impl FeatureReader<MAX_REPORT_LEN> for PanicRead {
        type Error = TestIo;

        fn get_feature_report(
            &mut self,
            _report: &mut [u8; MAX_REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            panic!("feature read on a path native does not read");
        }
    }

    fn endpoint(product: u16, usage_page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"aura-core"[..]),
            ASUS_VID,
            product,
            0,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    fn assert_prefix<const N: usize>(report: &OutputReport<N>, prefix: &[u8]) {
        let bytes = report.as_bytes();
        assert_eq!(&bytes[..prefix.len()], prefix);
        assert!(bytes[prefix.len()..].iter().all(|byte| *byte == 0));
    }

    fn color_count(error: &WriteError<Infallible>) -> ReportError {
        match error {
            WriteError::Report(report) => *report,
            WriteError::Transport(_) => panic!("transport error before a report error"),
        }
    }

    #[test]
    fn matchers_cover_every_native_detector_line() {
        assert_eq!(PID_SCAR_17, PID_1866);
        assert_eq!(MATCHES.len(), 5);
        assert!(MATCHES.iter().all(|entry| entry.interface_number.is_none()));
        assert_eq!(Model::Core.detectors(), &CORE_MATCHES);
        assert_eq!(Model::Laptop.detectors(), &LAPTOP_MATCHES);
        for (entry, product) in CORE_MATCHES.iter().zip([PID_1854, PID_1866, PID_1869]) {
            assert_eq!(entry.vendor_id, ASUS_VID);
            assert_eq!(entry.product_id, product);
            assert_eq!(entry.usage_page, None);
            assert_eq!(entry.usage, None);
            assert!(entry.matches(&endpoint(product, 0, 0)));
        }
        for entry in LAPTOP_MATCHES {
            assert_eq!(entry.usage_page, Some(LAPTOP_USAGE_PAGE));
            assert_eq!(entry.usage, Some(LAPTOP_USAGE));
            assert!(entry.matches(&endpoint(entry.product_id, LAPTOP_USAGE_PAGE, LAPTOP_USAGE)));
        }
    }

    #[test]
    fn match_model_prefers_laptop_usage_on_the_shared_pid() {
        let scar17 = endpoint(PID_1866, LAPTOP_USAGE_PAGE, LAPTOP_USAGE);
        let scar15 = endpoint(PID_SCAR_15, LAPTOP_USAGE_PAGE, LAPTOP_USAGE);
        assert!(MATCH_1866.matches(&scar17));
        assert!(MATCH_SCAR_17.matches(&scar17));
        assert_eq!(match_model(&scar17), Some(Model::Laptop));
        assert_eq!(match_model(&scar15), Some(Model::Laptop));
        assert!(matches(&scar17));
        assert_eq!(
            match_model(&endpoint(PID_1866, 0x0001, 0x0002)),
            Some(Model::Core)
        );
        assert_eq!(
            match_model(&endpoint(PID_1854, LAPTOP_USAGE_PAGE, LAPTOP_USAGE)),
            Some(Model::Core)
        );
        assert_eq!(
            match_model(&endpoint(PID_1869, LAPTOP_USAGE_PAGE, LAPTOP_USAGE)),
            Some(Model::Core)
        );
    }

    #[test]
    fn negatives_reject_wrong_vid_usage_and_unknown_pid() {
        let wrong_vid = HidEndpointInfo::new(
            Arc::from(&b"other"[..]),
            0x1234,
            PID_1854,
            0,
            0,
            0,
            None,
            None,
            None,
        );
        assert_eq!(match_model(&wrong_vid), None);
        assert!(!matches(&endpoint(PID_SCAR_15, 0, 0)));
        assert_eq!(
            match_model(&endpoint(PID_SCAR_15, 0xFF00, LAPTOP_USAGE)),
            None
        );
        assert_eq!(
            match_model(&endpoint(PID_SCAR_15, LAPTOP_USAGE_PAGE, 0x80)),
            None
        );
        assert_eq!(
            match_model(&endpoint(0x19B7, LAPTOP_USAGE_PAGE, LAPTOP_USAGE)),
            None
        );
        let interface = HidEndpointInfo::new(
            Arc::from(&b"iface"[..]),
            ASUS_VID,
            PID_1854,
            3,
            0xFF31,
            0x79,
            None,
            None,
            None,
        );
        assert_eq!(match_model(&interface), Some(Model::Core));
    }

    #[test]
    fn identify_classifies_keyboard_ga15dh_and_misses() {
        assert_eq!(
            classify_identify(Probe::Count(17), None),
            Some(CoreDevice::Keyboard)
        );
        assert_eq!(
            classify_identify(Probe::Count(0), Some(Probe::Count(64))),
            None
        );
        assert_eq!(
            classify_identify(Probe::Failed, Some(Probe::Count(64))),
            Some(CoreDevice::Ga15dh)
        );
        assert_eq!(classify_identify(Probe::Failed, Some(Probe::Failed)), None);
        assert_eq!(
            classify_identify(Probe::Failed, Some(Probe::Count(0))),
            None
        );

        let mut keyboard = ScriptedRead {
            steps: vec![Ok(17)],
            ids: Vec::new(),
            next: 0,
        };
        assert_eq!(apply_identify(&mut keyboard), Some(CoreDevice::Keyboard));
        assert_eq!(keyboard.ids, [KEYBOARD_REPORT_ID]);

        let mut ga15 = ScriptedRead {
            steps: vec![Err(TestIo), Ok(64)],
            ids: Vec::new(),
            next: 0,
        };
        assert_eq!(apply_identify(&mut ga15), Some(CoreDevice::Ga15dh));
        assert_eq!(ga15.ids, [KEYBOARD_REPORT_ID, GA15DH_REPORT_ID]);

        let mut empty = ScriptedRead {
            steps: vec![Ok(0)],
            ids: Vec::new(),
            next: 0,
        };
        assert_eq!(apply_identify(&mut empty), None);
        assert_eq!(empty.ids, [KEYBOARD_REPORT_ID]);
        assert_eq!(
            identify_request(KEYBOARD_REPORT_ID).as_bytes()[0],
            KEYBOARD_REPORT_ID
        );
        assert!(
            identify_request(GA15DH_REPORT_ID).as_bytes()[1..]
                .iter()
                .all(|byte| *byte == 0)
        );
    }

    #[test]
    fn handshake_sends_id_then_query_and_keyboard_is_silent() {
        let id = ga15dh_id_report();
        assert_eq!(id.as_bytes()[0], GA15DH_REPORT_ID);
        assert_eq!(&id.as_bytes()[1..16], b"ASUS Tech.Inc.\0");
        assert!(id.as_bytes()[16..].iter().all(|byte| *byte == 0));
        assert_prefix(
            &ga15dh_query_report(),
            &[GA15DH_REPORT_ID, CMD_QUERY, 0x20, 0x31, 0x00, 0x10],
        );

        let mut writer = Capture::<MAX_REPORT_LEN>::default();
        let mut reader = ScriptedRead {
            steps: vec![Ok(64), Ok(64)],
            ids: Vec::new(),
            next: 0,
        };
        apply_handshake(&mut writer, &mut reader, CoreDevice::Ga15dh).unwrap();
        assert_eq!(writer.reports.len(), 2);
        assert_eq!(writer.reports[0], *id.as_bytes());
        assert_eq!(writer.reports[1], *ga15dh_query_report().as_bytes());
        assert_eq!(reader.ids, [GA15DH_REPORT_ID, GA15DH_REPORT_ID]);

        let mut silent = Capture::<MAX_REPORT_LEN>::default();
        apply_handshake(&mut silent, &mut PanicRead, CoreDevice::Keyboard).unwrap();
        assert_eq!(silent.reports.len(), 0);
    }

    #[test]
    fn core_effect_packets_match_native_bytes() {
        let keyboard = CoreUpdate {
            led: 0,
            mode: MODE_STATIC,
            speed: SPEED_UNSPECIFIED,
            direction: 0,
            color: Rgb8::new(0x11, 0x22, 0x33),
        };
        let update =
            core_update_report::<KEYBOARD_REPORT_LEN>(CoreDevice::Keyboard, keyboard).unwrap();
        assert_eq!(
            update.as_bytes(),
            &[
                0x5D, 0xB3, 0x01, 0x00, 0x11, 0x22, 0x33, 0xFF, 0x00, 0, 0, 0, 0, 0, 0, 0, 0,
            ]
        );
        assert_eq!(CoreDevice::Keyboard.wire_zone(255), 0);
        let set = core_set_report::<KEYBOARD_REPORT_LEN>(CoreDevice::Keyboard).unwrap();
        assert_eq!(set.as_bytes()[0], 0x5D);
        assert_eq!(set.as_bytes()[1], CMD_SET);
        assert!(set.as_bytes()[2..].iter().all(|byte| *byte == 0));

        let ga15 = CoreUpdate {
            led: 2,
            mode: MODE_BREATHING,
            speed: SPEED_NORMAL,
            direction: DIRECTION_RIGHT,
            color: Rgb8::new(0x44, 0x55, 0x66),
        };
        assert_prefix(
            &core_update_report::<MAX_REPORT_LEN>(CoreDevice::Ga15dh, ga15).unwrap(),
            &[
                0x5E,
                0xB3,
                0x02,
                0x01,
                0x44,
                0x55,
                0x66,
                SPEED_NORMAL,
                DIRECTION_RIGHT,
            ],
        );
        assert_prefix(
            &core_brightness_report::<KEYBOARD_REPORT_LEN>(CoreDevice::Keyboard, 0x02).unwrap(),
            &[0x5A, CMD_BRIGHTNESS, 0xC5, 0xC4, 0x02],
        );
        assert_prefix(
            &core_brightness_report::<MAX_REPORT_LEN>(CoreDevice::Ga15dh, 0x7F).unwrap(),
            &[0x5A, CMD_BRIGHTNESS, 0xC5, 0xC4, 0x7F],
        );

        let mut writer = Capture::<KEYBOARD_REPORT_LEN>::default();
        apply_update(
            &mut writer,
            UpdateRequest::Core {
                device: CoreDevice::Keyboard,
                update: keyboard,
            },
        )
        .unwrap();
        assert_eq!(writer.reports.len(), 3);
        assert_eq!(writer.reports[0], *update.as_bytes());
        assert_eq!(writer.reports[1][1], CMD_SET);
        assert_eq!(writer.reports[2][1], CMD_APPLY);

        let mut zones = Capture::<KEYBOARD_REPORT_LEN>::default();
        let colors = [
            Rgb8::new(1, 0, 0),
            Rgb8::new(2, 0, 0),
            Rgb8::new(3, 0, 0),
            Rgb8::new(4, 0, 0),
        ];
        apply_core_per_led(
            &mut zones,
            CoreDevice::Keyboard,
            MODE_STATIC,
            SPEED_UNSPECIFIED,
            0,
            &colors,
        )
        .unwrap();
        assert_eq!(zones.reports.len(), 12);
        assert_eq!(zones.reports[0][2], 1);
        assert_eq!(zones.reports[3][2], 2);
        assert_eq!(zones.reports[6][2], 3);
        assert_eq!(zones.reports[9][2], 4);
    }

    #[test]
    fn ga15dh_direct_and_init_packets_match_update_direct() {
        let mut colors = vec![Rgb8::BLACK; GA15DH_LED_COUNT];
        colors[0] = Rgb8::new(0x11, 0x22, 0x33);
        colors[15] = Rgb8::new(0x41, 0x42, 0x43);
        colors[16] = Rgb8::new(0x51, 0x52, 0x53);
        colors[19] = Rgb8::new(0x61, 0x62, 0x63);
        let reports = ga15dh_direct_reports(&colors).unwrap();
        assert_eq!(reports.len(), 2);
        let first = reports[0].as_bytes();
        assert_eq!(
            &first[..12],
            &[
                0x5E, 0xBC, 0xD0, 0x01, 0x02, 0x00, 0x00, 16, 0x00, 0x11, 0x22, 0x33
            ]
        );
        assert_eq!(&first[54..57], &[0x41, 0x42, 0x43]);
        assert!(first[57..].iter().all(|byte| *byte == 0));
        let second = reports[1].as_bytes();
        assert_eq!(
            &second[..12],
            &[
                0x5E, 0xBC, 0xD0, 0x01, 0x02, 0x00, 0x01, 4, 0x00, 0x51, 0x52, 0x53
            ]
        );
        assert_eq!(&second[18..21], &[0x61, 0x62, 0x63]);
        assert!(second[21..].iter().all(|byte| *byte == 0));

        let init = ga15dh_init_direct_reports();
        assert_prefix(&init[0], &[0x5E, 0xBC, 0xD0]);
        assert_prefix(
            &init[1],
            &[0x5E, 0xBC, 0xD0, 0x01, 0x02, 0x00, 0x00, 16, 0x00],
        );
        assert_prefix(
            &init[2],
            &[0x5E, 0xBC, 0xD0, 0x01, 0x02, 0x00, 0x01, 4, 0x00],
        );

        let mut writer = Capture::<MAX_REPORT_LEN>::default();
        apply_direct(&mut writer, DirectDevice::Ga15dh, &colors).unwrap();
        assert_eq!(writer.reports.len(), 2);
        apply_ga15dh_init_direct(&mut writer).unwrap();
        assert_eq!(writer.reports.len(), 5);
    }

    #[test]
    fn invalid_color_counts_are_rejected_before_write() {
        let ga15 = apply_direct(
            &mut PanicWriter::<MAX_REPORT_LEN>,
            DirectDevice::Ga15dh,
            &[],
        );
        assert!(matches!(
            color_count(&ga15.unwrap_err()),
            ReportError::ColorCount {
                min: 20,
                max: 20,
                actual: 0
            }
        ));
        let short = apply_direct(
            &mut PanicWriter::<MAX_REPORT_LEN>,
            DirectDevice::Laptop,
            &[Rgb8::BLACK; 166],
        );
        assert!(matches!(
            color_count(&short.unwrap_err()),
            ReportError::ColorCount {
                min: KEY_SET,
                max: DIRECT_COLOR_MAX,
                actual: 166
            }
        ));
        let long = apply_direct(
            &mut PanicWriter::<MAX_REPORT_LEN>,
            DirectDevice::Laptop,
            &[Rgb8::BLACK; 186],
        );
        assert!(matches!(
            color_count(&long.unwrap_err()),
            ReportError::ColorCount {
                min: DIRECT_COLOR_MIN,
                max: DIRECT_COLOR_MAX,
                actual: 186
            }
        ));
        assert_eq!(DIRECT_COLOR_MAX, 185);
        let per_led = apply_core_per_led::<KEYBOARD_REPORT_LEN, _>(
            &mut PanicWriter::<KEYBOARD_REPORT_LEN>,
            CoreDevice::Keyboard,
            MODE_STATIC,
            SPEED_UNSPECIFIED,
            0,
            &[Rgb8::BLACK; 3],
        );
        assert!(matches!(
            color_count(&per_led.unwrap_err()),
            ReportError::ColorCount {
                min: 4,
                max: 4,
                actual: 3
            }
        ));
    }

    #[test]
    fn wrong_report_length_is_rejected_before_write() {
        let update = CoreUpdate {
            led: 0,
            mode: MODE_STATIC,
            speed: SPEED_UNSPECIFIED,
            direction: 0,
            color: Rgb8::BLACK,
        };
        let error = apply_update::<MAX_REPORT_LEN, _>(
            &mut PanicWriter::<MAX_REPORT_LEN>,
            UpdateRequest::Core {
                device: CoreDevice::Keyboard,
                update,
            },
        );
        assert!(matches!(
            color_count(&error.unwrap_err()),
            ReportError::ReportLength {
                expected: KEYBOARD_REPORT_LEN,
                actual: MAX_REPORT_LEN
            }
        ));
        let laptop = apply_update::<KEYBOARD_REPORT_LEN, _>(
            &mut PanicWriter::<KEYBOARD_REPORT_LEN>,
            UpdateRequest::Laptop(LaptopUpdate {
                mode: MODE_STATIC,
                speed: SPEED_NORMAL,
                brightness: BRIGHTNESS_MAX,
                first: Rgb8::BLACK,
                second: Rgb8::BLACK,
                random: 0,
                direction: 0,
            }),
        );
        assert!(matches!(
            color_count(&laptop.unwrap_err()),
            ReportError::ReportLength {
                expected: MAX_REPORT_LEN,
                actual: KEYBOARD_REPORT_LEN
            }
        ));
    }

    #[test]
    fn laptop_direct_packets_keep_the_tail_count_at_zero() {
        let mut colors = vec![Rgb8::BLACK; 168];
        colors[0] = Rgb8::new(0x10, 0x20, 0x30);
        colors[160] = Rgb8::new(0xA0, 0xA1, 0xA2);
        colors[166] = Rgb8::new(0xB0, 0xB1, 0xB2);
        colors[167] = Rgb8::new(0xC0, 0xC1, 0xC2);
        let reports = laptop_direct_reports(&colors).unwrap();
        assert_eq!(reports.len(), 12);
        assert_prefix(
            &reports[0],
            &[
                0x5D, 0xBC, 0x00, 0x01, 0x01, 0x01, 0x00, 16, 0x00, 0x10, 0x20, 0x30,
            ],
        );
        let last_keys = reports[10].as_bytes();
        assert_eq!(
            &last_keys[..9],
            &[0x5D, 0xBC, 0x00, 0x01, 0x01, 0x01, 160, 7, 0x00]
        );
        assert_eq!(&last_keys[9..12], &[0xA0, 0xA1, 0xA2]);
        assert_eq!(&last_keys[27..30], &[0xB0, 0xB1, 0xB2]);
        assert_prefix(
            &reports[11],
            &[
                0x5D, 0xBC, 0x00, 0x01, 0x04, 0x00, 0x00, 0x00, 0x00, 0xC0, 0xC1, 0xC2,
            ],
        );

        let mut writer = Capture::<MAX_REPORT_LEN>::default();
        apply_direct(&mut writer, DirectDevice::Laptop, &colors).unwrap();
        assert_eq!(writer.reports.len(), 12);
        assert!(laptop_direct_reports(&vec![Rgb8::BLACK; 167]).is_ok());
        assert!(laptop_direct_reports(&vec![Rgb8::BLACK; 185]).is_ok());
    }

    #[test]
    fn laptop_mode_packets_follow_set_mode() {
        let update = LaptopUpdate {
            mode: MODE_BREATHING,
            speed: SPEED_NORMAL,
            brightness: BRIGHTNESS_MAX,
            first: Rgb8::new(1, 2, 3),
            second: Rgb8::new(4, 5, 6),
            random: 0xFF,
            direction: DIRECTION_RIGHT,
        };
        assert_prefix(
            &laptop_update_report(update),
            &[
                0x5D,
                0xB3,
                0x00,
                MODE_BREATHING,
                1,
                2,
                3,
                SPEED_NORMAL,
                DIRECTION_RIGHT,
                0xFF,
                4,
                5,
                6,
            ],
        );
        assert_prefix(&laptop_set_report(), &[LAPTOP_REPORT_ID, CMD_SET]);
        assert_prefix(&laptop_apply_report(), &[LAPTOP_REPORT_ID, CMD_APPLY]);

        let mut writer = Capture::<MAX_REPORT_LEN>::default();
        apply_update(&mut writer, UpdateRequest::Laptop(update)).unwrap();
        assert_eq!(writer.reports.len(), 3);
        assert_eq!(writer.reports[0][1], CMD_UPDATE);
        assert_eq!(writer.reports[1][1], CMD_APPLY);
        assert_eq!(
            &writer.reports[2][..5],
            &[0x5D, CMD_BRIGHTNESS, 0xC5, 0xC4, BRIGHTNESS_MAX]
        );

        writer.reports.clear();
        apply_update(
            &mut writer,
            UpdateRequest::Laptop(LaptopUpdate {
                mode: MODE_DIRECT,
                ..update
            }),
        )
        .unwrap();
        assert_eq!(writer.reports.len(), 2);
        assert_eq!(writer.reports[0][1], CMD_BRIGHTNESS);
        assert_eq!(&writer.reports[1][..2], &[0x5D, CMD_DIRECT]);
        assert!(writer.reports[1][2..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn power_flags_startup_and_dmi_lookup_match_native_tables() {
        assert_eq!(default_power_flags(), 0x0003_060F);
        assert_prefix(
            &power_report(default_power_flags()),
            &[0x5D, CMD_POWER, 0x01, 0x0F, 0x06, 0x03],
        );
        let mut config = default_power_config();
        config.lightbar = config.lightbar.with(PowerWhen::Boot, false);
        assert_eq!(pack_power_flags(config), 0x0003_040F);
        config = default_power_config();
        config.logo = config.logo.with(PowerWhen::Sleeping, false);
        assert_eq!(pack_power_flags(config), 0x0003_061F);

        let mut writer = Capture::<MAX_REPORT_LEN>::default();
        apply_laptop_startup(&mut writer, default_power_flags()).unwrap();
        assert_eq!(writer.reports.len(), 2);
        assert_eq!(writer.reports[0][1], CMD_POWER);
        assert_eq!(&writer.reports[1][..2], &[0x5D, CMD_DIRECT]);
        assert_eq!(
            startup_reports(default_power_flags())[0].as_bytes(),
            &writer.reports[0]
        );

        assert_eq!(BOARDS.len(), 7);
        assert!(lookup_board("G733ZM").is_none());
        assert!(lookup_board("g533zm").is_none());
        assert_eq!(
            lookup_board("G533ZW").unwrap().zone_names,
            ["Keyboard", "Lid", "Lightbar"]
        );
        assert_eq!(
            lookup_board("G733QR").unwrap().zone_names,
            ["Keyboard", "Lid", "Lightbar", "Keystone"]
        );
        assert_eq!(
            lookup_board("G814JV").unwrap().zone_names,
            ["Keyboard", "Lightbar"]
        );
        assert_eq!(lookup_board("G814JIR").unwrap().dmi_name, "G814JIR");
        assert_eq!(lookup_board("G533ZM").unwrap().zone_names, ["Keyboard"]);
        assert_eq!(
            lookup_board("G614JZ").unwrap().zone_names,
            ["Keyboard", "Lightbar"]
        );
        assert_eq!(
            lookup_board("G713RW").unwrap().zone_names,
            ["Keyboard", "Lightbar"]
        );
    }

    #[test]
    fn layout_query_and_descriptions_follow_native_metadata() {
        assert_prefix(
            &layout_query_report(),
            &[LAPTOP_REPORT_ID, CMD_QUERY, 0x20, 0x31, 0x00, 0x10],
        );
        let mut report = [0u8; MAX_REPORT_LEN];
        report[12] = LAYOUT_ISO;
        assert_eq!(keyboard_layout_byte(64, &report), LAYOUT_ISO);
        assert_eq!(keyboard_layout_byte(0, &report), LAYOUT_ANSI);
        report[12] = 0x04;
        assert_eq!(keyboard_layout_byte(1, &report), 0x04);

        let keyboard = core_description(CoreDevice::Keyboard);
        assert_eq!(keyboard.device_type, DeviceType::Keyboard);
        assert_eq!(keyboard.modes.len(), 3);
        assert!(
            keyboard
                .modes
                .iter()
                .all(|mode| mode.value != u32::from(MODE_DIRECT))
        );
        assert_eq!(
            keyboard.led_names,
            ["Keyboard 1", "Keyboard 2", "Keyboard 3", "Keyboard 4"]
        );
        assert!(
            !keyboard
                .capabilities
                .contains(openrustygb_domain::ControllerCapabilities::DIRECT_COLOR)
        );

        let ga15 = core_description(CoreDevice::Ga15dh);
        assert_eq!(ga15.device_type, DeviceType::LedStrip);
        assert_eq!(ga15.led_names.len(), 20);
        assert_eq!(ga15.modes.last().unwrap().name, "Direct");
        assert_eq!(ga15.modes.last().unwrap().value, u32::from(MODE_DIRECT));
        assert_eq!(ga15.modes[1].speed.unwrap().min, u32::from(SPEED_SLOW));
        assert_eq!(
            ga15.modes[1].speed.unwrap().current,
            u32::from(SPEED_NORMAL)
        );

        let board = lookup_board("G533ZW").unwrap();
        let laptop = laptop_description(board);
        assert_eq!(laptop.vendor, "Asus");
        assert_eq!(laptop.device_type, DeviceType::Laptop);
        assert_eq!(laptop.zone_names, board.zone_names);
        assert_eq!(laptop.led_names.len(), 0);
        assert_eq!(laptop.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(laptop.modes[0].brightness.unwrap().max, BRIGHTNESS_MAX);
        assert_eq!(laptop.modes[1].value, u32::from(MODE_STATIC));
        assert_eq!(laptop.modes.last().unwrap().value, u32::from(MODE_OFF));
        assert_eq!(laptop.modes.last().unwrap().name, "Off");
    }
}
