//! SDK packet IDs and payload layouts from `NetworkProtocol.h`,
//! `NetworkServer.cpp` and `RGBController.cpp` at the pinned commit.

use openrustygb_domain::ControllerDescription;
use openrustygb_protocol::SdkPacket;

// `NET_PACKET_ID_*` values that the protocol crate does not name.
pub(super) const CONTROLLER_COUNT: u32 = 0;
pub(super) const ACK: u32 = 10;
pub(super) const PROTOCOL: u32 = 40;
pub(super) const SERVER_NAME: u32 = 51;
pub(super) const CLIENT_FLAGS: u32 = 52;
pub(super) const SERVER_FLAGS: u32 = 53;
pub(super) const CLIENT_HOSTNAME: u32 = 54;
pub(super) const SERVER_HOSTNAME: u32 = 55;
pub(super) const DEVICE_LIST_UPDATED: u32 = 100;
pub(super) const PROFILE_LIST: u32 = 150;
pub(super) const SAVE_PROFILE: u32 = 151;
pub(super) const LOAD_PROFILE: u32 = 152;
pub(super) const DELETE_PROFILE: u32 = 153;
pub(super) const UPLOAD_PROFILE: u32 = 154;
pub(super) const ACTIVE_PROFILE: u32 = 156;
pub(super) const ACTIVE_PROFILE_CHANGED: u32 = 157;
pub(super) const CLEAR_ACTIVE_PROFILE: u32 = 161;
pub(super) const PLUGIN_LIST: u32 = 200;
pub(super) const UPDATE_LEDS: u32 = 1050;
pub(super) const UPDATE_ZONE_LEDS: u32 = 1051;
pub(super) const UPDATE_SINGLE_LED: u32 = 1052;
pub(super) const SET_CUSTOM_MODE: u32 = 1100;
pub(super) const UPDATE_MODE: u32 = 1101;
pub(super) const SIGNAL_UPDATE: u32 = 1150;

/// `RGBCONTROLLER_UPDATE_REASON_UPDATELEDS`.
const REASON_UPDATE_LEDS: u32 = 0;

/// `NET_SERVER_FLAG_SUPPORTS_*` and the matching client bits.
pub(super) const SUPPORTS_CONTROLLERS: u32 = 1;
pub(super) const SUPPORTS_PROFILES: u32 = 1 << 2;

/// `CONTROLLER_FLAG_*`.
pub(super) const FLAG_LOCAL: u32 = 1;
pub(super) const FLAG_VIRTUAL: u32 = 1 << 2;

/// Larger payloads are valid on the wire, but no supported request needs one.
/// The reader keeps this prefix and drains the rest so frames stay aligned.
pub(super) const MAX_KEPT_PAYLOAD: usize = 4096;

/// `NetPacketStatus`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Status {
    Ok = 0,
    Generic = 1,
    Unsupported = 2,
    NotAllowed = 3,
    InvalidId = 4,
    InvalidData = 5,
}

pub(super) fn packet(device_id: u32, packet_id: u32, payload: Vec<u8>) -> SdkPacket {
    SdkPacket {
        device_id,
        packet_id,
        payload,
    }
}

pub(super) fn ack(device_id: u32, packet_id: u32, status: Status) -> SdkPacket {
    let mut payload = packet_id.to_le_bytes().to_vec();
    push_u32(&mut payload, status as u32);
    packet(device_id, ACK, payload)
}

pub(super) fn payload_u32(packet: &SdkPacket) -> Option<u32> {
    let bytes = packet.payload.as_slice().try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

/// `StringUtils::remove_null_terminating_chars`. An embedded NUL is kept, so a
/// profile name that contains one fails validation instead of being cut short.
pub(super) fn trim_nuls(mut bytes: &[u8]) -> &[u8] {
    while let [rest @ .., 0] = bytes {
        bytes = rest;
    }
    bytes
}

pub(super) fn c_string(text: &str) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    bytes
}

/// Reads an LED, zone or whole-controller update for a controller with one zone
/// and one LED. `None` is a valid update that carries no colors.
///
/// The value is the raw `RGBColor`, with red in the low byte. Bytes after the
/// last color of a sized block are ignored, as upstream does.
pub(super) fn color_update(request: &SdkPacket) -> Result<Option<u32>, Status> {
    let mut data = request.payload.as_slice();
    // The rest of a longer payload was drained, so its size cannot be checked.
    if data.len() >= MAX_KEPT_PAYLOAD {
        return Err(Status::InvalidData);
    }
    if request.packet_id == UPDATE_SINGLE_LED {
        let (led, color) = (take_u32(&mut data)?, take_u32(&mut data)?);
        return if led == 0 && data.is_empty() {
            Ok(Some(color))
        } else {
            Err(Status::InvalidData)
        };
    }
    if usize::try_from(take_u32(&mut data)?) != Ok(request.payload.len()) {
        return Err(Status::InvalidData);
    }
    if request.packet_id == UPDATE_ZONE_LEDS && take_u32(&mut data)? != 0 {
        return Err(Status::InvalidData);
    }
    match u16::from_le_bytes(take(&mut data)?) {
        0 => Ok(None),
        1 => take_u32(&mut data).map(Some),
        _ => Err(Status::InvalidData),
    }
}

