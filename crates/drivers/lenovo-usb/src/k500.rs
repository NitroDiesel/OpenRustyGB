//! The keyboard automatically saves static mode.
use openrustygb_domain::Rgb8;
use openrustygb_driver_api::LightingIo;
use std::io;

///
/// # Errors
/// Returns an error if the setup or static color transfer fails.
pub fn solid(io: &mut impl LightingIo, c: Rgb8) -> io::Result<()> {
    let mut report = [0; 65];
    report[1..5].copy_from_slice(&[1, 1, 2, 3]);
    report[17..47].copy_from_slice(&[
        c.r, c.g, c.b, 0, 255, 255, 255, 0, 0, 255, 0, 0, 0, 0, 255, 0, 255, 0, 255, 0, 255, 0,
        255, 255, 0, 0, 0, 255, 255, 0,
    ]);
    io.feature([0, 0x14, 0, 0x5a, 0, 0, 0, 0, 0])?;
    io.output(report)
}
