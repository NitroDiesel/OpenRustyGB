//! Sinowealth HID mice and keyboards (VID `0x258A`).
//!
//! Direct updates are HID feature reports (`hid_send_feature_report`). This
//! crate does not open HID devices and does not mix output-report writes.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const VID: u16 = 0x258A;

pub const GLORIOUS_MODEL_O_PID: u16 = 0x0036;
pub const GLORIOUS_MODEL_D_PID: u16 = 0x0033;
pub const EVEREST_GT100_PID: u16 = 0x0029;
pub const ZET_FURY_PRO_PID: u16 = 0x1007;
pub const GMOW_O_DONGLE_PID: u16 = 0x2022;
pub const GMOW_O_CABLE_PID: u16 = 0x2011;
pub const GMOW_D_DONGLE_PID: u16 = 0x2023;
pub const GMOW_D_CABLE_PID: u16 = 0x2012;
pub const XENON_200_PID: u16 = 0x1007;
pub const THOR_300_PID: u16 = 0x0090;
pub const KEYBOARD_10C_PID: u16 = 0x010C;
pub const COMMENTED_F11_PID: u16 = 0x0049;
pub const COMMENTED_KEYBOARD_0016_PID: u16 = 0x0016;

pub const USAGE_PAGE_FF00: u16 = 0xFF00;
pub const USAGE_PAGE_FFFF: u16 = 0xFFFF;
pub const ZET_INTERFACE: i32 = 1;
pub const KEYBOARD_INTERFACE: i32 = 1;

pub const MOUSE_REPORT_LEN: usize = 520;
pub const MOUSE_LED_COUNT: usize = 1;
pub const ZET_REPORT_LEN: usize = 59;
pub const ZET_LED_COUNT: usize = 7;
pub const XENON_DATA_LEN: usize = 154;
pub const XENON_CMD_LEN: usize = 9;
pub const XENON_LED_COUNT: usize = 1;
pub const GMOW_REPORT_LEN: usize = 65;
pub const GMOW_LED_COUNT: usize = 1;
pub const KEYBOARD90_REPORT_LEN: usize = 8;
pub const KEYBOARD90_LED_COUNT: usize = 104;
pub const KEYBOARD90_REPORT_COUNT: usize = 2 + KEYBOARD90_LED_COUNT + 1;
pub const KEYBOARD_10C_REPORT_LEN: usize = 520;
pub const KEYBOARD_10C_MAX_LEDS: usize = (KEYBOARD_10C_REPORT_LEN - 8) / 3;

const MOUSE_REPORT_ID: u8 = 0x04;
const MOUSE_WRITE: u8 = 0x7B;
const MOUSE_STATIC: u8 = 0x02;
const MOUSE_BRIGHTNESS_NORMAL: u8 = 0x02;
const ZET_REPORT_ID: u8 = 0x04;
const ZET_CUSTOM_WITH_SPEED: u8 = 0x60 + 0x02;
const ZET_DIR_RIGHT: u8 = 0x00;
const XENON_DATA_ID: u8 = 0x04;
const XENON_CMD_ID: u8 = 0x08;
const XENON_STATIC: u8 = 0x18;
const XENON_STATIC_BRIGHTNESS: u8 = 0x51;
const GMOW_STATIC: u8 = 0x04;
const GMOW_BRIGHTNESS_MID: u8 = 0x7F;
const KEYBOARD90_REPORT_ID: u8 = 0x0A;
const KEYBOARD90_CUSTOM: u8 = 0x13;
const KEYBOARD90_BRIGHTNESS_FULL: u8 = 0x04;
const KEYBOARD90_SPEED_NORMAL: u8 = 0x02;
const KEYBOARD90_COLOR_RAINBOW: u8 = 0x07;
const KEYBOARD90_COMMIT_KEY: u8 = 0x89;
const KEYBOARD_10C_REPORT_ID: u8 = 0x06;

pub const KEYBOARD90_LED_KEYS: [u8; KEYBOARD90_LED_COUNT] = [
    0x01, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0x0F, 0x10, 0x11, 0x12,
    0x18, 0x19, 0x1A, 0x1B, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x26, 0x27, 0x28,
    0x29, 0x2A, 0x2B, 0x2C, 0x2D, 0x2F, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39,
    0x3A, 0x3B, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x4D,
    0x4E, 0x4F, 0x50, 0x51, 0x52, 0x54, 0x58, 0x59, 0x5A, 0x44, 0x5D, 0x5F, 0x60, 0x61, 0x62, 0x63,
    0x64, 0x65, 0x66, 0x67, 0x68, 0x6B, 0x6D, 0x6F, 0x70, 0x71, 0x74, 0x75, 0x76, 0x79, 0x7C, 0x7D,
    0x7E, 0x80, 0x83, 0x84, 0x85, 0x86, 0x88, 0x72,
];

const fn page_match(product_id: u16, usage_page: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VID,
        product_id,
        interface_number: None,
        usage_page: Some(usage_page),
        usage: None,
    }
}

const fn page_usage_match(product_id: u16, usage_page: u16, usage: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VID,
        product_id,
        interface_number: None,
        usage_page: Some(usage_page),
        usage: Some(usage),
    }
}

