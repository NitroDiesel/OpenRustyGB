use openrustygb_domain::Rgb8;
use openrustygb_driver_api::OutputReport;

use crate::layout::{
    EVEREST_EDGE_SLOTS, EVEREST_KEY_COUNT, EVEREST_KEY_SLOTS, EVEREST_LED_COUNT, EVEREST_LEDS,
    EVEREST_NUMPAD_COUNT, EVEREST60_LED_COUNT, EVEREST60_LEDS,
};
use crate::{REPORT_LEN, ReportError};

pub const HEADER_LEN: usize = 8;
pub const EVEREST60_HEADER_LEN: usize = 9;
pub const DIRECT_PAYLOAD_LEN: usize = REPORT_LEN - HEADER_LEN;
pub const EVEREST60_PAYLOAD_LEN: usize = REPORT_LEN - EVEREST60_HEADER_LEN;

pub const SEND_CMD: u8 = 0x14;
pub const SAVE_CMD: u8 = 0x13;
pub const SAVE_MAGIC: u8 = 0x55;
pub const COLOR_DATA_CMD: u8 = 0x2C;
pub const COLOR_EDGE_CMD: u8 = 0x2D;
pub const CUSTOM_MSG: u8 = 0x0A;

pub const EVEREST60_CONST_A: u8 = 0x46;
pub const EVEREST60_CONST_B: u8 = 0x23;
pub const EVEREST60_CONST_C: u8 = 0xEA;
pub const EVEREST60_SAVE_CMD: u8 = 0x1A;
pub const EVEREST60_START_DIRECT: u8 = 0x34;
pub const EVEREST60_MAP_DIRECT: u8 = 0x35;
pub const EVEREST60_END_DIRECT: u8 = 0x36;
pub const EVEREST60_STREAM_CONTINUE: u8 = 0x0E;
pub const EVEREST60_STREAM_LAST: u8 = 0x0A;

fn require_count(actual: usize, expected: usize) -> Result<(), ReportError> {
    if actual == expected {
        Ok(())
    } else {
        Err(ReportError::ColorCount { expected, actual })
    }
}

fn pack_slot(buffer: &mut [u8], slot: u8, color: Rgb8) {
    let index = usize::from(slot) * 3;
    buffer[index] = color.r;
    buffer[index + 1] = color.g;
    buffer[index + 2] = color.b;
}

fn everest_key_and_edge_buffers(
    colors: &[Rgb8],
) -> ([u8; EVEREST_KEY_SLOTS * 3], [u8; EVEREST_EDGE_SLOTS * 3]) {
    let mut keys = [0_u8; EVEREST_KEY_SLOTS * 3];
    let mut edges = [0_u8; EVEREST_EDGE_SLOTS * 3];
    let key_leds = EVEREST_KEY_COUNT + EVEREST_NUMPAD_COUNT;
    for (index, color) in colors.iter().enumerate().take(EVEREST_LED_COUNT - 1) {
        let slot = EVEREST_LEDS[index].value;
        if index < key_leds {
            pack_slot(&mut keys, slot, *color);
        } else {
            pack_slot(&mut edges, slot, *color);
        }
    }
    (keys, edges)
}

fn everest_color_packet(
    pkt_no: u8,
    brightness: u8,
    payload: &[u8],
    edge: bool,
) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = SEND_CMD;
    bytes[2] = if edge { COLOR_EDGE_CMD } else { COLOR_DATA_CMD };
    if edge {
        bytes[3] = CUSTOM_MSG;
        bytes[6] = 0xFF;
    } else {
        bytes[4] = 0x01;
        bytes[6] = brightness;
    }
    bytes[5] = pkt_no;
    bytes[HEADER_LEN..HEADER_LEN + payload.len()].copy_from_slice(payload);
    OutputReport::from_array(bytes)
}

fn chunk_payload(buffer: &[u8], brightness: u8, edge: bool) -> Vec<OutputReport<REPORT_LEN>> {
    let mut reports = Vec::new();
    let mut offset = 0;
    let mut pkt_no = 0_u8;
    while offset < buffer.len() {
        let remaining = buffer.len() - offset;
        let take = remaining.min(DIRECT_PAYLOAD_LEN);
        reports.push(everest_color_packet(
            pkt_no,
            brightness,
            &buffer[offset..offset + take],
            edge,
        ));
        if remaining > DIRECT_PAYLOAD_LEN {
            pkt_no = pkt_no.saturating_add(1);
        }
        offset += take;
    }
    reports
}

