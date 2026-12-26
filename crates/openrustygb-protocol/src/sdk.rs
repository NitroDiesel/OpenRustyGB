//! `OpenRGB` SDK packets from `NetworkProtocol.h`.
//!
//! The header is little-endian. A client-name payload is a C string, so the size
//! includes the terminating NUL. A controller-data request for protocol 0 has an
//! empty payload. Every later protocol sends the version as one `u32`. A payload
//! may be at most [`MAX_PAYLOAD_LEN`] bytes in either direction.

use std::fmt;

/// Bytes in `NetPacketHeader`.
pub const HEADER_LEN: usize = 16;
/// `OPENRGB_SDK_MAX_PACKET_SIZE`. The largest accepted `pkt_size`, excluding the header.
pub const MAX_PAYLOAD_LEN: usize = 8 * 1024 * 1024;
/// `NET_PACKET_ID_REQUEST_CONTROLLER_DATA`.
pub const CONTROLLER_DATA_PACKET: u32 = 1;
/// `NET_PACKET_ID_SET_CLIENT_NAME`.
pub const CLIENT_NAME_PACKET: u32 = 50;
/// `OPENRGB_SDK_PROTOCOL_VERSION`.
pub const PROTOCOL_VERSION: u32 = 6;

const MAGIC: &[u8; 4] = b"ORGB";

/// One SDK packet.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SdkPacket {
    /// `pkt_dev_id`.
    pub device_id: u32,
    /// `pkt_id`.
    pub packet_id: u32,
    /// Bytes after the header. The header size field is this length.
    pub payload: Vec<u8>,
}

/// A packet does not match the native header or cannot be represented by it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SdkError {
    /// Fewer than 16 header bytes.
    Truncated,
    /// The first four bytes are not `ORGB`.
    Magic,
    /// `pkt_size` does not equal the bytes that follow the header.
    Size,
    /// The payload is larger than [`MAX_PAYLOAD_LEN`].
    TooLarge,
    /// A client name contains a NUL, which would end the C string early.
    NameNul,
}

impl fmt::Display for SdkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Truncated => "SDK packet header is shorter than 16 bytes",
            Self::Magic => "SDK packet magic is not ORGB",
            Self::Size => "SDK packet size does not match the payload",
            Self::TooLarge => "SDK packet payload is larger than 8 MiB",
            Self::NameNul => "SDK client name contains a NUL byte",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for SdkError {}

/// Controller-data request. `None` and `Some(0)` are protocol 0 and send no payload.
#[must_use]
pub fn controller_data_request(device_id: u32, protocol: Option<u32>) -> SdkPacket {
    let payload = protocol
        .filter(|version| *version != 0)
        .map(|version| version.to_le_bytes().to_vec())
        .unwrap_or_default();
    SdkPacket {
        device_id,
        packet_id: CONTROLLER_DATA_PACKET,
        payload,
    }
}

/// Client-name packet. The payload is the UTF-8 name plus a NUL.
///
/// # Errors
///
/// Returns an error when the name and its NUL exceed [`MAX_PAYLOAD_LEN`], or when
/// the name itself contains a NUL.
pub fn client_name_packet(name: &str) -> Result<SdkPacket, SdkError> {
    if name.len() >= MAX_PAYLOAD_LEN {
        return Err(SdkError::TooLarge);
    }
    if name.as_bytes().contains(&0) {
        return Err(SdkError::NameNul);
    }
    let mut payload = Vec::with_capacity(name.len() + 1);
    payload.extend_from_slice(name.as_bytes());
    payload.push(0);
    Ok(SdkPacket {
        device_id: 0,
        packet_id: CLIENT_NAME_PACKET,
        payload,
    })
}

/// Read the payload length from a header, before any payload buffer exists.
///
/// A stream reader calls this on the first [`HEADER_LEN`] bytes. Bytes after the
/// header are ignored.
///
/// # Errors
///
/// Returns an error when the header is short, the magic does not match, or the
/// size field exceeds [`MAX_PAYLOAD_LEN`].
pub fn sdk_payload_len(header: &[u8]) -> Result<usize, SdkError> {
    if header.len() < HEADER_LEN {
        return Err(SdkError::Truncated);
    }
    if &header[0..4] != MAGIC {
        return Err(SdkError::Magic);
    }
    let size = usize::try_from(read_u32(header, 12)).map_err(|_| SdkError::TooLarge)?;
    if size > MAX_PAYLOAD_LEN {
        return Err(SdkError::TooLarge);
    }
    Ok(size)
}

/// Decode one packet. The buffer must be exactly the header plus `pkt_size` bytes.
///
/// # Errors
///
/// Returns an error when the magic, length, or size field does not match, or when
/// the size field exceeds [`MAX_PAYLOAD_LEN`]. No payload is copied on error.
pub fn decode_sdk_packet(bytes: &[u8]) -> Result<SdkPacket, SdkError> {
    let size = sdk_payload_len(bytes)?;
    let device_id = read_u32(bytes, 4);
    let packet_id = read_u32(bytes, 8);
    let payload = &bytes[HEADER_LEN..];
    if payload.len() != size {
        return Err(SdkError::Size);
    }
    Ok(SdkPacket {
        device_id,
        packet_id,
        payload: payload.to_vec(),
    })
}

