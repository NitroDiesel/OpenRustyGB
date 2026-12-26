//! Key names, the visual layout and the hardware address of each key.

use crate::KEY_COUNT;

const NA: u8 = 0xFF;
const MATRIX_WIDTH: usize = 16;
const MATRIX_HEIGHT: usize = 6;
const ADDRESS_WIDTH: usize = 15;

/// Visual layout. Values index `KEY_NAMES`.
#[rustfmt::skip]
const LAYOUT: [[u8; MATRIX_WIDTH]; MATRIX_HEIGHT] = [
    [0,  6,  9, 15, 20, 25, 30, 36, 41, 46, 51, 57, 63, 69, 73, 78],
    [1,  7, 10, 16, 21, 26, 31, 37, 42, 47, 52, 58, 64, 70, NA, 79],
    [2, NA, 11, 17, 22, 27, 32, 38, 43, 48, 53, 59, 65, 71, 74, 80],
    [3, NA, 12, 18, 23, 28, 33, 39, 44, 49, 54, 60, 66, NA, 75, 81],
    [4, NA, 13, 19, 24, 29, 34, 40, 45, 50, 55, 61, 67, NA, 76, 82],
    [5,  8, 14, NA, 84, NA, 35, NA, 85, NA, 56, 62, 68, 72, 77, 83],
];

/// Hardware rows and columns. Values index `KEY_NAMES`.
#[rustfmt::skip]
const ADDRESSES: [[u8; ADDRESS_WIDTH]; MATRIX_HEIGHT] = [
    [0,  6,  9, 15, 20, 25, 30, 36, 41, 46, 51, 57, 63, 69, 78],
    [1,  7, 10, 16, 21, 26, 31, 37, 42, 47, 52, 58, 64, 70, 79],
    [2, 11, 17, 22, 27, 32, 38, 43, 48, 53, 59, 65, 71, 74, 80],
    [3, 12, 18, 23, 28, 33, 39, 44, 49, 54, 60, 66, 73, 75, 81],
    [4, 13, 19, 24, 29, 34, 40, 45, 50, 55, 61, NA, 67, 76, 82],
    [5,  8, 14, NA, 84, 35, 85, NA, NA, 56, 62, 68, 72, 77, 83],
];

#[rustfmt::skip]
const KEY_NAMES: [&str; KEY_COUNT] = [
    "Key: Escape",        "Key: `",             "Key: Tab",           "Key: Caps Lock",
    "Key: Left Shift",    "Key: Left Control",  "Key: F1",            "Key: 1",
    "Key: Left Windows",  "Key: F2",            "Key: 2",             "Key: Q",
    "Key: A",             "Key: Z",             "Key: Left Alt",      "Key: F3",
    "Key: 3",             "Key: W",             "Key: S",             "Key: X",
    "Key: F4",            "Key: 4",             "Key: E",             "Key: D",
    "Key: C",             "Key: F5",            "Key: 5",             "Key: R",
    "Key: F",             "Key: V",             "Key: F6",            "Key: 6",
    "Key: T",             "Key: G",             "Key: B",             "Key: Space",
    "Key: F7",            "Key: 7",             "Key: Y",             "Key: H",
    "Key: N",             "Key: F8",            "Key: 8",             "Key: U",
    "Key: J",             "Key: M",             "Key: F9",            "Key: 9",
    "Key: I",             "Key: K",             "Key: ,",             "Key: F10",
    "Key: 0",             "Key: O",             "Key: L",             "Key: .",
    "Key: Right Alt",     "Key: F11",           "Key: -",             "Key: P",
    "Key: ;",             "Key: /",             "Key: Right Fn",      "Key: F12",
    "Key: =",             "Key: [",             "Key: '",             "Key: Right Shift",
    "Key: Right Control", "Key: Print Screen",  "Key: Backspace",     "Key: ]",
    "Key: Left Arrow",    "Key: Pause/Break",   "Key: \\ (ANSI)",     "Key: Enter",
    "Key: Up Arrow",      "Key: Down Arrow",    "Key: Delete",        "Key: Home",
    "Key: Page Up",       "Key: Page Down",     "Key: End",           "Key: Right Arrow",
    "Space Left LED",     "Space Right LED",
];

/// Keys in LED order, which is the visual layout read row by row.
fn keys() -> impl Iterator<Item = u8> {
    LAYOUT.into_iter().flatten().filter(|key| *key != NA)
}

pub(crate) fn key_names() -> impl Iterator<Item = &'static str> {
    keys().map(|key| KEY_NAMES[usize::from(key)])
}

/// LED index at each cell of the visual layout, or `None` for a gap.
#[must_use]
pub fn matrix_map() -> [[Option<usize>; MATRIX_WIDTH]; MATRIX_HEIGHT] {
    let mut leds = 0..;
    LAYOUT.map(|row| row.map(|key| if key == NA { None } else { leds.next() }))
}

/// Hardware row and column of the key at `led` in LED order.
#[must_use]
pub fn key_address(led: usize) -> Option<(u8, u8)> {
    let key = keys().nth(led)?;
    let position = ADDRESSES.iter().flatten().position(|cell| *cell == key)?;
    let row = u8::try_from(position / ADDRESS_WIDTH).ok()?;
    let column = u8::try_from(position % ADDRESS_WIDTH).ok()?;
    Some((row, column))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_maps_contain_every_key_once() {
        let sorted = |keys: Vec<u8>| {
            let mut keys: Vec<_> = keys.into_iter().filter(|key| *key != NA).collect();
            keys.sort_unstable();
            keys
        };
        let expected: Vec<u8> = (0..86).collect();
        assert_eq!(sorted(LAYOUT.concat()), expected);
        assert_eq!(sorted(ADDRESSES.concat()), expected);

        let map = matrix_map();
        assert_eq!(map[0][0], Some(0));
        assert_eq!(map[1][0], Some(16));
        assert_eq!(map[1][14], None);
        assert_eq!(map[5][15], Some(KEY_COUNT - 1));
    }

    #[test]
    fn hardware_addresses_differ_from_the_visual_layout() {
        let address = |name: &str| {
            let led = key_names().position(|led| led == name).unwrap();
            key_address(led).unwrap()
        };
        assert_eq!(address("Key: Escape"), (0, 0));
        assert_eq!(address("Key: Delete"), (0, 14));
        // Pause/Break is drawn on row 0 but wired to row 3.
        assert_eq!(address("Key: Pause/Break"), (3, 12));
        assert_eq!(address("Key: Q"), (2, 1));
        assert_eq!(address("Key: Right Shift"), (4, 12));
        assert_eq!(address("Key: Space"), (5, 5));
        assert_eq!(address("Space Left LED"), (5, 4));
        assert_eq!(address("Space Right LED"), (5, 6));
        assert_eq!(key_address(KEY_COUNT), None);
    }
}
