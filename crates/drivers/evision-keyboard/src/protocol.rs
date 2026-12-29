//! HID output reports for `EVision` V1 and V2.
//!
//! Both generations `hid_write` a 64-byte report whose first byte is report id
//! `0x04`. This module does not read the response native code drains with
//! `hid_read`.

#![forbid(unsafe_code)]

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::OutputReport;

use crate::layout::{self, KEY_MAP_SPAN};
use crate::{ModeUpdate, Model, ReportError, V2Layout, Zone};

pub const REPORT_LEN: usize = 64;
pub const REPORT_ID: u8 = 0x04;
/// Bytes after the 8-byte header. V2 `Query` uses this cap.
pub const V2_CHUNK: usize = REPORT_LEN - 8;
/// V1 `EVISION_KB_MAX_PACKET_SIZE`. Smaller than the 56-byte header tail.
pub const V1_CHUNK: usize = 0x36;

pub const CMD_BEGIN: u8 = 0x01;
pub const CMD_END: u8 = 0x02;
pub const CMD_READ_CAPABILITIES: u8 = 0x03;
pub const CMD_READ_CONFIG: u8 = 0x05;
pub const CMD_SET_PARAMETER: u8 = 0x06;
pub const CMD_V1_COLOR: u8 = 0x11;
pub const CMD_V2_DYNAMIC: u8 = 0x12;
pub const CMD_V2_END_DYNAMIC: u8 = 0x13;

pub const MODE_CUSTOM: u8 = 0x14;
pub const MODE_SURMOUNT: u8 = 0x11;
pub const MODE_DIRECT: u8 = 0xFF;

pub const BRIGHTNESS_MIN: u8 = 0x00;
pub const BRIGHTNESS_MAX: u8 = 0x04;
pub const SPEED_SLOWEST: u8 = 0x05;
pub const SPEED_NORMAL: u8 = 0x03;
pub const SPEED_FASTEST: u8 = 0x00;

const HEADER_LEN: usize = 8;
const PROFILE_STRIDE: u16 = 0x40;
const PROFILE_BASE: u16 = 0x01;
const LOGO_PARAMETER: u16 = 0x1A;
const EDGE_PARAMETER: u16 = 0x24;
const CUSTOM_SLOT_PARAMETER: u16 = 0x19;
const LEDMODE_INDEX: usize = 0x11;
const KEYBOARD_CONFIG_LEN: usize = 18;
const LOGO_CONFIG_LEN: usize = 10;
/// `EVISION_V2_PARAMETER_END - EVISION_V2_PARAMETER_EDGE`. Blue sits at index 7
/// and is outside this length.
const EDGE_CONFIG_LEN: usize = 7;
const MAX_PROFILE: u8 = 2;
/// `BLANK_SPACE * 3` in the V2 keepalive refresh.
const REFRESH_OFFSET: u16 = 18;
const CAPABILITIES_LEN: usize = 7;

/// V1 `ComputeChecksum` adds `char` from index 3. `OpenRGB` builds that `char`
/// as signed, so `0x80..=0xFF` subtracts. V2 adds `uint8_t` and does not.
fn checksum(packet: &[u8; REPORT_LEN], signed_bytes: bool) -> u16 {
    let mut sum = 0u16;
    for &byte in &packet[3..] {
        let addend = if signed_bytes {
            i16::from(byte.cast_signed()).cast_unsigned()
        } else {
            u16::from(byte)
        };
        sum = sum.wrapping_add(addend);
    }
    sum
}

pub(super) fn report(
    command: u8,
    offset: u16,
    data: &[u8],
    signed_bytes: bool,
) -> Result<OutputReport<REPORT_LEN>, ReportError> {
    if data.len() > V2_CHUNK {
        return Err(ReportError::Length { len: data.len() });
    }
    let Ok(size) = u8::try_from(data.len()) else {
        return Err(ReportError::Length { len: data.len() });
    };
    let mut bytes = [0u8; REPORT_LEN];
    bytes[0] = REPORT_ID;
    bytes[3] = command;
    bytes[4] = size;
    let offset_bytes = offset.to_le_bytes();
    bytes[5] = offset_bytes[0];
    bytes[6] = offset_bytes[1];
    bytes[HEADER_LEN..HEADER_LEN + data.len()].copy_from_slice(data);
    let sum = checksum(&bytes, signed_bytes).to_le_bytes();
    bytes[1] = sum[0];
    bytes[2] = sum[1];
    Ok(OutputReport::from_array(bytes))
}

