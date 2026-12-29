//! V3 static lighting is stored in the current onboard profile.
use openrustygb_domain::Rgb8;
use openrustygb_driver_api::LightingIo;
use std::io::{self, Error};

fn command<const N: usize>(
    io: &mut impl LightingIo,
    cmd: u8,
    addr: u16,
    data: &[u8],
) -> io::Result<()> {
    let mut buf = [0; N];
    buf[1] = cmd;
    buf[2] = 0x81;
    buf[3..5].copy_from_slice(&addr.to_le_bytes());
    buf[5] = u8::try_from(data.len().max(1)).map_err(Error::other)?;
    buf[7..7 + data.len()].copy_from_slice(data);
    io.output(buf)?;
    io.delay(if N == 33 { 20 } else { 3 });
    Ok(())
}

fn program<const OUT: usize, const IN: usize>(
    io: &mut impl LightingIo,
    ck351: bool,
    c: Rgb8,
) -> io::Result<()> {
    let (profile_reg, stride, mode_reg) = if ck351 {
        (0x244, 0x91, 0x90)
    } else {
        (0x324, 0xc9, 0xc8)
    };
    io.drain::<IN>()?;
    command::<OUT>(io, 2, profile_reg, &[])?;
    let mut reply = [0; IN];
    if io.read(&mut reply, 200)? < 7 || reply[0] != 2 || reply[6] >= 4 {
        return Err(Error::other("unconfirmed keyboard profile"));
    }
    let base = u16::from(reply[6]) * stride;
    command::<OUT>(io, 1, base + mode_reg, &[0])?;
    let params = [255, 255, 2, c.r, c.g, c.b, 0, 0, 0, 6];
    command::<OUT>(io, 1, base, &params[..if ck351 { 9 } else { 10 }])
}

///
/// # Errors
/// Returns an error if the active profile cannot be confirmed or a report fails.
pub fn solid(io: &mut impl LightingIo, product: u16, color: Rgb8) -> io::Result<()> {
    match product {
        0x014F | 0x016D | 0x01EE | 0x016F => program::<65, 64>(io, product == 0x014F, color),
        0x0183 | 0x01F2 | 0x01C3 => program::<33, 32>(io, false, color),
        _ => Err(Error::other("unknown V3 keyboard")),
    }
}
