//! Profile, settings, and `OpenRGB` SDK codecs.
//!
//! Profile files follow `operator<<` with `setw(4)` plus a newline. Settings files
//! follow `dump(4)` with no extra newline. SDK packets are the 16-byte `ORGB`
//! header and its payload. This crate does not open a socket or a device.

#![forbid(unsafe_code)]

mod json;
mod sdk;

pub use json::{
    Json, JsonError, JsonFloat, decode_profile, decode_settings, encode_profile, encode_settings,
};
pub use sdk::{
    CLIENT_NAME_PACKET, CONTROLLER_DATA_PACKET, HEADER_LEN, MAX_PAYLOAD_LEN, PROTOCOL_VERSION,
    SdkError, SdkPacket, client_name_packet, controller_data_request, decode_sdk_packet,
    encode_sdk_packet, sdk_payload_len,
};
