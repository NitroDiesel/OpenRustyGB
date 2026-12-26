//! Color and mode reports for the `Lian Li` controllers.
//!
//! The Uni Hub SL color write passes `sizeof` of the pointer, not the allocation.
//! This crate records that length and does not sleep the native 5 ms gaps.

use std::fmt;
use std::mem::size_of;

use openrustygb_domain::Rgb8;

const STRIMER_LEN: usize = 255;
const STRIMER_SPEED: [u8; 5] = [0x02, 0x01, 0x00, 0xFE, 0xFF];
const STRIMER_BRIGHTNESS: [u8; 5] = [0x08, 0x03, 0x02, 0x01, 0x00];
const HUB_LED_ACTION: [u16; 4] = [0xE300, 0xE3C0, 0xE480, 0xE540];
const HUB_FAN_OFFSET: [u8; 4] = [0x00, 0x10, 0x20, 0x30];
const AL10_LED_ACTION: [u16; 4] = [0xE500, 0xE5F0, 0xE6E0, 0xE7D0];
const AL10_ACTION: u16 = 0xE020;

/// Rejected before a report or control transfer is returned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// The channel is outside the controller's table.
    Channel,
    /// The color list does not fit the report.
    ColorCount,
    /// The speed or brightness index is outside the native table.
    Index,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Channel => "Lian Li channel is outside the controller table",
            Self::ColorCount => "Lian Li color count does not fit the report",
            Self::Index => "Lian Li speed or brightness index is outside the table",
        })
    }
}

impl std::error::Error for PrepareError {}

/// The transport rejected a report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyError {
    /// The report was not built.
    Prepare(PrepareError),
    /// The transport returned an error. No successful write is claimed.
    Transport,
}

impl fmt::Display for ApplyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prepare(error) => error.fmt(formatter),
            Self::Transport => formatter.write_str("Lian Li report was not accepted"),
        }
    }
}

impl std::error::Error for ApplyError {}

/// A vendor control OUT transfer. Request type `40`, request `80`, value 0, timeout 1000 ms.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ControlWrite {
    /// `bmRequestType`.
    pub request_type: u8,
    /// `bRequest`.
    pub request: u8,
    /// `wValue`.
    pub value: u16,
    /// `wIndex`.
    pub index: u16,
    /// Transfer payload.
    pub data: Vec<u8>,
    /// Timeout in milliseconds.
    pub timeout_ms: u32,
}

/// Universal-screen bulk packets. Endpoint 1, timeout 25 ms.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScreenUpdate {
    /// Bulk OUT endpoint.
    pub endpoint: u8,
    /// Timeout in milliseconds.
    pub timeout_ms: u32,
    /// 64-byte packets. Later packets keep bytes that the shorter tail does not overwrite.
    pub packets: Vec<[u8; 64]>,
}

/// Uni Hub SL color buffer and the length `hid_write` actually passes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SlColor {
    /// Allocated report, header plus the 192-byte color body.
    pub buffer: Vec<u8>,
    /// Native write length: `sizeof` of the pointer.
    pub write_len: usize,
}

/// Output reports used by the apply test.
pub trait ReportSink {
    /// # Errors
    /// The output report was not accepted.
    fn write_output(&mut self, bytes: &[u8]) -> Result<(), SinkError>;
}

/// The transport rejected a report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SinkError;

impl fmt::Display for SinkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Lian Li transport rejected the report")
    }
}

impl std::error::Error for SinkError {}

fn vendor_out(index: u16, data: Vec<u8>) -> ControlWrite {
    ControlWrite {
        request_type: 0x40,
        request: 0x80,
        value: 0,
        index,
        data,
        timeout_ms: 1000,
    }
}

fn scale_byte(value: u8, scale: f32) -> u8 {
    let scaled = f32::from(value) * scale;
    if !scaled.is_finite() || scaled <= 0.0 {
        return 0;
    }
    if scaled >= 255.0 {
        return 255;
    }
    let mut whole = 0u8;
    let mut cursor = 0.0_f32;
    while cursor + 1.0 <= scaled {
        cursor += 1.0;
        whole = whole.saturating_add(1);
    }
    whole
}

