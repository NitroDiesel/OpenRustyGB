//! Direct and effect reports for the Aura `USB` controllers.

use std::fmt;

use openrustygb_domain::Rgb8;

const PACKET: usize = 65;
const LEDS_PER_PACKET: usize = 0x14;
const PINK_LTD: u16 = 0x18CD;

/// Rejected before a report is returned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// The color list does not fit the report.
    ColorCount,
    /// A shift or mask does not fit the native width.
    Range,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ColorCount => "Aura color count does not fit the report",
            Self::Range => "Aura LED range does not fit the report",
        })
    }
}

impl std::error::Error for PrepareError {}

/// The transport rejected a report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyError {
    /// The report was not built.
    Prepare(PrepareError),
    /// The transport returned an error.
    Transport,
}

impl fmt::Display for ApplyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prepare(error) => error.fmt(formatter),
            Self::Transport => formatter.write_str("Aura report was not accepted"),
        }
    }
}

impl std::error::Error for ApplyError {}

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
        formatter.write_str("Aura transport rejected the report")
    }
}

impl std::error::Error for SinkError {}

fn led_count_byte(len: usize) -> u8 {
    u8::try_from(len & 0xFF).unwrap_or(0)
}

/// Addressable and motherboard direct packets. The count argument is one byte, so 256 colors become a count of 0.
/// The last packet sets bit 7 of the device byte. Each packet holds 20 colors.
#[must_use]
pub fn direct_packets(device: u8, colors: &[Rgb8]) -> Vec<[u8; PACKET]> {
    let led_count = usize::from(led_count_byte(colors.len()));
    let mut packets = Vec::new();
    let mut offset = 0usize;
    loop {
        let mut sent = LEDS_PER_PACKET;
        if offset + sent > led_count {
            sent = led_count - offset;
        }
        let apply = offset + sent == led_count;
        let mut packet = [0u8; PACKET];
        packet[0] = 0xEC;
        packet[1] = 0x40;
        packet[2] = device | if apply { 0x80 } else { 0 };
        packet[3] = u8::try_from(offset).unwrap_or(u8::MAX);
        packet[4] = u8::try_from(sent).unwrap_or(u8::MAX);
        for led in 0..sent {
            let color = colors[offset + led];
            let at = 5 + led * 3;
            packet[at] = color.r;
            packet[at + 1] = color.g;
            packet[at + 2] = color.b;
        }
        packets.push(packet);
        offset += sent;
        if apply {
            break;
        }
    }
    packets
}

/// Addressable effect report. Command `3B`.
#[must_use]
pub fn addressable_effect(channel: u8, mode: u8, color: Rgb8) -> [u8; PACKET] {
    let mut packet = [0u8; PACKET];
    packet[0] = 0xEC;
    packet[1] = 0x3B;
    packet[2] = channel;
    packet[4] = mode;
    packet[5] = color.r;
    packet[6] = color.g;
    packet[7] = color.b;
    packet
}

/// Motherboard effect report. Direct mode is `FF` and the caller skips the color report.
#[must_use]
pub fn mainboard_effect(channel: u8, mode: u8, shutdown: bool) -> [u8; PACKET] {
    let mut packet = [0u8; PACKET];
    packet[0] = 0xEC;
    packet[1] = 0x35;
    packet[2] = channel;
    packet[4] = u8::from(shutdown);
    packet[5] = mode;
    packet
}

