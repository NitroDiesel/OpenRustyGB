#![forbid(unsafe_code)]

use std::fmt;
use std::fmt::Write as _;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, PendingInputReader,
    TimedInputReader,
};

pub const VENDOR_ID: u16 = 0x1A86;
pub const PRODUCT_ID: u16 = 0xFE07;
pub const USAGE_PAGE: u16 = 0xFF00;
pub const USAGE: u16 = 0x0001;
pub const OUTPUT_REPORT_LEN: usize = 65;
pub const INPUT_REPORT_LEN: usize = 64;
pub const RANGE_TUPLE_COUNT: usize = 34;
pub const MAX_DYNAMIC_SPEED: u8 = 100;

pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: PRODUCT_ID,
    interface_number: None,
    usage_page: Some(USAGE_PAGE),
    usage: Some(USAGE),
};

const CMD_SET_SYNC_SCREEN: u8 = 0x80;
const CMD_READ_DEVICE_INFO: u8 = 0x82;
const CMD_SET_EFFECT: u8 = 0x85;
const CMD_SET_COLOR: u8 = 0x86;
const CMD_SET_BRIGHTNESS: u8 = 0x87;
const CMD_SET_DYNAMIC_SPEED: u8 = 0x8A;
const CMD_SET_OPEN_URL: u8 = 0x93;
const CMD_TURN_OFF: u8 = 0x97;
const EFFECT_DYNAMIC: u8 = 0x02;
const MULTIPACKET_DELAY: Duration = Duration::from_millis(1);
const REPLY_READ_DELAY: Duration = Duration::from_millis(10);
const REPLY_TIMEOUT_MS: i32 = 1000;
const REPLY_TRIES: usize = 3;

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum DynamicMode {
    RainbowWave = 0x00,
    Breathing = 0x01,
    Twist = 0x02,
    Beat = 0x03,
    Twirl = 0x04,
    Lemon = 0x05,
    Electric = 0x06,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceInfo {
    pub physical_size_inches: u8,
    pub led_count: u8,
    pub id: String,
    pub uuid: String,
    pub firmware_version: String,
}

impl DeviceInfo {
    #[must_use]
    pub fn parse(report: &[u8]) -> Option<Self> {
        if report.len() < 24 {
            return None;
        }
        Some(Self {
            physical_size_inches: report[8],
            led_count: report[11],
            id: format!("{:02x}{:02x}{:02x}", report[5], report[6], report[7]),
            uuid: report[12..20]
                .iter()
                .fold(String::new(), |mut output, value| {
                    write!(&mut output, "{value:02x}").expect("writing to a String cannot fail");
                    output
                }),
            firmware_version: format!("{}.{}.{}", report[21], report[22], report[23]),
        })
    }

    #[must_use]
    pub const fn leds_per_side(&self) -> usize {
        if self.physical_size_inches == 34 {
            15
        } else {
            0
        }
    }
}

#[derive(Debug)]
pub enum ProtocolError<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    CommandTooLarge(usize),
    TooManyRanges(usize),
    InvalidColorCount { expected: usize, actual: usize },
    InvalidRangesLength(usize),
    InvalidBrightness(u8),
    InvalidSpeed(u8),
}