const fn ipu_match(
    product_id: u16,
    interface_number: i32,
    usage_page: u16,
    usage: u16,
) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VID,
        product_id,
        interface_number: Some(interface_number),
        usage_page: Some(usage_page),
        usage: Some(usage),
    }
}

/// `REGISTER_HID_DETECTOR_P` usage page `0xFF00`.
pub const MATCH_GLORIOUS_MODEL_O: HidDeviceMatch =
    page_match(GLORIOUS_MODEL_O_PID, USAGE_PAGE_FF00);
/// `REGISTER_HID_DETECTOR_P` usage page `0xFF00`.
pub const MATCH_GLORIOUS_MODEL_D: HidDeviceMatch =
    page_match(GLORIOUS_MODEL_D_PID, USAGE_PAGE_FF00);
/// `REGISTER_HID_DETECTOR_P` usage page `0xFF00`.
pub const MATCH_EVEREST_GT100: HidDeviceMatch = page_match(EVEREST_GT100_PID, USAGE_PAGE_FF00);
/// `REGISTER_HID_DETECTOR_IPU` interface 1, usage `0xFF00:1`.
pub const MATCH_ZET_FURY_PRO: HidDeviceMatch =
    ipu_match(ZET_FURY_PRO_PID, ZET_INTERFACE, USAGE_PAGE_FF00, 1);
/// `REGISTER_HID_DETECTOR_PU` usage `0xFFFF:1`.
pub const MATCH_GMOW_O_DONGLE: HidDeviceMatch =
    page_usage_match(GMOW_O_DONGLE_PID, USAGE_PAGE_FFFF, 1);
/// `REGISTER_HID_DETECTOR_PU` usage `0xFFFF:0`.
pub const MATCH_GMOW_O_CABLE: HidDeviceMatch =
    page_usage_match(GMOW_O_CABLE_PID, USAGE_PAGE_FFFF, 0);
/// `REGISTER_HID_DETECTOR_PU` usage `0xFFFF:0`.
pub const MATCH_GMOW_D_DONGLE: HidDeviceMatch =
    page_usage_match(GMOW_D_DONGLE_PID, USAGE_PAGE_FFFF, 0);
/// `REGISTER_HID_DETECTOR_PU` usage `0xFFFF:0`.
pub const MATCH_GMOW_D_CABLE: HidDeviceMatch =
    page_usage_match(GMOW_D_CABLE_PID, USAGE_PAGE_FFFF, 0);
/// `REGISTER_HID_DETECTOR_PU` usage `0xFF00:1`. Same PID as ZET; ZET wins on interface 1.
pub const MATCH_XENON_200: HidDeviceMatch = page_usage_match(XENON_200_PID, USAGE_PAGE_FF00, 1);
/// `REGISTER_HID_DETECTOR_IPU` interface 1, usage `0xFF00:1`.
pub const MATCH_THOR_300: HidDeviceMatch =
    ipu_match(THOR_300_PID, KEYBOARD_INTERFACE, USAGE_PAGE_FF00, 1);
/// `REGISTER_HID_DETECTOR_IPU` interface 1, usage `0xFF00:1`.
pub const MATCH_KEYBOARD_10C: HidDeviceMatch =
    ipu_match(KEYBOARD_10C_PID, KEYBOARD_INTERFACE, USAGE_PAGE_FF00, 1);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    GloriousMouse,
    ZetFuryPro,
    GmowDongle,
    GmowCable,
    Xenon200,
    Keyboard90,
    Keyboard10c,
}

impl Model {
    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::GloriousMouse | Self::GmowDongle | Self::GmowCable | Self::Xenon200 => 1,
            Self::ZetFuryPro => ZET_LED_COUNT,
            Self::Keyboard90 => KEYBOARD90_LED_COUNT,
            Self::Keyboard10c => KEYBOARD_10C_MAX_LEDS,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub matcher: HidDeviceMatch,
    pub model: Model,
}

const fn detector(name: &'static str, matcher: HidDeviceMatch, model: Model) -> Detector {
    Detector {
        name,
        matcher,
        model,
    }
}

/// Native `REGISTER_HID_*` lines in source order. Commented F11/`0x0016` stay out.
pub const DETECTORS: [Detector; 11] = [
    detector(
        "Glorious Model O / O-",
        MATCH_GLORIOUS_MODEL_O,
        Model::GloriousMouse,
    ),
    detector(
        "Glorious Model D / D-",
        MATCH_GLORIOUS_MODEL_D,
        Model::GloriousMouse,
    ),
    detector(
        "Everest GT-100 RGB",
        MATCH_EVEREST_GT100,
        Model::GloriousMouse,
    ),
    detector("ZET Fury Pro", MATCH_ZET_FURY_PRO, Model::ZetFuryPro),
    detector(
        "Glorious Model O / O- Wireless",
        MATCH_GMOW_O_DONGLE,
        Model::GmowDongle,
    ),
    detector(
        "Glorious Model O / O- Wireless",
        MATCH_GMOW_O_CABLE,
        Model::GmowCable,
    ),
    detector(
        "Glorious Model D / D- Wireless",
        MATCH_GMOW_D_DONGLE,
        Model::GmowDongle,
    ),
    detector(
        "Glorious Model D / D- Wireless",
        MATCH_GMOW_D_CABLE,
        Model::GmowCable,
    ),
    detector("Genesis Xenon 200", MATCH_XENON_200, Model::Xenon200),
    detector("Genesis Thor 300", MATCH_THOR_300, Model::Keyboard90),
    detector(
        "Sinowealth Keyboard",
        MATCH_KEYBOARD_10C,
        Model::Keyboard10c,
    ),
];

