//! Kraken 2024 Plus uses a single 512-byte GRB frame for the fan channel.
use openrustygb_domain::Rgb8;
use openrustygb_driver_api::LightingIo;
use std::io::{self, Error};

fn topology(io: &mut impl LightingIo) -> io::Result<usize> {
    let mut request = [0; 512];
    request[..2].copy_from_slice(&[0x20, 3]);
    io.drain::<512>()?;
    io.output(request)?;
    for _ in 0..5 {
        let mut reply = [0; 512];
        if io.read(&mut reply, 200)? != 512 || reply[..2] != [0x21, 3] {
            continue;
        }
        let mut total = 0;
        for &id in &reply[15..21] {
            total += match id {
                0 => 0,
                0x2a => 24,
                _ => usize::from(
                    super::accessory(id)
                        .ok_or_else(|| Error::other("unknown Kraken accessory"))?
                        .led_count,
                ),
            };
        }
        if (1..=40).contains(&total) {
            return Ok(total);
        }
        return Err(Error::other("unsupported Kraken fan LED count"));
    }
    Err(Error::other("no Kraken topology response"))
}

///
/// # Errors
/// Returns an error if the fan topology or frame cannot be confirmed.
pub fn direct(io: &mut impl LightingIo, c: Rgb8) -> io::Result<()> {
    let count = topology(io)?;
    let mut frame = [0; 512];
    frame[..4].copy_from_slice(&[0x26, 0x14, 1, 1]);
    for led in frame[4..4 + count * 3].as_chunks_mut::<3>().0 {
        led.copy_from_slice(&[c.g, c.r, c.b]);
    }
    io.output(frame)?;
    for _ in 0..5 {
        let mut reply = [0; 512];
        let n = io.read(&mut reply, 100)?;
        if n >= 16 && reply[..2] == [0xff, 1] && reply[14..16] == [0x26, 0x14] {
            return Ok(());
        }
    }
    Err(Error::other("unconfirmed Kraken lighting frame"))
}
