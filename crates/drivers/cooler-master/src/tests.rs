use std::fmt;
use std::sync::Arc;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{HidEndpointInfo, OutputReport, OutputWriter};

use crate::{
    ARGB_PORT_MAX_LEDS, DETECTOR_COUNT, DETECTORS, DirectRequest, GD160_LED_COUNT,
    GEN2_CHANNEL_MAX_LEDS, GPU_DIRECT_BRIGHTNESS, KEYBOARD_V1_LED_COUNT, KEYBOARD_V2_LED_COUNT,
    MONITOR_LED_COUNT, PID_ARGB_GEN2_A1, PID_GPU_6000, PID_GPU_6900, PID_KEYBOARD_CK530,
    PID_KEYBOARD_CK550_V2, PID_KEYBOARD_CK552, PID_KEYBOARD_MK730, PID_KEYBOARD_MK750,
    PID_KEYBOARD_MK850, PID_KEYBOARD_PRO_S, PID_KEYBOARD_SK620_B, PID_KEYBOARD_SK622_W,
    PID_KEYBOARD_SK630, PID_KEYBOARD_SK652, PID_MM530, PID_MM531, PID_MM712, PID_MM720,
    PID_MP750_XL, REPORT_LEN, RGB_LED_COUNT, SMALL_ARGB_MAX_LEDS, USAGE_PAGE_FF00, VID, apply_argb,
    apply_argb_gen2_a1, apply_direct, apply_gd160, apply_gpu, apply_keyboard_v1, apply_keyboard_v2,
    apply_monitor, apply_mouse, apply_mouse_711, apply_mouse_712, apply_mousemat, apply_rgb,
    apply_small_argb, argb_enter_direct_report, argb_reports, gen2_direct_mode_report,
    gpu_direct_reports, keyboard_v1_reports, keyboard_v2_reports, match_detector, mouse_reports,
    mousemat_reports, rgb_reports, small_argb_reports,
};

#[derive(Debug)]
struct IoError;

impl fmt::Display for IoError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("fake hid failure")
    }
}

impl std::error::Error for IoError {}

#[derive(Default)]
struct Recorder {
    reports: Vec<[u8; REPORT_LEN]>,
}

impl OutputWriter<REPORT_LEN> for Recorder {
    type Error = IoError;

    fn write_output(&mut self, report: &OutputReport<REPORT_LEN>) -> Result<usize, Self::Error> {
        self.reports.push(*report.as_bytes());
        Ok(REPORT_LEN)
    }
}

struct Refuse;

impl OutputWriter<REPORT_LEN> for Refuse {
    type Error = IoError;

    fn write_output(&mut self, _report: &OutputReport<REPORT_LEN>) -> Result<usize, Self::Error> {
        Err(IoError)
    }
}

fn endpoint(
    product_id: u16,
    interface_number: i32,
    usage_page: u16,
    usage: u16,
) -> HidEndpointInfo {
    HidEndpointInfo::new(
        Arc::<[u8]>::from(&b"cooler-master"[..]),
        VID,
        product_id,
        interface_number,
        usage_page,
        usage,
        None,
        None,
        None,
    )
}

fn ramp(count: usize) -> Vec<Rgb8> {
    (0..count)
        .map(|index| {
            let byte = u8::try_from(index % 200).unwrap_or(0);
            Rgb8::new(byte, byte.wrapping_add(1), 0x5A)
        })
        .collect()
}

fn padded(prefix: &[u8]) -> [u8; REPORT_LEN] {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[..prefix.len()].copy_from_slice(prefix);
    bytes
}

