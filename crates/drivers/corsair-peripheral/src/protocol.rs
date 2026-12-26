//! HID output reports from `CorsairPeripheralController`,
//! `CorsairK55RGBPROXTController`, and `CorsairK65MiniController`.
//!
//! Direct is `hid_write`. Native comments mention feature reports for ST100;
//! the C++ still calls `hid_write`.

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{ExactWriteError, OutputReport, OutputWriter, write_exact};

use crate::devices::{Device, KeyboardLayout, Kind};

pub const REPORT_LEN: usize = 65;
pub const K65_MINI_REPORT_LEN: usize = 1025;
pub const PLANE_LEN: usize = 168;
pub const COLOR_BANK_SIZE: usize = 137;
pub const COLOR_BANK_BYTES: usize = COLOR_BANK_SIZE * 3;
pub const K55_PRO_XT_WIRE_BYTES: usize = 419;
pub const K55_PRO_XT_FIRST_PAYLOAD: usize = 53;
pub const K55_PRO_XT_NEXT_PAYLOAD: usize = 61;

pub const COMMAND_WRITE: u8 = 0x07;
pub const COMMAND_STREAM: u8 = 0x7F;
pub const K65_WRITE_COMMAND: u8 = 0x08;

pub const PROPERTY_SPECIAL_FUNCTION: u8 = 0x04;
pub const PROPERTY_LIGHTING_CONTROL: u8 = 0x05;
pub const PROPERTY_SUBMIT_MOUSE_COLOR: u8 = 0x22;
pub const PROPERTY_SUBMIT_KBZONES_COLOR_24: u8 = 0x25;
pub const PROPERTY_SUBMIT_KEYBOARD_COLOR_24: u8 = 0x28;

pub const LIGHTING_CONTROL_SOFTWARE: u8 = 0x02;

const KEYS: [u8; 113] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x12,
    0x14, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x24, 0x25, 0x26, 0x27,
    0x28, 0x2A, 0x2B, 0x2C, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3C, 0x3D,
    0x3E, 0x3F, 0x40, 0x42, 0x43, 0x44, 0x45, 0x48, 73, 74, 75, 76, 78, 79, 80, 81, 84, 85, 86, 87,
    88, 89, 90, 91, 92, 93, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 108, 109, 110, 111, 112,
    113, 115, 116, 117, 120, 121, 122, 123, 124, 126, 127, 128, 129, 132, 133, 134, 135, 136, 137,
    139, 140, 141, 0x10, 114,
];

const KEYS_K70_MK2: [u8; 116] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x12,
    0x14, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x24, 0x25, 0x26, 0x27,
    0x28, 0x2A, 0x2B, 0x2C, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3C, 0x3D,
    0x3E, 0x3F, 0x40, 0x42, 0x43, 0x44, 0x45, 0x48, 73, 74, 75, 76, 78, 79, 80, 81, 84, 85, 86, 87,
    88, 89, 90, 91, 92, 93, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 108, 109, 110, 111, 112,
    113, 115, 116, 117, 120, 121, 122, 123, 124, 126, 127, 128, 129, 132, 133, 134, 135, 136, 137,
    139, 140, 141, 16, 114, 47, 59, 125,
];

const KEYS_K95_PLAT: [u8; 139] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x12,
    0x14, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x24, 0x25, 0x26, 0x27,
    0x28, 0x2A, 0x2B, 0x2C, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3C, 0x3D,
    0x3E, 0x3F, 0x40, 0x42, 0x43, 0x44, 0x45, 0x48, 73, 74, 75, 76, 78, 79, 80, 81, 84, 85, 86, 87,
    88, 89, 90, 91, 92, 93, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 108, 109, 110, 111, 112,
    113, 115, 116, 117, 120, 121, 122, 123, 124, 126, 127, 128, 129, 132, 133, 134, 135, 136, 137,
    139, 140, 141, 0x10, 114, 0x0A, 0x16, 0x22, 0x2E, 0x3A, 0x46, 125, 144, 145, 146, 158, 160,
    147, 148, 149, 150, 151, 152, 153, 154, 155, 159, 162, 161, 156, 157,
];