/// Native Direct `SendDirectColorCmd` plus `SendDirectColorEdgeCmd` with `quick_mode`.
///
/// Wheel color is stored on the last LED and is not written on this path.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] when `colors` is not [`EVEREST_LED_COUNT`].
pub fn everest_direct_reports(
    colors: &[Rgb8],
    brightness: u8,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ReportError> {
    require_count(colors.len(), EVEREST_LED_COUNT)?;
    let (keys, edges) = everest_key_and_edge_buffers(colors);
    let mut reports = chunk_payload(&keys, brightness, false);
    reports.extend(chunk_payload(&edges, brightness, true));
    Ok(reports)
}

#[must_use]
pub fn everest_save_report(mode_idx: u8) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = SAVE_CMD;
    bytes[2] = SAVE_MAGIC;
    bytes[5] = mode_idx;
    OutputReport::from_array(bytes)
}

fn everest60_frame(
    command: u8,
    extra: impl FnOnce(&mut [u8; REPORT_LEN]),
) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = command;
    bytes[2] = EVEREST60_CONST_A;
    bytes[3] = EVEREST60_CONST_B;
    bytes[4] = EVEREST60_CONST_C;
    extra(&mut bytes);
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn everest60_start_direct_report(brightness: u8) -> OutputReport<REPORT_LEN> {
    everest60_frame(EVEREST60_START_DIRECT, |bytes| {
        bytes[5] = brightness.wrapping_mul(25);
        bytes[6] = 0xC0;
    })
}

fn everest60_map_report(stream_control: u8, payload: &[u8]) -> OutputReport<REPORT_LEN> {
    everest60_frame(EVEREST60_MAP_DIRECT, |bytes| {
        bytes[5] = stream_control;
        bytes[EVEREST60_HEADER_LEN..EVEREST60_HEADER_LEN + payload.len()].copy_from_slice(payload);
        if payload.len() < EVEREST60_PAYLOAD_LEN {
            bytes[EVEREST60_HEADER_LEN + payload.len()..REPORT_LEN].fill(0xFF);
        }
    })
}

#[must_use]
pub fn everest60_end_direct_report() -> OutputReport<REPORT_LEN> {
    everest60_frame(EVEREST60_END_DIRECT, |_| {})
}

#[must_use]
pub fn everest60_save_report(mode_idx: u8) -> OutputReport<REPORT_LEN> {
    everest60_frame(EVEREST60_SAVE_CMD, |bytes| {
        bytes[5] = mode_idx;
    })
}

fn everest60_color_bytes(colors: &[Rgb8]) -> [u8; EVEREST60_LED_COUNT * 4] {
    let mut data = [0_u8; EVEREST60_LED_COUNT * 4];
    for (index, color) in colors.iter().enumerate() {
        let offset = index * 4;
        data[offset] = EVEREST60_LEDS[index].value;
        data[offset + 1] = color.r;
        data[offset + 2] = color.g;
        data[offset + 3] = color.b;
    }
    data
}

/// Native `SendDirect` start, map, and finish packets. Save is not included.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] when `colors` is not [`EVEREST60_LED_COUNT`].
pub fn everest60_direct_reports(
    colors: &[Rgb8],
    brightness: u8,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ReportError> {
    require_count(colors.len(), EVEREST60_LED_COUNT)?;
    let data = everest60_color_bytes(colors);
    let mut reports = vec![everest60_start_direct_report(brightness)];
    let mut offset = 0;
    while offset < data.len() {
        let remaining = data.len() - offset;
        let last = remaining <= EVEREST60_PAYLOAD_LEN;
        let take = remaining.min(EVEREST60_PAYLOAD_LEN);
        let stream = if last {
            EVEREST60_STREAM_LAST
        } else {
            EVEREST60_STREAM_CONTINUE
        };
        reports.push(everest60_map_report(stream, &data[offset..offset + take]));
        offset += take;
    }
    reports.push(everest60_end_direct_report());
    Ok(reports)
}
