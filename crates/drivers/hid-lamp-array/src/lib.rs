//! HID `LampArray` (`Lighting And Illumination` usage page `0x59`, usage `0x01`).
//!
//! Native detector is `REGISTER_HID_DETECTOR_PU_ONLY` with any VID/PID/interface.
//! Report IDs are parsed from the HID descriptor. Color updates are 51-byte
//! `LampMultiUpdate` feature reports of up to eight lamps, intensity `255`.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    FeatureReader, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

/// Lighting And Illumination usage page. Native detector `0x59`.
pub const USAGE_PAGE: u16 = 0x59;
/// Native parser stores usage page in `unsigned char`.
const USAGE_PAGE_BYTE: u8 = 0x59;
/// `LampArray` application usage. Native detector `0x01`.
pub const USAGE: u16 = 0x01;
pub const DETECTOR_NAME: &str = "HID LampArray Device";
pub const DEVICE_DESCRIPTION: &str = "HID LampArray Device";

pub const LAMP_MULTI_UPDATE_LAMP_COUNT: usize = 8;
pub const LAMP_UPDATE_FLAG_UPDATE_COMPLETE: u8 = 1;
pub const DIRECT_INTENSITY: u8 = 255;

/// `sizeof(LampArrayAttributes) + 1` in the native GET buffer.
pub const ATTRIBUTES_REPORT_LEN: usize = 23;
/// `sizeof(LampAttributesRequest) + 1`.
pub const ATTRIBUTES_REQUEST_LEN: usize = 3;
/// Native GET buffer for `LampAttributesResponseReport` is 65 bytes.
pub const ATTRIBUTES_RESPONSE_LEN: usize = 65;
/// `sizeof(LampArrayControl) + 1`.
pub const CONTROL_REPORT_LEN: usize = 2;
/// `sizeof(LampMultiUpdate) + 1`.
pub const MULTI_UPDATE_REPORT_LEN: usize = 51;
pub const LAMP_ARRAY_ATTRIBUTES_PAYLOAD_LEN: usize = 22;
pub const LAMP_ATTRIBUTES_PAYLOAD_LEN: usize = 28;

/// Native `HID_KEYBOARD_USAGE_IDS_COUNT`. The name table is shorter; see
/// [`led_name_for_lamp_key`].
pub const HID_KEYBOARD_USAGE_IDS_COUNT: u8 = 0xE9;

pub const KIND_UNDEFINED: u32 = 0x00;
pub const KIND_KEYBOARD: u32 = 0x01;
pub const KIND_MOUSE: u32 = 0x02;
pub const KIND_GAME_CONTROLLER: u32 = 0x03;
pub const KIND_PERIPHERAL: u32 = 0x04;
pub const KIND_SCENE: u32 = 0x05;
pub const KIND_NOTIFICATION: u32 = 0x06;
pub const KIND_CHASSIS: u32 = 0x07;
pub const KIND_WEARABLE: u32 = 0x08;
pub const KIND_FURNITURE: u32 = 0x09;
pub const KIND_ART: u32 = 0x0A;

pub const MODE_DIRECT: u32 = 0;
pub const MODE_AUTONOMOUS: u32 = 1;

const HID_COLLECTION: u8 = 0xA1;
const HID_END_COLLECTION: u8 = 0xC0;
const HID_USAGE_PAGE_CMD: u8 = 0x04;
const HID_USAGE_CMD: u8 = 0x08;
const HID_REPORT_ID_CMD: u8 = 0x84;

const USAGE_LAMP_ARRAY_ATTRIBUTES: u32 = 0x02;
const USAGE_LAMP_ATTRIBUTES_REQUEST: u32 = 0x20;
const USAGE_LAMP_ATTRIBUTES_RESPONSE: u32 = 0x22;
const USAGE_LAMP_MULTI_UPDATE: u32 = 0x50;
const USAGE_LAMP_RANGE_UPDATE: u32 = 0x60;
const USAGE_LAMP_ARRAY_CONTROL: u32 = 0x70;

/// Report IDs discovered from a `LampArray` HID descriptor.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ReportIds {
    pub lamp_array_attributes: u8,
    pub lamp_attributes_request: u8,
    pub lamp_attributes_response: u8,
    pub lamp_multi_update: u8,
    pub lamp_range_update: u8,
    pub lamp_array_control: u8,
}

impl ReportIds {
    /// Native constructor treats any zero ID as a missing report.
    #[must_use]
    pub const fn is_complete(self) -> bool {
        self.lamp_array_attributes != 0
            && self.lamp_attributes_request != 0
            && self.lamp_attributes_response != 0
            && self.lamp_multi_update != 0
            && self.lamp_range_update != 0
            && self.lamp_array_control != 0
    }
}

/// Native constructor: missing report IDs force `LampCount = 0` and skip GET.
#[must_use]
pub const fn effective_lamp_count(ids: ReportIds, attributes: LampArrayAttributes) -> u16 {
    if ids.is_complete() {
        attributes.lamp_count
    } else {
        0
    }
}

/// Native detector keeps the `RGBController` only when `GetLampCount() > 0`.
#[must_use]
pub const fn should_register(lamp_count: u16) -> bool {
    lamp_count > 0
}

/// Packed `LampArrayAttributes` payload after the report ID.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LampArrayAttributes {
    pub lamp_count: u16,
    pub bounding_box_width_in_micrometers: u32,
    pub bounding_box_height_in_micrometers: u32,
    pub bounding_box_depth_in_micrometers: u32,
    pub lamp_array_kind: u32,
    pub min_update_interval_in_milliseconds: u32,
}

impl LampArrayAttributes {
    #[must_use]
    pub fn from_payload(payload: &[u8]) -> Self {
        let mut bytes = [0_u8; LAMP_ARRAY_ATTRIBUTES_PAYLOAD_LEN];
        let copy = payload.len().min(LAMP_ARRAY_ATTRIBUTES_PAYLOAD_LEN);
        bytes[..copy].copy_from_slice(&payload[..copy]);
        Self {
            lamp_count: u16::from_le_bytes([bytes[0], bytes[1]]),
            bounding_box_width_in_micrometers: u32::from_le_bytes([
                bytes[2], bytes[3], bytes[4], bytes[5],
            ]),
            bounding_box_height_in_micrometers: u32::from_le_bytes([
                bytes[6], bytes[7], bytes[8], bytes[9],
            ]),
            bounding_box_depth_in_micrometers: u32::from_le_bytes([
                bytes[10], bytes[11], bytes[12], bytes[13],
            ]),
            lamp_array_kind: u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]),
            min_update_interval_in_milliseconds: u32::from_le_bytes([
                bytes[18], bytes[19], bytes[20], bytes[21],
            ]),
        }
    }
}

