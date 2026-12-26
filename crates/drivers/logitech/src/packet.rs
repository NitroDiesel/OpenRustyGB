//! Logitech report builders.
//!
//! Reads are not included. A short color list or a copy past the report returns
//! before a buffer is handed to the transport. Feature index 0 on a `HID++` zone
//! effect returns before a report, matching the native early return.

use std::fmt;

use openrustygb_domain::Rgb8;

/// Long FAP message length.
pub const FAP_LEN: usize = 20;
/// G203 Lightsync and G213 report length.
pub const G203L_LEN: usize = 20;
/// G600 feature report length.
pub const G600_LEN: usize = 8;
/// G810, G910, and G Pro direct frame length.
pub const G810_FRAME_LEN: usize = 64;
/// G815 and G915 report length.
pub const G815_LEN: usize = 20;
/// G933 report length.
pub const G933_LEN: usize = 20;
/// X56 feature report length.
pub const X56_LEN: usize = 64;

/// G810 and G Pro page and command bytes.
pub const G810_ORION: OrionBytes = OrionBytes {
    direct_page: 0x0C,
    direct_id: 0x3D,
    commit_page: 0x0C,
    commit_id: 0x5D,
    mode_page: 0x0D,
    mode_id: 0x3D,
};

/// G910 page and command bytes.
pub const G910_ORION: OrionBytes = OrionBytes {
    direct_page: 0x0F,
    direct_id: 0x3F,
    commit_page: 0x0F,
    commit_id: 0x5F,
    mode_page: 0x10,
    mode_id: 0x3B,
};

/// Wired G915 feature indexes from the constructor.
pub const G915_WIRED: G915Link = G915Link {
    device_index: 0xFF,
    feature_8081: 0x0A,
};

/// Wireless G915 feature indexes from the constructor.
pub const G915_WIRELESS: G915Link = G915Link {
    device_index: 0x01,
    feature_8081: 0x0B,
};

/// Page and command bytes for the Orion keyboards.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrionBytes {
    /// Direct-frame feature page.
    pub direct_page: u8,
    /// Direct-frame command.
    pub direct_id: u8,
    /// Commit feature page.
    pub commit_page: u8,
    /// Commit command.
    pub commit_id: u8,
    /// Mode feature page.
    pub mode_page: u8,
    /// Mode command.
    pub mode_id: u8,
}

/// G915 indexes selected by the wired flag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct G915Link {
    /// Device index byte.
    pub device_index: u8,
    /// Feature `8081` index.
    pub feature_8081: u8,
}

/// One report that would be written.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuiltReport {
    /// Raw bytes.
    pub bytes: Vec<u8>,
    /// `true` for a feature report.
    pub feature: bool,
}

/// The inputs cannot form the native report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// The product does not use this report.
    NotThisProtocol,
    /// The color or frame list is shorter than the command reads.
    ShortColors,
    /// The copy would pass the end of the report.
    ColorCopyExceedsReport,
    /// `HID++` feature index 0 returns before a report.
    NoFeature,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::NotThisProtocol => "product does not use this Logitech report",
            Self::ShortColors => "color list is shorter than the report reads",
            Self::ColorCopyExceedsReport => "color copy would pass the end of the report",
            Self::NoFeature => "HID++ feature index 0 sends no zone report",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for PrepareError {}

/// The transport rejected the report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SinkError;

impl fmt::Display for SinkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the HID transport rejected the report")
    }
}

impl std::error::Error for SinkError {}

/// Build or transport failure.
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

/// Counts a success only after the transport accepts the report.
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

/// Submit reports in order.
///
/// # Errors
///
/// Returns the first transport error. That report is not counted as sent.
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