/// Motherboard effect color. The mask is `((1 << count) - 1) << start`, stored big-endian.
///
/// # Errors
/// A count of 31 or more, or a copy that would pass the 65-byte report, is rejected first.
pub fn mainboard_color(
    start: u8,
    count: u8,
    color: Rgb8,
    shutdown: bool,
) -> Result<[u8; PACKET], PrepareError> {
    if count >= 31 {
        return Err(PrepareError::Range);
    }
    let start_at = usize::from(start) * 3;
    let bytes = usize::from(count) * 3;
    if 5 + start_at + bytes > PACKET {
        return Err(PrepareError::Range);
    }
    if start >= 32 {
        return Err(PrepareError::Range);
    }
    let shifted = ((1u32 << u32::from(count)) - 1) << u32::from(start);
    let low = shifted & 0xFFFF;
    let mut packet = [0u8; PACKET];
    packet[0] = 0xEC;
    packet[1] = 0x36;
    packet[2] = u8::try_from(low >> 8).unwrap_or(u8::MAX);
    packet[3] = u8::try_from(low & 0xFF).unwrap_or(u8::MAX);
    packet[4] = u8::from(shutdown);
    for led in 0..usize::from(count) {
        let at = 5 + start_at + led * 3;
        packet[at] = color.r;
        packet[at + 1] = color.g;
        packet[at + 2] = color.b;
    }
    Ok(packet)
}

/// Motherboard commit. Byte 2 is `55`.
#[must_use]
pub fn mainboard_commit() -> [u8; PACKET] {
    let mut packet = [0u8; PACKET];
    packet[0] = 0xEC;
    packet[1] = 0x3F;
    packet[2] = 0x55;
    packet
}

/// Keyboard frame packets. A short packet fills the rest of the 15-frame window with `FF`.
/// The apply step is a `HID` read, so it is not a packet here. An empty list sends nothing.
#[must_use]
pub fn keyboard_frames(frames: &[[u8; 4]]) -> Vec<[u8; PACKET]> {
    let frame_count = frames.len();
    if frame_count == 0 {
        return Vec::new();
    }
    let packet_count = frame_count / 15 + usize::from(!frame_count.is_multiple_of(15));
    let mut packets = Vec::new();
    let mut remaining_mark = u8::try_from(packet_count * 15).unwrap_or(u8::MAX);
    let mut sent = 0usize;
    for packet_idx in 0..packet_count {
        let mut packet = [0u8; PACKET];
        packet[1] = 0xC0;
        packet[2] = 0x81;
        packet[3] = remaining_mark;
        let left = frame_count - sent;
        let take = left.min(15);
        if take < 15 {
            for byte in &mut packet[5 + take * 4..5 + 60] {
                *byte = 0xFF;
            }
        }
        for (index, frame) in frames[packet_idx * 15..packet_idx * 15 + take]
            .iter()
            .enumerate()
        {
            let at = 5 + index * 4;
            packet[at..at + 4].copy_from_slice(frame);
        }
        packets.push(packet);
        remaining_mark = remaining_mark.wrapping_sub(0x0F);
        sent += 0x0F;
    }
    packets
}

/// TUF keyboard direct packets. K1 and K5 store a zero LED index. An empty list sends nothing.
#[must_use]
pub fn tuf_leds(per_led: bool, leds: &[(u8, Rgb8)]) -> Vec<[u8; PACKET]> {
    if leds.is_empty() {
        return Vec::new();
    }
    let mut packets = Vec::new();
    for chunk in leds.chunks(15) {
        let mut packet = [0u8; PACKET];
        packet[1] = 0xC0;
        packet[2] = 0x81;
        packet[3] = u8::try_from(chunk.len()).unwrap_or(u8::MAX);
        for (index, (led, color)) in chunk.iter().enumerate() {
            let at = index * 4 + 5;
            packet[at] = if per_led { *led } else { 0 };
            packet[at + 1] = color.r;
            packet[at + 2] = color.g;
            packet[at + 3] = color.b;
        }
        packets.push(packet);
    }
    packets
}

/// Fields of an Aura mouse mode report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MouseMode {
    /// Product id. `18CD` uses the wider layout.
    pub product: u16,
    /// Zone byte.
    pub zone: u8,
    /// Mode byte.
    pub mode: u8,
    /// First color.
    pub color: Rgb8,
    /// Direction byte.
    pub direction: u8,
    /// Random-color flag.
    pub random: bool,
    /// Speed byte.
    pub speed: u8,
    /// Brightness byte.
    pub brightness: u8,
}

