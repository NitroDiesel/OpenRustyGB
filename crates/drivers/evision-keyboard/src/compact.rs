//! Direct, volatile V2 color frames. Firmware slots are not linear key positions.
use super::protocol::{CMD_READ_CAPABILITIES, CMD_V2_DYNAMIC, V2_CHUNK, chunk, report};
use openrustygb_domain::Rgb8;
use openrustygb_driver_api::LightingIo;
use std::io::{self, Error};

const COMPACT: [u8; 79] = [
    0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 1, 9, 17, 25, 33, 41, 49, 57, 65, 73,
    81, 89, 97, 105, 2, 10, 18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 3, 11, 19, 27, 35, 43,
    51, 59, 67, 75, 83, 91, 107, 114, 4, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92, 108, 116, 115, 5,
    13, 21, 45, 77, 101, 109, 117, 125,
];
const WK870: [u8; 82] = [
    0, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 1, 9, 17, 25, 33, 41, 49, 57, 65, 73, 81, 89,
    97, 105, 113, 121, 115, 2, 10, 18, 26, 34, 42, 50, 58, 66, 74, 82, 90, 98, 106, 114, 122, 123,
    3, 11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91, 107, 4, 20, 28, 36, 44, 52, 60, 68, 76, 84, 92,
    108, 116, 5, 13, 21, 45, 77, 101, 109, 117, 125,
];

fn exchange(io: &mut impl LightingIo, request: &[u8; 64]) -> io::Result<[u8; 64]> {
    io.output(*request)?;
    for _ in 0..5 {
        let mut reply = [0; 64];
        if io.read(&mut reply, 200)? != 64 || reply[0] != request[0] {
            continue;
        }
        if reply[1..4] != request[1..4]
            || reply[5..7] != request[5..7]
            || reply[7] != 0
            || reply[4] != request[4]
        {
            return Err(Error::other("invalid EVision acknowledgement"));
        }
        return Ok(reply);
    }
    Err(Error::other("EVision reply timeout"))
}

///
/// # Errors
/// Returns an error if the layout is incompatible or a reply is malformed.
pub fn direct(io: &mut impl LightingIo, product: u16, c: Rgb8) -> io::Result<()> {
    let keys: &[u8] = match product {
        0x5055 => &COMPACT,
        0x50f6 => &WK870,
        _ => return Err(Error::other("unknown keyboard layout")),
    };
    io.drain::<64>()?;
    let query = report(CMD_READ_CAPABILITIES, 0, &[0; 7], false).map_err(Error::other)?;
    let reply = exchange(io, query.as_bytes())?;
    if reply[4] != 7 || reply[8..10] != [0xaa, 0x55] {
        return Err(Error::other("invalid EVision capabilities"));
    }
    let mut colors = vec![0; usize::from(reply[13]) * 3];
    for &key in keys {
        let start = usize::from(key) * 3;
        colors
            .get_mut(start..start + 3)
            .ok_or_else(|| Error::other("EVision firmware key map is too small"))?
            .copy_from_slice(&[c.r, c.g, c.b]);
    }
    for frame in chunk(CMD_V2_DYNAMIC, &colors, V2_CHUNK, false).map_err(Error::other)? {
        exchange(io, frame.as_bytes())?;
    }
    Ok(())
}
