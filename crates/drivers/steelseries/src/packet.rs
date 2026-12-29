//! Color and save reports for the `SteelSeries` controllers.
//!
//! Lengths match the native write sizes. Aerox 5 brightness and save pass a 3-byte
//! array with a 65-byte length in the C++ driver. Those two builders zero-fill the
//! declared length instead of reading past the array.

use std::fmt;

use openrustygb_domain::Rgb8;

use crate::detect::{AeroxWireless, AeroxWirelessModel, Kind};

const AEROX3_LEN: usize = 65;
const AEROX5_LEN: usize = 65;
const AEROX_WIRELESS_LEN: usize = 64;
const WIRELESS_FLAG: u8 = 0b0100_0000;
const APEX_PACKET_LEN: usize = 643;
const APEX9_PACKET_LEN: usize = 513;
const APEX_OUT_LEN: usize = 65;
const APEX_M_LEN: usize = 513;
const APEX_M_NA: u8 = 0xFF;

/// Direct key ids for Apex 5, 7, 9, and Pro.
const APEX_KEYS: [u8; 112] = [
    0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E, 0x0F, 0x10, 0x11, 0x12, 0x13,
    0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23,
    0x24, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x32, 0x33, 0x34,
    0x35, 0x36, 0x37, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x44,
    0x45, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4E, 0x4F, 0x50, 0x51, 0x52, 0x64, 0xE0,
    0xE1, 0xE2, 0xE3, 0xE4, 0xE5, 0xE6, 0xE7, 0xF0, 0x31, 0x87, 0x88, 0x89, 0x8A, 0x8B, 0x53, 0x54,
    0x55, 0x56, 0x57, 0x58, 0x59, 0x5A, 0x5B, 0x5C, 0x5D, 0x5E, 0x5F, 0x60, 0x61, 0x62, 0x63, 0xFB,
];

/// Apex M750 matrix. `0xFF` is an empty slot and is not a color index.
const APEX_M_KEYS: [u8; 132] = [
    79, 82, 81, 0xFF, 40, 0xFF, 0xFF, 0xFF, 0xFF, 85, 86, 87, 83, 0xFF, 0xFF, 75, 76, 74, 0xFF,
    104, 0xFF, 105, 80, 25, 23, 2, 21, 1, 13, 12, 49, 50, 51, 0xFF, 84, 0xFF, 0xFF, 0xFF, 77, 0xFF,
    95, 96, 97, 94, 52, 0, 18, 3, 5, 6, 7, 9, 10, 11, 46, 47, 0xFF, 36, 0xFF, 0xFF, 0xFF, 0xFF, 98,
    99, 100, 0xFF, 39, 16, 22, 4, 17, 19, 24, 20, 8, 14, 15, 43, 44, 0xFF, 88, 71, 72, 73, 101,
    102, 103, 93, 48, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 41, 42, 0xFF, 38, 68, 69, 70, 89, 90,
    91, 92, 37, 53, 54, 55, 56, 0xFF, 57, 58, 59, 60, 0xFF, 61, 62, 63, 64, 65, 66, 67, 0xFF, 0xFF,
    0xFF, 0xFF,
];

const NOVA_RAINBOW: [u8; 31] = [
    0xFF, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x00, 0x2B, 0x00, 0xFF, 0x00, 0x2B, 0x00,
    0xFF, 0xFF, 0x2B, 0x00, 0x00, 0xFF, 0x2B, 0xFF, 0x00, 0xFF, 0x2B, 0xFF, 0x00, 0x00, 0x26,
];
const NOVA_ORANGE: [u8; 15] = [
    0xFF, 0xEA, 0x00, 0xFF, 0xEA, 0x00, 0x00, 0xFF, 0x4D, 0x00, 0x7F, 0xFF, 0xEA, 0x00, 0x7F,
];
const NOVA_BLUE: [u8; 15] = [
    0x8C, 0x00, 0xFF, 0x8C, 0x00, 0xFF, 0x00, 0x3B, 0xD1, 0xFF, 0x7F, 0x8C, 0x00, 0xFF, 0x7F,
];

/// Rejected before a report is returned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// The zone does not fit the report, or the protocol has no packet for it.
    Zone,
    /// The color list is shorter or longer than the report can hold.
    ColorCount,
    /// This protocol uses a different setter.
    Unsupported,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Zone => "SteelSeries zone is not valid for this report",
            Self::ColorCount => "SteelSeries color count does not fit the report",
            Self::Unsupported => "SteelSeries protocol does not use this report",
        })
    }
}

impl std::error::Error for PrepareError {}

/// A built report was refused by the transport.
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
            Self::Transport => formatter.write_str("SteelSeries report was not accepted"),
        }
    }
}

impl std::error::Error for ApplyError {}

/// The transport rejected a report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SinkError;

impl fmt::Display for SinkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SteelSeries transport rejected the report")
    }
}

impl std::error::Error for SinkError {}

/// Output and feature writes used by the apply tests.
pub trait ReportSink {
    /// # Errors
    /// The output report was not accepted.
    fn write_output(&mut self, bytes: &[u8]) -> Result<(), SinkError>;

    /// # Errors
    /// The feature report was not accepted.
    fn write_feature(&mut self, bytes: &[u8]) -> Result<(), SinkError>;
}

/// One old-Apex zone. Alpha is the mode value. Direct mode uses `0x08`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Color32 {
    /// Red.
    pub red: u8,
    /// Green.
    pub green: u8,
    /// Blue.
    pub blue: u8,
    /// Alpha byte stored after the color.
    pub alpha: u8,
}

/// Arctis Nova 3 effect, select, and apply reports.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NovaUpdate {
    /// 521-byte effect report. Off has none.
    pub effect: Option<Box<[u8; 521]>>,
    /// 64-byte zone select report.
    pub select: [u8; 64],
    /// 64-byte apply report.
    pub apply_report: [u8; 64],
}

/// Apex direct-report generation.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ApexQuirk {
    /// Packet id `0x3A`.
    Gen1,
    /// Packet id `0x40`, or `0x61` on the 2023 and Gen 3 wireless ids.
    Gen2,
    /// Same direct id rule as Gen 2. Initialization sends `0x4B`.
    Gen3,
}

fn zero_boxed<const N: usize>() -> Box<[u8; N]> {
    vec![0u8; N]
        .try_into()
        .unwrap_or_else(|_| panic!("vector length matches the array"))
}

fn flag_command(link: AeroxWireless, command: u8) -> u8 {
    if link.radio {
        command | WIRELESS_FLAG
    } else {
        command
    }
}