#[test]
fn detectors_match_native_rows_and_reject_mm531() {
    assert_eq!(DETECTOR_COUNT, 37);
    assert_eq!(DETECTORS.len(), 37);
    for (index, detector) in DETECTORS.iter().enumerate() {
        let interface = detector.matcher.interface_number.unwrap_or(9);
        let usage_page = detector.matcher.usage_page.unwrap_or(0);
        let usage = detector.matcher.usage.unwrap_or(0);
        let matched = match_detector(&endpoint(
            detector.matcher.product_id,
            interface,
            usage_page,
            usage,
        ))
        .unwrap_or_else(|| panic!("missing {}", detector.name));
        assert_eq!(matched.name, detector.name);
        assert_eq!(matched.kind, detector.kind);
        assert_eq!(detector.kind.report_len(), REPORT_LEN);
        assert!(
            DETECTORS[index + 1..]
                .iter()
                .all(|other| !other.matcher.matches(&endpoint(
                    detector.matcher.product_id,
                    interface,
                    usage_page,
                    usage,
                )))
        );
    }

    assert!(
        match_detector(&endpoint(PID_MM531, 1, USAGE_PAGE_FF00, 1)).is_none(),
        "commented MM531 must not match"
    );
    assert!(match_detector(&endpoint(PID_KEYBOARD_PRO_S, 1, USAGE_PAGE_FF00, 2)).is_none());
    assert!(match_detector(&endpoint(PID_KEYBOARD_PRO_S, 0, USAGE_PAGE_FF00, 1)).is_none());
    assert!(match_detector(&endpoint(PID_KEYBOARD_PRO_S, 1, 0xFF01, 1)).is_none());
    assert!(match_detector(&endpoint(PID_MM712, 1, 0xFF0A, 2)).is_none());
    assert!(match_detector(&endpoint(PID_MM712, 3, USAGE_PAGE_FF00, 1)).is_none());
    assert!(match_detector(&endpoint(PID_ARGB_GEN2_A1, 1, USAGE_PAGE_FF00, 1)).is_none());
    assert!(match_detector(&endpoint(PID_MP750_XL, 4, USAGE_PAGE_FF00, 2)).is_none());
    assert!(match_detector(&endpoint(PID_GPU_6000, 0, USAGE_PAGE_FF00, 1)).is_none());

    let gpu = endpoint(PID_GPU_6900, 1, 0xABCD, 9);
    assert_eq!(
        match_detector(&gpu).map(|detector| detector.name),
        Some("Cooler Master Radeon RX 6900 GPU")
    );
    let mat = endpoint(PID_MP750_XL, 7, USAGE_PAGE_FF00, 1);
    assert_eq!(
        match_detector(&mat).map(|detector| detector.name),
        Some("Cooler Master MP750 XL")
    );
}

#[test]
fn keyboard_v1_golden_and_rejects_short_maps() {
    let colors = ramp(KEYBOARD_V1_LED_COUNT);
    let reports = keyboard_v1_reports(&colors).expect("v1");
    assert_eq!(reports.len(), 9);
    assert_eq!(reports[0].as_bytes(), &padded(&[0x00, 0x41, 0x02]));
    assert_eq!(reports[1].as_bytes()[1], 0xC0);
    assert_eq!(reports[1].as_bytes()[2], 0x02);
    assert_eq!(reports[1].as_bytes()[3], 0x00);
    assert_eq!(reports[1].as_bytes()[5], colors[0].r);
    assert_eq!(reports[1].as_bytes()[6], colors[0].g);
    assert_eq!(reports[1].as_bytes()[7], colors[0].b);
    assert_eq!(reports[8].as_bytes()[3], 14);
    assert_eq!(
        &reports[8].as_bytes()[5..8],
        &[colors[112].r, colors[112].g, colors[112].b]
    );

    let mut writer = Recorder::default();
    apply_keyboard_v1(&mut writer, &colors).expect("apply");
    assert_eq!(writer.reports.len(), 9);

    let mut refuse = Refuse;
    let error = apply_keyboard_v1(&mut refuse, &ramp(KEYBOARD_V1_LED_COUNT - 1));
    assert!(error.is_err());
}

