//! EVGA USB keyboard, X20 mouse, and X12 mouse lighting.
//!
//! Direct updates are HID feature reports. This crate does not open HID devices.
//! Hardware effects, saves, and feature-report readbacks stay out of this port.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const EVGA_VID: u16 = 0x3842;

pub const Z15_ISO_PID: u16 = 0x260E;
pub const Z15_ANSI_PID: u16 = 0x2608;
pub const Z20_ANSI_PID: u16 = 0x260A;
pub const Z20_UK_PID: u16 = 0x2610;
pub const X20_WIRED_PID: u16 = 0x2420;
pub const X20_WIRELESS_PID: u16 = 0x2402;
pub const X12_PID: u16 = 0x2422;

/// `REGISTER_HID_DETECTOR_IPU` interface `1`, usage page `0x08`, usage `0x4B`.
pub const Z15_ISO_MATCH: HidDeviceMatch = keyboard_match(Z15_ISO_PID);
/// `REGISTER_HID_DETECTOR_IPU` interface `1`, usage page `0x08`, usage `0x4B`.
pub const Z15_ANSI_MATCH: HidDeviceMatch = keyboard_match(Z15_ANSI_PID);
/// `REGISTER_HID_DETECTOR_IPU` interface `1`, usage page `0x08`, usage `0x4B`.
pub const Z20_ANSI_MATCH: HidDeviceMatch = keyboard_match(Z20_ANSI_PID);
/// `REGISTER_HID_DETECTOR_IPU` interface `1`, usage page `0x08`, usage `0x4B`.
pub const Z20_UK_MATCH: HidDeviceMatch = keyboard_match(Z20_UK_PID);
/// `REGISTER_HID_DETECTOR_IPU` interface `2`, usage page `0xFFFF`, usage `0`.
pub const X20_WIRED_MATCH: HidDeviceMatch = mouse_match(X20_WIRED_PID);
/// `REGISTER_HID_DETECTOR_IPU` interface `2`, usage page `0xFFFF`, usage `0`.
pub const X20_WIRELESS_MATCH: HidDeviceMatch = mouse_match(X20_WIRELESS_PID);
/// `REGISTER_HID_DETECTOR_IPU` interface `1`, usage page `0x0008`, usage `0x004B`.
pub const X12_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: EVGA_VID,
    product_id: X12_PID,
    interface_number: Some(X12_INTERFACE),
    usage_page: Some(X12_USAGE_PAGE),
    usage: Some(X12_USAGE),
};

pub const MATCHES: [HidDeviceMatch; 7] = [
    Z15_ISO_MATCH,
    Z15_ANSI_MATCH,
    Z20_ANSI_MATCH,
    Z20_UK_MATCH,
    X20_WIRED_MATCH,
    X20_WIRELESS_MATCH,
    X12_MATCH,
];

const KEYBOARD_INTERFACE: i32 = 1;
const KEYBOARD_USAGE_PAGE: u16 = 0x08;
const KEYBOARD_USAGE: u16 = 0x4B;
const MOUSE_INTERFACE: i32 = 2;
const MOUSE_USAGE_PAGE: u16 = 0xFFFF;
const MOUSE_USAGE: u16 = 0;
const X12_INTERFACE: i32 = 1;
const X12_USAGE_PAGE: u16 = 0x0008;
const X12_USAGE: u16 = 0x004B;

const fn keyboard_match(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: EVGA_VID,
        product_id,
        interface_number: Some(KEYBOARD_INTERFACE),
        usage_page: Some(KEYBOARD_USAGE_PAGE),
        usage: Some(KEYBOARD_USAGE),
    }
}

const fn mouse_match(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: EVGA_VID,
        product_id,
        interface_number: Some(MOUSE_INTERFACE),
        usage_page: Some(MOUSE_USAGE_PAGE),
        usage: Some(MOUSE_USAGE),
    }
}

pub const KEYBOARD_DIRECT_LEN: usize = 792;
pub const KEYBOARD_Z15_LEDS: usize = 108;
pub const KEYBOARD_Z20_LEDS: usize = 132;
pub const KEYBOARD_DIRECT_BRIGHTNESS: u8 = 0xFF;
const KEYBOARD_REPORT_ID: u8 = 0x06;
const KEYBOARD_HEADER: u8 = 0xEA;
const KEYBOARD_SET: u8 = 0x02;
const KEYBOARD_DIRECT_COMMAND: u8 = 0x01;
const KEYBOARD_COLOR_OFFSET: usize = 8;

