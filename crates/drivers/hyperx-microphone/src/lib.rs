#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const FEATURE_REPORT_LEN: usize = 65;
pub const LED_COUNT: usize = 2;
pub const REPORT_DELAY: Duration = Duration::from_millis(15);
pub const DIRECT_REFRESH_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HyperXMicrophoneModel {
    pub name: &'static str,
    pub matcher: HidDeviceMatch,
}

const fn model(name: &'static str, vendor_id: u16, product_id: u16) -> HyperXMicrophoneModel {
    HyperXMicrophoneModel {
        name,
        matcher: HidDeviceMatch {
            vendor_id,
            product_id,
            interface_number: Some(0),
            usage_page: None,
            usage: None,
        },
    }
}

pub const MODELS: [HyperXMicrophoneModel; 8] = [
    model("HyperX Quadcast S", 0x0951, 0x171F),
    model("HyperX Quadcast S", 0x03F0, 0x0F8B),
    model("HyperX Quadcast S", 0x03F0, 0x068C),
    model("HyperX Quadcast S", 0x03F0, 0x0294),
    model("HyperX Quadcast S", 0x03F0, 0x028C),
    model("HyperX Quadcast S", 0x03F0, 0x048C),
    model("HyperX Quadcast S", 0x03F0, 0x0D8B),
    model("HyperX DuoCast", 0x03F0, 0x098C),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidColorCount {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "HyperX microphone requires exactly 2 colors, got {}",
            self.actual
        )
    }
}
impl std::error::Error for InvalidColorCount {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectColorTransaction([OutputReport<FEATURE_REPORT_LEN>; 2]);

impl DirectColorTransaction {
    /// Builds the native two-LED direct-color transaction.
    ///
    /// # Errors
    /// Returns [`InvalidColorCount`] unless exactly two colors are supplied.
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidColorCount> {
        if colors.len() != LED_COUNT {
            return Err(InvalidColorCount {
                expected: LED_COUNT,
                actual: colors.len(),
            });
        }
        let mut color = [0; FEATURE_REPORT_LEN];
        color[1..9].copy_from_slice(&[
            0x81,
            colors[0].r,
            colors[0].g,
            colors[0].b,
            0x81,
            colors[1].r,
            colors[1].g,
            colors[1].b,
        ]);
        Ok(Self([
            OutputReport::from_array(color),
            OutputReport::from_array(register_report(0xF2, 0, 1)),
        ]))
    }

    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<FEATURE_REPORT_LEN>; 2] {
        &self.0
    }

