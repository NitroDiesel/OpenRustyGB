//! Razer report builders.
//!
//! Standard reports are 91-byte feature reports. The checksum XORs bytes 3 through 88
//! and is stored at byte 89. That range skips the report id, status, and transaction
//! id. Kraken V4 `hid_write` leaves the checksum at zero. The crate does not sleep
//! the native millisecond gaps.

use std::fmt;

use openrustygb_domain::Rgb8;

use crate::devices::{Matrix, device, led_id, report_index};

/// Standard feature report length, including the checksum and the reserved byte.
pub const REPORT_LEN: usize = 91;
/// Addressable frame length (`razer_argb_report`).
pub const ARGB_REPORT_LEN: usize = 321;
/// Classic Kraken output report length.
pub const KRAKEN_REPORT_LEN: usize = 37;
/// Kraken V3 output report length.
pub const KRAKEN_V3_REPORT_LEN: usize = 15;
/// Kraken V4 output report length.
pub const KRAKEN_V4_REPORT_LEN: usize = 64;
/// Hanbo output report length, including the leading dummy byte.
pub const HANBO_REPORT_LEN: usize = 65;

const LED_SCROLL: u8 = 0x01;
const LED_LOGO: u8 = 0x04;
const LED_BACKLIGHT: u8 = 0x05;
const TARTARUS: u16 = 0x0208;
const DEATHADDER: u16 = 0x0043;
const NAGA_EPIC: u16 = 0x003E;
const MAMBA_WIRED: u16 = 0x0024;
const MAMBA_WIRELESS: u16 = 0x0025;
const ORBWEAVER: u16 = 0x0207;

/// A report that would be sent on `HID`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuiltReport {
    /// Raw bytes, including a report id when the native struct has one.
    pub bytes: Vec<u8>,
    /// `true` for `hid_send_feature_report`. `false` for `hid_write`.
    pub feature: bool,
}

/// The color list or the product cannot form the native report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// The product is not in the device table.
    UnknownProduct,
    /// The product uses a different protocol.
    NotThisProtocol,
    /// Fewer colors than the matrix or the command reads.
    ShortColors,
    /// More colors than the matrix reads.
    ColorCount,
    /// The color copy would leave the native argument array.
    ColorCopyExceedsReport,
    /// The matrix has no columns, so `stop_col` would wrap.
    EmptyMatrix,
    /// `stop` is below `start`.
    StopBeforeStart,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::UnknownProduct => "product is not in the Razer device table",
            Self::NotThisProtocol => "product does not use this Razer report",
            Self::ShortColors => "color list is shorter than the report reads",
            Self::ColorCount => "color list is longer than the matrix",
            Self::ColorCopyExceedsReport => "color copy would pass the end of the report",
            Self::EmptyMatrix => "matrix has no columns",
            Self::StopBeforeStart => "stop column is below the start column",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for PrepareError {}

/// The transport rejected a report before it counted as sent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SinkError;

impl fmt::Display for SinkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the HID transport rejected the report")
    }
}

impl std::error::Error for SinkError {}

/// Failure while building or sending.
#[derive(Debug)]
pub enum ApplyError {
    /// The report was rejected before a write.
    Prepare(PrepareError),
    /// The transport rejected the report.
    Transport(SinkError),
}