#[test]
fn keyboard_v2_preamble_depends_on_pid() {
    let colors = ramp(KEYBOARD_V2_LED_COUNT);
    let mk750 = keyboard_v2_reports(PID_KEYBOARD_MK750, &colors).expect("mk750");
    assert_eq!(mk750[0].as_bytes(), &padded(&[0x00, 0x41, 0x05]));
    assert_eq!(
        &mk750[1].as_bytes()[..16],
        &[
            0x00, 0x56, 0x81, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x0A, 0x00, 0x00, 0x00, 0xBB,
            0xBB, 0xBB
        ]
    );
    assert_eq!(mk750[2].as_bytes()[1], 0x56);
    assert_eq!(mk750[2].as_bytes()[2], 0x83);
    assert_eq!(mk750[2].as_bytes()[12], 0xC1);
    assert_eq!(mk750[2].as_bytes()[25], colors[0].r);
    assert_eq!(
        mk750.last().expect("apply").as_bytes(),
        &padded(&[0x00, 0x51, 0x28, 0x00, 0x00, 0xFF])
    );
    assert_eq!(
        keyboard_v2_reports(PID_KEYBOARD_MK850, &colors)
            .expect("mk850")
            .len(),
        mk750.len()
    );

    let sk620 = keyboard_v2_reports(PID_KEYBOARD_SK620_B, &colors).expect("sk620");
    assert_eq!(sk620[1].as_bytes()[9], 0x09);
    assert_eq!(sk620[1].as_bytes()[16], 0xBB);

    let sk622 = keyboard_v2_reports(PID_KEYBOARD_SK622_W, &colors).expect("sk622");
    assert_eq!(sk622[1].as_bytes(), &padded(&[0x00, 0x12]));
    assert_eq!(sk622.len(), 1 + 7 + 10 + 1);

    let sk630 = keyboard_v2_reports(PID_KEYBOARD_SK630, &colors).expect("sk630");
    assert_eq!(
        sk630[1].as_bytes(),
        &padded(&[0x00, 0x51, 0x00, 0x00, 0x00, 0x0C])
    );

    let sk652 = keyboard_v2_reports(PID_KEYBOARD_SK652, &colors).expect("sk652");
    assert_eq!(sk652[1].as_bytes(), &padded(&[0x00, 0x12]));
    assert_eq!(sk652[7].as_bytes()[9], 0x0C);

    let ck530 = keyboard_v2_reports(PID_KEYBOARD_CK530, &colors).expect("ck530");
    let mk730 = keyboard_v2_reports(PID_KEYBOARD_MK730, &colors).expect("mk730");
    assert_eq!(ck530[1].as_bytes(), mk730[1].as_bytes());
    assert_eq!(ck530[2].as_bytes()[9], 0x0A);

    let ck550 = keyboard_v2_reports(PID_KEYBOARD_CK550_V2, &colors).expect("ck550");
    assert_eq!(ck550[2].as_bytes()[9], 0x09);

    let ck552 = keyboard_v2_reports(PID_KEYBOARD_CK552, &colors).expect("ck552");
    assert_eq!(ck552[1].as_bytes(), &padded(&[0x00, 0x41, 0x80]));
    assert_eq!(ck552[2].as_bytes()[9], 0x01);

    let mut refuse = Refuse;
    assert!(apply_keyboard_v2(&mut refuse, PID_KEYBOARD_MK750, &[]).is_err());
}

#[test]
fn argb_small_and_gen2_packet_goldens() {
    let led = Rgb8::new(1, 2, 3);
    let reports = argb_reports([&[led], &[], &[], &[]], Rgb8::new(4, 5, 6)).expect("argb");
    assert_eq!(
        reports[0].as_bytes(),
        &padded(&[0x00, 0x80, 0x07, 0x00, 0x01, 1, 2, 3])
    );
    assert_eq!(reports[1].as_bytes(), &padded(&[0x00, 0x80, 0x01, 0x03]));
    assert_eq!(
        reports[2].as_bytes(),
        &padded(&[0x00, 0x80, 0x04, 0x05, 0x10, 0x00, 0xFF, 4, 5, 6])
    );
    assert_eq!(
        argb_enter_direct_report().as_bytes(),
        &padded(&[0x00, 0x80, 0x01, 0x01, 0x02])
    );

    let mut wide = vec![led; ARGB_PORT_MAX_LEDS + 1];
    wide[0] = led;
    let mut refuse = Refuse;
    assert!(apply_argb(&mut refuse, [&wide, &[], &[], &[]], led).is_err());

    let small = small_argb_reports(&[Rgb8::new(9, 8, 7)]).expect("small");
    assert_eq!(
        small[0].as_bytes(),
        &padded(&[0x00, 0x80, 0x10, 0x02, 0xFF, 0x01, 9, 8, 7])
    );
    assert!(apply_small_argb(&mut refuse, &[]).is_err());
    assert!(apply_small_argb(&mut refuse, &[led; SMALL_ARGB_MAX_LEDS + 1]).is_err());

    let one = [led];
    let gen2 = crate::argb_gen2_a1_reports([&one, &[], &[]]).expect("gen2");
    assert_eq!(
        gen2[0].as_bytes(),
        &padded(&[0x00, 0x80, 0x08, 0x02, 0x01, 0x00, 1, 2, 3])
    );
    assert_eq!(
        &gen2_direct_mode_report().as_bytes()[..12],
        &[
            0x00, 0x80, 0x03, 0x02, 0xFF, 0xFF, 0xC0, 0x02, 0xFF, 0xFF, 0xFF, 0xFF
        ][..]
    );

    let mut twenty = Vec::new();
    for index in 0..20_u8 {
        twenty.push(Rgb8::new(index, 0x10, 0x20));
    }
    let streamed = crate::argb_gen2_a1_reports([&twenty, &[], &[]]).expect("stream");
    assert_eq!(streamed.len(), 2);
    assert_eq!(streamed[0].as_bytes()[1], 0x00);
    assert_eq!(streamed[1].as_bytes()[1], 0x81);
    assert_eq!(streamed[1].as_bytes()[6], 0x20);
    assert_eq!(streamed[1].as_bytes()[7], streamed[0].as_bytes()[7]);
    let too_many = vec![led; GEN2_CHANNEL_MAX_LEDS + 1];
    assert!(apply_argb_gen2_a1(&mut refuse, [&too_many, &[], &[]]).is_err());
}