/// Aerox 3 direct color. The zone mask is `1 << zone`, truncated to one byte.
///
/// # Errors
/// The `RGB` triple would be written past the 65-byte report.
pub fn aerox3_color(zone: u8, color: Rgb8) -> Result<[u8; AEROX3_LEN], PrepareError> {
    let offset = 3usize + usize::from(zone) * 3;
    if offset + 2 >= AEROX3_LEN || zone >= 31 {
        return Err(PrepareError::Zone);
    }
    let mut buffer = [0u8; AEROX3_LEN];
    buffer[1] = 0x21;
    buffer[2] = u8::try_from((1u32 << u32::from(zone)) & 0xFF).unwrap_or(u8::MAX);
    buffer[offset] = color.r;
    buffer[offset + 1] = color.g;
    buffer[offset + 2] = color.b;
    Ok(buffer)
}

/// Aerox 3 brightness report.
#[must_use]
pub fn aerox3_brightness(brightness: u8) -> [u8; AEROX3_LEN] {
    let mut buffer = [0u8; AEROX3_LEN];
    buffer[1] = 0x23;
    buffer[2] = brightness;
    buffer
}

/// Aerox 3 save report. The native comment says the bytes were checked and the save was not confirmed on hardware.
#[must_use]
pub fn aerox3_save() -> [u8; AEROX3_LEN] {
    let mut buffer = [0u8; AEROX3_LEN];
    buffer[1] = 0x11;
    buffer
}

/// Aerox 5 direct color. Zone 4 and above return before a report.
///
/// # Errors
/// The zone is not 0, 1, 2, or 3.
pub fn aerox5_color(zone: u8, color: Rgb8) -> Result<[u8; AEROX5_LEN], PrepareError> {
    let (command, mask, offset) = match zone {
        0 => (0x21, 0x01, 0x03),
        1 => (0x21, 0x02, 0x06),
        2 => (0x21, 0x04, 0x09),
        3 => (0x26, 0x01, 0x04),
        _ => return Err(PrepareError::Zone),
    };
    let mut buffer = [0u8; AEROX5_LEN];
    buffer[1] = command;
    buffer[2] = mask;
    buffer[offset] = color.r;
    buffer[offset + 1] = color.g;
    buffer[offset + 2] = color.b;
    Ok(buffer)
}

/// Aerox 5 brightness. The declared write length is 65 bytes.
#[must_use]
pub fn aerox5_brightness(brightness: u8) -> [u8; AEROX5_LEN] {
    let mut buffer = [0u8; AEROX5_LEN];
    buffer[1] = 0x23;
    buffer[2] = brightness;
    buffer
}

/// Aerox 5 save. The declared write length is 65 bytes.
#[must_use]
pub fn aerox5_save() -> [u8; AEROX5_LEN] {
    let mut buffer = [0u8; AEROX5_LEN];
    buffer[1] = 0x11;
    buffer
}

/// Aerox wireless direct color. Aerox 9 zone 3 uses command `0x26` and a zero zone byte.
#[must_use]
pub fn aerox_wireless_color(
    link: AeroxWireless,
    zone: u8,
    color: Rgb8,
) -> [u8; AEROX_WIRELESS_LEN] {
    let mut buffer = [0u8; AEROX_WIRELESS_LEN];
    let nine_side = zone == 3 && link.model == AeroxWirelessModel::Nine;
    buffer[1] = flag_command(link, if nine_side { 0x26 } else { 0x21 });
    buffer[2] = 0x01;
    buffer[3] = if nine_side { 0 } else { zone };
    buffer[4] = color.r;
    buffer[5] = color.g;
    buffer[6] = color.b;
    buffer
}

/// Aerox wireless brightness. The value is divided by 10 before it is stored.
#[must_use]
pub fn aerox_wireless_brightness(link: AeroxWireless, brightness: u8) -> [u8; AEROX_WIRELESS_LEN] {
    let mut buffer = [0u8; AEROX_WIRELESS_LEN];
    buffer[1] = flag_command(link, 0x23);
    buffer[2] = brightness / 10;
    buffer
}

/// Aerox wireless effect. Only effect `0x05` produces a report.
#[must_use]
pub fn aerox_wireless_effect(link: AeroxWireless, effect: u8) -> Option<[u8; AEROX_WIRELESS_LEN]> {
    if effect != 0x05 {
        return None;
    }
    let mut buffer = [0u8; AEROX_WIRELESS_LEN];
    buffer[1] = flag_command(link, 0x22);
    buffer[2] = 0xFF;
    Some(buffer)
}

/// Aerox wireless save.
#[must_use]
pub fn aerox_wireless_save(link: AeroxWireless) -> [u8; AEROX_WIRELESS_LEN] {
    let mut buffer = [0u8; AEROX_WIRELESS_LEN];
    buffer[1] = flag_command(link, 0x11);
    buffer
}

fn rival_wire(command: u8, second: u8, color: Rgb8) -> [u8; 10] {
    let mut wire = [0u8; 10];
    wire[1] = command;
    wire[2] = second;
    wire[3] = color.r;
    wire[4] = color.g;
    wire[5] = color.b;
    wire
}

/// Rival 100 or Rival 300 color. The shared setter prepends a zero report id.
///
/// # Errors
/// Rival 600, 650, and 700 use their own setters. Any other kind is rejected.
pub fn rival_color(kind: Kind, zone: u8, color: Rgb8) -> Result<[u8; 10], PrepareError> {
    let (command, second) = match kind {
        Kind::Rival100 => (0x05, 0),
        Kind::Rival300 => (0x08, zone.wrapping_add(1)),
        _ => return Err(PrepareError::Unsupported),
    };
    Ok(rival_wire(command, second, color))
}

/// Rival light-effect report. Rival 700 returns before a byte is sent.
///
/// # Errors
/// Rival 700 has no effect report. Kinds outside the Rival controller are rejected.
pub fn rival_effect(kind: Kind, zone: u8, effect: u8) -> Result<[u8; 10], PrepareError> {
    let mut wire = [0u8; 10];
    match kind {
        Kind::Rival100 => {
            wire[1] = 0x07;
        }
        Kind::Rival300 => {
            wire[1] = 0x07;
            wire[2] = zone.wrapping_add(1);
        }
        Kind::Rival600 | Kind::Rival650 => {}
        Kind::Rival700 => return Err(PrepareError::Zone),
        _ => return Err(PrepareError::Unsupported),
    }
    wire[3] = effect;
    Ok(wire)
}

/// Rival save report. The command byte is `0x09`.
#[must_use]
pub fn rival_save() -> [u8; 10] {
    let mut wire = [0u8; 10];
    wire[1] = 0x09;
    wire
}

/// Rival 600 color. This setter calls `hid_write` on the 7 bytes directly.
///
/// # Errors
/// A zone of 31 or more is rejected. The native shift of a signed int by 31 or more is undefined.
pub fn rival600_color(zone: u8, color: Rgb8) -> Result<[u8; 7], PrepareError> {
    if zone >= 31 {
        return Err(PrepareError::Zone);
    }
    let mask = if zone < 8 { 1u8 << zone } else { 0 };
    Ok([0x1C, 0x27, 0x00, mask, color.r, color.g, color.b])
}

