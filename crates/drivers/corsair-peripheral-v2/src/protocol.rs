//! Corsair V2 HID reports from `CorsairPeripheralV2Controller`.
//!
//! Command writes are 65 bytes (`CORSAIR_V2_WRITE_SIZE`). `SetLEDs` writes
//! `pkt_sze` bytes, which the constructor raises from a `GetAddress(0x11)`
//! read. [`apply_direct`] uses one [`OutputWriter`] size, so `N` is `pkt_sze`
//! and 65-byte commands are a prefix of that buffer when `N` is larger.
//!
//! `SetLEDs` also reads into the same buffer before `BLK_WN`, which can drop
//! `write_cmd` unless the device echoes it. Block reports here keep `write_cmd`
//! on every packet. That is the host command, not the post-read buffer.

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, ModeColorMode, ModeDescription,
    Rgb8,
};
use openrustygb_driver_api::{OutputReport, OutputWriter, TimedInputReader, write_exact};

use crate::devices::{
    ControllerFamily, Device, K57_RGB_WIRED_PID, SLIPSTREAM_WIRELESS_PID1,
    SLIPSTREAM_WIRELESS_PID2, SLIPSTREAM_WIRELESS_V2_PID1, Zone,
};

pub const WRITE_SIZE: usize = 65;
pub const PACKET_SIZE: usize = 1024;
pub const TIMEOUT_MS: i32 = 50;
pub const TIMEOUT_SHORT_MS: i32 = 3;
pub const DRAIN_LIMIT: usize = 256;

pub const WRITE_WIRED_ID: u8 = 8;
pub const WRITE_WIRELESS_ID: u8 = 9;
pub const K57_WRITE_CMD: u8 = 0x80;

pub const CMD_SET: u8 = 0x01;
pub const CMD_GET: u8 = 0x02;
pub const CMD_STOP_TX: u8 = 0x05;
pub const CMD_BLK_W1: u8 = 0x06;
pub const CMD_BLK_WN: u8 = 0x07;
pub const CMD_START_TX: u8 = 0x0D;

pub const VALUE_MODE: u8 = 3;
pub const LIGHTING_INIT: u8 = 0x5F;
pub const LIGHT_CTRL1: u8 = 1;
pub const LIGHT_CTRL2: u8 = 34;

pub const MODE_DIRECT: u16 = 0x0012;
pub const MODE_STATIC: u16 = 0x207E;
pub const MODE_FLASHING: u16 = 0xAD4F;
pub const MODE_BREATHING: u16 = 0xA5FA;
pub const MODE_SPECTRUM: u16 = 0x7BFF;
pub const MODE_RAINBOW: u16 = 0xB94C;
pub const MODE_RAIN: u16 = 0xA07E;
pub const MODE_SPIRAL: u16 = 0xAB87;
pub const MODE_WATERCOLOR: u16 = 0x0022;
pub const MODE_REACTIVE: u16 = 0xB1F9;
pub const MODE_RIPPLE: u16 = 0x09A2;
pub const MODE_VISOR: u16 = 0x90C0;

pub const ADDR_VENDOR: u8 = 0x11;
pub const ADDR_PRODUCT: u8 = 0x12;
pub const ADDR_LAYOUT: u8 = 0x41;

pub const LAYOUT_ANSI: u32 = 0x01;
pub const LAYOUT_ISO: u32 = 0x02;
pub const LAYOUT_ABNT: u32 = 0x03;
pub const LAYOUT_JIS: u32 = 0x04;

pub const BRIGHTNESS_MIN: u8 = 0;
pub const BRIGHTNESS_MAX: u8 = 0xFF;

pub const BLK_W1_DATA_OFFSET: usize = 8;
pub const BLK_WN_DATA_OFFSET: usize = 4;
pub const TRIPLET_HEADER_LEN: usize = 2;

pub const UPDATE_PERIOD: Duration = Duration::from_secs(30);
pub const KEEPALIVE_POLL: Duration = Duration::from_millis(12_500);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum RenderMode {
    Hardware = 0x01,
    Software = 0x02,
}

