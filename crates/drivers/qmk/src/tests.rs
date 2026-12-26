#![allow(clippy::wildcard_imports)]

use std::sync::Arc;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{HidEndpointInfo, OutputReport, OutputWriter, TimedInputReader};

use super::*;

#[derive(Debug, Eq, PartialEq)]
struct IoError;

impl std::fmt::Display for IoError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("fake qmk transport")
    }
}

impl std::error::Error for IoError {}

#[derive(Debug, Default)]
struct Io<const WRITE: usize, const READ: usize> {
    writes: Vec<[u8; WRITE]>,
    reads: Vec<[u8; READ]>,
    cursor: usize,
    timeouts: Vec<i32>,
}

impl<const WRITE: usize, const READ: usize> OutputWriter<WRITE> for Io<WRITE, READ> {
    type Error = IoError;

    fn write_output(&mut self, report: &OutputReport<WRITE>) -> Result<usize, Self::Error> {
        self.writes.push(*report.as_bytes());
        Ok(WRITE)
    }
}

impl<const WRITE: usize, const READ: usize> TimedInputReader<READ> for Io<WRITE, READ> {
    type Error = IoError;

    fn read_input_timeout(
        &mut self,
        report: &mut [u8; READ],
        timeout_ms: i32,
    ) -> Result<usize, Self::Error> {
        self.timeouts.push(timeout_ms);
        if let Some(next) = self.reads.get(self.cursor) {
            *report = *next;
            self.cursor += 1;
            return Ok(READ);
        }
        report.fill(0);
        Ok(0)
    }
}