/// Rival 650 color. Four 61-byte reports. The zone is only in the third report.
#[must_use]
pub fn rival650_color(zone: u8, color: Rgb8) -> [[u8; 61]; 4] {
    let mut packets = [[0u8; 61]; 4];
    let first = &mut packets[0];
    first[1] = 0x03;
    first[5] = 0x30;
    first[7] = 0x10;
    first[8] = 0x27;
    first[0x17] = 0x01;
    first[0x1F] = 0x04;
    first[0x20] = color.r;
    first[0x21] = color.g;
    first[0x22] = color.b;
    first[0x23] = 0xFF;
    first[0x28] = 0xFF;
    first[0x2A] = 0x54;
    first[0x2D] = 0xFF;
    first[0x2E] = 0x54;
    first[0x2F] = color.r;
    first[0x30] = color.g;
    first[0x31] = color.b;
    first[0x32] = 0x56;
    packets[1][1] = 0x03;
    packets[1][3] = 0x30;
    packets[1][5] = 0x2C;
    packets[2][1] = 0x05;
    packets[2][3] = zone;
    packets[2][4] = 0xFF;
    packets[2][9] = 0x5C;
    packets[3][1] = 0x1C;
    packets[3][3] = 0x55;
    packets[3][5] = 0x46;
    packets
}

/// Rival 700 feature report. The native length is 578 bytes plus the leading report id.
#[must_use]
pub fn rival700_color(zone: u8, color: Rgb8) -> Box<[u8; 579]> {
    let mut wire = zero_boxed();
    wire[1] = 0x05;
    wire[3] = zone;
    wire[4] = color.r;
    wire[5] = color.g;
    wire[6] = color.b;
    wire[0x0C] = zone;
    wire[0x0D] = 0x01;
    wire
}

/// Rival 3 direct color.
#[must_use]
pub fn rival3_color(zone: u8, color: Rgb8, brightness: u8) -> [u8; 8] {
    [
        0x00, 0x05, 0x00, zone, color.r, color.g, color.b, brightness,
    ]
}

/// Rival 3 effect report.
#[must_use]
pub fn rival3_effect(effect: u8) -> [u8; 4] {
    [0x00, 0x06, 0x00, effect]
}

/// Rival 5 stores a zone only when it is below 10. No report is produced.
///
/// # Errors
/// Zone 10 and above are ignored by the native setter. This returns that rejection.
pub fn rival5_zone(zone: u8) -> Result<(), PrepareError> {
    if zone >= 10 {
        Err(PrepareError::Zone)
    } else {
        Ok(())
    }
}

/// Rival 5 direct feature report. Colors after the first 10 are ignored. A short list leaves the rest black.
#[must_use]
pub fn rival5_direct(colors: &[Rgb8]) -> [u8; 64] {
    let mut report = [0u8; 64];
    report[1] = 0x21;
    report[2] = 0xFF;
    report[3] = 0x03;
    for (index, color) in colors.iter().take(10).enumerate() {
        let at = 4 + index * 3;
        report[at] = color.r;
        report[at + 1] = color.g;
        report[at + 2] = color.b;
    }
    report
}

/// Rival 5 brightness steps: 88, 63, 38, and 13.
#[must_use]
pub fn rival5_brightness(brightness: u8) -> [u8; 64] {
    let mut report = [0u8; 64];
    report[1] = 0x23;
    report[2] = match brightness {
        88.. => 0x64,
        63.. => 0x32,
        38.. => 0x19,
        13.. => 0x0C,
        _ => 0x00,
    };
    report
}

/// Rival 5 rainbow. Disabled mode sends a zero report, including a zero command byte.
#[must_use]
pub fn rival5_rainbow(enable: bool) -> [u8; 64] {
    let mut report = [0u8; 64];
    if enable {
        report[1] = 0x22;
        report[2] = 0xFF;
        report[3] = 0x03;
    }
    report
}

/// Rival 5 reactive color. Off keeps every byte after the command at zero.
#[must_use]
pub fn rival5_reactive(on: bool, color: Rgb8) -> [u8; 64] {
    let mut report = [0u8; 64];
    report[1] = 0x26;
    if on {
        report[2] = 0x01;
        report[4] = color.r;
        report[5] = color.g;
        report[6] = color.b;
    }
    report
}

fn sensei_wire(fill: impl FnOnce(&mut [u8; 65])) -> [u8; 66] {
    let mut data = [0u8; 65];
    fill(&mut data);
    let mut wire = [0u8; 66];
    wire[1..].copy_from_slice(&data);
    wire
}

/// Sensei direct color. The `RGB` triple is stored twice.
#[must_use]
pub fn sensei_color(zone: u8, color: Rgb8) -> [u8; 66] {
    sensei_wire(|data| {
        data[0x00] = 0x5B;
        data[0x02] = zone;
        data[0x13] = 0x01;
        data[0x1B] = 0x01;
        data[0x1C] = color.r;
        data[0x1D] = color.g;
        data[0x1E] = color.b;
        data[0x1F] = color.r;
        data[0x20] = color.g;
        data[0x21] = color.b;
    })
}

fn breathing_duration(speed: u8) -> (u8, u8) {
    match speed {
        3 => (0x13, 0x88),
        4 => (0x09, 0xC4),
        _ => (0x27, 0x10),
    }
}

fn rainbow_duration(speed: u8) -> (u8, u8) {
    match speed {
        5 => (0x4E, 0x20),
        7 => (0x13, 0x88),
        _ => (0x27, 0x10),
    }
}

fn paint_sensei_rainbow(data: &mut [u8; 65], color: Rgb8) {
    data[0x1C] = color.r;
    data[0x1D] = color.g;
    data[0x1E] = color.b;
    data[0x1C] = 0xFF;
    data[0x1F] = 0xFF;
    data[0x22] = 0x14;
    data[0x23] = 0xFF;
    data[0x24] = 0xFF;
    data[0x26] = 0x2B;
    data[0x28] = 0xFF;
    data[0x2A] = 0x2B;
    data[0x2C] = 0xFF;
    data[0x2D] = 0xFF;
    data[0x2E] = 0x28;
    data[0x31] = 0xFF;
    data[0x32] = 0x2B;
    data[0x33] = 0xFF;
    data[0x35] = 0xFF;
    data[0x36] = 0x2B;
    data[0x37] = 0xFF;
    data[0x3A] = 0x14;
}