/// Packed `LampAttributes` payload after the report ID.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LampAttributes {
    pub lamp_id: u16,
    pub position_x_in_micrometers: u32,
    pub position_y_in_micrometers: u32,
    pub position_z_in_micrometers: u32,
    pub update_latency_in_milliseconds: u32,
    pub lamp_purposes: u32,
    pub red_level_count: u8,
    pub green_level_count: u8,
    pub blue_level_count: u8,
    pub intensity_level_count: u8,
    pub is_programmable: u8,
    pub lamp_key: u8,
}

impl LampAttributes {
    #[must_use]
    pub fn from_payload(payload: &[u8]) -> Self {
        let mut bytes = [0_u8; LAMP_ATTRIBUTES_PAYLOAD_LEN];
        let copy = payload.len().min(LAMP_ATTRIBUTES_PAYLOAD_LEN);
        bytes[..copy].copy_from_slice(&payload[..copy]);
        Self {
            lamp_id: u16::from_le_bytes([bytes[0], bytes[1]]),
            position_x_in_micrometers: u32::from_le_bytes([bytes[2], bytes[3], bytes[4], bytes[5]]),
            position_y_in_micrometers: u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]),
            position_z_in_micrometers: u32::from_le_bytes([
                bytes[10], bytes[11], bytes[12], bytes[13],
            ]),
            update_latency_in_milliseconds: u32::from_le_bytes([
                bytes[14], bytes[15], bytes[16], bytes[17],
            ]),
            lamp_purposes: u32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]),
            red_level_count: bytes[22],
            green_level_count: bytes[23],
            blue_level_count: bytes[24],
            intensity_level_count: bytes[25],
            is_programmable: bytes[26],
            lamp_key: bytes[27],
        }
    }
}

/// Packed `LampArrayColor`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LampArrayColor {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
    pub intensity: u8,
}

impl LampArrayColor {
    #[must_use]
    pub const fn from_rgb(color: Rgb8) -> Self {
        Self {
            red: color.r,
            green: color.g,
            blue: color.b,
            intensity: DIRECT_INTENSITY,
        }
    }
}

/// Native matrix map: unique sorted X/Y micrometers, unused cells `0xFFFFFFFF`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MatrixMap {
    pub width: usize,
    pub height: usize,
    pub map: Vec<u32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    LampCount { actual: usize },
    ColorCount { ids: usize, colors: usize },
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LampCount { actual } => write!(
                f,
                "LampMultiUpdate accepts at most {LAMP_MULTI_UPDATE_LAMP_COUNT} lamps, got {actual}"
            ),
            Self::ColorCount { ids, colors } => {
                write!(
                    f,
                    "LampMultiUpdate lamp id count {ids} != color count {colors}"
                )
            }
        }
    }
}

impl std::error::Error for ReportError {}

#[derive(Debug)]
pub enum WriteError<E> {
    Report(ReportError),
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for WriteError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(f, "{error}"),
            Self::Transport(error) => write!(f, "HID LampArray feature report failed: {error}"),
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

/// Direct apply failed before or during HID feature I/O.
#[derive(Debug)]
pub enum ApplyError<E> {
    IncompleteIds,
    ZeroLamps,
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompleteIds => f.write_str("HID LampArray report IDs are incomplete"),
            Self::ZeroLamps => f.write_str("HID LampArray lamp count is 0"),
            Self::Transport(error) => write!(f, "HID LampArray feature report failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(error) => Some(error),
            Self::IncompleteIds | Self::ZeroLamps => None,
        }
    }
}

/// Native `REGISTER_HID_DETECTOR_PU_ONLY(..., 0x59, 0x01)`: usage page and usage
/// only. VID, PID, and interface are ignored.
#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    endpoint.usage_page == USAGE_PAGE && endpoint.usage == USAGE
}

/// Revalidates the selected endpoint by VID/PID plus usage page/usage. Native
/// detection does not constrain the interface number.
#[must_use]
pub fn matcher(endpoint: &HidEndpointInfo) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: endpoint.vendor_id,
        product_id: endpoint.product_id,
        interface_number: None,
        usage_page: Some(USAGE_PAGE),
        usage: Some(USAGE),
    }
}

/// Parses `LampArray` report IDs from a HID report descriptor the way the native
/// constructor walks `hid_get_report_descriptor`.
#[must_use]
pub fn parse_report_ids(descriptor: &[u8]) -> ReportIds {
    let mut ids = ReportIds::default();
    let mut curr_collection_usage: u32 = 0;
    let mut pos: usize = 0;
    let mut report_id: u8 = 0;
    let mut usage: u32 = 0;
    let mut usage_page: u8 = 0;

    while pos < descriptor.len() {
        let mut data_len = 0_u8;
        let mut key_size = 0_u8;
        get_hid_item_size(descriptor, pos, &mut data_len, &mut key_size);
        let key = descriptor[pos];
        let key_cmd = key & 0xFC;

        match key {
            HID_COLLECTION => {
                curr_collection_usage = usage;
                if usage_page == USAGE_PAGE_BYTE && report_id != 0 {
                    assign_report_id(&mut ids, curr_collection_usage, report_id);
                }
            }
            HID_END_COLLECTION => {
                curr_collection_usage = 0;
                report_id = 0;
            }
            _ => {}
        }

        match key_cmd {
            HID_USAGE_PAGE_CMD => {
                usage_page = trunc_u8(get_hid_report_bytes(descriptor, data_len, pos));
            }
            HID_USAGE_CMD => {
                usage = get_hid_report_bytes(descriptor, data_len, pos);
                if data_len == 4 {
                    let local_usage_page = usage >> 16;
                    usage &= 0x0000_FFFF;
                    if local_usage_page == u32::from(USAGE_PAGE) && report_id != 0 {
                        assign_report_id(&mut ids, usage, report_id);
                    }
                }
            }
            HID_REPORT_ID_CMD => {
                report_id = trunc_u8(get_hid_report_bytes(descriptor, data_len, pos));
                if usage_page == USAGE_PAGE_BYTE && curr_collection_usage != 0 {
                    assign_report_id(&mut ids, curr_collection_usage, report_id);
                }
            }
            _ => {}
        }

        let advance = usize::from(data_len) + usize::from(key_size);
        if advance == 0 {
            break;
        }
        pos = pos.saturating_add(advance);
    }

    ids
}

