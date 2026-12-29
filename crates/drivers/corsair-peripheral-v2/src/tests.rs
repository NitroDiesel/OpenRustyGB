use std::collections::VecDeque;
use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;

use openrustygb_domain::{ControllerCapabilities, DeviceType, ModeColorMode, Rgb8};
use openrustygb_driver_api::{HidEndpointInfo, OutputReport, OutputWriter, TimedInputReader};

use crate::{
    ADDR_PRODUCT, CMD_BLK_W1, CMD_BLK_WN, CMD_GET, CMD_SET, CMD_START_TX, CMD_STOP_TX,
    ControllerFamily, DARK_CORE_RGB_PID, DEVICES, DRAIN_LIMIT, DirectParams, Error,
    HARPOON_WIRELESS_PID, INTERFACE, IRONCLAW_WIRELESS_PID, K55_RGB_PRO_PID, K57_RGB_WIRED_PID,
    K57_RGB_WIRELESS_PID, K57_WRITE_CMD, KATAR_PRO_PID, KeyboardLayout, LAYOUT_ABNT, LAYOUT_ISO,
    LAYOUT_JIS, LIGHT_CTRL1, LIGHT_CTRL2, LIGHTING_INIT, M65_RGB_ULTRA_WIRED_PID, MATCHES,
    MM700_PID, MODE_DIRECT, MODE_STATIC, PACKET_SIZE, RenderMode, ReportError,
    SLIPSTREAM_WIRELESS_PID1, SLIPSTREAM_WIRELESS_PID2, SLIPSTREAM_WIRELESS_V2_PID1, TIMEOUT_MS,
    TIMEOUT_SHORT_MS, USAGE_PAGE, VALUE_MODE, VID, WRITE_SIZE, WRITE_WIRED_ID, WRITE_WIRELESS_ID,
    address_report, apply_direct, block_write_reports, colour_block_payload, description,
    keyboard_layout, light_ctrl_after_probe, lighting_control, link_from_reported_pid, match_model,
    matches, parse_address_reply, pkt_sze_from_read_len, protocol_error_string, render_mode,
    start_transaction, stop_transaction, triplet_payload,
};