/// Sensei breathing or rainbow. An unknown effect still sends the zero report.
#[must_use]
pub fn sensei_effect(zone: u8, effect: u8, speed: u8, color: Rgb8) -> [u8; 66] {
    sensei_wire(|data| {
        let (first, second, count) = match effect {
            0x01 => {
                let (duration_at_4, duration_at_3) = breathing_duration(speed);
                (duration_at_4, duration_at_3, 0x03)
            }
            0x02 => {
                let (duration_at_4, duration_at_3) = rainbow_duration(speed);
                (duration_at_4, duration_at_3, 0x07)
            }
            _ => return,
        };
        data[0x00] = 0x5B;
        data[0x02] = zone;
        data[0x03] = second;
        data[0x04] = first;
        data[0x1B] = count;
        if effect == 0x01 {
            data[0x1C] = color.r;
            data[0x1D] = color.g;
            data[0x1E] = color.b;
            data[0x1F] = color.r;
            data[0x20] = color.g;
            data[0x21] = color.b;
            data[0x26] = 0x7F;
            data[0x27] = color.r;
            data[0x28] = color.g;
            data[0x29] = color.b;
            data[0x2A] = 0x7F;
        } else {
            paint_sensei_rainbow(data, color);
        }
    })
}

/// Sensei save. The command byte is `0x59`.
#[must_use]
pub fn sensei_save() -> [u8; 10] {
    let mut wire = [0u8; 10];
    wire[1] = 0x59;
    wire
}

/// `QCK` Prism direct colors. The feature report is 525 bytes and the commit report is 65.
///
/// # Errors
/// Fewer than two colors is rejected before either report is built.
pub fn qck_colors(colors: &[Rgb8]) -> Result<(Box<[u8; 525]>, [u8; 65]), PrepareError> {
    let (Some(first), Some(second)) = (colors.first(), colors.get(1)) else {
        return Err(PrepareError::ColorCount);
    };
    let mut feature = zero_boxed();
    feature[0x01] = 0x0E;
    feature[0x03] = 0x02;
    feature[0x05] = first.r;
    feature[0x06] = first.g;
    feature[0x07] = first.b;
    feature[0x08] = 0xFF;
    feature[0x09] = 0x32;
    feature[0x0A] = 0xC8;
    feature[0x0E] = 0x01;
    feature[0x11] = second.r;
    feature[0x12] = second.g;
    feature[0x13] = second.b;
    feature[0x14] = 0xFF;
    feature[0x15] = 0x32;
    feature[0x16] = 0xC8;
    feature[0x19] = 0x01;
    feature[0x1A] = 0x01;
    feature[0x1C] = 0x01;
    let mut commit = [0u8; 65];
    commit[0x01] = 0x0D;
    Ok((feature, commit))
}

fn siberia_report(command: u8, payload: &[u8]) -> [u8; 16] {
    let mut report = [0u8; 16];
    report[0] = 0x01;
    report[2] = command;
    report[3] = u8::try_from(payload.len()).unwrap_or(u8::MAX);
    report[4..4 + payload.len()].copy_from_slice(payload);
    report
}

/// Siberia 350 color. Four 16-byte reports, with report id `0x01`.
#[must_use]
pub fn siberia_color(color: Rgb8) -> [[u8; 16]; 4] {
    [
        siberia_report(0x95, &[0x80, 0xBF]),
        siberia_report(0x80, &[0x52, 0x20]),
        siberia_report(0x83, &[color.r, color.g, color.b]),
        siberia_report(0x93, &[0x03, 0x80]),
    ]
}

fn arctis_prefix(prefix: &[u8]) -> [u8; 37] {
    let mut report = [0u8; 37];
    report[..prefix.len()].copy_from_slice(prefix);
    report
}

/// Arctis 5 color. Six 37-byte reports. The zone is in the fourth and fifth reports.
#[must_use]
pub fn arctis5_color(zone: u8, color: Rgb8) -> [[u8; 37]; 6] {
    [
        arctis_prefix(&[0x06, 0x81, 0x43, 0x01, 0x22]),
        arctis_prefix(&[0x06, 0x81, 0x43, 0x01, 0x23]),
        arctis_prefix(&[
            0x06, 0x8A, 0x42, 0x00, 0x20, 0x41, 0x00, color.r, color.g, color.b, 0xFF, 0x32, 0xC8,
            0xC8,
        ]),
        arctis_prefix(&[0x06, 0x8A, 0x42, 0x00, 0x20, 0x41, 0x08, zone, 0x01]),
        arctis_prefix(&[0x06, 0x8A, 0x42, 0x00, 0x20, 0x60, zone]),
        arctis_prefix(&[0x06, 0x8A, 0x42, 0x00, 0x20, 0x05]),
    ]
}

fn nova_speed(speed: u8) -> (u8, u8) {
    match speed {
        1 => (0x30, 0x75),
        2 => (0x2E, 0x68),
        3 => (0x2C, 0x5B),
        4 => (0x20, 0x4E),
        5 => (0x1E, 0x41),
        6 => (0x1C, 0x34),
        7 => (0x1A, 0x27),
        8 => (0x0E, 0x1A),
        10 => (0x94, 0x02),
        _ => (0x0C, 0x0D),
    }
}

fn nova_select(zone: u8, state: u8) -> [u8; 64] {
    let mut select = [0u8; 64];
    select[0] = 0x06;
    select[1] = 0xA5;
    select[2] = if zone == 0 { 0x02 } else { 0x01 };
    select[3] = state;
    select
}

fn nova_apply(zone: u8) -> [u8; 64] {
    let mut apply = [0u8; 64];
    apply[0] = 0x06;
    apply[1] = if zone == 0 { 0x09 } else { 0xA3 };
    apply
}

fn nova_effect(zone: u8) -> Box<[u8; 521]> {
    let mut effect = zero_boxed();
    effect[0] = 0x06;
    effect[1] = 0xAA;
    effect[2] = u8::from(zone == 0);
    effect[0x15] = 0x55;
    effect[0x17] = 0x96;
    effect
}

fn nova_with_effect(zone: u8, effect: Box<[u8; 521]>) -> NovaUpdate {
    NovaUpdate {
        effect: Some(effect),
        select: nova_select(zone, 0x0A),
        apply_report: nova_apply(zone),
    }
}

/// Arctis Nova 3 direct color.
#[must_use]
pub fn nova3_direct(zone: u8, color: Rgb8) -> NovaUpdate {
    let mut effect = nova_effect(zone);
    effect[0x0D] = 0x98;
    effect[0x0E] = 0x3A;
    effect[0x1D] = 0x01;
    effect[0x25] = 0x02;
    effect[0x2D] = color.r;
    effect[0x2E] = color.g;
    effect[0x2F] = color.b;
    effect[0x30] = 0xFF;
    nova_with_effect(zone, effect)
}

/// Arctis Nova 3 breathe.
#[must_use]
pub fn nova3_breathe(zone: u8, color: Rgb8, speed: u8) -> NovaUpdate {
    let mut effect = nova_effect(zone);
    let (low, high) = nova_speed(speed);
    effect[0x0D] = low;
    effect[0x0E] = high;
    effect[0x25] = 0x03;
    effect[0x29] = color.r;
    effect[0x2A] = color.g;
    effect[0x2B] = color.b;
    effect[0x30] = 0x7F;
    effect[0x31] = color.r;
    effect[0x32] = color.g;
    effect[0x33] = color.b;
    effect[0x34] = 0x7F;
    nova_with_effect(zone, effect)
}