pub const MATCHES: [HidDeviceMatch; 11] = [
    DETECTORS[0].matcher,
    DETECTORS[1].matcher,
    DETECTORS[2].matcher,
    DETECTORS[3].matcher,
    DETECTORS[4].matcher,
    DETECTORS[5].matcher,
    DETECTORS[6].matcher,
    DETECTORS[7].matcher,
    DETECTORS[8].matcher,
    DETECTORS[9].matcher,
    DETECTORS[10].matcher,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorCount {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for ColorCount {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "expected {} colors, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for ColorCount {}

#[derive(Debug)]
pub enum Error<E> {
    ColorCount(ColorCount),
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::Transport(error) => {
                write!(formatter, "Sinowealth HID feature write failed: {error}")
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

#[derive(Debug)]
pub enum XenonError<Ed, Ec> {
    ColorCount(ColorCount),
    Data(Ed),
    Cmd(Ec),
}

impl<Ed: fmt::Display, Ec: fmt::Display> fmt::Display for XenonError<Ed, Ec> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::Data(error) => write!(formatter, "Xenon 200 data feature write failed: {error}"),
            Self::Cmd(error) => {
                write!(formatter, "Xenon 200 command feature write failed: {error}")
            }
        }
    }
}

impl<Ed: fmt::Debug + fmt::Display, Ec: fmt::Debug + fmt::Display> std::error::Error
    for XenonError<Ed, Ec>
{
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    DETECTORS
        .iter()
        .find(|detector| detector.matcher.matches(endpoint))
        .map(|detector| detector.model)
}

fn expect_len(colors: &[Rgb8], expected: usize) -> Result<(), ColorCount> {
    if colors.len() == expected {
        Ok(())
    } else {
        Err(ColorCount {
            expected,
            actual: colors.len(),
        })
    }
}

/// Glorious Model O/D and Everest GT-100 Custom/Static feature report (520 bytes, RBG).
///
/// # Errors
///
/// Returns [`ColorCount`] unless `colors` has one LED.
pub fn mouse_direct_report(colors: &[Rgb8]) -> Result<OutputReport<MOUSE_REPORT_LEN>, ColorCount> {
    let [color] = colors else {
        return Err(ColorCount {
            expected: MOUSE_LED_COUNT,
            actual: colors.len(),
        });
    };
    let mut bytes = [0_u8; MOUSE_REPORT_LEN];
    bytes[0] = MOUSE_REPORT_ID;
    bytes[0x03] = MOUSE_WRITE;
    bytes[0x35] = MOUSE_STATIC;
    bytes[0x38] = (MOUSE_BRIGHTNESS_NORMAL & 0x0F) << 4;
    bytes[0x39] = color.r;
    bytes[0x3A] = color.b;
    bytes[0x3B] = color.g;
    Ok(OutputReport::from_array(bytes))
}

/// Sends the 520-byte Glorious/Everest feature report.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any write when `colors` is not one LED.
pub fn apply_mouse<W: FeatureWriter<MOUSE_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), Error<W::Error>> {
    let report = mouse_direct_report(colors).map_err(Error::ColorCount)?;
    send_feature(writer, &report).map_err(Error::Transport)
}

/// ZET Fury Pro Custom LED feature report (59 bytes, RGB at offset 23).
///
/// # Errors
///
/// Returns [`ColorCount`] unless `colors` has seven LEDs.
pub fn zet_direct_report(colors: &[Rgb8]) -> Result<OutputReport<ZET_REPORT_LEN>, ColorCount> {
    expect_len(colors, ZET_LED_COUNT)?;
    let mut bytes = [0_u8; ZET_REPORT_LEN];
    bytes[0] = ZET_REPORT_ID;
    bytes[21] = ZET_CUSTOM_WITH_SPEED;
    bytes[22] = ZET_DIR_RIGHT;
    for (index, color) in colors.iter().enumerate() {
        let offset = 23 + index * 3;
        bytes[offset] = color.r;
        bytes[offset + 1] = color.g;
        bytes[offset + 2] = color.b;
    }
    Ok(OutputReport::from_array(bytes))
}

/// Sends the 59-byte ZET Fury Pro feature report.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any write when `colors` is not seven LEDs.
pub fn apply_zet<W: FeatureWriter<ZET_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), Error<W::Error>> {
    let report = zet_direct_report(colors).map_err(Error::ColorCount)?;
    send_feature(writer, &report).map_err(Error::Transport)
}

