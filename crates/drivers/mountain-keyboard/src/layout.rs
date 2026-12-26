#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Led {
    pub name: &'static str,
    pub value: u8,
}

pub const EVEREST_KEY_COUNT: usize = 87;
pub const EVEREST_NUMPAD_COUNT: usize = 17;
pub const EVEREST_EDGE_COUNT: usize = 32;
pub const EVEREST_NUMPAD_EDGE_COUNT: usize = 14;
pub const EVEREST_WHEEL_COUNT: usize = 1;
pub const EVEREST_LED_COUNT: usize = EVEREST_KEY_COUNT
    + EVEREST_NUMPAD_COUNT
    + EVEREST_EDGE_COUNT
    + EVEREST_NUMPAD_EDGE_COUNT
    + EVEREST_WHEEL_COUNT;
pub const EVEREST_KEY_SLOTS: usize = 126;
pub const EVEREST_EDGE_SLOTS: usize = 46;

pub const EVEREST_LEDS: [Led; EVEREST_LED_COUNT] = [
    Led {
        name: "Key: Escape",
        value: 0,
    },
    Led {
        name: "Key: `",
        value: 1,
    },
    Led {
        name: "Key: Tab",
        value: 2,
    },
    Led {
        name: "Key: Caps Lock",
        value: 3,
    },
    Led {
        name: "Key: Left Shift",
        value: 4,
    },
    Led {
        name: "Key: Left Control",
        value: 5,
    },
    Led {
        name: "Key: 1",
        value: 10,
    },
    Led {
        name: "Key: Left Windows",
        value: 14,
    },
    Led {
        name: "Key: F1",
        value: 9,
    },
    Led {
        name: "Key: 2",
        value: 19,
    },
    Led {
        name: "Key: Q",
        value: 11,
    },
    Led {
        name: "Key: A",
        value: 12,
    },
    Led {
        name: "Key: Z",
        value: 22,
    },
    Led {
        name: "Key: Left Alt",
        value: 23,
    },
    Led {
        name: "Key: F2",
        value: 18,
    },
    Led {
        name: "Key: 3",
        value: 28,
    },
    Led {
        name: "Key: W",
        value: 20,
    },
    Led {
        name: "Key: S",
        value: 21,
    },
    Led {
        name: "Key: X",
        value: 31,
    },
    Led {
        name: "Key: F3",
        value: 27,
    },
    Led {
        name: "Key: 4",
        value: 37,
    },
    Led {
        name: "Key: E",
        value: 29,
    },
    Led {
        name: "Key: D",
        value: 30,
    },
    Led {
        name: "Key: C",
        value: 40,
    },
    Led {
        name: "Key: F4",
        value: 36,
    },
    Led {
        name: "Key: 5",
        value: 46,
    },
    Led {
        name: "Key: R",
        value: 38,
    },
    Led {
        name: "Key: F",
        value: 39,
    },
    Led {
        name: "Key: V",
        value: 49,
    },
    Led {
        name: "Key: 6",
        value: 55,
    },
    Led {
        name: "Key: F5",
        value: 45,
    },
    Led {
        name: "Key: 7",
        value: 64,
    },
    Led {
        name: "Key: T",
        value: 47,
    },
    Led {
        name: "Key: G",
        value: 48,
    },
    Led {
        name: "Key: B",
        value: 58,
    },
    Led {
        name: "Key: Space",
        value: 41,
    },
    Led {
        name: "Key: F6",
        value: 54,
    },
    Led {
        name: "Key: 8",
        value: 73,
    },
    Led {
        name: "Key: Y",
        value: 56,
    },
    Led {
        name: "Key: H",
        value: 57,
    },
    Led {
        name: "Key: F7",
        value: 63,
    },
    Led {
        name: "Key: 9",
        value: 82,
    },
    Led {
        name: "Key: U",
        value: 65,
    },
    Led {
        name: "Key: J",
        value: 66,
    },
    Led {
        name: "Key: N",
        value: 67,
    },
    Led {
        name: "Key: F8",
        value: 72,
    },
    Led {
        name: "Key: 0",
        value: 91,
    },
    Led {
        name: "Key: I",
        value: 74,
    },
    Led {
        name: "Key: K",
        value: 75,
    },
    Led {
        name: "Key: M",
        value: 76,
    },
    Led {
        name: "Key: O",
        value: 83,
    },
    Led {
        name: "Key: L",
        value: 84,
    },
    Led {
        name: "Key: ,",
        value: 85,
    },
    Led {
        name: "Key: F9",
        value: 81,
    },
    Led {
        name: "Key: -",
        value: 100,
    },
    Led {
        name: "Key: P",
        value: 92,
    },
    Led {
        name: "Key: ;",
        value: 93,
    },
    Led {
        name: "Key: .",
        value: 94,
    },
    Led {
        name: "Key: Right Alt",
        value: 68,
    },
    Led {
        name: "Key: F10",
        value: 90,
    },
    Led {
        name: "Key: =",
        value: 109,
    },
    Led {
        name: "Key: [",
        value: 101,
    },
    Led {
        name: "Key: '",
        value: 102,
    },
    Led {
        name: "Key: /",
        value: 103,
    },
    Led {
        name: "Key: Right Windows",
        value: 77,
    },
    Led {
        name: "Key: F11",
        value: 99,
    },
    Led {
        name: "Key: Backspace",
        value: 87,
    },
    Led {
        name: "Key: ]",
        value: 110,
    },
    Led {
        name: "Key: Right Shift",
        value: 121,
    },
    Led {
        name: "Key: Right Fn",
        value: 86,
    },
    Led {
        name: "Key: F12",
        value: 108,
    },
    Led {
        name: "Key: \\ (ANSI)",
        value: 119,
    },
    Led {
        name: "Key: Enter",
        value: 120,
    },
    Led {
        name: "Key: Right Control",
        value: 95,
    },
    Led {
        name: "Key: Print Screen",
        value: 117,
    },
    Led {
        name: "Key: Insert",
        value: 96,
    },
    Led {
        name: "Key: Delete",
        value: 88,
    },
    Led {
        name: "Key: Left Arrow",
        value: 104,
    },
    Led {
        name: "Key: Scroll Lock",
        value: 114,
    },
    Led {
        name: "Key: Home",
        value: 105,
    },
    Led {
        name: "Key: End",
        value: 97,
    },
    Led {
        name: "Key: Up Arrow",
        value: 124,
    },
    Led {
        name: "Key: Down Arrow",
        value: 113,
    },
    Led {
        name: "Key: Pause/Break",
        value: 123,
    },
    Led {
        name: "Key: Page Up",
        value: 115,
    },
    Led {
        name: "Key: Page Down",
        value: 106,
    },
    Led {
        name: "Key: Right Arrow",
        value: 122,
    },
    Led {
        name: "Key: Num Lock",
        value: 6,
    },
    Led {
        name: "Key: Number Pad 7",
        value: 61,
    },
    Led {
        name: "Key: Number Pad 4",
        value: 51,
    },
    Led {
        name: "Key: Number Pad 1",
        value: 34,
    },
    Led {
        name: "Key: Number Pad 0",
        value: 78,
    },
    Led {
        name: "Key: Number Pad /",
        value: 24,
    },
    Led {
        name: "Key: Number Pad 8",
        value: 69,
    },
    Led {
        name: "Key: Number Pad 5",
        value: 52,
    },
    Led {
        name: "Key: Number Pad 2",
        value: 42,
    },
    Led {
        name: "Key: Number Pad *",
        value: 15,
    },
    Led {
        name: "Key: Number Pad 9",
        value: 70,
    },
    Led {
        name: "Key: Number Pad 6",
        value: 60,
    },
    Led {
        name: "Key: Number Pad 3",
        value: 43,
    },
    Led {
        name: "Key: Number Pad .",
        value: 79,
    },
    Led {
        name: "Key: Number Pad -",
        value: 16,
    },
    Led {
        name: "Key: Number Pad +",
        value: 7,
    },
    Led {
        name: "Key: Number Pad Enter",
        value: 33,
    },
    Led {
        name: "Keyboard Edge LED:1",
        value: 16,
    },
    Led {
        name: "Keyboard Edge LED:2",
        value: 17,
    },
    Led {
        name: "Keyboard Edge LED:3",
        value: 18,
    },
    Led {
        name: "Keyboard Edge LED:4",
        value: 19,
    },
    Led {
        name: "Keyboard Edge LED:5",
        value: 13,
    },
    Led {
        name: "Keyboard Edge LED:6",
        value: 20,
    },
    Led {
        name: "Keyboard Edge LED:7",
        value: 14,
    },
    Led {
        name: "Keyboard Edge LED:8",
        value: 21,
    },
    Led {
        name: "Keyboard Edge LED:9",
        value: 15,
    },
    Led {
        name: "Keyboard Edge LED:10",
        value: 22,
    },
    Led {
        name: "Keyboard Edge LED:11",
        value: 7,
    },
    Led {
        name: "Keyboard Edge LED:12",
        value: 23,
    },
    Led {
        name: "Keyboard Edge LED:13",
        value: 6,
    },
    Led {
        name: "Keyboard Edge LED:14",
        value: 24,
    },
    Led {
        name: "Keyboard Edge LED:15",
        value: 5,
    },
    Led {
        name: "Keyboard Edge LED:16",
        value: 25,
    },
    Led {
        name: "Keyboard Edge LED:17",
        value: 4,
    },
    Led {
        name: "Keyboard Edge LED:18",
        value: 26,
    },
    Led {
        name: "Keyboard Edge LED:19",
        value: 3,
    },
    Led {
        name: "Keyboard Edge LED:20",
        value: 27,
    },
    Led {
        name: "Keyboard Edge LED:21",
        value: 2,
    },
    Led {
        name: "Keyboard Edge LED:22",
        value: 28,
    },
    Led {
        name: "Keyboard Edge LED:23",
        value: 1,
    },
    Led {
        name: "Keyboard Edge LED:24",
        value: 29,
    },
    Led {
        name: "Keyboard Edge LED:25",
        value: 0,
    },
    Led {
        name: "Keyboard Edge LED:26",
        value: 30,
    },
    Led {
        name: "Keyboard Edge LED:27",
        value: 45,
    },
    Led {
        name: "Keyboard Edge LED:28",
        value: 12,
    },
    Led {
        name: "Keyboard Edge LED:29",
        value: 9,
    },
    Led {
        name: "Keyboard Edge LED:30",
        value: 8,
    },
    Led {
        name: "Keyboard Edge LED:31",
        value: 10,
    },
    Led {
        name: "Keyboard Edge LED:32",
        value: 11,
    },
    Led {
        name: "Numpad Edge LED:1",
        value: 31,
    },
    Led {
        name: "Numpad Edge LED:2",
        value: 32,
    },
    Led {
        name: "Numpad Edge LED:3",
        value: 33,
    },
    Led {
        name: "Numpad Edge LED:4",
        value: 34,
    },
    Led {
        name: "Numpad Edge LED:5",
        value: 44,
    },
    Led {
        name: "Numpad Edge LED:6",
        value: 35,
    },
    Led {
        name: "Numpad Edge LED:7",
        value: 43,
    },
    Led {
        name: "Numpad Edge LED:8",
        value: 36,
    },
    Led {
        name: "Numpad Edge LED:9",
        value: 42,
    },
    Led {
        name: "Numpad Edge LED:10",
        value: 37,
    },
    Led {
        name: "Numpad Edge LED:11",
        value: 41,
    },
    Led {
        name: "Numpad Edge LED:12",
        value: 40,
    },
    Led {
        name: "Numpad Edge LED:13",
        value: 39,
    },
    Led {
        name: "Numpad Edge LED:14",
        value: 38,
    },
    Led {
        name: "Wheel Selector LED",
        value: 0,
    },
];

include!("everest60_leds.rs");

pub const EVEREST60_LED_COUNT: usize = EVEREST60_LEDS.len();
