//! Corsair Commander Core HID family (`Controllers/CorsairCommanderCoreController`).
//!
//! Native detection is `REGISTER_HID_DETECTOR_IPU` (VID, PID, interface 0, usage
//! `FF42:0001`). Output and input reports share one packet size. Default size is
//! V2 (97). Core2 (`0x0C32`) is V3 (65). XT (`0x0C2A`) is 385. Original Core
//! (`0x0C1C`) firmware major 1 switches to V1 (1025) after the firmware query,
//! which still uses the V2 size.
//!
//! Direct color uses endpoint `0x22 0x00`. Fan zones after zone 0 occupy 34 LED
//! slots. One-shot apply must not send the native destructor hardware-mode
//! command (`0x01 0x03` / `0x00 0x01`). Keepalive is timing constants plus a
//! write-only firmware ping; this crate does not start a thread.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport, OutputWriter,
};

pub const VENDOR_ID: u16 = 0x1B1C;
pub const COMMANDER_CORE_PID: u16 = 0x0C1C;
pub const COMMANDER_CORE2_PID: u16 = 0x0C32;
pub const COMMANDER_CORE3_PID: u16 = 0x0C1D;
pub const COMMANDER_CORE4_PID: u16 = 0x0C3C;
pub const COMMANDER_CORE5_PID: u16 = 0x0C3D;
pub const COMMANDER_CORE6_PID: u16 = 0x0C3E;
pub const COMMANDER_CORE_XT_PID: u16 = 0x0C2A;

pub const INTERFACE_NUMBER: i32 = 0x00;
pub const USAGE_PAGE: u16 = 0xFF42;
pub const USAGE: u16 = 0x01;

pub const PRODUCT_IDS: [u16; 7] = [
    COMMANDER_CORE_PID,
    COMMANDER_CORE2_PID,
    COMMANDER_CORE3_PID,
    COMMANDER_CORE4_PID,
    COMMANDER_CORE5_PID,
    COMMANDER_CORE6_PID,
    COMMANDER_CORE_XT_PID,
];

const fn hid_match(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VENDOR_ID,
        product_id,
        interface_number: Some(INTERFACE_NUMBER),
        usage_page: Some(USAGE_PAGE),
        usage: Some(USAGE),
    }
}

pub const MATCHES: [HidDeviceMatch; 7] = [
    hid_match(COMMANDER_CORE_PID),
    hid_match(COMMANDER_CORE2_PID),
    hid_match(COMMANDER_CORE3_PID),
    hid_match(COMMANDER_CORE4_PID),
    hid_match(COMMANDER_CORE5_PID),
    hid_match(COMMANDER_CORE6_PID),
    hid_match(COMMANDER_CORE_XT_PID),
];

pub const PACKET_SIZE_V1: usize = 1025;
pub const PACKET_SIZE_V2: usize = 97;
pub const PACKET_SIZE_V3: usize = 65;
pub const PACKET_SIZE_XT: usize = 385;

pub const RGB_DATA_LENGTH: usize = 699;
pub const XT_RGB_DATA_LENGTH: usize = 1224;
pub const QL_FAN_ZONE_OFFSET: usize = 102;
pub const NUM_CHANNELS: usize = 6;
pub const ZONE_COUNT: usize = NUM_CHANNELS + 1;
pub const FAN_ZONE_LEDS: usize = 34;
pub const XT_HEADER_LEDS_MAX: usize = 204;
pub const FAN_MODE_PAYLOAD_LEN: usize = 15;

pub const REPORT_ID: u8 = 0x00;
pub const PACKET_MARKER: u8 = 0x08;
pub const COMMAND_OFFSET: usize = 2;
pub const DATA_OFFSET: usize = 4;
pub const RESULT_OFFSET: usize = 3;

pub const CMD_MODE: [u8; 2] = [0x01, 0x03];
pub const CMD_FIRMWARE: [u8; 2] = [0x02, 0x13];
pub const CMD_CLOSE_ENDPOINT: [u8; 2] = [0x05, 0x01];
pub const CMD_WRITE: [u8; 2] = [0x06, 0x00];
pub const CMD_WRITE_NEXT: [u8; 2] = [0x07, 0x00];
pub const CMD_READ: [u8; 2] = [0x08, 0x00];
pub const CMD_OPEN_ENDPOINT: [u8; 2] = [0x0D, 0x00];

pub const SOFTWARE_MODE_DATA: [u8; 2] = [0x00, 0x02];
pub const HARDWARE_MODE_DATA: [u8; 2] = [0x00, 0x01];

pub const COLOR_ENDPOINT: [u8; 2] = [0x22, 0x00];
pub const COLOR_DATA_TYPE: [u8; 2] = [0x12, 0x00];
pub const FAN_MODE_ENDPOINT: [u8; 2] = [0x1E, 0x00];
pub const FAN_MODE_DATA_TYPE: [u8; 2] = [0x0D, 0x00];
pub const LED_AMOUNT_ENDPOINT: [u8; 2] = [0x1D, 0x00];
pub const LED_AMOUNT_DATA_TYPE: [u8; 2] = [0x0C, 0x00];
pub const LED_COUNTS_ENDPOINT: [u8; 2] = [0x20, 0x00];

pub const MODE_DIRECT: u32 = 0x00;

pub const KEEPALIVE_IDLE_THRESHOLD: Duration = Duration::from_secs(10);
pub const KEEPALIVE_POLL_PERIOD: Duration = Duration::from_secs(1);
pub const DIRECT_MIN_INTERVAL: Duration = Duration::from_millis(33);

pub const VENDOR: &str = "Corsair";
pub const DEVICE_DESCRIPTION: &str = "Corsair Commander Core Device";
pub const DETECTOR_NAME_CORE: &str = "Corsair Commander Core";
pub const DETECTOR_NAME_XT: &str = "Corsair Commander Core XT";

/// HID report length selected from PID, then original-Core firmware major.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PacketLayout {
    V1,
    V2,
    V3,
    Xt,
}