pub(super) fn chunk(
    command: u8,
    payload: &[u8],
    max_chunk: usize,
    signed_bytes: bool,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ReportError> {
    let mut reports = Vec::new();
    if payload.is_empty() {
        reports.push(report(command, 0, &[], signed_bytes)?);
        return Ok(reports);
    }
    let mut offset = 0usize;
    while offset < payload.len() {
        let end = (offset + max_chunk).min(payload.len());
        let Ok(wire_offset) = u16::try_from(offset) else {
            return Err(ReportError::Length { len: offset });
        };
        reports.push(report(
            command,
            wire_offset,
            &payload[offset..end],
            signed_bytes,
        )?);
        offset = end;
    }
    Ok(reports)
}

fn low_byte(value: u32) -> u8 {
    u8::try_from(value & 0xFF).unwrap_or_default()
}

/// Native `rgb2hsv` hue, then the surmount palette in `DeviceUpdateMode`.
/// Achromatic colors store hue `-1` in an unsigned field, which falls in the red bucket.
fn surmount_ledmode(color: Rgb8) -> u8 {
    let red = i32::from(color.r);
    let green = i32::from(color.g);
    let blue = i32::from(color.b);
    let max = red.max(green).max(blue);
    let min = red.min(green).min(blue);
    let delta = max - min;
    let hue = if delta == 0 {
        u32::MAX
    } else {
        let scaled = if red == max {
            (green - blue) * 60 / delta
        } else if green == max {
            (blue - red) * 60 / delta + 120
        } else {
            (red - green) * 60 / delta + 240
        };
        if scaled < 0 {
            u32::try_from(scaled + 360).unwrap_or(0)
        } else {
            u32::try_from(scaled).unwrap_or(0)
        }
    };
    if hue <= 30 || hue > 300 {
        0
    } else if hue <= 90 {
        1
    } else if hue <= 150 {
        2
    } else {
        3
    }
}

fn require_color_count(colors: &[Rgb8], expected: usize) -> Result<(), ReportError> {
    if colors.len() == expected {
        Ok(())
    } else {
        Err(ReportError::ColorCount {
            expected,
            actual: colors.len(),
        })
    }
}

fn pack_rgb(colors: &[Rgb8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity(colors.len() * 3);
    for color in colors {
        raw.push(color.r);
        raw.push(color.g);
        raw.push(color.b);
    }
    raw
}

/// V1 `SetKeyboardColors` for the 126-LED custom buffer.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] unless `colors` has [`layout::V1_LED_COUNT`] entries.
pub fn v1_direct_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, ReportError> {
    require_color_count(colors, layout::V1_LED_COUNT)?;
    chunk(CMD_V1_COLOR, &pack_rgb(colors), V1_CHUNK, true)
}

/// V2 `SetLedsDirect`.
///
/// `map_size` is capabilities byte 5. `None` uses [`KEY_MAP_SPAN`], the smallest
/// map that can hold every key index in the native table.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] when `colors` is not the layout's LED
/// count, or [`ReportError::MapSize`] when `map_size` is below [`KEY_MAP_SPAN`].
pub fn v2_direct_reports(
    layout_kind: V2Layout,
    colors: &[Rgb8],
    map_size: Option<u8>,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ReportError> {
    let keys = layout::key_map(layout_kind);
    require_color_count(colors, keys.len())?;
    let map_size = map_size.unwrap_or(KEY_MAP_SPAN);
    if map_size < KEY_MAP_SPAN {
        return Err(ReportError::MapSize {
            minimum: KEY_MAP_SPAN,
            actual: map_size,
        });
    }
    let mut payload = vec![0u8; usize::from(map_size) * 3];
    for (index, color) in colors.iter().enumerate() {
        let slot = usize::from(keys[index]) * 3;
        let Some(dest) = payload.get_mut(slot..slot + 3) else {
            return Err(ReportError::MapSize {
                minimum: KEY_MAP_SPAN,
                actual: map_size,
            });
        };
        dest[0] = color.r;
        dest[1] = color.g;
        dest[2] = color.b;
    }
    chunk(CMD_V2_DYNAMIC, &payload, V2_CHUNK, false)
}

/// One zero byte at offset 18. Native `RefreshLedDirect` passes a null payload,
/// so the data byte stays zero while the size field is 1.
///
/// # Errors
///
/// Returns [`ReportError::Length`] if the fixed chunk cannot be encoded.
pub fn v2_refresh_direct_report() -> Result<OutputReport<REPORT_LEN>, ReportError> {
    report(CMD_V2_DYNAMIC, REFRESH_OFFSET, &[0], false)
}

/// `EndLedsDirect`, command `0x13` with an empty payload.
///
/// # Errors
///
/// Returns [`ReportError::Length`] if the fixed packet cannot be encoded.
pub fn v2_end_direct_report() -> Result<OutputReport<REPORT_LEN>, ReportError> {
    report(CMD_V2_END_DYNAMIC, 0, &[], false)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Capabilities {
    pub map_size: u8,
    pub macros_size: u16,
}

/// Parses the 7-byte `EVISION_V2_CMD_READ_CAPABILITIES` payload.
///
/// Native accepts the block when byte 0 is `0xAA` or byte 1 is `0x55`.
#[must_use]
pub fn parse_capabilities(payload: &[u8]) -> Option<Capabilities> {
    if payload.len() < CAPABILITIES_LEN {
        return None;
    }
    if payload[0] != 0xAA && payload[1] != 0x55 {
        return None;
    }
    Some(Capabilities {
        map_size: payload[5],
        macros_size: u16::from(payload[6]).wrapping_mul(0x80),
    })
}

fn require_zone(model: Model, zone: Zone) -> Result<(), ReportError> {
    if crate::exposed_zones(model, true).contains(&zone) {
        Ok(())
    } else {
        Err(ReportError::Zone { model, zone })
    }
}

fn v1_mode_report(update: ModeUpdate) -> Result<OutputReport<REPORT_LEN>, ReportError> {
    let random = u8::from(update.random);
    let data = [
        low_byte(update.mode),
        update.brightness,
        update.speed,
        update.direction,
        random,
        update.color.r,
        update.color.g,
        update.color.b,
    ];
    report(CMD_SET_PARAMETER, 0, &data, true)
}

fn v2_wire_direction(direction: u8) -> u8 {
    1u8.wrapping_sub(direction & 0x01)
}

struct V2Config {
    offset: u16,
    payload: Vec<u8>,
    custom_slot: Option<u8>,
}

fn v2_config(zone: Zone, update: ModeUpdate) -> Result<V2Config, ReportError> {
    if update.profile > MAX_PROFILE {
        return Err(ReportError::Profile(update.profile));
    }
    let wire_mode = low_byte(update.mode);
    let mut buffer = [0u8; KEYBOARD_CONFIG_LEN];
    buffer[0] = wire_mode;
    buffer[1] = update.brightness;
    buffer[2] = update.speed;
    buffer[3] = v2_wire_direction(update.direction);
    buffer[4] = if update.random { 255 } else { 0 };
    buffer[5] = update.color.r;
    buffer[6] = update.color.g;
    buffer[7] = update.color.b;

    let base = u16::from(update.profile)
        .saturating_mul(PROFILE_STRIDE)
        .saturating_add(PROFILE_BASE);
    let (parameter, length, custom_slot) = match zone {
        Zone::Keyboard => {
            let custom_slot = if wire_mode == MODE_CUSTOM {
                Some(low_byte(update.mode >> 8))
            } else if wire_mode == MODE_SURMOUNT {
                buffer[LEDMODE_INDEX] = surmount_ledmode(update.color);
                None
            } else {
                None
            };
            (0u16, KEYBOARD_CONFIG_LEN, custom_slot)
        }
        Zone::Logo | Zone::EndorfyEdge => (LOGO_PARAMETER, LOGO_CONFIG_LEN, None),
        Zone::Edge => (EDGE_PARAMETER, EDGE_CONFIG_LEN, None),
    };
    Ok(V2Config {
        offset: base.saturating_add(parameter),
        payload: buffer[..length].to_vec(),
        custom_slot,
    })
}

/// Packets for `DeviceUpdateMode`.
///
/// V1 is one parameter report. V2 keyboard direct (`0xFF`) is empty. Other V2
/// zones are begin, config write, optional custom color-set byte, end. The
/// current-profile read is omitted because it needs `hid_read`. `profile` on
/// [`ModeUpdate`] is the value that read would have returned, clamped to `0..=2`.
///
/// # Errors
///
/// Returns [`ReportError::Zone`] for a part the model does not expose, or
/// [`ReportError::Profile`] when a V2 profile is above 2.
pub fn mode_reports(
    model: Model,
    zone: Zone,
    update: ModeUpdate,
) -> Result<Vec<OutputReport<REPORT_LEN>>, ReportError> {
    require_zone(model, zone)?;
    match model {
        Model::V1 => Ok(vec![v1_mode_report(update)?]),
        Model::V2Evision | Model::V2Endorfy => {
            // `DeviceUpdateMode` returns before `SetMode` for keyboard direct,
            // so a bad profile is not consulted and no report is sent.
            if zone == Zone::Keyboard && low_byte(update.mode) == MODE_DIRECT {
                return Ok(Vec::new());
            }
            let config = v2_config(zone, update)?;
            let mut reports = Vec::with_capacity(4);
            reports.push(report(CMD_BEGIN, 0, &[], false)?);
            reports.push(report(
                CMD_SET_PARAMETER,
                config.offset,
                &config.payload,
                false,
            )?);
            if let Some(slot) = config.custom_slot {
                let slot_offset = u16::from(update.profile)
                    .saturating_mul(PROFILE_STRIDE)
                    .saturating_add(PROFILE_BASE)
                    .saturating_add(CUSTOM_SLOT_PARAMETER);
                reports.push(report(CMD_SET_PARAMETER, slot_offset, &[slot], false)?);
            }
            reports.push(report(CMD_END, 0, &[], false)?);
            Ok(reports)
        }
    }
}

/// Direct color reports for a matched model.
///
/// V2 uses [`KEY_MAP_SPAN`] when the capabilities byte is not known.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] before any caller write when the slice
/// length is not the model's LED count.
pub fn direct_reports(
    model: Model,
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<REPORT_LEN>>, ReportError> {
    match model {
        Model::V1 => v1_direct_reports(colors),
        Model::V2Evision => v2_direct_reports(V2Layout::Evision, colors, None),
        Model::V2Endorfy => v2_direct_reports(V2Layout::Endorfy, colors, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_maps_cover_the_native_led_counts_and_span() {
        assert_eq!(layout::EVISION_KEY_MAP.len(), layout::EVISION_LED_COUNT);
        assert_eq!(layout::ENDORFY_KEY_MAP.len(), layout::ENDORFY_LED_COUNT);
        assert_eq!(
            layout::EVISION_KEY_MAP.iter().copied().max(),
            Some(KEY_MAP_SPAN - 1)
        );
        assert_eq!(
            layout::ENDORFY_KEY_MAP.iter().copied().max(),
            Some(KEY_MAP_SPAN - 1)
        );
        assert_eq!(layout::EVISION_LED_NAMES.len(), layout::EVISION_LED_COUNT);
        assert_eq!(layout::ENDORFY_LED_NAMES.len(), layout::ENDORFY_LED_COUNT);
        assert_eq!(layout::V1_MATRIX[0][0], Some(0));
        assert_eq!(layout::V1_MATRIX[0][1], None);
        assert_eq!(layout::EVISION_MATRIX[5][19], Some(105));
        assert_eq!(layout::ENDORFY_MATRIX[5][19], Some(103));
    }

    #[test]
    fn capabilities_follow_the_native_magic_test() {
        let mut payload = [0u8; 7];
        payload[0] = 0xAA;
        payload[1] = 0x55;
        payload[5] = 125;
        payload[6] = 2;
        let parsed = parse_capabilities(&payload).unwrap();
        assert_eq!(parsed.map_size, 125);
        assert_eq!(parsed.macros_size, 0x100);
        payload[0] = 0x00;
        assert!(parse_capabilities(&payload).is_some());
        payload[1] = 0x00;
        assert!(parse_capabilities(&payload).is_none());
        assert!(parse_capabilities(&[0xAA]).is_none());
    }
}