/// GET `LampArrayAttributesReport`: report ID plus 22 zeroed payload bytes.
#[must_use]
pub fn attributes_query(report_id: u8) -> OutputReport<ATTRIBUTES_REPORT_LEN> {
    let mut bytes = [0_u8; ATTRIBUTES_REPORT_LEN];
    bytes[0] = report_id;
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn parse_lamp_array_attributes(report: &[u8; ATTRIBUTES_REPORT_LEN]) -> LampArrayAttributes {
    LampArrayAttributes::from_payload(&report[1..])
}

/// SET `LampAttributesRequestReport` for one lamp ID.
#[must_use]
pub fn attributes_request(report_id: u8, lamp_id: u16) -> OutputReport<ATTRIBUTES_REQUEST_LEN> {
    let id = lamp_id.to_le_bytes();
    OutputReport::from_array([report_id, id[0], id[1]])
}

#[must_use]
pub fn parse_lamp_attributes(report: &[u8; ATTRIBUTES_RESPONSE_LEN]) -> LampAttributes {
    LampAttributes::from_payload(&report[1..])
}

/// GET `LampAttributesResponseReport` query buffer: report ID plus zeros.
#[must_use]
pub fn attributes_response_query(report_id: u8) -> OutputReport<ATTRIBUTES_RESPONSE_LEN> {
    let mut bytes = [0_u8; ATTRIBUTES_RESPONSE_LEN];
    bytes[0] = report_id;
    OutputReport::from_array(bytes)
}

/// SET `LampArrayControlReport`. Direct uses `0`, Autonomous uses `1`.
#[must_use]
pub fn control_report(report_id: u8, autonomous_mode: u8) -> OutputReport<CONTROL_REPORT_LEN> {
    OutputReport::from_array([report_id, autonomous_mode])
}

/// Native `DeviceUpdateMode`: mode value `0` clears autonomous, any other value
/// sets it.
#[must_use]
pub const fn autonomous_mode_byte(mode_value: u32) -> u8 {
    if mode_value == MODE_DIRECT { 0 } else { 1 }
}

/// SET `LampMultiUpdateReport`. At most eight lamps; unused slots stay zero.
///
/// # Errors
///
/// Returns [`ReportError`] when the ID and color slices differ or exceed eight.
pub fn multi_update_report(
    report_id: u8,
    lamp_update_flags: u8,
    lamp_ids: &[u16],
    colors: &[LampArrayColor],
) -> Result<OutputReport<MULTI_UPDATE_REPORT_LEN>, ReportError> {
    if lamp_ids.len() != colors.len() {
        return Err(ReportError::ColorCount {
            ids: lamp_ids.len(),
            colors: colors.len(),
        });
    }
    if lamp_ids.len() > LAMP_MULTI_UPDATE_LAMP_COUNT {
        return Err(ReportError::LampCount {
            actual: lamp_ids.len(),
        });
    }

    Ok(encode_multi_update(
        report_id,
        lamp_update_flags,
        lamp_ids,
        colors,
    ))
}

/// Native `DeviceUpdateLEDs`: eight sequential color indices per report, last
/// packet sets [`LAMP_UPDATE_FLAG_UPDATE_COMPLETE`]. Lamp IDs are the color
/// indices, not `LampAttributes.lamp_id`.
#[must_use]
pub fn direct_update_reports(
    report_id: u8,
    colors: &[Rgb8],
) -> Vec<OutputReport<MULTI_UPDATE_REPORT_LEN>> {
    let mut reports = Vec::new();
    let mut remaining = colors.len();
    while remaining > 0 {
        let frame = remaining.min(LAMP_MULTI_UPDATE_LAMP_COUNT);
        let start = colors.len() - remaining;
        let mut lamp_ids = [0_u16; LAMP_MULTI_UPDATE_LAMP_COUNT];
        let mut update_colors = [LampArrayColor::default(); LAMP_MULTI_UPDATE_LAMP_COUNT];
        for index in 0..frame {
            lamp_ids[index] = u16::try_from(start + index).unwrap_or(u16::MAX);
            update_colors[index] = LampArrayColor::from_rgb(colors[start + index]);
        }
        remaining -= frame;
        let flags = if remaining == 0 {
            LAMP_UPDATE_FLAG_UPDATE_COMPLETE
        } else {
            0
        };
        reports.push(encode_multi_update(
            report_id,
            flags,
            &lamp_ids[..frame],
            &update_colors[..frame],
        ));
    }
    reports
}

/// Sends one `LampArrayControlReport`.
///
/// # Errors
///
/// Returns the HID feature-report transport error.
pub fn send_control<W: FeatureWriter<CONTROL_REPORT_LEN>>(
    writer: &mut W,
    report_id: u8,
    autonomous_mode: u8,
) -> Result<(), W::Error> {
    send_feature(writer, &control_report(report_id, autonomous_mode))
}

/// Sends one `LampMultiUpdateReport`.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the slices are invalid,
/// or [`WriteError::Transport`] when the HID feature write fails.
pub fn send_multi_update<W: FeatureWriter<MULTI_UPDATE_REPORT_LEN>>(
    writer: &mut W,
    report_id: u8,
    lamp_update_flags: u8,
    lamp_ids: &[u16],
    colors: &[LampArrayColor],
) -> Result<(), WriteError<W::Error>> {
    let report = multi_update_report(report_id, lamp_update_flags, lamp_ids, colors)
        .map_err(WriteError::Report)?;
    send_feature(writer, &report).map_err(WriteError::Transport)
}

/// Sends the native Direct multi-update sequence.
///
/// # Errors
///
/// Stops on the first HID feature-report transport error.
pub fn send_direct<W: FeatureWriter<MULTI_UPDATE_REPORT_LEN>>(
    writer: &mut W,
    report_id: u8,
    colors: &[Rgb8],
) -> Result<(), W::Error> {
    for report in direct_update_reports(report_id, colors) {
        send_feature(writer, &report)?;
    }
    Ok(())
}

/// Native constructor GET of `LampArrayAttributes`, then Direct control plus
/// `DeviceUpdateLEDs` multi-update reports. Skips per-lamp attribute GETs
/// because Direct addressing uses color indices, not `LampId` fields.
///
/// # Errors
///
/// Returns [`ApplyError::IncompleteIds`] when the descriptor is missing a
/// required report, [`ApplyError::ZeroLamps`] when native would not register
/// the controller, or [`ApplyError::Transport`] on the first HID failure.
pub fn apply_direct<W, E>(
    io: &mut W,
    descriptor: &[u8],
    colors: &[Rgb8],
) -> Result<(), ApplyError<E>>
where
    W: FeatureWriter<CONTROL_REPORT_LEN, Error = E>
        + FeatureWriter<MULTI_UPDATE_REPORT_LEN, Error = E>
        + FeatureReader<ATTRIBUTES_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let ids = parse_report_ids(descriptor);
    if !ids.is_complete() {
        return Err(ApplyError::IncompleteIds);
    }
    let mut attributes_report = *attributes_query(ids.lamp_array_attributes).as_bytes();
    FeatureReader::<ATTRIBUTES_REPORT_LEN>::get_feature_report(io, &mut attributes_report)
        .map_err(ApplyError::Transport)?;
    let attributes = parse_lamp_array_attributes(&attributes_report);
    if !should_register(effective_lamp_count(ids, attributes)) {
        return Err(ApplyError::ZeroLamps);
    }
    send_control(
        io,
        ids.lamp_array_control,
        autonomous_mode_byte(MODE_DIRECT),
    )
    .map_err(ApplyError::Transport)?;
    send_direct(io, ids.lamp_multi_update, colors).map_err(ApplyError::Transport)
}

