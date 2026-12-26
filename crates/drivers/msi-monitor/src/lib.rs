#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter,
    TimedInputReader, send_feature, write_exact,
};

pub const VENDOR_ID: u16 = 0x1462;
pub const PRODUCT_ID: u16 = 0x3FA4;
pub const INTERFACE_NUMBER: i32 = 0;
pub const USAGE_PAGE: u16 = 0x0001;
pub const USAGE: u16 = 0x0000;
pub const PACKET_71_LEN: usize = 78;
pub const PACKET_72_LEN: usize = 168;
pub const QUERY_PACKET_LEN: usize = 64;
pub const LEGACY_LED_COUNT: usize = 9;
pub const PACKET_72_STORE_INDEX: usize = 167;
pub const PACKET_72_ARRAY_A_INDEX: usize = 23;
pub const PACKET_72_ARRAY_B_INDEX: usize = 95;
pub const PACKET_72_ARRAY_SLOTS: usize = 24;
pub const PIPE_IDLE: Duration = Duration::from_millis(5);
pub const QUERY_REPLY_TIMEOUT_MS: i32 = 500;
pub const QUERY_REPORT_ID: u8 = 0x01;
pub const QUERY_ACK: u8 = 0x5A;
pub const OPCODE_GET_VERSION: u8 = 0xB0;
pub const VERSION_UNKNOWN: u8 = 0;
pub const LEGACY_DIRECT_LAST_BIT: u8 = 0x00;
pub const LEGACY_SAVE_LAST_BIT: u8 = 0x01;
pub const DETECTOR_NAME: &str = "MSI Monitor (Gaming Controller)";

pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: PRODUCT_ID,
    interface_number: Some(INTERFACE_NUMBER),
    usage_page: Some(USAGE_PAGE),
    usage: Some(USAGE),
};

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FillDirection {
    RightToLeft = 0,
    LeftToRight = 1,
    UpToDown = 2,
    Circle = 3,
    Ctype = 4,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Layout72 {
    pub version: u8,
    pub leds: usize,
    pub direction: FillDirection,
    pub dual_block: bool,
}

impl Layout72 {
    #[must_use]
    pub const fn reverses_wire_order(self) -> bool {
        matches!(self.direction, FillDirection::RightToLeft)
    }
}

const fn layout(version: u8, leds: usize, direction: FillDirection) -> Layout72 {
    Layout72 {
        version,
        leds,
        direction,
        dual_block: false,
    }
}

pub const LAYOUTS: [Layout72; 27] = [
    layout(34, 9, FillDirection::LeftToRight),
    layout(5, 12, FillDirection::RightToLeft),
    layout(8, 24, FillDirection::Circle),
    layout(10, 9, FillDirection::LeftToRight),
    layout(12, 9, FillDirection::LeftToRight),
    layout(14, 14, FillDirection::LeftToRight),
    layout(17, 8, FillDirection::RightToLeft),
    layout(20, 12, FillDirection::LeftToRight),
    layout(21, 18, FillDirection::LeftToRight),
    layout(22, 24, FillDirection::LeftToRight),
    layout(24, 12, FillDirection::LeftToRight),
    layout(25, 24, FillDirection::LeftToRight),
    layout(28, 9, FillDirection::LeftToRight),
    layout(29, 24, FillDirection::RightToLeft),
    layout(30, 21, FillDirection::RightToLeft),
    layout(32, 7, FillDirection::LeftToRight),
    layout(33, 7, FillDirection::LeftToRight),
    layout(36, 9, FillDirection::LeftToRight),
    layout(37, 22, FillDirection::LeftToRight),
    layout(38, 20, FillDirection::LeftToRight),
    layout(39, 8, FillDirection::RightToLeft),
    layout(40, 12, FillDirection::LeftToRight),
    layout(41, 14, FillDirection::RightToLeft),
    layout(42, 22, FillDirection::Ctype),
    layout(43, 21, FillDirection::LeftToRight),
    layout(44, 9, FillDirection::LeftToRight),
    layout(46, 9, FillDirection::LeftToRight),
];

pub const DISABLED_DUAL_BLOCK_LAYOUTS: [Layout72; 3] = [
    Layout72 {
        version: 11,
        leds: 16,
        direction: FillDirection::RightToLeft,
        dual_block: true,
    },
    Layout72 {
        version: 13,
        leds: 21,
        direction: FillDirection::LeftToRight,
        dual_block: true,
    },
    Layout72 {
        version: 15,
        leds: 18,
        direction: FillDirection::RightToLeft,
        dual_block: true,
    },
];

pub const UNIMPLEMENTED_BULK_82_VERSIONS: [u8; 2] = [31, 47];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    Legacy71,
    Layout72(Layout72),
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LegacyMode {
    Off = 0x00,
    Static = 0x01,
    Breathing = 0x02,
    Flashing = 0x03,
    Lightning = 0x05,
    Marquee = 0x06,
    Meteor = 0x08,
    Rainbow = 0x1A,
    Random = 0x1F,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode72 {
    Off = 0,
    Static = 1,
    Breathing = 2,
    Flashing = 3,
    DoubleFlashing = 4,
    Lightning = 5,
    Scanner = 6,
    Meteor = 7,
    WaterDrop = 8,
    RainbowMsi = 9,
    ColorRing = 15,
    Planetary = 16,
    DoubleMeteor = 17,
    Energy = 18,
    Blink = 19,
    Clock = 20,
    ColorPulse = 21,
    ColorShift = 22,
    ColorWave = 23,
    Marquee = 24,
    Rainbow = 25,
    RainbowWave = 26,
    Visor = 27,
    Jrainbow = 28,
    RainbowFlash = 29,
    RainbowDblFlash = 30,
    RainbowLine = 33,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Mode72Settings<'a> {
    pub mode: Mode72,
    pub speed: u8,
    pub brightness: u8,
    pub color1: Rgb8,
    pub color2: Rgb8,
    pub user_palette: bool,
    pub save: bool,
    pub led_colors: &'a [Rgb8],
    pub fill_both_arrays: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidColorCount {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "MSI monitor update requires {} colors, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for InvalidColorCount {}

#[derive(Debug)]
pub enum ApplyError<E> {
    ColorCount(InvalidColorCount),
    Transport(E),
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(f, "{error}"),
            Self::Transport(error) => write!(f, "MSI monitor feature write failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {}

#[derive(Debug)]
pub enum QueryError<E> {
    Output(ExactWriteError<E>),
    Input(E),
}

impl<E: fmt::Display> fmt::Display for QueryError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Output(error) => write!(f, "MSI monitor version query write failed: {error}"),
            Self::Input(error) => write!(f, "MSI monitor version query read failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for QueryError<E> {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnimplementedBulk30 {
    pub version: u8,
}

impl fmt::Display for UnimplementedBulk30 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "MSI monitor version {} needs the native 0x82/0x30 bulk path, which is not implemented",
            self.version
        )
    }
}

impl std::error::Error for UnimplementedBulk30 {}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn layout_for_version(version: u8) -> Option<Layout72> {
    LAYOUTS
        .iter()
        .copied()
        .find(|layout| layout.version == version)
}

#[must_use]
pub fn protocol_for_version(version: u8) -> Protocol {
    match layout_for_version(version) {
        Some(layout) => Protocol::Layout72(layout),
        None => Protocol::Legacy71,
    }
}

#[must_use]
pub fn detect(endpoint: &HidEndpointInfo, version: u8) -> Option<Protocol> {
    matches(endpoint).then(|| protocol_for_version(version))
}

#[must_use]
pub fn serialize_version_query() -> OutputReport<QUERY_PACKET_LEN> {
    let mut bytes = [0_u8; QUERY_PACKET_LEN];
    bytes[0] = QUERY_REPORT_ID;
    bytes[1] = OPCODE_GET_VERSION;
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn parse_version_reply(reply: &[u8; QUERY_PACKET_LEN]) -> u8 {
    if reply[1] == QUERY_ACK {
        reply[3]
    } else {
        VERSION_UNKNOWN
    }
}

/// Drains leftover input, writes the 0xB0 query, and returns the layout version.
///
/// # Errors
///
/// Returns a transport error from the output write or timed input read.
pub fn query_layout_version<IO, E>(io: &mut IO) -> Result<u8, QueryError<E>>
where
    IO: OutputWriter<QUERY_PACKET_LEN, Error = E> + TimedInputReader<QUERY_PACKET_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let mut scratch = [0_u8; QUERY_PACKET_LEN];
    loop {
        let pending = io
            .read_input_timeout(&mut scratch, 0)
            .map_err(QueryError::Input)?;
        if pending == 0 {
            break;
        }
    }
    write_exact(io, &serialize_version_query()).map_err(QueryError::Output)?;
    let mut reply = [0_u8; QUERY_PACKET_LEN];
    let read = io
        .read_input_timeout(&mut reply, QUERY_REPLY_TIMEOUT_MS)
        .map_err(QueryError::Input)?;
    if read == 0 {
        return Ok(VERSION_UNKNOWN);
    }
    Ok(parse_version_reply(&reply))
}

/// Builds the 78-byte 0x71 feature report used by MAG272-class monitors.
///
/// # Errors
///
/// Returns [`InvalidColorCount`] unless `colors` has length [`LEGACY_LED_COUNT`].
pub fn serialize_legacy(
    mode: LegacyMode,
    colors: &[Rgb8],
    last_bit: u8,
) -> Result<OutputReport<PACKET_71_LEN>, InvalidColorCount> {
    if colors.len() != LEGACY_LED_COUNT {
        return Err(InvalidColorCount {
            expected: LEGACY_LED_COUNT,
            actual: colors.len(),
        });
    }
    let mut bytes = [0_u8; PACKET_71_LEN];
    let mut offset = 0;
    bytes[offset] = 0x71;
    offset += 1;
    bytes[offset] = 0x01;
    offset += 1;
    offset += 3;
    bytes[offset] = 0x01;
    offset += 1;
    bytes[offset] = 0x64;
    offset += 1;
    offset += 5;
    bytes[offset] = mode as u8;
    offset += 1;
    offset += 3;
    bytes[offset] = 0x01;
    offset += 1;
    bytes[offset] = 0x64;
    offset += 1;
    offset += 5;
    for _ in 0..LEGACY_LED_COUNT {
        bytes[offset] = 0xFF;
        bytes[offset + 1] = 0x00;
        bytes[offset + 2] = 0x00;
        offset += 3;
    }
    for color in colors {
        bytes[offset] = color.r;
        bytes[offset + 1] = color.g;
        bytes[offset + 2] = color.b;
        offset += 3;
    }
    bytes[offset] = last_bit;
    Ok(OutputReport::from_array(bytes))
}

/// Direct on the 0x71 path. Native `DeviceUpdateLEDs` sets the store byte to 0x00.
///
/// # Errors
///
/// Returns [`InvalidColorCount`] unless exactly nine colors are provided.
pub fn serialize_legacy_direct(
    colors: &[Rgb8],
) -> Result<OutputReport<PACKET_71_LEN>, InvalidColorCount> {
    serialize_legacy(LegacyMode::Static, colors, LEGACY_DIRECT_LAST_BIT)
}

#[must_use]
pub fn serialize_72(settings: &Mode72Settings<'_>) -> OutputReport<PACKET_72_LEN> {
    let mut bytes = [0_u8; PACKET_72_LEN];
    bytes[0] = 0x72;
    for base in [1_usize, 12] {
        bytes[base] = settings.mode as u8;
        bytes[base + 1] = settings.color1.r;
        bytes[base + 2] = settings.color1.g;
        bytes[base + 3] = settings.color1.b;
        bytes[base + 4] = settings.speed;
        bytes[base + 5] = settings.brightness;
        bytes[base + 6] = settings.color2.r;
        bytes[base + 7] = settings.color2.g;
        bytes[base + 8] = settings.color2.b;
        bytes[base + 9] = if settings.user_palette { 0x80 } else { 0x00 };
        bytes[base + 10] = 0x00;
    }
    if settings.user_palette {
        let slots = PACKET_72_ARRAY_SLOTS.min(settings.led_colors.len());
        for (slot, color) in settings.led_colors.iter().take(slots).enumerate() {
            let offset_b = PACKET_72_ARRAY_B_INDEX + slot * 3;
            bytes[offset_b] = color.r;
            bytes[offset_b + 1] = color.g;
            bytes[offset_b + 2] = color.b;
            if settings.fill_both_arrays {
                let offset_a = PACKET_72_ARRAY_A_INDEX + slot * 3;
                bytes[offset_a] = color.r;
                bytes[offset_a + 1] = color.g;
                bytes[offset_a + 2] = color.b;
            }
        }
    }
    bytes[PACKET_72_STORE_INDEX] = u8::from(settings.save);
    OutputReport::from_array(bytes)
}

/// Direct on the 0x72 path. Native paints Static from the inline array at index 95.
///
/// # Errors
///
/// Returns [`InvalidColorCount`] unless `colors` matches `layout.leds`.
pub fn serialize_72_direct(
    layout: Layout72,
    colors: &[Rgb8],
    brightness: u8,
) -> Result<OutputReport<PACKET_72_LEN>, InvalidColorCount> {
    if colors.len() != layout.leds {
        return Err(InvalidColorCount {
            expected: layout.leds,
            actual: colors.len(),
        });
    }
    let primary = colors.first().copied().unwrap_or(Rgb8::BLACK);
    let mut wire = colors.to_vec();
    if layout.reverses_wire_order() {
        wire.reverse();
    }
    Ok(serialize_72(&Mode72Settings {
        mode: Mode72::Static,
        speed: 0,
        brightness,
        color1: primary,
        color2: Rgb8::BLACK,
        user_palette: true,
        save: false,
        led_colors: &wire,
        fill_both_arrays: layout.dual_block,
    }))
}

/// Native versions 31 and 47 need a 0x30 bulk report this family does not send.
///
/// # Errors
///
/// Always returns [`UnimplementedBulk30`].
pub fn serialize_bulk_30(version: u8) -> Result<(), UnimplementedBulk30> {
    Err(UnimplementedBulk30 { version })
}

/// Sends one 0x71 feature report and idles the control pipe.
///
/// # Errors
///
/// Returns a color-count error before any write, or the feature-report transport error.
pub fn apply_legacy<W: FeatureWriter<PACKET_71_LEN>>(
    writer: &mut W,
    mode: LegacyMode,
    colors: &[Rgb8],
    last_bit: u8,
) -> Result<(), ApplyError<W::Error>> {
    let report = serialize_legacy(mode, colors, last_bit).map_err(ApplyError::ColorCount)?;
    send_feature(writer, &report).map_err(ApplyError::Transport)?;
    thread::sleep(PIPE_IDLE);
    Ok(())
}

/// Sends the Direct 0x71 feature report.
///
/// # Errors
///
/// Returns a color-count error before any write, or the feature-report transport error.
pub fn apply_legacy_direct<W: FeatureWriter<PACKET_71_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), ApplyError<W::Error>> {
    apply_legacy(writer, LegacyMode::Static, colors, LEGACY_DIRECT_LAST_BIT)
}

/// Sends one 0x72 feature report and idles the control pipe.
///
/// # Errors
///
/// Returns the feature-report transport error.
pub fn apply_72<W: FeatureWriter<PACKET_72_LEN>>(
    writer: &mut W,
    settings: &Mode72Settings<'_>,
) -> Result<(), W::Error> {
    send_feature(writer, &serialize_72(settings))?;
    thread::sleep(PIPE_IDLE);
    Ok(())
}

/// Sends Direct on the 0x72 path.
///
/// # Errors
///
/// Returns a color-count error before any write, or the feature-report transport error.
pub fn apply_72_direct<W: FeatureWriter<PACKET_72_LEN>>(
    writer: &mut W,
    layout: Layout72,
    colors: &[Rgb8],
    brightness: u8,
) -> Result<(), ApplyError<W::Error>> {
    let report = serialize_72_direct(layout, colors, brightness).map_err(ApplyError::ColorCount)?;
    send_feature(writer, &report).map_err(ApplyError::Transport)?;
    thread::sleep(PIPE_IDLE);
    Ok(())
}

fn led_names(count: usize) -> Vec<String> {
    (0..count)
        .map(|index| format!("LED {}", index + 1))
        .collect()
}

fn brightness_100() -> BrightnessRange {
    BrightnessRange {
        min: 0,
        max: 100,
        current: 100,
    }
}

fn speed_medium() -> SpeedRange {
    SpeedRange {
        min: 0,
        max: 2,
        current: 1,
    }
}

fn mode(
    name: &str,
    value: u8,
    color_mode: ModeColorMode,
    speed: Option<SpeedRange>,
    brightness: Option<BrightnessRange>,
) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value: u32::from(value),
        color_mode,
        speed,
        brightness,
    }
}