/// Encode one packet. The size field is the payload length.
///
/// # Errors
///
/// Returns an error when the payload exceeds [`MAX_PAYLOAD_LEN`].
pub fn encode_sdk_packet(packet: &SdkPacket) -> Result<Vec<u8>, SdkError> {
    if packet.payload.len() > MAX_PAYLOAD_LEN {
        return Err(SdkError::TooLarge);
    }
    let size = u32::try_from(packet.payload.len()).map_err(|_| SdkError::TooLarge)?;
    let mut bytes = Vec::with_capacity(HEADER_LEN + packet.payload.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&packet.device_id.to_le_bytes());
    bytes.extend_from_slice(&packet.packet_id.to_le_bytes());
    bytes.extend_from_slice(&size.to_le_bytes());
    bytes.extend_from_slice(&packet.payload);
    Ok(bytes)
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

#[cfg(test)]
mod tests {
    use super::{
        CLIENT_NAME_PACKET, CONTROLLER_DATA_PACKET, HEADER_LEN, MAX_PAYLOAD_LEN, SdkError,
        SdkPacket, client_name_packet, controller_data_request, decode_sdk_packet,
        encode_sdk_packet, sdk_payload_len,
    };

    fn header_with_size(size: u32) -> Vec<u8> {
        let mut header = b"ORGB".to_vec();
        header.extend_from_slice(&[0; 8]);
        header.extend_from_slice(&size.to_le_bytes());
        header
    }

    #[test]
    fn controller_request_fixture_round_trips() {
        let fixture = include_bytes!("../fixtures/sdk-controller-request.bin");
        let packet = decode_sdk_packet(fixture).unwrap();
        assert_eq!(packet.packet_id, CONTROLLER_DATA_PACKET);
        assert_eq!(packet.payload.len(), 4);
        let encoded = encode_sdk_packet(&packet).unwrap();
        assert_eq!(encoded.as_slice(), fixture.as_slice());
    }

    #[test]
    fn client_name_includes_the_terminating_nul_and_bad_magic_is_rejected() {
        let packet = client_name_packet("OpenRGB").unwrap();
        assert_eq!(packet.packet_id, CLIENT_NAME_PACKET);
        assert_eq!(packet.payload.last().copied(), Some(0));
        let encoded = encode_sdk_packet(&packet).unwrap();
        let decoded = decode_sdk_packet(&encoded).unwrap();
        assert_eq!(decoded, packet);
        let mut broken = encoded;
        broken[0] = b'X';
        assert!(matches!(decode_sdk_packet(&broken), Err(SdkError::Magic)));
        assert!(matches!(
            decode_sdk_packet(&[0, 1, 2]),
            Err(SdkError::Truncated)
        ));
        let mut short = encode_sdk_packet(&controller_data_request(0, Some(6))).unwrap();
        short.pop();
        assert!(matches!(decode_sdk_packet(&short), Err(SdkError::Size)));
    }

    #[test]
    fn protocol_zero_request_has_an_empty_payload() {
        for protocol in [None, Some(0)] {
            let encoded = encode_sdk_packet(&controller_data_request(3, protocol)).unwrap();
            assert_eq!(encoded, b"ORGB\x03\0\0\0\x01\0\0\0\0\0\0\0");
        }
        assert_eq!(controller_data_request(3, Some(1)).payload, [1, 0, 0, 0]);
    }

    #[test]
    fn header_size_is_limited_before_the_payload_is_read() {
        let limit = 8_388_608;
        let header = header_with_size(limit);
        assert_eq!(sdk_payload_len(&header), Ok(MAX_PAYLOAD_LEN));
        assert_eq!(decode_sdk_packet(&header), Err(SdkError::Size));
        for size in [limit + 1, u32::MAX] {
            let header = header_with_size(size);
            assert_eq!(sdk_payload_len(&header), Err(SdkError::TooLarge));
            assert_eq!(decode_sdk_packet(&header), Err(SdkError::TooLarge));
        }
    }

    #[test]
    fn payload_at_the_limit_round_trips_and_one_more_byte_is_rejected() {
        let mut packet = SdkPacket {
            device_id: 1,
            packet_id: 2,
            payload: vec![0xA5; MAX_PAYLOAD_LEN],
        };
        let mut encoded = encode_sdk_packet(&packet).unwrap();
        assert_eq!(encoded.len(), HEADER_LEN + MAX_PAYLOAD_LEN);
        assert_eq!(decode_sdk_packet(&encoded).unwrap(), packet);

        packet.payload.push(0xA5);
        assert_eq!(encode_sdk_packet(&packet), Err(SdkError::TooLarge));
        encoded.push(0xA5);
        encoded[12..16].copy_from_slice(&8_388_609_u32.to_le_bytes());
        assert_eq!(decode_sdk_packet(&encoded), Err(SdkError::TooLarge));
    }

    #[test]
    fn client_name_rejects_an_embedded_nul_and_counts_the_terminator() {
        assert_eq!(client_name_packet("").unwrap().payload, [0]);
        for name in ["Open\0RGB", "OpenRGB\0"] {
            assert_eq!(client_name_packet(name), Err(SdkError::NameNul));
        }
        let mut name = "a".repeat(MAX_PAYLOAD_LEN - 1);
        let packet = client_name_packet(&name).unwrap();
        assert_eq!(packet.payload.len(), MAX_PAYLOAD_LEN);
        name.push('a');
        assert_eq!(client_name_packet(&name), Err(SdkError::TooLarge));
    }
}
