use std::convert::Infallible;
use std::sync::Arc;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{HidEndpointInfo, OutputReport, OutputWriter};

use crate::{
    COMMAND_STREAM, COMMAND_WRITE, DEVICES, Device, INTERFACE, K55_PRO_XT_USAGE_PAGE, K55_RGB_PID,
    K55_RGB_PRO_XT_PID, K65_MINI_PID, K65_MINI_POSITIONS, K65_MINI_REPORT_LEN, K65_WRITE_COMMAND,
    K70_RGB_MK2_PID, K95_PLATINUM_PID, K95_PLATINUM_SE_PID, Kind, MATCHES, MM800_RGB_POLARIS_PID,
    PROPERTY_LIGHTING_CONTROL, PROPERTY_SPECIAL_FUNCTION, PROPERTY_SUBMIT_KBZONES_COLOR_24,
    PROPERTY_SUBMIT_KEYBOARD_COLOR_24, PROPERTY_SUBMIT_MOUSE_COLOR, REPORT_LEN, ST100_PID,
    USAGE_PAGE, VID, apply_direct, apply_k65_mini, direct_reports, k65_mini_direct_reports,
    match_model, matches,
};

fn endpoint_at(
    vendor: u16,
    product: u16,
    interface: i32,
    usage_page: u16,
    usage: u16,
) -> HidEndpointInfo {
    HidEndpointInfo::new(
        Arc::from(b"corsair-v1-test".as_slice()),
        vendor,
        product,
        interface,
        usage_page,
        usage,
        None,
        None,
        None,
    )
}

fn endpoint(product: u16, interface: i32, usage_page: u16) -> HidEndpointInfo {
    endpoint_at(VID, product, interface, usage_page, 0)
}

fn device(product: u16) -> Device {
    let info = match product {
        K65_MINI_PID => endpoint(product, INTERFACE, 0),
        K55_RGB_PRO_XT_PID => endpoint(product, INTERFACE, K55_PRO_XT_USAGE_PAGE),
        MM800_RGB_POLARIS_PID | ST100_PID => endpoint(product, 0, USAGE_PAGE),
        _ => endpoint(product, INTERFACE, USAGE_PAGE),
    };
    *match_model(&info).expect("test PID is registered")
}

struct Fake<const N: usize> {
    writes: Vec<[u8; N]>,
    short: Option<usize>,
}

impl<const N: usize> Fake<N> {
    fn quiet() -> Self {
        Self {
            writes: Vec::new(),
            short: None,
        }
    }
}

impl<const N: usize> OutputWriter<N> for Fake<N> {
    type Error = Infallible;

    fn write_output(&mut self, report: &OutputReport<N>) -> Result<usize, Self::Error> {
        self.writes.push(*report.as_bytes());
        Ok(self.short.unwrap_or(N))
    }
}

fn fill(count: usize, color: Rgb8) -> Vec<Rgb8> {
    vec![color; count]
}

fn prefix(bytes: &[u8], expected: &[u8]) -> bool {
    bytes.len() >= expected.len() && bytes[..expected.len()] == *expected
}

#[test]
fn matchers_cover_every_detector_and_reject_wrong_hid_fields() {
    assert_eq!(DEVICES.len(), 39);
    assert_eq!(MATCHES.len(), DEVICES.len());
    for (registered, matcher) in DEVICES.iter().zip(MATCHES) {
        assert_eq!(registered.matcher(), matcher);
        assert_eq!(matcher.vendor_id, VID);
        let info = HidEndpointInfo::new(
            Arc::from(b"ok".as_slice()),
            VID,
            registered.product_id,
            matcher.interface_number.unwrap_or(0),
            matcher.usage_page.unwrap_or(0),
            0,
            None,
            None,
            None,
        );
        assert_eq!(
            match_model(&info).map(|found| found.product_id),
            Some(registered.product_id)
        );
        let other_vendor = endpoint_at(
            0x1234,
            registered.product_id,
            info.interface_number,
            info.usage_page,
            0,
        );
        assert!(!matches(&other_vendor));
        let other_product = endpoint_at(VID, 0x0001, info.interface_number, info.usage_page, 0);
        assert!(!matches(&other_product));
    }
    let k70 = endpoint(K70_RGB_MK2_PID, INTERFACE, USAGE_PAGE);
    assert_eq!(
        match_model(&k70).map(|found| found.name),
        Some("Corsair K70 RGB MK.2")
    );
    let k70_wrong_iface = endpoint(K70_RGB_MK2_PID, 0, USAGE_PAGE);
    assert!(!matches(&k70_wrong_iface));
    let k70_wrong_page = endpoint(K70_RGB_MK2_PID, INTERFACE, 0xFF42);
    assert!(!matches(&k70_wrong_page));
    let mm800_any_iface = endpoint(MM800_RGB_POLARIS_PID, 7, USAGE_PAGE);
    assert!(matches(&mm800_any_iface));
    let k65_mini_any_page = endpoint(K65_MINI_PID, INTERFACE, 0x1234);
    assert!(match_model(&endpoint(K65_MINI_PID, INTERFACE, 0xFF42)).is_none());
    assert_eq!(
        match_model(&k65_mini_any_page).map(|found| found.kind),
        Some(Kind::K65Mini)
    );
    let k55_xt = endpoint(K55_RGB_PRO_XT_PID, INTERFACE, K55_PRO_XT_USAGE_PAGE);
    assert_eq!(
        match_model(&k55_xt).map(|found| found.kind),
        Some(Kind::K55ProXt)
    );
    let k55_xt_wrong_page = endpoint(K55_RGB_PRO_XT_PID, INTERFACE, USAGE_PAGE);
    assert!(!matches(&k55_xt_wrong_page));
}