/// G213 direct color. The report is 20 bytes and ends with `02`.
#[must_use]
pub fn g213_direct(zone: u8, color: Rgb8) -> BuiltReport {
    let mut bytes = vec![0u8; G203L_LEN];
    bytes[0] = 0x11;
    bytes[1] = 0xFF;
    bytes[2] = 0x0C;
    bytes[3] = 0x3A;
    bytes[4] = zone;
    bytes[5] = 0x01;
    bytes[6] = color.r;
    bytes[7] = color.g;
    bytes[8] = color.b;
    bytes[9] = 0x02;
    output(bytes)
}

/// Orion direct frame. `frame_count` groups of 4 bytes start at offset 8.
///
/// # Errors
///
/// Returns an error when the group count does not match the byte length or the
/// copy would pass byte 63.
pub fn g810_frame(
    profile: OrionBytes,
    zone: u8,
    frame_count: u8,
    frame: &[u8],
) -> Result<BuiltReport, PrepareError> {
    let groups = usize::from(frame_count);
    if groups > 14 || frame.len() != groups * 4 {
        return Err(if frame.len() < groups * 4 {
            PrepareError::ShortColors
        } else {
            PrepareError::ColorCopyExceedsReport
        });
    }
    let mut bytes = vec![0u8; G810_FRAME_LEN];
    bytes[0] = 0x12;
    bytes[1] = 0xFF;
    bytes[2] = profile.direct_page;
    bytes[3] = profile.direct_id;
    bytes[5] = zone;
    bytes[7] = frame_count;
    bytes[8..8 + frame.len()].copy_from_slice(frame);
    Ok(output(bytes))
}

/// Orion commit report.
#[must_use]
pub fn g810_commit(profile: OrionBytes) -> BuiltReport {
    let mut bytes = vec![0u8; FAP_LEN];
    bytes[0] = 0x11;
    bytes[1] = 0xFF;
    bytes[2] = profile.commit_page;
    bytes[3] = profile.commit_id;
    output(bytes)
}

/// Orion mode report. Speed is multiplied by 100 in a 16-bit store.
#[must_use]
pub fn g810_mode(profile: OrionBytes, zone: u8, mode: u8, speed: u16, color: Rgb8) -> BuiltReport {
    let mut bytes = vec![0u8; FAP_LEN];
    bytes[0] = 0x11;
    bytes[1] = 0xFF;
    bytes[2] = profile.mode_page;
    bytes[3] = profile.mode_id;
    bytes[4] = zone;
    bytes[5] = mode;
    bytes[6] = color.r;
    bytes[7] = color.g;
    bytes[8] = color.b;
    let scaled = scale_u16(speed);
    let [high, low] = scaled.to_be_bytes();
    if mode == 0x03 {
        bytes[0x0B] = high;
        bytes[0x0C] = low;
        bytes[0x0D] = 0x64;
    } else if mode == 0x02 {
        bytes[0x09] = high;
        bytes[0x0A] = low;
        bytes[0x0C] = 0x64;
    }
    output(bytes)
}

/// G815 single-key report, then the caller sends the commit separately.
#[must_use]
pub fn g815_led(key: u8, color: Rgb8) -> BuiltReport {
    let mut bytes = vec![0u8; G815_LEN];
    bytes[0] = 0x11;
    bytes[1] = 0xFF;
    bytes[2] = 0x10;
    bytes[3] = 0x1F;
    bytes[4] = key;
    bytes[5] = color.r;
    bytes[6] = color.g;
    bytes[7] = color.b;
    output(bytes)
}

/// G815 commit. The command byte is `7F`.
#[must_use]
pub fn g815_commit() -> BuiltReport {
    let mut bytes = vec![0u8; G815_LEN];
    bytes[0] = 0x11;
    bytes[1] = 0xFF;
    bytes[2] = 0x10;
    bytes[3] = 0x7F;
    output(bytes)
}

/// G915 little frame. Fewer than 4 bytes sends nothing. More than 16 bytes is clamped.
#[must_use]
pub fn g915_led(link: G915Link, key: u8, color: Rgb8) -> Vec<BuiltReport> {
    let frame = [key, color.r, color.g, color.b];
    g915_frame(link, 0x1F, &frame)
}