#[must_use]
pub fn description_legacy() -> ControllerDescription {
    ControllerDescription {
        name: DETECTOR_NAME.into(),
        vendor: "MSI".into(),
        description: DETECTOR_NAME.into(),
        device_type: DeviceType::Monitor,
        modes: vec![
            mode(
                "Direct",
                LegacyMode::Static as u8,
                ModeColorMode::PerLed,
                None,
                None,
            ),
            mode(
                "Static",
                LegacyMode::Static as u8,
                ModeColorMode::PerLed,
                None,
                None,
            ),
            mode(
                "Breathing",
                LegacyMode::Breathing as u8,
                ModeColorMode::PerLed,
                None,
                None,
            ),
            mode(
                "Flashing",
                LegacyMode::Flashing as u8,
                ModeColorMode::PerLed,
                None,
                None,
            ),
            mode(
                "Lightning",
                LegacyMode::Lightning as u8,
                ModeColorMode::PerLed,
                None,
                None,
            ),
            mode(
                "Marquee",
                LegacyMode::Marquee as u8,
                ModeColorMode::None,
                None,
                None,
            ),
            mode(
                "Meteor",
                LegacyMode::Meteor as u8,
                ModeColorMode::None,
                None,
                None,
            ),
            mode(
                "Rainbow",
                LegacyMode::Rainbow as u8,
                ModeColorMode::None,
                None,
                None,
            ),
            mode(
                "Random",
                LegacyMode::Random as u8,
                ModeColorMode::Random,
                None,
                None,
            ),
            mode(
                "Off",
                LegacyMode::Off as u8,
                ModeColorMode::None,
                None,
                None,
            ),
        ],
        zone_names: vec!["Rear".into()],
        led_names: led_names(LEGACY_LED_COUNT),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS),
    }
}

