//! Fixed facts about the three products: picture areas, layout differences, effects and lights.

use openrustygb_driver_hyperx_microphone_v2::MATRIX_MAP;

/// Left, top, right and bottom in picture pixels.
pub(super) type Area = [f32; 4];

/// One PNG in the NGENUITY asset library. The crop drops empty margins and side views.
pub(super) struct Picture {
    pub(super) resource: &'static str,
    pub(super) hash: [u8; 32],
    pub(super) size: [f32; 2],
    pub(super) crop: Area,
    pub(super) alt: &'static str,
}

const KEYBOARD_SIZE: [f32; 2] = [1878., 600.];
const KEYBOARD_CROP: Area = [240., 0., 1638., 600.];
/// The key field. Legends and gaps in the picture are transparent, so light shows through.
pub(super) const KEY_FIELD: Area = [296., 48., 1592., 552.];

/// The first three entries follow [`LAYOUTS`].
pub(super) const PICTURES: [Picture; 5] = [
    Picture {
        resource: "/Keyboards/AlloyRise75/US_87_LIGHT.png",
        hash: sha256("55204bafbe9d926f1485b1c7b9d506ed422bedacdb93ca6dcf59dae71d25a2fa"),
        size: KEYBOARD_SIZE,
        crop: KEYBOARD_CROP,
        alt: "Alloy Rise 75 with the US layout",
    },
    Picture {
        resource: "/Keyboards/AlloyRise75/UK_88_LIGHT.png",
        hash: sha256("cce5cf52e6b8a3df2c923abbde686bc70055efa4336e38443c220454a125ccfa"),
        size: KEYBOARD_SIZE,
        crop: KEYBOARD_CROP,
        alt: "Alloy Rise 75 with the UK layout",
    },
    Picture {
        resource: "/Keyboards/AlloyRise75/JP_91_LIGHT.png",
        hash: sha256("0206bc0481f75265a964082488ed899c0ccbfc3a1e3610764fa995aa22f737ea"),
        size: KEYBOARD_SIZE,
        crop: KEYBOARD_CROP,
        alt: "Alloy Rise 75 with the Japan layout",
    },
    Picture {
        resource: "/Headsets/CloudFlight2/RGB.png",
        hash: sha256("aaf505a39be376698ce69762949e85a750729832e5892ad65dc76b62cda66f8a"),
        size: [1282., 868.],
        crop: [146., 0., 1136., 868.],
        alt: "Cloud Flight 2 headset",
    },
    Picture {
        resource: "/Microphones/QuadCast2S/RGB.png",
        hash: sha256("f6bb7e935e595424333948e29788de1c384910a01bec0a1f603c91b28245fc77"),
        size: [1282., 868.],
        crop: [466., 0., 816., 868.],
        alt: "QuadCast 2 S microphone",
    },
];
pub(super) const HEADSET: usize = 3;
pub(super) const MICROPHONE: usize = 4;

/// Layout name and the number of keys in its picture, without the dial.
pub(super) const LAYOUTS: [(&str, u8); 3] = [("US", 80), ("UK", 81), ("Japan", 84)];

