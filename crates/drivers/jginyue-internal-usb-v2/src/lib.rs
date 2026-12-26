#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, SerialIo, TimedInputReader,
};

pub const VENDOR_ID: u16 = 0x1A86;
pub const PRODUCT_ID: u16 = 0xE30B;
pub const HID_REPORT_LEN: usize = 64;
pub const MAX_ZONES: usize = 8;
pub const MAX_LEDS_PER_ZONE: usize = 100;
pub const MAX_MODE_COLORS: usize = 8;
pub const BAUD_RATE: u32 = 115_200;
pub const HID_PACING_MS: u64 = 20;
pub const MODE_PACING_MS: u64 = 10;
pub const HID_READ_TIMEOUT_MS: i32 = 1_000;

pub const MODE_SYNC: u8 = 0x0F;
pub const MODE_OFF: u8 = 0x10;
pub const MODE_STATIC: u8 = 0x11;
pub const MODE_BREATHING: u8 = 0x12;
pub const MODE_CYCLING: u8 = 0x14;
pub const MODE_RANDOM: u8 = 0x15;
pub const MODE_SPRING: u8 = 0x16;
pub const MODE_WAVE: u8 = 0x17;
pub const MODE_WATER: u8 = 0x19;
pub const MODE_RAINBOW: u8 = 0x1A;
pub const MODE_MULTICOLOR_WAVE: u8 = 0x1B;
pub const MODE_MULTICOLOR_CYCLING: u8 = 0x1C;
pub const MODE_SUNRISE: u8 = 0x1D;
pub const MODE_ROTATE_STAR: u8 = 0x1E;
pub const MODE_METEOR: u8 = 0x1F;
pub const MODE_DIRECT: u8 = 0x20;
pub const MODE_CYCLING_BREATHING: u8 = 0x21;
pub const MODE_CYCLING_RAINING: u8 = 0x22;
pub const MODE_MULTICOLOR_WATER_2: u8 = 0x23;
pub const MODE_MULTICOLOR_WATER_1: u8 = 0x24;
pub const MODE_HOURGLASS: u8 = 0x25;

pub const DIRECTION_RIGHT: u8 = 0;
pub const DIRECTION_LEFT: u8 = 1;

const GENERAL_COMMAND: u8 = 0x01;
const REQUEST_MCU_STATUS_EX: u8 = 0x0F;
const DOWNLOAD_ARGB_SETTING: u8 = 0x01;
const REQUEST_ARGB_SETTING: u8 = 0x11;
const CDC_COMMAND_HEADER: u8 = 0x10;
const CDC_FUNCTION_ARGB: u8 = 0x01;

#[must_use]
pub fn matcher() -> HidDeviceMatch {
    if cfg!(target_os = "windows") {
        HidDeviceMatch {
            vendor_id: VENDOR_ID,
            product_id: PRODUCT_ID,
            interface_number: None,
            usage_page: None,
            usage: None,
        }
    } else {
        HidDeviceMatch {
            vendor_id: VENDOR_ID,
            product_id: PRODUCT_ID,
            interface_number: Some(0),
            usage_page: Some(0xFF00),
            usage: Some(1),
        }
    }
}