/// Aura mouse mode packet. Product `18CD` leaves room for a second color that stays zero.
#[must_use]
pub fn mouse_mode(settings: MouseMode) -> [u8; PACKET] {
    let mut packet = [0u8; PACKET];
    packet[1] = 0x51;
    packet[2] = 0x28;
    packet[3] = settings.zone;
    packet[5] = settings.mode;
    packet[6] = settings.brightness;
    if settings.product == PINK_LTD {
        packet[8] = settings.color.r;
        packet[9] = settings.color.g;
        packet[10] = settings.color.b;
        packet[14] = settings.direction;
        packet[15] = u8::from(settings.random);
        packet[16] = settings.speed;
    } else {
        packet[7] = settings.color.r;
        packet[8] = settings.color.g;
        packet[9] = settings.color.b;
        packet[10] = settings.direction;
        packet[11] = u8::from(settings.random);
        packet[12] = settings.speed;
    }
    packet
}

/// Aura mouse save. Command `50 03`.
#[must_use]
pub fn mouse_save() -> [u8; PACKET] {
    let mut packet = [0u8; PACKET];
    packet[1] = 0x50;
    packet[2] = 0x03;
    packet
}

/// Aura mouse direct packets. Five colors per report.
#[must_use]
pub fn mouse_direct(colors: &[Rgb8]) -> Vec<[u8; PACKET]> {
    let mut packets = Vec::new();
    let mut offset = 0usize;
    while offset < colors.len() {
        let sent = (colors.len() - offset).min(5);
        let mut packet = [0u8; PACKET];
        packet[1] = 0x51;
        packet[2] = 0x29;
        packet[3] = u8::try_from(sent).unwrap_or(u8::MAX);
        packet[5] = u8::try_from(offset).unwrap_or(u8::MAX);
        for (index, color) in colors[offset..offset + sent].iter().enumerate() {
            let at = 6 + index * 3;
            packet[at] = color.r;
            packet[at + 1] = color.g;
            packet[at + 2] = color.b;
        }
        packets.push(packet);
        offset += 5;
    }
    packets
}

/// Strix LC direct colors. Three timing bytes `77 10 F3` follow the colors.
///
/// # Errors
/// 20 or more colors would write past the 65-byte report.
pub fn strix_direct(colors: &[Rgb8]) -> Result<[u8; PACKET], PrepareError> {
    if colors.len() >= 20 {
        return Err(PrepareError::ColorCount);
    }
    let mut packet = [0u8; PACKET];
    packet[0] = 0xEC;
    packet[1] = 0x40;
    packet[3] = 0xFF;
    packet[4] = u8::try_from(colors.len()).unwrap_or(u8::MAX);
    for (index, color) in colors.iter().enumerate() {
        let at = 5 + index * 3;
        packet[at] = color.r;
        packet[at + 1] = color.g;
        packet[at + 2] = color.b;
    }
    let timing = 5 + colors.len() * 3;
    packet[timing] = 0x77;
    packet[timing + 1] = 0x10;
    packet[timing + 2] = 0xF3;
    Ok(packet)
}

/// Strix LC mode report. Command `3B`.
#[must_use]
pub fn strix_mode(mode: u8, color: Rgb8, direction: u8, speed: u8) -> [u8; PACKET] {
    let mut packet = [0u8; PACKET];
    packet[0] = 0xEC;
    packet[1] = 0x3B;
    packet[3] = mode;
    packet[4] = color.r;
    packet[5] = color.g;
    packet[6] = color.b;
    packet[7] = direction;
    packet[8] = speed;
    packet
}

/// Ryuo and Ryujin direct colors. Byte 2 is `80`.
///
/// # Errors
/// 21 or more colors would write past the 65-byte report.
pub fn ryuo_direct(colors: &[Rgb8]) -> Result<[u8; PACKET], PrepareError> {
    if colors.len() >= 21 {
        return Err(PrepareError::ColorCount);
    }
    let mut packet = [0u8; PACKET];
    packet[0] = 0xEC;
    packet[1] = 0x40;
    packet[2] = 0x80;
    packet[4] = u8::try_from(colors.len()).unwrap_or(u8::MAX);
    for (index, color) in colors.iter().enumerate() {
        let at = 5 + index * 3;
        packet[at] = color.r;
        packet[at + 1] = color.g;
        packet[at + 2] = color.b;
    }
    Ok(packet)
}