const MODE_72_ROWS: [(&str, Mode72, ModeColorMode, bool, bool); 28] = [
    ("Direct", Mode72::Static, ModeColorMode::PerLed, false, true),
    (
        "Static",
        Mode72::Static,
        ModeColorMode::ModeSpecific,
        false,
        true,
    ),
    (
        "Breathing",
        Mode72::Breathing,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Flashing",
        Mode72::Flashing,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Double Flashing",
        Mode72::DoubleFlashing,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Lightning",
        Mode72::Lightning,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Scanner",
        Mode72::Scanner,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Meteor",
        Mode72::Meteor,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Water Drop",
        Mode72::WaterDrop,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Rainbow",
        Mode72::RainbowMsi,
        ModeColorMode::None,
        true,
        true,
    ),
    (
        "Color Ring",
        Mode72::ColorRing,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Planetary",
        Mode72::Planetary,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Double Meteor",
        Mode72::DoubleMeteor,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Energy",
        Mode72::Energy,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Blink",
        Mode72::Blink,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Clock",
        Mode72::Clock,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Color Pulse",
        Mode72::ColorPulse,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Color Shift",
        Mode72::ColorShift,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Color Wave",
        Mode72::ColorWave,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Marquee",
        Mode72::Marquee,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "Spectrum Cycle",
        Mode72::Rainbow,
        ModeColorMode::None,
        true,
        true,
    ),
    (
        "Rainbow Wave",
        Mode72::RainbowWave,
        ModeColorMode::None,
        true,
        true,
    ),
    (
        "Visor",
        Mode72::Visor,
        ModeColorMode::ModeSpecific,
        true,
        true,
    ),
    (
        "JRainbow",
        Mode72::Jrainbow,
        ModeColorMode::None,
        true,
        true,
    ),
    (
        "Rainbow Flashing",
        Mode72::RainbowFlash,
        ModeColorMode::None,
        true,
        true,
    ),
    (
        "Rainbow Double Flashing",
        Mode72::RainbowDblFlash,
        ModeColorMode::None,
        true,
        true,
    ),
    (
        "Rainbow Line",
        Mode72::RainbowLine,
        ModeColorMode::None,
        true,
        true,
    ),
    ("Off", Mode72::Off, ModeColorMode::None, false, false),
];

