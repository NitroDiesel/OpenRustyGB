//! Temporary direct sessions for the XTD and Vulcan II Mini.
use super::{VulcanLed, vulcan_colors};
use openrustygb_domain::Rgb8;
use openrustygb_driver_api::LightingIo;
use std::io::{self, Error};

/// Release the direct overlay after three seconds, even on a failed transfer.
///
/// # Errors
/// Returns an error if setup, color transfer or release fails.
pub fn xtd(io: &mut impl LightingIo, c: Rgb8) -> io::Result<()> {
    let mut packet = [0; 16];
    packet[..4].copy_from_slice(&[16, 16, 2, 1]);
    for led in packet[4..].as_chunks_mut::<3>().0 {
        led.copy_from_slice(&[c.r, c.g, c.b]);
    }
    let result = io.feature(packet);
    if result.is_ok() {
        io.delay(3000);
    }
    let mut release = [0; 16];
    release[..4].copy_from_slice(&[16, 16, 0, 255]);
    result.and(io.feature(release))
}

pub(super) const MINI_SLOTS: [u32; 69] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20, 21, 23, 24, 25, 26, 27,
    28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 42, 43, 45, 46, 48, 49, 50, 51, 52, 53, 54,
    55, 56, 57, 58, 59, 60, 61, 62, 64, 65, 66, 68, 70, 71, 72, 73, 74, 75, 76,
];

/// Both handles must belong to the same keyboard.
///
/// # Errors
/// Returns an error if setup, color transfer or release fails.
pub fn mini(ctrl: &mut impl LightingIo, led: &mut impl LightingIo, color: Rgb8) -> io::Result<()> {
    let keys = std::array::from_fn::<_, 69, _>(|i| VulcanLed {
        index: u32::try_from(i).unwrap_or_default(),
        color,
    });
    let frames =
        vulcan_colors(0x2f09, 0, 0, &keys).map_err(|_| Error::other("invalid Mini frame"))?;
    let result = (|| {
        ctrl.feature([14, 5, 1, 0, 0])?;
        for frame in frames {
            led.output(frame)?;
        }
        ctrl.delay(3000);
        Ok(())
    })();
    result.and(ctrl.feature([14, 5, 0, 0, 0]))
}