impl fmt::Display for ApplyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prepare(error) => error.fmt(formatter),
            Self::Transport(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for ApplyError {}

impl From<PrepareError> for ApplyError {
    fn from(value: PrepareError) -> Self {
        Self::Prepare(value)
    }
}

impl From<SinkError> for ApplyError {
    fn from(value: SinkError) -> Self {
        Self::Transport(value)
    }
}

/// Destination for a built report. Implementations count a success only after acceptance.
pub trait ReportSink {
    /// # Errors
    ///
    /// Returns an error when the feature report is rejected.
    fn write_feature(&mut self, bytes: &[u8]) -> Result<(), SinkError>;

    /// # Errors
    ///
    /// Returns an error when the output report is rejected.
    fn write_output(&mut self, bytes: &[u8]) -> Result<(), SinkError>;
}

/// Build `SetLEDs` reports, then submit them.
///
/// # Errors
///
/// Returns a prepare error before any write when the color list does not match the
/// matrix or the copy would leave the report. Returns a transport error when a
/// write is rejected. A rejected write is not a success.
pub fn apply_direct(
    product: u16,
    colors: &[Rgb8],
    sink: &mut impl ReportSink,
) -> Result<(), ApplyError> {
    let reports = direct_reports(product, colors)?;
    Ok(apply_reports(&reports, sink)?)
}

/// Submit already built reports in order.
///
/// # Errors
///
/// Returns the transport error of the first rejected report.
pub fn apply_reports(reports: &[BuiltReport], sink: &mut impl ReportSink) -> Result<(), SinkError> {
    for report in reports {
        if report.feature {
            sink.write_feature(&report.bytes)?;
        } else {
            sink.write_output(&report.bytes)?;
        }
    }
    Ok(())
}

/// `SetLEDs` for one product. Matrix type `none` yields an empty list after the
/// color count is checked. Addressable devices do not append the custom-mode report.
///
/// # Errors
///
/// Returns an error when the product is unknown or the colors do not fit a row.
pub fn direct_reports(product: u16, colors: &[Rgb8]) -> Result<Vec<BuiltReport>, PrepareError> {
    let dev = device(product).ok_or(PrepareError::UnknownProduct)?;
    let rows = split_rows(dev.rows, dev.cols, colors)?;
    match dev.matrix {
        Matrix::None => Ok(Vec::new()),
        Matrix::Custom => direct_custom(product, &rows),
        Matrix::Standard => framed(product, &rows, FrameKind::Standard),
        Matrix::Extended => framed(product, &rows, FrameKind::Extended),
        Matrix::Linear => framed(product, &rows, FrameKind::Linear),
        Matrix::ExtendedArgb => framed(product, &rows, FrameKind::Argb),
    }
}

/// One static-color command. Storage is `NO_SAVE`.
///
/// # Errors
///
/// Returns an error when the product is unknown.
pub fn static_reports(product: u16, color: Rgb8) -> Result<Vec<BuiltReport>, PrepareError> {
    let dev = device(product).ok_or(PrepareError::UnknownProduct)?;
    let led = led_id(product);
    match dev.matrix {
        Matrix::None => Ok(Vec::new()),
        Matrix::Standard | Matrix::Linear => Ok(vec![feature(
            product,
            0x03,
            0x0A,
            0x04,
            &[0x06, color.r, color.g, color.b],
        )?]),
        Matrix::Extended | Matrix::ExtendedArgb => Ok(vec![feature(
            product,
            0x0F,
            0x02,
            0x09,
            &[0, led, 0x01, 0, 0, 0x01, color.r, color.g, color.b],
        )?]),
        Matrix::Custom => static_custom(product, color),
    }
}

/// One off command. The extended size argument is decimal 6.
///
/// # Errors
///
/// Returns an error when the product is unknown.
pub fn off_reports(product: u16) -> Result<Vec<BuiltReport>, PrepareError> {
    let dev = device(product).ok_or(PrepareError::UnknownProduct)?;
    let led = led_id(product);
    match dev.matrix {
        Matrix::None => Ok(Vec::new()),
        Matrix::Standard | Matrix::Linear => Ok(vec![feature(product, 0x03, 0x0A, 0x01, &[0])?]),
        Matrix::Extended | Matrix::ExtendedArgb => {
            Ok(vec![feature(product, 0x0F, 0x02, 0x06, &[0, led, 0])?])
        }
        Matrix::Custom => off_custom(product),
    }
}

/// One wave command. Extended reports store direction and then the literal `28`.
///
/// # Errors
///
/// Returns an error when the product is unknown.
pub fn wave_reports(product: u16, direction: u8) -> Result<Vec<BuiltReport>, PrepareError> {
    let dev = device(product).ok_or(PrepareError::UnknownProduct)?;
    let led = led_id(product);
    match dev.matrix {
        Matrix::Standard | Matrix::Linear => Ok(vec![feature(
            product,
            0x03,
            0x0A,
            0x02,
            &[0x01, direction],
        )?]),
        Matrix::Extended | Matrix::ExtendedArgb => Ok(vec![feature(
            product,
            0x0F,
            0x02,
            0x06,
            &[0, led, 0x04, direction, 0x28],
        )?]),
        Matrix::Custom if product == ORBWEAVER => Ok(vec![feature(
            product,
            0x03,
            0x0A,
            0x02,
            &[0x01, direction],
        )?]),
        Matrix::None | Matrix::Custom => Ok(Vec::new()),
    }
}

/// Addressable zone-size report. A zero size stores the zone number. Any other size stores `19`.
///
/// # Errors
///
/// Returns an error when the product is unknown.
pub fn addressable_sizes(product: u16, zones: [u8; 6]) -> Result<BuiltReport, PrepareError> {
    let mut args = [0u8; 13];
    args[0] = 0x06;
    for (index, size) in zones.iter().enumerate() {
        let zone_number =
            u8::try_from(index + 1).map_err(|_| PrepareError::ColorCopyExceedsReport)?;
        let marker = if *size == 0 { zone_number } else { 0x19 };
        args[1 + index * 2] = marker;
        args[2 + index * 2] = *size;
    }
    feature(product, 0x0F, 0x08, 0x0D, &args)
}

/// Addressable startup-detect report. `enable` is stored as 0 or 1.
///
/// # Errors
///
/// Returns an error when the product is unknown.
pub fn addressable_startup(product: u16, enable: bool) -> Result<BuiltReport, PrepareError> {
    feature(product, 0x00, 0x44, 0x01, &[u8::from(enable)])
}

/// Classic Kraken static color. Classic and Classic Alt send the effect byte only.
///
/// # Errors
///
/// Returns an error when the product is not a classic Kraken.
pub fn kraken_static(product: u16, color: Rgb8) -> Result<Vec<BuiltReport>, PrepareError> {
    let map = kraken_map(product)?;
    let mut reports = Vec::new();
    if map.send_rgb {
        reports.push(output(kraken_bytes(
            map.breathing,
            3,
            &[color.r, color.g, color.b],
        )));
    }
    reports.push(output(kraken_bytes(map.led_mode, 0x01, &[0x01])));
    Ok(reports)
}

/// Kraken V3 direct colors. The color list must equal the device column count.
///
/// # Errors
///
/// Returns an error when the product is not a V3 headset or the colors do not fit.
pub fn kraken_v3_direct(product: u16, colors: &[Rgb8]) -> Result<BuiltReport, PrepareError> {
    let cols = v3_cols(product)?;
    if colors.len() != cols {
        return Err(color_len(colors.len(), cols));
    }
    if 1 + cols * 3 > 13 {
        return Err(PrepareError::ColorCopyExceedsReport);
    }
    let mut bytes = vec![0u8; KRAKEN_V3_REPORT_LEN];
    bytes[0] = 0x40;
    bytes[1] = 0x03;
    for (index, color) in colors.iter().enumerate() {
        let at = 3 + index * 3;
        bytes[at] = color.r;
        bytes[at + 1] = color.g;
        bytes[at + 2] = color.b;
    }
    Ok(output(bytes))
}

/// Kraken V3 wave mode. Arguments are `00 0F 03`.
///
/// # Errors
///
/// Returns an error when the product is not a V3 headset.
pub fn kraken_v3_wave(product: u16) -> Result<BuiltReport, PrepareError> {
    v3_cols(product)?;
    let mut bytes = vec![0u8; KRAKEN_V3_REPORT_LEN];
    bytes[0] = 0x40;
    bytes[1] = 0x01;
    bytes[3] = 0x0F;
    bytes[4] = 0x03;
    Ok(output(bytes))
}

/// Kraken V4 direct colors. The send path does not stamp the checksum.
///
/// # Errors
///
/// Returns an error when the product is not a V4 headset or the colors do not fit.
pub fn kraken_v4_direct(product: u16, colors: &[Rgb8]) -> Result<BuiltReport, PrepareError> {
    let cols = v4_cols(product)?;
    if colors.len() != cols {
        return Err(color_len(colors.len(), cols));
    }
    let payload = 5 + cols * 3;
    if payload > 52 {
        return Err(PrepareError::ColorCopyExceedsReport);
    }
    let data_size = u8::try_from(payload).map_err(|_| PrepareError::ColorCopyExceedsReport)?;
    let mut bytes = v4_base(product, 0x0F, 0x03, data_size)?;
    let stop = u8::try_from(cols - 1).map_err(|_| PrepareError::EmptyMatrix)?;
    bytes[14] = stop;
    for (index, color) in colors.iter().enumerate() {
        let at = 15 + index * 3;
        bytes[at] = color.r;
        bytes[at + 1] = color.g;
        bytes[at + 2] = color.b;
    }
    Ok(output(bytes))
}

/// Kraken V4 wave. Command byte `C0`, mode arguments `01` and `04`.
///
/// # Errors
///
/// Returns an error when the product is not a V4 headset.
pub fn kraken_v4_wave(product: u16) -> Result<BuiltReport, PrepareError> {
    let mut bytes = v4_base(product, 0x00, 0x00, 0x05)?;
    bytes[10] = 0xC0;
    bytes[12] = 0x01;
    bytes[13] = 0x04;
    Ok(output(bytes))
}

/// Hanbo zone colors in green, red, blue order.
///
/// Zone 0 keeps command `32`. Any other zone stores command `40`. The prefix is the
/// decimal zone index appended to `0107000000000` and parsed as hex pairs. An odd
/// trailing nibble is dropped.
///
/// # Errors
///
/// Returns an error when the colors would pass argument byte 62.
pub fn hanbo_zone(zone: u8, colors: &[Rgb8]) -> Result<BuiltReport, PrepareError> {
    let prefix = hanbo_prefix(zone);
    if prefix.len() + colors.len() * 3 > 63 {
        return Err(PrepareError::ColorCopyExceedsReport);
    }
    let mut bytes = vec![0u8; HANBO_REPORT_LEN];
    bytes[1] = if zone > 0 { 0x40 } else { 0x32 };
    bytes[2..2 + prefix.len()].copy_from_slice(&prefix);
    let mut at = 2 + prefix.len();
    for color in colors {
        bytes[at] = color.g;
        bytes[at + 1] = color.r;
        bytes[at + 2] = color.b;
        at += 3;
    }
    Ok(output(bytes))
}

#[derive(Clone, Copy)]
enum FrameKind {
    Standard,
    Extended,
    Linear,
    Argb,
}

fn framed(
    product: u16,
    rows: &[&[Rgb8]],
    kind: FrameKind,
) -> Result<Vec<BuiltReport>, PrepareError> {
    let mut out = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let row_u = u8::try_from(index).map_err(|_| PrepareError::ColorCopyExceedsReport)?;
        let stop = last_column(row.len())?;
        let raw = rgb_bytes(row);
        let report = match kind {
            FrameKind::Standard => standard_frame(product, row_u, 0, stop, &raw)?,
            FrameKind::Extended => extended_frame(product, row_u, 0, stop, &raw)?,
            FrameKind::Linear => linear_frame(product, 0, stop, &raw)?,
            FrameKind::Argb => argb_frame(row_u, stop, &raw)?,
        };
        out.push(report);
    }
    match kind {
        FrameKind::Standard | FrameKind::Linear => out.push(custom_standard(product)?),
        FrameKind::Extended => out.push(custom_extended(product)?),
        FrameKind::Argb => {}
    }
    Ok(out)
}