impl RenderMode {
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::Hardware => 0x01,
            Self::Software => 0x02,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyboardLayout {
    Ansi,
    Iso,
    Jis,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectLayout {
    ColourBlock,
    Triplets,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LinkState {
    pub write_cmd: u8,
    pub light_ctrl: u8,
    pub skip_reads: bool,
    pub requery_pid: bool,
}

impl LinkState {
    pub const WIRED: Self = Self {
        write_cmd: WRITE_WIRED_ID,
        light_ctrl: LIGHT_CTRL2,
        skip_reads: false,
        requery_pid: false,
    };
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DirectParams {
    pub write_cmd: u8,
    pub light_ctrl: u8,
    pub pkt_sze: usize,
    pub skip_reads: bool,
    pub family: ControllerFamily,
    /// `Some` when the device's direct buffer length is fixed. Matrix keyboards
    /// stay `None` because native length follows the keymap, not `rows * cols`.
    pub expected_leds: Option<usize>,
}

impl DirectParams {
    #[must_use]
    pub fn for_device(
        device: &Device,
        write_cmd: u8,
        light_ctrl: u8,
        pkt_sze: usize,
        skip_reads: bool,
    ) -> Self {
        Self {
            write_cmd,
            light_ctrl,
            pkt_sze,
            skip_reads,
            family: device.family,
            expected_leds: device.protocol_led_count().map(usize::from),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    ColorCount { expected: usize, actual: usize },
    LightControl(u8),
    PacketSize { report: usize, pkt_sze: usize },
    PayloadTooLong { len: usize },
    AddressReplyShort { len: usize },
    DeviceStatus { code: u8 },
    InputNotDrained,
}

impl fmt::Display for ReportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => {
                write!(
                    formatter,
                    "expected {expected} Corsair V2 colors, got {actual}"
                )
            }
            Self::LightControl(value) => {
                write!(
                    formatter,
                    "hardware direct does not support lighting control {value:#04x}"
                )
            }
            Self::PacketSize { report, pkt_sze } => {
                write!(
                    formatter,
                    "Corsair V2 packet size report {report} pkt_sze {pkt_sze} is not usable"
                )
            }
            Self::PayloadTooLong { len } => {
                write!(
                    formatter,
                    "Corsair V2 direct payload {len} does not fit in a u16 length"
                )
            }
            Self::AddressReplyShort { len } => {
                write!(formatter, "Corsair V2 address reply is {len} bytes, need 7")
            }
            Self::DeviceStatus { code } => {
                write!(
                    formatter,
                    "Corsair V2 status {code}: {}",
                    protocol_error_string(*code)
                )
            }
            Self::InputNotDrained => {
                write!(
                    formatter,
                    "Corsair V2 input still pending after {DRAIN_LIMIT} short reads"
                )
            }
        }
    }
}

impl std::error::Error for ReportError {}

#[derive(Debug)]
pub enum Error<E> {
    Report(ReportError),
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(formatter, "{error}"),
            Self::Transport(error) => write!(formatter, "Corsair V2 HID failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    formatter,
                    "short Corsair V2 write: expected {expected}, got {actual}"
                )
            }
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Report(error) => Some(error),
            Self::Transport(error) => Some(error),
            Self::ShortWrite { .. } => None,
        }
    }
}

impl<E> From<ReportError> for Error<E> {
    fn from(error: ReportError) -> Self {
        Self::Report(error)
    }
}

#[must_use]
pub const fn protocol_error_string(code: u8) -> &'static str {
    match code {
        1 => "Invalid Value",
        3 => "Failed",
        5 => "Unsupported",
        _ => "Protocol Error (Unknown)",
    }
}

