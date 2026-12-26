#![forbid(unsafe_code)]

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const QG_REPORT_LEN: usize = 32;
pub const QC_REPORT_LEN: usize = 167;
pub const LED_COUNT: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    Qg,
    Qc,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ViewSonicModel {
    pub name: &'static str,
    pub protocol: Protocol,
    pub matcher: HidDeviceMatch,
}

pub const MODELS: [ViewSonicModel; 3] = [
    ViewSonicModel {
        name: "ViewSonic Monitor XG270QG",
        protocol: Protocol::Qg,
        matcher: HidDeviceMatch {
            vendor_id: 0x0416,
            product_id: 0x5020,
            interface_number: Some(0),
            usage_page: Some(0xFF00),
            usage: Some(0x0001),
        },
    },
    ViewSonicModel {
        name: "ViewSonic Monitor XG271QG",
        protocol: Protocol::Qg,
        matcher: HidDeviceMatch {
            vendor_id: 0x0543,
            product_id: 0xA004,
            interface_number: Some(0),
            usage_page: Some(0x0001),
            usage: None,
        },
    },
    ViewSonicModel {
        name: "ViewSonic Monitor XG270QC",
        protocol: Protocol::Qc,
        matcher: HidDeviceMatch {
            vendor_id: 0x0543,
            product_id: 0xA002,
            interface_number: Some(0),
            usage_page: Some(0x0001),
            usage: Some(0x0000),
        },
    },
];

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QgMode {
    Off = 0x00,
    Static = 0x01,
    Breathing = 0x02,
    Rainbow = 0x07,
    Elite = 0x0A,
    Waterfall = 0x12,
}