impl<E: fmt::Display> fmt::Display for ProtocolError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "Robobloq HID transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short Robobloq HID write: expected {expected}, got {actual}"
                )
            }
            Self::CommandTooLarge(size) => write!(f, "Robobloq command is too large: {size} bytes"),
            Self::TooManyRanges(size) => {
                write!(f, "Robobloq color ranges are too large: {size} bytes")
            }
            Self::InvalidColorCount { expected, actual } => {
                write!(
                    f,
                    "Robobloq Direct requires {expected} colors, got {actual}"
                )
            }
            Self::InvalidRangesLength(size) => {
                write!(
                    f,
                    "Robobloq range payload length {size} is not divisible by 5"
                )
            }
            Self::InvalidBrightness(value) => {
                write!(f, "Robobloq brightness {value} is outside 1..=255")
            }
            Self::InvalidSpeed(value) => write!(f, "Robobloq speed {value} is outside 0..=100"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for ProtocolError<E> {}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct State {
    packet_index: u8,
}

impl Default for State {
    fn default() -> Self {
        Self { packet_index: 0x02 }
    }
}

impl State {
    #[must_use]
    pub const fn packet_index(&self) -> u8 {
        self.packet_index
    }

    fn increment(&mut self) {
        self.packet_index = self.packet_index.wrapping_add(1);
    }
}

fn packet(
    command: &[u8],
    packet_index: u8,
) -> Result<[u8; OUTPUT_REPORT_LEN], ProtocolError<std::convert::Infallible>> {
    let length = command.len() + 5;
    if length > 64 {
        return Err(ProtocolError::CommandTooLarge(command.len()));
    }
    let mut report = [0_u8; OUTPUT_REPORT_LEN];
    report[1] = 0x52;
    report[2] = 0x42;
    report[3] = u8::try_from(length).expect("length was bounded to 64");
    report[4] = packet_index;
    report[5..5 + command.len()].copy_from_slice(command);
    let checksum_index = 5 + command.len();
    report[checksum_index] = report[1..checksum_index]
        .iter()
        .fold(0_u8, |sum, value| sum.wrapping_add(*value));
    Ok(report)
}

fn write_exact<W: OutputWriter<OUTPUT_REPORT_LEN>>(
    writer: &mut W,
    bytes: [u8; OUTPUT_REPORT_LEN],
) -> Result<(), ProtocolError<W::Error>> {
    let actual = writer
        .write_output(&OutputReport::from_array(bytes))
        .map_err(ProtocolError::Transport)?;
    if actual != OUTPUT_REPORT_LEN {
        return Err(ProtocolError::ShortWrite {
            expected: OUTPUT_REPORT_LEN,
            actual,
        });
    }
    Ok(())
}

/// Sends one native 64-byte payload in a 65-byte HID output report and optionally
/// drains all immediately pending input reports.
///
/// # Errors
/// Returns command-size, transport, or short-write errors.
pub fn send_packet<T, E>(
    io: &mut T,
    state: &mut State,
    command: &[u8],
    flush: bool,
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + PendingInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let report = packet(command, state.packet_index).map_err(|error| match error {
        ProtocolError::CommandTooLarge(size) => ProtocolError::CommandTooLarge(size),
        _ => unreachable!("packet builder only validates command size"),
    })?;
    write_exact(io, report)?;
    state.increment();
    if flush {
        let mut input = [0_u8; INPUT_REPORT_LEN];
        loop {
            let read = io
                .read_pending(&mut input)
                .map_err(ProtocolError::Transport)?;
            if read == 0 {
                break;
            }
        }
    }
    Ok(())
}

/// Performs the native request/reply sequence, including three 1000 ms attempts,
/// 10 ms pre-read pacing, packet-ID filtering, and the no-op unstick command.
///
/// # Errors
/// Returns transport, command serialization, or short-write errors.
pub fn request_device_info<T, E>(
    io: &mut T,
    state: &mut State,
) -> Result<Option<DeviceInfo>, ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E>
        + PendingInputReader<INPUT_REPORT_LEN, Error = E>
        + TimedInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let expected_id = state.packet_index;
    send_packet(io, state, &[CMD_READ_DEVICE_INFO], false)?;
    for _ in 0..REPLY_TRIES {
        let mut input = [0_u8; INPUT_REPORT_LEN];
        loop {
            thread::sleep(REPLY_READ_DELAY);
            let read = io
                .read_input_timeout(&mut input, REPLY_TIMEOUT_MS)
                .map_err(ProtocolError::Transport)?;
            if read == 0 {
                break;
            }
            if read > 3 && input[3] == expected_id {
                return Ok(DeviceInfo::parse(&input[..read]));
            }
        }
        send_packet(io, state, &[CMD_SET_OPEN_URL, 0x00], false)?;
    }
    Ok(None)
}