/// Genesis Xenon 200 Static data (154) and command (9) feature reports.
///
/// # Errors
///
/// Returns [`ColorCount`] unless `colors` has one LED.
pub fn xenon_direct_reports(
    colors: &[Rgb8],
) -> Result<(OutputReport<XENON_DATA_LEN>, OutputReport<XENON_CMD_LEN>), ColorCount> {
    let [color] = colors else {
        return Err(ColorCount {
            expected: XENON_LED_COUNT,
            actual: colors.len(),
        });
    };
    let mut data = [0_u8; XENON_DATA_LEN];
    data[0] = XENON_DATA_ID;
    data[0x5D] = XENON_STATIC;
    data[0x60] = XENON_STATIC_BRIGHTNESS;
    data[0x61] = color.r;
    data[0x62] = color.g;
    data[0x63] = color.b;
    let mut cmd = [0_u8; XENON_CMD_LEN];
    cmd[0] = XENON_CMD_ID;
    Ok((
        OutputReport::from_array(data),
        OutputReport::from_array(cmd),
    ))
}

/// Sends Xenon data then command feature reports on their native collections.
///
/// # Errors
///
/// Returns [`XenonError::ColorCount`] before any write when `colors` is not one LED.
pub fn apply_xenon<Wd, Wc>(
    data_writer: &mut Wd,
    cmd_writer: &mut Wc,
    colors: &[Rgb8],
) -> Result<(), XenonError<Wd::Error, Wc::Error>>
where
    Wd: FeatureWriter<XENON_DATA_LEN>,
    Wc: FeatureWriter<XENON_CMD_LEN>,
{
    let (data, cmd) = xenon_direct_reports(colors).map_err(XenonError::ColorCount)?;
    send_feature(data_writer, &data).map_err(XenonError::Data)?;
    send_feature(cmd_writer, &cmd).map_err(XenonError::Cmd)?;
    Ok(())
}

fn gmow_wire_color(color: Rgb8) -> [u8; 3] {
    if color.r == 0 && color.g == 0 && color.b == 0 {
        [1, 0, 0]
    } else {
        [color.r, color.g, color.b]
    }
}

/// Glorious Model O/D Wireless Static feature reports (three 65-byte packets).
///
/// Native `DeviceUpdateLEDs` is empty. This follows `SetMode` Static.
///
/// # Errors
///
/// Returns [`ColorCount`] unless `colors` has one LED.
pub fn gmow_direct_reports(
    colors: &[Rgb8],
) -> Result<[OutputReport<GMOW_REPORT_LEN>; 3], ColorCount> {
    let [color] = colors else {
        return Err(ColorCount {
            expected: GMOW_LED_COUNT,
            actual: colors.len(),
        });
    };
    let rgb = gmow_wire_color(*color);
    let mut mode = [0_u8; GMOW_REPORT_LEN];
    mode[0x03] = 0x02;
    mode[0x04] = 0x05;
    mode[0x05] = 0x02;
    mode[0x07] = 0x01;
    mode[0x08] = 0xFF;
    mode[0x09] = GMOW_STATIC;
    mode[0x0B] = 0x09;
    mode[0x0C] = rgb[0];
    mode[0x0D] = rgb[1];
    mode[0x0E] = rgb[2];

    let mut wired = [0_u8; GMOW_REPORT_LEN];
    wired[0x03] = 0x02;
    wired[0x04] = 0x02;
    wired[0x05] = 0x02;
    wired[0x06] = 0x02;
    wired[0x07] = 0x01;
    wired[0x08] = GMOW_BRIGHTNESS_MID;

    let mut less = wired;
    less[0x07] = 0x00;
    Ok([
        OutputReport::from_array(mode),
        OutputReport::from_array(wired),
        OutputReport::from_array(less),
    ])
}

/// Sends the three GMOW Static feature reports.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any write when `colors` is not one LED.
pub fn apply_gmow<W: FeatureWriter<GMOW_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), Error<W::Error>> {
    let reports = gmow_direct_reports(colors).map_err(Error::ColorCount)?;
    for report in &reports {
        send_feature(writer, report).map_err(Error::Transport)?;
    }
    Ok(())
}

fn keyboard90_report(
    cmd: u8,
    arg1: u8,
    arg2: u8,
    arg3: u8,
    arg4: u8,
    arg5: u8,
) -> OutputReport<KEYBOARD90_REPORT_LEN> {
    OutputReport::from_array([KEYBOARD90_REPORT_ID, cmd, arg1, arg2, arg3, arg4, arg5, 0])
}

/// Genesis Thor 300 Custom per-LED feature reports (8 bytes each).
///
/// # Errors
///
/// Returns [`ColorCount`] unless `colors` has 104 LEDs.
pub fn keyboard90_direct_reports(
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<KEYBOARD90_REPORT_LEN>>, ColorCount> {
    expect_len(colors, KEYBOARD90_LED_COUNT)?;
    let mut reports = Vec::with_capacity(KEYBOARD90_REPORT_COUNT);
    reports.push(keyboard90_report(0x03, 0x01, 0, 0, 0, 0));
    reports.push(keyboard90_report(
        0x0A,
        KEYBOARD90_CUSTOM,
        KEYBOARD90_BRIGHTNESS_FULL,
        KEYBOARD90_SPEED_NORMAL,
        KEYBOARD90_COLOR_RAINBOW,
        0,
    ));
    for (color, key) in colors.iter().zip(KEYBOARD90_LED_KEYS) {
        reports.push(keyboard90_report(
            0x0C, 0x01, key, color.r, color.g, color.b,
        ));
    }
    reports.push(keyboard90_report(
        0x0C,
        0x01,
        KEYBOARD90_COMMIT_KEY,
        0,
        0,
        0,
    ));
    Ok(reports)
}

/// Sends Thor 300 Custom mode, per-key, and commit feature reports.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any write when `colors` is not 104 LEDs.
pub fn apply_keyboard90<W: FeatureWriter<KEYBOARD90_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), Error<W::Error>> {
    let reports = keyboard90_direct_reports(colors).map_err(Error::ColorCount)?;
    for report in &reports {
        send_feature(writer, report).map_err(Error::Transport)?;
    }
    Ok(())
}

