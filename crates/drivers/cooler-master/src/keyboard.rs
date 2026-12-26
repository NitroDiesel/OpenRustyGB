//! `MasterKeys` V1 and CK/SK/MK V2 direct maps.
//!
//! Both use 65-byte HID output reports. Byte 0 is the report id (`0x00`).
//! V1 arms manual mode `0x02` and sends 128 LEDs. V2 arms mode `0x05`, runs the
//! per-PID `Initialize` preamble, then sends the first 580 bytes of a 255-LED map.

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::detect::{
    PID_KEYBOARD_CK530, PID_KEYBOARD_CK530_V2, PID_KEYBOARD_CK550_V2, PID_KEYBOARD_CK552,
    PID_KEYBOARD_MK730, PID_KEYBOARD_SK620_B, PID_KEYBOARD_SK620_W, PID_KEYBOARD_SK622_B,
    PID_KEYBOARD_SK622_W, PID_KEYBOARD_SK630, PID_KEYBOARD_SK650, PID_KEYBOARD_SK652,
    PID_KEYBOARD_SK653,
};
use crate::error::{ApplyError, ProtocolError, require_len};
use crate::report::{REPORT_LEN, from_payload, write_reports};

/// LEDs transmitted by V1 `SetLeds` (8 packets × 16).
pub const KEYBOARD_V1_LED_COUNT: usize = 128;
/// Native `CM_MAX_LEDS`. Only the first 580 color bytes are placed on the wire.
pub const KEYBOARD_V2_LED_COUNT: usize = 255;
pub const KEYBOARD_V2_WIRE_COLOR_BYTES: usize = 580;

const V1_PACKETS: usize = 8;
const V1_LEDS_PER_PACKET: usize = 16;
const V2_COLOR_PACKETS: usize = 10;
const V2_LED_HEADER: u8 = 0xC1;

/// # Errors
///
/// Returns [`ProtocolError::ColorCount`] when `colors` is not 128 LEDs.
pub fn keyboard_v1_reports(
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    require_len(colors.len(), KEYBOARD_V1_LED_COUNT)?;
    let mut reports = Vec::with_capacity(1 + V1_PACKETS);
    reports.push(from_payload(&[0x41, 0x02]));
    for packet in 0..V1_PACKETS {
        let mut bytes = [0_u8; REPORT_LEN];
        bytes[1] = 0xC0;
        bytes[2] = 0x02;
        bytes[3] = u8::try_from(packet * 2).unwrap_or(0);
        let mut slot = 5;
        for led in 0..V1_LEDS_PER_PACKET {
            let color = colors[packet * V1_LEDS_PER_PACKET + led];
            bytes[slot] = color.r;
            bytes[slot + 1] = color.g;
            bytes[slot + 2] = color.b;
            slot += 3;
        }
        reports.push(OutputReport::from_array(bytes));
    }
    Ok(reports)
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when `colors` is not 128 LEDs.
pub fn apply_keyboard_v1<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &keyboard_v1_reports(colors)?)
}

fn push_magic(reports: &mut Vec<OutputReport<REPORT_LEN>>, profile: u8) {
    reports.push(from_payload(&[
        0x56, 0x81, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, profile, 0x00, 0x00, 0x00, 0xBB, 0xBB,
        0xBB, 0xBB,
    ]));
}

fn push_startup(reports: &mut Vec<OutputReport<REPORT_LEN>>) {
    reports.push(from_payload(&[0x12]));
    reports.push(from_payload(&[0x12, 0x20]));
    reports.push(from_payload(&[0x12, 0x01]));
    reports.push(from_payload(&[0x12, 0x22]));
    reports.push(from_payload(&[
        0x42, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x01, 0x01,
    ]));
    reports.push(from_payload(&[0x43, 0x00, 0x00, 0x00, 0x01]));
}

fn push_profile(reports: &mut Vec<OutputReport<REPORT_LEN>>, profile: u8) {
    reports.push(from_payload(&[0x51, 0x00, 0x00, 0x00, profile]));
}