pub const MOUSE_REPORT_LEN: usize = 65;
pub const MOUSE_LED_COUNT: usize = 3;
pub const MOUSE_BRIGHTNESS_MAX: u8 = 100;
pub const MOUSE_SPEED_MAX: u8 = 100;
const MOUSE_STATIC_MODE: u8 = 0x01;
const MOUSE_WIRED: u8 = 0x00;
const MOUSE_WIRELESS: u8 = 0x02;

pub const X12_REPORT_LEN: usize = 40;
pub const X12_LED_COUNT: usize = 4;
const X12_REPORT_ID: u8 = 0x07;
const X12_HEADER: u8 = 0xEA;
const X12_DIRECTION_SET: u8 = 0x02;
const X12_COMMAND_STATIC: u8 = 0x02;
const X12_START_WITH_PROFILE: u8 = 0x01;
const X12_STATIC_MODE: u8 = 0x01;

const MODEL_ORDER: [Model; 7] = [
    Model::Keyboard(KeyboardModel::Z15Iso),
    Model::Keyboard(KeyboardModel::Z15Ansi),
    Model::Keyboard(KeyboardModel::Z20Ansi),
    Model::Keyboard(KeyboardModel::Z20Uk),
    Model::Mouse(MouseModel::X20Wired),
    Model::Mouse(MouseModel::X20Wireless),
    Model::X12,
];

/// Native `packet_map`. The value is the direct-report slot, not the LED index.
const PACKET_MAP: [u8; KEYBOARD_Z20_LEDS] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    32, 33, 34, 35, 36, 37, 38, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60,
    66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93,
    94, 96, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 39, 40, 41, 42, 64, 101, 98, 99,
    100, 79, 80, 81, 61, 62, 63, 114, 115, 18, 19, 20, 118, 176, 177, 178, 179, 180, 181, 182, 183,
    184, 160, 161, 162, 163, 164, 165, 166, 167, 168, 0, 21, 43, 65, 82, 102,
];

const fn slots_unique(limit: usize) -> bool {
    let mut left = 0;
    while left < limit {
        let mut right = left + 1;
        while right < limit {
            if PACKET_MAP[left] == PACKET_MAP[right] {
                return false;
            }
            right += 1;
        }
        left += 1;
    }
    true
}

const fn slots_fit(limit: usize) -> bool {
    let mut index = 0;
    while index < limit {
        let offset = KEYBOARD_COLOR_OFFSET + (PACKET_MAP[index] as usize) * 4 + 3;
        if offset >= KEYBOARD_DIRECT_LEN {
            return false;
        }
        index += 1;
    }
    true
}

const _: () = assert!(slots_unique(KEYBOARD_Z15_LEDS));
const _: () = assert!(slots_unique(KEYBOARD_Z20_LEDS));
const _: () = assert!(slots_fit(KEYBOARD_Z20_LEDS));
const _: () = assert!(KEYBOARD_Z15_LEDS + 9 + 9 + 6 == KEYBOARD_Z20_LEDS);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Keyboard(KeyboardModel),
    Mouse(MouseModel),
    X12,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyboardModel {
    Z15Iso,
    Z15Ansi,
    Z20Ansi,
    Z20Uk,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MouseModel {
    X20Wired,
    X20Wireless,
}

impl Model {
    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        match self {
            Self::Keyboard(KeyboardModel::Z15Iso) => Z15_ISO_MATCH,
            Self::Keyboard(KeyboardModel::Z15Ansi) => Z15_ANSI_MATCH,
            Self::Keyboard(KeyboardModel::Z20Ansi) => Z20_ANSI_MATCH,
            Self::Keyboard(KeyboardModel::Z20Uk) => Z20_UK_MATCH,
            Self::Mouse(MouseModel::X20Wired) => X20_WIRED_MATCH,
            Self::Mouse(MouseModel::X20Wireless) => X20_WIRELESS_MATCH,
            Self::X12 => X12_MATCH,
        }
    }

    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::Keyboard(model) => model.led_count(),
            Self::Mouse(_) => MOUSE_LED_COUNT,
            Self::X12 => X12_LED_COUNT,
        }
    }
}

impl KeyboardModel {
    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::Z15Iso | Self::Z15Ansi => KEYBOARD_Z15_LEDS,
            Self::Z20Ansi | Self::Z20Uk => KEYBOARD_Z20_LEDS,
        }
    }

    #[must_use]
    pub const fn is_z20(self) -> bool {
        matches!(self, Self::Z20Ansi | Self::Z20Uk)
    }
}