/// Uni Hub color control transfer. Colors are stored red, blue, green. A list longer than 64 is clamped.
///
/// # Errors
/// Channel 4 and above are rejected before a transfer is built.
pub fn hub_color(channel: usize, colors: &[Rgb8]) -> Result<ControlWrite, PrepareError> {
    let Some(&index) = HUB_LED_ACTION.get(channel) else {
        return Err(PrepareError::Channel);
    };
    let mut data = vec![0u8; 192];
    for (slot, color) in colors.iter().take(64).enumerate() {
        let at = slot * 3;
        data[at] = color.r;
        data[at + 1] = color.b;
        data[at + 2] = color.g;
    }
    Ok(vendor_out(index, data))
}

/// Uni Hub commit. The payload is the single byte `01`.
#[must_use]
pub fn hub_commit(index: u16) -> ControlWrite {
    vendor_out(index, vec![0x01])
}

/// Uni Hub fan-count packet. A stored count of `FF` is sent as one fan, but that remap is only this byte.
#[must_use]
pub fn hub_fan_count(channel: usize, fan_count: u8) -> Option<[u8; 2]> {
    let offset = *HUB_FAN_OFFSET.get(channel)?;
    let sent = if fan_count == 0xFF { 0x00 } else { fan_count };
    Some([0x32, offset | sent])
}

/// AL10 initialization. The native code writes `43` and then overwrites it with `01`.
#[must_use]
pub fn al10_init() -> [u8; 16] {
    let mut packet = [0u8; 16];
    packet[0x0F] = 0x01;
    packet
}

/// AL10 fan-count packet. There is no commit after this transfer.
#[must_use]
pub fn al10_fan_count(channel: u8, fan_count: u8) -> [u8; 16] {
    let sent = if fan_count == 0xFF { 0x00 } else { fan_count };
    let mut packet = [0u8; 16];
    packet[0x01] = 0x40;
    packet[0x02] = channel.wrapping_add(1);
    packet[0x03] = sent.wrapping_add(1);
    packet[0x0F] = 0x01;
    packet
}

/// AL10 fan-body colors. Eight colors are copied from color index `fan_idx * 20`.
///
/// # Errors
/// A channel or fan index outside the native loop is rejected first.
pub fn al10_fan_colors(
    channel: usize,
    fan_idx: usize,
    colors: &[Rgb8],
) -> Result<ControlWrite, PrepareError> {
    let Some(&action) = AL10_LED_ACTION.get(channel) else {
        return Err(PrepareError::Channel);
    };
    if fan_idx > 3 {
        return Err(PrepareError::Channel);
    }
    let start = fan_idx * 20;
    let mut data = vec![0u8; 24];
    for slot in 0..8 {
        if let Some(color) = colors.get(start + slot) {
            let at = slot * 3;
            data[at] = color.r;
            data[at + 1] = color.b;
            data[at + 2] = color.g;
        }
    }
    let index = action.wrapping_add(u16::try_from(60 * fan_idx).unwrap_or(u16::MAX));
    Ok(vendor_out(index, data))
}

/// AL10 action address used by the mode packet: `E020 + channel * 32`.
#[must_use]
pub fn al10_mode_index(channel: u8) -> u16 {
    AL10_ACTION.wrapping_add(u16::from(channel).wrapping_mul(32))
}