/// Sinowealth `0x010C` Direct feature report (520 bytes, RGB from offset 8).
///
/// # Errors
///
/// Returns [`ColorCount`] when `colors` is empty or longer than 170 LEDs.
pub fn keyboard10c_direct_report(
    colors: &[Rgb8],
) -> Result<OutputReport<KEYBOARD_10C_REPORT_LEN>, ColorCount> {
    if !(1..=KEYBOARD_10C_MAX_LEDS).contains(&colors.len()) {
        return Err(ColorCount {
            expected: KEYBOARD_10C_MAX_LEDS,
            actual: colors.len(),
        });
    }
    let mut bytes = [0_u8; KEYBOARD_10C_REPORT_LEN];
    bytes[0x00] = KEYBOARD_10C_REPORT_ID;
    bytes[0x01] = 0x08;
    bytes[0x04] = 0x01;
    bytes[0x06] = 0x7A;
    bytes[0x07] = 0x01;
    for (index, color) in colors.iter().enumerate() {
        let offset = 0x08 + index * 3;
        bytes[offset] = color.r;
        bytes[offset + 1] = color.g;
        bytes[offset + 2] = color.b;
    }
    Ok(OutputReport::from_array(bytes))
}

/// Sends the 520-byte keyboard `0x010C` Direct feature report.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any write when the color count is not `1..=170`.
pub fn apply_keyboard10c<W: FeatureWriter<KEYBOARD_10C_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), Error<W::Error>> {
    let report = keyboard10c_direct_report(colors).map_err(Error::ColorCount)?;
    send_feature(writer, &report).map_err(Error::Transport)
}

/// Dispatches Direct apply for models that share one feature-report length.
///
/// Xenon uses [`apply_xenon`] because native writes 154-byte and 9-byte collections.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any write when the color count is wrong,
/// [`Error::Unsupported`] for Xenon, or the feature-report transport error.
pub fn apply_direct<const N: usize, W: FeatureWriter<N>>(
    writer: &mut W,
    model: Model,
    colors: &[Rgb8],
) -> Result<(), DirectError<W::Error>> {
    match model {
        Model::GloriousMouse if N == MOUSE_REPORT_LEN => {
            let report = mouse_direct_report(colors).map_err(DirectError::ColorCount)?;
            let bytes = report.as_bytes();
            let mut packet = [0_u8; N];
            packet.copy_from_slice(&bytes[..N]);
            send_feature(writer, &OutputReport::from_array(packet)).map_err(DirectError::Transport)
        }
        Model::ZetFuryPro if N == ZET_REPORT_LEN => {
            let report = zet_direct_report(colors).map_err(DirectError::ColorCount)?;
            let bytes = report.as_bytes();
            let mut packet = [0_u8; N];
            packet.copy_from_slice(&bytes[..N]);
            send_feature(writer, &OutputReport::from_array(packet)).map_err(DirectError::Transport)
        }
        Model::GmowDongle | Model::GmowCable if N == GMOW_REPORT_LEN => {
            let reports = gmow_direct_reports(colors).map_err(DirectError::ColorCount)?;
            for report in &reports {
                let bytes = report.as_bytes();
                let mut packet = [0_u8; N];
                packet.copy_from_slice(&bytes[..N]);
                send_feature(writer, &OutputReport::from_array(packet))
                    .map_err(DirectError::Transport)?;
            }
            Ok(())
        }
        Model::Keyboard90 if N == KEYBOARD90_REPORT_LEN => {
            let reports = keyboard90_direct_reports(colors).map_err(DirectError::ColorCount)?;
            for report in &reports {
                let bytes = report.as_bytes();
                let mut packet = [0_u8; N];
                packet.copy_from_slice(&bytes[..N]);
                send_feature(writer, &OutputReport::from_array(packet))
                    .map_err(DirectError::Transport)?;
            }
            Ok(())
        }
        Model::Keyboard10c if N == KEYBOARD_10C_REPORT_LEN => {
            let report = keyboard10c_direct_report(colors).map_err(DirectError::ColorCount)?;
            let bytes = report.as_bytes();
            let mut packet = [0_u8; N];
            packet.copy_from_slice(&bytes[..N]);
            send_feature(writer, &OutputReport::from_array(packet)).map_err(DirectError::Transport)
        }
        Model::Xenon200 => Err(DirectError::XenonNeedsTwoWriters),
        _ => Err(DirectError::ReportLength { model, actual: N }),
    }
}