fn take<const N: usize>(data: &mut &[u8]) -> Result<[u8; N], Status> {
    let (head, tail) = data.split_first_chunk().ok_or(Status::InvalidData)?;
    *data = tail;
    Ok(*head)
}

fn take_u32(data: &mut &[u8]) -> Result<u32, Status> {
    take(data).map(u32::from_le_bytes)
}

/// Prefixes a block with its total size, which includes the size field.
pub(super) fn sized_block(body: &[u8]) -> Vec<u8> {
    let size = u32::try_from(body.len() + 4).expect("reply blocks are small");
    let mut block = size.to_le_bytes().to_vec();
    block.extend_from_slice(body);
    block
}

/// `ProfileManager::GetProfileListDescription`. An empty plugin list is the same.
pub(super) fn name_list(names: &[String]) -> Vec<u8> {
    let mut body = Vec::new();
    push_count(&mut body, names.len());
    for name in names {
        push_string(&mut body, name);
    }
    sized_block(&body)
}

/// `RGBController::GetColorDescriptionData` for one LED.
pub(super) fn color_data(color: u32) -> Vec<u8> {
    let mut body = Vec::new();
    push_count(&mut body, 1);
    push_u32(&mut body, color);
    body
}

/// `NetworkServer::SendRequest_RGBController_SignalUpdate` after a color update.
pub(super) fn color_signal(controller_id: u32, color: u32) -> SdkPacket {
    let mut body = REASON_UPDATE_LEDS.to_le_bytes().to_vec();
    body.extend(color_data(color));
    packet(controller_id, SIGNAL_UPDATE, sized_block(&body))
}

/// `RGBController::GetDeviceDescriptionData` for a controller without modes and
/// with one zone that holds one LED.
///
/// Version, serial and location stay empty. The server does not share them.
pub(super) fn controller_data(
    controller: &ControllerDescription,
    color: u32,
    flags: u32,
    version: u32,
) -> Vec<u8> {
    let mut body = Vec::new();
    push_u32(&mut body, controller.device_type as u32);
    push_string(&mut body, &controller.name);
    if version >= 1 {
        push_string(&mut body, &controller.vendor);
    }
    push_string(&mut body, &controller.description);
    for unknown in ["", "", ""] {
        push_string(&mut body, unknown);
    }
    push_u16(&mut body, 0); // modes
    push_u32(&mut body, 0); // active mode, the upstream default

    push_count(&mut body, controller.zone_names.len());
    for zone in &controller.zone_names {
        push_string(&mut body, zone);
        push_u32(&mut body, 0); // ZONE_TYPE_SINGLE
        for _min_max_count in 0..3 {
            push_u32(&mut body, 1);
        }
        push_u16(&mut body, 0); // matrix map bytes
        if version >= 4 {
            push_u16(&mut body, 0); // segments
        }
        if version >= 5 {
            push_u32(&mut body, 0); // zone flags
        }
        if version >= 6 {
            push_u32(&mut body, u32::MAX); // active zone mode, -1 for none
            push_u16(&mut body, 0); // zone modes
            push_string(&mut body, ""); // display name
        }
    }

    push_count(&mut body, controller.led_names.len());
    for led in &controller.led_names {
        push_string(&mut body, led);
        if version < 6 {
            push_u32(&mut body, 0); // LED value
        }
    }
    body.extend(color_data(color));

    if version >= 5 {
        push_u16(&mut body, 0); // LED display names
        push_u32(&mut body, flags);
    }
    if version >= 6 {
        push_string(&mut body, ""); // display name
        push_u32(&mut body, 1); // configuration length, NUL only
        body.push(0);
    }
    body
}

fn push_u16(body: &mut Vec<u8>, value: u16) {
    body.extend(value.to_le_bytes());
}

fn push_u32(body: &mut Vec<u8>, value: u32) {
    body.extend(value.to_le_bytes());
}

fn push_count(body: &mut Vec<u8>, count: usize) {
    push_u16(
        body,
        u16::try_from(count).expect("lists and names are short"),
    );
}

fn push_string(body: &mut Vec<u8>, text: &str) {
    push_count(body, text.len() + 1);
    body.extend_from_slice(text.as_bytes());
    body.push(0);
}