fn nova_shift(zone: u8, speed: u8, count: u8, stops: &[u8]) -> NovaUpdate {
    let mut effect = nova_effect(zone);
    let (low, high) = nova_speed(speed);
    effect[0x0D] = low;
    effect[0x0E] = high;
    effect[0x25] = count;
    effect[0x26..0x26 + stops.len()].copy_from_slice(stops);
    nova_with_effect(zone, effect)
}

/// Arctis Nova 3 rainbow color shift.
#[must_use]
pub fn nova3_rainbow(zone: u8, speed: u8) -> NovaUpdate {
    nova_shift(zone, speed, 0x07, &NOVA_RAINBOW)
}

/// Arctis Nova 3 orange color shift.
#[must_use]
pub fn nova3_orange(zone: u8, speed: u8) -> NovaUpdate {
    nova_shift(zone, speed, 0x03, &NOVA_ORANGE)
}

/// Arctis Nova 3 blue color shift.
#[must_use]
pub fn nova3_blue(zone: u8, speed: u8) -> NovaUpdate {
    nova_shift(zone, speed, 0x03, &NOVA_BLUE)
}

/// Arctis Nova 3 off. There is no effect report.
#[must_use]
pub fn nova3_off(zone: u8) -> NovaUpdate {
    NovaUpdate {
        effect: None,
        select: nova_select(zone, 0x00),
        apply_report: nova_apply(zone),
    }
}

/// Arctis Nova 3 save is the apply report alone.
#[must_use]
pub fn nova3_save(zone: u8) -> [u8; 64] {
    nova_apply(zone)
}

/// Protocol generation stored for an Apex product id before the firmware check.
#[must_use]
pub fn apex_quirk(product: u16) -> ApexQuirk {
    match product {
        0x1634 | 0x1620 | 0x1628 => ApexQuirk::Gen2,
        0x1630 | 0x1632 | 0x1642 | 0x1644 | 0x1646 => ApexQuirk::Gen3,
        _ => ApexQuirk::Gen1,
    }
}

fn leading_i32(text: &str) -> Option<(i32, &str)> {
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let (head, tail) = text.split_at(digits);
    Some((head.parse().ok()?, tail))
}

fn parse_triple(text: &str) -> Option<(i32, i32, i32)> {
    let (major, rest) = leading_i32(text)?;
    let rest = rest.strip_prefix('.')?;
    let (minor, rest) = leading_i32(rest)?;
    let rest = rest.strip_prefix('.')?;
    let (patch, _) = leading_i32(rest)?;
    Some((major, minor, patch))
}

/// Apex quirk after `SendInitialization` drops the first four characters of `GetVersion`.
///
/// Only Apex Pro `TKL` `1614`, Apex 9 `TKL` `1634`, and Apex 9 Mini `1620` are considered.
/// Version `1.19.7` and newer becomes Gen 3. A string that does not parse leaves the product map unchanged.
#[must_use]
pub fn apex_firmware_quirk(product: u16, version: &str) -> ApexQuirk {
    let quirk = apex_quirk(product);
    if !matches!(product, 0x1614 | 0x1634 | 0x1620) {
        return quirk;
    }
    let Some(body) = version.get(4..).map(str::trim_start) else {
        return quirk;
    };
    let Some((major, minor, patch)) = parse_triple(body) else {
        return quirk;
    };
    if major > 1 || (major == 1 && (minor > 19 || (minor == 19 && patch >= 7))) {
        ApexQuirk::Gen3
    } else {
        quirk
    }
}

/// Feature-report length for Apex direct mode.
#[must_use]
pub fn apex_packet_length(product: u16) -> usize {
    if product == 0x1634 || product == 0x1620 {
        APEX9_PACKET_LEN
    } else {
        APEX_PACKET_LEN
    }
}

fn direct_id(product: u16, quirk: ApexQuirk) -> u8 {
    if quirk >= ApexQuirk::Gen2 {
        if matches!(product, 0x1644 | 0x1646 | 0x1630 | 0x1632) {
            0x61
        } else {
            0x40
        }
    } else {
        0x3A
    }
}

/// Apex direct feature report. A short color list writes fewer keys. The firmware string is not read here.
#[must_use]
pub fn apex_direct(product: u16, quirk: ApexQuirk, colors: &[Rgb8]) -> Box<[u8]> {
    let length = apex_packet_length(product);
    let mut num_keys = APEX_KEYS.len().min(colors.len());
    let fit = length.saturating_sub(3) / 4;
    if num_keys > fit {
        num_keys = fit;
    }
    let mut buffer = vec![0u8; length];
    buffer[1] = direct_id(product, quirk);
    buffer[2] = u8::try_from(num_keys).unwrap_or(u8::MAX);
    for index in 0..num_keys {
        let at = index * 4;
        buffer[at + 3] = APEX_KEYS[index];
        buffer[at + 4] = colors[index].r;
        buffer[at + 5] = colors[index].g;
        buffer[at + 6] = colors[index].b;
    }
    buffer.into_boxed_slice()
}

/// Gen 3 initialization feature report. Older generations send nothing here.
#[must_use]
pub fn apex_init(quirk: ApexQuirk) -> Option<[u8; APEX_OUT_LEN]> {
    if quirk >= ApexQuirk::Gen3 {
        let mut buffer = [0u8; APEX_OUT_LEN];
        buffer[1] = 0x4B;
        Some(buffer)
    } else {
        None
    }
}

/// Deinitialization report. Gen 3 uses command `0x41`. Older generations use `0x3B`.
#[must_use]
pub fn apex_deinit(quirk: ApexQuirk) -> [u8; APEX_OUT_LEN] {
    let mut buffer = [0u8; APEX_OUT_LEN];
    buffer[1] = if quirk >= ApexQuirk::Gen3 { 0x41 } else { 0x3B };
    buffer
}

/// Illumination brightness. Unsupported keyboards return before a report.
#[must_use]
pub fn apex_brightness(supported: bool, brightness: u8) -> Option<[u8; APEX_OUT_LEN]> {
    if !supported {
        return None;
    }
    let mut buffer = [0u8; APEX_OUT_LEN];
    buffer[1] = 0x23;
    buffer[2] = brightness.min(10);
    Some(buffer)
}

/// Product string used in place of a serial number on Gen 2 and Gen 3 Apex boards.
#[must_use]
pub fn apex_region_product(product: u16, code: Option<u8>) -> &'static str {
    if product == 0x1642 {
        return match code {
            Some(0x1) => "64740",
            Some(0x3) => "64741",
            Some(0x4) => "64743",
            Some(0x6) => "64744",
            Some(0x0A) => "64742",
            Some(0x0D) => "64745",
            _ => "64865",
        };
    }
    if product == 0x1634 {
        return "64847";
    }
    if product == 0x1620 {
        return "64837";
    }
    "64865"
}

