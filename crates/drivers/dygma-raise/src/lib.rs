#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::SerialIo;

pub const USB_VENDOR_ID: u16 = 0x1209;
pub const USB_PRODUCT_ID: u16 = 0x2201;
pub const BAUD_RATE: u32 = 115_200;
pub const KEYBOARD_LED_COUNT: usize = 69;
pub const UNDERGLOW_LED_COUNT: usize = 62;
pub const NEURON_LED_COUNT: usize = 1;
pub const LED_COUNT: usize = KEYBOARD_LED_COUNT + UNDERGLOW_LED_COUNT + NEURON_LED_COUNT;
pub const MATRIX_NA: u32 = u32::MAX;

pub const KEYBOARD_MATRIX: [[u32; 14]; 6] = [
    [0, 1, 2, 3, 4, 5, 6, 39, 38, 37, 36, 35, 34, 33],
    [7, 8, 9, 10, 11, 12, 47, 46, 45, 44, 43, 42, 41, 40],
    [
        13, 14, 15, 16, 17, 18, 54, 53, 52, 51, 50, 49, 48, MATRIX_NA,
    ],
    [
        19, 20, 21, 22, 23, 24, 25, 60, 59, 58, 57, 56, 55, MATRIX_NA,
    ],
    [
        26, 27, 28, MATRIX_NA, 29, 30, MATRIX_NA, 66, 65, MATRIX_NA, 64, 63, 62, 61,
    ],
    [
        MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA, 31, 32, MATRIX_NA, 68, 67, MATRIX_NA,
        MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA,
    ],
];

pub const UNDERGLOW_MATRIX: [[u32; 14]; 11] = [
    [2, 3, 4, 5, 6, 7, MATRIX_NA, 38, 37, 36, 35, 34, 33, 32],
    [
        1, MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA, 8, MATRIX_NA, 39, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, MATRIX_NA, MATRIX_NA, 31,
    ],
    [
        0, MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA, 9, MATRIX_NA, 40, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, MATRIX_NA, MATRIX_NA, 30,
    ],
    [
        29, MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA, 10, MATRIX_NA, 41, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, MATRIX_NA, MATRIX_NA, 61,
    ],
    [
        28, MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA, 11, MATRIX_NA, 42, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, MATRIX_NA, MATRIX_NA, 60,
    ],
    [
        27, MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA, 12, MATRIX_NA, 43, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, MATRIX_NA, MATRIX_NA, 59,
    ],
    [
        26, MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA, 13, MATRIX_NA, 44, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, MATRIX_NA, MATRIX_NA, 58,
    ],
    [
        25, MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA, 14, MATRIX_NA, 45, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, MATRIX_NA, MATRIX_NA, 57,
    ],
    [
        24, MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA, 15, MATRIX_NA, 46, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, MATRIX_NA, MATRIX_NA, 56,
    ],
    [
        23, MATRIX_NA, MATRIX_NA, MATRIX_NA, MATRIX_NA, 16, MATRIX_NA, 47, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, MATRIX_NA, MATRIX_NA, 55,
    ],
    [
        22, 21, 20, 19, 18, 17, MATRIX_NA, 48, 49, 50, 51, 52, 53, 54,
    ],
];