const KEYS_K95: [u8; 135] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0C, 0x0D, 0x0E, 0x0F, 0x11, 0x12,
    0x14, 0x15, 0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x24, 0x25, 0x26, 0x27,
    0x28, 0x2A, 0x2B, 0x2C, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3C, 0x3D,
    0x3E, 0x3F, 0x40, 0x42, 0x43, 0x44, 0x45, 0x48, 73, 74, 75, 76, 78, 79, 80, 81, 84, 85, 86, 87,
    88, 89, 90, 91, 92, 93, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 108, 109, 110, 111, 112,
    113, 115, 116, 117, 120, 121, 122, 123, 124, 126, 127, 128, 129, 132, 133, 134, 135, 136, 137,
    139, 140, 141, 0x10, 114, 0x0A, 0x16, 0x22, 0x2E, 0x3A, 0x46, 0x52, 0x5E, 0x6A, 0x76, 0x3B,
    0x47, 0x53, 0x5F, 0x6B, 0x77, 0x83, 0x8F, 0x0B, 0x17, 0x23, 0x2F,
];

const ST100_REMAP: [usize; 9] = [0, 1, 2, 3, 5, 6, 7, 8, 4];

const KEY_MAPPING_K95_PLAT_ANSI: [u8; 12] = [
    0x31, 0x3F, 0x41, 0x42, 0x51, 0x53, 0x55, 0x6F, 0x7E, 0x7F, 0x80, 0x81,
];

const K55_PRO_XT_KEYS: [u8; 111] = [
    127, 128, 129, 130, 131, 132, 37, 49, 39, 53, 102, 101, 26, 96, 104, 54, 27, 16, 0, 25, 103,
    55, 28, 22, 18, 23, 56, 29, 4, 3, 2, 57, 30, 17, 5, 21, 31, 58, 32, 19, 6, 1, 40, 59, 33, 24,
    7, 60, 34, 20, 9, 13, 61, 35, 8, 10, 12, 14, 11, 50, 62, 41, 15, 47, 51, 107, 63, 42, 43, 48,
    52, 118, 64, 38, 44, 46, 106, 97, 65, 36, 105, 66, 69, 72, 76, 67, 70, 73, 78, 77, 68, 71, 74,
    75, 79, 91, 88, 85, 94, 80, 92, 89, 86, 81, 93, 90, 87, 95, 82, 83, 84,
];

/// Matrix column-major positions from `RGBController_CorsairK65Mini`.
pub const K65_MINI_POSITIONS: [u8; 64] = [
    41, 43, 57, 106, 105, 30, 100, 108, 31, 20, 4, 29, 107, 32, 26, 22, 27, 33, 8, 7, 6, 0, 34, 21,
    9, 25, 35, 23, 10, 5, 44, 36, 28, 11, 17, 37, 24, 13, 16, 1, 38, 12, 14, 54, 39, 18, 15, 55,
    111, 45, 19, 51, 56, 122, 46, 47, 52, 101, 48, 50, 42, 40, 110, 109,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    ColorCount { expected: usize, actual: usize },
    WrongReportLen { expected: usize, actual: usize },
}

impl fmt::Display for ReportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => write!(
                formatter,
                "Corsair peripheral Direct expects {expected} colours, got {actual}"
            ),
            Self::WrongReportLen { expected, actual } => write!(
                formatter,
                "Corsair peripheral report length {expected}, writer is {actual}"
            ),
        }
    }
}

impl std::error::Error for ReportError {}

#[derive(Debug)]
pub enum WriteError<E> {
    Report(ReportError),
    Transport(ExactWriteError<E>),
}

impl<E: fmt::Display> fmt::Display for WriteError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(formatter, "{error}"),
            Self::Transport(error) => {
                write!(
                    formatter,
                    "Corsair peripheral output report failed: {error}"
                )
            }
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for WriteError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Report(error) => Some(error),
            Self::Transport(error) => Some(error),
        }
    }
}

fn blank<const N: usize>() -> [u8; N] {
    [0; N]
}

fn report<const N: usize>(bytes: [u8; N]) -> OutputReport<N> {
    OutputReport::from_array(bytes)
}

fn lighting_control_byte(kind: Kind) -> u8 {
    match kind {
        Kind::Keyboard(_) | Kind::HeadsetStand | Kind::K65Mini | Kind::K55ProXt => 0x03,
        Kind::Mouse => 0x01,
        Kind::MouseMat => 0x04,
    }
}

#[must_use]
pub fn special_function_report() -> OutputReport<REPORT_LEN> {
    let mut bytes = blank::<REPORT_LEN>();
    bytes[1] = COMMAND_WRITE;
    bytes[2] = PROPERTY_SPECIAL_FUNCTION;
    bytes[3] = LIGHTING_CONTROL_SOFTWARE;
    report(bytes)
}

#[must_use]
pub fn lighting_control_report(kind: Kind) -> OutputReport<REPORT_LEN> {
    let mut bytes = blank::<REPORT_LEN>();
    bytes[1] = COMMAND_WRITE;
    bytes[2] = PROPERTY_LIGHTING_CONTROL;
    bytes[3] = LIGHTING_CONTROL_SOFTWARE;
    bytes[5] = lighting_control_byte(kind);
    report(bytes)
}