/// Ryuo and Ryujin mode report. Program id `22` sits before the mode.
#[must_use]
pub fn ryuo_mode(mode: u8, color: Rgb8, direction: u8, speed: u8) -> [u8; PACKET] {
    let mut packet = [0u8; PACKET];
    packet[0] = 0xEC;
    packet[1] = 0x3B;
    packet[3] = 0x22;
    packet[4] = mode;
    packet[5] = color.r;
    packet[6] = color.g;
    packet[7] = color.b;
    packet[8] = direction;
    packet[9] = speed;
    packet
}

/// Monitor LED feature reports. `XG279Q` starts at address 0. The other monitors start at 16.
/// The channel order is red, then blue, then green.
#[must_use]
pub fn monitor_led(product: u16, led: u8, color: Rgb8) -> [[u8; 8]; 3] {
    let origin: u8 = if product == 0x1919 { 0 } else { 16 };
    let base = origin.wrapping_add(led.wrapping_mul(3));
    let mut reports = [[0u8; 8]; 3];
    for (step, value) in [color.r, color.b, color.g].into_iter().enumerate() {
        reports[step][0] = 0x03;
        reports[step][1] = 0x02;
        reports[step][2] = 0xA1;
        reports[step][3] = 0x80;
        reports[step][4] = base.wrapping_add(u8::try_from(step).unwrap_or(0));
        reports[step][5] = value;
    }
    reports
}

/// Begin reports for the PG32UQ, XG32VC and XG32VQ. Other monitors send nothing here.
#[must_use]
pub fn monitor_begin(product: u16) -> Option<[[u8; 8]; 2]> {
    if !matches!(product, 0x19B9 | 0x1968 | 0x186E) {
        return None;
    }
    let mut reports = [[0u8; 8]; 2];
    for (index, address) in [0x20u8, 0x30].into_iter().enumerate() {
        reports[index][0] = 0x03;
        reports[index][1] = 0x02;
        reports[index][2] = 0xA1;
        reports[index][3] = 0x80;
        reports[index][4] = address;
    }
    Some(reports)
}

/// Monitor apply feature report.
#[must_use]
pub fn monitor_apply() -> [u8; 8] {
    let mut packet = [0u8; 8];
    packet[0] = 0x03;
    packet[1] = 0x02;
    packet[2] = 0xA1;
    packet[3] = 0x80;
    packet[4] = 0xA0;
    packet[5] = 0x01;
    packet
}

/// Balteus direct colors. The native loop reads 15 colors.
///
/// # Errors
/// Fewer than 15 colors is rejected before a report.
pub fn mousemat_direct(colors: &[Rgb8]) -> Result<[u8; PACKET], PrepareError> {
    if colors.len() < 15 {
        return Err(PrepareError::ColorCount);
    }
    let mut packet = [0u8; PACKET];
    packet[0] = 0xEE;
    packet[1] = 0xC0;
    packet[2] = 0x81;
    for (index, color) in colors.iter().take(15).enumerate() {
        let at = 5 + index * 4;
        packet[at + 1] = color.r;
        packet[at + 2] = color.g;
        packet[at + 3] = color.b;
    }
    Ok(packet)
}

/// Throne direct colors. The first write is 65 bytes even though the native buffer is 365.
///
/// # Errors
/// Fewer than 18 colors is rejected before either report.
pub fn headset_direct(colors: &[Rgb8]) -> Result<[[u8; PACKET]; 2], PrepareError> {
    if colors.len() < 18 {
        return Err(PrepareError::ColorCount);
    }
    let mut first = [0u8; PACKET];
    first[1] = 0xC0;
    first[2] = 0x81;
    for (index, color) in colors.iter().take(15).enumerate() {
        let at = 5 + index * 4;
        first[at + 1] = color.r;
        first[at + 2] = color.g;
        first[at + 3] = color.b;
    }
    let mut second = [0u8; PACKET];
    second[1] = 0xC0;
    second[2] = 0x81;
    second[3] = 0x01;
    for index in 0..3 {
        let at = 5 + index * 4;
        second[at + 1] = colors[index + 15].r;
        second[at + 2] = colors[index + 15].g;
        second[at + 3] = colors[index + 15].b;
    }
    Ok([first, second])
}

