//! One command can address both zones when their colors agree.
use openrustygb_domain::Rgb8;
use openrustygb_driver_api::LightingIo;
use std::io;

fn zone(io: &mut impl LightingIo, mask: u8, c: Rgb8) -> io::Result<()> {
    let mut buf = [0; 193];
    buf[1..3].copy_from_slice(&[0x40, 0xc6]);
    buf[7] = 10;
    buf[9] = 0x6e;
    buf[11] = 0x82;
    buf[65..74].copy_from_slice(&[0x51, 0x87, 0xd0, 4, mask, c.r, c.g, c.b, 100]);
    buf[74] = buf[65..74].iter().fold(0x6e, |a, b| a ^ b);
    io.output(buf)?;
    io.delay(200);
    Ok(())
}

///
/// # Errors
/// Returns an error if either monitor zone transfer fails.
pub fn direct(io: &mut impl LightingIo, [logo, power]: [Rgb8; 2]) -> io::Result<()> {
    if logo == power {
        return zone(io, 9, logo);
    }
    zone(io, 1, logo)?;
    zone(io, 8, power)
}
