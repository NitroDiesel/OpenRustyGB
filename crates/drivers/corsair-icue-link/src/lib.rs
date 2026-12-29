//! Corsair iCUE Link System Hub (`1B1C:0C3F`).
//!
//! Native HID output reports are 513 bytes (`hid_write` includes report ID 0).
//! Input reports are 512 bytes. There is no checksum. Color payloads are packed
//! `RGBRGBRGB` and chunked at 508 bytes.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    ExactHidMatch, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, TimedInputReader,
};

pub const VENDOR_ID: u16 = 0x1B1C;
pub const PRODUCT_ID: u16 = 0x0C3F;
pub const INTERFACE_NUMBER: i32 = 0x00;
pub const USAGE_PAGE: u16 = 0xFF42;
pub const USAGE: u16 = 0x01;

pub const DETECTOR_NAME: &str = "Corsair iCUE Link System Hub";
pub const VENDOR: &str = "Corsair";
pub const DEVICE_DESCRIPTION: &str = "iCUE Link Device";

pub const WRITE_LEN: usize = 513;
pub const READ_LEN: usize = 512;
pub const READ_HEADER_SIZE: usize = 3;
pub const WRITE_HEADER_SIZE: usize = 4;
pub const MAX_BUFFER_PER_REQUEST: usize = 508;
pub const COMMAND_SLOT: usize = 2;
pub const COMMAND_BYTE: u8 = 0x01;
pub const READ_TIMEOUT_MS: i32 = 1000;
pub const WAIT_DATA_TYPE_TRIES: u32 = 5;
pub const MODE_DIRECT: u32 = 0;

pub const KEEP_ALIVE_THRESHOLD: Duration = Duration::from_secs(5);
pub const KEEP_ALIVE_POLL: Duration = Duration::from_secs(1);

pub const CMD_OPEN_ENDPOINT: [u8; 2] = [0x0D, 0x01];
pub const CMD_OPEN_COLOR_ENDPOINT: [u8; 2] = [0x0D, 0x00];
pub const CMD_CLOSE_ENDPOINT: [u8; 3] = [0x05, 0x01, 0x01];
pub const CMD_GET_FIRMWARE: [u8; 2] = [0x02, 0x13];
pub const CMD_SOFTWARE_MODE: [u8; 4] = [0x01, 0x03, 0x00, 0x02];
pub const CMD_HARDWARE_MODE: [u8; 4] = [0x01, 0x03, 0x00, 0x01];
pub const CMD_WRITE: [u8; 2] = [0x06, 0x01];
pub const CMD_WRITE_COLOR: [u8; 2] = [0x06, 0x00];
pub const CMD_WRITE_COLOR_NEXT: [u8; 2] = [0x07, 0x00];
pub const CMD_READ: [u8; 2] = [0x08, 0x01];
pub const CMD_GET_DEVICE_MODE: [u8; 3] = [0x01, 0x08, 0x01];

pub const MODE_GET_DEVICES: [u8; 1] = [0x36];
pub const MODE_GET_TEMPERATURES: [u8; 1] = [0x21];
pub const MODE_GET_SPEEDS: [u8; 1] = [0x17];
pub const MODE_SET_SPEED: [u8; 1] = [0x18];
pub const MODE_SET_COLOR: [u8; 1] = [0x22];

pub const DATA_TYPE_GET_DEVICES: [u8; 2] = [0x21, 0x00];
pub const DATA_TYPE_GET_TEMPERATURES: [u8; 2] = [0x10, 0x00];
pub const DATA_TYPE_GET_SPEEDS: [u8; 2] = [0x25, 0x00];
pub const DATA_TYPE_SET_SPEED: [u8; 2] = [0x07, 0x00];
pub const DATA_TYPE_SET_COLOR: [u8; 2] = [0x12, 0x00];

pub const DEVICE_TYPE_LCD: u8 = 0x06;
pub const DEVICE_TYPE_H_SERIES: u8 = 0x07;
pub const DEVICE_TYPE_TITAN: u8 = 0x11;

/// `REGISTER_HID_DETECTOR_IPU` interface `0`, usage page `0xFF42`, usage `1`.
pub const EXACT_MATCH: ExactHidMatch = ExactHidMatch {
    vendor_id: VENDOR_ID,
    product_id: PRODUCT_ID,
    interface_number: INTERFACE_NUMBER,
    usage_page: USAGE_PAGE,
    usage: USAGE,
};

pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: EXACT_MATCH.vendor_id,
    product_id: EXACT_MATCH.product_id,
    interface_number: Some(EXACT_MATCH.interface_number),
    usage_page: Some(EXACT_MATCH.usage_page),
    usage: Some(EXACT_MATCH.usage),
};

/// Native `CORSAIR_ICUE_ENDPOINT_TYPE`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndpointType {
    Default,
    Color,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KnownDevice {
    pub device_type: u8,
    pub model: u8,
    pub display_name: &'static str,
    pub led_channels: u8,
    pub internal: bool,
}