impl MouseModel {
    #[must_use]
    pub const fn connection_type(self) -> u8 {
        match self {
            Self::X20Wired => MOUSE_WIRED,
            Self::X20Wireless => MOUSE_WIRELESS,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    ColorCount { expected: usize, actual: usize },
    Brightness { value: u8, max: u8 },
    Speed { value: u8, max: u8 },
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => {
                write!(f, "expected {expected} EVGA colors, got {actual}")
            }
            Self::Brightness { value, max } => {
                write!(f, "EVGA brightness {value} is above the native max {max}")
            }
            Self::Speed { value, max } => {
                write!(f, "EVGA speed {value} is above the native max {max}")
            }
        }
    }
}

impl std::error::Error for ReportError {}

#[derive(Debug)]
pub enum WriteError<E> {
    Report(ReportError),
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for WriteError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(f, "{error}"),
            Self::Transport(error) => write!(f, "EVGA feature report failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for WriteError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Report(error) => Some(error),
            Self::Transport(error) => Some(error),
        }
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    MODEL_ORDER
        .into_iter()
        .find(|model| model.matcher().matches(endpoint))
}

/// Z15 and Z20 Direct frame. Report id `0x06`, 792 bytes, feature report.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] unless `colors` matches the model LED count.
pub fn keyboard_direct_report(
    model: KeyboardModel,
    colors: &[Rgb8],
) -> Result<OutputReport<KEYBOARD_DIRECT_LEN>, ReportError> {
    let expected = model.led_count();
    if colors.len() != expected {
        return Err(ReportError::ColorCount {
            expected,
            actual: colors.len(),
        });
    }
    let mut bytes = [0; KEYBOARD_DIRECT_LEN];
    bytes[0] = KEYBOARD_REPORT_ID;
    bytes[1] = KEYBOARD_HEADER;
    bytes[2] = KEYBOARD_SET;
    bytes[3] = KEYBOARD_DIRECT_COMMAND;
    for (index, color) in colors.iter().enumerate() {
        let offset = KEYBOARD_COLOR_OFFSET + usize::from(PACKET_MAP[index]) * 4;
        bytes[offset] = KEYBOARD_DIRECT_BRIGHTNESS;
        bytes[offset + 1] = color.r;
        bytes[offset + 2] = color.g;
        bytes[offset + 3] = color.b;
    }
    bytes[7] = checksum(&bytes[KEYBOARD_COLOR_OFFSET..]);
    Ok(OutputReport::from_array(bytes))
}

/// Sends one keyboard Direct feature report.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the color count is wrong.
pub fn apply_direct_keyboard<W: FeatureWriter<KEYBOARD_DIRECT_LEN>>(
    writer: &mut W,
    model: KeyboardModel,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let report = keyboard_direct_report(model, colors).map_err(WriteError::Report)?;
    send_feature(writer, &report).map_err(WriteError::Transport)
}

/// X20 Static per-LED frames. One 65-byte feature report per LED, mode `0x01`.
///
/// Native `DeviceUpdateLEDs` passes the active mode speed. Static leaves that
/// byte at 0 until a device read overwrites it. Brightness and speed are `0..=100`.
///
/// # Errors
///
/// Returns [`ReportError`] when the color count is not 3 or brightness or speed
/// is above 100. No report is built in that case.
pub fn mouse_direct_reports(
    model: MouseModel,
    brightness: u8,
    speed: u8,
    colors: &[Rgb8],
) -> Result<[OutputReport<MOUSE_REPORT_LEN>; MOUSE_LED_COUNT], ReportError> {
    if brightness > MOUSE_BRIGHTNESS_MAX {
        return Err(ReportError::Brightness {
            value: brightness,
            max: MOUSE_BRIGHTNESS_MAX,
        });
    }
    if speed > MOUSE_SPEED_MAX {
        return Err(ReportError::Speed {
            value: speed,
            max: MOUSE_SPEED_MAX,
        });
    }
    if colors.len() != MOUSE_LED_COUNT {
        return Err(ReportError::ColorCount {
            expected: MOUSE_LED_COUNT,
            actual: colors.len(),
        });
    }
    let connection = model.connection_type();
    Ok([
        OutputReport::from_array(mouse_led_packet(
            connection, 0, brightness, speed, colors[0],
        )),
        OutputReport::from_array(mouse_led_packet(
            connection, 1, brightness, speed, colors[1],
        )),
        OutputReport::from_array(mouse_led_packet(
            connection, 2, brightness, speed, colors[2],
        )),
    ])
}