fn direct_custom(product: u16, rows: &[&[Rgb8]]) -> Result<Vec<BuiltReport>, PrepareError> {
    let mut out = Vec::new();
    match product {
        TARTARUS => {
            let color = first_color(rows)?;
            out.push(led_rgb(product, LED_BACKLIGHT, color)?);
            out.push(led_effect(product, LED_BACKLIGHT, 0)?);
        }
        DEATHADDER => {
            let (scroll, logo) = two_colors(rows)?;
            out.push(led_rgb(product, LED_SCROLL, scroll)?);
            out.push(led_rgb(product, LED_LOGO, logo)?);
            out.push(led_effect(product, LED_SCROLL, 0)?);
            out.push(led_effect(product, LED_LOGO, 0)?);
        }
        NAGA_EPIC => {
            let (scroll, backlight) = two_colors(rows)?;
            out.push(led_rgb(product, LED_SCROLL, scroll)?);
            out.push(led_rgb(product, LED_BACKLIGHT, backlight)?);
            out.push(led_effect(product, LED_SCROLL, 0)?);
            out.push(led_effect(product, LED_BACKLIGHT, 0)?);
        }
        MAMBA_WIRED | MAMBA_WIRELESS => {
            out.push(led_rgb(product, LED_SCROLL, first_color(rows)?)?);
            out.push(led_effect(product, LED_SCROLL, 0)?);
        }
        ORBWEAVER => orbweaver_frames(product, rows, &mut out)?,
        _ => {}
    }
    Ok(out)
}

