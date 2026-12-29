//! The LC III has a four-pixel direct frame with a trailing marker.
use openrustygb_domain::Rgb8;

#[must_use]
pub fn direct(colors: [Rgb8; 4]) -> [u8; 65] {
    let mut bytes = [0; 65];
    bytes[..5].copy_from_slice(&[0xec, 0x40, 0, 0xff, 4]);
    for (dest, c) in bytes[5..17].as_chunks_mut::<3>().0.iter_mut().zip(colors) {
        dest.copy_from_slice(&[c.r, c.g, c.b]);
    }
    bytes[17..20].copy_from_slice(&[0x77, 0x10, 0xf3]);
    bytes
}