/// ROG Ally direct feature report.
///
/// # Errors
/// More than 20 colors would write past the 64-byte report.
pub fn ally_leds(colors: &[Rgb8]) -> Result<[u8; 64], PrepareError> {
    if colors.len() > 20 {
        return Err(PrepareError::ColorCount);
    }
    let mut packet = [0u8; 64];
    packet[0] = 0x5A;
    packet[1] = 0xD1;
    packet[2] = 0x08;
    packet[3] = 0x0C;
    for (index, color) in colors.iter().enumerate() {
        let at = index * 3 + 4;
        packet[at] = color.r;
        packet[at + 1] = color.g;
        packet[at + 2] = color.b;
    }
    Ok(packet)
}

/// ROG Ally mode. Two feature reports. The second color starts at byte 10, skipping byte 9.
#[must_use]
pub fn ally_mode(mode: u8, colors: &[Rgb8], speed: u8, direction: u8) -> [[u8; 64]; 2] {
    let mut first = [0u8; 64];
    first[0] = 0x5A;
    first[1] = 0xB3;
    first[3] = mode;
    if let Some(color) = colors.first() {
        first[4] = color.r;
        first[5] = color.g;
        first[6] = color.b;
    }
    first[7] = speed;
    first[8] = direction;
    if let Some(color) = colors.get(1) {
        first[0x0A] = color.r;
        first[0x0B] = color.g;
        first[0x0C] = color.b;
    }
    let mut second = [0u8; 64];
    second[0] = 0x5A;
    second[1] = 0xB5;
    [first, second]
}

/// ROG Ally initialization. The second report is the `ASUS Tech.Inc.` text.
#[must_use]
pub fn ally_init() -> [[u8; 64]; 2] {
    let mut first = [0u8; 64];
    first[0] = 0x5D;
    first[1] = 0xB9;
    let mut second = [0u8; 64];
    second[0] = 0x5D;
    second[1] = 0x41;
    second[2] = 0x53;
    second[3] = 0x55;
    second[4] = 0x53;
    second[5] = 0x20;
    second[6] = 0x54;
    second[7] = 0x65;
    second[8] = 0x63;
    second[9] = 0x68;
    second[0x0A] = 0x2E;
    second[0x0B] = 0x49;
    second[0x0C] = 0x6E;
    second[0x0D] = 0x63;
    second[0x0E] = 0x2E;
    [first, second]
}

/// ROG Ally brightness.
#[must_use]
pub fn ally_brightness(brightness: u8) -> [u8; 64] {
    let mut packet = [0u8; 64];
    packet[0] = 0x5A;
    packet[1] = 0xBA;
    packet[2] = 0xC5;
    packet[3] = 0xC4;
    packet[4] = brightness;
    packet
}

/// Spatha direct feature report. The loop always reads three colors.
///
/// # Errors
/// Fewer than three colors is rejected before a report.
pub fn spatha_direct(colors: &[Rgb8]) -> Result<[u8; 33], PrepareError> {
    if colors.len() < 3 {
        return Err(PrepareError::ColorCount);
    }
    let mut packet = [0u8; 33];
    packet[0] = 0x10;
    packet[2] = 0xF0;
    for (index, color) in colors.iter().take(3).enumerate() {
        let at = 4 + index * 3;
        packet[at] = color.r;
        packet[at + 1] = color.g;
        packet[at + 2] = color.b;
    }
    Ok(packet)
}

/// Build a Balteus direct report, then write it.
///
/// # Errors
/// A short color list is returned before the sink is called.
pub fn write_mousemat<S: ReportSink>(sink: &mut S, colors: &[Rgb8]) -> Result<(), ApplyError> {
    let packet = mousemat_direct(colors).map_err(ApplyError::Prepare)?;
    sink.write_output(&packet)
        .map_err(|_| ApplyError::Transport)
}