#[must_use]
pub const fn link_from_reported_pid(reported_pid: u16) -> LinkState {
    match reported_pid {
        SLIPSTREAM_WIRELESS_PID1
        | SLIPSTREAM_WIRELESS_V2_PID1
        | SLIPSTREAM_WIRELESS_PID2
        | crate::devices::SLIPSTREAM_M75_PID
        | crate::devices::SLIPSTREAM_IRONCLAW_SE_PID => LinkState {
            write_cmd: WRITE_WIRELESS_ID,
            light_ctrl: LIGHT_CTRL2,
            skip_reads: false,
            requery_pid: true,
        },
        K57_RGB_WIRED_PID => LinkState {
            write_cmd: K57_WRITE_CMD,
            light_ctrl: LIGHT_CTRL1,
            skip_reads: true,
            requery_pid: false,
        },
        _ => LinkState::WIRED,
    }
}

#[must_use]
pub const fn light_ctrl_after_probe(light_ctrl: u8, start_status: u8) -> u8 {
    if light_ctrl == LIGHT_CTRL2 && start_status > 0 {
        LIGHT_CTRL1
    } else {
        light_ctrl
    }
}

/// Native `max(bytes_read + 1, 65)`, clamped to [`PACKET_SIZE`].
///
/// The C++ buffer is 1024 bytes. `bytes_read + 1` can be 1025, which would
/// overflow that buffer on the next `hid_write`.
#[must_use]
pub const fn pkt_sze_from_read_len(bytes_read: usize) -> usize {
    let bumped = bytes_read.saturating_add(1);
    let sized = if bumped < WRITE_SIZE {
        WRITE_SIZE
    } else {
        bumped
    };
    if sized > PACKET_SIZE {
        PACKET_SIZE
    } else {
        sized
    }
}

#[must_use]
pub const fn keyboard_layout(value: u32) -> KeyboardLayout {
    if value == LAYOUT_ISO {
        KeyboardLayout::Iso
    } else if value == LAYOUT_JIS {
        KeyboardLayout::Jis
    } else {
        KeyboardLayout::Ansi
    }
}

#[must_use]
pub const fn render_mode(write_cmd: u8, mode: RenderMode) -> OutputReport<WRITE_SIZE> {
    let mut bytes = [0_u8; WRITE_SIZE];
    bytes[1] = write_cmd;
    bytes[2] = CMD_SET;
    bytes[3] = VALUE_MODE;
    bytes[5] = mode.byte();
    OutputReport::from_array(bytes)
}

#[must_use]
pub const fn lighting_control(write_cmd: u8, opt1: u8) -> OutputReport<WRITE_SIZE> {
    let mut bytes = [0_u8; WRITE_SIZE];
    bytes[1] = write_cmd;
    bytes[2] = CMD_GET;
    bytes[3] = opt1;
    OutputReport::from_array(bytes)
}

#[must_use]
pub const fn start_transaction(
    write_cmd: u8,
    opt1: u8,
    light_ctrl: u8,
) -> OutputReport<WRITE_SIZE> {
    let mut bytes = [0_u8; WRITE_SIZE];
    bytes[1] = write_cmd;
    bytes[2] = CMD_START_TX;
    bytes[3] = opt1;
    bytes[4] = light_ctrl;
    OutputReport::from_array(bytes)
}

#[must_use]
pub const fn stop_transaction(write_cmd: u8, opt1: u8) -> OutputReport<WRITE_SIZE> {
    let mut bytes = [0_u8; WRITE_SIZE];
    bytes[1] = write_cmd;
    bytes[2] = CMD_STOP_TX;
    bytes[3] = 0x01;
    bytes[4] = opt1;
    OutputReport::from_array(bytes)
}

#[must_use]
pub const fn address_report(write_cmd: u8, address: u8) -> OutputReport<WRITE_SIZE> {
    let mut bytes = [0_u8; WRITE_SIZE];
    bytes[1] = write_cmd;
    bytes[2] = CMD_GET;
    bytes[3] = address;
    OutputReport::from_array(bytes)
}