#[test]
fn rgb_mouse_mat_and_gpu_goldens() {
    let colors = [
        Rgb8::new(1, 0, 0),
        Rgb8::new(0, 2, 0),
        Rgb8::new(0, 0, 3),
        Rgb8::new(4, 5, 6),
    ];
    let reports = rgb_reports(&colors).expect("rgb");
    assert_eq!(reports.len(), 8);
    assert_eq!(reports[0].as_bytes(), &padded(&[0x00, 0x41, 0x80]));
    assert_eq!(reports[1].as_bytes(), &padded(&[0x00, 0x51, 0x30]));
    assert_eq!(
        &reports[2].as_bytes()[..17],
        &[
            0x00, 0x51, 0xA8, 0x00, 0x00, 1, 0, 0, 0, 2, 0, 0, 0, 3, 4, 5, 6
        ]
    );
    assert_eq!(
        reports[3].as_bytes(),
        &padded(&[0x00, 0x51, 0x28, 0x00, 0x00, 0x04])
    );
    assert_eq!(reports[5].as_bytes()[2], 0x2C);
    assert_eq!(reports[5].as_bytes()[5], 0x04);
    assert_eq!(reports[5].as_bytes()[11], 1);
    assert_eq!(reports[5].as_bytes()[17], 0xFF);
    assert_eq!(reports[5].as_bytes()[64], 0xFF);
    assert_eq!(reports[6].as_bytes(), &padded(&[0x00, 0x50, 0x55]));
    assert_eq!(reports[7].as_bytes(), &padded(&[0x00, 0x41, 0x00]));

    let mut refuse = Refuse;
    assert!(apply_rgb(&mut refuse, &colors[..3]).is_err());

    let mm530 = mouse_reports(
        PID_MM530,
        &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6), Rgb8::new(7, 8, 9)],
    )
    .expect("530");
    assert_eq!(
        &mm530[0].as_bytes()[..14],
        &[0x00, 0x51, 0xA8, 0x00, 0x00, 4, 5, 6, 7, 8, 9, 1, 2, 3]
    );
    let mm720 = mouse_reports(PID_MM720, &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]).expect("720");
    assert_eq!(
        &mm720[0].as_bytes()[..14],
        &[0x00, 0x51, 0xA8, 0x00, 0x00, 1, 2, 3, 4, 5, 6, 0, 0, 0]
    );
    assert!(apply_mouse(&mut refuse, PID_MM531, &ramp(3)).is_err());
    assert!(apply_mouse(&mut refuse, PID_MM530, &ramp(2)).is_err());

    let mm711 = crate::mouse_711_reports(&[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]).expect("711");
    assert_eq!(
        &mm711[0].as_bytes()[..11],
        &[0x00, 0x51, 0xA8, 0x00, 0x00, 1, 2, 3, 4, 5, 6]
    );
    assert!(apply_mouse_711(&mut refuse, &[Rgb8::new(1, 2, 3)]).is_err());

    let mm712 = crate::mouse_712_reports(&[Rgb8::new(9, 8, 7)]).expect("712");
    assert_eq!(mm712[0].as_bytes(), &padded(&[0x00, 0x5A, 0x81, 0x02]));
    assert_eq!(
        mm712[1].as_bytes(),
        &padded(&[0x00, 0x5A, 0x81, 0x03, 9, 8, 7])
    );
    assert!(apply_mouse_712(&mut refuse, &[]).is_err());

    let mat = mousemat_reports(&[Rgb8::new(10, 20, 30)]).expect("mat");
    assert_eq!(
        mat[0].as_bytes(),
        &padded(&[0x00, 0x01, 0x04, 10, 20, 30, 0x80])
    );
    assert!(apply_mousemat(&mut refuse, &[]).is_err());

    let gpu = gpu_direct_reports(false, &[Rgb8::new(9, 8, 7)], GPU_DIRECT_BRIGHTNESS).expect("gpu");
    assert_eq!(gpu.len(), 4);
    assert_eq!(gpu[0].as_bytes(), &padded(&[0x00, 0x41, 0x80]));
    assert_eq!(gpu[1].as_bytes()[0], 0x00);
    assert_eq!(gpu[1].as_bytes()[5], 0x00);
    assert_eq!(gpu[1].as_bytes()[6], 0xFF);
    assert_eq!(gpu[1].as_bytes()[11], 9);
    assert_eq!(gpu[1].as_bytes()[14], 0x00);
    assert_eq!(gpu[1].as_bytes()[17], 0xFF);
    assert_eq!(gpu[1].as_bytes()[64], 0xFF);
    assert_eq!(
        &gpu[2].as_bytes()[..11],
        &[
            0x00, 0x51, 0xA0, 0x01, 0x00, 0x00, 0x03, 0x00, 0x00, 0x05, 0x06
        ]
    );
    assert_eq!(
        gpu[3].as_bytes(),
        &padded(&[0x00, 0x51, 0x28, 0x00, 0x00, 0xE0])
    );
    let xt = gpu_direct_reports(true, &[Rgb8::new(9, 8, 7)], GPU_DIRECT_BRIGHTNESS).expect("6900");
    assert_eq!(xt.len(), 5);
    assert_eq!(
        &xt[1].as_bytes()[..11],
        &[0x00, 0x51, 0x9C, 0x01, 0x00, 9, 8, 7, 0, 0, 0]
    );
    assert!(apply_gpu(&mut refuse, false, &[], GPU_DIRECT_BRIGHTNESS).is_err());
}