pub const KEY_NAMES: [&str; KEYBOARD_LED_COUNT] = [
    "Key: Escape",
    "Key: 1",
    "Key: 2",
    "Key: 3",
    "Key: 4",
    "Key: 5",
    "Key: 6",
    "Key: Tab",
    "Key: Q",
    "Key: W",
    "Key: E",
    "Key: R",
    "Key: T",
    "Key: Caps Lock",
    "Key: A",
    "Key: S",
    "Key: D",
    "Key: F",
    "Key: G",
    "Key: Left Shift",
    "Key: ISO Backslash",
    "Key: Z",
    "Key: X",
    "Key: C",
    "Key: V",
    "Key: B",
    "Key: Left Control",
    "Key: Left Windows",
    "Key: Left Alt",
    "Key: T1",
    "Key: T2",
    "Key: T3",
    "Key: T4",
    "Key: Backspace",
    "Key: Equals",
    "Key: Minus",
    "Key: 0",
    "Key: 9",
    "Key: 8",
    "Key: 7",
    "Key: Enter",
    "Key: Right Bracket",
    "Key: Left Bracket",
    "Key: P",
    "Key: O",
    "Key: I",
    "Key: U",
    "Key: Y",
    "Key: Pound",
    "Key: Quote",
    "Key: Semicolon",
    "Key: L",
    "Key: K",
    "Key: J",
    "Key: H",
    "Key: Right Shift",
    "Key: Forward Slash",
    "Key: Period",
    "Key: Comma",
    "Key: M",
    "Key: N",
    "Key: Right Control",
    "Key: Right Windows",
    "Key: Right Function",
    "Key: Right Alt",
    "Key: T6",
    "Key: T5",
    "Key: T8",
    "Key: T7",
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvalidColorCount {
    pub actual: usize,
}

impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Dygma Raise requires exactly {LED_COUNT} colors, got {}",
            self.actual
        )
    }
}

impl std::error::Error for InvalidColorCount {}

