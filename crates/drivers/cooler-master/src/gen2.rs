//! ARGB Gen2 A1 direct channel colors.
//!
//! `SendChannelColors` clears only the first packet. A short second packet keeps
//! the tail of the first. At most two packets are sent; extra color bytes are
//! dropped the same way as native `CM_ARGB_GEN2_A1_PACKETS_PER_CHANNEL`.
//!
//! Subchannel `0xFF` is shifted as `1 << subchannel` into a byte. That shift does
//! not fit, so the stored subchannel byte is `0x00`.

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{OutputReport, OutputWriter};

use crate::error::{ApplyError, ProtocolError};
use crate::report::{REPORT_LEN, push_rgb, write_reports};

pub const GEN2_CHANNEL_COUNT: usize = 3;
pub const GEN2_CHANNEL_MAX_LEDS: usize = 72;
pub const GEN2_PACKETS_PER_CHANNEL: usize = 2;

/// `CM_ARGB_GEN2_A1_SLEEP_MEDIUM`. Caller paces packets; apply does not sleep.
pub const GEN2_PACKET_GAP_MS: u64 = 45;
/// `CM_ARGB_GEN2_A1_SLEEP_SHORT`, after the medium gap that follows the last packet.
pub const GEN2_CHANNEL_GAP_MS: u64 = 5;
pub const GEN2_MODE_GAP_MS: u64 = 70;

/// Zero-filled `SetupDirectMode` mode packet. Native also resets the device
/// and writes an off frame; this report does not.
#[must_use]
pub fn gen2_direct_mode_report() -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x80;
    bytes[2] = 0x03;
    bytes[3] = 0x02;
    bytes[4] = 0xFF;
    bytes[5] = 0xFF;
    bytes[6] = 0xC0;
    bytes[7] = 0x02;
    bytes[8] = 0xFF;
    bytes[9] = 0xFF;
    bytes[10] = 0xFF;
    bytes[11] = 0xFF;
    OutputReport::from_array(bytes)
}

fn channel_mask(channel: usize) -> u8 {
    match channel {
        0 => 0x01,
        1 => 0x02,
        2 => 0x04,
        _ => 0,
    }
}

pub(crate) fn channel_reports(channel: usize, colors: &[Rgb8]) -> Vec<OutputReport<REPORT_LEN>> {
    if colors.is_empty() {
        return Vec::new();
    }
    let mut data = Vec::new();
    push_rgb(&mut data, colors);
    let mut buffer = [0_u8; REPORT_LEN];
    let mut cursor = 0;
    let mut reports = Vec::new();
    for packet in 0..u8::try_from(GEN2_PACKETS_PER_CHANNEL).unwrap_or(2) {
        if cursor >= data.len() {
            break;
        }
        if packet == 0 {
            buffer = [0; REPORT_LEN];
        }
        buffer[1] = packet;
        buffer[2] = 0x08;
        buffer[3] = 0x02;
        buffer[4] = channel_mask(channel);
        buffer[5] = 0x00;
        let mut offset = 6;
        while offset < REPORT_LEN && cursor < data.len() {
            buffer[offset] = data[cursor];
            offset += 1;
            cursor += 1;
        }
        if packet + 1 == u8::try_from(GEN2_PACKETS_PER_CHANNEL).unwrap_or(2) || cursor == data.len()
        {
            buffer[1] = packet.wrapping_add(0x80);
        }
        reports.push(OutputReport::from_array(buffer));
    }
    reports
}

/// # Errors
///
/// Returns [`ProtocolError::ChannelLedCount`] when any channel has more than 72 LEDs.
pub fn argb_gen2_a1_reports(
    channels: [&[Rgb8]; GEN2_CHANNEL_COUNT],
) -> Result<Vec<OutputReport<REPORT_LEN>>, ProtocolError> {
    for (channel, colors) in channels.iter().enumerate() {
        if colors.len() > GEN2_CHANNEL_MAX_LEDS {
            return Err(ProtocolError::ChannelLedCount {
                channel,
                max: GEN2_CHANNEL_MAX_LEDS,
                actual: colors.len(),
            });
        }
    }
    let mut reports = Vec::new();
    for (channel, colors) in channels.iter().enumerate() {
        reports.extend(channel_reports(channel, colors));
    }
    Ok(reports)
}

/// # Errors
///
/// Returns [`ApplyError::Protocol`] before any write when a channel has more than 72 LEDs.
///
/// Does not sleep. Hardware updates need [`GEN2_PACKET_GAP_MS`] between these
/// reports and an extra [`GEN2_CHANNEL_GAP_MS`] after each channel.
pub fn apply_argb_gen2_a1<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    channels: [&[Rgb8]; GEN2_CHANNEL_COUNT],
) -> Result<(), ApplyError<W::Error>> {
    write_reports(writer, &argb_gen2_a1_reports(channels)?)
}