#[must_use]
pub fn device_type_for_kind(kind: u32) -> DeviceType {
    match kind {
        KIND_KEYBOARD => DeviceType::Keyboard,
        KIND_MOUSE => DeviceType::Mouse,
        KIND_GAME_CONTROLLER => DeviceType::Gamepad,
        KIND_PERIPHERAL | KIND_SCENE | KIND_NOTIFICATION | KIND_CHASSIS | KIND_WEARABLE
        | KIND_FURNITURE | KIND_ART => DeviceType::Accessory,
        _ => DeviceType::Unknown,
    }
}

#[must_use]
pub fn zone_name_for_kind(kind: u32) -> &'static str {
    match device_type_for_kind(kind) {
        DeviceType::Motherboard => "Motherboard",
        DeviceType::Dram => "DRAM",
        DeviceType::Gpu => "GPU",
        DeviceType::Cooler => "Cooler",
        DeviceType::LedStrip => "LED Strip",
        DeviceType::Keyboard => "Keyboard",
        DeviceType::Mouse => "Mouse",
        DeviceType::MouseMat => "Mousemat",
        DeviceType::Headset => "Headset",
        DeviceType::HeadsetStand => "Headset Stand",
        DeviceType::Gamepad => "Gamepad",
        DeviceType::Light => "Light",
        DeviceType::Speaker => "Speaker",
        DeviceType::Virtual => "Virtual",
        DeviceType::Storage => "Storage",
        DeviceType::Case => "Case",
        DeviceType::Microphone => "Microphone",
        DeviceType::Accessory => "Accessory",
        DeviceType::Keypad => "Keypad",
        DeviceType::Laptop => "Laptop",
        DeviceType::Monitor => "Monitor",
        DeviceType::Unknown => "Unknown",
    }
}

/// Native `HIDUsageIDsToKeyNames[LampKey]` when `LampKey < 0xE9`.
///
/// The native table has 221 entries and compares against `0xE9`. Indices past
/// the table would be out of bounds in C++; those keys map to unused here.
#[must_use]
pub fn led_name_for_lamp_key(lamp_key: u8) -> &'static str {
    if lamp_key >= HID_KEYBOARD_USAGE_IDS_COUNT {
        return "";
    }
    hid_key_name(lamp_key)
}

#[must_use]
pub fn matrix_map(lamps: &[LampAttributes]) -> MatrixMap {
    let columns: BTreeSet<u32> = lamps
        .iter()
        .map(|lamp| lamp.position_x_in_micrometers)
        .collect();
    let rows: BTreeSet<u32> = lamps
        .iter()
        .map(|lamp| lamp.position_y_in_micrometers)
        .collect();
    let width = columns.len();
    let height = rows.len();
    let mut map = vec![u32::MAX; width.saturating_mul(height)];
    for (lamp_idx, lamp) in lamps.iter().enumerate() {
        let idx = columns
            .iter()
            .position(|value| *value == lamp.position_x_in_micrometers)
            .unwrap_or(0);
        let idy = rows
            .iter()
            .position(|value| *value == lamp.position_y_in_micrometers)
            .unwrap_or(0);
        if let Some(cell) = map.get_mut(idx + idy * width) {
            *cell = u32::try_from(lamp_idx).unwrap_or(u32::MAX);
        }
    }
    MatrixMap { width, height, map }
}

/// Native `RGBController` fields that `ControllerDescription` can carry.
///
/// `name` and `vendor` come from HID product/manufacturer strings. The zone
/// name is `DeviceTypeToString(type)`.
#[must_use]
pub fn description(
    name: &str,
    vendor: &str,
    kind: u32,
    lamps: &[LampAttributes],
) -> ControllerDescription {
    let device_type = device_type_for_kind(kind);
    ControllerDescription {
        name: name.into(),
        vendor: vendor.into(),
        description: DEVICE_DESCRIPTION.into(),
        device_type,
        modes: vec![
            ModeDescription {
                name: "Direct".into(),
                value: MODE_DIRECT,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: None,
            },
            ModeDescription {
                name: "Autonomous".into(),
                value: MODE_AUTONOMOUS,
                color_mode: ModeColorMode::None,
                speed: None,
                brightness: None,
            },
        ],
        zone_names: vec![zone_name_for_kind(kind).into()],
        led_names: lamps
            .iter()
            .map(|lamp| led_name_for_lamp_key(lamp.lamp_key).into())
            .collect(),
        capabilities: ControllerCapabilities::PER_LED_COLOR.union(ControllerCapabilities::EFFECTS),
    }
}

fn assign_report_id(ids: &mut ReportIds, usage: u32, report_id: u8) {
    match usage {
        USAGE_LAMP_ARRAY_ATTRIBUTES => ids.lamp_array_attributes = report_id,
        USAGE_LAMP_ATTRIBUTES_REQUEST => ids.lamp_attributes_request = report_id,
        USAGE_LAMP_ATTRIBUTES_RESPONSE => ids.lamp_attributes_response = report_id,
        USAGE_LAMP_MULTI_UPDATE => ids.lamp_multi_update = report_id,
        USAGE_LAMP_RANGE_UPDATE => ids.lamp_range_update = report_id,
        USAGE_LAMP_ARRAY_CONTROL => ids.lamp_array_control = report_id,
        _ => {}
    }
}

fn get_hid_item_size(report_descriptor: &[u8], pos: usize, data_len: &mut u8, key_size: &mut u8) {
    let Some(&key) = report_descriptor.get(pos) else {
        *data_len = 0;
        *key_size = 0;
        return;
    };

    if key & 0xF0 == 0xF0 {
        if pos + 1 < report_descriptor.len() {
            *data_len = report_descriptor[pos + 1];
            *key_size = 3;
            return;
        }
        *data_len = 0;
        *key_size = 0;
    }

    let size_code = key & 0x3;
    if size_code == 3 {
        *data_len = 4;
        *key_size = 1;
    } else {
        *data_len = size_code;
        *key_size = 1;
    }
}

fn get_hid_report_bytes(rpt: &[u8], num_bytes: u8, cur: usize) -> u32 {
    let num_bytes = usize::from(num_bytes);
    if cur.saturating_add(num_bytes) >= rpt.len() {
        return 0;
    }
    match num_bytes {
        1 => u32::from(rpt[cur + 1]),
        2 => u32::from(rpt[cur + 2]) * 256 + u32::from(rpt[cur + 1]),
        4 => {
            u32::from(rpt[cur + 4]) * 0x0100_0000
                + u32::from(rpt[cur + 3]) * 0x0001_0000
                + u32::from(rpt[cur + 2]) * 0x0000_0100
                + u32::from(rpt[cur + 1])
        }
        _ => 0,
    }
}

