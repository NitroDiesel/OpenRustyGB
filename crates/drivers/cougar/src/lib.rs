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
    send_feature, write_exact,
};

pub const KEYBOARD_REPORT_LEN: usize = 65;
pub const KEYBOARD_LED_COUNT: usize = 113;
pub const REVENGER_REPORT_LEN: usize = 9;
pub const REVENGER_ZONE_COUNT: usize = 3;
pub const REVENGER_EFFECT_COLOR_COUNT: usize = 7;
const KEYBOARD_PACKET_DELAY: Duration = Duration::from_millis(1);
const SAVE_START_DELAY: Duration = Duration::from_millis(10);
const SAVE_PROFILE_DELAY: Duration = Duration::from_millis(150);
const SAVE_MODE_DELAY: Duration = Duration::from_millis(10);
const WAVE_TIMERS: [u8; 5] = [20, 40, 60, 80, 100];

pub const KEYBOARD_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x060B,
    product_id: 0x7010,
    interface_number: Some(3),
    usage_page: Some(0xFF00),
    usage: Some(1),
};

pub const REVENGER_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x12CF,
    product_id: 0x0412,
    interface_number: Some(0),
    usage_page: Some(0x0001),
    usage: Some(2),
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CougarDevice {
    Keyboard700kEvo,
    RevengerSt,
}