#[cfg(test)]
mod tests {
    use openrustygb_domain::Rgb8;

    use super::{
        ApplyError, PrepareError, ReportSink, addressable_effect, ally_init, ally_leds, ally_mode,
        direct_packets, headset_direct, keyboard_frames, mainboard_color, mainboard_effect,
        monitor_begin, monitor_led, mouse_direct, mouse_mode, ryuo_direct, spatha_direct,
        strix_direct, strix_mode, tuf_leds, write_mousemat,
    };

    fn rgb(r: u8, g: u8, b: u8) -> Rgb8 {
        Rgb8 { r, g, b }
    }

    struct Sink {
        calls: u32,
        fail: bool,
    }

    impl ReportSink for Sink {
        fn write_output(&mut self, _bytes: &[u8]) -> Result<(), super::SinkError> {
            self.calls += 1;
            if self.fail {
                Err(super::SinkError)
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn direct_packets_set_the_apply_bit_only_on_the_last_report() {
        let color = rgb(0x11, 0x22, 0x33);
        let one = direct_packets(0x01, &[color]);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0][0], 0xEC);
        assert_eq!(one[0][1], 0x40);
        assert_eq!(one[0][2], 0x81);
        assert_eq!(one[0][4], 1);
        assert_eq!(&one[0][5..8], &[0x11, 0x22, 0x33]);
        let split = direct_packets(0x02, &[color; 21]);
        assert_eq!(split.len(), 2);
        assert_eq!(split[0][2], 0x02);
        assert_eq!(split[0][4], 20);
        assert_eq!(split[1][2], 0x82);
        assert_eq!(split[1][3], 20);
        assert_eq!(split[1][4], 1);
        let wrapped = direct_packets(0, &[color; 256]);
        assert_eq!(wrapped[0][4], 0);
        assert_eq!(wrapped[0][2], 0x80);
        let effect = addressable_effect(3, 0x01, color);
        assert_eq!(effect[1], 0x3B);
        assert_eq!(&effect[5..8], &[0x11, 0x22, 0x33]);
    }

    #[test]
    fn mainboard_direct_skips_color_and_a_wide_mask_is_rejected_first() {
        let effect = mainboard_effect(1, 0xFF, false);
        assert_eq!(effect[1], 0x35);
        assert_eq!(effect[5], 0xFF);
        assert_eq!(effect[4], 0);
        assert_eq!(
            mainboard_color(0, 31, rgb(1, 2, 3), false),
            Err(PrepareError::Range)
        );
        let color = mainboard_color(0, 1, rgb(4, 5, 6), true).unwrap();
        assert_eq!(color[1], 0x36);
        assert_eq!(color[2], 0);
        assert_eq!(color[3], 1);
        assert_eq!(color[4], 1);
        assert_eq!(&color[5..8], &[4, 5, 6]);
    }