impl PacketLayout {
    #[must_use]
    pub const fn size(self) -> usize {
        match self {
            Self::V1 => PACKET_SIZE_V1,
            Self::V2 => PACKET_SIZE_V2,
            Self::V3 => PACKET_SIZE_V3,
            Self::Xt => PACKET_SIZE_XT,
        }
    }

    #[must_use]
    pub const fn from_size(size: usize) -> Option<Self> {
        match size {
            PACKET_SIZE_V1 => Some(Self::V1),
            PACKET_SIZE_V2 => Some(Self::V2),
            PACKET_SIZE_V3 => Some(Self::V3),
            PACKET_SIZE_XT => Some(Self::Xt),
            _ => None,
        }
    }

    #[must_use]
    pub const fn first_data_len(self) -> usize {
        self.size() - 10
    }

    #[must_use]
    pub const fn next_data_len(self) -> usize {
        self.size() - 4
    }

    #[must_use]
    pub const fn command_res_size(self) -> usize {
        self.size() - 4
    }

    #[must_use]
    pub const fn rgb_data_length(self) -> usize {
        match self {
            Self::Xt => XT_RGB_DATA_LENGTH,
            Self::V1 | Self::V2 | Self::V3 => RGB_DATA_LENGTH,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Firmware {
    pub major: u8,
    pub minor: u8,
    pub patch: u8,
}

impl Firmware {
    #[must_use]
    pub fn as_native_string(self) -> String {
        format!("v{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl fmt::Display for Firmware {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.as_native_string())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReportError {
    UnsupportedPacketSize(usize),
    PayloadTooLong { len: usize, packet_size: usize },
    ColorCount { expected: usize, actual: usize },
    FanZoneTooLarge { zone_idx: usize, leds: usize },
    RgbPayloadTooLong { len: usize, max: usize },
    FirmwareReplyTooShort(usize),
    LedCountReplyTooShort { need: usize, actual: usize },
}

impl fmt::Display for ReportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPacketSize(size) => write!(
                formatter,
                "Commander Core packet size must be {PACKET_SIZE_V3}, {PACKET_SIZE_V2}, {PACKET_SIZE_XT}, or {PACKET_SIZE_V1}, got {size}"
            ),
            Self::PayloadTooLong { len, packet_size } => write!(
                formatter,
                "Commander Core command payload {len} exceeds {packet_size}-byte report"
            ),
            Self::ColorCount { expected, actual } => write!(
                formatter,
                "expected {expected} Commander Core colors, got {actual}"
            ),
            Self::FanZoneTooLarge { zone_idx, leds } => write!(
                formatter,
                "Commander Core fan zone {zone_idx} supports at most {FAN_ZONE_LEDS} LEDs, got {leds}"
            ),
            Self::RgbPayloadTooLong { len, max } => write!(
                formatter,
                "Commander Core RGB payload {len} exceeds {max} bytes"
            ),
            Self::FirmwareReplyTooShort(len) => {
                write!(
                    formatter,
                    "Commander Core firmware reply is {len} bytes, need {}",
                    RESULT_OFFSET + 3
                )
            }
            Self::LedCountReplyTooShort { need, actual } => write!(
                formatter,
                "Commander Core LED-count reply needs {need} bytes, got {actual}"
            ),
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
            Self::Transport(error) => {
                write!(formatter, "Commander Core HID transport failed: {error}")
            }
            Self::ShortWrite { expected, actual } => write!(
                formatter,
                "short Commander Core write: expected {expected}, got {actual}"
            ),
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
pub const fn matcher() -> [HidDeviceMatch; 7] {
    MATCHES
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCHES.iter().any(|candidate| candidate.matches(endpoint))
}

#[must_use]
pub const fn device_name(product_id: u16) -> Option<&'static str> {
    match product_id {
        COMMANDER_CORE_XT_PID => Some(DETECTOR_NAME_XT),
        COMMANDER_CORE_PID | COMMANDER_CORE2_PID | COMMANDER_CORE3_PID | COMMANDER_CORE4_PID
        | COMMANDER_CORE5_PID | COMMANDER_CORE6_PID => Some(DETECTOR_NAME_CORE),
        _ => None,
    }
}

#[must_use]
pub const fn packet_layout_for_pid(product_id: u16) -> PacketLayout {
    if product_id == COMMANDER_CORE2_PID {
        PacketLayout::V3
    } else if product_id == COMMANDER_CORE_XT_PID {
        PacketLayout::Xt
    } else {
        PacketLayout::V2
    }
}

#[must_use]
pub const fn packet_layout_after_firmware(product_id: u16, firmware_major: u8) -> PacketLayout {
    if product_id == COMMANDER_CORE_PID && firmware_major == 1 {
        PacketLayout::V1
    } else {
        packet_layout_for_pid(product_id)
    }
}

#[must_use]
pub const fn is_xt(product_id: u16) -> bool {
    product_id == COMMANDER_CORE_XT_PID
}

#[must_use]
pub fn keepalive_due(since_commit: Duration) -> bool {
    since_commit > KEEPALIVE_IDLE_THRESHOLD
}

#[must_use]
pub const fn default_zone_led_counts(pump_or_header_leds: u16) -> [u16; ZONE_COUNT] {
    let mut zones = [0_u16; ZONE_COUNT];
    zones[0] = pump_or_header_leds;
    zones
}

/// Builds one HID output report: report ID 0, marker `0x08`, then command and data.
///
/// # Errors
///
/// Returns [`ReportError::UnsupportedPacketSize`] when `N` is not a native size,
/// or [`ReportError::PayloadTooLong`] when `data` cannot start at index 4.
pub fn command_report<const N: usize>(
    command: [u8; 2],
    data: &[u8],
) -> Result<[u8; N], ReportError> {
    let _layout = require_layout::<N>()?;
    let end = DATA_OFFSET + data.len();
    if end > N {
        return Err(ReportError::PayloadTooLong {
            len: end,
            packet_size: N,
        });
    }
    let mut bytes = [0_u8; N];
    bytes[0] = REPORT_ID;
    bytes[1] = PACKET_MARKER;
    bytes[2] = command[0];
    bytes[3] = command[1];
    bytes[DATA_OFFSET..end].copy_from_slice(data);
    Ok(bytes)
}

/// # Errors
///
/// Returns [`ReportError::UnsupportedPacketSize`] when `N` is not a native size.
pub fn firmware_query_report<const N: usize>() -> Result<[u8; N], ReportError> {
    command_report(CMD_FIRMWARE, &[])
}

/// # Errors
///
/// Returns [`ReportError::UnsupportedPacketSize`] when `N` is not a native size.
pub fn software_mode_report<const N: usize>() -> Result<[u8; N], ReportError> {
    command_report(CMD_MODE, &SOFTWARE_MODE_DATA)
}

/// Native destructor command. One-shot apply must not send this.
///
/// # Errors
///
/// Returns [`ReportError::UnsupportedPacketSize`] when `N` is not a native size.
pub fn hardware_mode_report<const N: usize>() -> Result<[u8; N], ReportError> {
    command_report(CMD_MODE, &HARDWARE_MODE_DATA)
}

#[must_use]
pub fn fan_mode_payload(product_id: u16, external_rgb_port: bool) -> [u8; FAN_MODE_PAYLOAD_LEN] {
    let mut buf = [0_u8; FAN_MODE_PAYLOAD_LEN];
    buf[0] = 0x07;
    let (index, max_index) = if is_xt(product_id) {
        if external_rgb_port {
            buf[1] = 0x01;
            buf[2] = 0x01;
            (3, 15)
        } else {
            buf[1] = 0x00;
            buf[2] = 0x00;
            (2, 14)
        }
    } else {
        buf[1] = 0x01;
        buf[2] = 0x08;
        (3, 15)
    };
    for i in (index..max_index).step_by(2) {
        buf[i] = 0x01;
        buf[i + 1] = 0x06;
    }
    buf
}

#[must_use]
pub fn led_amount_payload(led_amount: u8) -> [u8; FAN_MODE_PAYLOAD_LEN] {
    let mut buf = [0_u8; FAN_MODE_PAYLOAD_LEN];
    buf[0] = 0x07;
    buf[1] = led_amount;
    buf
}

/// Native `WriteData`: open `0x0D 0x00`, first `0x06 0x00`, extra `0x07 0x00`, close `0x05 0x01`.
///
/// # Errors
///
/// Returns a packet-size or payload-length error before any report is produced.
pub fn endpoint_write_reports<const N: usize>(
    endpoint: [u8; 2],
    data_type: [u8; 2],
    data: &[u8],
) -> Result<Vec<[u8; N]>, ReportError> {
    let layout = require_layout::<N>()?;
    let mut reports = vec![command_report(CMD_OPEN_ENDPOINT, &endpoint)?];
    if !data.is_empty() {
        let first_max = layout.first_data_len();
        let first_len = data.len().min(first_max);
        let real_len = u16::try_from(data.len().saturating_add(2)).map_err(|_| {
            ReportError::RgbPayloadTooLong {
                len: data.len().saturating_add(2),
                max: usize::from(u16::MAX),
            }
        })?;
        let mut first = Vec::with_capacity(first_len.saturating_add(6));
        first.extend_from_slice(&real_len.to_le_bytes());
        first.extend_from_slice(&[0x00, 0x00]);
        first.extend_from_slice(&data_type);
        first.extend_from_slice(&data[..first_len]);
        reports.push(command_report(CMD_WRITE, &first)?);
        let mut offset = first_len;
        let next_max = layout.next_data_len();
        while offset < data.len() {
            let end = offset.saturating_add(next_max).min(data.len());
            reports.push(command_report(CMD_WRITE_NEXT, &data[offset..end])?);
            offset = end;
        }
    }
    reports.push(command_report(CMD_CLOSE_ENDPOINT, &[])?);
    Ok(reports)
}

/// Packs zone colors. Zone 0 is tightly packed. Later zones pad to 34 LEDs with zeros.
///
/// # Errors
///
/// Rejects a color-count mismatch, a fan zone above 34 LEDs, or a payload above
/// the layout RGB buffer.
pub fn pack_direct_rgb(
    layout: PacketLayout,
    zones: &[u16],
    colors: &[Rgb8],
) -> Result<Vec<u8>, ReportError> {
    let expected = zones
        .iter()
        .try_fold(0usize, |acc, count| acc.checked_add(usize::from(*count)));
    let expected = expected.ok_or(ReportError::RgbPayloadTooLong {
        len: usize::MAX,
        max: layout.rgb_data_length(),
    })?;
    if colors.len() != expected {
        return Err(ReportError::ColorCount {
            expected,
            actual: colors.len(),
        });
    }
    let max_len = layout.rgb_data_length();
    let mut buf = vec![0_u8; max_len];
    let mut packet_offset = 0usize;
    let mut led_idx = 0usize;
    for (zone_idx, count) in zones.iter().copied().map(usize::from).enumerate() {
        for _ in 0..count {
            let end = packet_offset
                .checked_add(3)
                .ok_or(ReportError::RgbPayloadTooLong {
                    len: usize::MAX,
                    max: max_len,
                })?;
            if end > max_len {
                return Err(ReportError::RgbPayloadTooLong {
                    len: end,
                    max: max_len,
                });
            }
            let color = colors[led_idx];
            buf[packet_offset] = color.r;
            buf[packet_offset + 1] = color.g;
            buf[packet_offset + 2] = color.b;
            packet_offset = end;
            led_idx += 1;
        }
        if zone_idx != 0 {
            if count > FAN_ZONE_LEDS {
                return Err(ReportError::FanZoneTooLarge {
                    zone_idx,
                    leds: count,
                });
            }
            let pad =
                (FAN_ZONE_LEDS - count)
                    .checked_mul(3)
                    .ok_or(ReportError::RgbPayloadTooLong {
                        len: usize::MAX,
                        max: max_len,
                    })?;
            packet_offset =
                packet_offset
                    .checked_add(pad)
                    .ok_or(ReportError::RgbPayloadTooLong {
                        len: usize::MAX,
                        max: max_len,
                    })?;
            if packet_offset > max_len {
                return Err(ReportError::RgbPayloadTooLong {
                    len: packet_offset,
                    max: max_len,
                });
            }
        }
    }
    buf.truncate(packet_offset);
    Ok(buf)
}

/// Firmware string bytes are `hid_read` buffer indices 3, 4, and 5 (`res[0..=2]`).
///
/// # Errors
///
/// Returns [`ReportError::FirmwareReplyTooShort`] when the buffer is shorter than 6 bytes.
pub fn parse_firmware(reply: &[u8]) -> Result<Firmware, ReportError> {
    let major = *reply
        .get(RESULT_OFFSET)
        .ok_or(ReportError::FirmwareReplyTooShort(reply.len()))?;
    let minor = *reply
        .get(RESULT_OFFSET + 1)
        .ok_or(ReportError::FirmwareReplyTooShort(reply.len()))?;
    let patch = *reply
        .get(RESULT_OFFSET + 2)
        .ok_or(ReportError::FirmwareReplyTooShort(reply.len()))?;
    Ok(Firmware {
        major,
        minor,
        patch,
    })
}

/// Little-endian LED counts from `ReadData` endpoint `0x20 0x00`.
///
/// Native copies `packet_size - 4` bytes from offset 3, then reads `res[2]` as
/// the device count and `res[i * 4 + 5]` / `res[i * 4 + 6]` as each `u16`.
///
/// # Errors
///
/// Returns [`ReportError::LedCountReplyTooShort`] when the reply ends inside a record.
pub fn parse_led_counts(reply: &[u8]) -> Result<Vec<u16>, ReportError> {
    let res_end = reply.len().saturating_sub(1);
    let res = reply
        .get(RESULT_OFFSET..res_end)
        .ok_or(ReportError::LedCountReplyTooShort {
            need: RESULT_OFFSET + 3,
            actual: reply.len(),
        })?;
    let count = usize::from(*res.get(2).ok_or(ReportError::LedCountReplyTooShort {
        need: RESULT_OFFSET + 3,
        actual: reply.len(),
    })?);
    let mut led_counts = Vec::with_capacity(count);
    for index in 0..count {
        let lo_at = index
            .checked_mul(4)
            .and_then(|value| value.checked_add(5))
            .ok_or(ReportError::LedCountReplyTooShort {
                need: usize::MAX,
                actual: res.len(),
            })?;
        let hi_at = lo_at
            .checked_add(1)
            .ok_or(ReportError::LedCountReplyTooShort {
                need: usize::MAX,
                actual: res.len(),
            })?;
        let lo = *res.get(lo_at).ok_or(ReportError::LedCountReplyTooShort {
            need: RESULT_OFFSET + hi_at + 1,
            actual: reply.len(),
        })?;
        let hi = *res.get(hi_at).ok_or(ReportError::LedCountReplyTooShort {
            need: RESULT_OFFSET + hi_at + 1,
            actual: reply.len(),
        })?;
        led_counts.push(u16::from(lo) | (u16::from(hi) << 8));
    }
    Ok(led_counts)
}

/// Native constructor firmware query (`0x02 0x13`) with blocking `hid_read`.
///
/// # Errors
///
/// Returns a packet-size, transport, short-write, or parse error.
pub fn query_firmware<const N: usize, W>(
    io: &mut W,
) -> Result<Firmware, Error<<W as OutputWriter<N>>::Error>>
where
    W: OutputWriter<N> + InputReader<N, Error = <W as OutputWriter<N>>::Error>,
{
    let reply = send_command(io, CMD_FIRMWARE, &[], true)?;
    Ok(parse_firmware(&reply)?)
}

/// Native `SetFanMode` plus the software-mode wake (`0x01 0x03` / `0x00 0x02`).
///
/// # Errors
///
/// Returns a packet-size, transport, or short-write error.
pub fn set_fan_mode<const N: usize, W>(
    io: &mut W,
    product_id: u16,
    external_rgb_port: bool,
) -> Result<(), Error<<W as OutputWriter<N>>::Error>>
where
    W: OutputWriter<N> + InputReader<N, Error = <W as OutputWriter<N>>::Error>,
{
    write_endpoint(
        io,
        FAN_MODE_ENDPOINT,
        FAN_MODE_DATA_TYPE,
        &fan_mode_payload(product_id, external_rgb_port),
    )?;
    send_command(io, CMD_MODE, &SOFTWARE_MODE_DATA, true)?;
    Ok(())
}

/// Native `SetLedAmount` for the XT header. Does not send software mode.
///
/// # Errors
///
/// Returns a packet-size, transport, or short-write error.
pub fn set_led_amount<const N: usize, W>(
    io: &mut W,
    led_amount: u8,
) -> Result<(), Error<<W as OutputWriter<N>>::Error>>
where
    W: OutputWriter<N> + InputReader<N, Error = <W as OutputWriter<N>>::Error>,
{
    write_endpoint(
        io,
        LED_AMOUNT_ENDPOINT,
        LED_AMOUNT_DATA_TYPE,
        &led_amount_payload(led_amount),
    )
}

/// Native `GetLedCounts`.
///
/// # Errors
///
/// Returns a packet-size, transport, short-write, or parse error.
pub fn read_led_counts<const N: usize, W>(
    io: &mut W,
) -> Result<Vec<u16>, Error<<W as OutputWriter<N>>::Error>>
where
    W: OutputWriter<N> + InputReader<N, Error = <W as OutputWriter<N>>::Error>,
{
    send_command(io, CMD_OPEN_ENDPOINT, &LED_COUNTS_ENDPOINT, true)?;
    let reply = send_command(io, CMD_READ, &[], true)?;
    send_command(io, CMD_CLOSE_ENDPOINT, &[], true)?;
    Ok(parse_led_counts(&reply)?)
}

/// Direct colors. Does not send hardware mode and does not start a keepalive thread.
///
/// Native `SetDirectColor` also waits 33 ms between commits
/// ([`DIRECT_MIN_INTERVAL`]). A one-shot caller sends immediately.
///
/// # Errors
///
/// Returns a protocol error before any HID write, or a transport/short-write error afterwards.
pub fn apply_direct<const N: usize, W>(
    io: &mut W,
    zones: &[u16],
    colors: &[Rgb8],
) -> Result<(), Error<<W as OutputWriter<N>>::Error>>
where
    W: OutputWriter<N> + InputReader<N, Error = <W as OutputWriter<N>>::Error>,
{
    let layout = require_layout::<N>()?;
    let payload = pack_direct_rgb(layout, zones, colors)?;
    write_endpoint(io, COLOR_ENDPOINT, COLOR_DATA_TYPE, &payload)
}

/// Write-only firmware ping used when keepalive has no cached colors.
///
/// Native passes `data_len = 2` with a null data pointer, so the payload is empty,
/// and `dev_read` is false.
///
/// # Errors
///
/// Returns a packet-size, transport, or short-write error.
pub fn keepalive_firmware_ping<const N: usize, W>(
    io: &mut W,
) -> Result<(), Error<<W as OutputWriter<N>>::Error>>
where
    W: OutputWriter<N> + InputReader<N, Error = <W as OutputWriter<N>>::Error>,
{
    send_command(io, CMD_FIRMWARE, &[], false)?;
    Ok(())
}

/// Native destructor path. Do not call this after a one-shot Direct write.
///
/// # Errors
///
/// Returns a packet-size, transport, or short-write error.
pub fn release_hardware_mode<const N: usize, W>(
    io: &mut W,
) -> Result<(), Error<<W as OutputWriter<N>>::Error>>
where
    W: OutputWriter<N> + InputReader<N, Error = <W as OutputWriter<N>>::Error>,
{
    send_command(io, CMD_MODE, &HARDWARE_MODE_DATA, true)?;
    Ok(())
}

#[must_use]
pub fn description() -> ControllerDescription {
    description_for(COMMANDER_CORE_PID)
}

#[must_use]
pub fn description_for(product_id: u16) -> ControllerDescription {
    ControllerDescription {
        name: device_name(product_id).unwrap_or(DETECTOR_NAME_CORE).into(),
        vendor: VENDOR.into(),
        description: DEVICE_DESCRIPTION.into(),
        device_type: DeviceType::Cooler,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: MODE_DIRECT,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: zone_names(product_id),
        led_names: Vec::new(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

fn zone_names(product_id: u16) -> Vec<String> {
    let mut names = Vec::with_capacity(ZONE_COUNT);
    if is_xt(product_id) {
        names.push("Corsair RGB Header".into());
    } else {
        names.push("Pump".into());
    }
    for index in 1..=NUM_CHANNELS {
        names.push(format!("Corsair Fan Header {index}"));
    }
    names
}

fn require_layout<const N: usize>() -> Result<PacketLayout, ReportError> {
    PacketLayout::from_size(N).ok_or(ReportError::UnsupportedPacketSize(N))
}

fn write_endpoint<const N: usize, W>(
    io: &mut W,
    endpoint: [u8; 2],
    data_type: [u8; 2],
    data: &[u8],
) -> Result<(), Error<<W as OutputWriter<N>>::Error>>
where
    W: OutputWriter<N> + InputReader<N, Error = <W as OutputWriter<N>>::Error>,
{
    let reports = endpoint_write_reports::<N>(endpoint, data_type, data)?;
    for report in reports {
        send_prepared(io, report, true)?;
    }
    Ok(())
}

fn send_command<const N: usize, W>(
    io: &mut W,
    command: [u8; 2],
    data: &[u8],
    read: bool,
) -> Result<[u8; N], Error<<W as OutputWriter<N>>::Error>>
where
    W: OutputWriter<N> + InputReader<N, Error = <W as OutputWriter<N>>::Error>,
{
    let report = command_report(command, data)?;
    send_prepared(io, report, read)
}

fn send_prepared<const N: usize, W>(
    io: &mut W,
    mut buf: [u8; N],
    read: bool,
) -> Result<[u8; N], Error<<W as OutputWriter<N>>::Error>>
where
    W: OutputWriter<N> + InputReader<N, Error = <W as OutputWriter<N>>::Error>,
{
    let written = io
        .write_output(&OutputReport::from_array(buf))
        .map_err(Error::Transport)?;
    if written != N {
        return Err(Error::ShortWrite {
            expected: N,
            actual: written,
        });
    }
    if read {
        loop {
            io.read_input(&mut buf).map_err(Error::Transport)?;
            if buf[0] == REPORT_ID {
                break;
            }
        }
    }
    Ok(buf)
}

#[cfg(test)]
#[allow(clippy::too_many_lines)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::Arc;

    #[derive(Debug)]
    struct Fake<const N: usize> {
        writes: Vec<[u8; N]>,
        replies: VecDeque<[u8; N]>,
        write_len: Option<usize>,
    }

    impl<const N: usize> Fake<N> {
        fn with_replies(count: usize) -> Self {
            let mut replies = VecDeque::new();
            for _ in 0..count {
                replies.push_back([0_u8; N]);
            }
            Self {
                writes: Vec::new(),
                replies,
                write_len: None,
            }
        }
    }

    impl<const N: usize> OutputWriter<N> for Fake<N> {
        type Error = std::io::Error;

        fn write_output(&mut self, report: &OutputReport<N>) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(self.write_len.unwrap_or(N))
        }
    }

    impl<const N: usize> InputReader<N> for Fake<N> {
        type Error = std::io::Error;

        fn read_input(&mut self, report: &mut [u8; N]) -> Result<usize, Self::Error> {
            let reply = self.replies.pop_front().ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "no Commander Core reply")
            })?;
            *report = reply;
            Ok(N)
        }
    }

    fn padded<const N: usize>(prefix: &[u8]) -> [u8; N] {
        let mut bytes = [0_u8; N];
        bytes[..prefix.len()].copy_from_slice(prefix);
        bytes
    }

    fn endpoint(
        product_id: u16,
        interface_number: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"corsair-commander-core"[..]),
            VENDOR_ID,
            product_id,
            interface_number,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    fn is_hardware_mode<const N: usize>(report: &[u8; N]) -> bool {
        report.len() >= 6
            && report[2] == CMD_MODE[0]
            && report[3] == CMD_MODE[1]
            && report[4] == HARDWARE_MODE_DATA[0]
            && report[5] == HARDWARE_MODE_DATA[1]
    }

    #[test]
    fn matcher_is_vid_pid_interface_and_usage_for_every_native_detector() {
        for product_id in PRODUCT_IDS {
            assert!(matches(&endpoint(product_id, 0, USAGE_PAGE, USAGE)));
            assert!(!matches(&endpoint(product_id, 1, USAGE_PAGE, USAGE)));
            assert!(!matches(&endpoint(product_id, 0, 0xFF00, USAGE)));
            assert!(!matches(&endpoint(product_id, 0, USAGE_PAGE, 0)));
            assert_eq!(
                matcher()
                    .iter()
                    .filter(|item| item.product_id == product_id)
                    .count(),
                1
            );
        }
        assert!(!matches(&endpoint(0x0C09, 0, USAGE_PAGE, USAGE)));
        assert_eq!(device_name(COMMANDER_CORE_PID), Some(DETECTOR_NAME_CORE));
        assert_eq!(device_name(COMMANDER_CORE_XT_PID), Some(DETECTOR_NAME_XT));
        assert_eq!(device_name(0x0C09), None);
    }

    #[test]
    fn packet_layout_follows_pid_and_original_core_v1_firmware() {
        assert_eq!(packet_layout_for_pid(COMMANDER_CORE_PID), PacketLayout::V2);
        assert_eq!(packet_layout_for_pid(COMMANDER_CORE2_PID), PacketLayout::V3);
        assert_eq!(packet_layout_for_pid(COMMANDER_CORE3_PID), PacketLayout::V2);
        assert_eq!(
            packet_layout_for_pid(COMMANDER_CORE_XT_PID),
            PacketLayout::Xt
        );
        assert_eq!(
            packet_layout_after_firmware(COMMANDER_CORE_PID, 1),
            PacketLayout::V1
        );
        assert_eq!(
            packet_layout_after_firmware(COMMANDER_CORE_PID, 2),
            PacketLayout::V2
        );
        assert_eq!(
            packet_layout_after_firmware(COMMANDER_CORE2_PID, 1),
            PacketLayout::V3
        );
        assert_eq!(PacketLayout::V1.size(), PACKET_SIZE_V1);
        assert_eq!(PacketLayout::V2.size(), PACKET_SIZE_V2);
        assert_eq!(PacketLayout::V3.size(), PACKET_SIZE_V3);
        assert_eq!(PacketLayout::Xt.size(), PACKET_SIZE_XT);
        assert_eq!(PacketLayout::V2.first_data_len(), 87);
        assert_eq!(PacketLayout::V2.next_data_len(), 93);
        assert_eq!(PacketLayout::V3.first_data_len(), 55);
        assert_eq!(QL_FAN_ZONE_OFFSET, FAN_ZONE_LEDS * 3);
        assert_eq!(PacketLayout::from_size(64), None);
    }

    #[test]
    fn firmware_query_is_report_id_zero_marker_08_command_02_13() {
        let packet = firmware_query_report::<PACKET_SIZE_V2>().unwrap();
        assert_eq!(
            packet,
            padded::<PACKET_SIZE_V2>(&[REPORT_ID, PACKET_MARKER, 0x02, 0x13])
        );
        assert_eq!(
            software_mode_report::<PACKET_SIZE_V2>().unwrap(),
            padded::<PACKET_SIZE_V2>(&[REPORT_ID, PACKET_MARKER, 0x01, 0x03, 0x00, 0x02])
        );
        assert_eq!(
            hardware_mode_report::<PACKET_SIZE_V2>().unwrap(),
            padded::<PACKET_SIZE_V2>(&[REPORT_ID, PACKET_MARKER, 0x01, 0x03, 0x00, 0x01])
        );
    }

    #[test]
    fn firmware_parse_uses_bytes_3_4_5() {
        let mut reply = [0_u8; PACKET_SIZE_V2];
        reply[3] = 2;
        reply[4] = 6;
        reply[5] = 9;
        let firmware = parse_firmware(&reply).unwrap();
        assert_eq!(
            firmware,
            Firmware {
                major: 2,
                minor: 6,
                patch: 9
            }
        );
        assert_eq!(firmware.as_native_string(), "v2.6.9");
        assert!(parse_firmware(&[0, 1, 2]).is_err());
    }

    #[test]
    fn query_firmware_skips_nonzero_first_byte_then_parses() {
        let mut skip = [0_u8; PACKET_SIZE_V2];
        skip[0] = 0x01;
        let mut ok = [0_u8; PACKET_SIZE_V2];
        ok[3] = 1;
        ok[4] = 4;
        ok[5] = 7;
        let mut fake = Fake {
            writes: Vec::new(),
            replies: VecDeque::from([skip, ok]),
            write_len: None,
        };
        let firmware = query_firmware(&mut fake).unwrap();
        assert_eq!(firmware.major, 1);
        assert_eq!(fake.writes.len(), 1);
        assert_eq!(fake.writes[0][2], 0x02);
        assert_eq!(fake.writes[0][3], 0x13);
    }

    #[test]
    fn fan_mode_payloads_match_native_core_and_xt() {
        assert_eq!(
            fan_mode_payload(COMMANDER_CORE_PID, false),
            [
                0x07, 0x01, 0x08, 0x01, 0x06, 0x01, 0x06, 0x01, 0x06, 0x01, 0x06, 0x01, 0x06, 0x01,
                0x06
            ]
        );
        assert_eq!(
            fan_mode_payload(COMMANDER_CORE_XT_PID, true),
            [
                0x07, 0x01, 0x01, 0x01, 0x06, 0x01, 0x06, 0x01, 0x06, 0x01, 0x06, 0x01, 0x06, 0x01,
                0x06
            ]
        );
        assert_eq!(
            fan_mode_payload(COMMANDER_CORE_XT_PID, false),
            [
                0x07, 0x00, 0x01, 0x06, 0x01, 0x06, 0x01, 0x06, 0x01, 0x06, 0x01, 0x06, 0x01, 0x06,
                0x00
            ]
        );
        let amount = led_amount_payload(0x18);
        assert_eq!(amount[0], 0x07);
        assert_eq!(amount[1], 0x18);
        assert!(amount[2..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn set_fan_mode_writes_endpoint_then_software_mode_not_hardware() {
        let mut fake = Fake::<PACKET_SIZE_V2>::with_replies(4);
        set_fan_mode(&mut fake, COMMANDER_CORE_PID, false).unwrap();
        assert_eq!(fake.writes.len(), 4);
        assert_eq!(&fake.writes[0][2..6], &[0x0D, 0x00, 0x1E, 0x00]);
        assert_eq!(&fake.writes[1][2..4], &[0x06, 0x00]);
        assert_eq!(&fake.writes[1][4..10], &[17, 0, 0, 0, 0x0D, 0x00]);
        assert_eq!(
            &fake.writes[1][10..25],
            &fan_mode_payload(COMMANDER_CORE_PID, false)
        );
        assert_eq!(&fake.writes[2][2..4], &[0x05, 0x01]);
        assert_eq!(&fake.writes[3][2..6], &[0x01, 0x03, 0x00, 0x02]);
        assert!(fake.writes.iter().all(|report| !is_hardware_mode(report)));
    }

    #[test]
    fn pack_direct_rgb_pads_fan_zones_to_34_and_leaves_zone_zero_tight() {
        let packed = pack_direct_rgb(
            PacketLayout::V2,
            &default_zone_led_counts(1),
            &[Rgb8::new(1, 2, 3)],
        )
        .unwrap();
        assert_eq!(packed.len(), 3 + NUM_CHANNELS * QL_FAN_ZONE_OFFSET);
        assert_eq!(&packed[..3], &[1, 2, 3]);
        assert!(packed[3..].iter().all(|byte| *byte == 0));

        let fan_only = pack_direct_rgb(PacketLayout::V2, &[0, 1], &[Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(fan_only.len(), QL_FAN_ZONE_OFFSET);
        assert_eq!(&fan_only[..3], &[4, 5, 6]);
        assert!(fan_only[3..].iter().all(|byte| *byte == 0));

        let pump_29 = pack_direct_rgb(
            PacketLayout::V2,
            &default_zone_led_counts(29),
            &[Rgb8::BLACK; 29],
        )
        .unwrap();
        assert_eq!(pump_29.len(), RGB_DATA_LENGTH);

        assert!(matches!(
            pack_direct_rgb(PacketLayout::V2, &[1], &[]),
            Err(ReportError::ColorCount {
                expected: 1,
                actual: 0
            })
        ));
        assert!(matches!(
            pack_direct_rgb(PacketLayout::V2, &[0, 35], &[Rgb8::BLACK; 35]),
            Err(ReportError::FanZoneTooLarge {
                zone_idx: 1,
                leds: 35
            })
        ));
    }

    #[test]
    fn endpoint_write_chunks_at_packet_size_minus_ten_then_minus_four() {
        let data = vec![0xAA_u8; 88];
        let reports =
            endpoint_write_reports::<PACKET_SIZE_V2>(COLOR_ENDPOINT, COLOR_DATA_TYPE, &data)
                .unwrap();
        assert_eq!(reports.len(), 4);
        assert_eq!(&reports[0][2..6], &[0x0D, 0x00, 0x22, 0x00]);
        assert_eq!(&reports[1][2..4], &[0x06, 0x00]);
        assert_eq!(&reports[1][4..10], &[90, 0, 0, 0, 0x12, 0x00]);
        assert_eq!(reports[1][10], 0xAA);
        assert_eq!(reports[1][96], 0xAA);
        assert_eq!(&reports[2][2..4], &[0x07, 0x00]);
        assert_eq!(reports[2][4], 0xAA);
        assert!(reports[2][5..].iter().all(|byte| *byte == 0));
        assert_eq!(&reports[3][2..4], &[0x05, 0x01]);

        let v1 = endpoint_write_reports::<PACKET_SIZE_V1>(
            COLOR_ENDPOINT,
            COLOR_DATA_TYPE,
            &[0_u8; RGB_DATA_LENGTH],
        )
        .unwrap();
        assert_eq!(v1.len(), 3);
        assert_eq!(v1[1][2], 0x06);
        assert_ne!(v1[1][2], 0x07);
        assert_eq!(v1[2][2], 0x05);

        let empty =
            endpoint_write_reports::<PACKET_SIZE_V2>(COLOR_ENDPOINT, COLOR_DATA_TYPE, &[]).unwrap();
        assert_eq!(empty.len(), 2);
        assert_eq!(empty[0][2], 0x0D);
        assert_eq!(empty[1][2], 0x05);
    }

    #[test]
    fn apply_direct_writes_color_sequence_without_hardware_mode() {
        let mut fake = Fake::<PACKET_SIZE_V2>::with_replies(4);
        apply_direct(&mut fake, &[1], &[Rgb8::new(9, 8, 7)]).unwrap();
        assert_eq!(fake.writes.len(), 3);
        assert_eq!(&fake.writes[0][2..6], &[0x0D, 0x00, 0x22, 0x00]);
        assert_eq!(&fake.writes[1][2..4], &[0x06, 0x00]);
        assert_eq!(&fake.writes[1][4..6], &[5, 0]);
        assert_eq!(&fake.writes[1][8..13], &[0x12, 0x00, 9, 8, 7]);
        assert_eq!(&fake.writes[2][2..4], &[0x05, 0x01]);
        assert!(fake.writes.iter().all(|report| !is_hardware_mode(report)));

        let mut rejected = Fake::<PACKET_SIZE_V2>::with_replies(0);
        let error = apply_direct(&mut rejected, &[1], &[]).unwrap_err();
        assert!(matches!(
            error,
            Error::Report(ReportError::ColorCount {
                expected: 1,
                actual: 0
            })
        ));
        assert_eq!(rejected.writes.len(), 0);
    }

    #[test]
    fn apply_direct_seven_zones_uses_continuations_on_v2() {
        let mut fake = Fake::<PACKET_SIZE_V2>::with_replies(16);
        apply_direct(
            &mut fake,
            &default_zone_led_counts(1),
            &[Rgb8::new(1, 2, 3)],
        )
        .unwrap();
        assert_eq!(fake.writes[0][2], 0x0D);
        assert_eq!(fake.writes[1][2], 0x06);
        let payload_len = 3 + NUM_CHANNELS * QL_FAN_ZONE_OFFSET;
        let real_len = u16::try_from(payload_len + 2).unwrap().to_le_bytes();
        assert_eq!(&fake.writes[1][4..6], &real_len);
        assert!(fake.writes.iter().any(|report| report[2] == 0x07));
        assert_eq!(fake.writes.last().unwrap()[2], 0x05);
        assert!(fake.writes.iter().all(|report| !is_hardware_mode(report)));
    }

    #[test]
    fn keepalive_ping_is_write_only_firmware_query() {
        assert!(keepalive_due(Duration::from_secs(11)));
        assert!(!keepalive_due(Duration::from_secs(10)));
        assert_eq!(KEEPALIVE_POLL_PERIOD, Duration::from_secs(1));
        assert_eq!(DIRECT_MIN_INTERVAL, Duration::from_millis(33));
        let mut fake = Fake::<PACKET_SIZE_V2>::with_replies(0);
        keepalive_firmware_ping(&mut fake).unwrap();
        assert_eq!(fake.writes.len(), 1);
        assert_eq!(&fake.writes[0][2..4], &[0x02, 0x13]);
        assert!(fake.replies.is_empty());
    }

    #[test]
    fn release_hardware_mode_is_opt_in() {
        let mut fake = Fake::<PACKET_SIZE_V2>::with_replies(1);
        release_hardware_mode(&mut fake).unwrap();
        assert_eq!(fake.writes.len(), 1);
        assert!(is_hardware_mode(&fake.writes[0]));
    }

    #[test]
    fn led_counts_are_little_endian_from_result_offset() {
        let mut reply = [0_u8; PACKET_SIZE_V2];
        reply[5] = 2;
        reply[8] = 24;
        reply[9] = 0;
        reply[12] = 34;
        reply[13] = 0;
        assert_eq!(parse_led_counts(&reply).unwrap(), vec![24, 34]);

        let mut fake = Fake::<PACKET_SIZE_V2>::with_replies(3);
        fake.replies[1] = reply;
        assert_eq!(read_led_counts(&mut fake).unwrap(), vec![24, 34]);
        assert_eq!(&fake.writes[0][2..6], &[0x0D, 0x00, 0x20, 0x00]);
        assert_eq!(&fake.writes[1][2..4], &[0x08, 0x00]);
        assert_eq!(&fake.writes[2][2..4], &[0x05, 0x01]);
    }

    #[test]
    fn set_led_amount_uses_endpoint_1d_without_mode_command() {
        let mut fake = Fake::<PACKET_SIZE_XT>::with_replies(3);
        set_led_amount(&mut fake, 48).unwrap();
        assert_eq!(fake.writes.len(), 3);
        assert_eq!(&fake.writes[0][2..6], &[0x0D, 0x00, 0x1D, 0x00]);
        assert_eq!(&fake.writes[1][8..12], &[0x0C, 0x00, 0x07, 48]);
        assert!(fake.writes.iter().all(|report| report[2] != CMD_MODE[0]));
    }

    #[test]
    fn description_metadata_matches_native_rgb_controller() {
        let core = description();
        assert_eq!(core.name, DETECTOR_NAME_CORE);
        assert_eq!(core.vendor, VENDOR);
        assert_eq!(core.description, DEVICE_DESCRIPTION);
        assert_eq!(core.device_type, DeviceType::Cooler);
        assert_eq!(core.modes.len(), 1);
        assert_eq!(core.modes[0].name, "Direct");
        assert_eq!(core.modes[0].value, MODE_DIRECT);
        assert_eq!(core.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(core.zone_names[0], "Pump");
        assert_eq!(core.zone_names[1], "Corsair Fan Header 1");
        assert_eq!(core.zone_names.len(), ZONE_COUNT);
        assert!(
            core.capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        let xt = description_for(COMMANDER_CORE_XT_PID);
        assert_eq!(xt.name, DETECTOR_NAME_XT);
        assert_eq!(xt.zone_names[0], "Corsair RGB Header");
    }

    #[test]
    fn short_write_and_unknown_packet_size_fail() {
        let mut fake = Fake::<PACKET_SIZE_V2>::with_replies(1);
        fake.write_len = Some(1);
        let error = query_firmware(&mut fake).unwrap_err();
        assert!(matches!(
            error,
            Error::ShortWrite {
                expected: PACKET_SIZE_V2,
                actual: 1
            }
        ));
        assert!(command_report::<64>(CMD_FIRMWARE, &[]).is_err());
    }
}