/// Preserves the native constructor lifecycle after the first device-info request:
/// request device info again, permanently disable the URL keyboard action, set
/// brightness to 0xF9, then set dynamic speed 50 (encoded as 50).
///
/// # Errors
/// Returns transport, command serialization, validation, or short-write errors.
pub fn initialize<T, E>(
    io: &mut T,
    state: &mut State,
) -> Result<Option<DeviceInfo>, ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E>
        + PendingInputReader<INPUT_REPORT_LEN, Error = E>
        + TimedInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let info = request_device_info(io, state)?;
    send_packet(io, state, &[CMD_SET_OPEN_URL, 0x00], true)?;
    set_brightness(io, state, 0xF9)?;
    set_dynamic_speed(io, state, 50)?;
    Ok(info)
}

/// Preserves the complete native constructor lifecycle: request device info once,
/// then run `Initialize()`, which requests it again and performs the persistent
/// URL-suppression plus default brightness/speed writes.
///
/// # Errors
/// Returns transport, command serialization, validation, or short-write errors.
pub fn startup<T, E>(io: &mut T, state: &mut State) -> Result<Option<DeviceInfo>, ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E>
        + PendingInputReader<INPUT_REPORT_LEN, Error = E>
        + TimedInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let first = request_device_info(io, state)?;
    let second = initialize(io, state)?;
    Ok(second.or(first))
}

/// Applies the native brightness command.
///
/// # Errors
/// Returns transport or short-write failures. Native value zero is translated to one.
pub fn set_brightness<T, E>(
    io: &mut T,
    state: &mut State,
    mut brightness: u8,
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + PendingInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    if brightness == 0 {
        brightness = 1;
    }
    send_packet(io, state, &[CMD_SET_BRIGHTNESS, brightness], true)
}

/// Applies the native inverted dynamic speed encoding (`100 - speed`).
///
/// # Errors
/// Rejects values above 100 and returns transport or short-write failures.
pub fn set_dynamic_speed<T, E>(
    io: &mut T,
    state: &mut State,
    speed: u8,
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + PendingInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    if speed > MAX_DYNAMIC_SPEED {
        return Err(ProtocolError::InvalidSpeed(speed));
    }
    send_packet(
        io,
        state,
        &[CMD_SET_DYNAMIC_SPEED, MAX_DYNAMIC_SPEED - speed],
        true,
    )
}

/// Selects one native dynamic device-side effect.
///
/// # Errors
/// Returns transport or short-write failures.
pub fn set_dynamic_mode<T, E>(
    io: &mut T,
    state: &mut State,
    mode: DynamicMode,
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + PendingInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    send_packet(
        io,
        state,
        &[CMD_SET_EFFECT, EFFECT_DYNAMIC, mode as u8],
        true,
    )
}

/// Applies native Static color then brightness in the same order as the RGB wrapper.
///
/// # Errors
/// Returns transport or short-write failures. Brightness zero is translated to one.
pub fn set_static<T, E>(
    io: &mut T,
    state: &mut State,
    led_count: u8,
    color: Rgb8,
    brightness: u8,
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + PendingInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    set_color(io, state, led_count, color)?;
    set_brightness(io, state, brightness)
}

fn set_color<T, E>(
    io: &mut T,
    state: &mut State,
    led_count: u8,
    color: Rgb8,
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + PendingInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let command = [
        CMD_SET_COLOR,
        0x01,
        color.r,
        color.g,
        color.b,
        led_count,
        led_count.wrapping_add(1),
        0,
        0,
        0,
        0xFE,
    ];
    send_packet(io, state, &command, false)
}

/// Disables device-side animation, then writes black across the full strip.
///
/// # Errors
/// Returns transport or short-write failures.
pub fn turn_off<T, E>(io: &mut T, state: &mut State, led_count: u8) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + PendingInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    send_packet(io, state, &[CMD_TURN_OFF], true)?;
    set_color(io, state, led_count, Rgb8::BLACK)
}