fn endpoint(
    vendor_id: u16,
    product_id: u16,
    interface_number: i32,
    usage_page: u16,
    usage: u16,
) -> HidEndpointInfo {
    HidEndpointInfo::new(
        Arc::<[u8]>::from(b"qmk".as_slice()),
        vendor_id,
        product_id,
        interface_number,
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

fn golden_colors() -> [Rgb8; 5] {
    [
        Rgb8::new(255, 0, 0),
        Rgb8::new(0, 255, 0),
        Rgb8::new(255, 255, 255),
        Rgb8::new(1, 2, 3),
        Rgb8::new(128, 64, 32),
    ]
}

#[test]
fn static_detectors_follow_native_order() {
    assert_eq!(DETECTOR_COUNT, 260);
    assert_eq!(DETECTORS.len(), 260);
    assert_eq!(
        DETECTORS
            .iter()
            .filter(|detector| detector.kind == Kind::Keychron)
            .count(),
        258
    );
    assert_eq!(
        DETECTORS
            .iter()
            .filter(|detector| detector.kind == Kind::Vial)
            .count(),
        2
    );
    assert!(DETECTORS.iter().all(|detector| {
        matches!(detector.kind, Kind::Keychron | Kind::Vial)
            && detector.matcher.usage_page == Some(0xFF60)
            && detector.matcher.usage == Some(0x61)
    }));
    for detector in DETECTORS.iter().take(258) {
        assert_eq!(detector.kind, Kind::Keychron);
        assert_eq!(detector.matcher.vendor_id, KEYCHRON_VID);
        assert_eq!(detector.matcher.interface_number, Some(KEYCHRON_INTERFACE));
    }
    assert_eq!(DETECTORS[0].name, "Keychron C1 Pro");
    assert_eq!(DETECTORS[0].matcher.product_id, 0x0510);
    assert_eq!(DETECTORS[27].name, "Keychron K2 V3");
    assert_eq!(DETECTORS[27].matcher.product_id, 0x0D20);
    assert_eq!(DETECTORS[89].name, "Keychron Q0");
    assert_eq!(DETECTORS[89].matcher.product_id, 0x0130);
    assert_eq!(DETECTORS[257].name, "Keychron Z2-70 Ultra 8K");
    assert_eq!(DETECTORS[257].matcher.product_id, 0x0D20);
    assert_eq!(DETECTORS[258].name, "Raspberry Pi 500+");
    assert_eq!(DETECTORS[258].kind, Kind::Vial);
    assert_eq!(DETECTORS[258].matcher.vendor_id, RASPBERRY_PI_VID);
    assert_eq!(DETECTORS[258].matcher.product_id, RASPBERRY_PI_500_PLUS_PID);
    assert_eq!(DETECTORS[258].matcher.interface_number, None);
    assert_eq!(DETECTORS[259].name, "YMDK 84");
    assert_eq!(DETECTORS[259].matcher.vendor_id, YMDK_84_VID);
    assert_eq!(DETECTORS[259].matcher.product_id, YMDK_84_PID);
    let duplicated: Vec<_> = DETECTORS
        .iter()
        .filter(|detector| detector.matcher.product_id == 0x0D20)
        .map(|detector| detector.name)
        .collect();
    assert_eq!(duplicated, ["Keychron K2 V3", "Keychron Z2-70 Ultra 8K"]);
}

#[test]
fn matcher_positives_and_negatives() {
    keychron_matcher_rows();
    vial_identity_rows();
    settings_matcher_rows();
}

fn keychron_matcher_rows() {
    let positives = [
        (0x0510_u16, "Keychron C1 Pro"),
        (0x0106, "Keychron Q1 V2"),
        (0x0281, "Keychron K8 Pro"),
        (0x0962, "Keychron V6 Max"),
        (0x0CA0, "Keychron V10 Ultra 8K"),
    ];
    for (product_id, name) in positives {
        let matched = match_detector(&endpoint(
            KEYCHRON_VID,
            product_id,
            KEYCHRON_INTERFACE,
            KEYCHRON_USAGE_PAGE,
            KEYCHRON_USAGE,
        ))
        .unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!(matched.name, name);
        assert_eq!(matched.kind, Kind::Keychron);
    }
    let first_d20 = match_detector(&endpoint(
        KEYCHRON_VID,
        0x0D20,
        1,
        KEYCHRON_USAGE_PAGE,
        KEYCHRON_USAGE,
    ))
    .expect("duplicate pid");
    assert_eq!(first_d20.name, "Keychron K2 V3");

    assert!(
        match_detector(&endpoint(
            KEYCHRON_VID,
            0x0510,
            0,
            KEYCHRON_USAGE_PAGE,
            KEYCHRON_USAGE
        ))
        .is_none()
    );
    assert!(
        match_detector(&endpoint(
            KEYCHRON_VID,
            0x0510,
            1,
            KEYCHRON_USAGE_PAGE,
            0x0062
        ))
        .is_none()
    );
    assert!(match_detector(&endpoint(KEYCHRON_VID, 0x0510, 1, 0xFF61, KEYCHRON_USAGE)).is_none());
    assert!(
        match_detector(&endpoint(
            KEYCHRON_VID,
            0x0001,
            1,
            KEYCHRON_USAGE_PAGE,
            KEYCHRON_USAGE
        ))
        .is_none()
    );
}

fn vial_identity_rows() {
    for interface in [0, 2, 7] {
        let matched = match_detector(&endpoint(
            RASPBERRY_PI_VID,
            RASPBERRY_PI_500_PLUS_PID,
            interface,
            VIAL_USAGE_PAGE,
            VIAL_USAGE,
        ))
        .expect("raspberry pi");
        assert_eq!(matched.name, "Raspberry Pi 500+");
        assert_eq!(matched.kind, Kind::Vial);
    }
    let ymdk = match_detector(&endpoint(
        YMDK_84_VID,
        YMDK_84_PID,
        1,
        VIAL_USAGE_PAGE,
        VIAL_USAGE,
    ))
    .expect("ymdk");
    assert_eq!(ymdk.name, "YMDK 84");
    assert!(
        match_detector(&endpoint(
            RASPBERRY_PI_VID,
            RASPBERRY_PI_500_PLUS_PID,
            0,
            VIAL_USAGE_PAGE,
            0x0062
        ))
        .is_none()
    );
    assert!(match_detector(&endpoint(YMDK_84_VID, YMDK_84_PID, 0, 0xFF00, VIAL_USAGE)).is_none());
}

fn settings_matcher_rows() {
    let openrgb_devices = [(0x1234_u16, 0x5678_u16)];
    let openrgb = endpoint(
        0x1234,
        0x5678,
        OPENRGB_INTERFACE,
        OPENRGB_USAGE_PAGE,
        OPENRGB_USAGE,
    );
    assert!(match_detector(&openrgb).is_none());
    assert!(match_openrgb_settings(&openrgb, &openrgb_devices));
    assert!(!match_openrgb_settings(
        &endpoint(0x1234, 0x5678, 0, OPENRGB_USAGE_PAGE, OPENRGB_USAGE),
        &openrgb_devices
    ));
    assert!(!match_openrgb_settings(
        &endpoint(0x1234, 0x5678, 1, OPENRGB_USAGE_PAGE, 0x0062),
        &openrgb_devices
    ));

    let vial_devices = [(0x1111_u16, 0x2222_u16)];
    assert!(match_vial_settings(
        &endpoint(0x1111, 0x2222, 5, VIAL_USAGE_PAGE, VIAL_USAGE),
        &vial_devices
    ));
    assert!(!match_vial_settings(
        &endpoint(0x1111, 0x2222, 5, 0xFF61, VIAL_USAGE),
        &vial_devices
    ));
    assert!(match_detector(&endpoint(0x1111, 0x2222, 1, VIAL_USAGE_PAGE, VIAL_USAGE)).is_none());
}

#[test]
fn keychron_direct_packet_golden() {
    let colors = golden_colors();
    let first = keychron_direct_reports(&colors).expect("colors");
    assert_eq!(first.len(), 1);
    assert_prefix(
        &first[0],
        &[
            0x00,
            KC_KEYCHRON_RGB,
            KEYCHRON_RGB_PER_KEY_SET_COLOR,
            0x00,
            0x05,
            0x00,
            0xFF,
            0xFF,
            0x55,
            0xFF,
            0xFF,
            0x00,
            0x00,
            0xFF,
            0x95,
            0xA8,
            0x03,
            0x0E,
            0xBF,
            0x80,
        ],
    );

    let mut chunked = vec![Rgb8::new(255, 0, 0); 9];
    chunked.push(Rgb8::new(0, 0, 255));
    let chunked_reports = keychron_direct_reports(&chunked).expect("chunk");
    assert_eq!(chunked_reports.len(), 2);
    assert_eq!(chunked_reports[0].as_bytes()[3], 0);
    assert_eq!(chunked_reports[0].as_bytes()[4], 9);
    assert_prefix(
        &chunked_reports[1],
        &[
            0x00,
            KC_KEYCHRON_RGB,
            KEYCHRON_RGB_PER_KEY_SET_COLOR,
            0x09,
            0x01,
            0xAA,
            0xFF,
            0xFF,
        ],
    );

    let mut io = Io::<KEYCHRON_REPORT_LEN, KEYCHRON_READ_LEN>::default();
    apply_keychron_direct(&mut io, &colors).expect("apply");
    assert_eq!(io.writes.as_slice(), [*first[0].as_bytes()]);
    assert_eq!(io.timeouts, vec![KEYCHRON_READ_TIMEOUT_MS]);
}

#[test]
fn vial_direct_packet_golden() {
    let colors = golden_colors();
    let reports = vial_direct_reports(&colors).expect("colors");
    assert_eq!(reports.len(), 1);
    assert_prefix(
        &reports[0],
        &[
            0x00,
            CMD_LIGHTING_SET_VALUE,
            VIALRGB_DIRECT_FASTSET,
            0x00,
            0x00,
            0x05,
            0x00,
            0xFF,
            0xFF,
            0x55,
            0xFF,
            0xFF,
            0x00,
            0x00,
            0xFF,
            0x95,
            0xA8,
            0x03,
            0x0E,
            0xBF,
            0x80,
        ],
    );

    let mut chunked = vec![Rgb8::new(255, 0, 0); 9];
    chunked.push(Rgb8::new(0, 0, 255));
    let reports = vial_direct_reports(&chunked).expect("chunk");
    assert_eq!(reports[1].as_bytes()[3], 9);
    assert_eq!(reports[1].as_bytes()[4], 0);
    assert_eq!(reports[1].as_bytes()[5], 1);
    assert_eq!(&reports[1].as_bytes()[6..9], &[0xAA, 0xFF, 0xFF]);

    let mut io = Io::<VIAL_REPORT_LEN, VIAL_READ_LEN>::default();
    apply_vial_direct(&mut io, &colors).expect("apply");
    assert_eq!(io.writes.len(), 1);
    assert_eq!(io.timeouts, vec![VIAL_READ_TIMEOUT_MS]);
    assert_eq!(io.writes[0][1], CMD_LIGHTING_SET_VALUE);
    assert_eq!(io.writes[0][2], VIALRGB_DIRECT_FASTSET);
}

#[test]
fn openrgb_version_request_golden() {
    let mut expected = [0u8; OPENRGB_REPORT_LEN];
    expected[1] = GET_PROTOCOL_VERSION;
    assert_eq!(protocol_version_request().as_bytes(), &expected);
    assert_eq!(
        kind_for_protocol_version(PROTOCOL_VERSION_9),
        Some(Kind::OpenRgbRev9)
    );
    assert_eq!(
        kind_for_protocol_version(PROTOCOL_VERSION_B),
        Some(Kind::OpenRgbRevB)
    );
    assert_eq!(
        kind_for_protocol_version(PROTOCOL_VERSION_C),
        Some(Kind::OpenRgbRevB)
    );
    assert_eq!(
        kind_for_protocol_version(PROTOCOL_VERSION_D),
        Some(Kind::OpenRgbRevD)
    );
    assert_eq!(
        kind_for_protocol_version(PROTOCOL_VERSION_E),
        Some(Kind::OpenRgbRevE)
    );
    assert_eq!(kind_for_protocol_version(0), None);

    let mut io = Io::<OPENRGB_REPORT_LEN, OPENRGB_REPORT_LEN>::default();
    let mut response = [0u8; OPENRGB_REPORT_LEN];
    response[1] = PROTOCOL_VERSION_D;
    io.reads.push(response);
    let version = read_protocol_version(&mut io).expect("version");
    assert_eq!(version, PROTOCOL_VERSION_D);
    assert_eq!(kind_for_protocol_version(version), Some(Kind::OpenRgbRevD));
    assert_eq!(io.writes.as_slice(), [expected]);
    assert_eq!(io.timeouts, vec![OPENRGB_READ_TIMEOUT_MS]);

    let mut timed_out = Io::<OPENRGB_REPORT_LEN, OPENRGB_REPORT_LEN>::default();
    let error = read_protocol_version(&mut timed_out).expect_err("timeout");
    assert_eq!(error, VersionError::Timeout);
    assert_eq!(timed_out.writes.len(), VERSION_READ_ATTEMPTS);
    assert!(timed_out.writes.iter().all(|bytes| bytes == &expected));
}

#[test]
fn openrgb_direct_packets() {
    let colors = [Rgb8::new(255, 0, 0), Rgb8::new(0, 255, 0)];
    let rev9 = openrgb_rev9_direct_reports(&colors, REV9_MAX_LEDS_PER_UPDATE).expect("rev9");
    let rev_b = openrgb_rev_b_direct_reports(&colors, REVB_MAX_LEDS_PER_UPDATE).expect("rev b");
    assert_eq!(rev9, rev_b);
    assert_prefix(
        &rev9[0],
        &[
            0x00,
            DIRECT_MODE_SET_LEDS,
            0x00,
            0x02,
            0xFF,
            0x00,
            0x00,
            0x00,
            0xFF,
            0x00,
        ],
    );

    let values = [5_u8, 2];
    let rev_d =
        openrgb_rev_d_direct_reports(&colors, &values, REVD_MAX_LEDS_PER_UPDATE).expect("rev d");
    let rev_e =
        openrgb_rev_e_direct_reports(&colors, &values, REVE_MAX_LEDS_PER_UPDATE).expect("rev e");
    assert_eq!(rev_d, rev_e);
    assert_prefix(
        &rev_d[0],
        &[
            0x00,
            DIRECT_MODE_SET_LEDS,
            0x02,
            5,
            0xFF,
            0x00,
            0x00,
            2,
            0x00,
            0xFF,
            0x00,
        ],
    );

    let wide = vec![Rgb8::new(255, 0, 0); 21];
    let chunked = openrgb_rev9_direct_reports(&wide, REV9_MAX_LEDS_PER_UPDATE).expect("chunk");
    assert_eq!(chunked.len(), 2);
    assert_eq!(chunked[0].as_bytes()[2], 0);
    assert_eq!(chunked[0].as_bytes()[3], 20);
    assert_eq!(chunked[1].as_bytes()[2], 20);
    assert_eq!(chunked[1].as_bytes()[3], 1);

    let mut io = Io::<OPENRGB_REPORT_LEN, OPENRGB_REPORT_LEN>::default();
    apply_openrgb_rev9_direct(&mut io, &colors, REV9_MAX_LEDS_PER_UPDATE).expect("apply");
    assert_eq!(io.writes.as_slice(), [*rev9[0].as_bytes()]);
    assert!(io.timeouts.is_empty());
}

#[test]
fn invalid_color_count_does_not_write() {
    let mut keychron = Io::<KEYCHRON_REPORT_LEN, KEYCHRON_READ_LEN>::default();
    let error = apply_keychron_direct(&mut keychron, &[]).expect_err("empty");
    assert_eq!(error, DirectError::Report(ColorCountError::Empty));
    assert!(keychron.writes.is_empty());
    assert!(keychron.timeouts.is_empty());

    let too_many = vec![Rgb8::BLACK; 262];
    let error = apply_keychron_direct(&mut keychron, &too_many).expect_err("too many");
    assert!(matches!(
        error,
        DirectError::Report(ColorCountError::TooMany { len: 262, .. })
    ));
    assert!(keychron.writes.is_empty());

    let mut vial = Io::<VIAL_REPORT_LEN, VIAL_READ_LEN>::default();
    assert!(matches!(
        apply_vial_direct(&mut vial, &[]),
        Err(DirectError::Report(ColorCountError::Empty))
    ));
    assert!(vial.writes.is_empty());

    let mut openrgb = Io::<OPENRGB_REPORT_LEN, OPENRGB_REPORT_LEN>::default();
    assert!(matches!(
        apply_openrgb_rev9_direct(&mut openrgb, &[], REV9_MAX_LEDS_PER_UPDATE),
        Err(DirectError::Report(ColorCountError::Empty))
    ));
    assert!(matches!(
        apply_openrgb_rev_b_direct(&mut openrgb, &[Rgb8::BLACK], 0),
        Err(DirectError::Report(ColorCountError::LedsPerUpdate { .. }))
    ));
    assert!(matches!(
        apply_openrgb_rev_d_direct(&mut openrgb, &[Rgb8::BLACK], &[], REVD_MAX_LEDS_PER_UPDATE),
        Err(DirectError::Report(
            ColorCountError::MismatchedValues { .. }
        ))
    ));
    assert!(matches!(
        apply_openrgb_rev_e_direct(&mut openrgb, &[], &[], REVE_MAX_LEDS_PER_UPDATE),
        Err(DirectError::Report(ColorCountError::Empty))
    ));
    assert!(openrgb.writes.is_empty());
    assert!(openrgb.timeouts.is_empty());
}