/// Little-endian `u32` at bytes 3 through 6 of a `GetAddress` reply.
///
/// # Errors
///
/// Returns [`ReportError::AddressReplyShort`] when `read` is shorter than 7
/// bytes, or [`ReportError::DeviceStatus`] when byte 2 is non-zero.
pub const fn parse_address_reply(read: &[u8]) -> Result<u32, ReportError> {
    if read.len() < 7 {
        return Err(ReportError::AddressReplyShort { len: read.len() });
    }
    if read[2] > 0 {
        return Err(ReportError::DeviceStatus { code: read[2] });
    }
    Ok(u32::from_le_bytes([read[3], read[4], read[5], read[6]]))
}

/// Software direct is always colour blocks. Hardware direct follows `light_ctrl`.
///
/// # Errors
///
/// Returns [`ReportError::LightControl`] when hardware `light_ctrl` is not
/// [`LIGHT_CTRL1`] or [`LIGHT_CTRL2`].
pub const fn direct_layout(
    family: ControllerFamily,
    light_ctrl: u8,
) -> Result<DirectLayout, ReportError> {
    match family {
        ControllerFamily::Software => Ok(DirectLayout::ColourBlock),
        ControllerFamily::Hardware => match light_ctrl {
            LIGHT_CTRL1 => Ok(DirectLayout::ColourBlock),
            LIGHT_CTRL2 => Ok(DirectLayout::Triplets),
            value => Err(ReportError::LightControl(value)),
        },
    }
}

/// # Errors
///
/// Returns [`ReportError::PayloadTooLong`] when `colors.len() * 3` exceeds `u16`.
pub fn colour_block_payload(colors: &[Rgb8]) -> Result<Vec<u8>, ReportError> {
    let count = usize::from(colour_len(colors.len())?);
    let mut payload = vec![0_u8; count * 3];
    let green = count;
    let blue = count * 2;
    for (index, color) in colors.iter().enumerate() {
        payload[index] = color.r;
        payload[green + index] = color.g;
        payload[blue + index] = color.b;
    }
    Ok(payload)
}

/// Hardware `LIGHT_CTRL2` payload. Two-byte `MODE_DIRECT` header, then RGB triples.
///
/// An empty list is still the two-byte header. Native length is `count * 3 + 2`.
///
/// # Errors
///
/// Returns [`ReportError::PayloadTooLong`] when the `u16` length would overflow.
pub fn triplet_payload(colors: &[Rgb8]) -> Result<Vec<u8>, ReportError> {
    let byte_len = usize::from(triplet_len(colors.len())?);
    let mut payload = vec![0_u8; byte_len];
    let header = MODE_DIRECT.to_le_bytes();
    payload[0] = header[0];
    payload[1] = header[1];
    for (index, color) in colors.iter().enumerate() {
        let offset = index * 3 + TRIPLET_HEADER_LEN;
        payload[offset] = color.r;
        payload[offset + 1] = color.g;
        payload[offset + 2] = color.b;
    }
    Ok(payload)
}

/// `SetLEDs` block writes. First report is `BLK_W1` with a little-endian length
/// at bytes 4 and 5 and payload at offset 8. Later reports are `BLK_WN` with
/// payload at offset 4.
///
/// # Errors
///
/// Returns [`ReportError::PacketSize`] when `N` cannot make forward progress,
/// or [`ReportError::PayloadTooLong`] when `data` does not fit in a `u16`.
pub fn block_write_reports<const N: usize>(
    write_cmd: u8,
    data: &[u8],
) -> Result<Vec<OutputReport<N>>, ReportError> {
    if N < BLK_W1_DATA_OFFSET || N > PACKET_SIZE {
        return Err(ReportError::PacketSize {
            report: N,
            pkt_sze: N,
        });
    }
    let data_size =
        u16::try_from(data.len()).map_err(|_| ReportError::PayloadTooLong { len: data.len() })?;
    let mut reports = Vec::new();
    let mut first = [0_u8; N];
    first[1] = write_cmd;
    first[2] = CMD_BLK_W1;
    let length = data_size.to_le_bytes();
    first[4] = length[0];
    first[5] = length[1];
    let first_take = (N - BLK_W1_DATA_OFFSET).min(data.len());
    first[BLK_W1_DATA_OFFSET..BLK_W1_DATA_OFFSET + first_take].copy_from_slice(&data[..first_take]);
    reports.push(OutputReport::from_array(first));

    let mut offset = first_take;
    while offset < data.len() {
        let mut next = [0_u8; N];
        next[1] = write_cmd;
        next[2] = CMD_BLK_WN;
        let room = N - BLK_WN_DATA_OFFSET;
        let take = room.min(data.len() - offset);
        let start = BLK_WN_DATA_OFFSET;
        next[start..start + take].copy_from_slice(&data[offset..offset + take]);
        reports.push(OutputReport::from_array(next));
        offset += take;
    }
    Ok(reports)
}