/// Three Apex M750 enable reports. The third report keeps byte 7 from the second report.
#[must_use]
pub fn apex_m_enable() -> Box<[[u8; APEX_M_LEN]; 3]> {
    let mut reports = Box::new([[0u8; APEX_M_LEN]; 3]);
    reports[0][4] = 0x01;
    reports[0][6] = 0x85;
    reports[1][4] = 0x03;
    reports[1][5] = 0x01;
    reports[1][7] = 0xFF;
    reports[2][4] = 0x01;
    reports[2][6] = 0x85;
    reports[2][7] = 0xFF;
    reports
}

/// Apex M750 direct colors.
///
/// # Errors
/// A matrix slot whose key index is outside `colors` is rejected before the report is built.
pub fn apex_m_direct(colors: &[Rgb8]) -> Result<Box<[u8; APEX_M_LEN]>, PrepareError> {
    if APEX_M_KEYS
        .iter()
        .any(|key| *key != APEX_M_NA && usize::from(*key) >= colors.len())
    {
        return Err(PrepareError::ColorCount);
    }
    let mut buffer = zero_boxed();
    buffer[3] = 0x01;
    buffer[4] = 0x8E;
    buffer[5] = 0x01;
    buffer[6] = 0x03;
    buffer[7] = 0x06;
    buffer[8] = 0x16;
    for (index, key) in APEX_M_KEYS.iter().enumerate() {
        let at = index * 3 + 9;
        if *key == APEX_M_NA {
            buffer[at] = 0xFF;
            buffer[at + 1] = 0x32;
        } else {
            let color = colors[usize::from(*key)];
            buffer[at] = color.r;
            buffer[at + 1] = color.g;
            buffer[at + 2] = color.b;
        }
    }
    Ok(buffer)
}

/// Apex 8-zone color. Command `0x21` plus the mode. Direct is 0 and rainbow wave is 1.
///
/// # Errors
/// 21 or more colors would write past the 65-byte report.
pub fn apex8_color(colors: &[Rgb8], mode: u8) -> Result<[u8; 65], PrepareError> {
    if colors.len() >= 21 {
        return Err(PrepareError::ColorCount);
    }
    let mut buffer = [0u8; 65];
    buffer[1] = 0x21_u8.wrapping_add(mode);
    buffer[2] = 0xFF;
    for (index, color) in colors.iter().enumerate() {
        let at = index * 3;
        buffer[at + 3] = color.r;
        buffer[at + 4] = color.g;
        buffer[at + 5] = color.b;
    }
    Ok(buffer)
}

/// Apex 8-zone brightness.
#[must_use]
pub fn apex8_brightness(brightness: u8) -> [u8; 65] {
    let mut buffer = [0u8; 65];
    buffer[1] = 0x23;
    buffer[2] = brightness;
    buffer
}

/// Apex T-zone color. The brightness report is sent first. The color report keeps that buffer and changes the command to `0x0B`.
///
/// # Errors
/// 11 or more colors would write past the 33-byte report.
pub fn tzone_color(colors: &[Rgb8], brightness: u8) -> Result<([u8; 33], [u8; 33]), PrepareError> {
    if colors.len() >= 11 {
        return Err(PrepareError::ColorCount);
    }
    let mut bright = [0u8; 33];
    bright[1] = 0x0A;
    bright[3] = brightness;
    let mut colored = bright;
    colored[1] = 0x0B;
    for (index, color) in colors.iter().enumerate() {
        let at = index * 3;
        colored[at + 3] = color.r;
        colored[at + 4] = color.g;
        colored[at + 5] = color.b;
    }
    Ok((bright, colored))
}

/// Apex T-zone save. The second report changes the command to `0x09` and clears byte 3.
#[must_use]
pub fn tzone_save() -> [[u8; 33]; 2] {
    let mut first = [0u8; 33];
    first[1] = 0x06;
    first[3] = 0x08;
    let mut second = first;
    second[1] = 0x09;
    second[3] = 0x00;
    [first, second]
}

/// Old Apex zones. The wire report prepends a zero report id to the 32-byte body.
///
/// # Errors
/// The native update always sends five zones. Any other count is rejected first.
pub fn old_apex_zones(zones: &[Color32]) -> Result<[u8; 33], PrepareError> {
    if zones.len() != 5 {
        return Err(PrepareError::ColorCount);
    }
    let mut data = [0u8; 32];
    data[0] = 0x07;
    for (index, zone) in zones.iter().enumerate() {
        let at = 2 + index * 4;
        data[at] = zone.red;
        data[at + 1] = zone.green;
        data[at + 2] = zone.blue;
        data[at + 3] = zone.alpha;
    }
    let mut wire = [0u8; 33];
    wire[1..].copy_from_slice(&data);
    Ok(wire)
}

/// Build an Aerox 5 color report, then write it.
///
/// # Errors
/// An invalid zone is returned before the sink is called. A sink error is [`ApplyError::Transport`].
pub fn write_aerox5<S: ReportSink>(sink: &mut S, zone: u8, color: Rgb8) -> Result<(), ApplyError> {
    let report = aerox5_color(zone, color).map_err(ApplyError::Prepare)?;
    sink.write_output(&report)
        .map_err(|_| ApplyError::Transport)
}

/// Build the `QCK` reports, then send the feature report and the commit report.
///
/// # Errors
/// A short color list is returned before either write. A failed feature report skips the commit.
pub fn write_qck<S: ReportSink>(sink: &mut S, colors: &[Rgb8]) -> Result<(), ApplyError> {
    let (feature, commit) = qck_colors(colors).map_err(ApplyError::Prepare)?;
    sink.write_feature(feature.as_ref())
        .map_err(|_| ApplyError::Transport)?;
    sink.write_output(&commit)
        .map_err(|_| ApplyError::Transport)
}

#[cfg(test)]
mod tests {
    use openrustygb_domain::Rgb8;

    use super::{
        ApexQuirk, ApplyError, Color32, PrepareError, ReportSink, aerox_wireless_brightness,
        aerox_wireless_color, aerox_wireless_effect, aerox3_color, aerox5_color, apex_direct,
        apex_firmware_quirk, apex_m_direct, apex_m_enable, apex_quirk, apex8_color, arctis5_color,
        nova3_direct, nova3_rainbow, old_apex_zones, qck_colors, rival_color, rival_effect,
        rival3_color, rival5_brightness, rival5_direct, rival5_rainbow, rival5_zone,
        rival600_color, rival650_color, rival700_color, sensei_color, sensei_effect, siberia_color,
        tzone_color, write_aerox5, write_qck,
    };
    use crate::detect::{AeroxWireless, AeroxWirelessModel, Kind};