/// Sends the three X20 Static LED feature reports in LED order.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when brightness, speed, or
/// the color count is invalid.
pub fn apply_direct_mouse<W: FeatureWriter<MOUSE_REPORT_LEN>>(
    writer: &mut W,
    model: MouseModel,
    brightness: u8,
    speed: u8,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let reports =
        mouse_direct_reports(model, brightness, speed, colors).map_err(WriteError::Report)?;
    for report in &reports {
        send_feature(writer, report).map_err(WriteError::Transport)?;
    }
    Ok(())
}

/// X12 Direct frame. Report id `0x07`, 40 bytes, static command, four LEDs.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] unless `colors` has 4 entries.
pub fn x12_direct_report(
    brightness: u8,
    colors: &[Rgb8],
) -> Result<OutputReport<X12_REPORT_LEN>, ReportError> {
    if colors.len() != X12_LED_COUNT {
        return Err(ReportError::ColorCount {
            expected: X12_LED_COUNT,
            actual: colors.len(),
        });
    }
    let mut bytes = [0; X12_REPORT_LEN];
    bytes[0] = X12_REPORT_ID;
    bytes[1] = X12_HEADER;
    bytes[2] = X12_DIRECTION_SET;
    bytes[3] = X12_COMMAND_STATIC;
    for (index, color) in colors.iter().enumerate() {
        let offset = 4 + index * 4;
        bytes[offset] = brightness;
        bytes[offset + 1] = color.r;
        bytes[offset + 2] = color.g;
        bytes[offset + 3] = color.b;
        bytes[20 + index] = X12_START_WITH_PROFILE;
    }
    Ok(OutputReport::from_array(bytes))
}

/// Sends one X12 Direct static feature report.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before any write when the color count is not 4.
pub fn apply_direct_x12<W: FeatureWriter<X12_REPORT_LEN>>(
    writer: &mut W,
    brightness: u8,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let report = x12_direct_report(brightness, colors).map_err(WriteError::Report)?;
    send_feature(writer, &report).map_err(WriteError::Transport)
}

#[must_use]
pub fn description(model: Model) -> ControllerDescription {
    match model {
        Model::Keyboard(keyboard) => keyboard_description(keyboard),
        Model::Mouse(mouse) => mouse_description(mouse),
        Model::X12 => x12_description(),
    }
}

fn checksum(payload: &[u8]) -> u8 {
    payload.iter().fold(0, |sum, byte| sum.wrapping_sub(*byte))
}

fn mouse_led_packet(
    connection: u8,
    index: u8,
    brightness: u8,
    speed: u8,
    color: Rgb8,
) -> [u8; MOUSE_REPORT_LEN] {
    let mut bytes = [0; MOUSE_REPORT_LEN];
    bytes[3] = connection;
    bytes[4] = 0x1D;
    bytes[5] = 0x02;
    bytes[7] = 0x02;
    bytes[8] = index;
    bytes[9] = MOUSE_STATIC_MODE;
    bytes[10] = brightness;
    bytes[11] = speed;
    bytes[14] = 1;
    bytes[15] = color.r;
    bytes[16] = color.g;
    bytes[17] = color.b;
    bytes
}