pub const KNOWN_DEVICES: [KnownDevice; 30] = [
    KnownDevice::new(0x05, 0x02, "iCUE LINK 5000T RGB", 160, false),
    KnownDevice::new(0x05, 0x01, "iCUE LINK 9000D RGB AIRFLOW", 22, false),
    KnownDevice::new(0x05, 0x00, "iCUE LINK ADAPTER", 0, false),
    KnownDevice::new(0x06, 0x00, "iCUE LINK COOLER PUMP LCD", 24, false),
    KnownDevice::new(0x11, 0x00, "iCUE LINK TITAN 240", 20, false),
    KnownDevice::new(0x11, 0x04, "iCUE LINK TITAN 240", 20, false),
    KnownDevice::new(0x07, 0x00, "iCUE LINK H100i RGB", 20, false),
    KnownDevice::new(0x07, 0x04, "iCUE LINK H100i RGB", 20, false),
    KnownDevice::new(0x11, 0x01, "iCUE LINK TITAN 280", 20, false),
    KnownDevice::new(0x07, 0x01, "iCUE LINK H115i RGB", 20, false),
    KnownDevice::new(0x11, 0x02, "iCUE LINK TITAN 360", 20, false),
    KnownDevice::new(0x11, 0x05, "iCUE LINK TITAN 360", 20, false),
    KnownDevice::new(0x07, 0x02, "iCUE LINK H150i RGB", 20, false),
    KnownDevice::new(0x07, 0x05, "iCUE LINK H150i RGB", 20, false),
    KnownDevice::new(0x11, 0x03, "iCUE LINK TITAN 420", 20, false),
    KnownDevice::new(0x07, 0x03, "iCUE LINK H170i RGB", 20, false),
    KnownDevice::new(0x10, 0x00, "VRM COOLER MODULE", 0, false),
    KnownDevice::new(0x02, 0x00, "iCUE LINK LX RGB", 18, false),
    KnownDevice::new(0x14, 0x00, "ORIGIN OA", 0, false),
    KnownDevice::new(0x01, 0x00, "iCUE LINK QX RGB", 34, false),
    KnownDevice::new(0x13, 0x00, "iCUE LINK RX", 0, false),
    KnownDevice::new(0x04, 0x00, "iCUE LINK RX MAX", 0, false),
    KnownDevice::new(0x0F, 0x00, "iCUE LINK RX RGB", 8, false),
    KnownDevice::new(0x03, 0x00, "iCUE LINK RX RGB MAX", 8, false),
    KnownDevice::new(0x09, 0x00, "iCUE LINK XC7 ELITE", 24, false),
    KnownDevice::new(0x0C, 0x00, "iCUE LINK XD5 ELITE", 22, false),
    KnownDevice::new(0x0E, 0x00, "iCUE LINK XD5 ELITE LCD", 22, true),
    KnownDevice::new(0x19, 0x00, "iCUE LINK XD6 ELITE", 22, false),
    KnownDevice::new(0x0A, 0x00, "iCUE LINK XG3 HYBRID", 0, false),
    KnownDevice::new(0x0D, 0x00, "iCUE LINK XG7 RGB", 16, false),
];