fn g915_frame(link: G915Link, frame_type: u8, frame: &[u8]) -> Vec<BuiltReport> {
    if frame.len() < 4 {
        return Vec::new();
    }
    let length = frame.len().min(16);
    let mut bytes = vec![0u8; G815_LEN];
    bytes[0] = 0x11;
    bytes[1] = link.device_index;
    bytes[2] = link.feature_8081;
    bytes[3] = frame_type;
    bytes[4..4 + length].copy_from_slice(&frame[..length]);
    vec![output(bytes)]
}

/// G203 Lightsync three-zone direct packet plus the apply packet.
///
/// # Errors
///
/// Returns an error when fewer than three colors are supplied.
pub fn g203l_colors(colors: &[Rgb8]) -> Result<Vec<BuiltReport>, PrepareError> {
    if colors.len() < 3 {
        return Err(PrepareError::ShortColors);
    }
    let mut bytes = vec![0u8; G203L_LEN];
    bytes[0] = 0x11;
    bytes[1] = 0xFF;
    bytes[2] = 0x12;
    bytes[3] = 0x10;
    for (index, color) in colors.iter().take(3).enumerate() {
        let at = 4 + index * 4;
        bytes[at] = [1, 2, 3][index];
        bytes[at + 1] = color.r;
        bytes[at + 2] = color.g;
        bytes[at + 3] = color.b;
    }
    bytes[0x10] = 0xFF;
    Ok(vec![output(bytes), g203l_apply()])
}

/// G203 Lightsync mode. Brightness is `bright * 5`, and a zero result becomes 1.
/// Direction 0 writes `06`. Any other direction writes `01`.
#[must_use]
pub fn g203l_mode(mode: u8, speed: u16, bright: u8, direction: u8, color: Rgb8) -> BuiltReport {
    let mut bytes = vec![0u8; G203L_LEN];
    bytes[0] = 0x11;
    bytes[1] = 0xFF;
    bytes[2] = 0x0E;
    bytes[3] = 0x10;
    bytes[5] = mode;
    bytes[6] = color.r;
    bytes[7] = color.g;
    bytes[8] = color.b;
    let scaled_bright = bright.wrapping_mul(5);
    let brightness = if scaled_bright == 0 { 1 } else { scaled_bright };
    let [high, low] = speed.to_be_bytes();
    if mode == 0x01 {
        bytes[0x09] = 0x02;
    }
    if mode == 0x02 {
        bytes[0x0B] = high;
        bytes[0x0C] = low;
        bytes[0x0D] = brightness;
    }
    if mode == 0x04 {
        bytes[0x09] = high;
        bytes[0x0A] = low;
        bytes[0x0C] = brightness;
    }
    if mode == 0x03 {
        bytes[0x0C] = low;
        bytes[0x0D] = if direction == 0 { 0x06 } else { 0x01 };
        bytes[0x0E] = brightness;
        bytes[0x0F] = high;
    }
    if mode == 0x06 {
        bytes[0x0C] = low;
        bytes[0x0D] = high;
        bytes[0x0E] = brightness;
    }
    bytes[0x10] = 0x01;
    output(bytes)
}

fn g203l_apply() -> BuiltReport {
    let mut bytes = vec![0u8; G203L_LEN];
    bytes[0] = 0x11;
    bytes[1] = 0xFF;
    bytes[2] = 0x12;
    bytes[3] = 0x70;
    output(bytes)
}

/// G600 feature report. Only the low byte of speed is stored.
#[must_use]
pub fn g600_mode(mode: u8, speed: u16, color: Rgb8) -> BuiltReport {
    let mut bytes = vec![0u8; G600_LEN];
    bytes[0] = 0xF1;
    bytes[1] = color.r;
    bytes[2] = color.g;
    bytes[3] = color.b;
    bytes[4] = mode;
    bytes[5] = speed.to_le_bytes()[0];
    BuiltReport {
        bytes,
        feature: true,
    }
}