fn static_custom(product: u16, color: Rgb8) -> Result<Vec<BuiltReport>, PrepareError> {
    let mut out = Vec::new();
    match product {
        TARTARUS => {
            out.push(led_rgb(product, LED_BACKLIGHT, color)?);
            out.push(led_effect(product, LED_BACKLIGHT, 0)?);
        }
        DEATHADDER => {
            out.push(led_rgb(product, LED_SCROLL, color)?);
            out.push(led_effect(product, LED_SCROLL, 0)?);
            out.push(led_rgb(product, LED_LOGO, color)?);
            out.push(led_effect(product, LED_LOGO, 0)?);
        }
        NAGA_EPIC => {
            out.push(led_rgb(product, LED_SCROLL, color)?);
            out.push(led_effect(product, LED_SCROLL, 0)?);
            out.push(led_rgb(product, LED_BACKLIGHT, color)?);
            out.push(led_effect(product, LED_BACKLIGHT, 0)?);
        }
        MAMBA_WIRED | MAMBA_WIRELESS => {
            out.push(led_rgb(product, LED_SCROLL, color)?);
            out.push(led_effect(product, LED_SCROLL, 0)?);
        }
        ORBWEAVER => out.push(feature(
            product,
            0x03,
            0x0A,
            0x04,
            &[0x06, color.r, color.g, color.b],
        )?),
        _ => {}
    }
    Ok(out)
}

fn off_custom(product: u16) -> Result<Vec<BuiltReport>, PrepareError> {
    static_custom(product, Rgb8::BLACK).map(|mut reports| {
        if product == ORBWEAVER {
            reports.clear();
            if let Ok(report) = feature(product, 0x03, 0x0A, 0x01, &[0]) {
                reports.push(report);
            }
        }
        reports
    })
}

fn orbweaver_frames(
    product: u16,
    rows: &[&[Rgb8]],
    out: &mut Vec<BuiltReport>,
) -> Result<(), PrepareError> {
    for (index, row) in rows.iter().enumerate() {
        let row_u = u8::try_from(index).map_err(|_| PrepareError::ColorCopyExceedsReport)?;
        if index == 3 {
            let mut raw = vec![0u8; 18];
            if let Some(color) = row.first() {
                raw[0] = color.r;
                raw[1] = color.g;
                raw[2] = color.b;
            }
            let mut at = 6;
            for color in row.iter().skip(1) {
                raw[at] = color.r;
                raw[at + 1] = color.g;
                raw[at + 2] = color.b;
                at += 3;
            }
            out.push(standard_frame(product, row_u + 1, 1, 6, &raw)?);
        } else {
            let stop = last_column(row.len())?.saturating_add(1);
            out.push(standard_frame(
                product,
                row_u + 1,
                1,
                stop,
                &rgb_bytes(row),
            )?);
        }
    }
    out.push(custom_standard(product)?);
    Ok(())
}

fn standard_frame(
    product: u16,
    row: u8,
    start: u8,
    stop: u8,
    raw: &[u8],
) -> Result<BuiltReport, PrepareError> {
    let row_len = span(start, stop, raw, 76)?;
    let mut args = vec![0u8; 4 + row_len];
    args[0] = 0xFF;
    args[1] = row;
    args[2] = start;
    args[3] = stop;
    args[4..].copy_from_slice(&raw[..row_len]);
    let data_size = u8::try_from(row_len + 4).map_err(|_| PrepareError::ColorCopyExceedsReport)?;
    feature(product, 0x03, 0x0B, data_size, &args)
}