/// Applies the native one-indexed single-LED color command.
///
/// # Errors
/// Returns transport or short-write failures.
pub fn set_single_led<T, E>(
    io: &mut T,
    state: &mut State,
    led: u8,
    color: Rgb8,
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + PendingInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let index = led.wrapping_add(1);
    send_packet(
        io,
        state,
        &[CMD_SET_COLOR, index, color.r, color.g, color.b, index],
        false,
    )
}

/// Sends explicit native `(start,R,G,B,end)` range tuples in one packet.
///
/// # Errors
/// Rejects range data that cannot fit one 64-byte command and returns transport
/// or short-write failures.
pub fn set_color_ranges<T, E>(
    io: &mut T,
    state: &mut State,
    ranges: &[u8],
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + PendingInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    if ranges.len() + 6 > 64 {
        return Err(ProtocolError::TooManyRanges(ranges.len()));
    }
    let mut command = Vec::with_capacity(ranges.len() + 1);
    command.push(CMD_SET_COLOR);
    command.extend_from_slice(ranges);
    send_packet(io, state, &command, false)
}

fn multi_packet(payload: &[u8], packet_index: u8) -> Vec<[u8; OUTPUT_REPORT_LEN]> {
    let len = payload.len() + 7;
    let len = u16::try_from(len).expect("Robobloq merged payload fits u16");
    let [len_high, len_low] = len.to_be_bytes();
    let mut data = vec![
        0x53,
        0x43,
        len_high,
        len_low,
        packet_index,
        CMD_SET_SYNC_SCREEN,
    ];
    data.extend_from_slice(payload);
    let checksum = data
        .iter()
        .fold(0_u8, |sum, value| sum.wrapping_add(*value));
    data.push(checksum);
    let remainder = data.len() % 64;
    if remainder != 0 {
        data.resize(data.len() + 64 - remainder, 0);
    }
    data.as_chunks::<64>()
        .0
        .iter()
        .map(|chunk| {
            let mut report = [0_u8; OUTPUT_REPORT_LEN];
            report[1..].copy_from_slice(chunk);
            report
        })
        .collect()
}

/// Compresses per-LED colors to the official application's 34 ranges and sends
/// the native multi-report Sync Screen transaction with 1 ms report pacing.
///
/// # Errors
/// Rejects mismatched color counts and returns transport or short-write failures.
pub fn set_direct<T, E>(
    io: &mut T,
    state: &mut State,
    led_count: usize,
    colors: &[Rgb8],
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    if colors.len() != led_count {
        return Err(ProtocolError::InvalidColorCount {
            expected: led_count,
            actual: colors.len(),
        });
    }
    let ranges = merge_ranges(colors, RANGE_TUPLE_COUNT);
    if !ranges.len().is_multiple_of(5) {
        return Err(ProtocolError::InvalidRangesLength(ranges.len()));
    }
    for report in multi_packet(&ranges, state.packet_index) {
        write_exact(io, report)?;
        thread::sleep(MULTIPACKET_DELAY);
    }
    state.increment();
    Ok(())
}

#[derive(Clone, Debug)]
struct Range {
    start: usize,
    end: usize,
    n: usize,
    sum_r: f64,
    sum_g: f64,
    sum_b: f64,
    term: f64,
}

