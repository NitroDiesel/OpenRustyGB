//! V70 stores its shared palette in profile zero. Preserve every non-lighting byte.
use openrustygb_domain::Rgb8;
use openrustygb_driver_api::LightingIo;
use std::io::{self, Error};

fn command(io: &mut impl LightingIo, cmd: u8, profile: u8, len: u8) -> io::Result<u8> {
    let mut bytes = [0, cmd, profile, len, 0, 0, 0, 0, 0];
    bytes[8] = 255 - cmd.wrapping_add(profile).wrapping_add(len);
    io.feature(bytes)?;
    io.delay(20);
    let reply = io.get::<9>(0)?;
    if reply[1] != cmd {
        return Err(Error::other("unexpected V70 acknowledgement"));
    }
    Ok(reply[2])
}

fn read_profile(io: &mut impl LightingIo, profile: u8) -> io::Result<[u8; 128]> {
    io.drain::<64>()?;
    command(io, 0x8c, profile, 0)?;
    let mut data = [0; 128];
    for chunk in data.as_chunks_mut::<64>().0 {
        let mut block = [0; 64];
        if io.read(&mut block, 500)? != 64 {
            return Err(Error::other("incomplete V70 profile"));
        }
        chunk.copy_from_slice(&block);
    }
    Ok(data)
}

fn update(
    io: &mut impl LightingIo,
    index: u8,
    before: &[u8; 128],
    after: &[u8; 128],
) -> io::Result<()> {
    if before == after {
        return Ok(());
    }
    command(io, 0x0c, index, 128)?;
    for chunk in after.as_chunks::<64>().0 {
        let mut packet = [0; 65];
        packet[1..].copy_from_slice(chunk);
        io.output(packet)?;
        io.delay(20);
    }
    if read_profile(io, index)? != *after {
        return Err(Error::other("V70 profile verification failed"));
    }
    Ok(())
}

///
/// # Errors
/// Returns an error if the profile changes, readback differs or a transfer fails.
pub fn solid(io: &mut impl LightingIo, c: Rgb8) -> io::Result<()> {
    let active = command(io, 0x82, 0, 0)?;
    if active > 3 {
        return Err(Error::other("unsupported V70 profile"));
    }
    let palette = read_profile(io, 0)?;
    let current = if active == 0 {
        palette
    } else {
        read_profile(io, active)?
    };
    let mut colors = palette;
    for slot in colors[0x18..0x30].as_chunks_mut::<3>().0 {
        slot.copy_from_slice(&[c.r, c.g, c.b]);
    }
    let mut next = if active == 0 { colors } else { current };
    next[0x47..0x4a].copy_from_slice(&[1, 255, 0]);
    if command(io, 0x82, 0, 0)? != active {
        return Err(Error::other("V70 profile changed during read"));
    }
    if active != 0 {
        update(io, 0, &palette, &colors)?;
    }
    update(io, active, &current, &next)
}
