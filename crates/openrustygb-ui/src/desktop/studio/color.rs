//! Color math of the editor. A wheel light has a hue, a tint, and a peak level.

/// Round into a byte. Values outside of it end at the nearest limit.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(in crate::desktop) fn byte(value: f32) -> u8 {
    value.round().clamp(0., 255.) as u8
}

/// Hue and saturation, both from 0 to 1. Gray has hue 0.
fn hue_and_tint(color: [u8; 3]) -> [f32; 2] {
    let [red, green, blue] = color;
    let peak = red.max(green).max(blue);
    let span = f32::from(peak - red.min(green).min(blue));
    if span <= 0. {
        return [0., 0.];
    }
    let part = |a: u8, b: u8| (f32::from(a) - f32::from(b)) / span;
    let sixth = if peak == red {
        part(green, blue).rem_euclid(6.)
    } else if peak == green {
        part(blue, red) + 2.
    } else {
        part(red, green) + 4.
    };
    [sixth / 6., span / f32::from(peak)]
}

/// Color of a hue and a saturation, with `peak` as its brightest channel.
fn from_hue(hue: f32, tint: f32, peak: u8) -> [u8; 3] {
    let peak = f32::from(peak);
    [5_f32, 3., 1.].map(|offset| {
        let at = (offset + hue * 6.).rem_euclid(6.);
        let fall = at.min(4. - at).clamp(0., 1.);
        byte(peak - peak * tint * fall)
    })
}

/// Hue, tint, and level, all from 0 to 1, as the color controls show them.
pub(super) fn to_spot(color: [u8; 3]) -> [f32; 3] {
    let [hue, tint] = hue_and_tint(color);
    let peak = color.into_iter().max().unwrap_or_default();
    [hue, tint, f32::from(peak) / 255.]
}

pub(super) fn from_spot([hue, tint, level]: [f32; 3]) -> [u8; 3] {
    from_hue(hue, tint, byte(level * 255.))
}

/// Relative luminance, from 0 to 1.
fn luminance(color: [u8; 3]) -> f32 {
    let [red, green, blue] = color.map(|part| (f32::from(part) / 255.).powf(2.2));
    red * 0.2126 + green * 0.7152 + blue * 0.0722
}

/// Contrast ratio of two colors, from 1 to 21.
fn contrast(one: [u8; 3], other: [u8; 3]) -> f32 {
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

/// The color of the light as an accent of the interface. It gets as much white or black as
/// it needs to be read on the walls, so a dark or pale choice cannot hide a control.
pub(in crate::desktop) fn accent(color: [u8; 3], light: bool) -> [u8; 3] {
    let (walls, toward, enough) = if light {
        ([0xf4, 0xf4, 0xf6], 0., 5.2)
    } else {
        ([0x1d, 0x1d, 0x21], 255., 6.)
    };
    let mixed = |part: u8| {
        let part = f32::from(part) / 24.;
        color.map(|value| byte(f32::from(value) * (1. - part) + toward * part))
    };
    (0..24)
        .map(mixed)
        .find(|color| contrast(*color, walls) >= enough)
        .unwrap_or_else(|| mixed(24))
}

/// `color` at full strength, and how bright it is from 0 to 1.
///
/// A dim color then makes a weak glow instead of a dark cloud.
pub(in crate::desktop) fn light(color: [u8; 3]) -> ([u8; 3], f32) {
    let peak = f32::from(color.into_iter().max().unwrap_or_default());
    if peak <= 0. {
        return ([0; 3], 0.);
    }
    let full = color.map(|part| byte(f32::from(part) * 255. / peak));
    (full, peak / 255.)
}

#[cfg(test)]
mod tests {
    use super::{accent, contrast, from_hue, from_spot, hue_and_tint, light, to_spot};

    #[test]
    fn colors_survive_the_way_through_hue_and_tint() {
        for color in [
            [255, 0, 0],
            [255, 128, 0],
            [0, 255, 7],
            [0, 229, 207],
            [12, 34, 200],
            [255, 0, 255],
            [255, 0, 1],
            [90, 90, 90],
            [255, 255, 255],
            [0, 0, 0],
        ] {
            let [hue, tint] = hue_and_tint(color);
            let peak = color.into_iter().max().unwrap();
            assert_eq!(from_hue(hue, tint, peak), color);
            assert_eq!(from_spot(to_spot(color)), color);
        }
        assert_eq!(from_hue(1., 1., 255), [255, 0, 0], "both ends are red");
    }

    #[test]
    fn a_dim_color_keeps_its_hue_and_loses_strength() {
        assert!(light([0; 3]).1 <= 0.);
        let (hue, strength) = light([64, 0, 32]);
        assert_eq!(hue, [255, 0, 128]);
        assert!((strength - 64. / 255.).abs() < 1e-6);
    }

    #[test]
    fn every_light_gives_a_readable_accent() {
        for color in [
            [0, 0, 0],
            [255, 255, 255],
            [0, 0, 255],
            [255, 255, 0],
            [255, 0, 0],
            [0, 229, 207],
            [20, 0, 40],
        ] {
            let dark = accent(color, false);
            assert!(contrast(dark, [0x1d, 0x1d, 0x21]) >= 6.);
            assert!(contrast(dark, [0x11, 0x11, 0x13]) >= 6., "text on it");
            let pale = accent(color, true);
            assert!(contrast(pale, [0xf4, 0xf4, 0xf6]) >= 5.2);
            assert!(contrast(pale, [255; 3]) >= 5.2, "text on it");
        }
        assert_eq!(accent([0, 229, 207], false), [0, 229, 207]);
    }
}