/// A part of the keyboard, with its description and picture areas for each of [`LAYOUTS`].
pub(super) struct Topic {
    pub(super) name: &'static str,
    pub(super) notes: [&'static str; 3],
    pub(super) marks: [&'static [Area]; 3],
}

pub(super) const TOPICS: [Topic; 4] = [
    Topic {
        name: "Enter",
        notes: [
            "One row high, with \\ | above it.",
            "Two rows high, with # ~ to its left.",
            "Two rows high, with ] to its left.",
        ],
        marks: [
            &[[1323., 316., 1484., 383.], [1383., 235., 1484., 302.]],
            &[[1383., 235., 1484., 383.], [1320., 316., 1381., 383.]],
            &[[1383., 235., 1484., 383.], [1320., 316., 1381., 383.]],
        ],
    },
    Topic {
        name: "Left Shift",
        notes: [
            "Wide, next to Z.",
            "Short, with \\ | before Z.",
            "Slightly shorter than US, next to Z.",
        ],
        marks: [
            &[[294., 396., 456., 463.]],
            &[[294., 396., 373., 463.], [393., 396., 454., 463.]],
            &[[294., 396., 436., 463.]],
        ],
    },
    Topic {
        name: "Number row",
        notes: [
            "Starts with ` ~ and ends with a wide Backspace.",
            "Adds £ on 3 and € on 4. Backspace is wide.",
            "Starts with E/J. ¥ sits before a one-key Backspace.",
        ],
        marks: [
            &[[294., 154., 355., 221.], [1342., 154., 1484., 221.]],
            &[[535., 154., 676., 221.], [1342., 154., 1484., 221.]],
            &[[294., 154., 355., 221.], [1342., 154., 1484., 221.]],
        ],
    },
    Topic {
        name: "Bottom row",
        notes: [
            "Alt and Fn follow a wide space bar.",
            "AltGr and Fn follow a wide space bar.",
            "Conversion keys flank a shorter space bar. Kana replaces right Alt.",
        ],
        marks: [
            &[[598., 477., 1282., 543.]],
            &[[598., 477., 1282., 543.]],
            &[[598., 477., 1282., 543.]],
        ],
    },
];

/// NGENUITY's Cloud Flight 2 PC/PS effects. All nine run in software. For the five that also
/// run on the headset, the pair says whether color and speed can be changed there.
pub(super) const EFFECTS: [(&str, Option<(bool, bool)>); 9] = [
    ("Solid", Some((true, false))),
    ("Breathing", Some((true, true))),
    ("Alternating", Some((true, true))),
    ("Wave", Some((false, true))),
    ("Spectrum wave", Some((false, true))),
    ("Confetti", None),
    ("Sunrise", None),
    ("Swipe", None),
    ("Twilight", None),
];

pub(super) const COLUMNS: u8 = 12;
pub(super) const ROWS: u8 = 9;
const LIGHTS: u8 = COLUMNS * ROWS;
const _: () = assert!(MATRIX_MAP.len() == LIGHTS as usize);

/// Row and column counted from 1, and the LED index the Rust driver uses.
pub(super) fn locate(light: u8) -> (u8, u8, u8) {
    (
        light / COLUMNS + 1,
        light % COLUMNS + 1,
        MATRIX_MAP[usize::from(light)],
    )
}

/// The neighboring light for an arrow key, or `None` for other keys. Edges do not wrap.
pub(super) fn neighbor(light: u8, key: &str) -> Option<u8> {
    let (row, column) = (light / COLUMNS, light % COLUMNS);
    Some(match key {
        "left" if column > 0 => light - 1,
        "right" if column + 1 < COLUMNS => light + 1,
        "up" if row > 0 => light - COLUMNS,
        "down" if row + 1 < ROWS => light + COLUMNS,
        "left" | "right" | "up" | "down" => light,
        _ => return None,
    })
}

/// Places an area inside another one: left, top, width and height as fractions of `within`.
pub(super) fn fractions(area: Area, within: Area) -> [f32; 4] {
    let (width, height) = (within[2] - within[0], within[3] - within[1]);
    [
        (area[0] - within[0]) / width,
        (area[1] - within[1]) / height,
        (area[2] - area[0]) / width,
        (area[3] - area[1]) / height,
    ]
}

/// Decodes a lowercase SHA-256 at compile time. A malformed one does not build.
const fn sha256(hex: &str) -> [u8; 32] {
    const fn digit(byte: u8) -> u8 {
        match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            _ => panic!("not a lowercase hex digit"),
        }
    }
    let hex = hex.as_bytes();
    assert!(hex.len() == 64);
    let mut hash = [0; 32];
    let mut index = 0;
    while index < hash.len() {
        hash[index] = digit(hex[index * 2]) << 4 | digit(hex[index * 2 + 1]);
        index += 1;
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_follow_the_layouts_and_crop_inside_their_canvas() {
        assert_eq!((LAYOUTS.len(), HEADSET, MICROPHONE), (3, 3, 4));
        assert_eq!(PICTURES[0].hash[..4], [0x55, 0x20, 0x4b, 0xaf]);
        for picture in &PICTURES {
            let [left, top, right, bottom] = picture.crop;
            let [width, height] = picture.size;
            assert!(0. <= left && left < right && right <= width);
            assert!(0. <= top && top < bottom && bottom <= height);
        }
    }

    #[test]
    fn marks_stay_on_the_keys() {
        for [left, top, right, bottom] in TOPICS.iter().flat_map(|topic| topic.marks).flatten() {
            assert!(left < right && top < bottom);
            assert!(*left >= KEY_FIELD[0] - 3. && *right <= KEY_FIELD[2] + 3.);
            assert!(*top >= KEY_FIELD[1] - 3. && *bottom <= KEY_FIELD[3] + 3.);
        }
    }

    #[test]
    fn areas_scale_with_the_crop() {
        let close = |area: Area, within: Area, expected: [f32; 4]| {
            fractions(area, within)
                .iter()
                .zip(expected)
                .all(|(value, expected)| (value - expected).abs() < 1e-6)
        };
        assert!(close(KEYBOARD_CROP, KEYBOARD_CROP, [0., 0., 1., 1.]));
        let within = [100., 50., 300., 150.];
        assert!(close(
            [150., 75., 200., 100.],
            within,
            [0.25, 0.25, 0.25, 0.25]
        ));
        // The full canvas hangs over the crop, so the image needs a negative offset.
        assert!(close([0., 0., 400., 200.], within, [-0.5, -0.5, 2., 2.]));
    }

    #[test]
    fn arrows_move_one_light_and_stop_at_the_edges() {
        assert_eq!(locate(0), (1, 1, 26));
        assert_eq!(locate(LIGHTS - 1), (9, 12, 17));
        for (light, key) in [
            (0, "left"),
            (0, "up"),
            (COLUMNS - 1, "right"),
            (COLUMNS, "left"),
            (LIGHTS - 1, "down"),
            (LIGHTS - 1, "right"),
        ] {
            assert_eq!(neighbor(light, key), Some(light));
        }
        assert_eq!(neighbor(0, "right"), Some(1));
        assert_eq!(neighbor(0, "down"), Some(COLUMNS));
        assert_eq!(neighbor(0, "enter"), None);
        // LED 107, then right to LED 0 and up to LED 1.
        assert_eq!(locate(105), (9, 10, 107));
        assert_eq!(neighbor(105, "right").map(locate), Some((9, 11, 0)));
        assert_eq!(neighbor(106, "up").map(locate), Some((8, 11, 1)));
    }
}