#[must_use]
pub fn match_device(endpoint: &HidEndpointInfo) -> Option<CougarDevice> {
    if KEYBOARD_MATCH.matches(endpoint) {
        Some(CougarDevice::Keyboard700kEvo)
    } else if REVENGER_MATCH.matches(endpoint) {
        Some(CougarDevice::RevengerSt)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum KeyboardMode {
    Static = 0x00,
    Breathing = 0x01,
    SpectrumCycle = 0x02,
    Reactive = 0x03,
    Wave = 0x04,
    Ripple = 0x05,
    Star = 0x06,
    Scan = 0x07,
    Rhythm = 0x08,
    Rain = 0x09,
    Snake = 0x0A,
    Direct = 0x0B,
    Off = 0x0C,
}

impl KeyboardMode {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Static => "Static",
            Self::Breathing => "Breathing",
            Self::SpectrumCycle => "Spectrum Cycle",
            Self::Reactive => "Reactive",
            Self::Wave => "Wave",
            Self::Ripple => "Ripple",
            Self::Star => "Star",
            Self::Scan => "Scan",
            Self::Rhythm => "Rhythm",
            Self::Rain => "Rain",
            Self::Snake => "Snake",
            Self::Direct => "Direct",
            Self::Off => "Off",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyboardDirection {
    Left,
    Right,
    Up,
    Down,
    Horizontal,
    Vertical,
}

impl KeyboardDirection {
    const fn wire(self) -> u8 {
        match self {
            Self::Left => 4,
            Self::Right => 0,
            Self::Up => 6,
            Self::Down => 2,
            Self::Horizontal => 11,
            Self::Vertical => 12,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidKeyboardSettings {
    DirectMode,
    Brightness(u8),
    Speed(u8),
    Direction { mode: KeyboardMode },
}

impl fmt::Display for InvalidKeyboardSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DirectMode => f.write_str("Direct uses the per-key transaction"),
            Self::Brightness(value) => write!(f, "brightness must be 0..=100, got {value}"),
            Self::Speed(value) => write!(f, "speed must be 1..=10, got {value}"),
            Self::Direction { mode } => write!(f, "{} does not expose that direction", mode.name()),
        }
    }
}

impl std::error::Error for InvalidKeyboardSettings {}

const KEYVALUE_MAP: [u8; KEYBOARD_LED_COUNT] = [
    0, 9, 18, 27, 36, 45, 54, 63, 72, 81, 90, 99, 108, 117, 126, 15, 135, 140, 141, 142, 1, 10, 19,
    28, 37, 46, 55, 64, 73, 82, 91, 100, 109, 127, 128, 24, 33, 42, 51, 60, 69, 2, 11, 20, 29, 38,
    47, 56, 65, 74, 83, 92, 101, 110, 119, 129, 78, 87, 96, 105, 16, 25, 3, 12, 21, 30, 39, 48, 57,
    66, 75, 84, 93, 102, 120, 34, 43, 52, 4, 22, 31, 40, 49, 58, 67, 76, 85, 94, 103, 121, 130, 70,
    79, 88, 106, 5, 14, 23, 50, 86, 95, 104, 113, 122, 131, 132, 133, 97, 147, 148, 149, 150, 151,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyboardDirectTransaction(Vec<OutputReport<KEYBOARD_REPORT_LEN>>);

impl KeyboardDirectTransaction {
    /// Builds the native 14-key chunk stream, including the final packet's inherited tail bytes.
    ///
    /// # Errors
    /// Returns an error unless exactly 113 logical key colors are supplied.
    pub fn new(colors: &[Rgb8]) -> Result<Self, usize> {
        if colors.len() != KEYBOARD_LED_COUNT {
            return Err(colors.len());
        }
        let mut report = [0; KEYBOARD_REPORT_LEN];
        report[..9].copy_from_slice(&[0x00, 0x14, 0x2C, 0x0B, 0x00, 0xFF, 0x64, 0x00, 0x01]);
        let mut reports = Vec::with_capacity(9);
        for start in (0..KEYBOARD_LED_COUNT).step_by(14) {
            let count = (KEYBOARD_LED_COUNT - start).min(14);
            if count < 14 {
                report[8] = 3;
            }
            for index in 0..count {
                let logical = start + index;
                let offset = 9 + index * 4;
                report[offset] = KEYVALUE_MAP[logical];
                report[offset + 1] = colors[logical].r;
                report[offset + 2] = colors[logical].g;
                report[offset + 3] = colors[logical].b;
            }
            reports.push(OutputReport::from_array(report));
            report[8] = 2;
        }
        Ok(Self(reports))
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<KEYBOARD_REPORT_LEN>] {
        &self.0
    }

    /// Sends all native Direct chunks with the 1 ms inter-packet delay.
    ///
    /// # Errors
    /// Returns the first transport or short-write error.
    pub fn apply<W: OutputWriter<KEYBOARD_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        for report in &self.0 {
            write_exact(writer, report)?;
            thread::sleep(KEYBOARD_PACKET_DELAY);
        }
        Ok(())
    }
}

fn keyboard_direction_valid(mode: KeyboardMode, direction: KeyboardDirection) -> bool {
    match mode {
        KeyboardMode::Wave => matches!(
            direction,
            KeyboardDirection::Left
                | KeyboardDirection::Right
                | KeyboardDirection::Up
                | KeyboardDirection::Down
        ),
        KeyboardMode::Scan => true,
        _ => direction == KeyboardDirection::Left,
    }
}

#[derive(Clone, Copy)]
struct NativeHsv {
    hue: i32,
    saturation: i32,
    value: i32,
}

fn native_rgb_to_hsv(color: Rgb8) -> NativeHsv {
    let r = i32::from(color.r);
    let g = i32::from(color.g);
    let b = i32::from(color.b);
    let min = r.min(g).min(b);
    let max = r.max(g).max(b);
    let delta = max - min;
    if delta == 0 {
        NativeHsv {
            hue: -1,
            saturation: 0,
            value: max,
        }
    } else {
        let mut hue = if r == max {
            ((g - b) * 60) / delta
        } else if g == max {
            ((b - r) * 60) / delta + 120
        } else {
            ((r - g) * 60) / delta + 240
        };
        if hue < 0 {
            hue += 360;
        }
        NativeHsv {
            hue,
            saturation: (256 * delta - 8) / max,
            value: max,
        }
    }
}

fn native_hsv_to_rgb(hsv: NativeHsv) -> Rgb8 {
    if hsv.saturation == 0 {
        let value = u8::try_from(hsv.value).unwrap_or_default();
        return Rgb8::new(value, value, value);
    }
    let hue = hsv.hue % 360;
    let saturation = hsv.saturation;
    let value = hsv.value;
    let sector = hue / 60;
    let p = (256 * value - saturation * value) / 256;
    let (r, g, b) = if sector & 1 != 0 {
        let q = (256 * 60 * value - hue * saturation * value + 60 * saturation * value * sector)
            / (256 * 60);
        match sector {
            1 => (q, value, p),
            3 => (p, q, value),
            5 => (value, p, q),
            _ => (0, 0, 0),
        }
    } else {
        let t = (256 * 60 * value + hue * saturation * value
            - 60 * saturation * value * (sector + 1))
            / (256 * 60);
        match sector {
            0 => (value, t, p),
            2 => (p, value, t),
            4 => (t, p, value),
            _ => (0, 0, 0),
        }
    };
    Rgb8::new(
        u8::try_from(r).unwrap_or_default(),
        u8::try_from(g).unwrap_or_default(),
        u8::try_from(b).unwrap_or_default(),
    )
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyboardModeTransaction(OutputReport<KEYBOARD_REPORT_LEN>);

impl KeyboardModeTransaction {
    /// Builds one volatile native hardware-mode report.
    ///
    /// # Errors
    /// Rejects settings outside the upstream mode surface.
    pub fn new(
        mode: KeyboardMode,
        speed: u8,
        brightness: u8,
        direction: KeyboardDirection,
        color: Rgb8,
        random: bool,
    ) -> Result<Self, InvalidKeyboardSettings> {
        if mode == KeyboardMode::Direct {
            return Err(InvalidKeyboardSettings::DirectMode);
        }
        if brightness > 100 {
            return Err(InvalidKeyboardSettings::Brightness(brightness));
        }
        if matches!(mode, KeyboardMode::Static | KeyboardMode::Off) {
            if speed != 0 {
                return Err(InvalidKeyboardSettings::Speed(speed));
            }
        } else if !(1..=10).contains(&speed) {
            return Err(InvalidKeyboardSettings::Speed(speed));
        }
        if !keyboard_direction_valid(mode, direction) {
            return Err(InvalidKeyboardSettings::Direction { mode });
        }
        let mut report = [0; KEYBOARD_REPORT_LEN];
        report[..3].copy_from_slice(&[0, 0x14, 0x2C]);
        report[3] = mode as u8;
        report[5] = speed;
        report[6] = brightness;
        report[7] = u8::from(random);
        report[8] = direction.wire();
        match mode {
            KeyboardMode::Off => {}
            KeyboardMode::SpectrumCycle => report[7] = 1,
            KeyboardMode::Wave => {
                report[7] = if random { 2 } else { 0 };
                report[9] = 2;
                let colors = if random {
                    [color; 5]
                } else {
                    let mut hsv = native_rgb_to_hsv(color);
                    hsv.value /= 2;
                    let half = native_hsv_to_rgb(hsv);
                    hsv.value /= 4;
                    let eighth = native_hsv_to_rgb(hsv);
                    [color, half, eighth, half, color]
                };
                report[10] = 5;
                for (i, value) in colors.into_iter().enumerate() {
                    let offset = 11 + i * 4;
                    report[offset] = WAVE_TIMERS[i];
                    report[offset + 1] = value.r;
                    report[offset + 2] = value.g;
                    report[offset + 3] = value.b;
                }
            }
            KeyboardMode::Ripple | KeyboardMode::Scan => {
                report[10] = 1;
                report[11] = 100;
                report[12] = color.r;
                report[13] = color.g;
                report[14] = color.b;
            }
            KeyboardMode::Rhythm => {
                report[7] = if random { 2 } else { 0 };
                report[10] = color.r;
                report[11] = color.g;
                report[12] = color.b;
            }
            _ => {
                report[10] = color.r;
                report[11] = color.g;
                report[12] = color.b;
            }
        }
        Ok(Self(OutputReport::from_array(report)))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<KEYBOARD_REPORT_LEN> {
        &self.0
    }

    /// Sends one volatile mode report.
    ///
    /// # Errors
    /// Returns a transport or short-write error.
    pub fn apply<W: OutputWriter<KEYBOARD_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        write_exact(writer, &self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyboardSaveTransaction {
    start: OutputReport<KEYBOARD_REPORT_LEN>,
    profile: OutputReport<KEYBOARD_REPORT_LEN>,
    mode: KeyboardModeTransaction,
    end: OutputReport<KEYBOARD_REPORT_LEN>,
}

impl KeyboardSaveTransaction {
    /// Builds the native manual-save sequence for profile 1, lighting slot 0.
    ///
    /// # Errors
    /// Rejects the same invalid settings as [`KeyboardModeTransaction`].
    pub fn new(
        mode: KeyboardMode,
        speed: u8,
        brightness: u8,
        direction: KeyboardDirection,
        color: Rgb8,
        random: bool,
    ) -> Result<Self, InvalidKeyboardSettings> {
        let mut start = [0; KEYBOARD_REPORT_LEN];
        start[..5].copy_from_slice(&[0, 0x12, 0x02, 0, 0]);
        let mut profile = [0; KEYBOARD_REPORT_LEN];
        profile[..9].copy_from_slice(&[0, 0x14, 0, 0, 0, 1, 0, 0, 0]);
        let mut end = [0; KEYBOARD_REPORT_LEN];
        end[..5].copy_from_slice(&[0, 0x12, 0x03, 0, 0]);
        Ok(Self {
            start: OutputReport::from_array(start),
            profile: OutputReport::from_array(profile),
            mode: KeyboardModeTransaction::new(mode, speed, brightness, direction, color, random)?,
            end: OutputReport::from_array(end),
        })
    }

    /// Applies the native 10/150/10 ms save sequence.
    ///
    /// # Errors
    /// Returns the first transport or short-write error.
    pub fn apply<W: OutputWriter<KEYBOARD_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        write_exact(writer, &self.start)?;
        thread::sleep(SAVE_START_DELAY);
        write_exact(writer, &self.profile)?;
        thread::sleep(SAVE_PROFILE_DELAY);
        self.mode.apply(writer)?;
        thread::sleep(SAVE_MODE_DELAY);
        write_exact(writer, &self.end)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RevengerMode {
    Off,
    Direct,
    Breathing,
    Swift,
    FlowLeft,
    FlowRight,
}

impl RevengerMode {
    const fn value(self) -> u8 {
        match self {
            Self::Off => 0x00,
            Self::Direct => 0x01,
            Self::Breathing => 0x02,
            Self::Swift => 0x04,
            Self::FlowLeft => 0x09,
            Self::FlowRight => 0x0B,
        }
    }
}

#[derive(Clone, Copy)]
struct RevengerMap {
    mode_map: [u8; 3],
    mode_byte: [u8; 3],
    rgb_map: [u8; 3],
    rgb_byte: [u8; 3],
    brightness_map: [u8; 3],
    brightness_byte: [u8; 3],
    speed_map: [u8; 3],
    speed_byte: [u8; 3],
}

const DIRECT_MAP: RevengerMap = RevengerMap {
    mode_map: [0x77, 0x55, 0xE6],
    mode_byte: [1, 0, 0],
    rgb_map: [0x79, 0x57, 0xE8],
    rgb_byte: [1, 0, 0],
    brightness_map: [0x78, 0x56, 0xE7],
    brightness_byte: [1, 0, 0],
    speed_map: [0, 0, 0],
    speed_byte: [1, 0, 0],
};
const OFF_MAP: RevengerMap = RevengerMap {
    mode_map: [0x77, 0x55, 0xE6],
    mode_byte: [1, 0, 0],
    rgb_map: [0; 3],
    rgb_byte: [0; 3],
    brightness_map: [0; 3],
    brightness_byte: [0; 3],
    speed_map: [0; 3],
    speed_byte: [0; 3],
};
const BREATHING_MAP: RevengerMap = RevengerMap {
    mode_map: [0x77, 0x55, 0xE6],
    mode_byte: [1, 0, 0],
    rgb_map: [0x85, 0x63, 0xF4],
    rgb_byte: [1, 0, 0],
    brightness_map: [0x84, 0x62, 0xF3],
    brightness_byte: [1, 0, 0],
    speed_map: [0x7C, 0x5A, 0xEB],
    speed_byte: [1, 0, 0],
};
const SWIFT_MAP: RevengerMap = RevengerMap {
    mode_map: [0x77, 0x55, 0xE6],
    mode_byte: [1, 0, 0],
    rgb_map: [0xB0, 0x8E, 0x1F],
    rgb_byte: [1, 0, 1],
    brightness_map: [0xAF, 0x8D, 0x1E],
    brightness_byte: [1, 0, 1],
    speed_map: [0xAD, 0x8B, 0x1C],
    speed_byte: [1, 0, 1],
};
const FLOW_MAP: RevengerMap = RevengerMap {
    mode_map: [0x77, 0, 0xE6],
    mode_byte: [1, 0, 0],
    rgb_map: [0xB0, 0, 0x1F],
    rgb_byte: [1, 0, 1],
    brightness_map: [0xAF, 0, 0x1E],
    brightness_byte: [1, 0, 1],
    speed_map: [0xAD, 0, 0x1C],
    speed_byte: [1, 0, 1],
};

const fn revenger_map(mode: RevengerMode) -> RevengerMap {
    match mode {
        RevengerMode::Direct => DIRECT_MAP,
        RevengerMode::Off => OFF_MAP,
        RevengerMode::Breathing => BREATHING_MAP,
        RevengerMode::Swift => SWIFT_MAP,
        RevengerMode::FlowLeft | RevengerMode::FlowRight => FLOW_MAP,
    }
}

fn revenger_report(address: u8, byte: u8, value: u8) -> OutputReport<REVENGER_REPORT_LEN> {
    OutputReport::from_array([0, 0xC4, 0x0F, 0, address, byte, value, 0, 0])
}

fn activate_report(zone: usize, mode: RevengerMode) -> OutputReport<REVENGER_REPORT_LEN> {
    let map = revenger_map(mode);
    revenger_report(map.mode_map[zone], map.mode_byte[zone], mode.value())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevengerInitialization([OutputReport<REVENGER_REPORT_LEN>; 3]);

impl Default for RevengerInitialization {
    fn default() -> Self {
        Self([
            activate_report(0, RevengerMode::Direct),
            activate_report(1, RevengerMode::Direct),
            activate_report(2, RevengerMode::Direct),
        ])
    }
}

impl RevengerInitialization {
    /// Applies the three Direct activations performed by the native constructor.
    ///
    /// # Errors
    /// Returns the first feature-report transport error.
    pub fn apply<W: FeatureWriter<REVENGER_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.0 {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevengerDirectTransaction(Vec<OutputReport<REVENGER_REPORT_LEN>>);

impl RevengerDirectTransaction {
    #[must_use]
    pub fn new(colors: [Rgb8; 3], brightness: u8) -> Self {
        let map = DIRECT_MAP;
        let mut reports = Vec::with_capacity(15);
        for (zone, color) in colors.into_iter().enumerate() {
            for (address, value) in [
                (map.rgb_map[zone], color.r),
                (map.rgb_map[zone] + 1, color.g),
                (map.rgb_map[zone] + 2, color.b),
            ] {
                reports.push(revenger_report(address, map.mode_byte[zone], value));
            }
            reports.push(revenger_report(
                map.brightness_map[zone],
                map.mode_byte[zone],
                brightness,
            ));
        }
        Self(reports)
    }

    /// Applies all zone RGB and brightness feature reports.
    ///
    /// # Errors
    /// Returns the first feature-report transport error.
    pub fn apply<W: FeatureWriter<REVENGER_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.0 {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevengerOffTransaction([OutputReport<REVENGER_REPORT_LEN>; 3]);

impl Default for RevengerOffTransaction {
    fn default() -> Self {
        Self([
            activate_report(0, RevengerMode::Off),
            activate_report(1, RevengerMode::Off),
            activate_report(2, RevengerMode::Off),
        ])
    }
}

impl RevengerOffTransaction {
    /// Activates native Off mode on all three zones.
    ///
    /// # Errors
    /// Returns the first feature-report transport error.
    pub fn apply<W: FeatureWriter<REVENGER_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.0 {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevengerModeTransaction(Vec<OutputReport<REVENGER_REPORT_LEN>>);

impl RevengerModeTransaction {
    /// Builds the native mode activation/data transaction.
    ///
    /// # Errors
    /// Rejects invalid speed or non-effect modes.
    pub fn new(
        mode: RevengerMode,
        colors: [Rgb8; 7],
        brightness: u8,
        speed: u8,
    ) -> Result<Self, &'static str> {
        if matches!(mode, RevengerMode::Direct | RevengerMode::Off) {
            return Err("use Direct/Off transaction");
        }
        if mode == RevengerMode::Swift && speed > 0x2F {
            return Err("Swift speed must be 0..=47");
        }
        if mode != RevengerMode::Swift && speed > 0x0F {
            return Err("effect speed must be 0..=15");
        }
        let mut reports = Vec::new();
        let zones: &[usize] = if matches!(mode, RevengerMode::FlowLeft | RevengerMode::FlowRight) {
            &[0, 2]
        } else {
            &[0, 1, 2]
        };
        if matches!(mode, RevengerMode::FlowLeft | RevengerMode::FlowRight) {
            reports.push(activate_report(0, mode));
            reports.push(activate_report(1, RevengerMode::Off));
            reports.push(activate_report(2, mode));
        } else {
            for zone in zones {
                reports.push(activate_report(*zone, mode));
            }
        }
        let map = revenger_map(mode);
        for zone in zones {
            let zone = *zone;
            let mut offset = map.rgb_map[zone];
            for (index, color) in colors.into_iter().enumerate() {
                let byte = if mode == RevengerMode::Breathing && index >= 3 && zone == 2 {
                    1
                } else {
                    map.rgb_byte[zone]
                };
                reports.push(revenger_report(offset, byte, color.r));
                reports.push(revenger_report(offset + 1, byte, color.g));
                reports.push(revenger_report(offset + 2, byte, color.b));
                offset = offset.wrapping_add(4);
            }
            let adjusted_speed = if mode == RevengerMode::Swift && zone == 0 {
                speed.wrapping_add(1).wrapping_mul(3)
            } else {
                speed
            };
            reports.push(revenger_report(
                map.speed_map[zone],
                map.speed_byte[zone],
                adjusted_speed,
            ));
            offset = map.brightness_map[zone];
            for index in 0..7 {
                let byte = if mode == RevengerMode::Breathing && index >= 4 && zone == 2 {
                    1
                } else {
                    map.brightness_byte[zone]
                };
                reports.push(revenger_report(offset, byte, brightness));
                offset = offset.wrapping_add(4);
            }
            reports.push(OutputReport::from_array([
                0, 0xC4, 0x03, 0x03, 0x03, 0, 0, 0, 0,
            ]));
        }
        Ok(Self(reports))
    }

    /// Sends all feature reports in native order.
    ///
    /// # Errors
    /// Returns the first feature-report transport error.
    pub fn apply<W: FeatureWriter<REVENGER_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.0 {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

fn keyboard_mode(mode: KeyboardMode) -> ModeDescription {
    let effect = !matches!(mode, KeyboardMode::Direct | KeyboardMode::Off);
    ModeDescription {
        name: mode.name().into(),
        value: mode as u32,
        color_mode: match mode {
            KeyboardMode::Direct => ModeColorMode::PerLed,
            KeyboardMode::SpectrumCycle | KeyboardMode::Off => ModeColorMode::None,
            _ => ModeColorMode::ModeSpecific,
        },
        speed: effect.then_some(SpeedRange {
            min: 10,
            max: 1,
            current: 5,
        }),
        brightness: (!matches!(mode, KeyboardMode::Direct | KeyboardMode::Off)).then_some(
            BrightnessRange {
                min: 0,
                max: 100,
                current: 100,
            },
        ),
    }
}

#[must_use]
pub fn keyboard_description() -> ControllerDescription {
    let modes = [
        KeyboardMode::Direct,
        KeyboardMode::Static,
        KeyboardMode::Breathing,
        KeyboardMode::SpectrumCycle,
        KeyboardMode::Reactive,
        KeyboardMode::Wave,
        KeyboardMode::Ripple,
        KeyboardMode::Star,
        KeyboardMode::Scan,
        KeyboardMode::Rhythm,
        KeyboardMode::Rain,
        KeyboardMode::Snake,
        KeyboardMode::Off,
    ];
    ControllerDescription {
        name: "Cougar 700K EVO Gaming Keyboard".into(),
        vendor: "Cougar".into(),
        description: "Cougar Keyboard Device".into(),
        device_type: DeviceType::Keyboard,
        modes: modes.into_iter().map(keyboard_mode).collect(),
        zone_names: vec!["Keyboard".into()],
        led_names: KEYBOARD_LED_NAMES
            .iter()
            .map(|name| (*name).into())
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

const KEYBOARD_LED_NAMES: [&str; KEYBOARD_LED_COUNT] = [
    "Escape",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "Print Screen",
    "Scroll Lock",
    "Pause Break",
    "Media Play/Pause",
    "Media Volume Down",
    "Media Volume Up",
    "Media Mute",
    "Back Tick",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "0",
    "Minus",
    "Equals",
    "Backspace",
    "Insert",
    "Home",
    "Page Up",
    "Numpad Lock",
    "Numpad Divide",
    "Numpad Times",
    "Numpad Minus",
    "Tab",
    "Q",
    "W",
    "E",
    "R",
    "T",
    "Y",
    "U",
    "I",
    "O",
    "P",
    "Left Bracket",
    "Right Bracket",
    "ANSI Backslash",
    "Delete",
    "End",
    "Page Down",
    "Numpad 7",
    "Numpad 8",
    "Numpad 9",
    "Numpad Plus",
    "Caps Lock",
    "A",
    "S",
    "D",
    "F",
    "G",
    "H",
    "J",
    "K",
    "L",
    "Semicolon",
    "Quote",
    "ANSI Enter",
    "Numpad 4",
    "Numpad 5",
    "Numpad 6",
    "Left Shift",
    "Z",
    "X",
    "C",
    "V",
    "B",
    "N",
    "M",
    "Comma",
    "Period",
    "Forward Slash",
    "Right Shift",
    "Up Arrow",
    "Numpad 1",
    "Numpad 2",
    "Numpad 3",
    "Numpad Enter",
    "Left Control",
    "Left Windows",
    "Left Alt",
    "Space",
    "Right Alt",
    "Right Windows",
    "Right Function",
    "Right Control",
    "Left Arrow",
    "Down Arrow",
    "Right Arrow",
    "Numpad 0",
    "Numpad Period",
    "Key: G1",
    "Key: G2",
    "Key: G3",
    "Key: G4",
    "Key: G5",
];

#[must_use]
pub fn revenger_description() -> ControllerDescription {
    ControllerDescription {
        name: "Cougar Revenger ST".into(),
        vendor: "Cougar".into(),
        description: "Cougar Revenger ST Device".into(),
        device_type: DeviceType::Mouse,
        modes: vec![
            ModeDescription {
                name: "Direct".into(),
                value: 1,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: 255,
                    current: 255,
                }),
            },
            ModeDescription {
                name: "Off".into(),
                value: 0,
                color_mode: ModeColorMode::None,
                speed: None,
                brightness: None,
            },
            ModeDescription {
                name: "Breathing".into(),
                value: 2,
                color_mode: ModeColorMode::ModeSpecific,
                speed: Some(SpeedRange {
                    min: 15,
                    max: 0,
                    current: 0,
                }),
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: 255,
                    current: 255,
                }),
            },
            ModeDescription {
                name: "Swift".into(),
                value: 4,
                color_mode: ModeColorMode::ModeSpecific,
                speed: Some(SpeedRange {
                    min: 47,
                    max: 0,
                    current: 0,
                }),
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: 255,
                    current: 255,
                }),
            },
            ModeDescription {
                name: "Flow".into(),
                value: 3,
                color_mode: ModeColorMode::ModeSpecific,
                speed: Some(SpeedRange {
                    min: 15,
                    max: 0,
                    current: 0,
                }),
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: 255,
                    current: 255,
                }),
            },
        ],
        zone_names: vec!["Bottom".into(), "Mouse wheel".into(), "Logo".into()],
        led_names: vec!["LED 1".into(), "LED 2".into(), "LED 3".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;
    use std::sync::Arc;

    fn endpoint(v: u16, p: u16, iface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"cougar-test"[..]),
            v,
            p,
            iface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[derive(Debug, Default)]
    struct Out(Vec<[u8; KEYBOARD_REPORT_LEN]>);
    impl OutputWriter<KEYBOARD_REPORT_LEN> for Out {
        type Error = Infallible;
        fn write_output(
            &mut self,
            r: &OutputReport<KEYBOARD_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.0.push(*r.as_bytes());
            Ok(KEYBOARD_REPORT_LEN)
        }
    }
    #[derive(Debug, Default)]
    struct Feat(Vec<[u8; REVENGER_REPORT_LEN]>);
    impl FeatureWriter<REVENGER_REPORT_LEN> for Feat {
        type Error = Infallible;
        fn send_feature_report(
            &mut self,
            r: &OutputReport<REVENGER_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.0.push(*r.as_bytes());
            Ok(())
        }
    }

    #[test]
    fn exact_matchers_preserve_both_native_detectors() {
        assert_eq!(
            match_device(&endpoint(0x060B, 0x7010, 3, 0xFF00, 1)),
            Some(CougarDevice::Keyboard700kEvo)
        );
        assert_eq!(
            match_device(&endpoint(0x12CF, 0x0412, 0, 1, 2)),
            Some(CougarDevice::RevengerSt)
        );
        assert_eq!(match_device(&endpoint(0x060B, 0x7010, 2, 0xFF00, 1)), None);
        assert_eq!(match_device(&endpoint(0x12CF, 0x0412, 0, 1, 1)), None);
    }

    #[test]
    fn keyboard_direct_preserves_chunk_flags_key_map_and_inherited_tail() {
        let colors: Vec<_> = (0..KEYBOARD_LED_COUNT)
            .map(|i| {
                let v = u8::try_from(i).unwrap();
                Rgb8::new(v, v.wrapping_add(1), v.wrapping_add(2))
            })
            .collect();
        let tx = KeyboardDirectTransaction::new(&colors).unwrap();
        assert_eq!(tx.reports().len(), 9);
        assert_eq!(tx.reports()[0].as_bytes()[8], 1);
        assert_eq!(tx.reports()[1].as_bytes()[8], 2);
        assert_eq!(tx.reports()[8].as_bytes()[8], 3);
        assert_eq!(&tx.reports()[0].as_bytes()[9..13], &[0, 0, 1, 2]);
        assert_eq!(&tx.reports()[8].as_bytes()[9..13], &[151, 112, 113, 114]);
        assert_eq!(
            &tx.reports()[8].as_bytes()[13..17],
            &tx.reports()[7].as_bytes()[13..17]
        );
    }

    #[test]
    fn keyboard_mode_and_save_headers_match_native() {
        let tx = KeyboardModeTransaction::new(
            KeyboardMode::Breathing,
            5,
            100,
            KeyboardDirection::Left,
            Rgb8::new(1, 2, 3),
            false,
        )
        .unwrap();
        assert_eq!(
            &tx.report().as_bytes()[..13],
            &[0, 0x14, 0x2C, 1, 0, 5, 100, 0, 4, 0, 1, 2, 3]
        );
        let save = KeyboardSaveTransaction::new(
            KeyboardMode::Static,
            0,
            100,
            KeyboardDirection::Left,
            Rgb8::new(1, 2, 3),
            false,
        )
        .unwrap();
        let mut out = Out::default();
        save.apply(&mut out).unwrap();
        assert_eq!(&out.0[0][..3], &[0, 0x12, 2]);
        assert_eq!(&out.0[1][..7], &[0, 0x14, 0, 0, 0, 1, 0]);
        assert_eq!(&out.0[3][..3], &[0, 0x12, 3]);
    }

    #[test]
    fn keyboard_wave_uses_native_integer_hsv_dimming() {
        let tx = KeyboardModeTransaction::new(
            KeyboardMode::Wave,
            5,
            100,
            KeyboardDirection::Left,
            Rgb8::new(255, 128, 0),
            false,
        )
        .unwrap();
        let report = tx.report().as_bytes();
        assert_eq!(&report[12..15], &[255, 128, 0]);
        assert_eq!(&report[16..19], &[127, 63, 0]);
        assert_eq!(&report[20..23], &[31, 15, 0]);
        assert_eq!(&report[24..27], &[127, 63, 0]);
        assert_eq!(&report[28..31], &[255, 128, 0]);
    }

    #[test]
    fn revenger_constructor_direct_and_direct_color_reports_match_native() {
        let mut io = Feat::default();
        RevengerInitialization::default().apply(&mut io).unwrap();
        assert_eq!(io.0[0], [0, 0xC4, 0x0F, 0, 0x77, 1, 1, 0, 0]);
        assert_eq!(io.0[1], [0, 0xC4, 0x0F, 0, 0x55, 0, 1, 0, 0]);
        let tx = RevengerDirectTransaction::new([Rgb8::new(1, 2, 3); 3], 0xAA);
        tx.apply(&mut io).unwrap();
        assert_eq!(io.0[3], [0, 0xC4, 0x0F, 0, 0x79, 1, 1, 0, 0]);
        assert_eq!(io.0[6], [0, 0xC4, 0x0F, 0, 0x78, 1, 0xAA, 0, 0]);
    }

    #[test]
    fn revenger_swift_hack_and_flow_middle_off_are_preserved() {
        let colors = [Rgb8::new(1, 2, 3); 7];
        let swift = RevengerModeTransaction::new(RevengerMode::Swift, colors, 0xCC, 0).unwrap();
        assert!(
            swift
                .0
                .iter()
                .any(|r| r.as_bytes()[4] == 0xAD && r.as_bytes()[6] == 3)
        );
        let flow = RevengerModeTransaction::new(RevengerMode::FlowLeft, colors, 0xCC, 1).unwrap();
        assert_eq!(flow.0[1].as_bytes()[4], 0x55);
        assert_eq!(flow.0[1].as_bytes()[6], 0);
    }

    #[test]
    fn metadata_preserves_mode_and_zone_counts() {
        let kb = keyboard_description();
        assert_eq!(kb.modes.len(), 13);
        assert_eq!(kb.led_names.len(), 113);
        assert_eq!(kb.led_names[16], "Media Play/Pause");
        assert_eq!(kb.led_names[108], "Key: G1");
        let mouse = revenger_description();
        assert_eq!(mouse.modes.len(), 5);
        assert_eq!(mouse.zone_names, ["Bottom", "Mouse wheel", "Logo"]);
    }
}