#[test]
fn monitor_and_desk_frames_reject_wrong_counts() {
    let monitor = crate::monitor_reports(&ramp(MONITOR_LED_COUNT)).expect("monitor");
    assert_eq!(monitor.len(), 8);
    assert_eq!(
        &monitor[0].as_bytes()[..7],
        &[0x00, 0x80, 0x07, 0x02, 0x02, 0x00, 0x01]
    );
    assert_eq!(monitor[1].as_bytes()[1], 0x00);
    assert_eq!(monitor[1].as_bytes()[2], 0x07);
    assert_eq!(monitor[1].as_bytes()[6], 0x80);
    assert_eq!(monitor[1].as_bytes()[7], 0);
    assert_eq!(monitor[7].as_bytes()[1], 0x86);

    let desk = crate::gd160_reports(&ramp(GD160_LED_COUNT)).expect("desk");
    assert_eq!(desk.len(), 16);
    assert_eq!(desk[0].as_bytes()[4], 0x01);
    assert_eq!(desk[1].as_bytes()[4], 0x02);
    assert_eq!(desk[0].as_bytes()[6], 0x01);
    assert_eq!(desk[2].as_bytes()[2], 0x07);
    assert_eq!(desk[2].as_bytes()[4], 0x01);
    assert_eq!(desk[2].as_bytes()[5], 0x01);
    assert_eq!(desk[2].as_bytes()[6], 0xFF);
    assert_eq!(desk[9].as_bytes()[4], 0x02);
    assert_eq!(desk[15].as_bytes()[1], 0x86);

    let mut refuse = Refuse;
    assert!(apply_monitor(&mut refuse, &ramp(MONITOR_LED_COUNT - 1)).is_err());
    assert!(apply_gd160(&mut refuse, &ramp(GD160_LED_COUNT - 1)).is_err());
}

#[test]
fn apply_direct_dispatches_on_kind() {
    let colors = ramp(RGB_LED_COUNT);
    let request = DirectRequest::Rgb(&colors);
    assert_eq!(request.kind(), crate::Kind::Rgb);
    let mut writer = Recorder::default();
    apply_direct(&mut writer, &request).expect("dispatch");
    assert_eq!(
        writer.reports.len(),
        rgb_reports(&colors).expect("rgb").len()
    );

    let request = DirectRequest::Mouse711(&[Rgb8::new(1, 2, 3)]);
    let mut refuse = Refuse;
    assert!(apply_direct(&mut refuse, &request).is_err());
    assert_eq!(request.kind(), crate::Kind::Mouse711);
}