#[must_use]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
pub fn merge_ranges(colors: &[Rgb8], tuple_count: usize) -> Vec<u8> {
    if tuple_count == 0 {
        return Vec::new();
    }
    let mut ranges: Vec<_> = colors
        .iter()
        .enumerate()
        .map(|(index, color)| {
            let r = f64::from(color.r);
            let g = f64::from(color.g);
            let b = f64::from(color.b);
            Range {
                start: index + 1,
                end: index + 1,
                n: 1,
                sum_r: r,
                sum_g: g,
                sum_b: b,
                term: r * r + g * g + b * b,
            }
        })
        .collect();

    while ranges.len() > tuple_count {
        let mut best_delta = f64::MAX;
        let mut best_index = None;
        let mut best_term = 0.0;
        for index in 0..ranges.len().saturating_sub(1) {
            let left = &ranges[index];
            let right = &ranges[index + 1];
            let sum_r = left.sum_r + right.sum_r;
            let sum_g = left.sum_g + right.sum_g;
            let sum_b = left.sum_b + right.sum_b;
            let n = left.n + right.n;
            let merged_term = (sum_r * sum_r + sum_g * sum_g + sum_b * sum_b) / n as f64;
            let delta = left.term + right.term - merged_term;
            if delta < best_delta {
                best_delta = delta;
                best_index = Some(index);
                best_term = merged_term;
            }
        }
        let Some(index) = best_index else { break };
        let right = ranges.remove(index + 1);
        let left = &mut ranges[index];
        left.end = right.end;
        left.n += right.n;
        left.sum_r += right.sum_r;
        left.sum_g += right.sum_g;
        left.sum_b += right.sum_b;
        left.term = best_term;
    }

    let mut bytes = Vec::with_capacity(ranges.len() * 5);
    for range in ranges {
        bytes.push(u8::try_from(range.start).unwrap_or(u8::MAX));
        bytes.push((range.sum_r / range.n as f64).round() as u8);
        bytes.push((range.sum_g / range.n as f64).round() as u8);
        bytes.push((range.sum_b / range.n as f64).round() as u8);
        bytes.push(u8::try_from(range.end).unwrap_or(u8::MAX));
    }
    bytes
}