fn endpoint_at(
    vendor: u16,
    product: u16,
    interface: i32,
    usage_page: u16,
    usage: u16,
) -> HidEndpointInfo {
    HidEndpointInfo::new(
        Arc::from(b"corsair-v2-test".as_slice()),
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

fn endpoint(product: u16, interface: i32, usage_page: u16, usage: u16) -> HidEndpointInfo {
    endpoint_at(VID, product, interface, usage_page, usage)
}

fn zero_tail(bytes: &[u8], prefix: &[u8]) -> bool {
    bytes.len() >= prefix.len()
        && bytes[..prefix.len()] == prefix[..]
        && bytes[prefix.len()..].iter().all(|byte| *byte == 0)
}

#[derive(Debug)]
struct Fake<const N: usize> {
    writes: Vec<[u8; N]>,
    timeouts: Vec<i32>,
    reads: VecDeque<usize>,
    always_pending: bool,
    short: Option<usize>,
}

impl<const N: usize> Fake<N> {
    fn quiet() -> Self {
        Self {
            writes: Vec::new(),
            timeouts: Vec::new(),
            reads: VecDeque::new(),
            always_pending: false,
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

impl<const N: usize> TimedInputReader<N> for Fake<N> {
    type Error = Infallible;

    fn read_input_timeout(
        &mut self,
        _report: &mut [u8; N],
        timeout_ms: i32,
    ) -> Result<usize, Self::Error> {
        self.timeouts.push(timeout_ms);
        if self.always_pending {
            return Ok(1);
        }
        Ok(self.reads.pop_front().unwrap_or(0))
    }
}

#[derive(Debug)]
struct Boom;

impl fmt::Display for Boom {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("boom")
    }
}

impl std::error::Error for Boom {}

struct FailRead;

impl OutputWriter<WRITE_SIZE> for FailRead {
    type Error = Boom;

    fn write_output(&mut self, _report: &OutputReport<WRITE_SIZE>) -> Result<usize, Self::Error> {
        Ok(WRITE_SIZE)
    }
}

impl TimedInputReader<WRITE_SIZE> for FailRead {
    type Error = Boom;

    fn read_input_timeout(
        &mut self,
        _report: &mut [u8; WRITE_SIZE],
        _timeout_ms: i32,
    ) -> Result<usize, Self::Error> {
        Err(Boom)
    }
}

fn sw_params(expected: Option<usize>, light_ctrl: u8, skip_reads: bool) -> DirectParams {
    DirectParams {
        write_cmd: WRITE_WIRED_ID,
        light_ctrl,
        pkt_sze: WRITE_SIZE,
        skip_reads,
        family: ControllerFamily::Software,
        expected_leds: expected,
    }
}

#[test]
fn matchers_cover_every_detector_and_reject_wrong_hid_fields() {
    assert_eq!(DEVICES.len(), 42);
    assert_eq!(MATCHES.len(), DEVICES.len());
    for (device, matcher) in DEVICES.iter().zip(MATCHES) {
        assert_eq!(device.matcher(), matcher);
        assert_eq!(matcher.vendor_id, VID);
        assert_eq!(matcher.interface_number, Some(INTERFACE));
        assert_eq!(matcher.usage_page, Some(USAGE_PAGE));
        assert_eq!(matcher.usage, None);
        let hit = endpoint(device.product_id, INTERFACE, USAGE_PAGE, 0x99);
        assert!(matches(&hit));
        assert_eq!(
            match_model(&hit).map(|found| found.product_id),
            Some(device.product_id)
        );
        assert!(match_model(&endpoint(device.product_id, 0, USAGE_PAGE, 0)).is_none());
        assert!(match_model(&endpoint(device.product_id, INTERFACE, 0xFF00, 0)).is_none());
        assert!(
            match_model(&endpoint_at(
                0x1B1D,
                device.product_id,
                INTERFACE,
                USAGE_PAGE,
                0
            ))
            .is_none()
        );
    }
    assert!(match_model(&endpoint(K57_RGB_WIRELESS_PID, INTERFACE, USAGE_PAGE, 0)).is_none());
}

#[test]
fn software_and_hardware_follow_the_detector_not_the_receiver_name() {
    let by_pid = |pid: u16| {
        DEVICES
            .iter()
            .find(|device| device.product_id == pid)
            .unwrap()
    };
    assert_eq!(by_pid(K55_RGB_PRO_PID).family, ControllerFamily::Software);
    assert_eq!(by_pid(KATAR_PRO_PID).family, ControllerFamily::Hardware);
    assert_eq!(
        by_pid(SLIPSTREAM_WIRELESS_PID1).family,
        ControllerFamily::Hardware
    );
    assert_eq!(
        by_pid(SLIPSTREAM_WIRELESS_PID2).family,
        ControllerFamily::Software
    );
    assert_eq!(
        by_pid(SLIPSTREAM_WIRELESS_V2_PID1).family,
        ControllerFamily::Software
    );
    assert_eq!(
        by_pid(SLIPSTREAM_WIRELESS_V2_PID1).name,
        "Corsair Slipstream Wireless Receiver HW"
    );
    assert_eq!(by_pid(K55_RGB_PRO_PID).protocol_led_count(), Some(6));
    assert_eq!(by_pid(DARK_CORE_RGB_PID).protocol_led_count(), Some(12));
    assert_eq!(by_pid(IRONCLAW_WIRELESS_PID).protocol_led_count(), Some(6));
    assert_eq!(by_pid(0x2B32).protocol_led_count(), Some(6));
    assert_eq!(by_pid(0x1BF1).protocol_led_count(), Some(2));
    assert_eq!(by_pid(0x1BE3).protocol_led_count(), Some(5));
    assert_eq!(by_pid(HARPOON_WIRELESS_PID).protocol_led_count(), Some(2));
    assert_eq!(by_pid(KATAR_PRO_PID).protocol_led_count(), Some(2));
    assert_eq!(
        by_pid(M65_RGB_ULTRA_WIRED_PID).protocol_led_count(),
        Some(3)
    );
    assert_eq!(by_pid(MM700_PID).protocol_led_count(), Some(3));
    assert_eq!(by_pid(K57_RGB_WIRED_PID).protocol_led_count(), None);
    assert_eq!(by_pid(SLIPSTREAM_WIRELESS_PID1).protocol_led_count(), None);
    assert_eq!(by_pid(MM700_PID).device_type, DeviceType::MouseMat);
}

#[test]
fn descriptions_list_direct_and_hardware_static_without_matrix_led_names() {
    let k55 = DEVICES
        .iter()
        .find(|device| device.product_id == K55_RGB_PRO_PID)
        .unwrap();
    let katar = DEVICES
        .iter()
        .find(|device| device.product_id == KATAR_PRO_PID)
        .unwrap();
    let k55_info = description(k55);
    assert_eq!(k55_info.modes.len(), 1);
    assert_eq!(k55_info.modes[0].value, u32::from(MODE_DIRECT));
    assert_eq!(k55_info.modes[0].color_mode, ModeColorMode::PerLed);
    assert_eq!(k55_info.led_names.len(), 6);
    assert_eq!(k55_info.led_names[0], "Keyboard 0");
    assert!(
        !k55_info
            .capabilities
            .contains(ControllerCapabilities::BRIGHTNESS)
    );
    let katar_info = description(katar);
    assert_eq!(katar_info.modes.len(), 2);
    assert_eq!(katar_info.modes[1].name, "Static");
    assert_eq!(katar_info.modes[1].value, u32::from(MODE_STATIC));
    assert_eq!(katar_info.modes[1].color_mode, ModeColorMode::ModeSpecific);
    assert_eq!(
        katar_info.modes[1].brightness.unwrap().max,
        crate::BRIGHTNESS_MAX
    );
    assert_eq!(katar_info.led_names, ["Scroll Wheel 0", "DPI 0"]);
    let matrix = description(
        DEVICES
            .iter()
            .find(|device| device.product_id == K57_RGB_WIRED_PID)
            .unwrap(),
    );
    assert_eq!(matrix.zone_names, ["Keyboard"]);
    assert_eq!(matrix.led_names.len(), 0);
}

#[test]
fn link_probe_changes_write_cmd_for_k57_and_slipstream() {
    let k57 = link_from_reported_pid(K57_RGB_WIRED_PID);
    assert_eq!(k57.write_cmd, K57_WRITE_CMD);
    assert_eq!(k57.light_ctrl, LIGHT_CTRL1);
    assert!(k57.skip_reads);
    assert!(!k57.requery_pid);
    for pid in [
        0x1BDC,
        0x2B00,
        SLIPSTREAM_WIRELESS_PID1,
        SLIPSTREAM_WIRELESS_PID2,
        SLIPSTREAM_WIRELESS_V2_PID1,
    ] {
        let link = link_from_reported_pid(pid);
        assert_eq!(link.write_cmd, WRITE_WIRELESS_ID);
        assert!(link.requery_pid);
        assert!(!link.skip_reads);
    }
    let ordinary = link_from_reported_pid(K55_RGB_PRO_PID);
    assert_eq!(ordinary.write_cmd, WRITE_WIRED_ID);
    assert_eq!(ordinary.light_ctrl, LIGHT_CTRL2);
    assert_eq!(light_ctrl_after_probe(LIGHT_CTRL2, 5), LIGHT_CTRL1);
    assert_eq!(light_ctrl_after_probe(LIGHT_CTRL2, 0), LIGHT_CTRL2);
    assert_eq!(light_ctrl_after_probe(LIGHT_CTRL1, 5), LIGHT_CTRL1);
    assert_eq!(pkt_sze_from_read_len(0), WRITE_SIZE);
    assert_eq!(pkt_sze_from_read_len(64), WRITE_SIZE);
    assert_eq!(pkt_sze_from_read_len(100), 101);
    assert_eq!(pkt_sze_from_read_len(PACKET_SIZE), PACKET_SIZE);
    assert_eq!(pkt_sze_from_read_len(4_000), PACKET_SIZE);
    assert_eq!(keyboard_layout(LAYOUT_ISO), KeyboardLayout::Iso);
    assert_eq!(keyboard_layout(LAYOUT_JIS), KeyboardLayout::Jis);
    assert_eq!(keyboard_layout(LAYOUT_ABNT), KeyboardLayout::Ansi);
    assert_eq!(keyboard_layout(u32::MAX), KeyboardLayout::Ansi);
}

#[test]
fn command_reports_match_native_65_byte_layout() {
    assert!(zero_tail(
        render_mode(WRITE_WIRED_ID, RenderMode::Software).as_bytes(),
        &[
            0x00,
            WRITE_WIRED_ID,
            CMD_SET,
            VALUE_MODE,
            0x00,
            RenderMode::Software.byte()
        ],
    ));
    assert!(zero_tail(
        lighting_control(WRITE_WIRELESS_ID, LIGHTING_INIT).as_bytes(),
        &[0x00, WRITE_WIRELESS_ID, CMD_GET, LIGHTING_INIT, 0x00, 0x00],
    ));
    assert!(zero_tail(
        start_transaction(WRITE_WIRED_ID, 0, LIGHT_CTRL2).as_bytes(),
        &[0x00, WRITE_WIRED_ID, CMD_START_TX, 0x00, LIGHT_CTRL2],
    ));
    assert!(zero_tail(
        stop_transaction(K57_WRITE_CMD, 0).as_bytes(),
        &[0x00, K57_WRITE_CMD, CMD_STOP_TX, 0x01, 0x00],
    ));
    assert!(zero_tail(
        address_report(WRITE_WIRED_ID, ADDR_PRODUCT).as_bytes(),
        &[0x00, WRITE_WIRED_ID, CMD_GET, ADDR_PRODUCT],
    ));
    let mut reply = [0_u8; WRITE_SIZE];
    reply[3] = 0xA4;
    reply[4] = 0x1B;
    assert_eq!(parse_address_reply(&reply).unwrap(), 0x1BA4);
    reply[2] = 5;
    assert_eq!(
        parse_address_reply(&reply),
        Err(ReportError::DeviceStatus { code: 5 })
    );
    assert_eq!(protocol_error_string(5), "Unsupported");
    assert_eq!(protocol_error_string(1), "Invalid Value");
    assert_eq!(protocol_error_string(3), "Failed");
    assert_eq!(protocol_error_string(9), "Protocol Error (Unknown)");
    assert!(matches!(
        parse_address_reply(&[0, 1, 2]),
        Err(ReportError::AddressReplyShort { len: 3 })
    ));
}

#[test]
fn colour_block_and_triplet_payloads_use_different_layouts() {
    let colors = [Rgb8::new(0x11, 0x22, 0x33), Rgb8::new(0x44, 0x55, 0x66)];
    assert_eq!(
        colour_block_payload(&colors).unwrap(),
        vec![0x11, 0x44, 0x22, 0x55, 0x33, 0x66]
    );
    assert_eq!(
        triplet_payload(&colors).unwrap(),
        vec![0x12, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66]
    );
    assert_eq!(colour_block_payload(&[]).unwrap(), Vec::<u8>::new());
    assert_eq!(triplet_payload(&[]).unwrap(), vec![0x12, 0x00]);
    assert!(matches!(
        colour_block_payload(&vec![Rgb8::BLACK; 21_846]),
        Err(ReportError::PayloadTooLong { .. })
    ));
    assert!(matches!(
        triplet_payload(&vec![Rgb8::BLACK; 21_845]),
        Err(ReportError::PayloadTooLong { .. })
    ));
}

#[test]
fn block_writes_put_length_at_bytes_4_and_split_after_57_payload_bytes() {
    let one =
        block_write_reports::<WRITE_SIZE>(WRITE_WIRED_ID, &[0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF])
            .unwrap();
    assert_eq!(one.len(), 1);
    assert!(zero_tail(
        one[0].as_bytes(),
        &[
            0x00,
            WRITE_WIRED_ID,
            CMD_BLK_W1,
            0x00,
            0x06,
            0x00,
            0x00,
            0x00,
            0xAA,
            0xBB,
            0xCC,
            0xDD,
            0xEE,
            0xFF,
        ],
    ));
    let split = block_write_reports::<WRITE_SIZE>(WRITE_WIRED_ID, &[0x7F; 58]).unwrap();
    assert_eq!(split.len(), 2);
    assert_eq!(split[0].as_bytes()[2], CMD_BLK_W1);
    assert_eq!(split[0].as_bytes()[4], 58);
    assert_eq!(split[0].as_bytes()[5], 0);
    assert_eq!(&split[0].as_bytes()[8..], &[0x7F; 57]);
    assert!(zero_tail(
        split[1].as_bytes(),
        &[0x00, WRITE_WIRED_ID, CMD_BLK_WN, 0x00, 0x7F],
    ));
    let wide = block_write_reports::<WRITE_SIZE>(WRITE_WIRED_ID, &vec![0xA5; 300]).unwrap();
    assert_eq!(wide.len(), 5);
    assert_eq!(wide[0].as_bytes()[4], 0x2C);
    assert_eq!(wide[0].as_bytes()[5], 0x01);
    assert!(
        wide[1..]
            .iter()
            .all(|report| report.as_bytes()[2] == CMD_BLK_WN)
    );
    assert!(matches!(
        block_write_reports::<4>(WRITE_WIRED_ID, &[1, 2, 3]),
        Err(ReportError::PacketSize { .. })
    ));
}

#[test]
fn fixed_led_counts_reject_empty_and_short_colors_before_any_write() {
    let k55 = DEVICES
        .iter()
        .find(|device| device.product_id == K55_RGB_PRO_PID)
        .unwrap();
    let mut fake = Fake::<WRITE_SIZE>::quiet();
    let empty = apply_direct(
        &mut fake,
        DirectParams::for_device(k55, WRITE_WIRED_ID, LIGHT_CTRL2, WRITE_SIZE, false),
        &[],
    );
    assert!(matches!(
        empty,
        Err(Error::Report(ReportError::ColorCount {
            expected: 6,
            actual: 0
        }))
    ));
    assert_eq!(fake.writes.len(), 0);
    assert_eq!(fake.timeouts, []);
    let katar = DEVICES
        .iter()
        .find(|device| device.product_id == KATAR_PRO_PID)
        .unwrap();
    let wrong = apply_direct(
        &mut fake,
        DirectParams::for_device(katar, WRITE_WIRED_ID, LIGHT_CTRL2, WRITE_SIZE, true),
        &[Rgb8::new(1, 2, 3)],
    );
    assert!(matches!(
        wrong,
        Err(Error::Report(ReportError::ColorCount {
            expected: 2,
            actual: 1
        }))
    ));
    assert_eq!(fake.writes.len(), 0);
}

#[test]
fn software_direct_stays_colour_blocks_even_when_light_ctrl_is_triplets() {
    let colors = [
        Rgb8::new(1, 2, 3),
        Rgb8::new(4, 5, 6),
        Rgb8::new(7, 8, 9),
        Rgb8::new(10, 11, 12),
        Rgb8::new(13, 14, 15),
        Rgb8::new(16, 17, 18),
    ];
    let mut fake = Fake::<WRITE_SIZE>::quiet();
    fake.reads.push_back(4);
    apply_direct(&mut fake, sw_params(Some(6), LIGHT_CTRL2, false), &colors).unwrap();
    assert_eq!(
        fake.timeouts,
        vec![
            TIMEOUT_SHORT_MS,
            TIMEOUT_SHORT_MS,
            TIMEOUT_MS,
            TIMEOUT_SHORT_MS,
            TIMEOUT_MS
        ]
    );
    assert_eq!(fake.writes.len(), 3);
    assert_eq!(fake.writes[0][2], CMD_START_TX);
    assert_eq!(fake.writes[0][4], LIGHT_CTRL2);
    assert_eq!(fake.writes[1][2], CMD_BLK_W1);
    assert_eq!(fake.writes[1][4], 18);
    assert_eq!(
        &fake.writes[1][8..26],
        &[
            1, 4, 7, 10, 13, 16, 2, 5, 8, 11, 14, 17, 3, 6, 9, 12, 15, 18
        ]
    );
    assert_ne!(fake.writes[1][8], 0x12);
    assert_eq!(fake.writes[2][2], CMD_STOP_TX);
    assert_eq!(fake.writes[2][3], 0x01);
}

#[test]
fn hardware_direct_uses_triplets_or_colour_blocks_from_light_ctrl() {
    let colors = [Rgb8::new(9, 8, 7), Rgb8::new(1, 2, 3)];
    let mut triplets = Fake::<WRITE_SIZE>::quiet();
    apply_direct(
        &mut triplets,
        DirectParams {
            write_cmd: WRITE_WIRED_ID,
            light_ctrl: LIGHT_CTRL2,
            pkt_sze: WRITE_SIZE,
            skip_reads: true,
            family: ControllerFamily::Hardware,
            expected_leds: Some(2),
        },
        &colors,
    )
    .unwrap();
    assert_eq!(triplets.timeouts, []);
    assert_eq!(triplets.writes[1][4], 8);
    assert_eq!(&triplets.writes[1][8..16], &[0x12, 0x00, 9, 8, 7, 1, 2, 3]);
    let mut planes = Fake::<WRITE_SIZE>::quiet();
    apply_direct(
        &mut planes,
        DirectParams {
            write_cmd: WRITE_WIRED_ID,
            light_ctrl: LIGHT_CTRL1,
            pkt_sze: WRITE_SIZE,
            skip_reads: true,
            family: ControllerFamily::Hardware,
            expected_leds: Some(2),
        },
        &colors,
    )
    .unwrap();
    assert_eq!(planes.writes[1][4], 6);
    assert_eq!(&planes.writes[1][8..14], &[9, 1, 8, 2, 7, 3]);
    let mut rejected = Fake::<WRITE_SIZE>::quiet();
    let error = apply_direct(
        &mut rejected,
        DirectParams {
            write_cmd: WRITE_WIRED_ID,
            light_ctrl: 0,
            pkt_sze: WRITE_SIZE,
            skip_reads: true,
            family: ControllerFamily::Hardware,
            expected_leds: None,
        },
        &colors,
    );
    assert!(matches!(
        error,
        Err(Error::Report(ReportError::LightControl(0)))
    ));
    assert_eq!(rejected.writes.len(), 0);
}

#[test]
fn larger_pkt_sze_pads_commands_and_keeps_the_block_header() {
    let mut fake = Fake::<96>::quiet();
    apply_direct(
        &mut fake,
        DirectParams {
            write_cmd: WRITE_WIRED_ID,
            light_ctrl: LIGHT_CTRL2,
            pkt_sze: 96,
            skip_reads: true,
            family: ControllerFamily::Hardware,
            expected_leds: Some(1),
        },
        &[Rgb8::new(1, 2, 3)],
    )
    .unwrap();
    assert_eq!(fake.writes.len(), 3);
    assert!(fake.writes[0][WRITE_SIZE..].iter().all(|byte| *byte == 0));
    assert_eq!(fake.writes[0][2], CMD_START_TX);
    assert_eq!(fake.writes[1][2], CMD_BLK_W1);
    assert_eq!(fake.writes[1][4], 5);
    assert_eq!(&fake.writes[1][8..13], &[0x12, 0x00, 1, 2, 3]);
    assert_eq!(fake.writes[2][2], CMD_STOP_TX);
}

#[test]
fn k57_skip_reads_uses_write_cmd_0x80_and_does_not_read() {
    let link = link_from_reported_pid(K57_RGB_WIRED_PID);
    let mut fake = Fake::<WRITE_SIZE>::quiet();
    apply_direct(
        &mut fake,
        DirectParams {
            write_cmd: link.write_cmd,
            light_ctrl: link.light_ctrl,
            pkt_sze: WRITE_SIZE,
            skip_reads: link.skip_reads,
            family: ControllerFamily::Software,
            expected_leds: None,
        },
        &[Rgb8::new(4, 5, 6)],
    )
    .unwrap();
    assert_eq!(fake.timeouts, []);
    assert!(fake.writes.iter().all(|report| report[1] == K57_WRITE_CMD));
    assert_eq!(fake.writes[1][4], 3);
    assert_eq!(&fake.writes[1][8..11], &[4, 5, 6]);
}

#[test]
fn mismatched_packet_size_short_write_and_stuck_input_fail_cleanly() {
    let mut fake = Fake::<WRITE_SIZE>::quiet();
    let mismatch = apply_direct(
        &mut fake,
        DirectParams {
            write_cmd: WRITE_WIRED_ID,
            light_ctrl: LIGHT_CTRL1,
            pkt_sze: 64,
            skip_reads: true,
            family: ControllerFamily::Software,
            expected_leds: None,
        },
        &[Rgb8::BLACK],
    );
    assert!(matches!(
        mismatch,
        Err(Error::Report(ReportError::PacketSize {
            report: WRITE_SIZE,
            pkt_sze: 64
        }))
    ));
    assert_eq!(fake.writes.len(), 0);

    fake.short = Some(3);
    let short = apply_direct(
        &mut fake,
        sw_params(None, LIGHT_CTRL1, true),
        &[Rgb8::BLACK],
    );
    assert!(matches!(
        short,
        Err(Error::ShortWrite {
            expected: WRITE_SIZE,
            actual: 3
        })
    ));
    assert_eq!(fake.writes.len(), 1);

    let mut stuck = Fake::<WRITE_SIZE>::quiet();
    stuck.always_pending = true;
    let drained = apply_direct(
        &mut stuck,
        sw_params(None, LIGHT_CTRL1, false),
        &[Rgb8::BLACK],
    );
    assert!(matches!(
        drained,
        Err(Error::Report(ReportError::InputNotDrained))
    ));
    assert_eq!(stuck.timeouts.len(), DRAIN_LIMIT);
    assert_eq!(stuck.writes.len(), 0);

    let read_error = apply_direct(
        &mut FailRead,
        sw_params(None, LIGHT_CTRL1, false),
        &[Rgb8::BLACK],
    );
    assert!(matches!(read_error, Err(Error::Transport(Boom))));
}