#[derive(Debug, Eq, PartialEq)]
pub enum ApplyError<E> {
    ColorCount(InvalidColorCount),
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => error.fmt(f),
            Self::Transport(error) => write!(f, "Dygma Raise serial transport failed: {error}"),
            Self::ShortWrite { expected, actual } => write!(
                f,
                "short Dygma Raise serial write: expected {expected} bytes, wrote {actual}"
            ),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {}

/// Serializes the native `led.theme` direct-color command.
///
/// # Errors
/// Requires the native fixed topology of 132 RGB LEDs.
pub fn direct_command(colors: &[Rgb8]) -> Result<Vec<u8>, InvalidColorCount> {
    if colors.len() != LED_COUNT {
        return Err(InvalidColorCount {
            actual: colors.len(),
        });
    }
    let mut command = String::with_capacity(10 + LED_COUNT * 12);
    command.push_str("led.theme");
    for color in colors {
        use std::fmt::Write as _;
        write!(&mut command, " {} {} {}", color.r, color.g, color.b)
            .expect("writing into String cannot fail");
    }
    command.push('\n');
    Ok(command.into_bytes())
}

/// Sends one complete direct-color command and rejects a short serial write.
///
/// # Errors
/// Returns color-count, transport, or short-write failures.
pub fn apply_direct<T: SerialIo>(
    transport: &mut T,
    colors: &[Rgb8],
) -> Result<(), ApplyError<T::Error>> {
    let command = direct_command(colors).map_err(ApplyError::ColorCount)?;
    let actual = transport
        .write_serial(&command)
        .map_err(ApplyError::Transport)?;
    if actual != command.len() {
        return Err(ApplyError::ShortWrite {
            expected: command.len(),
            actual,
        });
    }
    Ok(())
}

#[must_use]
pub fn location(port_name: &str) -> String {
    format!("COM: {port_name}")
}

#[must_use]
pub fn description() -> ControllerDescription {
    let mut led_names = KEY_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    led_names.extend((0..UNDERGLOW_LED_COUNT).map(|_| "Underglow".to_owned()));
    led_names.push("Neuron".into());
    ControllerDescription {
        name: "Raise".into(),
        vendor: "Dygma".into(),
        description: "Dygma Raise Split Mech KB".into(),
        device_type: DeviceType::Keyboard,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Keyboard".into(), "Underglow".into(), "Neuron".into()],
        led_names,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[derive(Debug, Default)]
    struct FakeSerial {
        writes: Vec<Vec<u8>>,
        short_by: usize,
    }

    impl SerialIo for FakeSerial {
        type Error = io::Error;

        fn write_serial(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
            self.writes.push(bytes.to_vec());
            Ok(bytes.len().saturating_sub(self.short_by))
        }

        fn read_serial(&mut self, _bytes: &mut [u8]) -> Result<usize, Self::Error> {
            Ok(0)
        }
        fn clear_serial_input(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
        fn set_serial_dtr(&mut self, _level: bool) -> Result<(), Self::Error> {
            Ok(())
        }
        fn set_serial_rts(&mut self, _level: bool) -> Result<(), Self::Error> {
            Ok(())
        }
        fn send_serial_break(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    #[test]
    fn detector_constants_and_serial_shape_match_native() {
        assert_eq!(
            (USB_VENDOR_ID, USB_PRODUCT_ID, BAUD_RATE),
            (0x1209, 0x2201, 115_200)
        );
        assert_eq!(LED_COUNT, 132);
    }

    #[test]
    fn direct_command_is_byte_exact_for_rgb_decimal_protocol() {
        let mut colors = vec![Rgb8::BLACK; LED_COUNT];
        colors[0] = Rgb8::new(1, 22, 255);
        colors[1] = Rgb8::new(4, 5, 6);
        let command = direct_command(&colors).unwrap();
        assert!(command.starts_with(b"led.theme 1 22 255 4 5 6 0 0 0"));
        assert_eq!(command.last(), Some(&b'\n'));
    }

    #[test]
    fn maximum_decimal_frame_keeps_the_intended_final_newline_safely() {
        let command = direct_command(&[Rgb8::new(255, 255, 255); LED_COUNT]).unwrap();
        assert_eq!(command.len(), 1_594);
        assert_eq!(&command[..9], b"led.theme");
        assert_eq!(command.last(), Some(&b'\n'));
    }

    #[test]
    fn invalid_color_count_is_rejected_before_transport() {
        assert_eq!(direct_command(&[Rgb8::BLACK; 131]).unwrap_err().actual, 131);
    }

    #[test]
    fn write_must_accept_the_entire_command() {
        let colors = [Rgb8::new(1, 2, 3); LED_COUNT];
        let mut serial = FakeSerial::default();
        apply_direct(&mut serial, &colors).unwrap();
        assert_eq!(serial.writes.len(), 1);
        serial.short_by = 1;
        assert!(matches!(
            apply_direct(&mut serial, &colors),
            Err(ApplyError::ShortWrite { .. })
        ));
    }

    #[test]
    fn native_matrix_maps_cover_exact_zone_indices() {
        let mut keyboard = KEYBOARD_MATRIX
            .iter()
            .flatten()
            .copied()
            .filter(|v| *v != MATRIX_NA)
            .collect::<Vec<_>>();
        keyboard.sort_unstable();
        keyboard.dedup();
        assert_eq!(
            keyboard,
            (0..u32::try_from(KEYBOARD_LED_COUNT).expect("keyboard LED count fits u32"))
                .collect::<Vec<_>>()
        );
        let mut underglow = UNDERGLOW_MATRIX
            .iter()
            .flatten()
            .copied()
            .filter(|v| *v != MATRIX_NA)
            .collect::<Vec<_>>();
        underglow.sort_unstable();
        underglow.dedup();
        assert_eq!(
            underglow,
            (0..u32::try_from(UNDERGLOW_LED_COUNT).expect("underglow LED count fits u32"))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn model_shape_and_location_match_native() {
        let model = description();
        assert_eq!(model.name, "Raise");
        assert_eq!(model.zone_names, ["Keyboard", "Underglow", "Neuron"]);
        assert_eq!(model.led_names.len(), LED_COUNT);
        assert_eq!(model.led_names[KEYBOARD_LED_COUNT], "Underglow");
        assert_eq!(model.led_names[LED_COUNT - 1], "Neuron");
        assert_eq!(location("COM7"), "COM: COM7");
    }
}