/// G933 direct-mode header. The native buffer is not cleared. This port zero-fills it.
#[must_use]
pub fn g933_direct(zone: u8) -> BuiltReport {
    let mut bytes = vec![0u8; G933_LEN];
    bytes[0] = 0x11;
    bytes[1] = 0xFF;
    bytes[2] = 0x04;
    bytes[3] = 0xCA;
    bytes[4] = zone;
    output(bytes)
}

/// G933 headset color. Direct mode `01` stores `02` at byte 9.
#[must_use]
pub fn g933_mode(zone: u8, mode: u8, color: Rgb8) -> BuiltReport {
    let mut bytes = vec![0u8; G933_LEN];
    bytes[0] = 0x11;
    bytes[1] = 0xFF;
    bytes[2] = 0x04;
    bytes[3] = 0x3A;
    bytes[4] = zone;
    bytes[5] = mode;
    bytes[6] = color.r;
    bytes[7] = color.g;
    bytes[8] = color.b;
    if mode == 0x01 {
        bytes[9] = 0x02;
    }
    output(bytes)
}

/// X56 brightness feature report followed by the color feature report.
#[must_use]
pub fn x56_color(brightness: u8, color: Rgb8) -> Vec<BuiltReport> {
    let mut bright = vec![0u8; X56_LEN];
    bright[0] = 0x09;
    bright[2] = 0x02;
    bright[3] = brightness;
    let mut color_bytes = vec![0u8; X56_LEN];
    color_bytes[0] = 0x09;
    color_bytes[2] = 0x03;
    color_bytes[3] = color.r;
    color_bytes[4] = color.g;
    color_bytes[5] = color.b;
    vec![feature(bright), feature(color_bytes)]
}

/// X56 onboard save. This is a persistent write.
#[must_use]
pub fn x56_save() -> BuiltReport {
    let mut bytes = vec![0u8; X56_LEN];
    bytes[0] = 0x01;
    bytes[1] = 0x01;
    feature(bytes)
}

/// Lightsync mouse color. Indexes come from the detect function for that product.
///
/// # Errors
///
/// Returns an error when the product is not one of the hardcoded Lightsync mice.
pub fn lightsync_mode(
    product: u16,
    zone: u8,
    mode: u8,
    speed: u16,
    brightness: u8,
    color: Rgb8,
) -> Result<BuiltReport, PrepareError> {
    let (device_index, feature_index, function_id) = lightsync_ids(product)?;
    let mut bytes = vec![0u8; FAP_LEN];
    bytes[0] = 0x11;
    bytes[1] = device_index;
    bytes[2] = feature_index;
    bytes[3] = function_id;
    bytes[4] = zone;
    bytes[5] = mode;
    bytes[6] = color.r;
    bytes[7] = color.g;
    bytes[8] = color.b;
    let scaled = scale_u16(speed);
    let [high, low] = scaled.to_be_bytes();
    if mode == 0x01 {
        bytes[0x09] = 0x02;
    }
    if mode == 0x02 {
        bytes[0x0B] = high;
        bytes[0x0C] = low;
        bytes[0x0D] = brightness;
    } else if mode == 0x03 {
        bytes[0x09] = high;
        bytes[0x0A] = low;
        bytes[0x0C] = brightness;
    }
    Ok(output(bytes))
}

/// Long FAP software-control report. Direct stores 1 in the first two data bytes.
#[must_use]
pub fn fap_direct(device_index: u8, feature_index: u8, direct: bool) -> BuiltReport {
    let mut bytes = vec![0u8; FAP_LEN];
    bytes[0] = 0x11;
    bytes[1] = device_index;
    bytes[2] = feature_index;
    bytes[3] = 0x80;
    let flag = u8::from(direct);
    bytes[4] = flag;
    bytes[5] = flag;
    output(bytes)
}