fn keyboard_description(model: KeyboardModel) -> ControllerDescription {
    let z20 = model.is_z20();
    let name = if z20 {
        "EVGA Z20 Keyboard"
    } else {
        "EVGA Z15 Keyboard"
    };
    let mut zone_names = vec!["Keyboard".to_owned()];
    let mut led_names: Vec<String> = Z15_LED_NAMES.into_iter().map(str::to_owned).collect();
    if z20 {
        zone_names.extend(
            ["Right Side LEDs", "Left Side LEDs", "Macro Keys"]
                .into_iter()
                .map(str::to_owned),
        );
        led_names.extend(Z20_EXTRA_LED_NAMES.into_iter().map(str::to_owned));
    }
    ControllerDescription {
        name: name.to_owned(),
        vendor: "EVGA".to_owned(),
        description: "EVGA Keyboard Device".to_owned(),
        device_type: DeviceType::Keyboard,
        modes: vec![ModeDescription {
            name: "Direct".to_owned(),
            value: 0xFF,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names,
        led_names,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

fn mouse_description(model: MouseModel) -> ControllerDescription {
    let name = match model {
        MouseModel::X20Wired => "EVGA X20 Gaming Mouse",
        MouseModel::X20Wireless => "EVGA X20 USB Receiver",
    };
    ControllerDescription {
        name: name.to_owned(),
        vendor: "EVGA".to_owned(),
        description: "EVGA Mouse Device".to_owned(),
        device_type: DeviceType::Mouse,
        modes: vec![ModeDescription {
            name: "Static".to_owned(),
            value: u32::from(MOUSE_STATIC_MODE),
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: Some(BrightnessRange {
                min: 0,
                max: MOUSE_BRIGHTNESS_MAX,
                current: MOUSE_BRIGHTNESS_MAX,
            }),
        }],
        zone_names: vec![
            "Front".to_owned(),
            "Scroll Wheel".to_owned(),
            "Logo".to_owned(),
        ],
        led_names: vec![
            "Front LED".to_owned(),
            "Scroll Wheel LED".to_owned(),
            "Back LED".to_owned(),
        ],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

fn x12_description() -> ControllerDescription {
    ControllerDescription {
        name: "EVGA X12 Gaming Mouse".to_owned(),
        vendor: "EVGA".to_owned(),
        description: "EVGA X12 Gaming Mouse".to_owned(),
        device_type: DeviceType::Mouse,
        modes: vec![ModeDescription {
            name: "Direct".to_owned(),
            value: u32::from(X12_STATIC_MODE),
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: Some(BrightnessRange {
                min: 0,
                max: 255,
                current: 255,
            }),
        }],
        zone_names: vec![
            "Left Head".to_owned(),
            "Right Head".to_owned(),
            "Scroll Wheel".to_owned(),
            "Logo".to_owned(),
        ],
        led_names: vec![
            "Left Head LED".to_owned(),
            "Right Head LED".to_owned(),
            "Scroll Wheel LED".to_owned(),
            "Logo LED".to_owned(),
        ],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

const Z15_LED_NAMES: [&str; KEYBOARD_Z15_LEDS] = [
    "Key: Escape",
    "Key: F1",
    "Key: F2",
    "Key: F3",
    "Key: F4",
    "Key: F5",
    "Key: F6",
    "Key: F7",
    "Key: F8",
    "Key: F9",
    "Key: F10",
    "Key: F11",
    "Key: F12",
    "Key: Print Screen",
    "Key: Scroll Lock",
    "Key: Pause/Break",
    "Key: `",
    "Key: 1",
    "Key: 2",
    "Key: 3",
    "Key: 4",
    "Key: 5",
    "Key: 6",
    "Key: 7",
    "Key: 8",
    "Key: 9",
    "Key: 0",
    "Key: -",
    "Key: =",
    "Key: Backspace",
    "Key: Insert",
    "Key: Home",
    "Key: Page Up",
    "Key: Tab",
    "Key: Q",
    "Key: W",
    "Key: E",
    "Key: R",
    "Key: T",
    "Key: Y",
    "Key: U",
    "Key: I",
    "Key: O",
    "Key: P",
    "Key: [",
    "Key: ]",
    "Key: \\ (ANSI)",
    "Key: Delete",
    "Key: End",
    "Key: Page Down",
    "Key: Caps Lock",
    "Key: A",
    "Key: S",
    "Key: D",
    "Key: F",
    "Key: G",
    "Key: H",
    "Key: J",
    "Key: K",
    "Key: L",
    "Key: ;",
    "Key: '",
    "Key: Enter",
    "Key: Left Shift",
    "Key: Z",
    "Key: X",
    "Key: C",
    "Key: V",
    "Key: B",
    "Key: N",
    "Key: M",
    "Key: ,",
    "Key: .",
    "Key: /",
    "Key: Right Shift",
    "Key: Up Arrow",
    "Key: Left Control",
    "Key: Left Windows",
    "Key: Left Alt",
    "Key: Space",
    "Key: Right Alt",
    "Key: Right Fn",
    "Key: Menu",
    "Key: Right Control",
    "Key: Left Arrow",
    "Key: Down Arrow",
    "Key: Right Arrow",
    "Key: Num Lock",
    "Key: Number Pad /",
    "Key: Number Pad *",
    "Key: Number Pad -",
    "Key: Number Pad +",
    "Key: Number Pad Enter",
    "Key: Number Pad 1",
    "Key: Number Pad 2",
    "Key: Number Pad 3",
    "Key: Number Pad 4",
    "Key: Number Pad 5",
    "Key: Number Pad 6",
    "Key: Number Pad 7",
    "Key: Number Pad 8",
    "Key: Number Pad 9",
    "Key: Number Pad 0",
    "Key: Number Pad .",
    "Key: Media Previous",
    "Key: Media Play/Pause",
    "Key: Media Next",
    "Key: Media Mute",
];

const Z20_EXTRA_LED_NAMES: [&str; KEYBOARD_Z20_LEDS - KEYBOARD_Z15_LEDS] = [
    "Key: Right LED 1",
    "Key: Right LED 2",
    "Key: Right LED 3",
    "Key: Right LED 4",
    "Key: Right LED 5",
    "Key: Right LED 6",
    "Key: Right LED 7",
    "Key: Right LED 8",
    "Key: Right LED 9",
    "Key: Left LED 1",
    "Key: Left LED 2",
    "Key: Left LED 3",
    "Key: Left LED 4",
    "Key: Left LED 5",
    "Key: Left LED 6",
    "Key: Left LED 7",
    "Key: Left LED 8",
    "Key: Left LED 9",
    "Key: Feature Button",
    "Key: Macro 1",
    "Key: Macro 2",
    "Key: Macro 3",
    "Key: Macro 4",
    "Key: Macro 5",
];

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct Capture<const N: usize> {
        reports: Vec<[u8; N]>,
    }

    impl<const N: usize> FeatureWriter<N> for Capture<N> {
        type Error = Infallible;

        fn send_feature_report(&mut self, report: &OutputReport<N>) -> Result<(), Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }

    fn endpoint(
        vendor: u16,
        product: u16,
        interface: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"evga-usb-test"[..]),
            vendor,
            product,
            interface,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    fn evga(product: u16, interface: i32, usage_page: u16, usage: u16) -> HidEndpointInfo {
        endpoint(EVGA_VID, product, interface, usage_page, usage)
    }

    fn black(count: usize) -> Vec<Rgb8> {
        vec![Rgb8::BLACK; count]
    }

    #[test]
    fn matchers_accept_native_endpoints_and_reject_near_misses() {
        let positives = [
            (
                evga(Z15_ISO_PID, 1, 0x08, 0x4B),
                Model::Keyboard(KeyboardModel::Z15Iso),
            ),
            (
                evga(Z15_ANSI_PID, 1, 0x08, 0x4B),
                Model::Keyboard(KeyboardModel::Z15Ansi),
            ),
            (
                evga(Z20_ANSI_PID, 1, 0x08, 0x4B),
                Model::Keyboard(KeyboardModel::Z20Ansi),
            ),
            (
                evga(Z20_UK_PID, 1, 0x08, 0x4B),
                Model::Keyboard(KeyboardModel::Z20Uk),
            ),
            (
                evga(X20_WIRED_PID, 2, 0xFFFF, 0),
                Model::Mouse(MouseModel::X20Wired),
            ),
            (
                evga(X20_WIRELESS_PID, 2, 0xFFFF, 0),
                Model::Mouse(MouseModel::X20Wireless),
            ),
            (evga(X12_PID, 1, 0x0008, 0x004B), Model::X12),
        ];
        assert_eq!(MATCHES.len(), positives.len());
        assert_eq!(MODEL_ORDER.len(), MATCHES.len());
        for (index, (endpoint, model)) in positives.iter().enumerate() {
            assert_eq!(match_model(endpoint), Some(*model));
            assert!(matches(endpoint));
            assert_eq!(model.matcher(), MATCHES[index]);
            assert_eq!(MODEL_ORDER[index], *model);
            assert_eq!(
                MATCHES.iter().filter(|row| row.matches(endpoint)).count(),
                1
            );
        }

        let negatives = [
            evga(Z15_ISO_PID, 0, 0x08, 0x4B),
            evga(Z15_ISO_PID, 1, 0x08, 0x4C),
            evga(Z15_ISO_PID, 1, 0x00, 0x4B),
            evga(Z15_ISO_PID, 2, 0xFFFF, 0),
            endpoint(0x3843, Z15_ISO_PID, 1, 0x08, 0x4B),
            evga(Z20_ANSI_PID, 1, 0x08, 0),
            evga(X20_WIRED_PID, 1, 0xFFFF, 0),
            evga(X20_WIRED_PID, 2, 0xFF00, 0),
            evga(X20_WIRED_PID, 2, 0xFFFF, 1),
            evga(X20_WIRELESS_PID, 2, 0x08, 0x4B),
            evga(0x2421, 2, 0xFFFF, 0),
            evga(X12_PID, 2, 0x0008, 0x004B),
            evga(X12_PID, 1, 0xFFFF, 0),
            evga(X12_PID, 1, 0x0008, 0),
            evga(Z15_ISO_PID, 1, 0xFFFF, 0),
        ];
        for endpoint in negatives {
            assert_eq!(match_model(&endpoint), None);
            assert!(!matches(&endpoint));
        }
    }

    #[test]
    fn keyboard_direct_report_matches_native_slots_and_checksum() {
        let mut colors = black(KEYBOARD_Z15_LEDS);
        colors[0] = Rgb8::new(0x11, 0x22, 0x33);
        let report = keyboard_direct_report(KeyboardModel::Z15Ansi, &colors).unwrap();
        let bytes = report.as_bytes();
        assert_eq!(&bytes[..4], &[0x06, 0xEA, 0x02, 0x01]);
        assert_eq!(bytes[4..7], [0, 0, 0]);
        assert_eq!(bytes[7], 0x06);
        assert_eq!(bytes[8..12], [0, 0, 0, 0]);
        assert_eq!(bytes[12..16], [0xFF, 0x11, 0x22, 0x33]);
        assert_eq!(bytes[16..20], [0xFF, 0x00, 0x00, 0x00]);
        assert_eq!(
            bytes
                .iter()
                .skip(8)
                .step_by(4)
                .filter(|byte| **byte == 0xFF)
                .count(),
            KEYBOARD_Z15_LEDS
        );

        let z20 = keyboard_direct_report(KeyboardModel::Z20Uk, &black(KEYBOARD_Z20_LEDS)).unwrap();
        assert_eq!(z20.as_bytes()[7], 0x84);
        assert_eq!(z20.as_bytes()[8], 0xFF);
        assert_eq!(
            z20.as_bytes()
                .iter()
                .skip(8)
                .step_by(4)
                .filter(|byte| **byte == 0xFF)
                .count(),
            KEYBOARD_Z20_LEDS
        );
    }

    #[test]
    fn keyboard_wrong_color_count_is_rejected_before_write() {
        let mut writer = Capture::<KEYBOARD_DIRECT_LEN>::default();
        for count in [0, 107, KEYBOARD_Z20_LEDS] {
            let error = apply_direct_keyboard(&mut writer, KeyboardModel::Z15Iso, &black(count))
                .unwrap_err();
            assert!(matches!(
                error,
                WriteError::Report(ReportError::ColorCount { expected: KEYBOARD_Z15_LEDS, actual }) if actual == count
            ));
        }
        let error = apply_direct_keyboard(
            &mut writer,
            KeyboardModel::Z20Ansi,
            &black(KEYBOARD_Z15_LEDS),
        )
        .unwrap_err();
        assert!(matches!(
            error,
            WriteError::Report(ReportError::ColorCount {
                expected: KEYBOARD_Z20_LEDS,
                actual: KEYBOARD_Z15_LEDS
            })
        ));
        assert_eq!(writer.reports.len(), 0);
    }

    #[test]
    fn mouse_direct_reports_match_native_static_packets() {
        let colors = [
            Rgb8::new(0x11, 0x22, 0x33),
            Rgb8::new(0x44, 0x55, 0x66),
            Rgb8::new(0x77, 0x88, 0x99),
        ];
        let wired = mouse_direct_reports(MouseModel::X20Wired, 100, 0, &colors).unwrap();
        assert_eq!(
            &wired[0].as_bytes()[..18],
            &[
                0x00, 0x00, 0x00, 0x00, 0x1D, 0x02, 0x00, 0x02, 0x00, 0x01, 100, 0x00, 0x00, 0x00,
                0x01, 0x11, 0x22, 0x33,
            ]
        );
        assert!(wired[0].as_bytes()[18..].iter().all(|byte| *byte == 0));
        assert_eq!(wired[1].as_bytes()[8], 1);
        assert_eq!(&wired[1].as_bytes()[15..18], &[0x44, 0x55, 0x66]);
        assert_eq!(wired[2].as_bytes()[8], 2);
        assert_eq!(&wired[2].as_bytes()[15..18], &[0x77, 0x88, 0x99]);

        let wireless = mouse_direct_reports(MouseModel::X20Wireless, 100, 40, &colors).unwrap();
        assert_eq!(wireless[0].as_bytes()[3], 0x02);
        assert_eq!(wireless[0].as_bytes()[11], 40);
        assert_eq!(wireless[1].as_bytes()[3], 0x02);
    }

    #[test]
    fn mouse_invalid_brightness_speed_or_color_count_is_rejected_before_write() {
        let mut writer = Capture::<MOUSE_REPORT_LEN>::default();
        let colors = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6), Rgb8::new(7, 8, 9)];
        let brightness =
            apply_direct_mouse(&mut writer, MouseModel::X20Wired, 101, 0, &colors).unwrap_err();
        assert!(matches!(
            brightness,
            WriteError::Report(ReportError::Brightness {
                value: 101,
                max: 100
            })
        ));
        let speed = apply_direct_mouse(&mut writer, MouseModel::X20Wireless, 100, 101, &colors)
            .unwrap_err();
        assert!(matches!(
            speed,
            WriteError::Report(ReportError::Speed {
                value: 101,
                max: 100
            })
        ));
        for count in [0, 2, 4] {
            let error =
                apply_direct_mouse(&mut writer, MouseModel::X20Wired, 100, 0, &black(count))
                    .unwrap_err();
            assert!(matches!(
                error,
                WriteError::Report(ReportError::ColorCount { expected: 3, actual }) if actual == count
            ));
        }
        assert_eq!(writer.reports.len(), 0);
        apply_direct_mouse(&mut writer, MouseModel::X20Wired, 100, 0, &colors).unwrap();
        assert_eq!(writer.reports.len(), 3);
    }

    #[test]
    fn x12_direct_report_matches_native_static_packet() {
        let colors = [
            Rgb8::new(0x11, 0x22, 0x33),
            Rgb8::new(0x44, 0x55, 0x66),
            Rgb8::new(0x77, 0x88, 0x99),
            Rgb8::new(0xAA, 0xBB, 0xCC),
        ];
        let report = x12_direct_report(0xFF, &colors).unwrap();
        let bytes = report.as_bytes();
        assert_eq!(
            &bytes[..24],
            &[
                0x07, 0xEA, 0x02, 0x02, 0xFF, 0x11, 0x22, 0x33, 0xFF, 0x44, 0x55, 0x66, 0xFF, 0x77,
                0x88, 0x99, 0xFF, 0xAA, 0xBB, 0xCC, 0x01, 0x01, 0x01, 0x01,
            ]
        );
        assert!(bytes[24..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn x12_wrong_color_count_is_rejected_before_write() {
        let mut writer = Capture::<X12_REPORT_LEN>::default();
        for count in [0, 3, 5] {
            let error = apply_direct_x12(&mut writer, 255, &black(count)).unwrap_err();
            assert!(matches!(
                error,
                WriteError::Report(ReportError::ColorCount { expected: 4, actual }) if actual == count
            ));
        }
        assert_eq!(writer.reports.len(), 0);
    }

    #[test]
    fn descriptions_follow_native_direct_topology() {
        let z15 = description(Model::Keyboard(KeyboardModel::Z15Iso));
        assert_eq!(z15.name, "EVGA Z15 Keyboard");
        assert_eq!(z15.device_type, DeviceType::Keyboard);
        assert_eq!(z15.zone_names, ["Keyboard"]);
        assert_eq!(z15.led_names.len(), KEYBOARD_Z15_LEDS);
        assert_eq!(z15.led_names[0], "Key: Escape");
        assert_eq!(z15.led_names[107], "Key: Media Mute");
        assert_eq!(z15.modes[0].name, "Direct");
        assert_eq!(z15.modes[0].value, 0xFF);
        assert!(
            z15.capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );

        let z20 = description(Model::Keyboard(KeyboardModel::Z20Ansi));
        assert_eq!(z20.name, "EVGA Z20 Keyboard");
        assert_eq!(
            z20.zone_names,
            [
                "Keyboard",
                "Right Side LEDs",
                "Left Side LEDs",
                "Macro Keys"
            ]
        );
        assert_eq!(z20.led_names.len(), KEYBOARD_Z20_LEDS);
        assert_eq!(z20.led_names[108], "Key: Right LED 1");
        assert_eq!(z20.led_names[131], "Key: Macro 5");

        let wired = description(Model::Mouse(MouseModel::X20Wired));
        assert_eq!(wired.name, "EVGA X20 Gaming Mouse");
        assert_eq!(
            wired.led_names,
            ["Front LED", "Scroll Wheel LED", "Back LED"]
        );
        assert_eq!(wired.modes[0].brightness.unwrap().max, 100);
        let wireless = description(Model::Mouse(MouseModel::X20Wireless));
        assert_eq!(wireless.name, "EVGA X20 USB Receiver");

        let x12 = description(Model::X12);
        assert_eq!(x12.name, "EVGA X12 Gaming Mouse");
        assert_eq!(x12.modes[0].value, 1);
        assert_eq!(x12.modes[0].brightness.unwrap().max, 255);
        assert_eq!(x12.led_names.len(), X12_LED_COUNT);
        assert_eq!(Model::X12.led_count(), 4);
        assert_eq!(Model::Mouse(MouseModel::X20Wired).led_count(), 3);
    }
}