/// Screen bulk packets. A count above 255 is rejected because the native offset is one byte.
///
/// # Errors
/// More than 255 colors is rejected before a packet is built.
pub fn screen_packets(colors: &[Rgb8]) -> Result<ScreenUpdate, PrepareError> {
    if colors.len() > 255 {
        return Err(PrepareError::ColorCount);
    }
    let mut packets = Vec::new();
    let mut packet = [0u8; 64];
    let mut offset = 0u8;
    loop {
        packet[0] = 0x11;
        packet[1] = offset;
        packet[2] = 0;
        packet[3] = 0;
        let mut leds = 20usize;
        let remaining = colors.len() - usize::from(offset);
        if remaining < leds {
            leds = remaining;
        }
        for led in 0..leds {
            let color = colors[usize::from(offset) + led];
            let at = 4 + led * 3;
            packet[at] = color.r;
            packet[at + 1] = color.g;
            packet[at + 2] = color.b;
        }
        offset = offset.wrapping_add(u8::try_from(leds).unwrap_or(u8::MAX));
        packets.push(packet);
        if usize::from(offset) >= colors.len() {
            break;
        }
    }
    Ok(ScreenUpdate {
        endpoint: 1,
        timeout_ms: 25,
        packets,
    })
}

/// Strimer direct colors. Order is red, blue, green.
///
/// # Errors
/// 85 or more colors would write past the 255-byte report.
pub fn strimer_direct(zone: u8, colors: &[Rgb8]) -> Result<[u8; STRIMER_LEN], PrepareError> {
    if colors.len() >= 85 {
        return Err(PrepareError::ColorCount);
    }
    let mut buffer = [0u8; STRIMER_LEN];
    buffer[0] = 0xE0;
    buffer[1] = 0x30 | zone;
    for (index, color) in colors.iter().enumerate() {
        let offset = 3 * index + 2;
        buffer[offset] = color.r;
        buffer[offset + 1] = color.b;
        buffer[offset + 2] = color.g;
    }
    Ok(buffer)
}

/// Strimer mode. Direction 0 writes 1. Every other direction writes 0.
///
/// # Errors
/// A speed or brightness index of 5 or more is rejected before a report.
pub fn strimer_mode(
    mode: u8,
    zone: u8,
    speed: usize,
    brightness: usize,
    direction: u8,
) -> Result<[u8; STRIMER_LEN], PrepareError> {
    let (Some(&speed_byte), Some(&bright_byte)) =
        (STRIMER_SPEED.get(speed), STRIMER_BRIGHTNESS.get(brightness))
    else {
        return Err(PrepareError::Index);
    };
    let mut buffer = [0u8; STRIMER_LEN];
    buffer[0] = 0xE0;
    buffer[1] = 0x10 | zone;
    buffer[2] = mode;
    buffer[3] = speed_byte;
    buffer[4] = u8::from(direction == 0);
    buffer[5] = bright_byte;
    Ok(buffer)
}

/// Strimer apply report.
#[must_use]
pub fn strimer_apply() -> [u8; STRIMER_LEN] {
    let mut buffer = [0u8; STRIMER_LEN];
    buffer[0] = 0xE0;
    buffer[1] = 0x2C;
    buffer[2] = 0x0F;
    buffer[3] = 0xFF;
    buffer
}

/// GA II static color. Mode is 3, both rings, and the two colors are red, green, blue.
#[must_use]
pub fn gaii_static(brightness: u8, first: Rgb8, second: Rgb8) -> [u8; 64] {
    let mut buffer = [0u8; 64];
    buffer[0] = 0x01;
    buffer[1] = 0x83;
    buffer[5] = 0x13;
    buffer[6] = 2;
    buffer[7] = 3;
    buffer[8] = brightness;
    buffer[0x0A] = first.r;
    buffer[0x0B] = first.g;
    buffer[0x0C] = first.b;
    buffer[0x0D] = second.r;
    buffer[0x0E] = second.g;
    buffer[0x0F] = second.b;
    buffer
}

/// GA II rainbow. Direction is stored at byte `16`.
#[must_use]
pub fn gaii_rainbow(brightness: u8, speed: u8, direction: u8) -> [u8; 64] {
    let mut buffer = [0u8; 64];
    buffer[0] = 0x01;
    buffer[1] = 0x83;
    buffer[5] = 0x13;
    buffer[6] = 2;
    buffer[7] = 1;
    buffer[8] = brightness;
    buffer[9] = speed;
    buffer[0x16] = direction;
    buffer
}