/// `HID++` static zone effect. A non-black color stores `02` at data byte 5.
///
/// # Errors
///
/// Returns an error when the feature index is 0.
pub fn hidpp_static(
    device_index: u8,
    feature_index: u8,
    command: u8,
    cluster: u8,
    effect: u8,
    color: Rgb8,
    persist: bool,
) -> Result<BuiltReport, PrepareError> {
    if feature_index == 0 {
        return Err(PrepareError::NoFeature);
    }
    let mut data = [0u8; 16];
    data[0] = cluster;
    data[1] = effect;
    data[2] = color.r;
    data[3] = color.g;
    data[4] = color.b;
    if color.r != 0 || color.g != 0 || color.b != 0 {
        data[5] = 0x02;
    }
    data[12] = u8::from(persist);
    Ok(output(hidpp_message(
        device_index,
        feature_index,
        command,
        &data,
    )))
}

/// Arguments for a plain `HID++` wave effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HidppWave {
    /// Device index byte.
    pub device_index: u8,
    /// `RGB` feature index. Zero sends nothing.
    pub feature_index: u8,
    /// Feature command byte.
    pub command: u8,
    /// Cluster or zone index.
    pub cluster: u8,
    /// Effect slot.
    pub effect: u8,
    /// Period in milliseconds. Low and high bytes are stored apart.
    pub period: u16,
    /// Brightness. Zero is stored as 1.
    pub brightness: u8,
    /// Direction byte.
    pub direction: u8,
}

/// `HID++` plain wave. Brightness 0 is stored as 1. The period low and high bytes are split.
///
/// # Errors
///
/// Returns an error when the feature index is 0.
pub fn hidpp_wave(wave: HidppWave) -> Result<BuiltReport, PrepareError> {
    if wave.feature_index == 0 {
        return Err(PrepareError::NoFeature);
    }
    let mut data = [0u8; 16];
    data[0] = wave.cluster;
    data[1] = wave.effect;
    let [high, low] = wave.period.to_be_bytes();
    data[8] = low;
    data[9] = wave.direction;
    data[10] = if wave.brightness == 0 {
        1
    } else {
        wave.brightness
    };
    data[11] = high;
    Ok(output(hidpp_message(
        wave.device_index,
        wave.feature_index,
        wave.command,
        &data,
    )))
}

fn hidpp_message(device_index: u8, feature_index: u8, command: u8, data: &[u8; 16]) -> Vec<u8> {
    let mut bytes = vec![0u8; FAP_LEN];
    bytes[0] = 0x11;
    bytes[1] = device_index;
    bytes[2] = feature_index;
    bytes[3] = command;
    bytes[4..].copy_from_slice(data);
    bytes
}

fn lightsync_ids(product: u16) -> Result<(u8, u8, u8), PrepareError> {
    let function = match product {
        0xC084 | 0xC080 | 0xC08F => 0x3A,
        0xC085 | 0xC08C => 0x3C,
        _ => return Err(PrepareError::NotThisProtocol),
    };
    Ok((0xFF, 0x0E, function))
}

fn scale_u16(speed: u16) -> u16 {
    let product = u32::from(speed).wrapping_mul(100);
    let bytes = product.to_le_bytes();
    u16::from_le_bytes([bytes[0], bytes[1]])
}

fn output(bytes: Vec<u8>) -> BuiltReport {
    BuiltReport {
        bytes,
        feature: false,
    }
}

