//! MSI Mystic Light motherboard HID family (native `MSIMotherboardController`).
//!
//! `ENABLE_UNTESTED_MYSTIC_LIGHT` is not defined, so those product ids are not
//! detectors. The probe does not read report `52` and does not send the 761-byte
//! confirmation. Direct reports leave the save byte at 0.

#![forbid(unsafe_code)]

pub mod detect;
pub mod protocol;

pub use detect::{
    DETECTORS, DUMMY_PIDS, Detector, MSI_USB_PID_COMMON, MSI_USB_VID, MSI_USB_VID_COMMON,
    UNTESTED_PIDS, USAGE_PAGE_X870, USAGE_X870, match_model, matches,
};
pub use protocol::{
    ApplyError, Direct185, Layout, REPORT_LEN_112, REPORT_LEN_761, ReportError, ResizableLeds,
    apply_direct_112, classify_feature_length, direct_report_112, direct_report_162,
    direct_report_185, direct_reports_761, probe_layout,
};

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use openrustygb_domain::Rgb8;
    use openrustygb_driver_api::{FeatureReader, FeatureWriter, HidEndpointInfo};

    use super::*;

    #[derive(Debug)]
    struct Fail;

    impl std::fmt::Display for Fail {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("feature transfer failed")
        }
    }

    impl std::error::Error for Fail {}

    struct LayoutReader {
        length: usize,
        report_id: u8,
    }

    impl FeatureReader<200> for LayoutReader {
        type Error = Fail;

        fn get_feature_report(&mut self, report: &mut [u8; 200]) -> Result<usize, Fail> {
            self.report_id = report[0];
            Ok(self.length)
        }
    }

    struct Writer112 {
        fail: bool,
        sent: usize,
    }

    impl FeatureWriter<REPORT_LEN_112> for Writer112 {
        type Error = Fail;

        fn send_feature_report(
            &mut self,
            _report: &openrustygb_driver_api::OutputReport<REPORT_LEN_112>,
        ) -> Result<(), Fail> {
            if self.fail {
                return Err(Fail);
            }
            self.sent += 1;
            Ok(())
        }
    }

    fn endpoint(vendor: u16, product: u16, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"hid"[..]),
            vendor,
            product,
            0,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    fn colors(count: usize) -> Vec<Rgb8> {
        (0..count)
            .map(|index| Rgb8::new(u8::try_from(index).unwrap_or(u8::MAX), 0x22, 0x33))
            .collect()
    }

    #[test]
    fn matcher_skips_untested_pids_and_classifies_lengths() {
        assert_eq!(DETECTORS.len(), 107);
        assert!(matches(&endpoint(MSI_USB_VID, 0x1720, 0x0001, 0x00)));
        assert!(!matches(&endpoint(MSI_USB_VID, 0x1720, 0xFF00, 0x01)));
        assert!(UNTESTED_PIDS.iter().all(|pid| !matches(&endpoint(
            MSI_USB_VID,
            *pid,
            0x0001,
            0x00
        ))));
        assert!(
            DUMMY_PIDS
                .iter()
                .all(|pid| !matches(&endpoint(MSI_USB_VID, *pid, 0x0001, 0x00)))
        );
        let common = match_model(&endpoint(
            MSI_USB_VID_COMMON,
            MSI_USB_PID_COMMON,
            0x0001,
            0x00,
        ));
        assert_eq!(common.map(|row| row.name), Some("MSI Mystic Light Common"));
        let x870 = match_model(&endpoint(
            MSI_USB_VID_COMMON,
            MSI_USB_PID_COMMON,
            USAGE_PAGE_X870,
            USAGE_X870,
        ));
        assert_eq!(x870.map(|row| row.name), Some("MSI Mystic Light X870"));
        assert_eq!(classify_feature_length(186), Layout::Len185);
        assert_eq!(classify_feature_length(163), Layout::Len162);
        assert_eq!(classify_feature_length(113), Layout::Len112);
        assert_eq!(classify_feature_length(184), Layout::Len761);
        let mut reader = LayoutReader {
            length: 112,
            report_id: 0,
        };
        assert_eq!(probe_layout(&mut reader).unwrap(), Layout::Len112);
        assert_eq!(reader.report_id, 0x52);
    }

    #[test]
    fn direct_112_keeps_second_color_zero_and_drops_the_last_onboard_led() {
        let report = direct_report_112(&colors(10)).unwrap();
        let bytes = report.as_bytes();
        assert_eq!(bytes[0], 0x52);
        assert_eq!(bytes[1], 1);
        assert_eq!(&bytes[2..5], &[0x00, 0x22, 0x33]);
        assert_eq!(&bytes[6..9], &[0, 0, 0]);
        assert_eq!(bytes[5], 40);
        assert_eq!(bytes[9], 0x80);
        assert_eq!(&bytes[42..45], &[0, 0, 0]);
        assert_eq!(&bytes[52..55], &[0x03, 0x22, 0x33]);
        assert_eq!(&bytes[102..105], &[0x08, 0x22, 0x33]);
        assert_eq!(bytes[111], 0);
        assert_eq!(
            direct_report_112(&colors(9)).unwrap_err(),
            ReportError::ColorCount {
                expected: 10,
                actual: 9
            }
        );
        let mut writer = Writer112 {
            fail: false,
            sent: 0,
        };
        assert!(matches!(
            apply_direct_112(&mut writer, &colors(1)),
            Err(ApplyError::Report(_))
        ));
        assert_eq!(writer.sent, 0);
        let mut failing = Writer112 {
            fail: true,
            sent: 0,
        };
        assert!(matches!(
            apply_direct_112(&mut failing, &colors(10)),
            Err(ApplyError::Transport(_))
        ));
        assert_eq!(failing.sent, 0);
    }

    #[test]
    fn reports_761_drop_indexes_past_the_byte_limit() {
        let mut palette = colors(81);
        palette[80] = Rgb8::new(0xAB, 0xCD, 0xEF);
        let reports = direct_reports_761([81, 0, 0, 0], &palette).unwrap();
        let bytes = reports.jaf.as_bytes();
        assert_eq!(&bytes[..4], &[0x51, 0x09, 0x08, 0x00]);
        assert_eq!(bytes[6], 240);
        assert_eq!(&bytes[7..10], &[0x00, 0x22, 0x33]);
        assert_eq!(&bytes[7 + 240..7 + 243], &[0, 0, 0]);
        assert_eq!(reports.jargb2.as_bytes()[3], 0x01);
        assert!(matches!(
            direct_reports_761([241, 0, 0, 0], &colors(241)),
            Err(ReportError::ZoneLength { max: 240, .. })
        ));
        assert!(matches!(
            direct_report_185(0xFFFF, ResizableLeds::ZERO, &[]),
            Err(ReportError::DirectDisabled { .. })
        ));
        let _ = direct_report_162(0, &[]);
    }
}