fn push_v2_init(reports: &mut Vec<OutputReport<REPORT_LEN>>, product_id: u16) {
    match product_id {
        PID_KEYBOARD_SK620_B | PID_KEYBOARD_SK620_W => push_magic(reports, 0x09),
        PID_KEYBOARD_SK622_B | PID_KEYBOARD_SK622_W => {
            push_startup(reports);
            push_magic(reports, 0x09);
        }
        PID_KEYBOARD_SK630 | PID_KEYBOARD_SK650 => push_profile(reports, 0x0C),
        PID_KEYBOARD_SK652 | PID_KEYBOARD_SK653 => {
            push_startup(reports);
            push_magic(reports, 0x0C);
        }
        PID_KEYBOARD_CK530 | PID_KEYBOARD_CK530_V2 | PID_KEYBOARD_MK730 => {
            push_profile(reports, 0x05);
            push_magic(reports, 0x0A);
        }
        PID_KEYBOARD_CK550_V2 => {
            push_profile(reports, 0x05);
            push_magic(reports, 0x09);
        }
        PID_KEYBOARD_CK552 => {
            reports.push(from_payload(&[0x41, 0x80]));
            push_magic(reports, 0x01);
        }
        _ => {
            // MK750, MK850, and any other V2 PID hit the native default arm.
            reports.push(from_payload(&[
                0x56, 0x81, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x0A, 0x00, 0x00, 0x00, 0xBB, 0xBB,
                0xBB,
            ]));
        }
    }
}

fn color_byte(colors: &[Rgb8], index: usize) -> u8 {
    let color = colors[index / 3];
    match index % 3 {
        0 => color.r,
        1 => color.g,
        _ => color.b,
    }
}

fn push_v2_colors(reports: &mut Vec<OutputReport<REPORT_LEN>>, colors: &[Rgb8]) {
    let header = [
        0x56_u8,
        0x83,
        0x00,
        0x00,
        0x01,
        0x00,
        0x00,
        0x00,
        0x80,
        0x01,
        0x00,
        V2_LED_HEADER,
        0x00,
        0x00,
        0x00,
        0x00,
        0xFF,
        0xFF,
        0xFF,
        0xFF,
        0x00,
        0x00,
        0x00,
        0x00,
    ];
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1..=header.len()].copy_from_slice(&header);
    let mut color_index = 0;
    for byte in bytes.iter_mut().skip(1 + header.len()) {
        *byte = color_byte(colors, color_index);
        color_index += 1;
    }
    reports.push(OutputReport::from_array(bytes));

    for packet in 1..u8::try_from(V2_COLOR_PACKETS).unwrap_or(10) {
        let mut follow = [0_u8; REPORT_LEN];
        follow[1] = 0x56;
        follow[2] = 0x83;
        follow[3] = packet;
        for byte in follow.iter_mut().skip(5) {
            *byte = color_byte(colors, color_index);
            color_index += 1;
        }
        reports.push(OutputReport::from_array(follow));
    }
    debug_assert_eq!(color_index, KEYBOARD_V2_WIRE_COLOR_BYTES);
}

/// # Errors
///
/// Returns [`ProtocolError::ColorCount`] when `colors` is not 255 LEDs.
pub fn keyboard_v2_reports(
    product_id: u16,
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    require_len(colors.len(), KEYBOARD_V2_LED_COUNT)?;
    let mut reports = Vec::new();
    reports.push(from_payload(&[0x41, 0x05]));
    push_v2_init(&mut reports, product_id);
    push_v2_colors(&mut reports, colors);
    reports.push(from_payload(&[0x51, 0x28, 0x00, 0x00, 0xFF]));
    Ok(reports)
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when `colors` is not 255 LEDs.
pub fn apply_keyboard_v2<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    product_id: u16,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &keyboard_v2_reports(product_id, colors)?)
}