#[must_use]
pub fn description(device: &Device) -> ControllerDescription {
    let mut zone_names = Vec::new();
    let mut led_names = Vec::new();
    for zone in device.zones {
        match *zone {
            Zone::Linear { name, leds } => {
                zone_names.push((*name).to_owned());
                for index in 0..leds {
                    led_names.push(format!("{name} {index}"));
                }
            }
            Zone::Matrix { name } => zone_names.push((*name).to_owned()),
        }
    }
    let mut modes = vec![direct_mode()];
    let mut capabilities = ControllerCapabilities::PER_LED_COLOR;
    if device.family == ControllerFamily::Hardware {
        modes.push(static_mode());
        capabilities = capabilities.union(ControllerCapabilities::BRIGHTNESS);
    }
    ControllerDescription {
        name: (*device.name).to_owned(),
        vendor: "Corsair".to_owned(),
        description: match device.family {
            ControllerFamily::Software => "Corsair Peripheral V2 SW Device",
            ControllerFamily::Hardware => "Corsair Peripheral V2 HW Device",
        }
        .to_owned(),
        device_type: device.device_type,
        modes,
        zone_names,
        led_names,
        capabilities,
    }
}

/// Direct update. Does not send constructor `SetRenderMode` or `LightingControl`.
///
/// Reads follow every write unless `skip_reads` is set. Pending input is drained
/// first, matching `ClearPacketBuffer`, except on the K57 `skip_reads` path.
///
/// # Errors
///
/// Returns [`Error::Report`] before any write when the packet size, LED count,
/// lighting control, or payload is invalid. Later failures are transport or
/// short-write errors. A drain that never goes quiet returns
/// [`ReportError::InputNotDrained`].
pub fn apply_direct<const N: usize, T>(
    io: &mut T,
    params: DirectParams,
    colors: &[Rgb8],
) -> Result<(), Error<<T as OutputWriter<N>>::Error>>
where
    T: OutputWriter<N> + TimedInputReader<N, Error = <T as OutputWriter<N>>::Error>,
{
    let payload = direct_bytes::<N>(&params, colors)?;
    let blocks = block_write_reports::<N>(params.write_cmd, &payload)?;
    let start = widen(&start_transaction(params.write_cmd, 0, params.light_ctrl))?;
    let stop = widen(&stop_transaction(params.write_cmd, 0))?;
    if !params.skip_reads {
        drain_pending(io)?;
    }
    write_then_read(io, &start, params.skip_reads, TIMEOUT_MS)?;
    for block in &blocks {
        write_then_read(io, block, params.skip_reads, TIMEOUT_SHORT_MS)?;
    }
    write_then_read(io, &stop, params.skip_reads, TIMEOUT_MS)?;
    Ok(())
}

