//! `LightSalt` HID keyboard and keypad lighting.
//!
//! Native I/O is `hid_write` of 33-byte reports (report id `0x00` plus 32
//! payload bytes) and `hid_read_timeout` of 32 bytes at 100 ms. There is no
//! checksum. One STM32 VID/PID pair is shared; the class query chooses the
//! keyboard or keypad layout. `DeviceUpdateMode` waits 25 ms after brightness
//! before the mode packet.

#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, TimedInputReader,
    write_exact,
};

pub const VID: u16 = 0x0483;
pub const PID: u16 = 0x5750;

/// `REGISTER_HID_DETECTOR_IPU` interface `1`, usage page `1`, usage `0`.
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VID,
    product_id: PID,
    interface_number: Some(1),
    usage_page: Some(1),
    usage: Some(0),
};

pub const WRITE_LEN: usize = 33;
pub const READ_LEN: usize = 32;
pub const QUERY_TIMEOUT_MS: i32 = 100;
pub const MODE_SWITCH_DELAY: Duration = Duration::from_millis(25);

pub const SPEED_MIN: u8 = 0x01;
pub const SPEED_MAX: u8 = 0x32;
pub const SPEED_DEFAULT: u8 = 0x19;
pub const BRIGHTNESS_MIN: u8 = 0x00;
pub const BRIGHTNESS_MAX: u8 = 0xFF;
pub const BRIGHTNESS_DEFAULT: u8 = 0x80;

pub const BRAND: &str = "Light&Salt";
pub const KEYBOARD_CLASS: &str = "Light&Salt_keyboard1";
pub const KEYPAD_CLASS: &str = "Light&Salt_KEY_PAD";
pub const FILTER_NAME: &str = "Color Filter";

pub const MODE_CUSTOM: u8 = 0;
pub const MODE_POINT: u8 = 1;
pub const MODE_AREA: u8 = 2;
pub const MODE_COLLAPSE: u8 = 3;
pub const MODE_EXPAND: u8 = 4;
pub const MODE_EXPLODE: u8 = 5;
pub const MODE_DART: u8 = 6;
pub const MODE_FLAME: u8 = 7;
pub const MODE_LASER: u8 = 8;
pub const MODE_BREATHING: u8 = 9;
pub const MODE_TRICOLOR_RADAR: u8 = 10;
pub const MODE_WHEEL_1: u8 = 11;
pub const MODE_WHEEL_2: u8 = 12;
pub const MODE_WAVE_1: u8 = 13;
pub const MODE_WAVE_2: u8 = 14;
pub const MODE_WAVE_3: u8 = 15;
pub const MODE_RAINBOW_1: u8 = 16;
pub const MODE_RAINBOW_2: u8 = 17;
pub const MODE_COUNT: u8 = 18;

pub const DIR_LEFT: u8 = 0;
pub const DIR_RIGHT: u8 = 1;
pub const DIR_UP: u8 = 2;
pub const DIR_DOWN: u8 = 3;
pub const DIR_HORIZONTAL: u8 = 4;
pub const DIR_VERTICAL: u8 = 5;
pub const DIR_COUNT: u8 = 6;

const SET_BASE: u8 = 0x03;
const ROW_INDEX_BASE: u8 = 0x01;
const CMD: u8 = 0xFE;
const CMD_APPLY: u8 = 0x01;
const CMD_MODE: u8 = 0x03;
const CMD_FILTER: u8 = 0x04;
const CMD_BRIGHTNESS: u8 = 0x05;
const CMD_SAVE: u8 = 0xF0;
const CMD_MODEL: u8 = 0xF5;
const MODEL_QUERY_ARG: u8 = 0x06;
const CMD_CLASS: u8 = 0xFF;

const MODE_MAP: [[u16; DIR_COUNT as usize]; MODE_COUNT as usize] = [
    [0x0000, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0100, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0400, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0700, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0A00, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0D00, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0E00, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0F00, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x1100, 0x0000, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0000, 0x0000, 0x0000, 0x0000, 0x3301, 0x3302],
    [0x3402, 0x3401, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x3502, 0x3501, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x3602, 0x3601, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x3802, 0x3801, 0x0000, 0x0000, 0x0000, 0x0000],
    [0x0000, 0x0000, 0x3901, 0x3902, 0x0000, 0x0000],
    [0x0000, 0x0000, 0x3A01, 0x3A02, 0x0000, 0x0000],
    [0x0000, 0x0000, 0x0000, 0x0000, 0x3702, 0x3701],
    [0x3B02, 0x3B01, 0x0000, 0x0000, 0x0000, 0x0000],
];