    fn rgb(r: u8, g: u8, b: u8) -> Rgb8 {
        Rgb8 { r, g, b }
    }

    fn link(model: AeroxWirelessModel, radio: bool) -> AeroxWireless {
        AeroxWireless { model, radio }
    }

    struct Sink {
        features: u32,
        outputs: u32,
        fail_feature: bool,
        fail_output: bool,
    }

    impl ReportSink for Sink {
        fn write_output(&mut self, _bytes: &[u8]) -> Result<(), super::SinkError> {
            self.outputs += 1;
            if self.fail_output {
                Err(super::SinkError)
            } else {
                Ok(())
            }
        }

        fn write_feature(&mut self, _bytes: &[u8]) -> Result<(), super::SinkError> {
            self.features += 1;
            if self.fail_feature {
                Err(super::SinkError)
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn aerox_reports_keep_zone_masks_and_reject_a_bad_zone_before_a_write() {
        let color = rgb(0x11, 0x22, 0x33);
        let aerox3 = aerox3_color(1, color).unwrap();
        assert_eq!(aerox3[1], 0x21);
        assert_eq!(aerox3[2], 0x02);
        assert_eq!(&aerox3[6..9], &[0x11, 0x22, 0x33]);
        assert!(aerox3_color(20, color).is_err());
        let side = aerox5_color(3, color).unwrap();
        assert_eq!(side[1], 0x26);
        assert_eq!(side[2], 0x01);
        assert_eq!(&side[4..7], &[0x11, 0x22, 0x33]);
        let scroll = aerox5_color(2, color).unwrap();
        assert_eq!(scroll[2], 0x04);
        assert_eq!(&scroll[9..12], &[0x11, 0x22, 0x33]);
        let mut sink = Sink {
            features: 0,
            outputs: 0,
            fail_feature: false,
            fail_output: true,
        };
        assert_eq!(
            write_aerox5(&mut sink, 4, color),
            Err(ApplyError::Prepare(PrepareError::Zone))
        );
        assert_eq!(sink.outputs, 0);
        assert_eq!(
            write_aerox5(&mut sink, 0, color),
            Err(ApplyError::Transport)
        );
        assert_eq!(sink.outputs, 1);
    }

    #[test]
    fn wireless_aerox_ors_the_radio_flag_and_aerox_9_zone_3_changes_command() {
        let color = rgb(0x10, 0x20, 0x30);
        let rival = crate::detect::aerox_wireless_from_product(0x1830).unwrap();
        assert_eq!(rival.model, AeroxWirelessModel::RivalThree);
        assert_eq!(
            &aerox_wireless_color(rival, 4, color)[1..7],
            &[0x21, 1, 4, 0x10, 0x20, 0x30]
        );
        let nine = aerox_wireless_color(link(AeroxWirelessModel::Nine, true), 3, color);
        assert_eq!(nine[1], 0x66);
        assert_eq!(nine[2], 0x01);
        assert_eq!(nine[3], 0x00);
        assert_eq!(&nine[4..7], &[0x10, 0x20, 0x30]);
        let radio = aerox_wireless_color(link(AeroxWirelessModel::Five, true), 1, color);
        assert_eq!(radio[1], 0x61);
        assert_eq!(radio[3], 1);
        let tethered = aerox_wireless_color(link(AeroxWirelessModel::Five, false), 1, color);
        assert_eq!(tethered[1], 0x21);
        let bright = aerox_wireless_brightness(link(AeroxWirelessModel::Three, true), 25);
        assert_eq!(bright[1], 0x63);
        assert_eq!(bright[2], 2);
        assert!(aerox_wireless_effect(link(AeroxWirelessModel::Three, true), 0).is_none());
        let effect = aerox_wireless_effect(link(AeroxWirelessModel::Three, true), 0x05).unwrap();
        assert_eq!(effect[1], 0x62);
        assert_eq!(effect[2], 0xFF);
    }

    #[test]
    fn rival_family_reports_keep_their_setters_apart() {
        let color = rgb(0xAA, 0xBB, 0xCC);
        let hundred = rival_color(Kind::Rival100, 0, color).unwrap();
        assert_eq!(&hundred[..6], &[0x00, 0x05, 0x00, 0xAA, 0xBB, 0xCC]);
        let three = rival_color(Kind::Rival300, 0, color).unwrap();
        assert_eq!(three[1], 0x08);
        assert_eq!(three[2], 1);
        assert!(rival_color(Kind::Rival600, 0, color).is_err());
        assert!(rival_effect(Kind::Rival700, 0, 1).is_err());
        let effect = rival_effect(Kind::Rival650, 0x10, 0x04).unwrap();
        assert_eq!(effect[3], 0x04);
        assert_eq!(effect[1], 0);
        let six = rival600_color(1, color).unwrap();
        assert_eq!(six, [0x1C, 0x27, 0x00, 0x02, 0xAA, 0xBB, 0xCC]);
        assert!(rival600_color(31, color).is_err());
        let fifty = rival650_color(0x10, color);
        assert_eq!(fifty[0].len(), 61);
        assert_eq!(fifty[0][0x20], 0xAA);
        assert_eq!(fifty[0][0x32], 0x56);
        assert_eq!(fifty[2][3], 0x10);
        assert_eq!(fifty[3][1], 0x1C);
        let seven = rival700_color(2, color);
        assert_eq!(seven.len(), 579);
        assert_eq!(seven[1], 0x05);
        assert_eq!(seven[3], 2);
        assert_eq!(seven[4], 0xAA);
        assert_eq!(seven[0x0C], 2);
        assert_eq!(seven[0x0D], 0x01);
        assert_eq!(
            rival3_color(1, color, 0x64),
            [0, 5, 0, 1, 0xAA, 0xBB, 0xCC, 0x64]
        );
    }

    #[test]
    fn rival5_steps_brightness_and_a_high_zone_stores_nothing() {
        let color = rgb(1, 2, 3);
        assert_eq!(rival5_zone(10), Err(PrepareError::Zone));
        let direct = rival5_direct(&[color]);
        assert_eq!(&direct[1..7], &[0x21, 0xFF, 0x03, 1, 2, 3]);
        assert_eq!(direct[7], 0);
        assert_eq!(rival5_brightness(88)[2], 0x64);
        assert_eq!(rival5_brightness(87)[2], 0x32);
        assert_eq!(rival5_brightness(62)[2], 0x19);
        assert_eq!(rival5_brightness(37)[2], 0x0C);
        assert_eq!(rival5_brightness(12)[2], 0x00);
        assert_eq!(rival5_rainbow(false)[1], 0);
        assert_eq!(rival5_rainbow(true)[1], 0x22);
    }

    #[test]
    fn sensei_qck_siberia_and_arctis_reports_match_the_native_offsets() {
        let color = rgb(0x01, 0x02, 0x03);
        let sensei = sensei_color(1, color);
        assert_eq!(sensei.len(), 66);
        assert_eq!(sensei[1], 0x5B);
        assert_eq!(sensei[3], 1);
        assert_eq!(sensei[0x14], 0x01);
        assert_eq!(sensei[0x1D], 0x01);
        assert_eq!(sensei[0x20], 0x01);
        let rainbow = sensei_effect(0, 0x02, 5, color);
        assert_eq!(rainbow[5], 0x4E);
        assert_eq!(rainbow[4], 0x20);
        assert_eq!(rainbow[0x1D], 0xFF);
        assert_eq!(rainbow[0x1E], 0x02);
        assert_eq!(sensei_effect(0, 0x00, 0, color)[1], 0);
        let mut sink = Sink {
            features: 0,
            outputs: 0,
            fail_feature: true,
            fail_output: false,
        };
        assert_eq!(
            write_qck(&mut sink, &[color]),
            Err(ApplyError::Prepare(PrepareError::ColorCount))
        );
        assert_eq!(sink.features, 0);
        let (feature, commit) = qck_colors(&[color, rgb(4, 5, 6)]).unwrap();
        assert_eq!(feature[1], 0x0E);
        assert_eq!(&feature[5..8], &[1, 2, 3]);
        assert_eq!(&feature[0x11..0x14], &[4, 5, 6]);
        assert_eq!(commit[1], 0x0D);
        assert_eq!(
            write_qck(&mut sink, &[color, rgb(4, 5, 6)]),
            Err(ApplyError::Transport)
        );
        assert_eq!(sink.features, 1);
        assert_eq!(sink.outputs, 0);
        let headset = siberia_color(color);
        assert_eq!(headset[0][2], 0x95);
        assert_eq!(headset[0][3], 2);
        assert_eq!(headset[2][2], 0x83);
        assert_eq!(&headset[2][4..7], &[1, 2, 3]);
        let arctis = arctis5_color(2, color);
        assert_eq!(arctis[2][7], 1);
        assert_eq!(arctis[3][7], 2);
        assert_eq!(arctis[4][6], 2);
    }

    #[test]
    fn nova3_zone_zero_is_the_right_cup_and_speed_ten_uses_the_short_timing() {
        let color = rgb(9, 8, 7);
        let direct = nova3_direct(0, color);
        let effect = direct.effect.unwrap();
        assert_eq!(effect[2], 0x01);
        assert_eq!(effect[0x2D], 9);
        assert_eq!(effect[0x30], 0xFF);
        assert_eq!(direct.select[2], 0x02);
        assert_eq!(direct.select[3], 0x0A);
        assert_eq!(direct.apply_report[1], 0x09);
        let shifted = nova3_rainbow(1, 10);
        let rainbow = shifted.effect.unwrap();
        assert_eq!(rainbow[2], 0x00);
        assert_eq!(rainbow[0x0D], 0x94);
        assert_eq!(rainbow[0x0E], 0x02);
        assert_eq!(rainbow[0x25], 0x07);
        assert_eq!(rainbow[0x26], 0xFF);
        assert_eq!(rainbow[0x26 + 30], 0x26);
        assert_eq!(shifted.select[2], 0x01);
        assert_eq!(shifted.apply_report[1], 0xA3);
    }

    #[test]
    fn apex_packet_id_follows_the_product_map_and_the_firmware_threshold() {
        let color = rgb(1, 2, 3);
        let gen1 = apex_direct(0x161C, apex_quirk(0x161C), &[color]);
        assert_eq!(gen1.len(), 643);
        assert_eq!(gen1[1], 0x3A);
        assert_eq!(gen1[2], 1);
        assert_eq!(&gen1[3..7], &[0x04, 1, 2, 3]);
        let mini = apex_direct(0x1620, ApexQuirk::Gen2, &[color]);
        assert_eq!(mini.len(), 513);
        assert_eq!(mini[1], 0x40);
        let wireless = apex_direct(0x1630, ApexQuirk::Gen3, &[color]);
        assert_eq!(wireless[1], 0x61);
        assert_eq!(wireless.len(), 643);
        assert_eq!(apex_firmware_quirk(0x1614, "KBD: 1.19.6"), ApexQuirk::Gen1);
        assert_eq!(apex_firmware_quirk(0x1614, "KBD: 1.19.7"), ApexQuirk::Gen3);
        assert_eq!(
            apex_firmware_quirk(0x1634, "KBD: 1.19.7 / LED: 0.0.1"),
            ApexQuirk::Gen3
        );
        assert_eq!(apex_firmware_quirk(0x161C, "KBD: 9.9.9"), ApexQuirk::Gen1);
        let promoted = apex_direct(0x1614, ApexQuirk::Gen3, &[color]);
        assert_eq!(promoted[1], 0x40);
    }

    #[test]
    fn apex_m_tzone_eight_zone_and_old_apex_reject_lists_that_do_not_fit() {
        let color = rgb(4, 5, 6);
        assert_eq!(
            apex_m_direct(&[color; 105]).err(),
            Some(PrepareError::ColorCount)
        );
        let mut colors = vec![Rgb8::BLACK; 106];
        colors[79] = color;
        let matrix = apex_m_direct(&colors).unwrap();
        assert_eq!(&matrix[9..12], &[4, 5, 6]);
        assert_eq!(&matrix[18..21], &[0xFF, 0x32, 0x00]);
        let enable = apex_m_enable();
        assert_eq!(enable[2][7], 0xFF);
        assert_eq!(enable[2][6], 0x85);
        assert!(apex8_color(&[color; 21], 0).is_err());
        let eight = apex8_color(&[color], 1).unwrap();
        assert_eq!(eight[1], 0x22);
        assert_eq!(&eight[3..6], &[4, 5, 6]);
        assert!(tzone_color(&[color; 11], 10).is_err());
        let (bright, colored) = tzone_color(&[color], 0x20).unwrap();
        assert_eq!(bright[1], 0x0A);
        assert_eq!(bright[3], 0x20);
        assert_eq!(colored[1], 0x0B);
        assert_eq!(colored[3], 4);
        let zones = [
            Color32 {
                red: 1,
                green: 2,
                blue: 3,
                alpha: 0x08,
            },
            Color32 {
                red: 0,
                green: 0,
                blue: 0,
                alpha: 0x08,
            },
            Color32 {
                red: 0,
                green: 0,
                blue: 0,
                alpha: 0x08,
            },
            Color32 {
                red: 0,
                green: 0,
                blue: 0,
                alpha: 0x08,
            },
            Color32 {
                red: 9,
                green: 8,
                blue: 7,
                alpha: 0x08,
            },
        ];
        assert!(old_apex_zones(&zones[..4]).is_err());
        let old = old_apex_zones(&zones).unwrap();
        assert_eq!(old[1], 0x07);
        assert_eq!(&old[3..7], &[1, 2, 3, 0x08]);
        assert_eq!(&old[19..23], &[9, 8, 7, 0x08]);
    }
}