#[must_use]
pub fn k55_k95_setup_header() -> OutputReport<REPORT_LEN> {
    let mut bytes = blank::<REPORT_LEN>();
    bytes[1] = COMMAND_WRITE;
    bytes[2] = PROPERTY_LIGHTING_CONTROL;
    bytes[3] = 0x08;
    bytes[5] = 0x01;
    report(bytes)
}

#[must_use]
pub fn k55_k95_identifier_reports() -> [OutputReport<REPORT_LEN>; 4] {
    let skipped = KEY_MAPPING_K95_PLAT_ANSI;
    let mut identifier = 0_u8;
    let mut reports = core::array::from_fn(|_| report(blank::<REPORT_LEN>()));
    for report_slot in &mut reports {
        let mut bytes = blank::<REPORT_LEN>();
        bytes[1] = COMMAND_WRITE;
        bytes[2] = 0x40;
        bytes[3] = 0x1E;
        for slot in 0..30 {
            for skip in skipped {
                if identifier == skip {
                    identifier = identifier.saturating_add(1);
                }
            }
            bytes[5 + 2 * slot] = identifier;
            bytes[6 + 2 * slot] = 0xC0;
            identifier = identifier.saturating_add(1);
        }
        *report_slot = report(bytes);
    }
    reports
}

fn stream_packet(packet_id: u8, data: &[u8]) -> OutputReport<REPORT_LEN> {
    let mut bytes = blank::<REPORT_LEN>();
    bytes[1] = COMMAND_STREAM;
    bytes[2] = packet_id;
    bytes[3] = u8::try_from(data.len()).unwrap_or(u8::MAX);
    bytes[5..5 + data.len()].copy_from_slice(data);
    report(bytes)
}

fn submit_keyboard_full(channel: u8, packet_count: u8, finish: u8) -> OutputReport<REPORT_LEN> {
    let mut bytes = blank::<REPORT_LEN>();
    bytes[1] = COMMAND_WRITE;
    bytes[2] = PROPERTY_SUBMIT_KEYBOARD_COLOR_24;
    bytes[3] = channel;
    bytes[4] = packet_count;
    bytes[5] = finish;
    report(bytes)
}

fn key_map(layout: KeyboardLayout) -> &'static [u8] {
    match layout {
        KeyboardLayout::K95Plat => &KEYS_K95_PLAT,
        KeyboardLayout::K95 => &KEYS_K95,
        KeyboardLayout::K70Mk2 | KeyboardLayout::K70LuxRgb => &KEYS_K70_MK2,
        KeyboardLayout::K55 | KeyboardLayout::K68 | KeyboardLayout::Normal => &KEYS,
    }
}

fn scatter_planes(
    layout: KeyboardLayout,
    colors: &[Rgb8],
) -> ([u8; PLANE_LEN], [u8; PLANE_LEN], [u8; PLANE_LEN], u8) {
    let mut red = [0_u8; PLANE_LEN];
    let mut green = [0_u8; PLANE_LEN];
    let mut blue = [0_u8; PLANE_LEN];
    let map = key_map(layout);
    let data_sz = match layout {
        KeyboardLayout::K95Plat | KeyboardLayout::K95 => 48,
        _ => 24,
    };
    for (index, color) in colors.iter().enumerate() {
        let slot = usize::from(map[index]);
        red[slot] = color.r;
        green[slot] = color.g;
        blue[slot] = color.b;
    }
    (red, green, blue, data_sz)
}

fn stream_plane(plane: &[u8; PLANE_LEN], data_sz: u8, reports: &mut Vec<OutputReport<REPORT_LEN>>) {
    let third = usize::from(data_sz);
    reports.push(stream_packet(1, &plane[0..60]));
    reports.push(stream_packet(2, &plane[60..120]));
    reports.push(stream_packet(3, &plane[120..120 + third]));
}

#[must_use]
pub fn k55_zone_report(left: Rgb8, mid: Rgb8, right: Rgb8) -> OutputReport<REPORT_LEN> {
    let mut bytes = blank::<REPORT_LEN>();
    bytes[1] = COMMAND_WRITE;
    bytes[2] = PROPERTY_SUBMIT_KBZONES_COLOR_24;
    bytes[5] = left.r;
    bytes[6] = left.g;
    bytes[7] = left.b;
    bytes[8] = mid.r;
    bytes[9] = mid.g;
    bytes[10] = mid.b;
    bytes[11] = right.r;
    bytes[12] = right.g;
    bytes[13] = right.b;
    report(bytes)
}