    #[test]
    fn keyboard_mouse_monitor_and_mat_reports_keep_their_quirks() {
        let frames = keyboard_frames(&[[0x0A, 1, 2, 3]]);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0][3], 15);
        assert_eq!(&frames[0][5..9], &[0x0A, 1, 2, 3]);
        assert_eq!(frames[0][9], 0xFF);
        assert_eq!(keyboard_frames(&[]).len(), 0);
        let tuf = tuf_leds(false, &[(7, rgb(9, 8, 7))]);
        assert_eq!(tuf[0][5], 0);
        assert_eq!(&tuf[0][6..9], &[9, 8, 7]);
        let per_led = tuf_leds(true, &[(7, rgb(9, 8, 7))]);
        assert_eq!(per_led[0][5], 7);
        let pink = mouse_mode(super::MouseMode {
            product: 0x18CD,
            zone: 1,
            mode: 1,
            color: rgb(1, 2, 3),
            direction: 0,
            random: true,
            speed: 4,
            brightness: 2,
        });
        assert_eq!(pink[8], 1);
        assert_eq!(pink[15], 1);
        let plain = mouse_mode(super::MouseMode {
            product: 0x1845,
            zone: 1,
            mode: 1,
            color: rgb(1, 2, 3),
            direction: 0,
            random: false,
            speed: 4,
            brightness: 2,
        });
        assert_eq!(plain[7], 1);
        assert_eq!(plain[11], 0);
        let xg = monitor_led(0x1919, 1, rgb(1, 2, 3));
        assert_eq!(xg[0][4], 3);
        assert_eq!(xg[0][5], 1);
        assert_eq!(xg[1][5], 3);
        assert_eq!(xg[2][5], 2);
        assert!(monitor_begin(0x1919).is_none());
        let begin = monitor_begin(0x19B9).unwrap();
        assert_eq!(monitor_begin(0x186E), monitor_begin(0x1968));
        assert_eq!(begin[0][4], 0x20);
        assert_eq!(begin[1][4], 0x30);
        let mut sink = Sink {
            calls: 0,
            fail: true,
        };
        assert_eq!(
            write_mousemat(&mut sink, &[rgb(1, 2, 3)]),
            Err(ApplyError::Prepare(PrepareError::ColorCount))
        );
        assert_eq!(sink.calls, 0);
        let mat = super::mousemat_direct(&[rgb(4, 5, 6); 15]).unwrap();
        assert_eq!(mat[0], 0xEE);
        assert_eq!(&mat[6..9], &[4, 5, 6]);
        assert_eq!(
            write_mousemat(&mut sink, &[rgb(4, 5, 6); 15]),
            Err(ApplyError::Transport)
        );
        assert_eq!(sink.calls, 1);
    }

    #[test]
    fn aio_ally_headset_and_spatha_reports_match_the_native_headers() {
        let color = rgb(1, 2, 3);
        assert!(strix_direct(&[color; 20]).is_err());
        let strix = strix_direct(&[color]).unwrap();
        assert_eq!(&strix[..5], &[0xEC, 0x40, 0x00, 0xFF, 1]);
        assert_eq!(&strix[5..8], &[1, 2, 3]);
        assert_eq!(&strix[8..11], &[0x77, 0x10, 0xF3]);
        let mode = strix_mode(0x01, color, 1, 0);
        assert_eq!(mode[1], 0x3B);
        assert_eq!(mode[3], 0x01);
        assert!(ryuo_direct(&[color; 21]).is_err());
        let ryuo = ryuo_direct(&[color]).unwrap();
        assert_eq!(ryuo[2], 0x80);
        assert!(ally_leds(&[color; 21]).is_err());
        let ally = ally_leds(&[color]).unwrap();
        assert_eq!(&ally[..4], &[0x5A, 0xD1, 0x08, 0x0C]);
        let ally_mode = ally_mode(2, &[color, rgb(4, 5, 6)], 1, 0);
        assert_eq!(ally_mode[0][9], 0);
        assert_eq!(&ally_mode[0][0x0A..0x0D], &[4, 5, 6]);
        assert_eq!(ally_mode[1][1], 0xB5);
        let init = ally_init();
        assert_eq!(&init[1][1..5], &[0x41, 0x53, 0x55, 0x53]);
        assert!(headset_direct(&[color; 17]).is_err());
        let throne = headset_direct(&[color; 18]).unwrap();
        assert_eq!(throne[0].len(), 65);
        assert_eq!(throne[1][3], 1);
        assert_eq!(&throne[1][6..9], &[1, 2, 3]);
        assert!(spatha_direct(&[color; 2]).is_err());
        let spatha = spatha_direct(&[color, rgb(4, 5, 6), rgb(7, 8, 9)]).unwrap();
        assert_eq!(spatha[0], 0x10);
        assert_eq!(spatha[2], 0xF0);
        assert_eq!(&spatha[4..7], &[1, 2, 3]);
        let mouse = mouse_direct(&[color, rgb(4, 5, 6)]);
        assert_eq!(mouse.len(), 1);
        assert_eq!(mouse[0][2], 0x29);
        assert_eq!(mouse[0][3], 2);
    }
}