#[derive(Debug)]
pub enum DirectError<E> {
    ColorCount(ColorCount),
    Transport(E),
    XenonNeedsTwoWriters,
    ReportLength { model: Model, actual: usize },
}

impl<E: fmt::Display> fmt::Display for DirectError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::Transport(error) => {
                write!(formatter, "Sinowealth HID feature write failed: {error}")
            }
            Self::XenonNeedsTwoWriters => {
                write!(
                    formatter,
                    "Genesis Xenon 200 Direct uses apply_xenon with 154-byte and 9-byte writers"
                )
            }
            Self::ReportLength { model, actual } => {
                write!(
                    formatter,
                    "{model:?} Direct does not use {actual}-byte feature reports"
                )
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for DirectError<E> {}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    struct Capture<const N: usize> {
        reports: Vec<[u8; N]>,
    }

    impl<const N: usize> Default for Capture<N> {
        fn default() -> Self {
            Self {
                reports: Vec::new(),
            }
        }
    }

    impl<const N: usize> FeatureWriter<N> for Capture<N> {
        type Error = Infallible;

        fn send_feature_report(&mut self, report: &OutputReport<N>) -> Result<(), Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }

    struct Closed;

    impl<const N: usize> FeatureWriter<N> for Closed {
        type Error = std::io::Error;

        fn send_feature_report(&mut self, _report: &OutputReport<N>) -> Result<(), Self::Error> {
            panic!("must not write")
        }
    }

    fn endpoint(
        product_id: u16,
        interface_number: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"sinowealth-test"[..]),
            VID,
            product_id,
            interface_number,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn matcher_positives_follow_native_register_lines() {
        let model_o = endpoint(GLORIOUS_MODEL_O_PID, 0, USAGE_PAGE_FF00, 0);
        let model_d = endpoint(GLORIOUS_MODEL_D_PID, 2, USAGE_PAGE_FF00, 99);
        let everest = endpoint(EVEREST_GT100_PID, 0, USAGE_PAGE_FF00, 1);
        let zet = endpoint(ZET_FURY_PRO_PID, ZET_INTERFACE, USAGE_PAGE_FF00, 1);
        let o_dongle = endpoint(GMOW_O_DONGLE_PID, 0, USAGE_PAGE_FFFF, 1);
        let o_cable = endpoint(GMOW_O_CABLE_PID, 3, USAGE_PAGE_FFFF, 0);
        let d_dongle = endpoint(GMOW_D_DONGLE_PID, 1, USAGE_PAGE_FFFF, 0);
        let d_cable = endpoint(GMOW_D_CABLE_PID, 0, USAGE_PAGE_FFFF, 0);
        let xenon = endpoint(XENON_200_PID, 0, USAGE_PAGE_FF00, 1);
        let thor = endpoint(THOR_300_PID, KEYBOARD_INTERFACE, USAGE_PAGE_FF00, 1);
        let k10c = endpoint(KEYBOARD_10C_PID, KEYBOARD_INTERFACE, USAGE_PAGE_FF00, 1);

        assert_eq!(match_model(&model_o), Some(Model::GloriousMouse));
        assert_eq!(match_model(&model_d), Some(Model::GloriousMouse));
        assert_eq!(match_model(&everest), Some(Model::GloriousMouse));
        assert_eq!(match_model(&zet), Some(Model::ZetFuryPro));
        assert_eq!(match_model(&o_dongle), Some(Model::GmowDongle));
        assert_eq!(match_model(&o_cable), Some(Model::GmowCable));
        assert_eq!(match_model(&d_dongle), Some(Model::GmowDongle));
        assert_eq!(match_model(&d_cable), Some(Model::GmowCable));
        assert_eq!(match_model(&xenon), Some(Model::Xenon200));
        assert_eq!(match_model(&thor), Some(Model::Keyboard90));
        assert_eq!(match_model(&k10c), Some(Model::Keyboard10c));
        assert!(matches(&model_o));
        assert_eq!(MATCHES.len(), 11);
        assert_eq!(DETECTORS.len(), 11);
        assert_eq!(MATCHES[3], MATCH_ZET_FURY_PRO);
        assert_eq!(MATCHES[8], MATCH_XENON_200);
    }

    #[test]
    fn matcher_negatives_include_commented_pids() {
        assert!(!matches(&endpoint(
            COMMENTED_F11_PID,
            0,
            USAGE_PAGE_FF00,
            0
        )));
        assert!(!matches(&endpoint(
            COMMENTED_KEYBOARD_0016_PID,
            0,
            USAGE_PAGE_FF00,
            0
        )));
        assert!(!matches(&endpoint(GLORIOUS_MODEL_O_PID, 0, 0x0001, 0)));
        assert!(!matches(&endpoint(
            GMOW_O_DONGLE_PID,
            0,
            USAGE_PAGE_FFFF,
            0
        )));
        assert!(!matches(&endpoint(GMOW_O_CABLE_PID, 0, USAGE_PAGE_FFFF, 1)));
        assert!(!matches(&endpoint(THOR_300_PID, 0, USAGE_PAGE_FF00, 1)));
        assert!(!matches(&endpoint(
            KEYBOARD_10C_PID,
            KEYBOARD_INTERFACE,
            USAGE_PAGE_FF00,
            0
        )));
        let wrong_vid = HidEndpointInfo::new(
            Arc::from(&b"sinowealth-test"[..]),
            0x1234,
            GLORIOUS_MODEL_O_PID,
            0,
            USAGE_PAGE_FF00,
            0,
            None,
            None,
            None,
        );
        assert!(!matches(&wrong_vid));
    }

    #[test]
    fn zet_and_xenon_share_pid_1007_and_split_on_interface() {
        let zet = endpoint(0x1007, 1, USAGE_PAGE_FF00, 1);
        let xenon_iface0 = endpoint(0x1007, 0, USAGE_PAGE_FF00, 1);
        let xenon_iface2 = endpoint(0x1007, 2, USAGE_PAGE_FF00, 1);
        assert_eq!(match_model(&zet), Some(Model::ZetFuryPro));
        assert_eq!(match_model(&xenon_iface0), Some(Model::Xenon200));
        assert_eq!(match_model(&xenon_iface2), Some(Model::Xenon200));
        assert!(MATCH_ZET_FURY_PRO.matches(&zet));
        assert!(MATCH_XENON_200.matches(&zet));
        assert!(!MATCH_ZET_FURY_PRO.matches(&xenon_iface0));
        assert!(MATCH_XENON_200.matches(&xenon_iface0));
        assert!(!matches(&endpoint(0x1007, 1, USAGE_PAGE_FF00, 0)));
        assert!(!matches(&endpoint(0x1007, 1, USAGE_PAGE_FFFF, 1)));
    }

    #[test]
    fn mouse_direct_packet_is_520_rbg_static() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        let report = mouse_direct_report(&[color]).unwrap();
        let bytes = report.as_bytes();
        assert_eq!(bytes.len(), 520);
        assert_eq!(bytes[0], 0x04);
        assert_eq!(bytes[0x03], 0x7B);
        assert_eq!(bytes[0x06], 0x00);
        assert_eq!(bytes[0x35], 0x02);
        assert_eq!(bytes[0x38], 0x20);
        assert_eq!(&bytes[0x39..=0x3B], &[0x11, 0x33, 0x22]);
        let mut writer = Capture::<MOUSE_REPORT_LEN>::default();
        apply_mouse(&mut writer, &[color]).unwrap();
        assert_eq!(writer.reports, vec![*bytes]);
        apply_direct::<MOUSE_REPORT_LEN, _>(
            &mut Capture::default(),
            Model::GloriousMouse,
            &[color],
        )
        .unwrap();
    }

    #[test]
    fn zet_direct_packet_is_59_rgb_custom() {
        let colors = [
            Rgb8::new(1, 2, 3),
            Rgb8::new(4, 5, 6),
            Rgb8::new(7, 8, 9),
            Rgb8::new(10, 11, 12),
            Rgb8::new(13, 14, 15),
            Rgb8::new(16, 17, 18),
            Rgb8::new(19, 20, 21),
        ];
        let report = zet_direct_report(&colors).unwrap();
        let bytes = report.as_bytes();
        assert_eq!(bytes.len(), 59);
        assert_eq!(bytes[0], 0x04);
        assert_eq!(bytes[21], 0x62);
        assert_eq!(bytes[22], 0x00);
        assert_eq!(
            &bytes[23..44],
            &[
                1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21
            ]
        );
        let mut writer = Capture::<ZET_REPORT_LEN>::default();
        apply_zet(&mut writer, &colors).unwrap();
        assert_eq!(writer.reports.len(), 1);
    }

    #[test]
    fn xenon_direct_packets_are_154_then_9() {
        let color = Rgb8::new(0xAA, 0xBB, 0xCC);
        let (data, cmd) = xenon_direct_reports(&[color]).unwrap();
        let data = data.as_bytes();
        assert_eq!(data.len(), 154);
        assert_eq!(data[0], 0x04);
        assert_eq!(data[0x5D], 0x18);
        assert_eq!(data[0x60], 0x51);
        assert_eq!(&data[0x61..=0x63], &[0xAA, 0xBB, 0xCC]);
        assert_eq!(cmd.as_bytes(), &[0x08, 0, 0, 0, 0, 0, 0, 0, 0]);
        let mut data_writer = Capture::<XENON_DATA_LEN>::default();
        let mut cmd_writer = Capture::<XENON_CMD_LEN>::default();
        apply_xenon(&mut data_writer, &mut cmd_writer, &[color]).unwrap();
        assert_eq!(data_writer.reports.len(), 1);
        assert_eq!(cmd_writer.reports.len(), 1);
        let error =
            apply_direct::<XENON_DATA_LEN, _>(&mut Capture::default(), Model::Xenon200, &[color])
                .unwrap_err();
        assert!(matches!(error, DirectError::XenonNeedsTwoWriters));
    }

    #[test]
    fn gmow_direct_packets_are_three_65_byte_static_reports() {
        let color = Rgb8::new(0x10, 0x20, 0x30);
        let reports = gmow_direct_reports(&[color]).unwrap();
        assert_eq!(reports[0].as_bytes().len(), 65);
        assert_eq!(reports[0].as_bytes()[0x03], 0x02);
        assert_eq!(reports[0].as_bytes()[0x04], 0x05);
        assert_eq!(reports[0].as_bytes()[0x09], 0x04);
        assert_eq!(reports[0].as_bytes()[0x0B], 0x09);
        assert_eq!(&reports[0].as_bytes()[0x0C..=0x0E], &[0x10, 0x20, 0x30]);
        assert_eq!(reports[1].as_bytes()[0x07], 0x01);
        assert_eq!(reports[1].as_bytes()[0x08], 0x7F);
        assert_eq!(reports[2].as_bytes()[0x07], 0x00);
        assert_eq!(reports[2].as_bytes()[0x08], 0x7F);
        let black = gmow_direct_reports(&[Rgb8::BLACK]).unwrap();
        assert_eq!(&black[0].as_bytes()[0x0C..=0x0E], &[1, 0, 0]);
        let mut writer = Capture::<GMOW_REPORT_LEN>::default();
        apply_gmow(&mut writer, &[color]).unwrap();
        assert_eq!(writer.reports.len(), 3);
    }

    #[test]
    fn keyboard90_direct_packets_match_native_custom() {
        let mut colors = [Rgb8::BLACK; KEYBOARD90_LED_COUNT];
        colors[0] = Rgb8::new(1, 2, 3);
        colors[103] = Rgb8::new(4, 5, 6);
        let reports = keyboard90_direct_reports(&colors).unwrap();
        assert_eq!(reports.len(), KEYBOARD90_REPORT_COUNT);
        assert_eq!(reports[0].as_bytes(), &[0x0A, 0x03, 0x01, 0, 0, 0, 0, 0]);
        assert_eq!(
            reports[1].as_bytes(),
            &[0x0A, 0x0A, 0x13, 0x04, 0x02, 0x07, 0, 0]
        );
        assert_eq!(reports[2].as_bytes(), &[0x0A, 0x0C, 0x01, 0x01, 1, 2, 3, 0]);
        assert_eq!(
            reports[105].as_bytes(),
            &[0x0A, 0x0C, 0x01, 0x72, 4, 5, 6, 0]
        );
        assert_eq!(
            reports[106].as_bytes(),
            &[0x0A, 0x0C, 0x01, 0x89, 0, 0, 0, 0]
        );
        let mut writer = Capture::<KEYBOARD90_REPORT_LEN>::default();
        apply_keyboard90(&mut writer, &colors).unwrap();
        assert_eq!(writer.reports.len(), 107);
    }

    #[test]
    fn keyboard10c_direct_packet_is_520_rgb() {
        let colors = [Rgb8::new(0x11, 0x22, 0x33), Rgb8::new(0x44, 0x55, 0x66)];
        let report = keyboard10c_direct_report(&colors).unwrap();
        let bytes = report.as_bytes();
        assert_eq!(bytes.len(), 520);
        assert_eq!(bytes[0], 0x06);
        assert_eq!(bytes[1], 0x08);
        assert_eq!(bytes[4], 0x01);
        assert_eq!(bytes[6], 0x7A);
        assert_eq!(bytes[7], 0x01);
        assert_eq!(&bytes[8..14], &[0x11, 0x22, 0x33, 0x44, 0x55, 0x66]);
        let mut writer = Capture::<KEYBOARD_10C_REPORT_LEN>::default();
        apply_keyboard10c(&mut writer, &colors).unwrap();
        assert_eq!(writer.reports.len(), 1);
    }

    #[test]
    fn wrong_color_counts_are_rejected_before_any_write() {
        assert!(matches!(
            apply_mouse(&mut Closed, &[]).unwrap_err(),
            Error::ColorCount(ColorCount {
                expected: 1,
                actual: 0
            })
        ));
        assert!(matches!(
            apply_zet(&mut Closed, &[Rgb8::BLACK]).unwrap_err(),
            Error::ColorCount(ColorCount {
                expected: 7,
                actual: 1
            })
        ));
        assert!(matches!(
            apply_xenon(&mut Closed, &mut Closed, &[]).unwrap_err(),
            XenonError::ColorCount(ColorCount {
                expected: 1,
                actual: 0
            })
        ));
        assert!(matches!(
            apply_gmow(&mut Closed, &[Rgb8::BLACK, Rgb8::BLACK]).unwrap_err(),
            Error::ColorCount(ColorCount {
                expected: 1,
                actual: 2
            })
        ));
        assert!(matches!(
            apply_keyboard90(&mut Closed, &[]).unwrap_err(),
            Error::ColorCount(ColorCount {
                expected: 104,
                actual: 0
            })
        ));
        assert!(matches!(
            apply_keyboard10c(&mut Closed, &[]).unwrap_err(),
            Error::ColorCount(ColorCount {
                expected: 170,
                actual: 0
            })
        ));
        assert!(matches!(
            apply_direct::<MOUSE_REPORT_LEN, _>(&mut Closed, Model::GloriousMouse, &[])
                .unwrap_err(),
            DirectError::ColorCount(ColorCount {
                expected: 1,
                actual: 0
            })
        ));
    }
}