#[must_use]
pub fn mouse_report(colors: &[Rgb8]) -> OutputReport<REPORT_LEN> {
    let mut bytes = blank::<REPORT_LEN>();
    bytes[1] = COMMAND_WRITE;
    bytes[2] = PROPERTY_SUBMIT_MOUSE_COLOR;
    bytes[3] = u8::try_from(colors.len()).unwrap_or(u8::MAX);
    for (index, color) in colors.iter().enumerate() {
        let base = 5 + index * 4;
        bytes[base] = u8::try_from(index).unwrap_or(u8::MAX);
        bytes[base + 1] = color.r;
        bytes[base + 2] = color.g;
        bytes[base + 3] = color.b;
    }
    report(bytes)
}

#[must_use]
pub fn mousemat_report(colors: &[Rgb8]) -> OutputReport<REPORT_LEN> {
    let mut bytes = blank::<REPORT_LEN>();
    bytes[1] = COMMAND_WRITE;
    bytes[2] = PROPERTY_SUBMIT_MOUSE_COLOR;
    bytes[3] = u8::try_from(colors.len()).unwrap_or(u8::MAX);
    for (index, color) in colors.iter().enumerate() {
        let base = 5 + index * 3;
        bytes[base] = color.r;
        bytes[base + 1] = color.g;
        bytes[base + 2] = color.b;
    }
    report(bytes)
}

fn remap_st100(colors: &[Rgb8; 9]) -> [Rgb8; 9] {
    let mut remapped = [Rgb8::BLACK; 9];
    for (source, dest) in ST100_REMAP.iter().enumerate() {
        remapped[*dest] = colors[source];
    }
    remapped
}

fn push_init(device: Device, reports: &mut Vec<OutputReport<REPORT_LEN>>) {
    if device.uses_special_function() {
        reports.push(special_function_report());
    }
    reports.push(lighting_control_report(device.kind));
    if device.uses_k55_k95_setup() {
        reports.push(k55_k95_setup_header());
        reports.extend(k55_k95_identifier_reports());
    }
}