    /// Sends the reports with the native 15 ms pacing.
    ///
    /// # Errors
    /// Returns the first transport error produced by `writer`.
    pub fn apply<W: FeatureWriter<FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.0 {
            send_feature(writer, report)?;
            thread::sleep(REPORT_DELAY);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SaveColorTransaction(Vec<OutputReport<FEATURE_REPORT_LEN>>);

impl SaveColorTransaction {
    /// Serializes the native persistent-save sequence. Callers must guard this as a persistent write.
    ///
    /// # Errors
    /// Returns [`InvalidColorCount`] if the final direct-color step cannot be serialized.
    #[allow(clippy::cast_possible_truncation)] // Native protocol stores both counts in one byte.
    pub fn new(frames: &[[Rgb8; 2]]) -> Result<Self, InvalidColorCount> {
        let packet_count = frames.len().div_ceil(8);
        let mut reports = Vec::with_capacity(packet_count + 7);
        reports.push(OutputReport::from_array(register_report(
            0x53,
            packet_count as u8,
            0,
        )));
        for chunk in frames.chunks(8) {
            let mut report = [0; FEATURE_REPORT_LEN];
            for (index, [top, bottom]) in chunk.iter().copied().enumerate() {
                let offset = index * 8;
                report[offset + 1..offset + 9].copy_from_slice(&[
                    0x81, top.r, top.g, top.b, 0x81, bottom.r, bottom.g, bottom.b,
                ]);
            }
            reports.push(OutputReport::from_array(report));
        }
        reports.push(OutputReport::from_array(register_report(0x02, 0, 0)));
        reports.push(OutputReport::from_array(register_report(0x23, 1, 0)));
        let mut eot = [0; FEATURE_REPORT_LEN];
        eot[1] = 0x08;
        eot[0x3C] = 0x28;
        eot[0x3D] = frames.len() as u8;
        eot[0x3F] = 0xAA;
        eot[0x40] = 0x55;
        reports.push(OutputReport::from_array(eot));
        reports.push(OutputReport::from_array(register_report(0x02, 0, 0)));
        if let Some(last) = frames.last() {
            reports.extend(DirectColorTransaction::new(last)?.0);
        }
        Ok(Self(reports))
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<FEATURE_REPORT_LEN>] {
        &self.0
    }

    /// Sends the native persistent-save report sequence with 15 ms pacing.
    ///
    /// This operation changes device-persistent state and therefore must only be
    /// called behind an explicit persistent-write safety gate.
    ///
    /// # Errors
    /// Returns the first transport error produced by `writer`.
    pub fn apply<W: FeatureWriter<FEATURE_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.0 {
            send_feature(writer, report)?;
            thread::sleep(REPORT_DELAY);
        }
        Ok(())
    }
}

const fn register_report(reg: u8, param1: u8, param2: u8) -> [u8; FEATURE_REPORT_LEN] {
    let mut report = [0; FEATURE_REPORT_LEN];
    report[1] = 0x04;
    report[2] = reg;
    report[8] = param1;
    report[9] = param2;
    report
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<HyperXMicrophoneModel> {
    MODELS
        .iter()
        .copied()
        .find(|model| model.matcher.matches(endpoint))
}

#[must_use]
pub fn description(model: HyperXMicrophoneModel) -> ControllerDescription {
    ControllerDescription {
        name: model.name.into(),
        vendor: "HyperX".into(),
        description: "HyperX Microphone Device".into(),
        device_type: DeviceType::Microphone,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Microphone".into()],
        led_names: vec!["Top".into(), "Bottom".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn endpoint(model: HyperXMicrophoneModel) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"hyperx-mic"[..]),
            model.matcher.vendor_id,
            model.matcher.product_id,
            0,
            0xFF90,
            0xFF00,
            None,
            None,
            None,
        )
    }

    #[test]
    fn all_native_ids_match_interface_zero() {
        for model in MODELS {
            assert_eq!(match_model(&endpoint(model)), Some(model));
        }
        let mut wrong = endpoint(MODELS[0]);
        wrong.interface_number = 1;
        assert!(match_model(&wrong).is_none());
    }

    #[test]
    fn direct_reports_are_byte_exact() {
        let tx = DirectColorTransaction::new(&[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(
            &tx.reports()[0].as_bytes()[..10],
            &[0, 0x81, 1, 2, 3, 0x81, 4, 5, 6, 0]
        );
        assert_eq!(
            &tx.reports()[1].as_bytes()[..10],
            &[0, 0x04, 0xF2, 0, 0, 0, 0, 0, 0, 1]
        );
    }

    #[test]
    fn save_sequence_matches_native_one_frame_shape() {
        let tx = SaveColorTransaction::new(&[[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]]).unwrap();
        assert_eq!(tx.reports().len(), 8);
        assert_eq!(
            &tx.reports()[0].as_bytes()[..10],
            &[0, 4, 0x53, 0, 0, 0, 0, 0, 1, 0]
        );
        assert_eq!(tx.reports()[4].as_bytes()[1], 0x08);
        assert_eq!(
            &tx.reports()[4].as_bytes()[0x3C..],
            &[0x28, 1, 0, 0xAA, 0x55]
        );
    }

    #[test]
    fn metadata_preserves_two_led_microphone_shape() {
        let d = description(MODELS[0]);
        assert_eq!(d.zone_names, ["Microphone"]);
        assert_eq!(d.led_names, ["Top", "Bottom"]);
        assert_eq!(DIRECT_REFRESH_INTERVAL, Duration::from_millis(50));
    }
}