const MODE_NAMES: [&str; MODE_COUNT as usize] = [
    "Custom",
    "Reactive Point",
    "Reactive Area",
    "Reactive Collapse",
    "Reactive Expand",
    "Reactive Explode",
    "Reactive Dart",
    "Reactive Flame",
    "Reactive Laser",
    "Breathing",
    "Tricolor Radar",
    "Wheel 1",
    "Wheel 2",
    "Wave 1",
    "Wave 2",
    "Wave 3",
    "Rainbow 1",
    "Rainbow 2",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeviceKind {
    Keyboard,
    Keypad,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Led {
    pub name: &'static str,
    pub index: u8,
    pub deflections: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Layout {
    pub sets: u8,
    pub rows: u8,
    pub columns: u8,
    pub leds: &'static [Led],
    pub matrix_height: u8,
    pub matrix_width: u8,
    pub matrix: &'static [Option<u16>],
}

impl DeviceKind {
    #[must_use]
    pub const fn layout(self) -> Layout {
        match self {
            Self::Keyboard => KEYBOARD_LAYOUT,
            Self::Keypad => KEYPAD_LAYOUT,
        }
    }

    #[must_use]
    pub const fn device_type(self) -> DeviceType {
        match self {
            Self::Keyboard => DeviceType::Keyboard,
            Self::Keypad => DeviceType::Keypad,
        }
    }

    #[must_use]
    pub const fn zone_name(self) -> &'static str {
        match self {
            Self::Keyboard => "Keyboard",
            Self::Keypad => "Keypad",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Identity {
    pub kind: DeviceKind,
    pub model: String,
    pub class: String,
    pub firmware: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    ColorCount { expected: usize, actual: usize },
    Mode(u8),
    Direction(u8),
    Speed { mode: u8, speed: u8 },
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => {
                write!(f, "expected {expected} LightSalt colors, got {actual}")
            }
            Self::Mode(mode) => write!(f, "invalid LightSalt mode {mode}"),
            Self::Direction(direction) => {
                write!(f, "invalid LightSalt direction {direction}")
            }
            Self::Speed { mode, speed } => write!(
                f,
                "speed {speed} is outside 0x01..=0x32 for LightSalt mode {mode}"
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
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(f, "{error}"),
            Self::Transport(error) => write!(f, "LightSalt output report failed: {error}"),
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

#[derive(Debug)]
pub enum QueryError<E> {
    Write(ExactWriteError<E>),
    Read(E),
}

impl<E: fmt::Display> fmt::Display for QueryError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Write(error) => write!(f, "LightSalt query write failed: {error}"),
            Self::Read(error) => write!(f, "LightSalt query read failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for QueryError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Write(error) => Some(error),
            Self::Read(error) => Some(error),
        }
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn brand_matches(manufacturer: Option<&str>, product: Option<&str>) -> bool {
    contains_brand(manufacturer) && contains_brand(product)
}

#[must_use]
pub fn expected_color_count(kind: DeviceKind) -> usize {
    kind.layout().leds.len() + 1
}

/// Native `DeflectColor`: lift each channel halfway toward 255 when the set bit is on.
#[must_use]
pub fn deflect_color(color: Rgb8, deflect: bool) -> Rgb8 {
    if !deflect {
        return color;
    }
    Rgb8::new(
        lift_channel(color.r),
        lift_channel(color.g),
        lift_channel(color.b),
    )
}

/// Builds metadata for the keyboard or keypad controller, including the
/// trailing Color Filter LED.
#[must_use]
pub fn description(kind: DeviceKind, model: &str) -> ControllerDescription {
    let layout = kind.layout();
    let mut led_names: Vec<String> = layout.leds.iter().map(|led| led.name.to_owned()).collect();
    led_names.push(FILTER_NAME.to_owned());
    ControllerDescription {
        name: format!("LightSalt {}", kind.zone_name()),
        vendor: "LightSalt".into(),
        description: format!("LightSalt {} ({})", kind.zone_name(), model),
        device_type: kind.device_type(),
        modes: mode_descriptions(),
        zone_names: vec![kind.zone_name().to_owned(), FILTER_NAME.to_owned()],
        led_names,
        capabilities: ControllerCapabilities::PER_LED_COLOR
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

/// Queries model then class. Missing Light&Salt strings skip I/O, matching the
/// native constructor. Unknown class is not a keyboard or keypad.
///
/// # Errors
///
/// Returns [`QueryError`] when a query write or timed read fails at the transport.
pub fn query_identity<W>(
    endpoint: &HidEndpointInfo,
    io: &mut W,
) -> Result<Option<Identity>, QueryError<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>
        + TimedInputReader<READ_LEN, Error = <W as OutputWriter<WRITE_LEN>>::Error>,
{
    if !matches(endpoint)
        || !brand_matches(
            endpoint.manufacturer.as_deref(),
            endpoint.product.as_deref(),
        )
    {
        return Ok(None);
    }
    let model = read_model(io)?;
    let (class, firmware) = read_class(io)?;
    let kind = match class.as_str() {
        KEYBOARD_CLASS => DeviceKind::Keyboard,
        KEYPAD_CLASS => DeviceKind::Keypad,
        _ => return Ok(None),
    };
    Ok(Some(Identity {
        kind,
        model,
        class,
        firmware,
    }))
}

#[must_use]
pub fn filter_report(color: Rgb8) -> OutputReport<WRITE_LEN> {
    control(&[CMD, CMD_FILTER, color.r, color.g, color.b])
}

#[must_use]
pub fn brightness_report(brightness: u8) -> OutputReport<WRITE_LEN> {
    control(&[CMD, CMD_BRIGHTNESS, brightness])
}

/// Native `SetMode` payload. `mode_map[mode][direction]` is sent big-endian.
///
/// # Errors
///
/// Returns [`ReportError`] for an unknown mode, a direction outside `0..=5`,
/// or an effect speed outside `0x01..=0x32`.
pub fn mode_report(
    mode: u8,
    direction: u8,
    speed: u8,
) -> Result<OutputReport<WRITE_LEN>, ReportError> {
    let wire = wire_mode(mode, direction, speed)?;
    let [hi, lo] = wire.to_be_bytes();
    Ok(control(&[CMD, CMD_MODE, hi, lo, speed]))
}

#[must_use]
pub fn apply_report(kind: DeviceKind) -> OutputReport<WRITE_LEN> {
    set_list_report(CMD_APPLY, kind.layout().sets)
}

#[must_use]
pub fn save_report(kind: DeviceKind) -> OutputReport<WRITE_LEN> {
    set_list_report(CMD_SAVE, kind.layout().sets)
}

#[must_use]
pub fn model_query_report() -> OutputReport<WRITE_LEN> {
    control(&[CMD, CMD_MODEL, MODEL_QUERY_ARG])
}

#[must_use]
pub fn class_query_report() -> OutputReport<WRITE_LEN> {
    control(&[CMD, CMD_CLASS])
}

/// Filter packet, per-set row packets, then apply. Last color is the filter.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] unless `colors` is every key LED plus the filter.
pub fn update_color_reports(
    kind: DeviceKind,
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<WRITE_LEN>>, ReportError> {
    let mut reports = color_row_reports(kind, colors)?;
    reports.push(apply_report(kind));
    Ok(reports)
}

/// [`update_color_reports`] plus the native save packet.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] unless `colors` is every key LED plus the filter.
pub fn save_color_reports(
    kind: DeviceKind,
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<WRITE_LEN>>, ReportError> {
    let mut reports = update_color_reports(kind, colors)?;
    reports.push(save_report(kind));
    Ok(reports)
}

/// Sends filter, color rows, and apply. Rejects a wrong color count before any write.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before I/O when the color count is wrong, or
/// [`WriteError::Transport`] when an output write fails or is short.
pub fn apply_colors<W: OutputWriter<WRITE_LEN>>(
    writer: &mut W,
    kind: DeviceKind,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    send_reports(
        writer,
        &update_color_reports(kind, colors).map_err(WriteError::Report)?,
    )
}

/// Sends filter, color rows, apply, and save.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before I/O when the color count is wrong, or
/// [`WriteError::Transport`] when an output write fails or is short.
pub fn apply_save<W: OutputWriter<WRITE_LEN>>(
    writer: &mut W,
    kind: DeviceKind,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    send_reports(
        writer,
        &save_color_reports(kind, colors).map_err(WriteError::Report)?,
    )
}

/// Native `DeviceUpdateMode`: brightness, 25 ms, then mode.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before I/O when mode, direction, or speed is
/// rejected, or [`WriteError::Transport`] when an output write fails or is short.
pub fn apply_mode<W: OutputWriter<WRITE_LEN>>(
    writer: &mut W,
    mode: u8,
    direction: u8,
    speed: u8,
    brightness: u8,
) -> Result<(), WriteError<W::Error>> {
    let mode_packet = mode_report(mode, direction, speed).map_err(WriteError::Report)?;
    write_exact(writer, &brightness_report(brightness)).map_err(WriteError::Transport)?;
    thread::sleep(MODE_SWITCH_DELAY);
    write_exact(writer, &mode_packet).map_err(WriteError::Transport)
}

fn contains_brand(value: Option<&str>) -> bool {
    value.is_some_and(|text| text.contains(BRAND))
}

fn lift_channel(channel: u8) -> u8 {
    let delta = (u16::from(u8::MAX - channel) * 50) / 100;
    channel.saturating_add(u8::try_from(delta).unwrap_or(0))
}

fn mode_descriptions() -> Vec<ModeDescription> {
    MODE_NAMES
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let value = u32::from(u8::try_from(index).unwrap_or(u8::MAX));
            let custom = index == usize::from(MODE_CUSTOM);
            ModeDescription {
                name: (*name).to_owned(),
                value,
                color_mode: if custom {
                    ModeColorMode::PerLed
                } else {
                    ModeColorMode::None
                },
                speed: if custom {
                    None
                } else {
                    Some(SpeedRange {
                        min: u32::from(SPEED_MIN),
                        max: u32::from(SPEED_MAX),
                        current: u32::from(SPEED_DEFAULT),
                    })
                },
                brightness: Some(BrightnessRange {
                    min: BRIGHTNESS_MIN,
                    max: BRIGHTNESS_MAX,
                    current: BRIGHTNESS_DEFAULT,
                }),
            }
        })
        .collect()
}

fn wire_mode(mode: u8, direction: u8, speed: u8) -> Result<u16, ReportError> {
    if mode >= MODE_COUNT {
        return Err(ReportError::Mode(mode));
    }
    if direction >= DIR_COUNT {
        return Err(ReportError::Direction(direction));
    }
    if mode != MODE_CUSTOM && !(SPEED_MIN..=SPEED_MAX).contains(&speed) {
        return Err(ReportError::Speed { mode, speed });
    }
    Ok(MODE_MAP[usize::from(mode)][usize::from(direction)])
}

fn control(payload: &[u8]) -> OutputReport<WRITE_LEN> {
    let mut bytes = [0_u8; WRITE_LEN];
    bytes[1..=payload.len()].copy_from_slice(payload);
    OutputReport::from_array(bytes)
}

fn set_list_report(command: u8, sets: u8) -> OutputReport<WRITE_LEN> {
    let mut bytes = [0_u8; WRITE_LEN];
    bytes[1] = CMD;
    bytes[2] = command;
    for set in 0..sets {
        bytes[usize::from(3 + set)] = SET_BASE + set;
    }
    OutputReport::from_array(bytes)
}

fn color_row_reports(
    kind: DeviceKind,
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<WRITE_LEN>>, ReportError> {
    let layout = kind.layout();
    let expected = layout.leds.len() + 1;
    if colors.len() != expected {
        return Err(ReportError::ColorCount {
            expected,
            actual: colors.len(),
        });
    }
    let filter = colors[layout.leds.len()];
    let keys = &colors[..layout.leds.len()];
    let columns = usize::from(layout.columns);
    let rows = usize::from(layout.rows);
    let sets = usize::from(layout.sets);
    let mut grid = vec![vec![vec![Rgb8::BLACK; columns]; rows]; sets];
    for (led, color) in layout.leds.iter().zip(keys) {
        let index = usize::from(led.index);
        let row = index / columns;
        let column = index % columns;
        if row >= rows || column >= columns {
            continue;
        }
        for (set, set_grid) in grid.iter_mut().enumerate() {
            let deflect = led.deflections & (1 << set) != 0;
            set_grid[row][column] = deflect_color(*color, deflect);
        }
    }
    let mut reports = Vec::with_capacity(1 + sets * rows);
    reports.push(filter_report(filter));
    for (set, set_grid) in grid.iter().enumerate() {
        let set = u8::try_from(set).unwrap_or(u8::MAX);
        for (row, row_colors) in set_grid.iter().enumerate() {
            let row = u8::try_from(row).unwrap_or(u8::MAX);
            reports.push(row_report(set, row, layout.columns, row_colors));
        }
    }
    Ok(reports)
}

fn row_report(set: u8, row: u8, columns: u8, colors: &[Rgb8]) -> OutputReport<WRITE_LEN> {
    let mut bytes = [0_u8; WRITE_LEN];
    bytes[1] = SET_BASE + set;
    bytes[2] = ROW_INDEX_BASE + row * columns;
    for (column, color) in colors.iter().enumerate() {
        let offset = 3 + column * 3;
        bytes[offset] = color.r;
        bytes[offset + 1] = color.g;
        bytes[offset + 2] = color.b;
    }
    OutputReport::from_array(bytes)
}

fn send_reports<W: OutputWriter<WRITE_LEN>>(
    writer: &mut W,
    reports: &[OutputReport<WRITE_LEN>],
) -> Result<(), WriteError<W::Error>> {
    for report in reports {
        write_exact(writer, report).map_err(WriteError::Transport)?;
    }
    Ok(())
}

fn read_model<W>(io: &mut W) -> Result<String, QueryError<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>
        + TimedInputReader<READ_LEN, Error = <W as OutputWriter<WRITE_LEN>>::Error>,
{
    if !write_query(io, &model_query_report())? {
        return Ok(String::new());
    }
    match read_query(io)? {
        Some(reply) => Ok(c_string(&reply[3..])),
        None => Ok(String::new()),
    }
}

fn read_class<W>(
    io: &mut W,
) -> Result<(String, String), QueryError<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>
        + TimedInputReader<READ_LEN, Error = <W as OutputWriter<WRITE_LEN>>::Error>,
{
    if !write_query(io, &class_query_report())? {
        return Ok((String::new(), String::new()));
    }
    match read_query(io)? {
        Some(reply) => {
            let class = c_string(&reply);
            let firmware_at = class.len().saturating_add(1);
            let firmware = if firmware_at < reply.len() {
                c_string(&reply[firmware_at..])
            } else {
                String::new()
            };
            Ok((class, firmware))
        }
        None => Ok((String::new(), String::new())),
    }
}

fn write_query<W>(
    io: &mut W,
    report: &OutputReport<WRITE_LEN>,
) -> Result<bool, QueryError<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>,
{
    match write_exact(io, report) {
        Ok(()) => Ok(true),
        Err(ExactWriteError::ShortWrite { .. }) => Ok(false),
        Err(error) => Err(QueryError::Write(error)),
    }
}

fn read_query<W>(
    io: &mut W,
) -> Result<Option<[u8; READ_LEN]>, QueryError<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>
        + TimedInputReader<READ_LEN, Error = <W as OutputWriter<WRITE_LEN>>::Error>,
{
    let mut reply = [0_u8; READ_LEN];
    let size = io
        .read_input_timeout(&mut reply, QUERY_TIMEOUT_MS)
        .map_err(QueryError::Read)?;
    if size == READ_LEN {
        Ok(Some(reply))
    } else {
        Ok(None)
    }
}

fn c_string(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

const KEYBOARD_LEDS: [Led; 83] = [
    Led {
        name: "Key: Escape",
        index: 0,
        deflections: 0x0,
    },
    Led {
        name: "Key: F1",
        index: 1,
        deflections: 0x0,
    },
    Led {
        name: "Key: F2",
        index: 2,
        deflections: 0x0,
    },
    Led {
        name: "Key: F3",
        index: 3,
        deflections: 0x0,
    },
    Led {
        name: "Key: F4",
        index: 4,
        deflections: 0x0,
    },
    Led {
        name: "Key: F5",
        index: 5,
        deflections: 0x0,
    },
    Led {
        name: "Key: F6",
        index: 6,
        deflections: 0x0,
    },
    Led {
        name: "Key: F7",
        index: 7,
        deflections: 0x0,
    },
    Led {
        name: "Key: F8",
        index: 8,
        deflections: 0x0,
    },
    Led {
        name: "Key: F9",
        index: 9,
        deflections: 0x0,
    },
    Led {
        name: "Key: F10",
        index: 10,
        deflections: 0x0,
    },
    Led {
        name: "Key: F11",
        index: 11,
        deflections: 0x0,
    },
    Led {
        name: "Key: F12",
        index: 12,
        deflections: 0x0,
    },
    Led {
        name: "Key: `",
        index: 15,
        deflections: 0xA,
    },
    Led {
        name: "Key: 1",
        index: 16,
        deflections: 0xA,
    },
    Led {
        name: "Key: 2",
        index: 17,
        deflections: 0xA,
    },
    Led {
        name: "Key: 3",
        index: 18,
        deflections: 0xA,
    },
    Led {
        name: "Key: 4",
        index: 19,
        deflections: 0xA,
    },
    Led {
        name: "Key: 5",
        index: 20,
        deflections: 0xA,
    },
    Led {
        name: "Key: 6",
        index: 21,
        deflections: 0xA,
    },
    Led {
        name: "Key: 7",
        index: 22,
        deflections: 0xA,
    },
    Led {
        name: "Key: 8",
        index: 23,
        deflections: 0xA,
    },
    Led {
        name: "Key: 9",
        index: 24,
        deflections: 0xA,
    },
    Led {
        name: "Key: 0",
        index: 25,
        deflections: 0xA,
    },
    Led {
        name: "Key: -",
        index: 26,
        deflections: 0xA,
    },
    Led {
        name: "Key: =",
        index: 27,
        deflections: 0xA,
    },
    Led {
        name: "Key: Backspace",
        index: 28,
        deflections: 0x0,
    },
    Led {
        name: "Key: Delete",
        index: 29,
        deflections: 0x0,
    },
    Led {
        name: "Key: Tab",
        index: 30,
        deflections: 0x0,
    },
    Led {
        name: "Key: Q",
        index: 31,
        deflections: 0x6,
    },
    Led {
        name: "Key: W",
        index: 32,
        deflections: 0x6,
    },
    Led {
        name: "Key: E",
        index: 33,
        deflections: 0x6,
    },
    Led {
        name: "Key: R",
        index: 34,
        deflections: 0x6,
    },
    Led {
        name: "Key: T",
        index: 35,
        deflections: 0x6,
    },
    Led {
        name: "Key: Y",
        index: 36,
        deflections: 0x6,
    },
    Led {
        name: "Key: U",
        index: 37,
        deflections: 0x6,
    },
    Led {
        name: "Key: I",
        index: 38,
        deflections: 0x6,
    },
    Led {
        name: "Key: O",
        index: 39,
        deflections: 0x6,
    },
    Led {
        name: "Key: P",
        index: 40,
        deflections: 0x6,
    },
    Led {
        name: "Key: [",
        index: 41,
        deflections: 0xA,
    },
    Led {
        name: "Key: ]",
        index: 42,
        deflections: 0xA,
    },
    Led {
        name: "Key: \\ (ANSI)",
        index: 43,
        deflections: 0xA,
    },
    Led {
        name: "Key: Print Screen",
        index: 44,
        deflections: 0x0,
    },
    Led {
        name: "Key: Caps Lock",
        index: 45,
        deflections: 0x0,
    },
    Led {
        name: "Key: A",
        index: 46,
        deflections: 0x6,
    },
    Led {
        name: "Key: S",
        index: 47,
        deflections: 0x6,
    },
    Led {
        name: "Key: D",
        index: 48,
        deflections: 0x6,
    },
    Led {
        name: "Key: F",
        index: 49,
        deflections: 0x6,
    },
    Led {
        name: "Key: G",
        index: 50,
        deflections: 0x6,
    },
    Led {
        name: "Key: H",
        index: 51,
        deflections: 0x6,
    },
    Led {
        name: "Key: J",
        index: 52,
        deflections: 0x6,
    },
    Led {
        name: "Key: K",
        index: 53,
        deflections: 0x6,
    },
    Led {
        name: "Key: L",
        index: 54,
        deflections: 0x6,
    },
    Led {
        name: "Key: ;",
        index: 55,
        deflections: 0xA,
    },
    Led {
        name: "Key: '",
        index: 56,
        deflections: 0xA,
    },
    Led {
        name: "Key: Enter",
        index: 57,
        deflections: 0x0,
    },
    Led {
        name: "Key: Left Shift",
        index: 60,
        deflections: 0x0,
    },
    Led {
        name: "Key: Z",
        index: 61,
        deflections: 0x6,
    },
    Led {
        name: "Key: X",
        index: 62,
        deflections: 0x6,
    },
    Led {
        name: "Key: C",
        index: 63,
        deflections: 0x6,
    },
    Led {
        name: "Key: V",
        index: 64,
        deflections: 0x6,
    },
    Led {
        name: "Key: B",
        index: 65,
        deflections: 0x6,
    },
    Led {
        name: "Key: N",
        index: 66,
        deflections: 0x6,
    },
    Led {
        name: "Key: M",
        index: 67,
        deflections: 0x6,
    },
    Led {
        name: "Key: ,",
        index: 68,
        deflections: 0xA,
    },
    Led {
        name: "Key: .",
        index: 69,
        deflections: 0xA,
    },
    Led {
        name: "Key: /",
        index: 70,
        deflections: 0xA,
    },
    Led {
        name: "Key: Right Shift",
        index: 71,
        deflections: 0x0,
    },
    Led {
        name: "Key: Up Arrow",
        index: 73,
        deflections: 0x0,
    },
    Led {
        name: "Key: Left Control",
        index: 75,
        deflections: 0x0,
    },
    Led {
        name: "Key: Left Windows",
        index: 76,
        deflections: 0x0,
    },
    Led {
        name: "Key: Left Alt",
        index: 77,
        deflections: 0x0,
    },
    Led {
        name: "Key: Space",
        index: 78,
        deflections: 0x0,
    },
    Led {
        name: "Key: Space",
        index: 79,
        deflections: 0x0,
    },
    Led {
        name: "Key: Space",
        index: 80,
        deflections: 0x0,
    },
    Led {
        name: "Key: Space",
        index: 81,
        deflections: 0x0,
    },
    Led {
        name: "Key: Space",
        index: 82,
        deflections: 0x0,
    },
    Led {
        name: "Key: Right Alt",
        index: 83,
        deflections: 0x0,
    },
    Led {
        name: "Key: Right Fn",
        index: 84,
        deflections: 0x0,
    },
    Led {
        name: "Key: Right Control",
        index: 85,
        deflections: 0x0,
    },
    Led {
        name: "Key: Left Arrow",
        index: 87,
        deflections: 0x0,
    },
    Led {
        name: "Key: Down Arrow",
        index: 88,
        deflections: 0x0,
    },
    Led {
        name: "Key: Right Arrow",
        index: 89,
        deflections: 0x0,
    },
];

const KEYPAD_LEDS: [Led; 18] = [
    Led {
        name: "Key: Tab",
        index: 0,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad /",
        index: 1,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad *",
        index: 2,
        deflections: 0x0,
    },
    Led {
        name: "Key: Backspace",
        index: 3,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad 7",
        index: 4,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad 8",
        index: 5,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad 9",
        index: 6,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad -",
        index: 7,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad 4",
        index: 8,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad 5",
        index: 9,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad 6",
        index: 10,
        deflections: 0x0,
    },
    Led {
        name: "Key: +",
        index: 11,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad 1",
        index: 12,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad 2",
        index: 13,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad 3",
        index: 14,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad 0",
        index: 16,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad .",
        index: 17,
        deflections: 0x0,
    },
    Led {
        name: "Key: Number Pad Enter",
        index: 18,
        deflections: 0x0,
    },
];

const KEYBOARD_MATRIX: [Option<u16>; 90] = [
    Some(0),
    Some(1),
    Some(2),
    Some(3),
    Some(4),
    Some(5),
    Some(6),
    Some(7),
    Some(8),
    Some(9),
    Some(10),
    Some(11),
    Some(12),
    None,
    None,
    Some(13),
    Some(14),
    Some(15),
    Some(16),
    Some(17),
    Some(18),
    Some(19),
    Some(20),
    Some(21),
    Some(22),
    Some(23),
    Some(24),
    Some(25),
    Some(26),
    Some(27),
    Some(28),
    Some(29),
    Some(30),
    Some(31),
    Some(32),
    Some(33),
    Some(34),
    Some(35),
    Some(36),
    Some(37),
    Some(38),
    Some(39),
    Some(40),
    Some(41),
    Some(42),
    Some(43),
    Some(44),
    Some(45),
    Some(46),
    Some(47),
    Some(48),
    Some(49),
    Some(50),
    Some(51),
    Some(52),
    Some(53),
    Some(54),
    Some(55),
    None,
    None,
    Some(56),
    Some(57),
    Some(58),
    Some(59),
    Some(60),
    Some(61),
    Some(62),
    Some(63),
    Some(64),
    Some(65),
    Some(66),
    Some(67),
    None,
    Some(68),
    None,
    Some(69),
    Some(70),
    Some(71),
    Some(72),
    Some(73),
    Some(74),
    Some(75),
    Some(76),
    Some(77),
    Some(78),
    Some(79),
    None,
    Some(80),
    Some(81),
    Some(82),
];

const KEYPAD_MATRIX: [Option<u16>; 20] = [
    Some(0),
    Some(1),
    Some(2),
    Some(3),
    Some(4),
    Some(5),
    Some(6),
    Some(7),
    Some(8),
    Some(9),
    Some(10),
    Some(11),
    Some(12),
    Some(13),
    Some(14),
    None,
    Some(15),
    None,
    Some(16),
    Some(17),
];

const KEYBOARD_LAYOUT: Layout = Layout {
    sets: 4,
    rows: 9,
    columns: 10,
    leds: &KEYBOARD_LEDS,
    matrix_height: 6,
    matrix_width: 15,
    matrix: &KEYBOARD_MATRIX,
};

const KEYPAD_LAYOUT: Layout = Layout {
    sets: 1,
    rows: 5,
    columns: 10,
    leds: &KEYPAD_LEDS,
    matrix_height: 5,
    matrix_width: 4,
    matrix: &KEYPAD_MATRIX,
};

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Default)]
    struct Capture {
        writes: Vec<[u8; WRITE_LEN]>,
    }

    impl OutputWriter<WRITE_LEN> for Capture {
        type Error = Infallible;

        fn write_output(&mut self, report: &OutputReport<WRITE_LEN>) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(WRITE_LEN)
        }
    }

    struct QueryIo {
        writes: Vec<[u8; WRITE_LEN]>,
        reads: Vec<[u8; READ_LEN]>,
        timeouts: Vec<i32>,
        write_len: usize,
    }

    impl Default for QueryIo {
        fn default() -> Self {
            Self {
                writes: Vec::new(),
                reads: Vec::new(),
                timeouts: Vec::new(),
                write_len: WRITE_LEN,
            }
        }
    }

    impl OutputWriter<WRITE_LEN> for QueryIo {
        type Error = Infallible;

        fn write_output(&mut self, report: &OutputReport<WRITE_LEN>) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(self.write_len)
        }
    }

    impl TimedInputReader<READ_LEN> for QueryIo {
        type Error = Infallible;

        fn read_input_timeout(
            &mut self,
            report: &mut [u8; READ_LEN],
            timeout_ms: i32,
        ) -> Result<usize, Self::Error> {
            self.timeouts.push(timeout_ms);
            if self.reads.is_empty() {
                return Ok(0);
            }
            *report = self.reads.remove(0);
            Ok(READ_LEN)
        }
    }

    fn endpoint(
        interface: i32,
        usage_page: u16,
        usage: u16,
        manufacturer: Option<&str>,
        product: Option<&str>,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"light-salt-test"[..]),
            VID,
            PID,
            interface,
            usage_page,
            usage,
            manufacturer.map(Arc::from),
            product.map(Arc::from),
            None,
        )
    }

    fn branded() -> HidEndpointInfo {
        endpoint(1, 1, 0, Some("Light&Salt Co"), Some("Light&Salt Keyboard"))
    }

    fn class_reply(class: &str, firmware: &str) -> [u8; READ_LEN] {
        let mut reply = [0_u8; READ_LEN];
        let mut offset = 0;
        for byte in class.as_bytes() {
            reply[offset] = *byte;
            offset += 1;
        }
        offset += 1;
        for byte in firmware.as_bytes() {
            reply[offset] = *byte;
            offset += 1;
        }
        reply
    }

    fn model_reply(model: &str) -> [u8; READ_LEN] {
        let mut reply = [0_u8; READ_LEN];
        reply[3..3 + model.len()].copy_from_slice(model.as_bytes());
        reply
    }

    #[test]
    fn matchers_follow_native_vid_pid_interface_and_usage() {
        let hit = endpoint(1, 1, 0, None, None);
        assert!(matches(&hit));
        assert_eq!(MATCH.vendor_id, 0x0483);
        assert_eq!(MATCH.product_id, 0x5750);
        assert_eq!(MATCH.interface_number, Some(1));
        assert_eq!(MATCH.usage_page, Some(1));
        assert_eq!(MATCH.usage, Some(0));
        assert!(!matches(&endpoint(0, 1, 0, None, None)));
        assert!(!matches(&endpoint(1, 0xFF00, 0, None, None)));
        assert!(!matches(&endpoint(1, 1, 1, None, None)));
        let other = HidEndpointInfo::new(
            Arc::from(&b"other"[..]),
            VID,
            0x5751,
            1,
            1,
            0,
            None,
            None,
            None,
        );
        assert!(!matches(&other));
    }

    #[test]
    fn brand_check_requires_both_strings() {
        assert!(brand_matches(Some("Light&Salt Co"), Some("Light&Salt Pad")));
        assert!(!brand_matches(
            Some("STMicroelectronics"),
            Some("Light&Salt")
        ));
        assert!(!brand_matches(Some("Light&Salt"), Some("STM32")));
        assert!(!brand_matches(None, Some("Light&Salt")));
    }

    #[test]
    fn query_identity_skips_io_without_brand_strings() {
        let mut io = QueryIo::default();
        let endpoint = endpoint(
            1,
            1,
            0,
            Some("STMicroelectronics"),
            Some("STM32 Custom HID"),
        );
        assert_eq!(query_identity(&endpoint, &mut io).unwrap(), None);
        assert!(io.writes.is_empty());
        assert!(io.timeouts.is_empty());
    }

    #[test]
    fn query_identity_selects_keyboard_from_class() {
        let mut io = QueryIo {
            reads: vec![model_reply("KB-01"), class_reply(KEYBOARD_CLASS, "v1.2.3")],
            ..QueryIo::default()
        };
        let identity = query_identity(&branded(), &mut io).unwrap().unwrap();
        assert_eq!(identity.kind, DeviceKind::Keyboard);
        assert_eq!(identity.model, "KB-01");
        assert_eq!(identity.class, KEYBOARD_CLASS);
        assert_eq!(identity.firmware, "v1.2.3");
        assert_eq!(io.writes[0], *model_query_report().as_bytes());
        assert_eq!(io.writes[1], *class_query_report().as_bytes());
        assert_eq!(io.timeouts, [QUERY_TIMEOUT_MS, QUERY_TIMEOUT_MS]);
        assert_eq!(
            model_query_report().as_bytes()[..4],
            [0x00, 0xFE, 0xF5, 0x06]
        );
        assert_eq!(class_query_report().as_bytes()[..3], [0x00, 0xFE, 0xFF]);
    }

    #[test]
    fn query_identity_selects_keypad_from_class() {
        let mut io = QueryIo {
            reads: vec![model_reply("PAD"), class_reply(KEYPAD_CLASS, "fw")],
            ..QueryIo::default()
        };
        let identity = query_identity(&branded(), &mut io).unwrap().unwrap();
        assert_eq!(identity.kind, DeviceKind::Keypad);
        assert_eq!(identity.firmware, "fw");
    }

    #[test]
    fn unknown_class_is_not_claimed() {
        let mut io = QueryIo {
            reads: vec![model_reply("X"), class_reply("Light&Salt_mouse", "fw")],
            ..QueryIo::default()
        };
        assert_eq!(query_identity(&branded(), &mut io).unwrap(), None);
    }

    #[test]
    fn short_query_write_yields_empty_identity_fields() {
        let mut io = QueryIo {
            write_len: 1,
            reads: vec![class_reply(KEYBOARD_CLASS, "fw")],
            ..QueryIo::default()
        };
        assert_eq!(query_identity(&branded(), &mut io).unwrap(), None);
    }

    #[test]
    fn layouts_preserve_native_led_counts_and_matrix_sizes() {
        let keyboard = DeviceKind::Keyboard.layout();
        assert_eq!(keyboard.sets, 4);
        assert_eq!(keyboard.rows, 9);
        assert_eq!(keyboard.columns, 10);
        assert_eq!(keyboard.leds.len(), 83);
        assert_eq!(keyboard.matrix_height, 6);
        assert_eq!(keyboard.matrix_width, 15);
        assert_eq!(keyboard.matrix.len(), 90);
        assert_eq!(expected_color_count(DeviceKind::Keyboard), 84);
        let keypad = DeviceKind::Keypad.layout();
        assert_eq!(keypad.sets, 1);
        assert_eq!(keypad.rows, 5);
        assert_eq!(keypad.columns, 10);
        assert_eq!(keypad.leds.len(), 18);
        assert_eq!(keypad.matrix_height, 5);
        assert_eq!(keypad.matrix_width, 4);
        assert_eq!(keypad.matrix.len(), 20);
        assert_eq!(expected_color_count(DeviceKind::Keypad), 19);
        assert_eq!(keypad.leds[11].name, "Key: +");
        assert_eq!(keypad.leds[15].index, 16);
        assert_eq!(keyboard.leds[13].index, 15);
        assert_eq!(keyboard.leds[13].deflections, 0xA);
        assert_eq!(keyboard.matrix[13], None);
        assert_eq!(keyboard.matrix[73], Some(68));
        assert_eq!(keypad.matrix[15], None);
        assert_eq!(keypad.matrix[16], Some(15));
    }

    #[test]
    fn descriptions_preserve_modes_zones_and_types() {
        let keyboard = description(DeviceKind::Keyboard, "KB-01");
        assert_eq!(keyboard.name, "LightSalt Keyboard");
        assert_eq!(keyboard.vendor, "LightSalt");
        assert_eq!(keyboard.description, "LightSalt Keyboard (KB-01)");
        assert_eq!(keyboard.device_type, DeviceType::Keyboard);
        assert_eq!(keyboard.zone_names, ["Keyboard", "Color Filter"]);
        assert_eq!(keyboard.led_names.len(), 84);
        assert_eq!(keyboard.led_names[0], "Key: Escape");
        assert_eq!(keyboard.led_names[83], "Color Filter");
        assert_eq!(keyboard.modes.len(), 18);
        assert_eq!(keyboard.modes[0].name, "Custom");
        assert_eq!(keyboard.modes[0].value, 0);
        assert_eq!(keyboard.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(keyboard.modes[0].speed, None);
        assert_eq!(keyboard.modes[0].brightness.unwrap().current, 0x80);
        assert_eq!(keyboard.modes[1].name, "Reactive Point");
        assert_eq!(keyboard.modes[9].name, "Breathing");
        assert_eq!(keyboard.modes[9].color_mode, ModeColorMode::None);
        assert_eq!(keyboard.modes[9].speed.unwrap().min, 1);
        assert_eq!(keyboard.modes[9].speed.unwrap().max, 0x32);
        assert_eq!(keyboard.modes[9].speed.unwrap().current, 0x19);
        assert_eq!(keyboard.modes[17].name, "Rainbow 2");
        assert!(
            keyboard
                .capabilities
                .contains(ControllerCapabilities::PER_LED_COLOR)
        );
        assert!(
            keyboard
                .capabilities
                .contains(ControllerCapabilities::EFFECTS)
        );
        assert!(
            keyboard
                .capabilities
                .contains(ControllerCapabilities::BRIGHTNESS)
        );

        let keypad = description(DeviceKind::Keypad, "");
        assert_eq!(keypad.name, "LightSalt Keypad");
        assert_eq!(keypad.description, "LightSalt Keypad ()");
        assert_eq!(keypad.device_type, DeviceType::Keypad);
        assert_eq!(keypad.zone_names, ["Keypad", "Color Filter"]);
        assert_eq!(keypad.led_names.len(), 19);
        assert_eq!(keypad.led_names[11], "Key: +");
    }

    #[test]
    fn deflect_color_matches_native_integer_math() {
        assert_eq!(deflect_color(Rgb8::BLACK, false), Rgb8::BLACK);
        assert_eq!(deflect_color(Rgb8::BLACK, true), Rgb8::new(127, 127, 127));
        assert_eq!(
            deflect_color(Rgb8::new(100, 100, 100), true),
            Rgb8::new(177, 177, 177)
        );
        assert_eq!(
            deflect_color(Rgb8::new(255, 0, 128), true),
            Rgb8::new(255, 127, 191)
        );
    }

    #[test]
    fn keypad_color_reports_match_native_bytes() {
        let mut colors = vec![Rgb8::BLACK; 19];
        colors[0] = Rgb8::new(0x11, 0x22, 0x33);
        colors[18] = Rgb8::new(0xAA, 0xBB, 0xCC);
        let reports = update_color_reports(DeviceKind::Keypad, &colors).unwrap();
        assert_eq!(reports.len(), 7);
        assert_eq!(
            reports[0].as_bytes()[..6],
            [0x00, 0xFE, 0x04, 0xAA, 0xBB, 0xCC]
        );
        let row0 = reports[1].as_bytes();
        assert_eq!(row0[0], 0x00);
        assert_eq!(row0[1], 0x03);
        assert_eq!(row0[2], 0x01);
        assert_eq!(row0[3..6], [0x11, 0x22, 0x33]);
        assert_eq!(row0[6..9], [0, 0, 0]);
        assert_eq!(reports[2].as_bytes()[1..3], [0x03, 0x0B]);
        assert_eq!(reports[3].as_bytes()[1..3], [0x03, 0x15]);
        assert_eq!(reports[4].as_bytes()[1..3], [0x03, 0x1F]);
        assert_eq!(reports[5].as_bytes()[1..3], [0x03, 0x29]);
        assert_eq!(reports[6].as_bytes()[..4], [0x00, 0xFE, 0x01, 0x03]);
        assert_eq!(
            save_report(DeviceKind::Keypad).as_bytes()[..4],
            [0x00, 0xFE, 0xF0, 0x03]
        );
    }

    #[test]
    fn keyboard_color_reports_apply_deflection_per_set() {
        let mut colors = vec![Rgb8::BLACK; 84];
        colors[13] = Rgb8::BLACK;
        colors[83] = Rgb8::new(0xFF, 0xFF, 0xFF);
        let reports = update_color_reports(DeviceKind::Keyboard, &colors).unwrap();
        assert_eq!(reports.len(), 38);
        assert_eq!(
            reports[0].as_bytes()[..6],
            [0x00, 0xFE, 0x04, 0xFF, 0xFF, 0xFF]
        );
        let set0_row1 = reports[2].as_bytes();
        assert_eq!(set0_row1[1], 0x03);
        assert_eq!(set0_row1[2], 0x0B);
        assert_eq!(set0_row1[3 + 5 * 3..3 + 6 * 3], [0, 0, 0]);
        let set1_row1 = reports[11].as_bytes();
        assert_eq!(set1_row1[1], 0x04);
        assert_eq!(set1_row1[3 + 5 * 3..3 + 6 * 3], [127, 127, 127]);
        let set2_row1 = reports[20].as_bytes();
        assert_eq!(set2_row1[1], 0x05);
        assert_eq!(set2_row1[3 + 5 * 3..3 + 6 * 3], [0, 0, 0]);
        let set3_row1 = reports[29].as_bytes();
        assert_eq!(set3_row1[1], 0x06);
        assert_eq!(set3_row1[3 + 5 * 3..3 + 6 * 3], [127, 127, 127]);
        assert_eq!(
            apply_report(DeviceKind::Keyboard).as_bytes()[..7],
            [0x00, 0xFE, 0x01, 0x03, 0x04, 0x05, 0x06]
        );
        assert_eq!(
            save_report(DeviceKind::Keyboard).as_bytes()[..7],
            [0x00, 0xFE, 0xF0, 0x03, 0x04, 0x05, 0x06]
        );
    }

    #[test]
    fn mode_and_brightness_reports_match_native_bytes() {
        let breathing = mode_report(MODE_BREATHING, DIR_HORIZONTAL, SPEED_DEFAULT).unwrap();
        assert_eq!(
            breathing.as_bytes()[..6],
            [0x00, 0xFE, 0x03, 0x33, 0x01, 0x19]
        );
        let point = mode_report(MODE_POINT, DIR_LEFT, SPEED_DEFAULT).unwrap();
        assert_eq!(point.as_bytes()[..6], [0x00, 0xFE, 0x03, 0x01, 0x00, 0x19]);
        let wave2 = mode_report(MODE_WAVE_2, DIR_UP, SPEED_DEFAULT).unwrap();
        assert_eq!(wave2.as_bytes()[..6], [0x00, 0xFE, 0x03, 0x39, 0x01, 0x19]);
        let rainbow1 = mode_report(MODE_RAINBOW_1, DIR_HORIZONTAL, SPEED_DEFAULT).unwrap();
        assert_eq!(
            rainbow1.as_bytes()[..6],
            [0x00, 0xFE, 0x03, 0x37, 0x02, 0x19]
        );
        assert_eq!(
            brightness_report(BRIGHTNESS_DEFAULT).as_bytes()[..4],
            [0x00, 0xFE, 0x05, 0x80]
        );
        let custom = mode_report(MODE_CUSTOM, DIR_LEFT, 0).unwrap();
        assert_eq!(custom.as_bytes()[..6], [0x00, 0xFE, 0x03, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn invalid_mode_direction_speed_or_color_count_is_rejected_before_write() {
        let mut writer = Capture::default();
        let count = apply_colors(&mut writer, DeviceKind::Keypad, &[]).unwrap_err();
        assert!(matches!(
            count,
            WriteError::Report(ReportError::ColorCount {
                expected: 19,
                actual: 0
            })
        ));
        let mode = apply_mode(&mut writer, 18, DIR_LEFT, SPEED_DEFAULT, 0x80).unwrap_err();
        assert!(matches!(mode, WriteError::Report(ReportError::Mode(18))));
        let direction =
            apply_mode(&mut writer, MODE_BREATHING, 6, SPEED_DEFAULT, 0x80).unwrap_err();
        assert!(matches!(
            direction,
            WriteError::Report(ReportError::Direction(6))
        ));
        let speed = apply_mode(&mut writer, MODE_POINT, DIR_LEFT, 0, 0x80).unwrap_err();
        assert!(matches!(
            speed,
            WriteError::Report(ReportError::Speed {
                mode: MODE_POINT,
                speed: 0
            })
        ));
        assert!(writer.writes.is_empty());
    }

    #[test]
    fn apply_functions_write_native_packets() {
        let mut colors = vec![Rgb8::BLACK; 19];
        colors[18] = Rgb8::new(1, 2, 3);
        let mut writer = Capture::default();
        apply_colors(&mut writer, DeviceKind::Keypad, &colors).unwrap();
        assert_eq!(writer.writes.len(), 7);
        apply_save(&mut writer, DeviceKind::Keypad, &colors).unwrap();
        assert_eq!(writer.writes.len(), 15);
        assert_eq!(writer.writes[14][..4], [0x00, 0xFE, 0xF0, 0x03]);
        writer.writes.clear();
        apply_mode(
            &mut writer,
            MODE_BREATHING,
            DIR_HORIZONTAL,
            SPEED_DEFAULT,
            BRIGHTNESS_DEFAULT,
        )
        .unwrap();
        assert_eq!(writer.writes.len(), 2);
        assert_eq!(writer.writes[0][..4], [0x00, 0xFE, 0x05, 0x80]);
        assert_eq!(writer.writes[1][..6], [0x00, 0xFE, 0x03, 0x33, 0x01, 0x19]);
    }
}
