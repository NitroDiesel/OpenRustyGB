//! Shared 65-byte HID output reports (`hid_write`).

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{ExactWriteError, OutputReport, OutputWriter, write_exact};

use crate::error::ApplyError;

/// Native packet size for every Cooler Master HID device in this family.
pub const REPORT_LEN: usize = 65;

/// Bytes carried by one monitor / GD160 color sequence.
pub const FRAMED_COLOR_BYTES: usize = 436;

pub(crate) const FIRST_FRAME_DATA: usize = 58;
pub(crate) const NEXT_FRAME_DATA: usize = 63;

#[must_use]
pub(crate) fn from_payload(payload: &[u8]) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    let end = 1 + payload.len();
    debug_assert!(end <= REPORT_LEN);
    bytes[1..end].copy_from_slice(payload);
    OutputReport::from_array(bytes)
}

#[must_use]
pub(crate) fn software_mode_packet(zone: u8, enabled: bool) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x80;
    bytes[2] = 0x07;
    bytes[3] = 0x02;
    bytes[4] = zone;
    bytes[6] = u8::from(enabled);
    OutputReport::from_array(bytes)
}

pub(crate) fn push_rgb(data: &mut Vec<u8>, colors: &[Rgb8]) {
    data.reserve(colors.len().saturating_mul(3));
    for color in colors {
        data.push(color.r);
        data.push(color.g);
        data.push(color.b);
    }
}

/// ARGB and Small ARGB color streams.
///
/// The first report keeps `template` (byte 1 is the packet index). Later
/// reports are zeroed and colors continue at index 2. The last report sets
/// bit 7 of byte 1. An empty `colors` slice writes nothing.
pub(crate) fn append_led_stream(
    reports: &mut Vec<OutputReport<REPORT_LEN>>,
    template: [u8; REPORT_LEN],
    first_data: usize,
    colors: &[Rgb8],
) {
    if colors.is_empty() {
        return;
    }
    let mut data = Vec::new();
    push_rgb(&mut data, colors);
    let mut buffer = template;
    let mut cursor = 0;
    let mut packet = 0_u8;
    let mut fill = first_data;
    loop {
        buffer[1] = packet;
        while fill < REPORT_LEN && cursor < data.len() {
            buffer[fill] = data[cursor];
            fill += 1;
            cursor += 1;
        }
        if cursor == data.len() {
            buffer[1] = buffer[1].wrapping_add(0x80);
        }
        reports.push(OutputReport::from_array(buffer));
        if cursor == data.len() {
            break;
        }
        packet = packet.wrapping_add(1);
        buffer = [0; REPORT_LEN];
        fill = 2;
    }
}

/// Header bytes written at indices 2..=6 of frame 0.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FrameHeader {
    pub command: u8,
    pub function: u8,
    pub zone: u8,
    pub mode: u8,
    pub extra: u8,
}

pub(crate) fn push_seven(
    reports: &mut Vec<OutputReport<REPORT_LEN>>,
    data: &[u8; FRAMED_COLOR_BYTES],
    header: FrameHeader,
) {
    let mut offset = 0;
    for packet in 0..7_u8 {
        let mut bytes = [0_u8; REPORT_LEN];
        bytes[1] = if packet < 6 { packet } else { 0x86 };
        if packet == 0 {
            bytes[2] = header.command;
            bytes[3] = header.function;
            bytes[4] = header.zone;
            bytes[5] = header.mode;
            bytes[6] = header.extra;
            let next = offset + FIRST_FRAME_DATA;
            bytes[7..].copy_from_slice(&data[offset..next]);
            offset = next;
        } else {
            let next = offset + NEXT_FRAME_DATA;
            bytes[2..].copy_from_slice(&data[offset..next]);
            offset = next;
        }
        reports.push(OutputReport::from_array(bytes));
    }
    debug_assert_eq!(offset, FRAMED_COLOR_BYTES);
}

pub(crate) fn write_reports<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    reports: &[OutputReport<REPORT_LEN>],
) -> Result<(), ApplyError<W::Error>> {
    for report in reports {
        write_exact(writer, report).map_err(|error| match error {
            ExactWriteError::Transport(transport) => ApplyError::Transport(transport),
            ExactWriteError::ShortWrite { expected, actual } => {
                ApplyError::ShortWrite { expected, actual }
            }
        })?;
    }
    Ok(())
}