fn direct_bytes<const N: usize>(
    params: &DirectParams,
    colors: &[Rgb8],
) -> Result<Vec<u8>, ReportError> {
    if params.pkt_sze != N || !(WRITE_SIZE..=PACKET_SIZE).contains(&N) {
        return Err(ReportError::PacketSize {
            report: N,
            pkt_sze: params.pkt_sze,
        });
    }
    if let Some(expected) = params.expected_leds
        && colors.len() != expected
    {
        return Err(ReportError::ColorCount {
            expected,
            actual: colors.len(),
        });
    }
    match direct_layout(params.family, params.light_ctrl)? {
        DirectLayout::ColourBlock => colour_block_payload(colors),
        DirectLayout::Triplets => triplet_payload(colors),
    }
}

fn widen<const N: usize>(
    report: &OutputReport<WRITE_SIZE>,
) -> Result<OutputReport<N>, ReportError> {
    if N < WRITE_SIZE || N > PACKET_SIZE {
        return Err(ReportError::PacketSize {
            report: N,
            pkt_sze: N,
        });
    }
    let mut bytes = [0_u8; N];
    bytes[..WRITE_SIZE].copy_from_slice(report.as_bytes());
    Ok(OutputReport::from_array(bytes))
}

fn colour_len(count: usize) -> Result<u16, ReportError> {
    let count = u16::try_from(count).map_err(|_| ReportError::PayloadTooLong { len: count })?;
    let bytes = u32::from(count) * 3;
    if bytes > u32::from(u16::MAX) {
        return Err(ReportError::PayloadTooLong {
            len: usize::try_from(bytes).unwrap_or(usize::MAX),
        });
    }
    Ok(count)
}

fn triplet_len(count: usize) -> Result<u16, ReportError> {
    let count = u16::try_from(count).map_err(|_| ReportError::PayloadTooLong { len: count })?;
    let bytes = u32::from(count) * 3 + 2;
    u16::try_from(bytes).map_err(|_| ReportError::PayloadTooLong {
        len: usize::try_from(bytes).unwrap_or(usize::MAX),
    })
}

fn drain_pending<const N: usize, T>(io: &mut T) -> Result<(), Error<<T as OutputWriter<N>>::Error>>
where
    T: OutputWriter<N> + TimedInputReader<N, Error = <T as OutputWriter<N>>::Error>,
{
    for _ in 0..DRAIN_LIMIT {
        let mut buffer = [0_u8; N];
        let read = io
            .read_input_timeout(&mut buffer, TIMEOUT_SHORT_MS)
            .map_err(Error::Transport)?;
        if read == 0 {
            return Ok(());
        }
    }
    Err(Error::Report(ReportError::InputNotDrained))
}

fn write_then_read<const N: usize, T>(
    io: &mut T,
    report: &OutputReport<N>,
    skip_reads: bool,
    timeout_ms: i32,
) -> Result<(), Error<<T as OutputWriter<N>>::Error>>
where
    T: OutputWriter<N> + TimedInputReader<N, Error = <T as OutputWriter<N>>::Error>,
{
    write_exact(io, report).map_err(|error| match error {
        openrustygb_driver_api::ExactWriteError::Transport(transport) => {
            Error::Transport(transport)
        }
        openrustygb_driver_api::ExactWriteError::ShortWrite { expected, actual } => {
            Error::ShortWrite { expected, actual }
        }
    })?;
    if skip_reads {
        return Ok(());
    }
    let mut buffer = [0_u8; N];
    io.read_input_timeout(&mut buffer, timeout_ms)
        .map_err(Error::Transport)?;
    Ok(())
}

fn direct_mode() -> ModeDescription {
    ModeDescription {
        name: "Direct".to_owned(),
        value: u32::from(MODE_DIRECT),
        color_mode: ModeColorMode::PerLed,
        speed: None,
        brightness: None,
    }
}

fn static_mode() -> ModeDescription {
    ModeDescription {
        name: "Static".to_owned(),
        value: u32::from(MODE_STATIC),
        color_mode: ModeColorMode::ModeSpecific,
        speed: None,
        brightness: Some(BrightnessRange {
            min: BRIGHTNESS_MIN,
            max: BRIGHTNESS_MAX,
            current: BRIGHTNESS_MAX,
        }),
    }
}