#[test]
fn firmware_pid_layout_matches_native_switch() {
    assert!(matches!(
        device(K55_RGB_PID).kind,
        Kind::Keyboard(crate::KeyboardLayout::K55)
    ));
    assert!(matches!(
        device(K95_PLATINUM_PID).kind,
        Kind::Keyboard(crate::KeyboardLayout::K95Plat)
    ));
    assert!(matches!(
        device(K95_PLATINUM_SE_PID).kind,
        Kind::Keyboard(crate::KeyboardLayout::Normal)
    ));
    assert!(matches!(
        device(K70_RGB_MK2_PID).kind,
        Kind::Keyboard(crate::KeyboardLayout::K70Mk2)
    ));
    assert_eq!(device(K55_RGB_PID).led_count(), 3);
    assert_eq!(device(K95_PLATINUM_PID).led_count(), 139);
    assert_eq!(device(K70_RGB_MK2_PID).led_count(), 116);
    assert_eq!(device(K95_PLATINUM_SE_PID).led_count(), 113);
    assert_eq!(device(MM800_RGB_POLARIS_PID).led_count(), 15);
    assert_eq!(device(ST100_PID).led_count(), 9);
    assert_eq!(device(K65_MINI_PID).led_count(), 64);
    assert_eq!(device(K55_RGB_PRO_XT_PID).led_count(), 111);
}

#[test]
fn k55_direct_sends_init_then_three_zone_packet() {
    let model = device(K55_RGB_PID);
    let colors = [
        Rgb8::new(0x11, 0x22, 0x33),
        Rgb8::new(0x44, 0x55, 0x66),
        Rgb8::new(0x77, 0x88, 0x99),
    ];
    let reports = direct_reports(model, &colors).expect("3 K55 colours");
    assert_eq!(reports.len(), 8);
    assert!(prefix(
        reports[0].as_bytes(),
        &[0, COMMAND_WRITE, PROPERTY_SPECIAL_FUNCTION, 0x02]
    ));
    assert!(prefix(
        reports[1].as_bytes(),
        &[0, COMMAND_WRITE, PROPERTY_LIGHTING_CONTROL, 0x02, 0, 0x03]
    ));
    let last = reports[7].as_bytes();
    assert_eq!(last[1], COMMAND_WRITE);
    assert_eq!(last[2], PROPERTY_SUBMIT_KBZONES_COLOR_24);
    assert_eq!(
        &last[5..14],
        &[0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99]
    );
}

#[test]
fn keyboard_full_streams_red_green_blue_planes() {
    let model = device(K70_RGB_MK2_PID);
    let mut colors = fill(116, Rgb8::BLACK);
    colors[0] = Rgb8::new(0xAA, 0xBB, 0xCC);
    let reports = direct_reports(model, &colors).expect("116 MK2 colours");
    assert_eq!(reports.len(), 1 + 1 + 5 + 12);
    let color_start = 7;
    let red1 = reports[color_start].as_bytes();
    assert_eq!(red1[1], COMMAND_STREAM);
    assert_eq!(red1[2], 1);
    assert_eq!(red1[3], 60);
    assert_eq!(red1[5], 0xAA);
    let submit_red = reports[color_start + 3].as_bytes();
    assert_eq!(
        &submit_red[1..6],
        &[COMMAND_WRITE, PROPERTY_SUBMIT_KEYBOARD_COLOR_24, 1, 3, 1]
    );
    let green1 = reports[color_start + 4].as_bytes();
    assert_eq!(green1[5], 0xBB);
    let blue1 = reports[color_start + 8].as_bytes();
    assert_eq!(blue1[5], 0xCC);
    let submit_blue = reports[color_start + 11].as_bytes();
    assert_eq!(submit_blue[3], 3);
    assert_eq!(submit_blue[5], 2);
}