fn feature(bytes: Vec<u8>) -> BuiltReport {
    BuiltReport {
        bytes,
        feature: true,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ApplyError, FAP_LEN, G810_ORION, G910_ORION, G915_WIRED, G915_WIRELESS, HidppWave,
        PrepareError, ReportSink, SinkError, apply_reports, fap_direct, g203l_colors, g203l_mode,
        g213_direct, g600_mode, g810_commit, g810_frame, g810_mode, g815_led, g915_led,
        g933_direct, g933_mode, hidpp_static, hidpp_wave, lightsync_mode, x56_color, x56_save,
    };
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
    fn g213_g810_and_g910_bytes() {
        let direct = g213_direct(0x01, color(0x11, 0x22, 0x33));
        assert_eq!(
            &direct.bytes[..10],
            &[0x11, 0xFF, 0x0C, 0x3A, 0x01, 0x01, 0x11, 0x22, 0x33, 0x02]
        );
        let frame = g810_frame(G810_ORION, 0x00, 1, &[0x10, 0x11, 0x22, 0x33]).unwrap();
        assert_eq!(
            &frame.bytes[..8],
            &[0x12, 0xFF, 0x0C, 0x3D, 0x00, 0x00, 0x00, 0x01]
        );
        assert_eq!(&frame.bytes[8..12], &[0x10, 0x11, 0x22, 0x33]);
        assert_eq!(
            &g810_commit(G910_ORION).bytes[..4],
            &[0x11, 0xFF, 0x0F, 0x5F]
        );
        let mode = g810_mode(G810_ORION, 0, 0x03, 1, color(1, 2, 3));
        assert_eq!(&mode.bytes[0x0B..0x0E], &[0x00, 0x64, 0x64]);
        let wrapped = g810_mode(G910_ORION, 0, 0x02, 700, color(1, 2, 3));
        assert_eq!(wrapped.bytes[2], 0x10);
        assert_eq!(wrapped.bytes[3], 0x3B);
        assert_eq!(&wrapped.bytes[0x09..0x0B], &[0x11, 0x70]);
        assert!(matches!(
            g810_frame(G810_ORION, 0, 15, &[0u8; 60]).unwrap_err(),
            PrepareError::ColorCopyExceedsReport
        ));
    }

    #[test]
    fn short_g203l_and_failed_transport_do_not_count_a_write() {
        let mut sink = Counting {
            successes: 0,
            fail: false,
        };
        let error = g203l_colors(&[color(1, 2, 3)]).unwrap_err();
        assert!(matches!(error, PrepareError::ShortColors));
        let prepared = g203l_colors(&[color(1, 2, 3), color(4, 5, 6), color(7, 8, 9)]).unwrap();
        sink.fail = true;
        let sent = apply_reports(&prepared, &mut sink).unwrap_err();
        assert!(matches!(sent, SinkError));
        assert_eq!(sink.successes, 0);
        let _ = ApplyError::from(error);
    }

    #[test]
    fn g203l_wave_direction_and_zero_brightness() {
        let wave = g203l_mode(0x03, 0x0102, 0, 0, color(9, 8, 7));
        assert_eq!(wave.bytes[0x0C], 0x02);
        assert_eq!(wave.bytes[0x0D], 0x06);
        assert_eq!(wave.bytes[0x0E], 1);
        assert_eq!(wave.bytes[0x0F], 0x01);
        let right = g203l_mode(0x03, 0, 52, 1, color(0, 0, 0));
        assert_eq!(right.bytes[0x0D], 0x01);
        assert_eq!(right.bytes[0x0E], 4);
        let reports = g203l_colors(&[color(1, 2, 3), color(4, 5, 6), color(7, 8, 9)]).unwrap();
        assert_eq!(reports[0].bytes[4], 1);
        assert_eq!(reports[0].bytes[8], 2);
        assert_eq!(reports[0].bytes[0x0C], 3);
        assert_eq!(reports[1].bytes[3], 0x70);
    }

    #[test]
    fn g815_g915_g600_g933_and_x56() {
        assert_eq!(
            &g815_led(0x04, color(1, 2, 3)).bytes[..8],
            &[0x11, 0xFF, 0x10, 0x1F, 0x04, 1, 2, 3]
        );
        let wired = &g915_led(G915_WIRED, 0x04, color(1, 2, 3))[0].bytes;
        assert_eq!(&wired[..8], &[0x11, 0xFF, 0x0A, 0x1F, 0x04, 1, 2, 3]);
        assert_eq!(g915_led(G915_WIRELESS, 1, color(1, 2, 3))[0].bytes[1], 0x01);
        assert_eq!(g915_led(G915_WIRELESS, 1, color(1, 2, 3))[0].bytes[2], 0x0B);
        let g600 = g600_mode(0x02, 0x1234, color(1, 2, 3));
        assert!(g600.feature);
        assert_eq!(&g600.bytes[..6], &[0xF1, 1, 2, 3, 0x02, 0x34]);
        assert_eq!(
            &g933_direct(0x01).bytes[..5],
            &[0x11, 0xFF, 0x04, 0xCA, 0x01]
        );
        assert_eq!(g933_direct(0x01).bytes[6], 0);
        assert_eq!(g933_mode(0x02, 0x01, color(4, 5, 6)).bytes[9], 0x02);
        let x56 = x56_color(0x40, color(1, 2, 3));
        assert!(
            x56.iter()
                .all(|report| report.feature && report.bytes.len() == 64)
        );
        assert_eq!(&x56[0].bytes[..4], &[0x09, 0, 0x02, 0x40]);
        assert_eq!(&x56[1].bytes[..6], &[0x09, 0, 0x03, 1, 2, 3]);
        assert_eq!(&x56_save().bytes[..2], &[0x01, 0x01]);
    }

    #[test]
    fn lightsync_indexes_and_hidpp_quirks() {
        let pro = lightsync_mode(0xC085, 0, 0x01, 1, 10, color(1, 2, 3)).unwrap();
        assert_eq!(&pro.bytes[..6], &[0x11, 0xFF, 0x0E, 0x3C, 0x00, 0x01]);
        assert_eq!(pro.bytes[9], 0x02);
        let hero = lightsync_mode(0xC08F, 1, 0x03, 1, 9, color(1, 2, 3)).unwrap();
        assert_eq!(hero.bytes[3], 0x3A);
        assert_eq!(&hero.bytes[0x09..0x0B], &[0x00, 0x64]);
        assert!(matches!(
            lightsync_mode(0xC336, 0, 1, 0, 0, color(1, 2, 3)).unwrap_err(),
            PrepareError::NotThisProtocol
        ));
        let direct = fap_direct(0xFF, 0x05, true);
        assert_eq!(direct.bytes.len(), FAP_LEN);
        assert_eq!(&direct.bytes[..6], &[0x11, 0xFF, 0x05, 0x80, 0x01, 0x01]);
        let black = hidpp_static(0x01, 0x04, 0x30, 0, 1, Rgb8::BLACK, false).unwrap();
        assert_eq!(black.bytes[7], 0);
        assert_eq!(black.bytes[16], 0);
        let color_report = hidpp_static(0x01, 0x04, 0x10, 2, 3, color(1, 2, 3), true).unwrap();
        assert_eq!(color_report.bytes[9], 0x02);
        assert_eq!(color_report.bytes[16], 0x01);
        let wave = hidpp_wave(HidppWave {
            device_index: 0x01,
            feature_index: 0x04,
            command: 0x30,
            cluster: 0,
            effect: 1,
            period: 0x1234,
            brightness: 0,
            direction: 0x06,
        })
        .unwrap();
        assert_eq!(wave.bytes[12], 0x34);
        assert_eq!(wave.bytes[13], 0x06);
        assert_eq!(wave.bytes[14], 0x01);
        assert_eq!(wave.bytes[15], 0x12);
        assert!(matches!(
            hidpp_static(0x01, 0, 0x30, 0, 0, color(1, 2, 3), false).unwrap_err(),
            PrepareError::NoFeature
        ));
    }
}
