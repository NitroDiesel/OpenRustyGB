//! Native `rgb2hsv` and the `QMK` hue byte.
//!
//! Keychron and Vial direct packets store hue as
//! `(unsigned char)((float)hue * (256.0f / 360.0f))`.

#![forbid(unsafe_code)]

use openrustygb_domain::Rgb8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Hsv {
    pub(crate) hue: u32,
    pub(crate) saturation: u8,
    pub(crate) value: u8,
}

pub(crate) fn rgb_to_hsv(color: Rgb8) -> Hsv {
    let red = i32::from(color.r);
    let green = i32::from(color.g);
    let blue = i32::from(color.b);
    let max_channel = red.max(green.max(blue));
    let min_channel = red.min(green.min(blue));
    let delta = max_channel - min_channel;
    if delta == 0 {
        return Hsv {
            hue: u32::MAX,
            saturation: 0,
            value: u8::try_from(max_channel).unwrap_or(0),
        };
    }
    let mut hue = if red == max_channel {
        ((green - blue) * 60) / delta
    } else if green == max_channel {
        ((blue - red) * 60) / delta + 120
    } else {
        ((red - green) * 60) / delta + 240
    };
    if hue < 0 {
        hue += 360;
    }
    let saturation = (256 * delta - 8) / max_channel;
    Hsv {
        hue: u32::try_from(hue).unwrap_or(0),
        saturation: u8::try_from(saturation).unwrap_or(0),
        value: u8::try_from(max_channel).unwrap_or(0),
    }
}

/// Native `(unsigned char)((float)hue * (256.0f / 360.0f))`.
///
/// Achromatic `rgb2hsv` stores hue as unsigned `-1`. That product does not fit
/// in a signed 32-bit conversion and becomes `0` on `x86_64`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
pub(crate) fn hue_byte(hue: u32) -> u8 {
    let scaled = (hue as f32) * (256.0_f32 / 360.0_f32);
    if !(0.0..(i32::MAX as f32)).contains(&scaled) {
        return 0;
    }
    let truncated = scaled as i32;
    truncated as u8
}

pub(crate) fn write_hsv(bytes: &mut [u8], offset: usize, color: Rgb8) {
    let hsv = rgb_to_hsv(color);
    bytes[offset] = hue_byte(hsv.hue);
    bytes[offset + 1] = hsv.saturation;
    bytes[offset + 2] = hsv.value;
}

#[cfg(test)]
mod tests {
    use super::{hue_byte, rgb_to_hsv};
    use openrustygb_domain::Rgb8;

    #[test]
    fn matches_native_rgb2hsv_samples() {
        let samples = [
            (Rgb8::new(255, 0, 0), 0_u32, 255_u8, 255_u8, 0_u8),
            (Rgb8::new(0, 255, 0), 120, 255, 255, 85),
            (Rgb8::new(0, 0, 255), 240, 255, 255, 170),
            (Rgb8::new(255, 255, 255), u32::MAX, 0, 255, 0),
            (Rgb8::new(1, 2, 3), 210, 168, 3, 149),
            (Rgb8::new(128, 64, 32), 20, 191, 128, 14),
            (Rgb8::new(0, 0, 0), u32::MAX, 0, 0, 0),
            (Rgb8::new(255, 128, 0), 30, 255, 255, 21),
        ];
        for (color, hue, saturation, value, byte) in samples {
            let hsv = rgb_to_hsv(color);
            assert_eq!(hsv.hue, hue, "{color:?}");
            assert_eq!(hsv.saturation, saturation, "{color:?}");
            assert_eq!(hsv.value, value, "{color:?}");
            assert_eq!(hue_byte(hsv.hue), byte, "{color:?}");
        }
    }
}