fn extended_frame(
    product: u16,
    row: u8,
    start: u8,
    stop: u8,
    raw: &[u8],
) -> Result<BuiltReport, PrepareError> {
    let row_len = span(start, stop, raw, 75)?;
    let mut args = vec![0u8; 5 + row_len];
    args[2] = row;
    args[3] = start;
    args[4] = stop;
    args[5..].copy_from_slice(&raw[..row_len]);
    let data_size = u8::try_from(row_len + 5).map_err(|_| PrepareError::ColorCopyExceedsReport)?;
    feature(product, 0x0F, 0x03, data_size, &args)
}

fn linear_frame(
    product: u16,
    start: u8,
    stop: u8,
    raw: &[u8],
) -> Result<BuiltReport, PrepareError> {
    let row_len = span(start, stop, raw, 78)?;
    let mut args = vec![0u8; 2 + row_len];
    args[0] = start;
    args[1] = stop;
    args[2..].copy_from_slice(&raw[..row_len]);
    feature(product, 0x03, 0x0C, 0x32, &args)
}

fn argb_frame(row: u8, stop: u8, raw: &[u8]) -> Result<BuiltReport, PrepareError> {
    let copy = (usize::from(stop) + 1) * 3;
    if raw.len() < copy {
        return Err(PrepareError::ShortColors);
    }
    if copy > 315 {
        return Err(PrepareError::ColorCopyExceedsReport);
    }
    let mut bytes = vec![0u8; ARGB_REPORT_LEN];
    bytes[1] = if row < 5 { 0x04 } else { 0x84 };
    bytes[2] = row;
    bytes[3] = row;
    bytes[5] = stop;
    bytes[6..6 + copy].copy_from_slice(&raw[..copy]);
    Ok(BuiltReport {
        bytes,
        feature: true,
    })
}

fn custom_standard(product: u16) -> Result<BuiltReport, PrepareError> {
    feature(product, 0x03, 0x0A, 0x02, &[0x05, 0])
}

fn custom_extended(product: u16) -> Result<BuiltReport, PrepareError> {
    feature(product, 0x0F, 0x02, 0x0C, &[0, 0, 0x08])
}

fn led_rgb(product: u16, led: u8, color: Rgb8) -> Result<BuiltReport, PrepareError> {
    feature(
        product,
        0x03,
        0x01,
        0x05,
        &[0, led, color.r, color.g, color.b],
    )
}

fn led_effect(product: u16, led: u8, effect: u8) -> Result<BuiltReport, PrepareError> {
    let stored = if effect > 5 { 5 } else { effect };
    feature(product, 0x03, 0x02, 0x03, &[0, led, stored])
}

fn feature(
    product: u16,
    class: u8,
    command: u8,
    data_size: u8,
    args: &[u8],
) -> Result<BuiltReport, PrepareError> {
    let dev = device(product).ok_or(PrepareError::UnknownProduct)?;
    if args.len() > 80 {
        return Err(PrepareError::ColorCopyExceedsReport);
    }
    let mut bytes = vec![0u8; REPORT_LEN];
    bytes[0] = report_index(product);
    bytes[2] = dev.transaction;
    bytes[6] = data_size;
    bytes[7] = class;
    bytes[8] = command;
    bytes[9..9 + args.len()].copy_from_slice(args);
    bytes[89] = xor_crc(&bytes);
    Ok(BuiltReport {
        bytes,
        feature: true,
    })
}

fn xor_crc(bytes: &[u8]) -> u8 {
    let mut crc = 0u8;
    for value in &bytes[3..89] {
        crc ^= *value;
    }
    crc
}

fn output(bytes: Vec<u8>) -> BuiltReport {
    BuiltReport {
        bytes,
        feature: false,
    }
}

struct KrakenMap {
    led_mode: u16,
    breathing: u16,
    send_rgb: bool,
}

fn kraken_map(product: u16) -> Result<KrakenMap, PrepareError> {
    let map = match product {
        0x0501 | 0x0506 => KrakenMap {
            led_mode: 0x1008,
            breathing: 0x15DE,
            send_rgb: false,
        },
        0x0504 => KrakenMap {
            led_mode: 0x1008,
            breathing: 0x15DE,
            send_rgb: true,
        },
        0x0510 | 0x0560 | 0x0527 => KrakenMap {
            led_mode: 0x172D,
            breathing: 0x1741,
            send_rgb: true,
        },
        _ => return Err(PrepareError::NotThisProtocol),
    };
    Ok(map)
}

fn kraken_bytes(address: u16, length: u8, args: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0u8; KRAKEN_REPORT_LEN];
    let [high, low] = address.to_be_bytes();
    bytes[0] = 0x04;
    bytes[1] = 0x40;
    bytes[2] = length;
    bytes[3] = high;
    bytes[4] = low;
    let count = args.len().min(32);
    bytes[5..5 + count].copy_from_slice(&args[..count]);
    bytes
}

fn v3_cols(product: u16) -> Result<usize, PrepareError> {
    if !matches!(product, 0x0533 | 0x0537 | 0x0549 | 0x0554) {
        return Err(PrepareError::NotThisProtocol);
    }
    let dev = device(product).ok_or(PrepareError::UnknownProduct)?;
    Ok(usize::from(dev.cols))
}

fn v4_cols(product: u16) -> Result<usize, PrepareError> {
    if !is_v4(product) {
        return Err(PrepareError::NotThisProtocol);
    }
    let dev = device(product).ok_or(PrepareError::UnknownProduct)?;
    if dev.cols == 0 {
        return Err(PrepareError::EmptyMatrix);
    }
    Ok(usize::from(dev.cols))
}