impl KnownDevice {
    const fn new(
        device_type: u8,
        model: u8,
        display_name: &'static str,
        led_channels: u8,
        internal: bool,
    ) -> Self {
        Self {
            device_type,
            model,
            display_name,
            led_channels,
            internal,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscoveredEndpoint {
    pub device: KnownDevice,
    pub endpoint_id: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParsedDevices {
    pub endpoints: Vec<DiscoveredEndpoint>,
    pub serial: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HubState {
    pub firmware: String,
    pub endpoints: Vec<DiscoveredEndpoint>,
    pub serial: String,
}

impl HubState {
    #[must_use]
    pub fn devices(&self) -> Vec<KnownDevice> {
        self.endpoints
            .iter()
            .map(|endpoint| endpoint.device)
            .collect()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ZoneLayout {
    pub zone_names: Vec<String>,
    pub led_names: Vec<String>,
}

impl ZoneLayout {
    #[must_use]
    pub fn led_count(&self) -> usize {
        self.led_names.len()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    ColorCount { expected: usize, actual: usize },
    Mode(u32),
    PayloadTooLong { len: usize },
    FirmwareReplyTooShort(usize),
    DeviceListTooShort(usize),
    DeviceListTruncated,
}

impl fmt::Display for ReportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => {
                write!(
                    formatter,
                    "expected {expected} iCUE Link colors, got {actual}"
                )
            }
            Self::Mode(mode) => write!(
                formatter,
                "iCUE Link only supports Direct mode 0, got {mode}"
            ),
            Self::PayloadTooLong { len } => {
                write!(
                    formatter,
                    "iCUE Link command payload {len} exceeds {WRITE_LEN}-byte report"
                )
            }
            Self::FirmwareReplyTooShort(len) => {
                write!(formatter, "iCUE Link firmware reply is {len} bytes, need 8")
            }
            Self::DeviceListTooShort(len) => {
                write!(formatter, "iCUE Link device list is {len} bytes, need 7")
            }
            Self::DeviceListTruncated => {
                formatter.write_str("iCUE Link device list ended inside a channel record")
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
            Self::Transport(error) => write!(formatter, "iCUE Link HID transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    formatter,
                    "short iCUE Link write: expected {expected}, got {actual}"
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
pub const fn matcher() -> HidDeviceMatch {
    MATCH
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn find_device(device_type: u8, model: u8) -> Option<KnownDevice> {
    KNOWN_DEVICES
        .iter()
        .copied()
        .find(|device| device.device_type == device_type && device.model == model)
}

#[must_use]
pub fn location_string(path: &str) -> String {
    format!("HID: {path}")
}

#[must_use]
pub fn keepalive_due(since_commit: Duration) -> bool {
    since_commit > KEEP_ALIVE_THRESHOLD
}

/// Builds one 513-byte output report: zeros, command byte at index 2, then command and data.
///
/// # Errors
///
/// Returns [`ReportError::PayloadTooLong`] when `command` plus `data` cannot start at index 3.
pub fn command_report(command: &[u8], data: &[u8]) -> Result<OutputReport<WRITE_LEN>, ReportError> {
    let data_at = COMMAND_SLOT + 1 + command.len();
    let end = data_at + data.len();
    if end > WRITE_LEN {
        return Err(ReportError::PayloadTooLong { len: end });
    }
    let mut bytes = [0_u8; WRITE_LEN];
    bytes[COMMAND_SLOT] = COMMAND_BYTE;
    bytes[COMMAND_SLOT + 1..data_at].copy_from_slice(command);
    bytes[data_at..end].copy_from_slice(data);
    Ok(OutputReport::from_array(bytes))
}

#[must_use]
pub const fn software_mode_report() -> OutputReport<WRITE_LEN> {
    OutputReport::from_array(packed_command(CMD_SOFTWARE_MODE, []))
}

#[must_use]
pub const fn hardware_mode_report() -> OutputReport<WRITE_LEN> {
    OutputReport::from_array(packed_command(CMD_HARDWARE_MODE, []))
}

#[must_use]
pub const fn firmware_query_report() -> OutputReport<WRITE_LEN> {
    OutputReport::from_array(packed_command(CMD_GET_FIRMWARE, []))
}

/// Native `Read()`: close, open, read, close. The read waits for `data_type[0]` at byte 4.
///
/// # Errors
///
/// Returns [`ReportError::PayloadTooLong`] when an endpoint byte string overflows the report.
pub fn read_sequence_reports(endpoint: &[u8]) -> Result<[OutputReport<WRITE_LEN>; 4], ReportError> {
    Ok([
        command_report(&CMD_CLOSE_ENDPOINT, endpoint)?,
        command_report(&CMD_OPEN_ENDPOINT, endpoint)?,
        command_report(&CMD_READ, &[])?,
        command_report(&CMD_CLOSE_ENDPOINT, endpoint)?,
    ])
}

/// Native `Write()`: default uses `0x0D 0x01` / `0x06 0x01`; color chunks at 508 bytes.
///
/// # Errors
///
/// Returns [`ReportError::PayloadTooLong`] when the packed buffer cannot fit a report.
pub fn write_reports(
    endpoint: &[u8],
    data_type: &[u8],
    data: &[u8],
    endpoint_type: EndpointType,
) -> Result<Vec<OutputReport<WRITE_LEN>>, ReportError> {
    match endpoint_type {
        EndpointType::Default => {
            let payload = write_payload(data_type, data);
            Ok(vec![
                command_report(&CMD_CLOSE_ENDPOINT, endpoint)?,
                command_report(&CMD_OPEN_ENDPOINT, endpoint)?,
                command_report(&CMD_WRITE, &payload)?,
                command_report(&CMD_CLOSE_ENDPOINT, endpoint)?,
            ])
        }
        EndpointType::Color => color_endpoint_reports(endpoint, data_type, data),
    }
}

/// Native default (non-color) `Write()` sequence.
///
/// # Errors
///
/// Returns [`ReportError::PayloadTooLong`] when the packed buffer cannot fit a report.
pub fn default_write_reports(
    endpoint: &[u8],
    data_type: &[u8],
    data: &[u8],
) -> Result<Vec<OutputReport<WRITE_LEN>>, ReportError> {
    write_reports(endpoint, data_type, data, EndpointType::Default)
}

/// Direct-mode color reports. Rejects a non-zero mode or the wrong LED count before packing.
///
/// # Errors
///
/// Returns [`ReportError::Mode`], [`ReportError::ColorCount`], or a payload overflow.
pub fn direct_color_reports(
    mode: u32,
    colors: &[Rgb8],
    led_count: usize,
) -> Result<Vec<OutputReport<WRITE_LEN>>, ReportError> {
    if mode != MODE_DIRECT {
        return Err(ReportError::Mode(mode));
    }
    if colors.len() != led_count {
        return Err(ReportError::ColorCount {
            expected: led_count,
            actual: colors.len(),
        });
    }
    color_write_reports(colors)
}

/// Firmware string `v{major}.{minor}.{patch}` from read bytes 4, 5, and little-endian 6..8.
///
/// # Errors
///
/// Returns [`ReportError::FirmwareReplyTooShort`] when fewer than 8 bytes are present.
pub fn parse_firmware(reply: &[u8]) -> Result<String, ReportError> {
    if reply.len() < 8 {
        return Err(ReportError::FirmwareReplyTooShort(reply.len()));
    }
    let major = u16::from(reply[4]);
    let minor = u16::from(reply[5]);
    let patch = u16::from(reply[6]) | (u16::from(reply[7]) << 8);
    Ok(format!("v{major}.{minor}.{patch}"))
}

/// Parses `GetControllerDevices` from a 512-byte read buffer.
///
/// # Errors
///
/// Returns a short or truncated list error. Unknown, internal, and zero-LED devices are skipped.
pub fn parse_device_list(reply: &[u8]) -> Result<ParsedDevices, ReportError> {
    if reply.len() < 7 {
        return Err(ReportError::DeviceListTooShort(reply.len()));
    }
    let channel_count = usize::from(reply[6]);
    let index = &reply[7..];
    let mut pos: usize = 0;
    let mut parsed = ParsedDevices::default();
    for _ in 0..channel_count {
        let metadata_end = pos.checked_add(8).ok_or(ReportError::DeviceListTruncated)?;
        if metadata_end > index.len() {
            return Err(ReportError::DeviceListTruncated);
        }
        let metadata = &index[pos..metadata_end];
        let id_len = usize::from(metadata[7]);
        if id_len == 0 {
            pos = metadata_end;
            continue;
        }
        let record_end = metadata_end
            .checked_add(id_len)
            .ok_or(ReportError::DeviceListTruncated)?;
        if record_end > index.len() {
            return Err(ReportError::DeviceListTruncated);
        }
        let device_type = metadata[2];
        let model = metadata[3];
        let endpoint_id = bytes_as_native_string(&index[metadata_end..record_end]);
        pos = record_end;
        let Some(device) = find_device(device_type, model) else {
            continue;
        };
        if device.internal || device.led_channels == 0 {
            continue;
        }
        parsed.serial.push_str("\r\n");
        parsed.serial.push_str(&endpoint_id);
        parsed.endpoints.push(DiscoveredEndpoint {
            device,
            endpoint_id,
        });
    }
    Ok(parsed)
}

#[must_use]
pub fn zone_layout(endpoints: &[KnownDevice]) -> ZoneLayout {
    let mut layout = ZoneLayout::default();
    for endpoint in endpoints {
        if endpoint.device_type == DEVICE_TYPE_LCD {
            continue;
        }
        layout.zone_names.push(endpoint.display_name.to_owned());
        if matches!(
            endpoint.device_type,
            DEVICE_TYPE_H_SERIES | DEVICE_TYPE_TITAN
        ) {
            for lcd in endpoints
                .iter()
                .filter(|candidate| candidate.device_type == DEVICE_TYPE_LCD)
            {
                push_zone(&mut layout, lcd);
            }
        }
        push_leds(&mut layout, endpoint.led_channels);
    }
    layout
}

#[must_use]
pub fn description() -> ControllerDescription {
    description_with_layout(DETECTOR_NAME, &ZoneLayout::default())
}

#[must_use]
pub fn description_for_endpoints(endpoints: &[KnownDevice]) -> ControllerDescription {
    description_with_layout(DETECTOR_NAME, &zone_layout(endpoints))
}

/// Sends firmware query, software mode, then the get-devices read sequence.
///
/// # Errors
///
/// Returns a transport, short-write, or parse error.
pub fn initialize<W>(io: &mut W) -> Result<HubState, Error<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>
        + TimedInputReader<READ_LEN, Error = <W as OutputWriter<WRITE_LEN>>::Error>,
{
    let firmware_reply = send_command(io, &CMD_GET_FIRMWARE, &[], &[])?;
    let firmware = parse_firmware(&firmware_reply)?;
    send_command(io, &CMD_SOFTWARE_MODE, &[], &[])?;
    let device_reply = read_endpoint(io, &MODE_GET_DEVICES, &DATA_TYPE_GET_DEVICES)?;
    let parsed = parse_device_list(&device_reply)?;
    Ok(HubState {
        firmware,
        endpoints: parsed.endpoints,
        serial: parsed.serial,
    })
}

/// Native destructor path: `CMD_HARDWARE_MODE`.
///
/// # Errors
///
/// Returns a transport or short-write error.
pub fn release_hardware_mode<W>(
    io: &mut W,
) -> Result<(), Error<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>
        + TimedInputReader<READ_LEN, Error = <W as OutputWriter<WRITE_LEN>>::Error>,
{
    send_command(io, &CMD_HARDWARE_MODE, &[], &[])?;
    Ok(())
}

/// Validates mode and LED count, then writes the color endpoint sequence.
///
/// # Errors
///
/// Returns [`ReportError`] before any HID write, or a transport/short-write error afterwards.
pub fn apply_direct<W>(
    io: &mut W,
    endpoints: &[KnownDevice],
    mode: u32,
    colors: &[Rgb8],
) -> Result<(), Error<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>
        + TimedInputReader<READ_LEN, Error = <W as OutputWriter<WRITE_LEN>>::Error>,
{
    let reports = direct_color_reports(mode, colors, zone_layout(endpoints).led_count())?;
    for report in reports {
        send_prepared(io, &report, &[])?;
    }
    Ok(())
}

/// `hid_write` of 513 bytes followed by `hid_read_timeout` of 512 bytes / 1000 ms.
///
/// When `wait_for_data_type` is exactly two bytes, native retries while `read[4]`
/// is not `wait_for_data_type[0]`, up to five extra reads. The second data-type
/// byte is not compared.
///
/// # Errors
///
/// Returns payload, transport, or short-write errors.
pub fn send_command<W>(
    io: &mut W,
    command: &[u8],
    data: &[u8],
    wait_for_data_type: &[u8],
) -> Result<[u8; READ_LEN], Error<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>
        + TimedInputReader<READ_LEN, Error = <W as OutputWriter<WRITE_LEN>>::Error>,
{
    let report = command_report(command, data)?;
    send_prepared(io, &report, wait_for_data_type)
}

/// Native `Read()` over an already-open transport.
///
/// # Errors
///
/// Returns payload, transport, or short-write errors.
pub fn read_endpoint<W>(
    io: &mut W,
    endpoint: &[u8],
    data_type: &[u8],
) -> Result<[u8; READ_LEN], Error<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>
        + TimedInputReader<READ_LEN, Error = <W as OutputWriter<WRITE_LEN>>::Error>,
{
    send_command(io, &CMD_CLOSE_ENDPOINT, endpoint, &[])?;
    send_command(io, &CMD_OPEN_ENDPOINT, endpoint, &[])?;
    let reply = send_command(io, &CMD_READ, &[], data_type)?;
    send_command(io, &CMD_CLOSE_ENDPOINT, endpoint, &[])?;
    Ok(reply)
}

fn color_write_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<WRITE_LEN>>, ReportError> {
    write_reports(
        &MODE_SET_COLOR,
        &DATA_TYPE_SET_COLOR,
        &pack_rgb(colors),
        EndpointType::Color,
    )
}

fn color_endpoint_reports(
    endpoint: &[u8],
    data_type: &[u8],
    data: &[u8],
) -> Result<Vec<OutputReport<WRITE_LEN>>, ReportError> {
    let payload = write_payload(data_type, data);
    let mut reports = vec![
        command_report(&CMD_CLOSE_ENDPOINT, endpoint)?,
        command_report(&CMD_OPEN_COLOR_ENDPOINT, endpoint)?,
    ];
    for (index, chunk) in payload.chunks(MAX_BUFFER_PER_REQUEST).enumerate() {
        let command = if index == 0 {
            CMD_WRITE_COLOR.as_slice()
        } else {
            CMD_WRITE_COLOR_NEXT.as_slice()
        };
        reports.push(command_report(command, chunk)?);
    }
    reports.push(command_report(&CMD_CLOSE_ENDPOINT, endpoint)?);
    Ok(reports)
}

fn write_payload(data_type: &[u8], data: &[u8]) -> Vec<u8> {
    let mut buf = vec![0_u8; WRITE_HEADER_SIZE + data_type.len() + data.len()];
    let len_bytes = native_u16_le(data.len().saturating_add(2));
    buf[0] = len_bytes[0];
    buf[1] = len_bytes[1];
    let type_at = WRITE_HEADER_SIZE;
    buf[type_at..type_at + data_type.len()].copy_from_slice(data_type);
    buf[type_at + data_type.len()..].copy_from_slice(data);
    buf
}

fn pack_rgb(colors: &[Rgb8]) -> Vec<u8> {
    let mut packed = Vec::with_capacity(colors.len().saturating_mul(3));
    for color in colors {
        packed.push(color.r);
        packed.push(color.g);
        packed.push(color.b);
    }
    packed
}

fn native_u16_le(value: usize) -> [u8; 2] {
    [
        u8::try_from(value & 0xFF).unwrap_or(0),
        u8::try_from((value >> 8) & 0xFF).unwrap_or(0),
    ]
}

const fn packed_command<const C: usize, const D: usize>(
    command: [u8; C],
    data: [u8; D],
) -> [u8; WRITE_LEN] {
    let mut bytes = [0_u8; WRITE_LEN];
    bytes[COMMAND_SLOT] = COMMAND_BYTE;
    let mut index = 0;
    while index < C {
        bytes[3 + index] = command[index];
        index += 1;
    }
    let mut data_index = 0;
    while data_index < D {
        bytes[3 + C + data_index] = data[data_index];
        data_index += 1;
    }
    bytes
}

fn send_prepared<W>(
    io: &mut W,
    report: &OutputReport<WRITE_LEN>,
    wait_for_data_type: &[u8],
) -> Result<[u8; READ_LEN], Error<<W as OutputWriter<WRITE_LEN>>::Error>>
where
    W: OutputWriter<WRITE_LEN>
        + TimedInputReader<READ_LEN, Error = <W as OutputWriter<WRITE_LEN>>::Error>,
{
    let actual = io.write_output(report).map_err(Error::Transport)?;
    if actual != WRITE_LEN {
        return Err(Error::ShortWrite {
            expected: WRITE_LEN,
            actual,
        });
    }
    let mut read_buf = [0_u8; READ_LEN];
    io.read_input_timeout(&mut read_buf, READ_TIMEOUT_MS)
        .map_err(Error::Transport)?;
    if wait_for_data_type.len() != 2 {
        return Ok(read_buf);
    }
    let mut tries = 0;
    while read_buf[4] != wait_for_data_type[0] && tries < WAIT_DATA_TYPE_TRIES {
        read_buf = [0_u8; READ_LEN];
        io.read_input_timeout(&mut read_buf, READ_TIMEOUT_MS)
            .map_err(Error::Transport)?;
        tries += 1;
    }
    Ok(read_buf)
}

fn bytes_as_native_string(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

fn push_zone(layout: &mut ZoneLayout, device: &KnownDevice) {
    layout.zone_names.push(device.display_name.to_owned());
    push_leds(layout, device.led_channels);
}

fn push_leds(layout: &mut ZoneLayout, led_channels: u8) {
    for led in 1..=led_channels {
        layout.led_names.push(format!("LED {led}"));
    }
}

fn description_with_layout(name: &str, layout: &ZoneLayout) -> ControllerDescription {
    ControllerDescription {
        name: name.to_owned(),
        vendor: VENDOR.to_owned(),
        description: DEVICE_DESCRIPTION.to_owned(),
        device_type: DeviceType::Cooler,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: MODE_DIRECT,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: layout.zone_names.clone(),
        led_names: layout.led_names.clone(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct Fake {
        writes: Vec<[u8; WRITE_LEN]>,
        reads: Vec<[u8; READ_LEN]>,
        write_len: Option<usize>,
    }

    impl OutputWriter<WRITE_LEN> for Fake {
        type Error = std::io::Error;

        fn write_output(&mut self, report: &OutputReport<WRITE_LEN>) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(self.write_len.unwrap_or(WRITE_LEN))
        }
    }

    impl TimedInputReader<READ_LEN> for Fake {
        type Error = std::io::Error;

        fn read_input_timeout(
            &mut self,
            report: &mut [u8; READ_LEN],
            timeout_ms: i32,
        ) -> Result<usize, Self::Error> {
            assert_eq!(timeout_ms, READ_TIMEOUT_MS);
            if self.reads.is_empty() {
                report.fill(0);
                return Ok(0);
            }
            *report = self.reads.remove(0);
            Ok(READ_LEN)
        }
    }

    fn padded(prefix: &[u8]) -> [u8; WRITE_LEN] {
        let mut bytes = [0_u8; WRITE_LEN];
        bytes[..prefix.len()].copy_from_slice(prefix);
        bytes
    }

    fn endpoint(interface: i32, usage_page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"icue-link-test"[..]),
            VENDOR_ID,
            PRODUCT_ID,
            interface,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    fn qx() -> KnownDevice {
        find_device(0x01, 0x00).expect("QX RGB")
    }

    fn h100i() -> KnownDevice {
        find_device(0x07, 0x00).expect("H100i")
    }

    fn lcd() -> KnownDevice {
        find_device(0x06, 0x00).expect("pump LCD")
    }

    fn titan() -> KnownDevice {
        find_device(0x11, 0x00).expect("TITAN 240")
    }

    #[test]
    fn matcher_follows_native_vid_pid_interface_and_usage() {
        assert_eq!(matcher(), MATCH);
        assert_eq!(EXACT_MATCH.vendor_id, VENDOR_ID);
        assert_eq!(EXACT_MATCH.product_id, PRODUCT_ID);
        assert_eq!(EXACT_MATCH.interface_number, 0);
        assert_eq!(EXACT_MATCH.usage_page, 0xFF42);
        assert_eq!(EXACT_MATCH.usage, 0x01);
        assert!(EXACT_MATCH.matches(&endpoint(0, 0xFF42, 0x01)));
        assert!(matches(&endpoint(0, 0xFF42, 0x01)));
        assert!(!matches(&endpoint(1, 0xFF42, 0x01)));
        assert!(!matches(&endpoint(0, 0xFF00, 0x01)));
        assert!(!matches(&endpoint(0, 0xFF42, 0x00)));
        let wrong_pid = HidEndpointInfo::new(
            Arc::from(&b"wrong-pid"[..]),
            VENDOR_ID,
            0x0C09,
            0,
            USAGE_PAGE,
            USAGE,
            None,
            None,
            None,
        );
        assert!(!matches(&wrong_pid));
    }

    #[test]
    fn command_report_matches_native_layout() {
        let report = command_report(&[0x02, 0x13], &[]).unwrap();
        assert_eq!(report.as_bytes(), &padded(&[0x00, 0x00, 0x01, 0x02, 0x13]));
        let software = software_mode_report();
        assert_eq!(
            software.as_bytes(),
            &padded(&[0x00, 0x00, 0x01, 0x01, 0x03, 0x00, 0x02])
        );
        let hardware = hardware_mode_report();
        assert_eq!(
            hardware.as_bytes(),
            &padded(&[0x00, 0x00, 0x01, 0x01, 0x03, 0x00, 0x01])
        );
        assert_eq!(
            firmware_query_report().as_bytes(),
            &padded(&[0x00, 0x00, 0x01, 0x02, 0x13])
        );
    }

    #[test]
    fn close_open_read_sequence_uses_native_bytes() {
        let reports = read_sequence_reports(&MODE_GET_DEVICES).unwrap();
        assert_eq!(
            reports[0].as_bytes(),
            &padded(&[0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x36])
        );
        assert_eq!(
            reports[1].as_bytes(),
            &padded(&[0x00, 0x00, 0x01, 0x0D, 0x01, 0x36])
        );
        assert_eq!(
            reports[2].as_bytes(),
            &padded(&[0x00, 0x00, 0x01, 0x08, 0x01])
        );
        assert_eq!(reports[3].as_bytes(), reports[0].as_bytes());
    }

    #[test]
    fn one_led_color_write_matches_native_bytes() {
        let reports = direct_color_reports(MODE_DIRECT, &[Rgb8::new(0x11, 0x22, 0x33)], 1).unwrap();
        assert_eq!(reports.len(), 4);
        assert_eq!(
            reports[0].as_bytes(),
            &padded(&[0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x22])
        );
        assert_eq!(
            reports[1].as_bytes(),
            &padded(&[0x00, 0x00, 0x01, 0x0D, 0x00, 0x22])
        );
        assert_eq!(
            reports[2].as_bytes(),
            &padded(&[
                0x00, 0x00, 0x01, 0x06, 0x00, 0x05, 0x00, 0x00, 0x00, 0x12, 0x00, 0x11, 0x22, 0x33
            ])
        );
        assert_eq!(reports[3].as_bytes(), reports[0].as_bytes());
    }

    #[test]
    fn color_payload_chunks_at_508_and_uses_write_next() {
        let colors = vec![Rgb8::new(1, 2, 3); 168];
        let reports = direct_color_reports(MODE_DIRECT, &colors, 168).unwrap();
        assert_eq!(reports.len(), 5);
        let first = reports[2].as_bytes();
        assert_eq!(&first[..5], &[0x00, 0x00, 0x01, 0x06, 0x00]);
        assert_eq!(&first[5..11], &[0xFA, 0x01, 0x00, 0x00, 0x12, 0x00]);
        assert_eq!(&first[11..14], &[1, 2, 3]);
        assert_eq!(first[WRITE_LEN - 1], 1);
        let next = reports[3].as_bytes();
        assert_eq!(&next[..5], &[0x00, 0x00, 0x01, 0x07, 0x00]);
        assert_eq!(&next[5..7], &[2, 3]);
        assert!(next[7..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn empty_color_write_still_sends_header_payload() {
        let reports = direct_color_reports(MODE_DIRECT, &[], 0).unwrap();
        assert_eq!(
            reports[2].as_bytes(),
            &padded(&[
                0x00, 0x00, 0x01, 0x06, 0x00, 0x02, 0x00, 0x00, 0x00, 0x12, 0x00
            ])
        );
    }

    #[test]
    fn default_write_uses_open_and_write_not_color() {
        let reports =
            default_write_reports(&MODE_SET_SPEED, &DATA_TYPE_SET_SPEED, &[0xAA]).unwrap();
        assert_eq!(
            reports[1].as_bytes(),
            &padded(&[0x00, 0x00, 0x01, 0x0D, 0x01, 0x18])
        );
        assert_eq!(
            reports[2].as_bytes(),
            &padded(&[
                0x00, 0x00, 0x01, 0x06, 0x01, 0x03, 0x00, 0x00, 0x00, 0x07, 0x00, 0xAA
            ])
        );
    }

    #[test]
    fn wrong_color_count_and_invalid_mode_fail_before_write() {
        let mut fake = Fake::default();
        let error = apply_direct(&mut fake, &[qx()], 1, &[Rgb8::BLACK; 34]).unwrap_err();
        assert!(matches!(error, Error::Report(ReportError::Mode(1))));
        assert_eq!(fake.writes.len(), 0);

        let error = apply_direct(&mut fake, &[qx()], MODE_DIRECT, &[Rgb8::BLACK]).unwrap_err();
        assert!(matches!(
            error,
            Error::Report(ReportError::ColorCount {
                expected: 34,
                actual: 1
            })
        ));
        assert_eq!(fake.writes.len(), 0);
        assert!(direct_color_reports(MODE_DIRECT, &[Rgb8::BLACK; 2], 1).is_err());
    }

    #[test]
    fn apply_direct_writes_color_sequence() {
        let mut fake = Fake::default();
        apply_direct(&mut fake, &[qx()], MODE_DIRECT, &[Rgb8::new(9, 8, 7); 34]).unwrap();
        assert_eq!(fake.writes.len(), 4);
        assert_eq!(fake.writes[1][3], 0x0D);
        assert_eq!(fake.writes[1][4], 0x00);
        assert_eq!(fake.writes[2][3], 0x06);
        assert_eq!(fake.writes[2][4], 0x00);
        assert_eq!(&fake.writes[2][11..14], &[9, 8, 7]);
    }

    #[test]
    fn firmware_string_uses_native_offsets() {
        let mut reply = [0_u8; READ_LEN];
        reply[4] = 1;
        reply[5] = 2;
        reply[6] = 0x34;
        reply[7] = 0x12;
        assert_eq!(parse_firmware(&reply).unwrap(), "v1.2.4660");
        assert!(parse_firmware(&[0; 7]).is_err());
    }

    #[test]
    fn device_table_and_lookup_match_native() {
        const NATIVE: [(u8, u8, &str, u8, bool); 30] = [
            (0x05, 0x02, "iCUE LINK 5000T RGB", 160, false),
            (0x05, 0x01, "iCUE LINK 9000D RGB AIRFLOW", 22, false),
            (0x05, 0x00, "iCUE LINK ADAPTER", 0, false),
            (0x06, 0x00, "iCUE LINK COOLER PUMP LCD", 24, false),
            (0x11, 0x00, "iCUE LINK TITAN 240", 20, false),
            (0x11, 0x04, "iCUE LINK TITAN 240", 20, false),
            (0x07, 0x00, "iCUE LINK H100i RGB", 20, false),
            (0x07, 0x04, "iCUE LINK H100i RGB", 20, false),
            (0x11, 0x01, "iCUE LINK TITAN 280", 20, false),
            (0x07, 0x01, "iCUE LINK H115i RGB", 20, false),
            (0x11, 0x02, "iCUE LINK TITAN 360", 20, false),
            (0x11, 0x05, "iCUE LINK TITAN 360", 20, false),
            (0x07, 0x02, "iCUE LINK H150i RGB", 20, false),
            (0x07, 0x05, "iCUE LINK H150i RGB", 20, false),
            (0x11, 0x03, "iCUE LINK TITAN 420", 20, false),
            (0x07, 0x03, "iCUE LINK H170i RGB", 20, false),
            (0x10, 0x00, "VRM COOLER MODULE", 0, false),
            (0x02, 0x00, "iCUE LINK LX RGB", 18, false),
            (0x14, 0x00, "ORIGIN OA", 0, false),
            (0x01, 0x00, "iCUE LINK QX RGB", 34, false),
            (0x13, 0x00, "iCUE LINK RX", 0, false),
            (0x04, 0x00, "iCUE LINK RX MAX", 0, false),
            (0x0F, 0x00, "iCUE LINK RX RGB", 8, false),
            (0x03, 0x00, "iCUE LINK RX RGB MAX", 8, false),
            (0x09, 0x00, "iCUE LINK XC7 ELITE", 24, false),
            (0x0C, 0x00, "iCUE LINK XD5 ELITE", 22, false),
            (0x0E, 0x00, "iCUE LINK XD5 ELITE LCD", 22, true),
            (0x19, 0x00, "iCUE LINK XD6 ELITE", 22, false),
            (0x0A, 0x00, "iCUE LINK XG3 HYBRID", 0, false),
            (0x0D, 0x00, "iCUE LINK XG7 RGB", 16, false),
        ];
        assert_eq!(KNOWN_DEVICES.len(), NATIVE.len());
        for (device, (device_type, model, name, leds, internal)) in KNOWN_DEVICES.iter().zip(NATIVE)
        {
            assert_eq!(device.device_type, device_type);
            assert_eq!(device.model, model);
            assert_eq!(device.display_name, name);
            assert_eq!(device.led_channels, leds);
            assert_eq!(device.internal, internal);
            assert_eq!(find_device(device_type, model), Some(*device));
        }
        assert!(find_device(0xFF, 0x00).is_none());
    }

    #[test]
    fn parse_devices_skips_unknown_internal_zero_led_and_empty_id() {
        let mut reply = [0_u8; READ_LEN];
        reply[6] = 5;
        let mut pos = 7;
        // empty id
        reply[pos + 7] = 0;
        pos += 8;
        // unknown type
        reply[pos + 2] = 0xFF;
        reply[pos + 3] = 0x01;
        reply[pos + 7] = 2;
        reply[pos + 8] = b'U';
        reply[pos + 9] = b'1';
        pos += 10;
        // adapter, 0 LEDs
        reply[pos + 2] = 0x05;
        reply[pos + 3] = 0x00;
        reply[pos + 7] = 1;
        reply[pos + 8] = b'A';
        pos += 9;
        // internal XD5 ELITE LCD
        reply[pos + 2] = 0x0E;
        reply[pos + 3] = 0x00;
        reply[pos + 7] = 1;
        reply[pos + 8] = b'I';
        pos += 9;
        // QX RGB kept
        reply[pos + 2] = 0x01;
        reply[pos + 3] = 0x00;
        reply[pos + 7] = 4;
        reply[pos + 8..pos + 12].copy_from_slice(b"QX01");

        let parsed = parse_device_list(&reply).unwrap();
        assert_eq!(parsed.endpoints.len(), 1);
        assert_eq!(parsed.endpoints[0].device, qx());
        assert_eq!(parsed.endpoints[0].endpoint_id, "QX01");
        assert_eq!(parsed.serial, "\r\nQX01");
    }

    #[test]
    fn aio_zone_setup_inserts_lcd_after_pump_and_lcd_leds_first() {
        let layout = zone_layout(&[h100i(), lcd()]);
        assert_eq!(
            layout.zone_names,
            ["iCUE LINK H100i RGB", "iCUE LINK COOLER PUMP LCD"]
        );
        assert_eq!(layout.led_names[0], "LED 1");
        assert_eq!(layout.led_names.len(), 44);
        assert_eq!(layout.led_names[23], "LED 24");
        assert_eq!(layout.led_names[24], "LED 1");
        let titan_layout = zone_layout(&[titan(), lcd()]);
        assert_eq!(titan_layout.zone_names[0], "iCUE LINK TITAN 240");
        assert_eq!(titan_layout.led_count(), 44);
        let lcd_only = zone_layout(&[lcd()]);
        assert_eq!(lcd_only.zone_names.len(), 0);
        assert_eq!(zone_layout(&[qx()]).led_count(), 34);
        let two_aios = zone_layout(&[h100i(), titan(), lcd()]);
        assert_eq!(
            two_aios.zone_names,
            [
                "iCUE LINK H100i RGB",
                "iCUE LINK COOLER PUMP LCD",
                "iCUE LINK TITAN 240",
                "iCUE LINK COOLER PUMP LCD"
            ]
        );
        assert_eq!(two_aios.led_count(), 88);
    }

    #[test]
    fn description_is_direct_cooler() {
        let hub = description();
        assert_eq!(hub.name, DETECTOR_NAME);
        assert_eq!(hub.vendor, VENDOR);
        assert_eq!(hub.description, DEVICE_DESCRIPTION);
        assert_eq!(hub.device_type, DeviceType::Cooler);
        assert_eq!(hub.modes.len(), 1);
        assert_eq!(hub.modes[0].name, "Direct");
        assert_eq!(hub.modes[0].value, 0);
        assert_eq!(hub.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(hub.zone_names.len(), 0);
        let with_qx = description_for_endpoints(&[qx()]);
        assert_eq!(with_qx.zone_names, ["iCUE LINK QX RGB"]);
        assert_eq!(with_qx.led_names.len(), 34);
        assert_eq!(location_string("/dev/hidraw0"), "HID: /dev/hidraw0");
        assert!(keepalive_due(Duration::from_secs(6)));
        assert!(!keepalive_due(Duration::from_secs(5)));
    }

    #[test]
    fn initialize_sends_firmware_software_mode_and_device_read() {
        let mut firmware = [0_u8; READ_LEN];
        firmware[4] = 2;
        firmware[5] = 3;
        firmware[6] = 4;
        let mut devices = [0_u8; READ_LEN];
        devices[4] = 0x21;
        devices[6] = 1;
        devices[9] = 0x01;
        devices[10] = 0x00;
        devices[14] = 3;
        devices[15..18].copy_from_slice(b"fan");
        let mut fake = Fake {
            reads: vec![
                firmware,
                [0; READ_LEN],
                [0; READ_LEN],
                [0; READ_LEN],
                devices,
                [0; READ_LEN],
            ],
            ..Fake::default()
        };
        let state = initialize(&mut fake).unwrap();
        assert_eq!(state.firmware, "v2.3.4");
        assert_eq!(state.devices(), [qx()]);
        assert_eq!(state.serial, "\r\nfan");
        assert_eq!(&fake.writes[0][..5], &[0x00, 0x00, 0x01, 0x02, 0x13]);
        assert_eq!(
            &fake.writes[1][..7],
            &[0x00, 0x00, 0x01, 0x01, 0x03, 0x00, 0x02]
        );
        assert_eq!(
            &fake.writes[2][..7],
            &[0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x36]
        );
        assert_eq!(&fake.writes[4][..5], &[0x00, 0x00, 0x01, 0x08, 0x01]);
        release_hardware_mode(&mut fake).unwrap();
        assert_eq!(
            fake.writes.last().unwrap()[..7],
            [0x00, 0x00, 0x01, 0x01, 0x03, 0x00, 0x01]
        );
    }

    #[test]
    fn wait_for_data_type_retries_byte_four_only() {
        let mut mismatch = [0_u8; READ_LEN];
        mismatch[4] = 0x00;
        let mut match_wrong_second = [0_u8; READ_LEN];
        match_wrong_second[4] = 0x21;
        match_wrong_second[5] = 0xFF;
        let mut fake = Fake {
            reads: vec![mismatch, match_wrong_second],
            ..Fake::default()
        };
        let reply = send_command(&mut fake, &CMD_READ, &[], &DATA_TYPE_GET_DEVICES).unwrap();
        assert_eq!(reply[4], 0x21);
        assert_eq!(reply[5], 0xFF);
        assert_eq!(fake.writes.len(), 1);
    }

    #[test]
    fn wait_for_data_type_stops_after_five_extra_reads() {
        let mut mismatch = [0_u8; READ_LEN];
        mismatch[4] = 0x00;
        let leftover = {
            let mut reply = [0_u8; READ_LEN];
            reply[4] = 0x21;
            reply
        };
        let mut fake = Fake {
            reads: vec![mismatch; 6],
            ..Fake::default()
        };
        fake.reads.push(leftover);
        let reply = send_command(&mut fake, &CMD_READ, &[], &DATA_TYPE_GET_DEVICES).unwrap();
        assert_eq!(reply[4], 0x00);
        assert_eq!(fake.reads.len(), 1);
        assert_eq!(fake.reads[0][4], 0x21);
    }

    #[test]
    fn wait_skipped_when_data_type_is_not_two_bytes() {
        let mut mismatch = [0_u8; READ_LEN];
        mismatch[4] = 0x00;
        let mut later = [0_u8; READ_LEN];
        later[4] = 0x21;
        let mut fake = Fake {
            reads: vec![mismatch, later],
            ..Fake::default()
        };
        let reply = send_command(&mut fake, &CMD_GET_DEVICE_MODE, &[], &[0x21]).unwrap();
        assert_eq!(reply[4], 0x00);
        assert_eq!(fake.reads.len(), 1);
        assert_eq!(
            command_report(&CMD_GET_DEVICE_MODE, &[])
                .unwrap()
                .as_bytes(),
            &padded(&[0x00, 0x00, 0x01, 0x01, 0x08, 0x01])
        );
        assert_eq!(
            command_report(&CMD_GET_FIRMWARE, &MODE_GET_TEMPERATURES)
                .unwrap()
                .as_bytes()[5],
            0x21
        );
        assert_eq!(MODE_GET_SPEEDS, [0x17]);
        assert_eq!(DATA_TYPE_GET_SPEEDS, [0x25, 0x00]);
        assert_eq!(DATA_TYPE_GET_TEMPERATURES, [0x10, 0x00]);
    }

    #[test]
    fn overflow_command_is_rejected() {
        let too_long = [0_u8; WRITE_LEN];
        assert!(matches!(
            command_report(&too_long, &[1]),
            Err(ReportError::PayloadTooLong { .. })
        ));
    }
}