#[must_use]
pub fn description(info: &DeviceInfo) -> ControllerDescription {
    let brightness = Some(BrightnessRange {
        min: 1,
        max: 255,
        current: 255,
    });
    let speed = Some(SpeedRange {
        min: 0,
        max: 100,
        current: 50,
    });
    let mut modes = vec![
        ModeDescription {
            name: "Static".into(),
            value: 0xFFFE,
            color_mode: ModeColorMode::ModeSpecific,
            speed: None,
            brightness,
        },
        ModeDescription {
            name: "Direct".into(),
            value: 0xFFFF,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness,
        },
    ];
    for (name, mode) in [
        ("Rainbow Wave", DynamicMode::RainbowWave),
        ("Breathing", DynamicMode::Breathing),
        ("Twist", DynamicMode::Twist),
        ("Beat", DynamicMode::Beat),
        ("Twirl", DynamicMode::Twirl),
        ("Lemon", DynamicMode::Lemon),
        ("Electric", DynamicMode::Electric),
    ] {
        modes.push(ModeDescription {
            name: name.into(),
            value: u32::from(mode as u8),
            color_mode: ModeColorMode::None,
            speed,
            brightness,
        });
    }
    modes.push(ModeDescription {
        name: "Off".into(),
        value: 0xFFFD,
        color_mode: ModeColorMode::None,
        speed: None,
        brightness: None,
    });

    let led_count = usize::from(info.led_count);
    let side = info.leds_per_side();
    let zone_names = if side > 0 {
        vec!["Right".into(), "Top".into(), "Left".into()]
    } else {
        vec!["Light Strip".into()]
    };
    ControllerDescription {
        name: "Robobloq Monitor Light Strip".into(),
        vendor: "Robobloq".into(),
        description: format!(
            "Robobloq Monitor Light Strip ({}\")",
            info.physical_size_inches
        ),
        device_type: DeviceType::LedStrip,
        modes,
        zone_names,
        led_names: (1..=led_count)
            .map(|index| format!("LED {index}"))
            .collect(),
        capabilities: ControllerCapabilities::PER_LED_COLOR
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::convert::Infallible;
    use std::sync::Arc;

    #[derive(Default)]
    struct FakeIo {
        writes: Vec<[u8; OUTPUT_REPORT_LEN]>,
        pending: VecDeque<Vec<u8>>,
        timed: VecDeque<Vec<u8>>,
    }
    impl OutputWriter<OUTPUT_REPORT_LEN> for FakeIo {
        type Error = Infallible;
        fn write_output(
            &mut self,
            report: &OutputReport<OUTPUT_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(OUTPUT_REPORT_LEN)
        }
    }
    impl PendingInputReader<INPUT_REPORT_LEN> for FakeIo {
        type Error = Infallible;
        fn read_pending(
            &mut self,
            report: &mut [u8; INPUT_REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            let Some(bytes) = self.pending.pop_front() else {
                return Ok(0);
            };
            report[..bytes.len()].copy_from_slice(&bytes);
            Ok(bytes.len())
        }
    }
    impl TimedInputReader<INPUT_REPORT_LEN> for FakeIo {
        type Error = Infallible;
        fn read_input_timeout(
            &mut self,
            report: &mut [u8; INPUT_REPORT_LEN],
            _timeout_ms: i32,
        ) -> Result<usize, Self::Error> {
            let Some(bytes) = self.timed.pop_front() else {
                return Ok(0);
            };
            report[..bytes.len()].copy_from_slice(&bytes);
            Ok(bytes.len())
        }
    }

    fn endpoint(vendor: u16, product: u16, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"robo"[..]),
            vendor,
            product,
            7,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detector_preserves_native_pu_match() {
        assert!(matches(&endpoint(VENDOR_ID, PRODUCT_ID, USAGE_PAGE, USAGE)));
        assert!(matches(&endpoint(VENDOR_ID, PRODUCT_ID, USAGE_PAGE, USAGE)));
        assert!(!matches(&endpoint(0x1A87, PRODUCT_ID, USAGE_PAGE, USAGE)));
        assert!(!matches(&endpoint(VENDOR_ID, PRODUCT_ID, 1, USAGE)));
        assert!(!matches(&endpoint(VENDOR_ID, PRODUCT_ID, USAGE_PAGE, 2)));
    }

    #[test]
    fn packet_header_length_index_and_checksum_are_exact() {
        let report = packet(&[CMD_SET_BRIGHTNESS, 0xF9], 0x02).unwrap();
        assert_eq!(&report[..9], &[0, 0x52, 0x42, 7, 2, 0x87, 0xF9, 0x1D, 0]);
    }

    #[test]
    fn device_info_parser_matches_native_offsets() {
        let mut report = [0_u8; 24];
        report[5..8].copy_from_slice(&[0, 5, 1]);
        report[8] = 34;
        report[11] = 71;
        report[12..20].copy_from_slice(&[0x22, 1, 0, 0x47, 0xcd, 0xab, 0xc5, 0x74]);
        report[21..24].copy_from_slice(&[1, 8, 2]);
        let info = DeviceInfo::parse(&report).unwrap();
        assert_eq!(info.id, "000501");
        assert_eq!(info.uuid, "22010047cdabc574");
        assert_eq!(info.firmware_version, "1.8.2");
        assert_eq!(info.leds_per_side(), 15);
    }

    #[test]
    fn request_reply_retries_with_native_noop_and_matches_original_packet_id() {
        let mut matching = vec![0_u8; 24];
        matching[3] = 2;
        matching[8] = 34;
        matching[11] = 71;
        let mut io = FakeIo::default();
        io.timed.push_back(Vec::new());
        io.timed.push_back(matching);
        let mut state = State::default();
        let info = request_device_info(&mut io, &mut state).unwrap().unwrap();
        assert_eq!(info.led_count, 71);
        assert_eq!(io.writes.len(), 2);
        assert_eq!(io.writes[0][5], CMD_READ_DEVICE_INFO);
        assert_eq!(io.writes[1][5], CMD_SET_OPEN_URL);
        assert_eq!(state.packet_index(), 4);
    }

    #[test]
    fn startup_preserves_double_info_request_and_constructor_writes() {
        let mut first = vec![0_u8; 24];
        first[3] = 2;
        first[8] = 34;
        first[11] = 71;
        let mut second = first.clone();
        second[3] = 3;
        let mut io = FakeIo::default();
        io.timed.push_back(first);
        io.timed.push_back(second);
        let mut state = State::default();
        let info = startup(&mut io, &mut state).unwrap().unwrap();
        assert_eq!(info.led_count, 71);
        assert_eq!(io.writes.len(), 5);
        assert_eq!(
            io.writes.iter().map(|report| report[5]).collect::<Vec<_>>(),
            [
                CMD_READ_DEVICE_INFO,
                CMD_READ_DEVICE_INFO,
                CMD_SET_OPEN_URL,
                CMD_SET_BRIGHTNESS,
                CMD_SET_DYNAMIC_SPEED,
            ]
        );
        assert_eq!(&io.writes[3][5..7], &[CMD_SET_BRIGHTNESS, 0xF9]);
        assert_eq!(&io.writes[4][5..7], &[CMD_SET_DYNAMIC_SPEED, 50]);
        assert_eq!(state.packet_index(), 7);
    }

    #[test]
    fn static_and_speed_encoding_match_native() {
        let mut io = FakeIo::default();
        let mut state = State::default();
        set_static(&mut io, &mut state, 71, Rgb8::new(1, 2, 3), 200).unwrap();
        assert_eq!(
            &io.writes[0][5..16],
            &[0x86, 1, 1, 2, 3, 71, 72, 0, 0, 0, 0xFE]
        );
        assert_eq!(&io.writes[1][5..7], &[0x87, 200]);
        set_dynamic_speed(&mut io, &mut state, 75).unwrap();
        assert_eq!(&io.writes[2][5..7], &[0x8A, 25]);

        set_brightness(&mut io, &mut state, 0).unwrap();
        assert_eq!(&io.writes[3][5..7], &[0x87, 1]);
    }

    #[test]
    fn off_is_turn_off_then_black_without_brightness_write() {
        let mut io = FakeIo::default();
        let mut state = State::default();
        turn_off(&mut io, &mut state, 71).unwrap();
        assert_eq!(io.writes.len(), 2);
        assert_eq!(io.writes[0][5], CMD_TURN_OFF);
        assert_eq!(&io.writes[1][5..10], &[CMD_SET_COLOR, 1, 0, 0, 0]);
    }

    #[test]
    fn range_merger_preserves_single_pixels_and_exact_tuple_count() {
        let colors: Vec<_> = (0..71).map(|index| Rgb8::new(index, 0, 0)).collect();
        let ranges = merge_ranges(&colors, RANGE_TUPLE_COUNT);
        assert_eq!(ranges.len(), RANGE_TUPLE_COUNT * 5);
        assert_eq!(ranges[0], 1);
        assert_eq!(*ranges.last().unwrap(), 71);
    }

    #[test]
    fn direct_is_three_reports_for_71_leds_and_checksum_is_in_payload() {
        let colors = vec![Rgb8::new(1, 2, 3); 71];
        let mut io = FakeIo::default();
        let mut state = State::default();
        set_direct(&mut io, &mut state, 71, &colors).unwrap();
        assert_eq!(io.writes.len(), 3);
        assert_eq!(&io.writes[0][1..7], &[0x53, 0x43, 0, 177, 2, 0x80]);
        assert_eq!(state.packet_index(), 3);
    }

    #[test]
    fn metadata_preserves_modes_and_34_inch_topology() {
        let info = DeviceInfo {
            physical_size_inches: 34,
            led_count: 71,
            id: String::new(),
            uuid: String::new(),
            firmware_version: String::new(),
        };
        let description = description(&info);
        assert_eq!(description.modes.len(), 10);
        assert_eq!(description.zone_names, ["Right", "Top", "Left"]);
        assert_eq!(description.led_names.len(), 71);
    }
}