fn sl_speed(speed: u8) -> u8 {
    match speed {
        0 => 0x02,
        1 => 0x01,
        3 => 0xFF,
        4 => 0xFE,
        _ => 0x00,
    }
}

fn sl_brightness(brightness: u8) -> u8 {
    match brightness {
        0 => 0x08,
        1 => 0x03,
        2 => 0x02,
        3 => 0x01,
        _ => 0x00,
    }
}

fn sl_direction(direction: u8) -> u8 {
    u8::from(direction == 1)
}

/// Uni Hub SL mode report. Unknown speed becomes the 50% byte. Unknown brightness becomes the 100% byte.
#[must_use]
pub fn sl_mode(channel: u8, mode: u8, speed: u8, direction: u8, brightness: u8) -> [u8; 11] {
    let mut buffer = [0u8; 11];
    buffer[0] = 0xE0;
    buffer[1] = 0x10_u8.wrapping_add(channel);
    buffer[2] = mode;
    buffer[3] = sl_speed(speed);
    buffer[4] = sl_direction(direction);
    buffer[5] = sl_brightness(brightness);
    buffer
}

/// Uni Hub SL activate report.
#[must_use]
pub fn sl_activate(channel: u8, num_fans: u32) -> [u8; 11] {
    let mut buffer = [0u8; 11];
    buffer[0] = 0xE0;
    buffer[1] = 0x10;
    buffer[2] = 0x32;
    buffer[3] = u8::try_from((u32::from(channel) * 0x10 + num_fans) & 0xFF).unwrap_or(u8::MAX);
    buffer
}

/// Uni Hub SL per-LED colors. Merged mode ignores every channel after the first.
///
/// # Errors
/// A merged channel above 0 is rejected before a buffer is returned.
pub fn sl_color(
    channel: u8,
    colors: &[Rgb8],
    merged: bool,
    scale: f32,
) -> Result<SlColor, PrepareError> {
    if merged && channel > 0 {
        return Err(PrepareError::Channel);
    }
    let mut body = vec![0u8; 192];
    for (fan, color) in colors.iter().take(4).enumerate() {
        let red = scale_byte(color.r, scale);
        let green = scale_byte(color.g, scale);
        let blue = scale_byte(color.b, scale);
        for led in 0..16 {
            let at = (fan * 16 + led) * 3;
            body[at] = red;
            body[at + 1] = blue;
            body[at + 2] = green;
        }
    }
    let mut buffer = Vec::with_capacity(194);
    buffer.push(0xE0);
    buffer.push(0x30_u8.wrapping_add(channel));
    buffer.extend(body);
    Ok(SlColor {
        buffer,
        write_len: size_of::<usize>(),
    })
}

/// AL color report. `fan_or_edge` is 0 for the fan body and 1 for the edge.
///
/// # Errors
/// More than 48 colors would write past the 146-byte report.
pub fn al_color(
    channel: u8,
    fan_or_edge: u8,
    colors: &[Rgb8],
    scale: f32,
) -> Result<[u8; 146], PrepareError> {
    if colors.len() > 48 {
        return Err(PrepareError::ColorCount);
    }
    let mut buffer = [0u8; 146];
    buffer[0] = 0xE0;
    buffer[1] = 0x30_u8
        .wrapping_add(fan_or_edge)
        .wrapping_add(channel.wrapping_mul(2));
    for (index, color) in colors.iter().enumerate() {
        let at = 2 + index * 3;
        buffer[at] = scale_byte(color.r, scale);
        buffer[at + 1] = scale_byte(color.b, scale);
        buffer[at + 2] = scale_byte(color.g, scale);
    }
    Ok(buffer)
}