#[must_use]
pub fn description_72(layout: Layout72) -> ControllerDescription {
    let brightness = brightness_100();
    let speed = speed_medium();
    ControllerDescription {
        name: DETECTOR_NAME.into(),
        vendor: "MSI".into(),
        description: DETECTOR_NAME.into(),
        device_type: DeviceType::Monitor,
        modes: MODE_72_ROWS
            .into_iter()
            .map(
                |(name, mode_value, color_mode, has_speed, has_brightness)| {
                    mode(
                        name,
                        mode_value as u8,
                        color_mode,
                        has_speed.then_some(speed),
                        has_brightness.then_some(brightness),
                    )
                },
            )
            .collect(),
        zone_names: vec!["Rear".into()],
        led_names: led_names(layout.leds),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn endpoint(
        vendor_id: u16,
        product_id: u16,
        interface_number: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"msi-monitor"[..]),
            vendor_id,
            product_id,
            interface_number,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    fn native_endpoint() -> HidEndpointInfo {
        endpoint(VENDOR_ID, PRODUCT_ID, INTERFACE_NUMBER, USAGE_PAGE, USAGE)
    }

    fn nine_colors() -> [Rgb8; LEGACY_LED_COUNT] {
        std::array::from_fn(|index| {
            let value = u8::try_from(index + 1).expect("LED index fits u8");
            Rgb8::new(value, value.saturating_add(16), value.saturating_add(32))
        })
    }

    struct RecordingFeature<const N: usize> {
        writes: Vec<[u8; N]>,
    }

    impl<const N: usize> RecordingFeature<N> {
        fn new() -> Self {
            Self { writes: Vec::new() }
        }
    }

    impl<const N: usize> FeatureWriter<N> for RecordingFeature<N> {
        type Error = std::io::Error;

        fn send_feature_report(&mut self, report: &OutputReport<N>) -> Result<(), Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(())
        }
    }

    struct ClosedFeature<const N: usize>;

    impl<const N: usize> FeatureWriter<N> for ClosedFeature<N> {
        type Error = std::io::Error;

        fn send_feature_report(&mut self, _report: &OutputReport<N>) -> Result<(), Self::Error> {
            panic!("must not write")
        }
    }

    struct FakeQuery {
        pending: Vec<[u8; QUERY_PACKET_LEN]>,
        replies: Vec<[u8; QUERY_PACKET_LEN]>,
        writes: Vec<[u8; QUERY_PACKET_LEN]>,
        timeouts: Vec<i32>,
    }

    impl OutputWriter<QUERY_PACKET_LEN> for FakeQuery {
        type Error = std::io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<QUERY_PACKET_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(QUERY_PACKET_LEN)
        }
    }

    impl TimedInputReader<QUERY_PACKET_LEN> for FakeQuery {
        type Error = std::io::Error;

        fn read_input_timeout(
            &mut self,
            report: &mut [u8; QUERY_PACKET_LEN],
            timeout_ms: i32,
        ) -> Result<usize, Self::Error> {
            self.timeouts.push(timeout_ms);
            let source = if timeout_ms == 0 {
                &mut self.pending
            } else {
                &mut self.replies
            };
            match source.first() {
                Some(bytes) => {
                    let bytes = *bytes;
                    source.remove(0);
                    *report = bytes;
                    Ok(QUERY_PACKET_LEN)
                }
                None => Ok(0),
            }
        }
    }

    #[test]
    fn detector_matches_native_ipu_and_rejects_neighbors() {
        assert!(matches(&native_endpoint()));
        assert_eq!(
            detect(&native_endpoint(), 34),
            Some(Protocol::Layout72(LAYOUTS[0]))
        );
        assert_eq!(detect(&native_endpoint(), 1), Some(Protocol::Legacy71));
        assert!(!matches(&endpoint(
            VENDOR_ID, PRODUCT_ID, 1, USAGE_PAGE, USAGE
        )));
        assert!(!matches(&endpoint(
            VENDOR_ID,
            PRODUCT_ID,
            INTERFACE_NUMBER,
            0xFF00,
            1
        )));
        assert!(!matches(&endpoint(
            VENDOR_ID,
            PRODUCT_ID,
            INTERFACE_NUMBER,
            USAGE_PAGE,
            1
        )));
        assert!(!matches(&endpoint(
            0x1463,
            PRODUCT_ID,
            INTERFACE_NUMBER,
            USAGE_PAGE,
            USAGE
        )));
        assert!(!matches(&endpoint(
            VENDOR_ID,
            0x3FA5,
            INTERFACE_NUMBER,
            USAGE_PAGE,
            USAGE
        )));
        assert!(detect(&endpoint(VENDOR_ID, 0x0001, 0, 0x0001, 0), 34).is_none());
    }

    #[test]
    fn version_layout_table_matches_native_detector_comments() {
        let native = [
            (34, 9, FillDirection::LeftToRight),
            (5, 12, FillDirection::RightToLeft),
            (8, 24, FillDirection::Circle),
            (10, 9, FillDirection::LeftToRight),
            (12, 9, FillDirection::LeftToRight),
            (14, 14, FillDirection::LeftToRight),
            (17, 8, FillDirection::RightToLeft),
            (20, 12, FillDirection::LeftToRight),
            (21, 18, FillDirection::LeftToRight),
            (22, 24, FillDirection::LeftToRight),
            (24, 12, FillDirection::LeftToRight),
            (25, 24, FillDirection::LeftToRight),
            (28, 9, FillDirection::LeftToRight),
            (29, 24, FillDirection::RightToLeft),
            (30, 21, FillDirection::RightToLeft),
            (32, 7, FillDirection::LeftToRight),
            (33, 7, FillDirection::LeftToRight),
            (36, 9, FillDirection::LeftToRight),
            (37, 22, FillDirection::LeftToRight),
            (38, 20, FillDirection::LeftToRight),
            (39, 8, FillDirection::RightToLeft),
            (40, 12, FillDirection::LeftToRight),
            (41, 14, FillDirection::RightToLeft),
            (42, 22, FillDirection::Ctype),
            (43, 21, FillDirection::LeftToRight),
            (44, 9, FillDirection::LeftToRight),
            (46, 9, FillDirection::LeftToRight),
        ];
        assert_eq!(LAYOUTS.len(), native.len());
        for (layout, (version, leds, direction)) in LAYOUTS.iter().zip(native) {
            assert_eq!(layout.version, version);
            assert_eq!(layout.leds, leds);
            assert_eq!(layout.direction, direction);
            assert!(!layout.dual_block);
            assert_eq!(layout_for_version(version), Some(*layout));
            assert_eq!(protocol_for_version(version), Protocol::Layout72(*layout));
        }
        assert_eq!(protocol_for_version(1), Protocol::Legacy71);
        assert_eq!(protocol_for_version(3), Protocol::Legacy71);
        assert_eq!(protocol_for_version(4), Protocol::Legacy71);
        assert_eq!(protocol_for_version(6), Protocol::Legacy71);
        assert_eq!(protocol_for_version(7), Protocol::Legacy71);
        assert_eq!(protocol_for_version(VERSION_UNKNOWN), Protocol::Legacy71);
    }

    #[test]
    fn dual_block_versions_stay_disabled() {
        for layout in DISABLED_DUAL_BLOCK_LAYOUTS {
            assert!(layout.dual_block);
            assert_eq!(layout_for_version(layout.version), None);
            assert_eq!(protocol_for_version(layout.version), Protocol::Legacy71);
        }
    }

    #[test]
    fn bulk_82_versions_stay_unimplemented() {
        for version in UNIMPLEMENTED_BULK_82_VERSIONS {
            assert_eq!(layout_for_version(version), None);
            assert_eq!(protocol_for_version(version), Protocol::Legacy71);
            assert_eq!(
                serialize_bulk_30(version),
                Err(UnimplementedBulk30 { version })
            );
        }
    }

    #[test]
    fn legacy_direct_packet_is_78_byte_0x71_report() {
        let colors = nine_colors();
        let report = serialize_legacy_direct(&colors).unwrap();
        let bytes = report.as_bytes();
        assert_eq!(bytes.len(), PACKET_71_LEN);
        assert_eq!(bytes[0], 0x71);
        assert_eq!(bytes[1], 0x01);
        assert_eq!(&bytes[2..5], &[0, 0, 0]);
        assert_eq!(bytes[5], 0x01);
        assert_eq!(bytes[6], 0x64);
        assert_eq!(&bytes[7..12], &[0, 0, 0, 0, 0]);
        assert_eq!(bytes[12], LegacyMode::Static as u8);
        assert_eq!(&bytes[13..16], &[0, 0, 0]);
        assert_eq!(bytes[16], 0x01);
        assert_eq!(bytes[17], 0x64);
        assert_eq!(&bytes[18..23], &[0, 0, 0, 0, 0]);
        assert_eq!(&bytes[23..26], &[0xFF, 0x00, 0x00]);
        assert_eq!(&bytes[47..50], &[0xFF, 0x00, 0x00]);
        assert_eq!(&bytes[50..53], &[colors[0].r, colors[0].g, colors[0].b]);
        assert_eq!(&bytes[74..77], &[colors[8].r, colors[8].g, colors[8].b]);
        assert_eq!(bytes[77], LEGACY_DIRECT_LAST_BIT);
        let saved = serialize_legacy(LegacyMode::Breathing, &colors, LEGACY_SAVE_LAST_BIT).unwrap();
        assert_eq!(saved.as_bytes()[0], 0x71);
        assert_eq!(saved.as_bytes()[12], LegacyMode::Breathing as u8);
        assert_eq!(saved.as_bytes()[77], LEGACY_SAVE_LAST_BIT);
    }

    #[test]
    fn layout72_direct_packet_is_168_byte_0x72_report() {
        let layout = layout_for_version(34).expect("version 34 is the verified 0x72 layout");
        let colors = nine_colors();
        let report = serialize_72_direct(layout, &colors, 100).unwrap();
        let bytes = report.as_bytes();
        assert_eq!(bytes.len(), PACKET_72_LEN);
        assert_eq!(bytes[0], 0x72);
        assert_ne!(bytes[0], 0x71);
        for base in [1_usize, 12] {
            assert_eq!(bytes[base], Mode72::Static as u8);
            assert_eq!(
                &bytes[base + 1..base + 4],
                &[colors[0].r, colors[0].g, colors[0].b]
            );
            assert_eq!(bytes[base + 4], 0);
            assert_eq!(bytes[base + 5], 100);
            assert_eq!(&bytes[base + 6..base + 9], &[0, 0, 0]);
            assert_eq!(bytes[base + 9], 0x80);
            assert_eq!(bytes[base + 10], 0);
        }
        assert_eq!(&bytes[23..26], &[0, 0, 0]);
        assert_eq!(
            &bytes[PACKET_72_ARRAY_B_INDEX..PACKET_72_ARRAY_B_INDEX + 3],
            &[colors[0].r, colors[0].g, colors[0].b]
        );
        let last = PACKET_72_ARRAY_B_INDEX + 8 * 3;
        assert_eq!(
            &bytes[last..last + 3],
            &[colors[8].r, colors[8].g, colors[8].b]
        );
        assert_eq!(bytes[PACKET_72_STORE_INDEX], 0);
    }

    #[test]
    fn layout72_right_to_left_reverses_array_but_keeps_color1() {
        let layout = layout_for_version(5).expect("version 5 is MAG272R RTL");
        let colors: Vec<Rgb8> = (0..layout.leds)
            .map(|index| {
                let value = u8::try_from(index + 1).expect("LED index fits u8");
                Rgb8::new(value, 0, 0)
            })
            .collect();
        let report = serialize_72_direct(layout, &colors, 100).unwrap();
        let bytes = report.as_bytes();
        assert_eq!(&bytes[2..5], &[colors[0].r, 0, 0]);
        let first_slot = PACKET_72_ARRAY_B_INDEX;
        let last_slot = PACKET_72_ARRAY_B_INDEX + (layout.leds - 1) * 3;
        assert_eq!(bytes[first_slot], colors[layout.leds - 1].r);
        assert_eq!(bytes[last_slot], colors[0].r);
    }

    #[test]
    fn apply_legacy_direct_writes_serialized_feature_report() {
        let colors = nine_colors();
        let expected = serialize_legacy_direct(&colors).unwrap();
        let mut writer = RecordingFeature::<PACKET_71_LEN>::new();
        apply_legacy_direct(&mut writer, &colors).unwrap();
        assert_eq!(writer.writes, vec![*expected.as_bytes()]);
    }

    #[test]
    fn apply_72_direct_writes_serialized_feature_report() {
        let layout = layout_for_version(34).unwrap();
        let colors = nine_colors();
        let expected = serialize_72_direct(layout, &colors, 100).unwrap();
        let mut writer = RecordingFeature::<PACKET_72_LEN>::new();
        apply_72_direct(&mut writer, layout, &colors, 100).unwrap();
        assert_eq!(writer.writes, vec![*expected.as_bytes()]);
    }

    #[test]
    fn invalid_color_count_rejects_before_any_write() {
        let mut closed71 = ClosedFeature::<PACKET_71_LEN>;
        let error = apply_legacy_direct(&mut closed71, &[]).unwrap_err();
        assert!(matches!(
            error,
            ApplyError::ColorCount(InvalidColorCount {
                expected: LEGACY_LED_COUNT,
                actual: 0
            })
        ));
        let layout = layout_for_version(34).unwrap();
        let mut closed72 = ClosedFeature::<PACKET_72_LEN>;
        let error = apply_72_direct(&mut closed72, layout, &[Rgb8::BLACK], 100).unwrap_err();
        assert!(matches!(
            error,
            ApplyError::ColorCount(InvalidColorCount {
                expected: 9,
                actual: 1
            })
        ));
    }

    #[test]
    fn query_layout_version_drains_then_writes_and_parses_ack() {
        let mut stale = [0_u8; QUERY_PACKET_LEN];
        stale[1] = 0x99;
        stale[3] = 7;
        let mut reply = [0_u8; QUERY_PACKET_LEN];
        reply[0] = QUERY_REPORT_ID;
        reply[1] = QUERY_ACK;
        reply[3] = 34;
        let mut io = FakeQuery {
            pending: vec![stale],
            replies: vec![reply],
            writes: Vec::new(),
            timeouts: Vec::new(),
        };
        let version = query_layout_version(&mut io).unwrap();
        assert_eq!(version, 34);
        assert_eq!(io.writes, vec![*serialize_version_query().as_bytes()]);
        assert_eq!(io.timeouts, vec![0, 0, QUERY_REPLY_TIMEOUT_MS]);
        assert_eq!(parse_version_reply(&reply), 34);
        let mut nack = [0_u8; QUERY_PACKET_LEN];
        nack[1] = 0x00;
        nack[3] = 34;
        assert_eq!(parse_version_reply(&nack), VERSION_UNKNOWN);
    }

    #[test]
    fn descriptions_use_native_zone_and_mode_values() {
        let legacy = description_legacy();
        assert_eq!(legacy.device_type, DeviceType::Monitor);
        assert_eq!(legacy.zone_names, ["Rear"]);
        assert_eq!(legacy.led_names.len(), 9);
        assert_eq!(legacy.modes[0].name, "Direct");
        assert_eq!(legacy.modes[0].value, u32::from(LegacyMode::Static as u8));
        let layout = layout_for_version(34).unwrap();
        let mpg = description_72(layout);
        assert_eq!(mpg.led_names, led_names(9));
        assert_eq!(mpg.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(mpg.modes[0].value, 1);
        assert_eq!(mpg.modes.last().unwrap().name, "Off");
    }
}