#[must_use]
pub fn manufacturer_matches(system_manufacturer: &str) -> bool {
    system_manufacturer.to_ascii_uppercase().contains("JGINYUE")
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo, system_manufacturer: &str) -> bool {
    manufacturer_matches(system_manufacturer) && matcher().matches(endpoint)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Area {
    Strip1,
    Strip2,
    Fan1,
    Fan2,
    Fan3,
    Fan4,
    Fan5,
    Other(u8),
}

impl Area {
    #[must_use]
    pub const fn from_wire(value: u8) -> Self {
        match value {
            0x01 => Self::Strip1,
            0x02 => Self::Strip2,
            0x04 => Self::Fan1,
            0x08 => Self::Fan2,
            0x10 => Self::Fan3,
            0x20 => Self::Fan4,
            0x40 => Self::Fan5,
            other => Self::Other(other),
        }
    }

    #[must_use]
    pub const fn wire(self) -> u8 {
        match self {
            Self::Strip1 => 0x01,
            Self::Strip2 => 0x02,
            Self::Fan1 => 0x04,
            Self::Fan2 => 0x08,
            Self::Fan3 => 0x10,
            Self::Fan4 => 0x20,
            Self::Fan5 => 0x40,
            Self::Other(value) => value,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Strip1 => "ARGB Strip Header 1",
            Self::Strip2 => "ARGB Strip Header 2",
            Self::Fan1 => "ARGB Fan Header 1",
            Self::Fan2 => "ARGB Fan Header 2",
            Self::Fan3 => "ARGB Fan Header 3",
            Self::Fan4 => "ARGB Fan Header 4",
            Self::Fan5 => "ARGB Fan Header 5",
            Self::Other(_) => "Unknown Device",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ZoneState {
    pub area: Area,
    pub max_leds: u8,
    pub user_leds: u8,
    pub mode: u8,
    pub colors: Vec<Rgb8>,
    pub direction: u8,
    pub speed: u8,
    pub brightness: u8,
}

impl ZoneState {
    fn empty(area: Area, max_leds: u8) -> Self {
        Self {
            area,
            max_leds,
            user_leds: 0,
            mode: 0,
            colors: Vec::new(),
            direction: 0,
            speed: 0,
            brightness: 0,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Discovery {
    pub zones: Vec<ZoneState>,
    pub supports_global_zone: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Area(u8),
    LedCount {
        requested: usize,
        maximum: usize,
    },
    Direction(u8),
    UnsupportedMode(u8),
    ColorCount {
        mode: u8,
        minimum: usize,
        maximum: usize,
        actual: usize,
    },
    SerialFrameTooLong(usize),
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Area(value) => write!(f, "invalid JGINYUE V2 area 0x{value:02X}"),
            Self::LedCount { requested, maximum } => {
                write!(
                    f,
                    "JGINYUE V2 LED count {requested} exceeds maximum {maximum}"
                )
            }
            Self::Direction(value) => write!(f, "JGINYUE V2 direction must be 0 or 1, got {value}"),
            Self::UnsupportedMode(value) => write!(f, "unsupported JGINYUE V2 mode 0x{value:02X}"),
            Self::ColorCount {
                mode,
                minimum,
                maximum,
                actual,
            } => write!(
                f,
                "JGINYUE V2 mode 0x{mode:02X} requires {minimum}..={maximum} colors, got {actual}"
            ),
            Self::SerialFrameTooLong(length) => {
                write!(
                    f,
                    "JGINYUE V2 CDC frame length {length} exceeds native 512-byte buffer"
                )
            }
        }
    }
}

impl std::error::Error for InvalidSettings {}

#[derive(Debug)]
pub enum ProtocolError<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    InvalidSettings(InvalidSettings),
}

impl<E: fmt::Display> fmt::Display for ProtocolError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "JGINYUE V2 transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short JGINYUE V2 write: expected {expected}, got {actual}"
                )
            }
            Self::InvalidSettings(error) => error.fmt(f),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for ProtocolError<E> {}

impl<E> From<InvalidSettings> for ProtocolError<E> {
    fn from(value: InvalidSettings) -> Self {
        Self::InvalidSettings(value)
    }
}

fn write_hid_exact<T: OutputWriter<HID_REPORT_LEN>>(
    io: &mut T,
    bytes: [u8; HID_REPORT_LEN],
) -> Result<(), ProtocolError<T::Error>> {
    let actual = io
        .write_output(&OutputReport::from_array(bytes))
        .map_err(ProtocolError::Transport)?;
    if actual != HID_REPORT_LEN {
        return Err(ProtocolError::ShortWrite {
            expected: HID_REPORT_LEN,
            actual,
        });
    }
    Ok(())
}

#[must_use]
pub fn status_request() -> [u8; HID_REPORT_LEN] {
    let mut report = [0; HID_REPORT_LEN];
    report[0] = GENERAL_COMMAND;
    report[1] = REQUEST_MCU_STATUS_EX;
    report
}

#[must_use]
pub fn zone_request(area: Area) -> [u8; HID_REPORT_LEN] {
    let mut report = [0; HID_REPORT_LEN];
    report[0] = GENERAL_COMMAND;
    report[1] = REQUEST_ARGB_SETTING;
    report[2] = area.wire();
    report
}

fn parse_status(response: &[u8; HID_REPORT_LEN]) -> Vec<(Area, u8)> {
    if response[1] != REQUEST_MCU_STATUS_EX {
        return Vec::new();
    }
    let mask = response[4];
    (0_u8..8)
        .filter(|bit| mask & (1_u8 << bit) != 0)
        .map(|bit| {
            let area = Area::from_wire(1_u8 << bit);
            (area, response[5 + usize::from(bit)])
        })
        .collect()
}

fn parse_zone(response: &[u8; HID_REPORT_LEN], area: Area, max_leds: u8) -> Option<ZoneState> {
    if response[1] != REQUEST_ARGB_SETTING || response[2] != area.wire() {
        return None;
    }
    let count = usize::from((response[5] & 0x0F).min(8));
    let colors = (0..count)
        .map(|index| {
            let offset = 8 + index * 3;
            Rgb8::new(response[offset], response[offset + 1], response[offset + 2])
        })
        .collect();
    Some(ZoneState {
        area,
        max_leds,
        user_leds: response[4],
        mode: response[3],
        colors,
        direction: (response[5] & 0x10) >> 4,
        speed: response[6],
        brightness: response[7],
    })
}

/// Performs the native V2 initialization lifecycle and discovers the device's active areas.
/// Timed-out or invalid status replies preserve the native zero-zone result. A failed/invalid
/// per-zone settings reply preserves the area and maximum LED count with zeroed settings.
///
/// # Errors
/// Returns HID transport or short-write failures.
pub fn discover<T, E>(io: &mut T) -> Result<Discovery, ProtocolError<E>>
where
    T: OutputWriter<HID_REPORT_LEN, Error = E> + TimedInputReader<HID_REPORT_LEN, Error = E>,
{
    write_hid_exact(io, status_request())?;
    thread::sleep(Duration::from_millis(HID_PACING_MS));
    let mut response = [0; HID_REPORT_LEN];
    let read = io
        .read_input_timeout(&mut response, HID_READ_TIMEOUT_MS)
        .map_err(ProtocolError::Transport)?;
    if read == 0 || response[1] != REQUEST_MCU_STATUS_EX {
        return Ok(Discovery::default());
    }

    let mut zones = Vec::new();
    for (area, max_leds) in parse_status(&response) {
        write_hid_exact(io, zone_request(area))?;
        thread::sleep(Duration::from_millis(HID_PACING_MS));
        response.fill(0);
        let read = io
            .read_input_timeout(&mut response, HID_READ_TIMEOUT_MS)
            .map_err(ProtocolError::Transport)?;
        let state = if read == 0 {
            ZoneState::empty(area, max_leds)
        } else {
            parse_zone(&response, area, max_leds)
                .unwrap_or_else(|| ZoneState::empty(area, max_leds))
        };
        zones.push(state);
    }
    Ok(Discovery {
        zones,
        supports_global_zone: false,
    })
}

fn mode_color_bounds(mode: u8) -> Option<(usize, usize)> {
    match mode {
        MODE_OFF | MODE_CYCLING | MODE_RANDOM | MODE_RAINBOW => Some((0, 0)),
        MODE_STATIC | MODE_BREATHING | MODE_WAVE | MODE_WATER | MODE_METEOR
        | MODE_CYCLING_RAINING => Some((1, 1)),
        MODE_MULTICOLOR_CYCLING
        | MODE_SUNRISE
        | MODE_ROTATE_STAR
        | MODE_CYCLING_BREATHING
        | MODE_MULTICOLOR_WATER_1
        | MODE_MULTICOLOR_WATER_2 => Some((1, 8)),
        _ => None,
    }
}

/// Serializes one native 64-byte HID hardware-mode transaction.
///
/// # Errors
/// Returns validation errors for unsupported modes, direction, LED count, or color count.
pub fn mode_report(
    area: Area,
    mode: u8,
    led_count: usize,
    colors: &[Rgb8],
    speed: u8,
    brightness: u8,
    direction: u8,
) -> Result<[u8; HID_REPORT_LEN], InvalidSettings> {
    let (minimum, maximum) =
        mode_color_bounds(mode).ok_or(InvalidSettings::UnsupportedMode(mode))?;
    if led_count > MAX_LEDS_PER_ZONE {
        return Err(InvalidSettings::LedCount {
            requested: led_count,
            maximum: MAX_LEDS_PER_ZONE,
        });
    }
    if direction > 1 {
        return Err(InvalidSettings::Direction(direction));
    }
    if colors.len() < minimum || colors.len() > maximum {
        return Err(InvalidSettings::ColorCount {
            mode,
            minimum,
            maximum,
            actual: colors.len(),
        });
    }
    let mut report = [0; HID_REPORT_LEN];
    report[0] = GENERAL_COMMAND;
    report[1] = DOWNLOAD_ARGB_SETTING;
    report[2] = area.wire();
    report[3] = mode;
    report[4] = u8::try_from(led_count).map_err(|_| InvalidSettings::LedCount {
        requested: led_count,
        maximum: MAX_LEDS_PER_ZONE,
    })?;
    report[5] = (u8::try_from(colors.len()).unwrap_or(8) & 0x0F) | ((direction & 1) << 4);
    report[6] = speed;
    report[7] = brightness;
    for (index, color) in colors.iter().take(MAX_MODE_COLORS).enumerate() {
        let offset = 8 + index * 3;
        report[offset] = color.r;
        report[offset + 1] = color.g;
        report[offset + 2] = color.b;
    }
    Ok(report)
}

/// Applies one native hardware-mode HID report and preserves the 10 ms post-write pacing.
///
/// # Errors
/// Returns validation, HID transport, or short-write failures.
#[allow(clippy::too_many_arguments)]
pub fn apply_mode<T: OutputWriter<HID_REPORT_LEN>>(
    io: &mut T,
    area: Area,
    mode: u8,
    led_count: usize,
    colors: &[Rgb8],
    speed: u8,
    brightness: u8,
    direction: u8,
) -> Result<(), ProtocolError<T::Error>> {
    write_hid_exact(
        io,
        mode_report(area, mode, led_count, colors, speed, brightness, direction)?,
    )?;
    thread::sleep(Duration::from_millis(MODE_PACING_MS));
    Ok(())
}

/// Builds the native variable-length CDC Direct frame. The upstream `+2` padding when the
/// nominal frame is exactly divisible by 64 is preserved.
///
/// # Errors
/// Returns validation errors when LED count exceeds the discovered/global maximum or native buffer.
pub fn direct_frame(
    area: Area,
    maximum: usize,
    colors: &[Rgb8],
) -> Result<Vec<u8>, InvalidSettings> {
    let maximum = maximum.min(MAX_LEDS_PER_ZONE);
    if colors.len() > maximum {
        return Err(InvalidSettings::LedCount {
            requested: colors.len(),
            maximum,
        });
    }
    let nominal = 10 + colors.len() * 3;
    let length = if nominal.is_multiple_of(64) {
        nominal + 2
    } else {
        nominal
    };
    if length > 512 {
        return Err(InvalidSettings::SerialFrameTooLong(length));
    }
    let mut frame = vec![0_u8; length];
    frame[0] = CDC_COMMAND_HEADER;
    frame[1] = CDC_FUNCTION_ARGB;
    frame[2] = area.wire();
    frame[3] = MODE_DIRECT;
    frame[4] = u8::try_from(colors.len()).map_err(|_| InvalidSettings::LedCount {
        requested: colors.len(),
        maximum,
    })?;
    for (index, color) in colors.iter().enumerate() {
        let offset = 8 + index * 3;
        frame[offset] = color.r;
        frame[offset + 1] = color.g;
        frame[offset + 2] = color.b;
    }
    Ok(frame)
}

/// Sends one Direct CDC frame exactly once.
///
/// # Errors
/// Returns validation, serial transport, or short-write failures.
pub fn apply_direct<T: SerialIo>(
    io: &mut T,
    area: Area,
    maximum: usize,
    colors: &[Rgb8],
) -> Result<(), ProtocolError<T::Error>> {
    let frame = direct_frame(area, maximum, colors)?;
    let actual = io.write_serial(&frame).map_err(ProtocolError::Transport)?;
    if actual != frame.len() {
        return Err(ProtocolError::ShortWrite {
            expected: frame.len(),
            actual,
        });
    }
    Ok(())
}

#[must_use]
pub const fn firmware_version() -> &'static str {
    ""
}

#[must_use]
#[allow(clippy::too_many_lines)]
pub fn description(mainboard: &str, zones: &[ZoneState]) -> ControllerDescription {
    let speed = Some(SpeedRange {
        min: 0,
        max: 255,
        current: 128,
    });
    let brightness = Some(BrightnessRange {
        min: 0,
        max: 255,
        current: 255,
    });
    let modes = [
        ("Direct", MODE_DIRECT, ModeColorMode::PerLed, None, None),
        ("Off", MODE_OFF, ModeColorMode::None, None, None),
        (
            "Static",
            MODE_STATIC,
            ModeColorMode::ModeSpecific,
            None,
            brightness,
        ),
        (
            "Breathing",
            MODE_BREATHING,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Cycling",
            MODE_CYCLING,
            ModeColorMode::None,
            speed,
            brightness,
        ),
        (
            "Random",
            MODE_RANDOM,
            ModeColorMode::None,
            speed,
            brightness,
        ),
        (
            "Wave",
            MODE_WAVE,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Water",
            MODE_WATER,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Rainbow",
            MODE_RAINBOW,
            ModeColorMode::None,
            speed,
            brightness,
        ),
        (
            "Multicolor CYCLING",
            MODE_MULTICOLOR_CYCLING,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Sunrise",
            MODE_SUNRISE,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Rotate Star",
            MODE_ROTATE_STAR,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Meteor",
            MODE_METEOR,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Cycling Breathing",
            MODE_CYCLING_BREATHING,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Raining",
            MODE_CYCLING_RAINING,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Multicolor Water 1",
            MODE_MULTICOLOR_WATER_1,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Multicolor Water 2",
            MODE_MULTICOLOR_WATER_2,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
    ];
    ControllerDescription {
        name: format!("JGINYUE {mainboard} Internal USB Controller V2"),
        vendor: "JGINYUE".into(),
        description: "JGINYUE USB ARGB Device".into(),
        device_type: DeviceType::Motherboard,
        modes: modes
            .into_iter()
            .map(
                |(name, value, color_mode, speed, brightness)| ModeDescription {
                    name: name.into(),
                    value: u32::from(value),
                    color_mode,
                    speed,
                    brightness,
                },
            )
            .collect(),
        zone_names: zones.iter().map(|zone| zone.area.name().into()).collect(),
        led_names: Vec::new(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::Arc;

    fn endpoint(interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"jginyue-v2"[..]),
            VENDOR_ID,
            PRODUCT_ID,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detector_preserves_platform_and_dmi_constraints() {
        assert!(manufacturer_matches("JGINYUE Technology"));
        assert!(!manufacturer_matches("Other"));
        let expected = if cfg!(target_os = "windows") {
            endpoint(7, 1, 2)
        } else {
            endpoint(0, 0xFF00, 1)
        };
        assert!(matches(&expected, "jginyue"));
        assert!(!matches(&expected, "other"));
    }

    #[derive(Debug, Default)]
    struct FakeHid {
        writes: Vec<[u8; HID_REPORT_LEN]>,
        reads: Vec<[u8; HID_REPORT_LEN]>,
    }

    impl OutputWriter<HID_REPORT_LEN> for FakeHid {
        type Error = io::Error;
        fn write_output(
            &mut self,
            report: &OutputReport<HID_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(HID_REPORT_LEN)
        }
    }

    impl TimedInputReader<HID_REPORT_LEN> for FakeHid {
        type Error = io::Error;
        fn read_input_timeout(
            &mut self,
            report: &mut [u8; HID_REPORT_LEN],
            _: i32,
        ) -> Result<usize, Self::Error> {
            if self.reads.is_empty() {
                return Ok(0);
            }
            *report = self.reads.remove(0);
            Ok(HID_REPORT_LEN)
        }
    }

    #[test]
    fn discovery_preserves_status_mask_and_zone_reads() {
        let mut status = [0; HID_REPORT_LEN];
        status[1] = 0x0F;
        status[4] = 0x05;
        status[5] = 100;
        status[7] = 24;
        let mut strip = [0; HID_REPORT_LEN];
        strip[1] = 0x11;
        strip[2] = 0x01;
        strip[3] = MODE_BREATHING;
        strip[4] = 12;
        strip[5] = 0x11;
        strip[6] = 0x44;
        strip[7] = 0x55;
        strip[8..11].copy_from_slice(&[1, 2, 3]);
        let mut fan = [0; HID_REPORT_LEN];
        fan[1] = 0x11;
        fan[2] = 0x04;
        let mut io = FakeHid {
            reads: vec![status, strip, fan],
            ..FakeHid::default()
        };
        let found = discover(&mut io).unwrap();
        assert_eq!(found.zones.len(), 2);
        assert_eq!(
            (found.zones[0].area, found.zones[0].max_leds),
            (Area::Strip1, 100)
        );
        assert_eq!(
            (found.zones[1].area, found.zones[1].max_leds),
            (Area::Fan1, 24)
        );
        assert_eq!(found.zones[0].colors, [Rgb8::new(1, 2, 3)]);
        assert_eq!(found.zones[0].direction, 1);
        assert_eq!(&io.writes[0][..3], &[1, 0x0F, 0]);
        assert_eq!(&io.writes[1][..3], &[1, 0x11, 1]);
        assert_eq!(&io.writes[2][..3], &[1, 0x11, 4]);
    }

    #[test]
    fn invalid_or_timed_out_discovery_preserves_zero_zone_behavior() {
        let mut io = FakeHid::default();
        assert!(discover(&mut io).unwrap().zones.is_empty());
        let mut invalid = [0; HID_REPORT_LEN];
        invalid[1] = 0x99;
        let mut io = FakeHid {
            reads: vec![invalid],
            ..FakeHid::default()
        };
        assert!(discover(&mut io).unwrap().zones.is_empty());
    }

    #[test]
    fn hardware_mode_packet_and_color_limits_are_exact() {
        let report = mode_report(
            Area::Strip2,
            MODE_SUNRISE,
            25,
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
            0x77,
            0x88,
            1,
        )
        .unwrap();
        assert_eq!(
            &report[..14],
            &[1, 1, 2, 0x1D, 25, 0x12, 0x77, 0x88, 1, 2, 3, 4, 5, 6]
        );
        assert!(mode_report(Area::Strip1, MODE_OFF, 0, &[Rgb8::new(1, 2, 3)], 0, 0, 0).is_err());
        assert!(mode_report(Area::Strip1, MODE_HOURGLASS, 0, &[], 0, 0, 0).is_err());
    }

    #[derive(Debug, Default)]
    struct FakeSerial {
        writes: Vec<Vec<u8>>,
    }

    impl SerialIo for FakeSerial {
        type Error = io::Error;
        fn write_serial(&mut self, bytes: &[u8]) -> Result<usize, Self::Error> {
            self.writes.push(bytes.to_vec());
            Ok(bytes.len())
        }
        fn read_serial(&mut self, _: &mut [u8]) -> Result<usize, Self::Error> {
            Ok(0)
        }
        fn clear_serial_input(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
        fn set_serial_dtr(&mut self, _: bool) -> Result<(), Self::Error> {
            Ok(())
        }
        fn set_serial_rts(&mut self, _: bool) -> Result<(), Self::Error> {
            Ok(())
        }
        fn send_serial_break(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
    }

    #[test]
    fn direct_cdc_frame_preserves_header_rgb_and_64_byte_padding_rule() {
        let colors = vec![Rgb8::new(1, 2, 3); 18];
        let frame = direct_frame(Area::Fan2, 100, &colors).unwrap();
        assert_eq!(frame.len(), 66);
        assert_eq!(&frame[..11], &[0x10, 1, 8, 0x20, 18, 0, 0, 0, 1, 2, 3]);
        assert_eq!(&frame[64..], &[0, 0]);
        let mut io = FakeSerial::default();
        apply_direct(&mut io, Area::Fan2, 100, &colors).unwrap();
        assert_eq!(io.writes, [frame]);
    }

    #[test]
    fn model_preserves_mode_order_dynamic_zone_names_and_empty_firmware() {
        let zones = [
            ZoneState::empty(Area::Strip1, 100),
            ZoneState::empty(Area::Fan5, 32),
        ];
        let description = description("B760M", &zones);
        assert_eq!(description.name, "JGINYUE B760M Internal USB Controller V2");
        assert_eq!(
            description.zone_names,
            ["ARGB Strip Header 1", "ARGB Fan Header 5"]
        );
        assert_eq!(
            description.modes.first().unwrap().value,
            u32::from(MODE_DIRECT)
        );
        assert_eq!(description.modes.len(), 17);
        assert_eq!(firmware_version(), "");
    }
}