/// SL Infinity start. The fan count argument is ignored and byte 4 stays `04`.
#[must_use]
pub fn infinity_start(channel: u8) -> [u8; 65] {
    let mut buffer = [0u8; 65];
    buffer[0] = 0xE0;
    buffer[1] = 0x10;
    buffer[2] = 0x60;
    buffer[3] = 1 + channel / 2;
    buffer[4] = 0x04;
    buffer
}

/// SL V2 start. The fan count is added in the low nibble of byte 3.
#[must_use]
pub fn slv2_start(channel: u8, num_fans: u32) -> [u8; 353] {
    let mut buffer = [0u8; 353];
    buffer[0] = 0xE0;
    buffer[1] = 0x10;
    buffer[2] = 0x60;
    buffer[3] =
        u8::try_from((u32::from(channel) << 4).wrapping_add(num_fans) & 0xFF).unwrap_or(u8::MAX);
    buffer
}

/// Build an SL color report, then write only the native length.
///
/// # Errors
/// A merged channel above 0 is returned before the sink is called.
pub fn write_sl_color<S: ReportSink>(
    sink: &mut S,
    channel: u8,
    colors: &[Rgb8],
    merged: bool,
    scale: f32,
) -> Result<(), ApplyError> {
    let packet = sl_color(channel, colors, merged, scale).map_err(ApplyError::Prepare)?;
    let end = packet.write_len.min(packet.buffer.len());
    sink.write_output(&packet.buffer[..end])
        .map_err(|_| ApplyError::Transport)
}

#[cfg(test)]
mod tests {
    use std::mem::size_of;

    use openrustygb_domain::Rgb8;

    use super::{
        ApplyError, PrepareError, ReportSink, al_color, al10_fan_colors, al10_fan_count, al10_init,
        gaii_rainbow, gaii_static, hub_color, hub_fan_count, infinity_start, screen_packets,
        sl_color, sl_mode, slv2_start, strimer_direct, strimer_mode, write_sl_color,
    };

    fn rgb(r: u8, g: u8, b: u8) -> Rgb8 {
        Rgb8 { r, g, b }
    }

    struct Sink {
        calls: u32,
        last_len: usize,
        fail: bool,
    }