fn v4_base(product: u16, class: u8, command: u8, data_size: u8) -> Result<Vec<u8>, PrepareError> {
    if !is_v4(product) {
        return Err(PrepareError::NotThisProtocol);
    }
    let dev = device(product).ok_or(PrepareError::UnknownProduct)?;
    let mut bytes = vec![0u8; KRAKEN_V4_REPORT_LEN];
    bytes[0] = 0x02;
    bytes[2] = dev.transaction;
    bytes[6] = data_size;
    bytes[7] = class;
    bytes[8] = command;
    bytes[9] = if matches!(product, 0x056C | 0x0588) {
        0x80
    } else {
        0
    };
    // `razer_usb_send` does not write the checksum. Byte 62 stays zero.
    Ok(bytes)
}

fn is_v4(product: u16) -> bool {
    matches!(product, 0x056B | 0x056C | 0x0587 | 0x0588)
}

fn hanbo_prefix(zone: u8) -> Vec<u8> {
    let text = format!("0107000000000{zone}");
    let raw = text.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index + 1 < raw.len() {
        let high = raw[index] - b'0';
        let low = raw[index + 1] - b'0';
        out.push((high << 4) | low);
        index += 2;
    }
    out
}

fn split_rows(rows: u8, cols: u8, colors: &[Rgb8]) -> Result<Vec<&[Rgb8]>, PrepareError> {
    let need = usize::from(rows) * usize::from(cols);
    if colors.len() != need {
        return Err(color_len(colors.len(), need));
    }
    if cols == 0 {
        return Ok(Vec::new());
    }
    Ok(colors.chunks(usize::from(cols)).collect())
}

fn color_len(got: usize, need: usize) -> PrepareError {
    if got < need {
        PrepareError::ShortColors
    } else {
        PrepareError::ColorCount
    }
}

fn span(start: u8, stop: u8, raw: &[u8], limit: usize) -> Result<usize, PrepareError> {
    if stop < start {
        return Err(PrepareError::StopBeforeStart);
    }
    let count = usize::from(stop - start) + 1;
    let row_len = count * 3;
    if raw.len() < row_len {
        return Err(PrepareError::ShortColors);
    }
    if row_len > limit {
        return Err(PrepareError::ColorCopyExceedsReport);
    }
    Ok(row_len)
}

fn last_column(len: usize) -> Result<u8, PrepareError> {
    len.checked_sub(1)
        .and_then(|value| u8::try_from(value).ok())
        .ok_or(PrepareError::EmptyMatrix)
}