/// Constructor `LightingControl` plus `SetLEDs` for 65-byte devices.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] when the slice length is not the
/// device's zone LED count. Returns [`ReportError::WrongReportLen`] for K65 Mini.
pub fn direct_reports(
    device: Device,
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<REPORT_LEN>>, ReportError> {
    if matches!(device.kind, Kind::K65Mini) {
        return Err(ReportError::WrongReportLen {
            expected: K65_MINI_REPORT_LEN,
            actual: REPORT_LEN,
        });
    }
    if colors.len() != device.led_count() {
        return Err(ReportError::ColorCount {
            expected: device.led_count(),
            actual: colors.len(),
        });
    }
    let mut reports = Vec::new();
    match device.kind {
        Kind::K55ProXt => {
            reports.extend(k55_pro_xt_init());
            reports.extend(k55_pro_xt_color_reports(colors));
        }
        Kind::Keyboard(KeyboardLayout::K55) => {
            push_init(device, &mut reports);
            reports.push(k55_zone_report(colors[0], colors[1], colors[2]));
        }
        Kind::Keyboard(layout) => {
            push_init(device, &mut reports);
            let (red, green, blue, data_sz) = scatter_planes(layout, colors);
            stream_plane(&red, data_sz, &mut reports);
            reports.push(submit_keyboard_full(1, 3, 1));
            stream_plane(&green, data_sz, &mut reports);
            reports.push(submit_keyboard_full(2, 3, 1));
            stream_plane(&blue, data_sz, &mut reports);
            reports.push(submit_keyboard_full(3, 3, 2));
        }
        Kind::Mouse => {
            push_init(device, &mut reports);
            reports.push(mouse_report(colors));
        }
        Kind::MouseMat => {
            push_init(device, &mut reports);
            reports.push(mousemat_report(colors));
        }
        Kind::HeadsetStand => {
            push_init(device, &mut reports);
            let mut nine = [Rgb8::BLACK; 9];
            nine.copy_from_slice(colors);
            reports.push(mousemat_report(&remap_st100(&nine)));
        }
        Kind::K65Mini => unreachable!("rejected above"),
    }
    Ok(reports)
}

#[must_use]
pub fn k55_pro_xt_init() -> [OutputReport<REPORT_LEN>; 3] {
    let mut first = blank::<REPORT_LEN>();
    first[1] = K65_WRITE_COMMAND;
    first[2] = 0x01;
    first[3] = 0x03;
    first[5] = 0x02;
    let mut second = blank::<REPORT_LEN>();
    second[1] = K65_WRITE_COMMAND;
    second[2] = 0x02;
    second[3] = 0x5F;
    let mut third = blank::<REPORT_LEN>();
    third[1] = K65_WRITE_COMMAND;
    third[2] = 0x0D;
    third[4] = 0x01;
    [report(first), report(second), report(third)]
}

fn k55_pro_xt_color_reports(colors: &[Rgb8]) -> [OutputReport<REPORT_LEN>; 7] {
    let mut bank = [0_u8; K55_PRO_XT_WIRE_BYTES];
    for (index, color) in colors.iter().enumerate() {
        let slot = usize::from(K55_PRO_XT_KEYS[index]);
        bank[slot] = color.r;
        bank[COLOR_BANK_SIZE + slot] = color.g;
        bank[COLOR_BANK_SIZE * 2 + slot] = color.b;
    }
    let mut first = blank::<REPORT_LEN>();
    first[1] = K65_WRITE_COMMAND;
    first[2] = 0x06;
    first[4] = 0x9B;
    first[5] = 0x01;
    first[12..12 + K55_PRO_XT_FIRST_PAYLOAD].copy_from_slice(&bank[..K55_PRO_XT_FIRST_PAYLOAD]);
    let mut reports = core::array::from_fn(|_| report(blank::<REPORT_LEN>()));
    reports[0] = report(first);
    let mut offset = K55_PRO_XT_FIRST_PAYLOAD;
    for packet in reports.iter_mut().skip(1) {
        let mut bytes = blank::<REPORT_LEN>();
        bytes[1] = K65_WRITE_COMMAND;
        bytes[2] = 0x07;
        bytes[4..4 + K55_PRO_XT_NEXT_PAYLOAD]
            .copy_from_slice(&bank[offset..offset + K55_PRO_XT_NEXT_PAYLOAD]);
        *packet = report(bytes);
        offset += K55_PRO_XT_NEXT_PAYLOAD;
    }
    reports
}

#[must_use]
pub fn k65_mini_init() -> [OutputReport<K65_MINI_REPORT_LEN>; 3] {
    let mut first = blank::<K65_MINI_REPORT_LEN>();
    first[1] = K65_WRITE_COMMAND;
    first[2] = 0x01;
    first[3] = 0x03;
    first[5] = 0x02;
    let mut second = blank::<K65_MINI_REPORT_LEN>();
    second[1] = K65_WRITE_COMMAND;
    second[2] = 0x02;
    second[3] = 0x6E;
    let mut third = blank::<K65_MINI_REPORT_LEN>();
    third[1] = K65_WRITE_COMMAND;
    third[2] = 0x0D;
    third[3] = 0x01;
    third[4] = 0x22;
    [report(first), report(second), report(third)]
}

/// `LightingControl` plus `SetLEDs` for the K65 Mini 1025-byte report.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] when the slice is not 64 colours.
pub fn k65_mini_direct_reports(
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<K65_MINI_REPORT_LEN>>, ReportError> {
    if colors.len() != 64 {
        return Err(ReportError::ColorCount {
            expected: 64,
            actual: colors.len(),
        });
    }
    let mut color = blank::<K65_MINI_REPORT_LEN>();
    color[1] = K65_WRITE_COMMAND;
    color[2] = 0x06;
    color[3] = 0x01;
    color[4] = 0x73;
    color[5] = 0x01;
    color[8] = 0x12;
    for (index, value) in colors.iter().enumerate() {
        let position = usize::from(K65_MINI_POSITIONS[index]);
        let base = 0x0A + position * 3;
        color[base] = value.r;
        color[base + 1] = value.g;
        color[base + 2] = value.b;
    }
    let mut reports = Vec::with_capacity(4);
    reports.extend(k65_mini_init());
    reports.push(report(color));
    Ok(reports)
}

fn write_reports<const N: usize, W: OutputWriter<N>>(
    writer: &mut W,
    reports: &[OutputReport<N>],
) -> Result<(), WriteError<W::Error>> {
    for packet in reports {
        write_exact(writer, packet).map_err(WriteError::Transport)?;
    }
    Ok(())
}

/// Sends constructor software-control packets then Direct colours.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the colour count is
/// wrong or the device needs the 1025-byte K65 Mini path.
pub fn apply_direct<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    device: Device,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let reports = direct_reports(device, colors).map_err(WriteError::Report)?;
    write_reports(writer, &reports)
}

/// Sends K65 Mini `LightingControl` then one 1025-byte Direct report.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the colour count is not 64.
pub fn apply_k65_mini<W: OutputWriter<K65_MINI_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let reports = k65_mini_direct_reports(colors).map_err(WriteError::Report)?;
    write_reports(writer, &reports)
}