fn encode_multi_update(
    report_id: u8,
    lamp_update_flags: u8,
    lamp_ids: &[u16],
    colors: &[LampArrayColor],
) -> OutputReport<MULTI_UPDATE_REPORT_LEN> {
    let mut bytes = [0_u8; MULTI_UPDATE_REPORT_LEN];
    bytes[0] = report_id;
    bytes[1] = u8::try_from(lamp_ids.len()).unwrap_or(0);
    bytes[2] = lamp_update_flags;
    for (index, (lamp_id, color)) in lamp_ids.iter().zip(colors.iter()).enumerate() {
        let id_offset = 3 + index * 2;
        let id = lamp_id.to_le_bytes();
        bytes[id_offset] = id[0];
        bytes[id_offset + 1] = id[1];
        let color_offset = 19 + index * 4;
        bytes[color_offset] = color.red;
        bytes[color_offset + 1] = color.green;
        bytes[color_offset + 2] = color.blue;
        bytes[color_offset + 3] = color.intensity;
    }
    OutputReport::from_array(bytes)
}

#[allow(clippy::cast_possible_truncation)] // Native HID parser stores these in unsigned char.
const fn trunc_u8(value: u32) -> u8 {
    value as u8
}

#[allow(clippy::too_many_lines)]
const fn hid_key_name(id: u8) -> &'static str {
    match id {
        0x04 => "Key: A",
        0x05 => "Key: B",
        0x06 => "Key: C",
        0x07 => "Key: D",
        0x08 => "Key: E",
        0x09 => "Key: F",
        0x0A => "Key: G",
        0x0B => "Key: H",
        0x0C => "Key: I",
        0x0D => "Key: J",
        0x0E => "Key: K",
        0x0F => "Key: L",
        0x10 => "Key: M",
        0x11 => "Key: N",
        0x12 => "Key: O",
        0x13 => "Key: P",
        0x14 => "Key: Q",
        0x15 => "Key: R",
        0x16 => "Key: S",
        0x17 => "Key: T",
        0x18 => "Key: U",
        0x19 => "Key: V",
        0x1A => "Key: W",
        0x1B => "Key: X",
        0x1C => "Key: Y",
        0x1D => "Key: Z",
        0x1E => "Key: 1",
        0x1F => "Key: 2",
        0x20 => "Key: 3",
        0x21 => "Key: 4",
        0x22 => "Key: 5",
        0x23 => "Key: 6",
        0x24 => "Key: 7",
        0x25 => "Key: 8",
        0x26 => "Key: 9",
        0x27 => "Key: 0",
        0x28 => "Key: Enter",
        0x29 => "Key: Escape",
        0x2A => "Key: Backspace",
        0x2B => "Key: Tab",
        0x2C => "Key: Space",
        0x2D => "Key: -",
        0x2E => "Key: =",
        0x2F => "Key: [",
        0x30 => "Key: ]",
        0x31 | 0x64 => "Key: \\",
        0x32 => "Key: #",
        0x33 => "Key: ;",
        0x34 => "Key: '",
        0x35 => "Key: `",
        0x36 | 0x8C => "Key: ,",
        0x37 => "Key: .",
        0x38 => "Key: /",
        0x39 => "Key: Caps Lock",
        0x3A => "Key: F1",
        0x3B => "Key: F2",
        0x3C => "Key: F3",
        0x3D => "Key: F4",
        0x3E => "Key: F5",
        0x3F => "Key: F6",
        0x40 => "Key: F7",
        0x41 => "Key: F8",
        0x42 => "Key: F9",
        0x43 => "Key: F10",
        0x44 => "Key: F11",
        0x45 => "Key: F12",
        0x46 => "Key: Print Screen",
        0x47 => "Key: Scroll Lock",
        0x48 => "Key: Pause/Break",
        0x49 => "Key: Insert",
        0x4A => "Key: Home",
        0x4B => "Key: Page Up",
        0x4C => "Key: Delete",
        0x4D => "Key: End",
        0x4E => "Key: Page Down",
        0x4F => "Key: Right Arrow",
        0x50 => "Key: Left Arrow",
        0x51 => "Key: Down Arrow",
        0x52 => "Key: Up Arrow",
        0x53 => "Key: Num Lock",
        0x54 => "Key: Number Pad /",
        0x55 => "Key: Number Pad *",
        0x56 => "Key: Number Pad -",
        0x57 => "Key: Number Pad +",
        0x58 => "Key: Number Pad Enter",
        0x59 => "Key: Number Pad 1",
        0x5A => "Key: Number Pad 2",
        0x5B => "Key: Number Pad 3",
        0x5C => "Key: Number Pad 4",
        0x5D => "Key: Number Pad 5",
        0x5E => "Key: Number Pad 6",
        0x5F => "Key: Number Pad 7",
        0x60 => "Key: Number Pad 8",
        0x61 => "Key: Number Pad 9",
        0x62 => "Key: Number Pad 0",
        0x63 | 0x85 => "Key: Number Pad .",
        0x66 => "Key: Power",
        0x67 | 0x86 => "Key: Number Pad =",
        0x68 => "Key: F13",
        0x69 => "Key: F14",
        0x6A => "Key: F15",
        0x6B => "Key: F16",
        0x6C => "Key: F17",
        0x6D => "Key: F18",
        0x6E => "Key: F19",
        0x6F => "Key: F20",
        0x70 => "Key: F21",
        0x71 => "Key: F22",
        0x72 => "Key: F23",
        0x73 => "Key: F24",
        0x76 => "Key: Menu",
        0x7F => "Key: Media Mute",
        0x80 => "Key: Media Volume +",
        0x81 => "Key: Media Volume -",
        0x87 => "Key: _",
        0x88 => "Key: かな",
        0x89 => "Key: ¥",
        0x8A => "Key: 変換",
        0x8B => "Key: 無変換",
        0x8D | 0x94 => "Key: 半角/全角",
        0x90 => "Key: 한/영",
        0x91 => "Key: 한자",
        0x92 => "Key: カタカナ",
        0x93 => "Key: ひらがな",
        0xD5 => "Key: Left Control",
        0xD6 => "Key: Left Shift",
        0xD7 => "Key: Left Alt",
        0xD8 => "Key: Left Windows",
        0xD9 => "Key: Right Control",
        0xDA => "Key: Right Shift",
        0xDB => "Key: Right Alt",
        0xDC => "Key: Right Windows",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct Capture<const N: usize> {
        reports: Vec<[u8; N]>,
    }

    impl<const N: usize> FeatureWriter<N> for Capture<N> {
        type Error = Infallible;

        fn send_feature_report(&mut self, report: &OutputReport<N>) -> Result<(), Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }

    fn endpoint(
        vid: u16,
        pid: u16,
        interface: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"lamp-array-test"[..]),
            vid,
            pid,
            interface,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    fn sample_descriptor() -> Vec<u8> {
        vec![
            0x05, 0x59, // Usage Page (0x59)
            0x09, 0x01, // Usage (LampArray)
            0xA1, 0x01, // Collection (Application)
            0x85, 0x01, // Report ID 1
            0x09, 0x02, // Usage (LampArrayAttributesReport)
            0xA1, 0x02, // Collection (Logical)
            0xC0, // End Collection
            0x85, 0x02, // Report ID 2
            0x09, 0x20, // Usage (LampAttributesRequest)
            0xA1, 0x02, 0xC0, //
            0x85, 0x03, // Report ID 3
            0x09, 0x22, // Usage (LampAttributesResponse)
            0xA1, 0x02, 0xC0, //
            0x85, 0x04, // Report ID 4
            0x09, 0x50, // Usage (LampMultiUpdate)
            0xA1, 0x02, 0xC0, //
            0x85, 0x05, // Report ID 5
            0x09, 0x60, // Usage (LampRangeUpdate)
            0xA1, 0x02, 0xC0, //
            0x85, 0x06, // Report ID 6
            0x09, 0x70, // Usage (LampArrayControl)
            0xA1, 0x02, 0xC0, //
            0xC0, // End Collection
        ]
    }

    fn lamp(id: u16, x: u32, y: u32, key: u8) -> LampAttributes {
        LampAttributes {
            lamp_id: id,
            position_x_in_micrometers: x,
            position_y_in_micrometers: y,
            lamp_key: key,
            ..LampAttributes::default()
        }
    }

    #[test]
    fn matcher_is_usage_page_and_usage_only() {
        assert!(matches(&endpoint(0x1234, 0x5678, 0, USAGE_PAGE, USAGE)));
        assert!(matches(&endpoint(0, 0, 7, USAGE_PAGE, USAGE)));
        assert!(!matches(&endpoint(0x1234, 0x5678, 0, USAGE_PAGE, 0x02)));
        assert!(!matches(&endpoint(0x1234, 0x5678, 0, 0x07, USAGE)));
        assert!(!matches(&endpoint(0x1234, 0x5678, 0, 0xFF00, 0x0001)));
        let selected = endpoint(0x1234, 0x5678, 3, USAGE_PAGE, USAGE);
        let approved = matcher(&selected);
        assert_eq!(approved.vendor_id, 0x1234);
        assert_eq!(approved.product_id, 0x5678);
        assert_eq!(approved.interface_number, None);
        assert_eq!(approved.usage_page, Some(USAGE_PAGE));
        assert_eq!(approved.usage, Some(USAGE));
        assert!(approved.matches(&selected));
        assert!(approved.matches(&endpoint(0x1234, 0x5678, 9, USAGE_PAGE, USAGE)));
        assert!(!approved.matches(&endpoint(0x1234, 0x0001, 3, USAGE_PAGE, USAGE)));
    }

    #[test]
    fn parse_report_ids_from_typical_lamparray_descriptor() {
        let ids = parse_report_ids(&sample_descriptor());
        assert_eq!(
            ids,
            ReportIds {
                lamp_array_attributes: 1,
                lamp_attributes_request: 2,
                lamp_attributes_response: 3,
                lamp_multi_update: 4,
                lamp_range_update: 5,
                lamp_array_control: 6,
            }
        );
        assert!(ids.is_complete());
    }

    #[test]
    fn missing_report_ids_are_incomplete() {
        let ids = parse_report_ids(&[0x05, 0x59, 0x09, 0x01, 0xA1, 0x01, 0xC0]);
        assert_eq!(ids, ReportIds::default());
        assert!(!ids.is_complete());
        let attributes = LampArrayAttributes {
            lamp_count: 12,
            ..LampArrayAttributes::default()
        };
        assert_eq!(effective_lamp_count(ids, attributes), 0);
        assert!(!should_register(0));
        assert!(should_register(1));
    }

    #[test]
    fn complete_ids_keep_parsed_lamp_count() {
        let ids = parse_report_ids(&sample_descriptor());
        let attributes = LampArrayAttributes {
            lamp_count: 12,
            lamp_array_kind: KIND_KEYBOARD,
            ..LampArrayAttributes::default()
        };
        assert_eq!(effective_lamp_count(ids, attributes), 12);
        assert!(should_register(12));
    }

    #[test]
    fn constructor_feature_packets_match_native_sizes_and_ids() {
        let ids = parse_report_ids(&sample_descriptor());
        let query = attributes_query(ids.lamp_array_attributes);
        assert_eq!(
            query.as_bytes(),
            &[
                0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ]
        );
        assert_eq!(
            attributes_request(ids.lamp_attributes_request, 0).as_bytes(),
            &[0x02, 0x00, 0x00]
        );
        let response = attributes_response_query(ids.lamp_attributes_response);
        assert_eq!(response.as_bytes().len(), 65);
        assert_eq!(response.as_bytes()[0], 0x03);
        assert!(response.as_bytes()[1..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn report_id_after_collection_still_maps_usage() {
        let descriptor = [
            0x05, 0x59, 0x09, 0x02, 0xA1, 0x02, 0x85, 0x11, 0xC0, 0x09, 0x20, 0xA1, 0x02, 0x85,
            0x12, 0xC0, 0x09, 0x22, 0xA1, 0x02, 0x85, 0x13, 0xC0, 0x09, 0x50, 0xA1, 0x02, 0x85,
            0x14, 0xC0, 0x09, 0x60, 0xA1, 0x02, 0x85, 0x15, 0xC0, 0x09, 0x70, 0xA1, 0x02, 0x85,
            0x16, 0xC0,
        ];
        let ids = parse_report_ids(&descriptor);
        assert_eq!(ids.lamp_array_attributes, 0x11);
        assert_eq!(ids.lamp_attributes_request, 0x12);
        assert_eq!(ids.lamp_attributes_response, 0x13);
        assert_eq!(ids.lamp_multi_update, 0x14);
        assert_eq!(ids.lamp_range_update, 0x15);
        assert_eq!(ids.lamp_array_control, 0x16);
    }

    #[test]
    fn four_byte_usage_with_local_page_maps_report_id() {
        let descriptor = [
            0x85, 0x07, // Report ID 7 already in scope
            0x0B, 0x50, 0x00, 0x59, 0x00, // Usage 0x0059:0050 (4-byte)
        ];
        let ids = parse_report_ids(&descriptor);
        assert_eq!(ids.lamp_multi_update, 7);
    }

    #[test]
    fn attributes_query_and_parse_match_native_layout() {
        let query = attributes_query(0x01);
        assert_eq!(query.as_bytes().len(), 23);
        assert_eq!(query.as_bytes()[0], 0x01);
        assert!(query.as_bytes()[1..].iter().all(|byte| *byte == 0));

        let mut report = [0_u8; ATTRIBUTES_REPORT_LEN];
        report[0] = 0x01;
        report[1..3].copy_from_slice(&2_u16.to_le_bytes());
        report[3..7].copy_from_slice(&100_u32.to_le_bytes());
        report[7..11].copy_from_slice(&200_u32.to_le_bytes());
        report[11..15].copy_from_slice(&300_u32.to_le_bytes());
        report[15..19].copy_from_slice(&KIND_KEYBOARD.to_le_bytes());
        report[19..23].copy_from_slice(&10_u32.to_le_bytes());
        assert_eq!(
            report,
            [
                0x01, 0x02, 0x00, 0x64, 0x00, 0x00, 0x00, 0xC8, 0x00, 0x00, 0x00, 0x2C, 0x01, 0x00,
                0x00, 0x01, 0x00, 0x00, 0x00, 0x0A, 0x00, 0x00, 0x00,
            ]
        );
        let parsed = parse_lamp_array_attributes(&report);
        assert_eq!(parsed.lamp_count, 2);
        assert_eq!(parsed.bounding_box_width_in_micrometers, 100);
        assert_eq!(parsed.bounding_box_height_in_micrometers, 200);
        assert_eq!(parsed.bounding_box_depth_in_micrometers, 300);
        assert_eq!(parsed.lamp_array_kind, KIND_KEYBOARD);
        assert_eq!(parsed.min_update_interval_in_milliseconds, 10);
    }

    #[test]
    fn attributes_request_is_report_id_plus_le_lamp_id() {
        assert_eq!(attributes_request(0x02, 0).as_bytes(), &[0x02, 0x00, 0x00]);
        assert_eq!(
            attributes_request(0x02, 0x1234).as_bytes(),
            &[0x02, 0x34, 0x12]
        );
    }

    #[test]
    fn lamp_attributes_parse_copies_28_payload_bytes() {
        let mut report = [0_u8; ATTRIBUTES_RESPONSE_LEN];
        report[0] = 0x03;
        report[1..3].copy_from_slice(&7_u16.to_le_bytes());
        report[3..7].copy_from_slice(&11_u32.to_le_bytes());
        report[7..11].copy_from_slice(&22_u32.to_le_bytes());
        report[11..15].copy_from_slice(&33_u32.to_le_bytes());
        report[15..19].copy_from_slice(&44_u32.to_le_bytes());
        report[19..23].copy_from_slice(&1_u32.to_le_bytes());
        report[23] = 255;
        report[24] = 255;
        report[25] = 255;
        report[26] = 255;
        report[27] = 1;
        report[28] = 0x04;
        let parsed = parse_lamp_attributes(&report);
        assert_eq!(parsed.lamp_id, 7);
        assert_eq!(parsed.position_x_in_micrometers, 11);
        assert_eq!(parsed.position_y_in_micrometers, 22);
        assert_eq!(parsed.position_z_in_micrometers, 33);
        assert_eq!(parsed.update_latency_in_milliseconds, 44);
        assert_eq!(parsed.lamp_purposes, 1);
        assert_eq!(parsed.red_level_count, 255);
        assert_eq!(parsed.is_programmable, 1);
        assert_eq!(parsed.lamp_key, 0x04);
        assert_eq!(report.len(), 65);
    }

    #[test]
    fn control_report_matches_native_two_bytes() {
        assert_eq!(control_report(0x06, 0).as_bytes(), &[0x06, 0x00]);
        assert_eq!(control_report(0x06, 1).as_bytes(), &[0x06, 0x01]);
        assert_eq!(autonomous_mode_byte(MODE_DIRECT), 0);
        assert_eq!(autonomous_mode_byte(MODE_AUTONOMOUS), 1);
        assert_eq!(autonomous_mode_byte(2), 1);
    }

    #[test]
    fn multi_update_report_matches_native_51_byte_layout() {
        let report = multi_update_report(
            0x04,
            LAMP_UPDATE_FLAG_UPDATE_COMPLETE,
            &[0x0001, 0x0002],
            &[
                LampArrayColor {
                    red: 0x11,
                    green: 0x22,
                    blue: 0x33,
                    intensity: 0xFF,
                },
                LampArrayColor {
                    red: 0x44,
                    green: 0x55,
                    blue: 0x66,
                    intensity: 0xFF,
                },
            ],
        )
        .unwrap();
        // GCC packed `LampMultiUpdate` + report ID, dumped from native struct layout.
        assert_eq!(
            report.as_bytes(),
            &[
                0x04, 0x02, 0x01, 0x01, 0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x11, 0x22, 0x33, 0xFF, 0x44, 0x55, 0x66, 0xFF, 0x00,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            ]
        );
        let bytes = report.as_bytes();
        assert_eq!(bytes.len(), 51);
        assert_eq!(bytes[0], 0x04);
        assert_eq!(bytes[1], 2);
        assert_eq!(bytes[2], 1);
        assert_eq!(&bytes[3..7], &[0x01, 0x00, 0x02, 0x00]);
        assert!(bytes[7..19].iter().all(|byte| *byte == 0));
        assert_eq!(
            &bytes[19..27],
            &[0x11, 0x22, 0x33, 0xFF, 0x44, 0x55, 0x66, 0xFF]
        );
        assert!(bytes[27..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn direct_update_chunks_eight_lamps_and_sets_complete_on_last() {
        let colors: Vec<Rgb8> = (0..9)
            .map(|index| Rgb8::new(index, index + 1, index + 2))
            .collect();
        let reports = direct_update_reports(0x04, &colors);
        assert_eq!(reports.len(), 2);
        assert_eq!(
            reports[0].as_bytes(),
            &[
                0x04, 0x08, 0x00, 0x00, 0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0x00, 0x04, 0x00, 0x05,
                0x00, 0x06, 0x00, 0x07, 0x00, 0x00, 0x01, 0x02, 0xFF, 0x01, 0x02, 0x03, 0xFF, 0x02,
                0x03, 0x04, 0xFF, 0x03, 0x04, 0x05, 0xFF, 0x04, 0x05, 0x06, 0xFF, 0x05, 0x06, 0x07,
                0xFF, 0x06, 0x07, 0x08, 0xFF, 0x07, 0x08, 0x09, 0xFF,
            ]
        );
        assert_eq!(
            reports[1].as_bytes(),
            &[
                0x04, 0x01, 0x01, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x08, 0x09, 0x0A, 0xFF, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            ]
        );
        assert_eq!(direct_update_reports(0x04, &[]), []);
    }

    #[test]
    fn eight_lamps_are_one_complete_packet() {
        let colors = [Rgb8::BLACK; 8];
        let reports = direct_update_reports(0x04, &colors);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].as_bytes()[1], 8);
        assert_eq!(reports[0].as_bytes()[2], LAMP_UPDATE_FLAG_UPDATE_COMPLETE);
    }

    #[test]
    fn send_direct_writes_native_bytes() {
        let mut writer = Capture::<MULTI_UPDATE_REPORT_LEN>::default();
        send_direct(&mut writer, 0x04, &[Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(writer.reports.len(), 1);
        assert_eq!(writer.reports[0][0], 0x04);
        assert_eq!(writer.reports[0][1], 1);
        assert_eq!(writer.reports[0][2], 1);
        assert_eq!(&writer.reports[0][19..23], &[1, 2, 3, 255]);
    }

    #[test]
    fn oversized_multi_update_is_rejected_before_write() {
        let mut writer = Capture::<MULTI_UPDATE_REPORT_LEN>::default();
        let ids = [0_u16; 9];
        let colors = [LampArrayColor::default(); 9];
        let error = send_multi_update(&mut writer, 0x04, 0, &ids, &colors).unwrap_err();
        assert!(matches!(
            error,
            WriteError::Report(ReportError::LampCount { actual: 9 })
        ));
        assert_eq!(writer.reports.len(), 0);
    }

    #[test]
    fn description_preserves_modes_types_and_key_names() {
        let lamps = [
            lamp(0, 10, 20, 0x04),
            lamp(1, 30, 20, 0xD5),
            lamp(2, 10, 40, 0xE0),
        ];
        let desc = description("Sample LampArray", "Vendor", KIND_KEYBOARD, &lamps);
        assert_eq!(desc.name, "Sample LampArray");
        assert_eq!(desc.vendor, "Vendor");
        assert_eq!(desc.description, DEVICE_DESCRIPTION);
        assert_eq!(desc.device_type, DeviceType::Keyboard);
        assert_eq!(desc.zone_names, ["Keyboard"]);
        assert_eq!(desc.led_names, ["Key: A", "Key: Left Control", ""]);
        assert_eq!(desc.modes.len(), 2);
        assert_eq!(desc.modes[0].name, "Direct");
        assert_eq!(desc.modes[0].value, 0);
        assert_eq!(desc.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(desc.modes[1].name, "Autonomous");
        assert_eq!(desc.modes[1].value, 1);
        assert_eq!(desc.modes[1].color_mode, ModeColorMode::None);
        assert!(
            desc.capabilities
                .contains(ControllerCapabilities::PER_LED_COLOR)
        );
        assert!(desc.capabilities.contains(ControllerCapabilities::EFFECTS));
        assert_eq!(
            description("", "", KIND_MOUSE, &[]).device_type,
            DeviceType::Mouse
        );
        assert_eq!(
            description("", "", KIND_GAME_CONTROLLER, &[]).zone_names,
            ["Gamepad"]
        );
        assert_eq!(
            description("", "", KIND_CHASSIS, &[]).device_type,
            DeviceType::Accessory
        );
        assert_eq!(
            description("", "", KIND_UNDEFINED, &[]).zone_names,
            ["Unknown"]
        );
        assert_eq!(led_name_for_lamp_key(0x04), "Key: A");
        assert_eq!(led_name_for_lamp_key(0xD5), "Key: Left Control");
        assert_eq!(led_name_for_lamp_key(0xE0), "");
        assert_eq!(led_name_for_lamp_key(0xE9), "");
    }

    #[test]
    fn matrix_map_uses_sorted_unique_positions_and_0xffff_ffff_fill() {
        let lamps = [lamp(0, 20, 10, 0), lamp(1, 10, 10, 0), lamp(2, 10, 30, 0)];
        let map = matrix_map(&lamps);
        assert_eq!(map.width, 2);
        assert_eq!(map.height, 2);
        assert_eq!(map.map, [1, 0, 2, u32::MAX]);
    }

    #[derive(Default)]
    struct Session {
        attributes: [u8; ATTRIBUTES_REPORT_LEN],
        control: Vec<[u8; CONTROL_REPORT_LEN]>,
        updates: Vec<[u8; MULTI_UPDATE_REPORT_LEN]>,
        reads: usize,
    }

    impl FeatureReader<ATTRIBUTES_REPORT_LEN> for Session {
        type Error = Infallible;

        fn get_feature_report(
            &mut self,
            report: &mut [u8; ATTRIBUTES_REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            self.reads += 1;
            let id = report[0];
            *report = self.attributes;
            report[0] = id;
            Ok(ATTRIBUTES_REPORT_LEN)
        }
    }

    impl FeatureWriter<CONTROL_REPORT_LEN> for Session {
        type Error = Infallible;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<CONTROL_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.control.push(*report.as_bytes());
            Ok(())
        }
    }

    impl FeatureWriter<MULTI_UPDATE_REPORT_LEN> for Session {
        type Error = Infallible;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<MULTI_UPDATE_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.updates.push(*report.as_bytes());
            Ok(())
        }
    }

    fn attributes_report(lamp_count: u16) -> [u8; ATTRIBUTES_REPORT_LEN] {
        let mut report = [0_u8; ATTRIBUTES_REPORT_LEN];
        report[0] = 0x01;
        let count = lamp_count.to_le_bytes();
        report[1] = count[0];
        report[2] = count[1];
        report
    }

    #[test]
    fn apply_direct_gets_attributes_then_control_then_multi_update() {
        let colors = [
            Rgb8::new(1, 2, 3),
            Rgb8::new(4, 5, 6),
            Rgb8::new(7, 8, 9),
            Rgb8::new(10, 11, 12),
            Rgb8::new(13, 14, 15),
            Rgb8::new(16, 17, 18),
            Rgb8::new(19, 20, 21),
            Rgb8::new(22, 23, 24),
            Rgb8::new(25, 26, 27),
        ];
        let mut io = Session {
            attributes: attributes_report(9),
            ..Session::default()
        };
        apply_direct(&mut io, &sample_descriptor(), &colors).unwrap();
        assert_eq!(io.reads, 1);
        assert_eq!(io.control, [[0x06, 0x00]]);
        assert_eq!(io.updates.len(), 2);
        assert_eq!(io.updates[0][0], 0x04);
        assert_eq!(io.updates[0][1], 8);
        assert_eq!(io.updates[0][2], 0);
        assert_eq!(&io.updates[0][19..23], &[1, 2, 3, 255]);
        assert_eq!(io.updates[1][1], 1);
        assert_eq!(io.updates[1][2], LAMP_UPDATE_FLAG_UPDATE_COMPLETE);
        assert_eq!(&io.updates[1][19..23], &[25, 26, 27, 255]);
    }

    #[test]
    fn apply_direct_rejects_incomplete_descriptor_before_io() {
        let mut io = Session {
            attributes: attributes_report(12),
            ..Session::default()
        };
        let error = apply_direct(&mut io, &[0x05, 0x59], &[Rgb8::new(1, 2, 3)]).unwrap_err();
        assert!(matches!(error, ApplyError::IncompleteIds));
        assert_eq!(io.reads, 0);
        assert_eq!(io.control.len(), 0);
        assert_eq!(io.updates.len(), 0);
    }

    #[test]
    fn apply_direct_rejects_zero_lamps_after_attributes_get() {
        let mut io = Session {
            attributes: attributes_report(0),
            ..Session::default()
        };
        let error = apply_direct(&mut io, &sample_descriptor(), &[Rgb8::new(1, 2, 3)]).unwrap_err();
        assert!(matches!(error, ApplyError::ZeroLamps));
        assert_eq!(io.reads, 1);
        assert_eq!(io.control.len(), 0);
        assert_eq!(io.updates.len(), 0);
    }
}