    impl ReportSink for Sink {
        fn write_output(&mut self, bytes: &[u8]) -> Result<(), super::SinkError> {
            self.calls += 1;
            self.last_len = bytes.len();
            if self.fail {
                Err(super::SinkError)
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn hub_and_al10_control_transfers_keep_rbg_and_the_overwritten_init_byte() {
        let color = rgb(0x11, 0x22, 0x33);
        assert_eq!(hub_color(4, &[color]), Err(PrepareError::Channel));
        let transfer = hub_color(0, &[color]).unwrap();
        assert_eq!(transfer.request_type, 0x40);
        assert_eq!(transfer.request, 0x80);
        assert_eq!(transfer.index, 0xE300);
        assert_eq!(transfer.timeout_ms, 1000);
        assert_eq!(&transfer.data[..3], &[0x11, 0x33, 0x22]);
        assert_eq!(transfer.data.len(), 192);
        assert_eq!(hub_fan_count(1, 0xFF), Some([0x32, 0x10]));
        assert_eq!(hub_fan_count(4, 0), None);
        let init = al10_init();
        assert_eq!(init[0x0F], 0x01);
        assert!(!init.contains(&0x43));
        assert_eq!(super::al10_mode_index(1), 0xE040);
        let fans = al10_fan_count(0, 0x03);
        assert_eq!(fans[1], 0x40);
        assert_eq!(fans[2], 1);
        assert_eq!(fans[3], 4);
        let mut colors = vec![Rgb8::BLACK; 80];
        colors[0] = color;
        let fan = al10_fan_colors(0, 0, &colors).unwrap();
        assert_eq!(fan.index, 0xE500);
        assert_eq!(&fan.data[..3], &[0x11, 0x33, 0x22]);
        assert!(al10_fan_colors(0, 4, &colors).is_err());
    }

    #[test]
    fn screen_keeps_leftover_bytes_and_strimer_rejects_a_long_zone() {
        let mut colors = Vec::new();
        for index in 0..21 {
            colors.push(rgb(index, index.wrapping_add(1), index.wrapping_add(2)));
        }
        assert!(screen_packets(&[rgb(1, 2, 3); 256]).is_err());
        let update = screen_packets(&colors).unwrap();
        assert_eq!(update.endpoint, 1);
        assert_eq!(update.timeout_ms, 25);
        assert_eq!(update.packets.len(), 2);
        assert_eq!(update.packets[0][4], 0);
        assert_eq!(update.packets[1][1], 20);
        assert_eq!(update.packets[1][4], 20);
        assert_eq!(update.packets[1][7], 1);
        let direct = strimer_direct(0x01, &[rgb(0x10, 0x20, 0x30)]).unwrap();
        assert_eq!(direct[0], 0xE0);
        assert_eq!(direct[1], 0x31);
        assert_eq!(&direct[2..5], &[0x10, 0x30, 0x20]);
        assert!(strimer_direct(0, &[rgb(1, 2, 3); 85]).is_err());
        let mode = strimer_mode(0x05, 0, 4, 0, 0).unwrap();
        assert_eq!(mode[3], 0xFF);
        assert_eq!(mode[4], 1);
        assert_eq!(mode[5], 0x08);
        assert_eq!(strimer_mode(0, 0, 5, 0, 1), Err(PrepareError::Index));
        let other = strimer_mode(0x05, 0, 0, 4, 2).unwrap();
        assert_eq!(other[4], 0);
    }

    #[test]
    fn gaii_sl_and_infinity_packets_keep_the_native_quirks() {
        let first = rgb(1, 2, 3);
        let second = rgb(4, 5, 6);
        let static_mode = gaii_static(4, first, second);
        assert_eq!(static_mode[1], 0x83);
        assert_eq!(static_mode[5], 0x13);
        assert_eq!(static_mode[6], 2);
        assert_eq!(static_mode[7], 3);
        assert_eq!(&static_mode[0x0A..0x10], &[1, 2, 3, 4, 5, 6]);
        let rainbow = gaii_rainbow(1, 2, 1);
        assert_eq!(rainbow[7], 1);
        assert_eq!(rainbow[9], 2);
        assert_eq!(rainbow[0x16], 1);
        let mode = sl_mode(1, 0x01, 4, 1, 0);
        assert_eq!(&mode[..6], &[0xE0, 0x11, 0x01, 0xFE, 0x01, 0x08]);
        let color = sl_color(0, &[first], false, 1.0).unwrap();
        assert_eq!(color.write_len, size_of::<usize>());
        assert!(color.write_len < color.buffer.len());
        assert_eq!(&color.buffer[..5], &[0xE0, 0x30, 1, 3, 2]);
        assert_eq!(sl_color(1, &[first], true, 1.0), Err(PrepareError::Channel));
        let mut sink = Sink {
            calls: 0,
            last_len: 0,
            fail: true,
        };
        assert_eq!(
            write_sl_color(&mut sink, 2, &[first], true, 1.0),
            Err(ApplyError::Prepare(PrepareError::Channel))
        );
        assert_eq!(sink.calls, 0);
        assert_eq!(
            write_sl_color(&mut sink, 0, &[first], false, 1.0),
            Err(ApplyError::Transport)
        );
        assert_eq!(sink.calls, 1);
        assert_eq!(sink.last_len, size_of::<usize>());
        let infinity = infinity_start(3);
        assert_eq!(infinity[3], 2);
        assert_eq!(infinity[4], 0x04);
        let v2 = slv2_start(1, 2);
        assert_eq!(v2.len(), 353);
        assert_eq!(v2[3], 0x12);
        let edge = al_color(0, 1, &[first], 0.5).unwrap();
        assert_eq!(edge[1], 0x31);
        assert_eq!(&edge[2..5], &[0, 1, 1]);
        assert!(al_color(0, 0, &[first; 49], 1.0).is_err());
    }
}