impl QgMode {
    const fn uses_per_led_color(self) -> bool {
        matches!(self, Self::Static | Self::Breathing | Self::Elite)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QcMode {
    Off,
    Static,
    Breathing,
    WarpSpeed,
    Rainbow,
    Stack,
    Music,
    MusicPulse,
}

impl QcMode {
    const fn zone_modes(self) -> (u8, u8) {
        match self {
            Self::Off => (0x00, 0x00),
            Self::Static => (0x01, 0x01),
            Self::Breathing => (0x02, 0x02),
            Self::WarpSpeed => (0x06, 0x06),
            Self::Rainbow => (0x07, 0x07),
            Self::Stack => (0x09, 0x09),
            Self::Music => (0x12, 0x13),
            Self::MusicPulse => (0x12, 0x14),
        }
    }

    const fn uses_per_led_color(self) -> bool {
        matches!(self, Self::Static | Self::Breathing | Self::Stack)
    }

    const fn value(self) -> u32 {
        match self {
            Self::Off => 0x00,
            Self::Static => 0x01,
            Self::Breathing => 0x02,
            Self::WarpSpeed => 0x06,
            Self::Rainbow => 0x07,
            Self::Stack => 0x09,
            Self::Music | Self::MusicPulse => 0x12,
        }
    }
}

fn fill_mode_prefix<const N: usize>(mode1: u8, color1: Rgb8, mode2: u8, color2: Rgb8) -> [u8; N] {
    let mut bytes = [0; N];
    bytes[0] = 0x02;
    bytes[1] = mode1;
    bytes[2..5].copy_from_slice(&[color1.r, color1.g, color1.b]);
    bytes[6] = 0x0A;
    bytes[8] = mode2;
    bytes[9..12].copy_from_slice(&[color2.r, color2.g, color2.b]);
    bytes[13] = 0x0A;
    bytes[15] = 0x01;
    bytes
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QgModeTransaction(OutputReport<QG_REPORT_LEN>);

impl QgModeTransaction {
    #[must_use]
    pub fn new(mode: QgMode, colors: [Rgb8; LED_COUNT]) -> Self {
        let colors = if mode.uses_per_led_color() {
            colors
        } else {
            [Rgb8::BLACK; LED_COUNT]
        };
        Self(OutputReport::from_array(fill_mode_prefix(
            mode as u8, colors[0], mode as u8, colors[1],
        )))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<QG_REPORT_LEN> {
        &self.0
    }

    /// Sends the native 32-byte HID feature report.
    ///
    /// # Errors
    /// Returns the HID transport error.
    pub fn apply<W: FeatureWriter<QG_REPORT_LEN>>(&self, writer: &mut W) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QcModeTransaction(OutputReport<QC_REPORT_LEN>);

impl QcModeTransaction {
    #[must_use]
    pub fn new(mode: QcMode, colors: [Rgb8; LED_COUNT]) -> Self {
        let colors = if mode.uses_per_led_color() {
            colors
        } else {
            [Rgb8::BLACK; LED_COUNT]
        };
        let (mode1, mode2) = mode.zone_modes();
        Self(OutputReport::from_array(fill_mode_prefix(
            mode1, colors[0], mode2, colors[1],
        )))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<QC_REPORT_LEN> {
        &self.0
    }

    /// Sends the native 167-byte HID feature report.
    ///
    /// # Errors
    /// Returns the HID transport error.
    pub fn apply<W: FeatureWriter<QC_REPORT_LEN>>(&self, writer: &mut W) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<ViewSonicModel> {
    MODELS
        .iter()
        .copied()
        .find(|model| model.matcher.matches(endpoint))
}

#[must_use]
pub fn description(model: ViewSonicModel) -> ControllerDescription {
    let mode_descriptions = match model.protocol {
        Protocol::Qg => vec![
            mode("Off", QgMode::Off as u32, ModeColorMode::None),
            mode("Custom", QgMode::Static as u32, ModeColorMode::PerLed),
            mode("Rainbow Wave", QgMode::Rainbow as u32, ModeColorMode::None),
            mode("Breathing", QgMode::Breathing as u32, ModeColorMode::PerLed),
            mode("Waterfall", QgMode::Waterfall as u32, ModeColorMode::None),
            mode("Elite", QgMode::Elite as u32, ModeColorMode::PerLed),
        ],
        Protocol::Qc => vec![
            mode("Off", QcMode::Off.value(), ModeColorMode::None),
            mode("Static", QcMode::Static.value(), ModeColorMode::PerLed),
            mode(
                "Breathing",
                QcMode::Breathing.value(),
                ModeColorMode::PerLed,
            ),
            mode("Rainbow", QcMode::Rainbow.value(), ModeColorMode::None),
            mode("Warp Speed", QcMode::WarpSpeed.value(), ModeColorMode::None),
            mode("Stack", QcMode::Stack.value(), ModeColorMode::PerLed),
        ],
    };
    ControllerDescription {
        name: model.name.into(),
        vendor: "ViewSonic".into(),
        description: "ViewSonic Monitor Device".into(),
        device_type: DeviceType::Monitor,
        modes: mode_descriptions,
        zone_names: vec!["Base".into(), "Rear".into()],
        led_names: vec!["Base".into(), "Rear".into()],
        capabilities: ControllerCapabilities::EFFECTS.union(ControllerCapabilities::PER_LED_COLOR),
    }
}

fn mode(name: &str, value: u32, color_mode: ModeColorMode) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value,
        color_mode,
        speed: None,
        brightness: None,
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::io;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct QgRecorder(Vec<[u8; QG_REPORT_LEN]>);

    impl FeatureWriter<QG_REPORT_LEN> for QgRecorder {
        type Error = Infallible;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<QG_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.0.push(*report.as_bytes());
            Ok(())
        }
    }

    #[derive(Debug)]
    struct FailingQgWriter;

    impl FeatureWriter<QG_REPORT_LEN> for FailingQgWriter {
        type Error = io::Error;

        fn send_feature_report(
            &mut self,
            _report: &OutputReport<QG_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "test failure"))
        }
    }

    fn endpoint(
        vendor: u16,
        product: u16,
        interface: i32,
        page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"viewsonic-test"[..]),
            vendor,
            product,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn native_detector_rules_are_exact_including_xg271qg_wildcard_usage() {
        assert_eq!(
            match_model(&endpoint(0x0416, 0x5020, 0, 0xFF00, 1)),
            Some(MODELS[0])
        );
        assert_eq!(
            match_model(&endpoint(0x0543, 0xA004, 0, 0x0001, 0xBEEF)),
            Some(MODELS[1])
        );
        assert_eq!(
            match_model(&endpoint(0x0543, 0xA002, 0, 0x0001, 0)),
            Some(MODELS[2])
        );
        assert!(match_model(&endpoint(0x0416, 0x5020, 1, 0xFF00, 1)).is_none());
        assert!(match_model(&endpoint(0x0543, 0xA004, 0, 0x0002, 0)).is_none());
        assert!(match_model(&endpoint(0x0543, 0xA002, 0, 0x0001, 1)).is_none());
    }

    #[test]
    fn qg_static_report_is_byte_exact_and_32_bytes() {
        let transaction =
            QgModeTransaction::new(QgMode::Static, [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]);
        assert_eq!(transaction.report().as_bytes().len(), 32);
        assert_eq!(
            &transaction.report().as_bytes()[..16],
            &[2, 1, 1, 2, 3, 0, 10, 0, 1, 4, 5, 6, 0, 10, 0, 1]
        );
        assert!(
            transaction.report().as_bytes()[16..]
                .iter()
                .all(|byte| *byte == 0)
        );
    }

    #[test]
    fn qg_non_color_effects_zero_rgb_like_native_wrapper() {
        let transaction =
            QgModeTransaction::new(QgMode::Rainbow, [Rgb8::new(9, 8, 7), Rgb8::new(6, 5, 4)]);
        assert_eq!(&transaction.report().as_bytes()[2..5], &[0, 0, 0]);
        assert_eq!(&transaction.report().as_bytes()[9..12], &[0, 0, 0]);
    }

    #[test]
    fn qc_report_is_167_bytes_with_native_prefix_and_zero_tail() {
        let transaction =
            QcModeTransaction::new(QcMode::Stack, [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]);
        let bytes = transaction.report().as_bytes();
        assert_eq!(bytes.len(), 167);
        assert_eq!(
            &bytes[..16],
            &[2, 9, 1, 2, 3, 0, 10, 0, 9, 4, 5, 6, 0, 10, 0, 1]
        );
        assert!(bytes[16..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn qc_dormant_music_zone_remapping_is_preserved() {
        let music = QcModeTransaction::new(QcMode::Music, [Rgb8::BLACK; 2]);
        assert_eq!(
            (music.report().as_bytes()[1], music.report().as_bytes()[8]),
            (0x12, 0x13)
        );
        let pulse = QcModeTransaction::new(QcMode::MusicPulse, [Rgb8::BLACK; 2]);
        assert_eq!(
            (pulse.report().as_bytes()[1], pulse.report().as_bytes()[8]),
            (0x12, 0x14)
        );
    }

    #[test]
    fn descriptions_preserve_submodel_mode_names_and_two_single_led_zones() {
        let qg = description(MODELS[0]);
        assert_eq!(qg.zone_names, ["Base", "Rear"]);
        assert_eq!(qg.led_names, ["Base", "Rear"]);
        assert_eq!(
            qg.modes
                .iter()
                .map(|mode| mode.name.as_str())
                .collect::<Vec<_>>(),
            [
                "Off",
                "Custom",
                "Rainbow Wave",
                "Breathing",
                "Waterfall",
                "Elite"
            ]
        );
        let qc = description(MODELS[2]);
        assert_eq!(
            qc.modes
                .iter()
                .map(|mode| mode.name.as_str())
                .collect::<Vec<_>>(),
            [
                "Off",
                "Static",
                "Breathing",
                "Rainbow",
                "Warp Speed",
                "Stack"
            ]
        );
        assert!(!qc.modes.iter().any(|mode| mode.name.contains("Music")));
    }

    #[test]
    fn feature_send_dispatches_exact_qg_packet() {
        let transaction = QgModeTransaction::new(QgMode::Off, [Rgb8::BLACK; 2]);
        let mut writer = QgRecorder::default();
        transaction.apply(&mut writer).unwrap();
        assert_eq!(writer.0, [*transaction.report().as_bytes()]);
    }

    #[test]
    fn feature_transport_failure_is_propagated() {
        let transaction = QgModeTransaction::new(QgMode::Off, [Rgb8::BLACK; 2]);
        let error = transaction.apply(&mut FailingQgWriter).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::BrokenPipe);
    }
}