fn rgb_bytes(colors: &[Rgb8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(colors.len() * 3);
    for color in colors {
        raw.extend([color.r, color.g, color.b]);
    }
    raw
}

fn first_color(rows: &[&[Rgb8]]) -> Result<Rgb8, PrepareError> {
    rows.first()
        .and_then(|row| row.first().copied())
        .ok_or(PrepareError::ShortColors)
}

fn two_colors(rows: &[&[Rgb8]]) -> Result<(Rgb8, Rgb8), PrepareError> {
    let row = rows.first().ok_or(PrepareError::ShortColors)?;
    let left = row.first().copied().ok_or(PrepareError::ShortColors)?;
    let right = row.get(1).copied().ok_or(PrepareError::ShortColors)?;
    Ok((left, right))
}

#[cfg(test)]
mod tests {
    use super::{
        ApplyError, HANBO_REPORT_LEN, KRAKEN_V3_REPORT_LEN, KRAKEN_V4_REPORT_LEN, PrepareError,
        ReportSink, SinkError, addressable_sizes, addressable_startup, apply_direct,
        direct_reports, hanbo_zone, kraken_static, kraken_v3_direct, kraken_v3_wave,
        kraken_v4_direct, kraken_v4_wave, off_reports, static_reports, wave_reports,
    };
    use crate::devices::{device, led_id, max_brightness, report_index};
    use openrustygb_domain::Rgb8;

    struct Counting {
        successes: u32,
        fail: bool,
    }

    impl ReportSink for Counting {
        fn write_feature(&mut self, _bytes: &[u8]) -> Result<(), SinkError> {
            self.accept()
        }

        fn write_output(&mut self, _bytes: &[u8]) -> Result<(), SinkError> {
            self.accept()
        }
    }

    impl Counting {
        fn accept(&mut self) -> Result<(), SinkError> {
            if self.fail {
                return Err(SinkError);
            }
            self.successes = self.successes.wrapping_add(1);
            Ok(())
        }
    }

    fn color(r: u8, g: u8, b: u8) -> Rgb8 {
        Rgb8::new(r, g, b)
    }

    #[test]
    fn extended_direct_checksum_and_custom_mode() {
        let reports = direct_reports(0x023F, &[color(0x11, 0x22, 0x33)]).unwrap();
        assert_eq!(reports.len(), 2);
        assert!(
            reports
                .iter()
                .all(|report| report.feature && report.bytes.len() == 91)
        );
        let frame = &reports[0].bytes;
        assert_eq!(frame[0], 0);
        assert_eq!(frame[2], device(0x023F).unwrap().transaction);
        assert_eq!(&frame[6..9], &[0x08, 0x0F, 0x03]);
        assert_eq!(&frame[11..17], &[0x00, 0x00, 0x00, 0x11, 0x22, 0x33]);
        assert_eq!(frame[89], 0x04);
        let mode = &reports[1].bytes;
        assert_eq!(&mode[6..9], &[0x0C, 0x0F, 0x02]);
        assert_eq!(&mode[9..12], &[0x00, 0x00, 0x08]);
        assert_eq!(mode[89], 0x09);
    }

    #[test]
    fn short_colors_do_not_count_a_write_and_transport_failure_does_not_either() {
        let mut sink = Counting {
            successes: 0,
            fail: false,
        };
        let error = apply_direct(0x023F, &[], &mut sink).unwrap_err();
        assert!(matches!(
            error,
            ApplyError::Prepare(PrepareError::ShortColors)
        ));
        assert_eq!(sink.successes, 0);

        sink.fail = true;
        let error = apply_direct(0x023F, &[color(1, 2, 3)], &mut sink).unwrap_err();
        assert!(matches!(error, ApplyError::Transport(SinkError)));
        assert_eq!(sink.successes, 0);
    }

    #[test]
    fn standard_static_off_wave_and_leviathan_report_index() {
        let static_report = &static_reports(0x0246, color(0x11, 0x22, 0x33)).unwrap()[0].bytes;
        assert_eq!(
            &static_report[6..13],
            &[0x04, 0x03, 0x0A, 0x06, 0x11, 0x22, 0x33]
        );
        assert_eq!(static_report[89], 0x0B);
        let off = &off_reports(0x0246).unwrap()[0].bytes;
        assert_eq!(&off[6..10], &[0x01, 0x03, 0x0A, 0x00]);
        assert_eq!(off[89], 0x08);
        let wave = &wave_reports(0x0246, 0x02).unwrap()[0].bytes;
        assert_eq!(&wave[9..11], &[0x01, 0x02]);
        assert_eq!(report_index(0x0532), 0x07);
        assert_eq!(
            static_reports(0x0532, color(1, 2, 3)).unwrap()[0].bytes[0],
            0x07
        );
        assert_eq!(led_id(0x00B9), 0);
        assert_eq!(led_id(0x023F), 0x05);
        assert_eq!(max_brightness(0x0098), 100);
        assert_eq!(max_brightness(0x023F), 255);
    }

    #[test]
    fn december_extended_frames_keep_product_geometry_and_transaction_ids() {
        for (pid, rows, cols, tx) in [
            (0x02E4, 6, 22, 0x3F),
            (0x00E2, 1, 13, 0x1F),
            (0x00E3, 1, 13, 0x1F),
            (0x00E7, 1, 3, 0x1F),
            (0x00E8, 1, 3, 0x1F),
            (0x00F1, 1, 8, 0xFF),
            (0x0F28, 1, 12, 0x1F),
        ] {
            let reports = direct_reports(pid, &vec![color(9, 8, 7); rows * cols]).unwrap();
            assert_eq!(reports.len(), rows + 1);
            assert!(reports.iter().all(|r| r.bytes[2] == tx));
            assert!(direct_reports(pid, &vec![color(9, 8, 7); rows * cols - 1]).is_err());
        }
    }

    #[test]
    fn linear_firefly_keeps_data_size_32_and_none_matrix_sends_nothing() {
        let colors = vec![color(9, 8, 7); 15];
        let reports = direct_reports(0x0C00, &colors).unwrap();
        assert_eq!(reports[0].bytes[6], 0x32);
        assert_eq!(&reports[0].bytes[7..9], &[0x03, 0x0C]);
        assert_eq!(&reports[0].bytes[9..11], &[0x00, 14]);
        assert_eq!(&reports[0].bytes[11..14], &[9, 8, 7]);
        assert_eq!(direct_reports(0x0504, &[color(1, 2, 3)]).unwrap(), []);
        assert!(matches!(
            direct_reports(0x0504, &[]).unwrap_err(),
            PrepareError::ShortColors
        ));
    }

    #[test]
    fn custom_devices_and_orbweaver_gap() {
        let tartarus = direct_reports(0x0208, &[color(1, 2, 3)]).unwrap();
        assert_eq!(tartarus[0].bytes[10], 0x05);
        assert_eq!(&tartarus[0].bytes[11..14], &[1, 2, 3]);
        assert_eq!(tartarus[1].bytes[8], 0x02);
        let death = direct_reports(0x0043, &[color(1, 2, 3), color(4, 5, 6)]).unwrap();
        assert_eq!(death.len(), 4);
        assert_eq!(death[0].bytes[10], 0x01);
        assert_eq!(death[1].bytes[10], 0x04);
        let naga = direct_reports(0x003E, &[color(1, 2, 3), color(4, 5, 6)]).unwrap();
        assert_eq!(naga[1].bytes[10], 0x05);
        let mut orb = vec![color(0xAA, 0xAA, 0xAA); 20];
        orb[15] = color(0x10, 0x20, 0x30);
        let frames = direct_reports(0x0207, &orb).unwrap();
        assert_eq!(frames.len(), 5);
        assert_eq!(&frames[0].bytes[9..13], &[0xFF, 1, 1, 5]);
        assert_eq!(&frames[3].bytes[9..13], &[0xFF, 4, 1, 6]);
        assert_eq!(&frames[3].bytes[16..19], &[0, 0, 0]);
        assert_eq!(frames[4].bytes[9], 0x05);
    }

    #[test]
    fn addressable_frames_sizes_and_startup() {
        let colors = vec![color(1, 2, 3); 480];
        let reports = direct_reports(0x0F1F, &colors).unwrap();
        assert_eq!(reports.len(), 6);
        assert_eq!(reports[0].bytes.len(), 321);
        assert_eq!(reports[0].bytes[1], 0x04);
        assert_eq!(reports[0].bytes[5], 79);
        assert_eq!(&reports[0].bytes[6..9], &[1, 2, 3]);
        assert_eq!(reports[5].bytes[1], 0x84);
        assert_eq!(reports[5].bytes[2], 5);
        let sizes = addressable_sizes(0x0F1F, [0, 4, 0, 0, 0, 0]).unwrap();
        assert_eq!(
            &sizes.bytes[9..22],
            &[
                0x06, 0x01, 0x00, 0x19, 0x04, 0x03, 0x00, 0x04, 0x00, 0x05, 0x00, 0x06, 0x00
            ]
        );
        assert_eq!(addressable_startup(0x0F1F, true).unwrap().bytes[9], 1);
        assert!(matches!(
            direct_reports(0x0F1F, &colors[..479]).unwrap_err(),
            PrepareError::ShortColors
        ));
    }

    #[test]
    fn kraken_classic_skips_rgb_and_v2_uses_the_other_address() {
        let classic = kraken_static(0x0501, color(1, 2, 3)).unwrap();
        assert_eq!(classic.len(), 1);
        assert_eq!(
            &classic[0].bytes[..6],
            &[0x04, 0x40, 0x01, 0x10, 0x08, 0x01]
        );
        let chroma = kraken_static(0x0504, color(0x11, 0x22, 0x33)).unwrap();
        assert_eq!(chroma.len(), 2);
        assert_eq!(
            &chroma[0].bytes[..8],
            &[0x04, 0x40, 0x03, 0x15, 0xDE, 0x11, 0x22, 0x33]
        );
        let v2 = kraken_static(0x0510, color(1, 2, 3)).unwrap();
        assert_eq!(&v2[0].bytes[3..5], &[0x17, 0x41]);
        assert_eq!(&v2[1].bytes[3..5], &[0x17, 0x2D]);
        assert!(device(0x0501).is_none());
        assert!(matches!(
            kraken_static(0x023F, color(1, 2, 3)).unwrap_err(),
            PrepareError::NotThisProtocol
        ));
    }

    #[test]
    fn kraken_v3_v4_and_hanbo_bytes() {
        let v3 = kraken_v3_direct(0x0549, &[color(0x11, 0x22, 0x33)]).unwrap();
        assert_eq!(v3.bytes.len(), KRAKEN_V3_REPORT_LEN);
        assert_eq!(&v3.bytes[..6], &[0x40, 0x03, 0x00, 0x11, 0x22, 0x33]);
        assert_eq!(
            &kraken_v3_wave(0x0549).unwrap().bytes[..5],
            &[0x40, 0x01, 0x00, 0x0F, 0x03]
        );
        assert!(matches!(
            kraken_v3_direct(0x0554, &[color(1, 2, 3)]).unwrap_err(),
            PrepareError::ShortColors
        ));
        let colors = vec![color(1, 2, 3); 9];
        let wired = kraken_v4_direct(0x056B, &colors).unwrap();
        assert_eq!(wired.bytes.len(), KRAKEN_V4_REPORT_LEN);
        assert_eq!(wired.bytes[0], 0x02);
        assert_eq!(wired.bytes[2], 0x60);
        assert_eq!(wired.bytes[6], 0x20);
        assert_eq!(&wired.bytes[7..10], &[0x0F, 0x03, 0x00]);
        assert_eq!(wired.bytes[14], 8);
        assert_eq!(&wired.bytes[15..18], &[1, 2, 3]);
        assert_eq!(wired.bytes[62], 0);
        let wireless = kraken_v4_wave(0x056C).unwrap();
        assert_eq!(wireless.bytes[9], 0x80);
        assert_eq!(wireless.bytes[10], 0xC0);
        assert_eq!(&wireless.bytes[12..14], &[0x01, 0x04]);
        assert_eq!(wireless.bytes[62], 0);
        let zone = hanbo_zone(0, &[color(0x11, 0x22, 0x33)]).unwrap();
        assert_eq!(zone.bytes.len(), HANBO_REPORT_LEN);
        assert_eq!(
            &zone.bytes[..12],
            &[0x00, 0x32, 0x01, 0x07, 0, 0, 0, 0, 0, 0x22, 0x11, 0x33]
        );
        let fan = hanbo_zone(1, &[color(0x11, 0x22, 0x33)]).unwrap();
        assert_eq!(fan.bytes[1], 0x40);
        assert_eq!(fan.bytes[8], 0x01);
        assert_eq!(hanbo_zone(10, &[]).unwrap().bytes[2..9], fan.bytes[2..9]);
        assert!(matches!(
            hanbo_zone(0, &[color(1, 2, 3); 19]).unwrap_err(),
            PrepareError::ColorCopyExceedsReport
        ));
    }
}