#[test]
fn mouse_packet_is_zone_index_then_rgb() {
    let model = device(crate::GLAIVE_RGB_PID);
    let mut colors = fill(15, Rgb8::BLACK);
    colors[2] = Rgb8::new(0x01, 0x02, 0x03);
    let reports = direct_reports(model, &colors).expect("15 mouse colours");
    let last = reports.last().expect("mouse colour packet").as_bytes();
    assert_eq!(last[1], COMMAND_WRITE);
    assert_eq!(last[2], PROPERTY_SUBMIT_MOUSE_COLOR);
    assert_eq!(last[3], 15);
    assert_eq!(&last[13..17], &[2, 0x01, 0x02, 0x03]);
}

#[test]
fn st100_remaps_logo_to_last_and_uses_mousemat_triples() {
    let model = device(ST100_PID);
    let mut colors = fill(9, Rgb8::BLACK);
    colors[8] = Rgb8::new(0xDE, 0xAD, 0x00);
    let reports = direct_reports(model, &colors).expect("9 ST100 colours");
    let last = reports.last().expect("stand colour packet").as_bytes();
    assert_eq!(last[2], PROPERTY_SUBMIT_MOUSE_COLOR);
    assert_eq!(last[3], 9);
    assert_eq!(&last[17..20], &[0xDE, 0xAD, 0x00]);
}

#[test]
fn k55_pro_xt_direct_pads_overread_with_zeros() {
    let model = device(K55_RGB_PRO_XT_PID);
    let mut colors = fill(111, Rgb8::BLACK);
    colors[0] = Rgb8::new(0x11, 0x00, 0x00);
    let reports = direct_reports(model, &colors).expect("111 XT colours");
    assert_eq!(reports.len(), 10);
    let first = reports[3].as_bytes();
    assert_eq!(first[1], K65_WRITE_COMMAND);
    assert_eq!(first[2], 0x06);
    assert_eq!(first[4], 0x9B);
    assert_eq!(first[5], 0x01);
    let third = reports[5].as_bytes();
    assert_eq!(third[2], 0x07);
    assert_eq!(third[4 + (127 - 114)], 0x11);
    let last = reports[9].as_bytes();
    assert_eq!(last[1], K65_WRITE_COMMAND);
    assert_eq!(last[2], 0x07);
    let tail = &last[4 + (61 - 8)..];
    assert!(
        tail.iter().all(|byte| *byte == 0),
        "over-read bytes are zeros"
    );
}

#[test]
fn k65_mini_scatters_rgb_at_native_positions() {
    let mut colors = fill(64, Rgb8::BLACK);
    colors[0] = Rgb8::new(0x10, 0x20, 0x30);
    let reports = k65_mini_direct_reports(&colors).expect("64 mini colours");
    assert_eq!(reports.len(), 4);
    let color = reports[3].as_bytes();
    assert_eq!(color[1], K65_WRITE_COMMAND);
    assert_eq!(color[2], 0x06);
    assert_eq!(color[3], 0x01);
    assert_eq!(color[4], 0x73);
    assert_eq!(color[5], 0x01);
    assert_eq!(color[8], 0x12);
    let base = 0x0A + usize::from(K65_MINI_POSITIONS[0]) * 3;
    assert_eq!(&color[base..base + 3], &[0x10, 0x20, 0x30]);
}

#[test]
fn wrong_color_count_rejects_before_write() {
    let mut fake = Fake::<REPORT_LEN>::quiet();
    let err = apply_direct(&mut fake, device(K55_RGB_PID), &[Rgb8::BLACK]).expect_err("count");
    assert_eq!(fake.writes.len(), 0);
    match err {
        crate::WriteError::Report(crate::ReportError::ColorCount { expected, actual }) => {
            assert_eq!(expected, 3);
            assert_eq!(actual, 1);
        }
        other => panic!("unexpected {other:?}"),
    }
    let mut mini = Fake::<K65_MINI_REPORT_LEN>::quiet();
    let err = apply_k65_mini(&mut mini, &[]).expect_err("mini count");
    assert_eq!(mini.writes.len(), 0);
    assert!(matches!(
        err,
        crate::WriteError::Report(crate::ReportError::ColorCount {
            expected: 64,
            actual: 0
        })
    ));
}

#[test]
fn apply_direct_writes_every_built_report() {
    let mut fake = Fake::<REPORT_LEN>::quiet();
    let colors = fill(15, Rgb8::new(1, 2, 3));
    apply_direct(&mut fake, device(crate::M65_PID), &colors).expect("mouse apply");
    assert_eq!(fake.writes.len(), 3);
    assert_eq!(fake.writes[2][3], 15);
}

#[test]
fn apply_k65_mini_writes_init_and_color() {
    let mut fake = Fake::<K65_MINI_REPORT_LEN>::quiet();
    apply_k65_mini(&mut fake, &fill(64, Rgb8::new(9, 8, 7))).expect("mini apply");
    assert_eq!(fake.writes.len(), 4);
    assert_eq!(fake.writes[0][1], K65_WRITE_COMMAND);
    assert_eq!(fake.writes[3][4], 0x73);
}
