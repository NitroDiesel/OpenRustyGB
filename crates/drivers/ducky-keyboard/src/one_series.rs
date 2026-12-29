//! One Series live paint uses acknowledged 64-byte payloads.
use openrustygb_domain::Rgb8;
use openrustygb_driver_api::LightingIo;
use std::io::{self, Error};

fn exchange(io: &mut impl LightingIo, payload: &[u8]) -> io::Result<()> {
    let mut packet = [0; 65];
    packet[1..=payload.len()].copy_from_slice(payload);
    io.output(packet)?;
    if io.read(&mut [0; 64], 100)? != 64 {
        return Err(Error::other("incomplete One Series acknowledgement"));
    }
    Ok(())
}

///
/// # Errors
/// Returns an error if a mode switch or live paint command is unacknowledged.
pub fn paint(io: &mut impl LightingIo, c: Rgb8) -> io::Result<()> {
    let result = (|| {
        exchange(io, &[0x41, 1])?;
        io.delay(10);
        exchange(io, &[0x51, 0x28, 0, 0, 0xfe])?;
        io.delay(20);
        exchange(io, &[0x41, 2])?;
        io.delay(20);
        exchange(io, &[0xc0, 0xf0, 0, 0, 1])?;
        exchange(io, &[0xc0, 0, 0, 0, c.r, c.g, c.b])
    })();
    if result.is_err() {
        let _ = exchange(io, &[0x41, 0]);
    }
    result
}
