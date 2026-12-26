//! Dell G Series LED Controller (`OpenRGB` `AlienwareController`).
//!
//! HID feature reports are 33 payload bytes plus a leading HIDAPI report-id
//! byte (`0x00`). Lighting updates play through the unsaved keyboard animation
//! slot (`0xFFFF`) with `FINISH_PLAY`. `FINISH_SAVE` and `ERASE_FLASH` (`0xFF`)
//! persist on the device. The crate serializes those packets and does not send
//! them unless a caller does.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    FeatureReader, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, send_feature,
};

pub const VID: u16 = 0x187C;
pub const G_SERIES_PID1: u16 = 0x0550;
pub const G_SERIES_PID2: u16 = 0x0551;

/// Native `ALIENWARE_REPORT_SIZE`.
pub const REPORT_SIZE: usize = 33;
/// Native `HIDAPI_ALIENWARE_REPORT_SIZE` (`REPORT_SIZE + 1`).
pub const HIDAPI_REPORT_SIZE: usize = REPORT_SIZE + 1;

pub const DETECTOR_NAME: &str = "Dell G Series LED Controller";
pub const VENDOR: &str = "Alienware";
pub const DEVICE_DESCRIPTION: &str = "Alienware USB Device";

pub const COMMAND_REPORT: u8 = 0x20;
pub const COMMAND_USER_ANIM: u8 = 0x21;
pub const COMMAND_POWER_ANIM: u8 = 0x22;
pub const COMMAND_SELECT_ZONES: u8 = 0x23;
pub const COMMAND_ADD_ACTION: u8 = 0x24;
pub const COMMAND_UNKNOWN1: u8 = 0x25;
pub const COMMAND_DIM: u8 = 0x26;
pub const COMMAND_SET_COLOR: u8 = 0x27;
pub const COMMAND_RESET: u8 = 0x28;
/// Persistent and destructive. Serialize only. The app must not send this
/// without `--confirm-persistent-write`.
pub const COMMAND_ERASE_FLASH: u8 = 0xFF;

pub const REPORT_FIRMWARE: u8 = 0x00;
pub const REPORT_STATUS: u8 = 0x01;
pub const REPORT_CONFIG: u8 = 0x02;
pub const REPORT_ANIMATION: u8 = 0x03;
pub const REPORT_UNKNOWN1: u8 = 0x04;
pub const REPORT_UNKNOWN2: u8 = 0x05;
pub const REPORT_UNKNOWN3: u8 = 0x06;
pub const REPORT_UNKNOWN4: u8 = 0x07;

pub const USER_ANIM_NEW: u16 = 0x0001;
pub const USER_ANIM_FINISH_SAVE: u16 = 0x0002;
pub const USER_ANIM_FINISH_PLAY: u16 = 0x0003;
pub const USER_ANIM_REMOVE: u16 = 0x0004;
pub const USER_ANIM_PLAY: u16 = 0x0005;
pub const USER_ANIM_DEFAULT: u16 = 0x0006;
pub const USER_ANIM_STARTUP: u16 = 0x0007;

pub const ANIM_DEFAULT_STARTUP: u16 = 0x0008;
pub const ANIM_DEFAULT: u16 = 0x0061;
/// Non-saved animation slot used by `UpdateMode`.
pub const ANIM_KEYBOARD: u16 = 0xFFFF;

pub const TEMPO_MIN: u16 = 0x0064;
pub const TEMPO_MAX: u16 = 0x00FA;
pub const TEMPO_SPECTRUM: u16 = 0x000F;

pub const DURATION_LONG: u16 = 0x09C4;
pub const DURATION_MED: u16 = 0x05DC;
pub const DURATION_SHORT: u16 = 0x01F3;
pub const DURATION_SPECTRUM: u16 = 0x01AC;
pub const PERIOD_DEFAULT: u16 = 0x07D0;

pub const MAX_ACTIONS_PER_REPORT: usize = 3;
pub const MAX_SELECT_ZONES: usize = HIDAPI_REPORT_SIZE - 6;
pub const MAX_DIM_ZONES: usize = HIDAPI_REPORT_SIZE - 6;
pub const MAX_DIRECT_ZONES: usize = HIDAPI_REPORT_SIZE - 8;
pub const RAINBOW_STEPS: usize = 7;
pub const RAINBOW_PHASES: usize = 4;

pub const COMMAND_DELAY: Duration = Duration::from_millis(60);
pub const ANIM_FINISH_DELAY: Duration = Duration::from_secs(1);

const PACKET_TYPE: u8 = 0x03;
const SELECT_ZONES_LOOP: u8 = 1;
const UNKNOWN_ZONE_NAME: &str = "Unknown";

pub const MATCH_PID1: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VID,
    product_id: G_SERIES_PID1,
    interface_number: None,
    usage_page: None,
    usage: None,
};

pub const MATCH_PID2: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VID,
    product_id: G_SERIES_PID2,
    interface_number: None,
    usage_page: None,
    usage: None,
};

pub const MATCHES: [HidDeviceMatch; 2] = [MATCH_PID1, MATCH_PID2];

/// Native `rainbow_colors` stored as `OpenRGB` `RGBColor` (`0x00BBGGRR`).
const NATIVE_RAINBOW: [[u32; RAINBOW_STEPS]; RAINBOW_PHASES] = [
    [
        0x00FF_0000,
        0x00FF_A500,
        0x00FF_FF00,
        0x0000_8000,
        0x0000_BFFF,
        0x0000_00FF,
        0x0080_0080,
    ],
    [
        0x0080_0080,
        0x00FF_0000,
        0x00FF_A500,
        0x00FF_FF00,
        0x0000_8000,
        0x0000_BFFF,
        0x0000_00FF,
    ],
    [
        0x0000_00FF,
        0x0080_0080,
        0x00FF_0000,
        0x00FF_A500,
        0x00FF_FF00,
        0x0000_8000,
        0x0000_BFFF,
    ],
    [
        0x0000_BFFF,
        0x0000_00FF,
        0x0080_0080,
        0x00FF_0000,
        0x00FF_A500,
        0x00FF_FF00,
        0x0000_8000,
    ],
];

const FOUR_ZONE_NAMES: [&str; 4] = ["Left", "Middle", "Right", "Numpad"];
const G7_ZONE_NAMES: [&str; 16] = [
    "Left",
    "Center Left",
    "Center Right",
    "Right",
    "Light Bar 1",
    "Light Bar 2",
    "Light Bar 3",
    "Light Bar 4",
    "Light Bar 5",
    "Light Bar 6",
    "Light Bar 7",
    "Light Bar 8",
    "Light Bar 9",
    "Light Bar 10",
    "Light Bar 11",
    "Light Bar 12",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlatformId(pub u16);

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Color = 0x00,
    Pulse = 0x01,
    Morph = 0x02,
    Spectrum = 0x03,
    Rainbow = 0x04,
    Breathing = 0x05,
}

impl Mode {
    #[must_use]
    pub const fn from_value(value: u8) -> Option<Self> {
        match value {
            0x00 => Some(Self::Color),
            0x01 => Some(Self::Pulse),
            0x02 => Some(Self::Morph),
            0x03 => Some(Self::Spectrum),
            0x04 => Some(Self::Rainbow),
            0x05 => Some(Self::Breathing),
            _ => None,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Color => "Static",
            Self::Pulse => "Flashing",
            Self::Morph => "Morph",
            Self::Spectrum => "Spectrum Cycle",
            Self::Rainbow => "Rainbow Wave",
            Self::Breathing => "Breathing",
        }
    }

    #[must_use]
    pub const fn color_mode(self) -> ModeColorMode {
        match self {
            Self::Color | Self::Pulse | Self::Breathing => ModeColorMode::PerLed,
            Self::Morph => ModeColorMode::ModeSpecific,
            Self::Spectrum | Self::Rainbow => ModeColorMode::None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ZoneState {
    pub color: [Rgb8; 2],
    pub mode: Mode,
    pub period: u16,
    pub tempo: u16,
    pub dim: u8,
}

impl Default for ZoneState {
    fn default() -> Self {
        Self {
            color: [Rgb8::BLACK, Rgb8::BLACK],
            mode: Mode::Color,
            period: PERIOD_DEFAULT,
            tempo: TEMPO_MAX,
            dim: 0,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Identity {
    pub platform_id: PlatformId,
    pub zone_count: u8,
    pub firmware: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ControllerState {
    zones: Vec<ZoneState>,
    dirty: bool,
    dirty_dim: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceMode {
    pub mode: Mode,
    pub speed: u16,
    pub brightness: u8,
    pub colors: Vec<Rgb8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Action {
    pub mode: u8,
    pub duration: u16,
    pub tempo: u16,
    pub color: Rgb8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportError {
    Mode(u8),
    ZoneIndex { zone: usize, count: usize },
    ColorCount { expected: usize, actual: usize },
    ActionCount { actual: usize },
    ZoneList { count: usize, max: usize },
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mode(mode) => write!(f, "unknown Alienware mode {mode:#04x}"),
            Self::ZoneIndex { zone, count } => {
                write!(f, "Alienware zone {zone} is outside 0..{count}")
            }
            Self::ColorCount { expected, actual } => {
                write!(f, "expected {expected} Alienware colors, got {actual}")
            }
            Self::ActionCount { actual } => write!(
                f,
                "Alienware ADD_ACTION accepts at most {MAX_ACTIONS_PER_REPORT} actions, got {actual}"
            ),
            Self::ZoneList { count, max } => {
                write!(f, "Alienware zone list length {count} exceeds {max}")
            }
        }
    }
}

impl std::error::Error for ReportError {}

#[derive(Debug)]
pub enum ApplyError<E> {
    Report(ReportError),
    Transport(E),
    Rejected { command: u8 },
}

impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Report(error) => write!(f, "{error}"),
            Self::Transport(error) => write!(f, "Alienware feature report failed: {error}"),
            Self::Rejected { command } => {
                write!(f, "Alienware command {command:#04x} was rejected")
            }
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Report(error) => Some(error),
            Self::Transport(error) => Some(error),
            Self::Rejected { .. } => None,
        }
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCHES.iter().any(|matcher| matcher.matches(endpoint))
}

#[must_use]
pub fn hid_location(path: &str) -> String {
    format!("HID: {path}")
}

/// `OpenRGB` `RGBGetRValue` / `G` / `B` on a `0x00BBGGRR` integer.
#[must_use]
pub const fn from_openrgb_color(color: u32) -> Rgb8 {
    Rgb8::new(
        (color & 0xFF) as u8,
        ((color >> 8) & 0xFF) as u8,
        ((color >> 16) & 0xFF) as u8,
    )
}

/// Sort key matching native `std::map<RGBColor, ...>`.
#[must_use]
pub const fn openrgb_color(color: Rgb8) -> u32 {
    (color.r as u32) | ((color.g as u32) << 8) | ((color.b as u32) << 16)
}

#[must_use]
pub fn rainbow_colors(phase: usize) -> [Rgb8; RAINBOW_STEPS] {
    NATIVE_RAINBOW[phase % RAINBOW_PHASES].map(from_openrgb_color)
}

#[must_use]
pub fn delay_after(report: &OutputReport<HIDAPI_REPORT_SIZE>) -> Duration {
    let bytes = report.as_bytes();
    // Native compares `usb_buf[3]` (subcommand high byte) with FINISH_PLAY/SAVE.
    // Those values are 0x0002/0x0003, so the 1s branch is not taken for the
    // packets `UpdateMode` actually sends.
    if bytes[2] == COMMAND_USER_ANIM && matches!(bytes[3], 0x02 | 0x03) {
        ANIM_FINISH_DELAY
    } else {
        COMMAND_DELAY
    }
}

#[must_use]
pub fn quirk_zone_count(platform: PlatformId) -> Option<u8> {
    match platform.0 {
        0x0C01 | 0x0E03 | 0x0E0A => Some(4),
        0x0A01 => Some(16),
        _ => None,
    }
}

#[must_use]
pub fn zone_count_from_config(platform: PlatformId, reported: u8) -> u8 {
    quirk_zone_count(platform).unwrap_or(reported)
}

#[must_use]
pub fn named_zones(platform: PlatformId) -> Option<&'static [&'static str]> {
    match platform.0 {
        0x0C01 | 0x0E03 | 0x0E0A => Some(&FOUR_ZONE_NAMES),
        0x0A01 => Some(&G7_ZONE_NAMES),
        _ => None,
    }
}

#[must_use]
pub fn zone_names(platform: PlatformId, zone_count: u8) -> Vec<String> {
    let count = usize::from(zone_count);
    let mut names = named_zones(platform).map_or_else(
        || Vec::with_capacity(count),
        |names| {
            names
                .iter()
                .take(count)
                .map(|name| (*name).to_string())
                .collect()
        },
    );
    names.resize(count, UNKNOWN_ZONE_NAME.to_string());
    names
}

#[must_use]
pub fn platform_id_from_report(report: &[u8; HIDAPI_REPORT_SIZE]) -> PlatformId {
    PlatformId(u16::from_be_bytes([report[4], report[5]]))
}

#[must_use]
pub fn reported_zone_count(report: &[u8; HIDAPI_REPORT_SIZE]) -> u8 {
    report[6]
}

#[must_use]
pub fn firmware_version_from_report(report: &[u8; HIDAPI_REPORT_SIZE]) -> String {
    format!("{}.{}.{}", report[4], report[5], report[6])
}

#[must_use]
pub fn status_payload(report: &[u8; HIDAPI_REPORT_SIZE]) -> [u8; REPORT_SIZE] {
    let mut payload = [0u8; REPORT_SIZE];
    payload.copy_from_slice(&report[1..]);
    payload
}

#[must_use]
pub fn parse_config(report: &[u8; HIDAPI_REPORT_SIZE]) -> (PlatformId, u8) {
    let platform = platform_id_from_report(report);
    (
        platform,
        zone_count_from_config(platform, reported_zone_count(report)),
    )
}

#[must_use]
pub fn command_accepted(
    sent: &[u8; HIDAPI_REPORT_SIZE],
    received: &[u8; HIDAPI_REPORT_SIZE],
) -> bool {
    received[1] == PACKET_TYPE && sent != received
}

#[must_use]
pub fn reset_accepted(received: &[u8; HIDAPI_REPORT_SIZE]) -> bool {
    received[1] == PACKET_TYPE
}

#[must_use]
pub fn user_animation_accepted(subcommand: u16, received: &[u8; HIDAPI_REPORT_SIZE]) -> bool {
    if received[1] == 0 {
        return false;
    }
    match subcommand {
        USER_ANIM_FINISH_SAVE | USER_ANIM_PLAY => received[7] == 0,
        USER_ANIM_FINISH_PLAY => received[5] == 0,
        _ => true,
    }
}

#[must_use]
pub fn report_command(subcommand: u8) -> OutputReport<HIDAPI_REPORT_SIZE> {
    let mut bytes = blank();
    bytes[2] = COMMAND_REPORT;
    bytes[3] = subcommand;
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn user_animation_report(
    subcommand: u16,
    animation: u16,
    duration: u16,
) -> OutputReport<HIDAPI_REPORT_SIZE> {
    let mut bytes = blank();
    bytes[2] = COMMAND_USER_ANIM;
    write_be_u16(&mut bytes, 3, subcommand);
    write_be_u16(&mut bytes, 5, animation);
    write_be_u16(&mut bytes, 7, duration);
    OutputReport::from_array(bytes)
}

/// Persistent save of a user animation. Lighting updates use [`USER_ANIM_FINISH_PLAY`].
#[must_use]
pub fn user_animation_finish_save_report(
    animation: u16,
    duration: u16,
) -> OutputReport<HIDAPI_REPORT_SIZE> {
    user_animation_report(USER_ANIM_FINISH_SAVE, animation, duration)
}

/// HIDAPI feature report for `ALIENWARE_COMMAND_ERASE_FLASH`.
///
/// Persistent and destructive. The crate only serializes the packet. An app
/// must not send it without `--confirm-persistent-write`.
#[must_use]
pub fn erase_flash_report() -> OutputReport<HIDAPI_REPORT_SIZE> {
    let mut bytes = blank();
    bytes[2] = COMMAND_ERASE_FLASH;
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn reset_report() -> OutputReport<HIDAPI_REPORT_SIZE> {
    let mut bytes = blank();
    bytes[2] = COMMAND_RESET;
    OutputReport::from_array(bytes)
}

/// # Errors
///
/// Returns [`ReportError::ZoneList`] when `zones` is empty or longer than
/// [`MAX_SELECT_ZONES`].
pub fn select_zones_report(zones: &[u8]) -> Result<OutputReport<HIDAPI_REPORT_SIZE>, ReportError> {
    if zones.is_empty() || zones.len() > MAX_SELECT_ZONES {
        return Err(ReportError::ZoneList {
            count: zones.len(),
            max: MAX_SELECT_ZONES,
        });
    }
    let mut bytes = blank();
    bytes[2] = COMMAND_SELECT_ZONES;
    bytes[3] = SELECT_ZONES_LOOP;
    write_zone_ids(&mut bytes, 4, 6, zones);
    Ok(OutputReport::from_array(bytes))
}

/// # Errors
///
/// Returns [`ReportError::ZoneList`] when `zones` is longer than [`MAX_DIM_ZONES`].
/// An empty list produces `Ok(None)` and matches native `Dim` skipping the write.
pub fn dim_report(
    percent: u8,
    zones: &[u8],
) -> Result<Option<OutputReport<HIDAPI_REPORT_SIZE>>, ReportError> {
    if zones.is_empty() {
        return Ok(None);
    }
    if zones.len() > MAX_DIM_ZONES {
        return Err(ReportError::ZoneList {
            count: zones.len(),
            max: MAX_DIM_ZONES,
        });
    }
    let mut bytes = blank();
    bytes[2] = COMMAND_DIM;
    bytes[3] = percent;
    write_zone_ids(&mut bytes, 4, 6, zones);
    Ok(Some(OutputReport::from_array(bytes)))
}

/// # Errors
///
/// Returns [`ReportError::ZoneList`] when `zones` is longer than [`MAX_DIRECT_ZONES`].
/// An empty list produces `Ok(None)`.
pub fn set_color_direct_report(
    color: Rgb8,
    zones: &[u8],
) -> Result<Option<OutputReport<HIDAPI_REPORT_SIZE>>, ReportError> {
    if zones.is_empty() {
        return Ok(None);
    }
    if zones.len() > MAX_DIRECT_ZONES {
        return Err(ReportError::ZoneList {
            count: zones.len(),
            max: MAX_DIRECT_ZONES,
        });
    }
    let mut bytes = blank();
    bytes[2] = COMMAND_SET_COLOR;
    bytes[3] = color.r;
    bytes[4] = color.g;
    bytes[5] = color.b;
    write_zone_ids(&mut bytes, 6, 8, zones);
    Ok(Some(OutputReport::from_array(bytes)))
}

/// # Errors
///
/// Returns [`ReportError::ActionCount`] when `actions` is empty or longer than
/// [`MAX_ACTIONS_PER_REPORT`].
pub fn add_action_report(
    actions: &[Action],
) -> Result<OutputReport<HIDAPI_REPORT_SIZE>, ReportError> {
    if actions.is_empty() || actions.len() > MAX_ACTIONS_PER_REPORT {
        return Err(ReportError::ActionCount {
            actual: actions.len(),
        });
    }
    let mut bytes = blank();
    bytes[2] = COMMAND_ADD_ACTION;
    for (index, action) in actions.iter().enumerate() {
        let offset = 3 + (8 * index);
        bytes[offset] = action.mode;
        write_be_u16(&mut bytes, offset + 1, action.duration);
        write_be_u16(&mut bytes, offset + 3, action.tempo);
        bytes[offset + 5] = action.color.r;
        bytes[offset + 6] = action.color.g;
        bytes[offset + 7] = action.color.b;
    }
    Ok(OutputReport::from_array(bytes))
}

/// # Errors
///
/// Returns [`ReportError::ActionCount`] when any chunk is rejected.
pub fn multi_action_reports(
    actions: &[Action],
) -> Result<Vec<OutputReport<HIDAPI_REPORT_SIZE>>, ReportError> {
    let mut reports = Vec::new();
    for chunk in actions.chunks(MAX_ACTIONS_PER_REPORT) {
        reports.push(add_action_report(chunk)?);
    }
    Ok(reports)
}

#[must_use]
pub fn description(identity: &Identity) -> ControllerDescription {
    let names = zone_names(identity.platform_id, identity.zone_count);
    let leds = names.iter().map(|name| format!("{name} LED")).collect();
    let brightness = inverted_brightness();
    let effect_speed = SpeedRange {
        min: u32::from(TEMPO_MIN),
        max: u32::from(TEMPO_MAX),
        current: u32::from(TEMPO_MIN),
    };
    let spectrum_speed = SpeedRange {
        min: u32::from(TEMPO_SPECTRUM),
        max: u32::from(TEMPO_MAX),
        current: u32::from(TEMPO_SPECTRUM),
    };
    ControllerDescription {
        name: DETECTOR_NAME.into(),
        vendor: VENDOR.into(),
        description: DEVICE_DESCRIPTION.into(),
        device_type: DeviceType::Keyboard,
        modes: vec![
            ModeDescription {
                name: Mode::Color.name().into(),
                value: u32::from(Mode::Color as u8),
                color_mode: Mode::Color.color_mode(),
                speed: None,
                brightness: Some(brightness),
            },
            ModeDescription {
                name: Mode::Pulse.name().into(),
                value: u32::from(Mode::Pulse as u8),
                color_mode: Mode::Pulse.color_mode(),
                speed: Some(effect_speed),
                brightness: Some(brightness),
            },
            ModeDescription {
                name: Mode::Morph.name().into(),
                value: u32::from(Mode::Morph as u8),
                color_mode: Mode::Morph.color_mode(),
                speed: Some(effect_speed),
                brightness: Some(brightness),
            },
            ModeDescription {
                name: Mode::Spectrum.name().into(),
                value: u32::from(Mode::Spectrum as u8),
                color_mode: Mode::Spectrum.color_mode(),
                speed: Some(spectrum_speed),
                brightness: Some(brightness),
            },
            ModeDescription {
                name: Mode::Rainbow.name().into(),
                value: u32::from(Mode::Rainbow as u8),
                color_mode: Mode::Rainbow.color_mode(),
                speed: Some(spectrum_speed),
                brightness: Some(brightness),
            },
            ModeDescription {
                name: Mode::Breathing.name().into(),
                value: u32::from(Mode::Breathing as u8),
                color_mode: Mode::Breathing.color_mode(),
                speed: Some(effect_speed),
                brightness: Some(brightness),
            },
        ],
        zone_names: names,
        led_names: leds,
        capabilities: ControllerCapabilities::PER_LED_COLOR
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

impl ControllerState {
    #[must_use]
    pub fn new(zone_count: u8) -> Self {
        Self {
            zones: vec![ZoneState::default(); usize::from(zone_count)],
            dirty: true,
            dirty_dim: true,
        }
    }

    #[must_use]
    pub fn from_identity(identity: &Identity) -> Self {
        Self::new(identity.zone_count)
    }

    #[must_use]
    pub fn zones(&self) -> &[ZoneState] {
        &self.zones
    }

    #[must_use]
    pub const fn is_dirty(&self) -> bool {
        self.dirty
    }

    #[must_use]
    pub const fn is_dim_dirty(&self) -> bool {
        self.dirty_dim
    }

    /// # Errors
    ///
    /// Returns [`ReportError::ZoneIndex`] when `zone` is out of range.
    pub fn set_mode(&mut self, zone: u8, mode: Mode) -> Result<(), ReportError> {
        let slot = self.zone_mut(zone)?;
        if slot.mode != mode {
            slot.mode = mode;
            self.dirty = true;
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Returns [`ReportError::ZoneIndex`] when `zone` is out of range.
    pub fn set_color(&mut self, zone: u8, color: Rgb8) -> Result<(), ReportError> {
        let second = self.zone(zone)?.color[1];
        self.set_color_pair(zone, color, second)
    }

    /// # Errors
    ///
    /// Returns [`ReportError::ZoneIndex`] when `zone` is out of range.
    pub fn set_color_pair(
        &mut self,
        zone: u8,
        color1: Rgb8,
        color2: Rgb8,
    ) -> Result<(), ReportError> {
        let slot = self.zone_mut(zone)?;
        if slot.color[0] == color1 && slot.color[1] == color2 {
            return Ok(());
        }
        slot.color[0] = color1;
        slot.color[1] = color2;
        self.dirty = true;
        Ok(())
    }

    /// # Errors
    ///
    /// Returns [`ReportError::ZoneIndex`] when `zone` is out of range.
    pub fn set_period(&mut self, zone: u8, period: u16) -> Result<(), ReportError> {
        let slot = self.zone_mut(zone)?;
        if slot.period != period {
            slot.period = period;
            self.dirty = true;
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Returns [`ReportError::ZoneIndex`] when `zone` is out of range.
    pub fn set_tempo(&mut self, zone: u8, tempo: u16) -> Result<(), ReportError> {
        let slot = self.zone_mut(zone)?;
        if slot.tempo != tempo {
            slot.tempo = tempo;
            self.dirty = true;
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Returns [`ReportError::ZoneIndex`] when `zone` is out of range.
    pub fn set_dim(&mut self, zone: u8, dim: u8) -> Result<(), ReportError> {
        let slot = self.zone_mut(zone)?;
        if slot.dim != dim {
            slot.dim = dim;
            self.dirty_dim = true;
        }
        Ok(())
    }

    /// Copies `RGBController_Alienware::DeviceUpdateMode` per-zone `Set*` calls.
    ///
    /// # Errors
    ///
    /// Returns [`ReportError::ColorCount`] when the color vector does not match
    /// the mode, or [`ReportError::ZoneIndex`] if a zone index cannot be encoded.
    pub fn apply_device_mode(&mut self, update: &DeviceMode) -> Result<(), ReportError> {
        let count = self.zones.len();
        match update.mode {
            Mode::Color | Mode::Pulse | Mode::Breathing => {
                require_colors(count, &update.colors)?;
            }
            Mode::Morph => require_colors(count.saturating_mul(2), &update.colors)?,
            Mode::Spectrum | Mode::Rainbow => {}
        }
        for zone_idx in 0..count {
            let zone = u8::try_from(zone_idx).map_err(|_| ReportError::ZoneIndex {
                zone: zone_idx,
                count,
            })?;
            self.set_mode(zone, update.mode)?;
            match update.mode {
                Mode::Color => {
                    self.set_period(zone, PERIOD_DEFAULT)?;
                    self.set_color(zone, update.colors[zone_idx])?;
                    self.set_tempo(zone, TEMPO_MAX)?;
                    self.set_dim(zone, update.brightness)?;
                }
                Mode::Pulse => {
                    self.set_period(zone, PERIOD_DEFAULT)?;
                    self.set_color(zone, update.colors[zone_idx])?;
                    self.set_tempo(zone, update.speed)?;
                    self.set_dim(zone, update.brightness)?;
                }
                Mode::Morph => {
                    self.set_period(zone, PERIOD_DEFAULT)?;
                    self.set_color_pair(
                        zone,
                        update.colors[zone_idx * 2],
                        update.colors[zone_idx * 2 + 1],
                    )?;
                    self.set_tempo(zone, update.speed)?;
                    self.set_dim(zone, update.brightness)?;
                }
                Mode::Spectrum | Mode::Rainbow => {
                    self.set_period(zone, DURATION_SPECTRUM)?;
                    self.set_tempo(zone, update.speed)?;
                    self.set_dim(zone, update.brightness)?;
                }
                Mode::Breathing => {
                    self.set_period(zone, PERIOD_DEFAULT)?;
                    self.set_color_pair(zone, update.colors[zone_idx], Rgb8::BLACK)?;
                    self.set_tempo(zone, update.speed)?;
                    self.set_dim(zone, update.brightness)?;
                }
            }
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Returns [`ReportError`] when a zone list or action chunk cannot be packed.
    pub fn mode_reports(
        &self,
    ) -> Result<Option<Vec<OutputReport<HIDAPI_REPORT_SIZE>>>, ReportError> {
        if !self.dirty {
            return Ok(None);
        }
        let mut reports = vec![user_animation_report(USER_ANIM_NEW, ANIM_KEYBOARD, 0)];
        for (zone_idx, zone) in self.zones.iter().enumerate() {
            let index = u8::try_from(zone_idx).map_err(|_| ReportError::ZoneIndex {
                zone: zone_idx,
                count: self.zones.len(),
            })?;
            reports.push(select_zones_report(&[index])?);
            reports.extend(multi_action_reports(&zone_actions(zone_idx, *zone))?);
        }
        reports.push(user_animation_report(
            USER_ANIM_FINISH_PLAY,
            ANIM_KEYBOARD,
            0,
        ));
        Ok(Some(reports))
    }

    /// # Errors
    ///
    /// Returns [`ReportError::ZoneList`] when a dim group cannot be packed.
    pub fn dim_reports(
        &self,
    ) -> Result<Option<Vec<OutputReport<HIDAPI_REPORT_SIZE>>>, ReportError> {
        if !self.dirty_dim {
            return Ok(None);
        }
        Ok(Some(dim_groups(&self.zones)?))
    }

    /// # Errors
    ///
    /// Returns [`ReportError::ZoneList`] when a color group cannot be packed.
    pub fn direct_reports(&self) -> Result<Vec<OutputReport<HIDAPI_REPORT_SIZE>>, ReportError> {
        direct_groups(&self.zones)
    }

    fn zone(&self, zone: u8) -> Result<&ZoneState, ReportError> {
        self.zones
            .get(usize::from(zone))
            .ok_or(ReportError::ZoneIndex {
                zone: usize::from(zone),
                count: self.zones.len(),
            })
    }

    fn zone_mut(&mut self, zone: u8) -> Result<&mut ZoneState, ReportError> {
        let count = self.zones.len();
        self.zones
            .get_mut(usize::from(zone))
            .ok_or(ReportError::ZoneIndex {
                zone: usize::from(zone),
                count,
            })
    }
}

/// Reads config then firmware, matching the native constructor GETs.
///
/// # Errors
///
/// Returns [`ApplyError::Transport`] when a feature write fails.
pub fn read_identity<T, E>(io: &mut T) -> Result<Identity, ApplyError<E>>
where
    T: FeatureWriter<HIDAPI_REPORT_SIZE, Error = E> + FeatureReader<HIDAPI_REPORT_SIZE, Error = E>,
{
    let config = transact(io, &report_command(REPORT_CONFIG))?;
    let (platform_id, zone_count) = parse_config(&config);
    let firmware = transact(io, &report_command(REPORT_FIRMWARE))?;
    Ok(Identity {
        platform_id,
        zone_count,
        firmware: firmware_version_from_report(&firmware),
    })
}

/// Sends a report-type GET and returns the 33-byte status payload.
///
/// # Errors
///
/// Returns [`ApplyError::Transport`] when the feature write fails.
pub fn get_status<T, E>(io: &mut T, subcommand: u8) -> Result<[u8; REPORT_SIZE], ApplyError<E>>
where
    T: FeatureWriter<HIDAPI_REPORT_SIZE, Error = E> + FeatureReader<HIDAPI_REPORT_SIZE, Error = E>,
{
    Ok(status_payload(&transact(io, &report_command(subcommand))?))
}

/// `UpdateMode` then `UpdateDim`. A mode NAK leaves dim to run, matching native.
///
/// # Errors
///
/// Returns the first transport, packing, or NAK error.
pub fn update_controller<T, E>(io: &mut T, state: &mut ControllerState) -> Result<(), ApplyError<E>>
where
    T: FeatureWriter<HIDAPI_REPORT_SIZE, Error = E> + FeatureReader<HIDAPI_REPORT_SIZE, Error = E>,
{
    update_mode(io, state)?;
    update_dim(io, state)
}

/// # Errors
///
/// Returns packing, transport, or NAK errors. Dirty stays set on failure.
pub fn update_mode<T, E>(io: &mut T, state: &mut ControllerState) -> Result<(), ApplyError<E>>
where
    T: FeatureWriter<HIDAPI_REPORT_SIZE, Error = E> + FeatureReader<HIDAPI_REPORT_SIZE, Error = E>,
{
    let Some(reports) = state.mode_reports().map_err(ApplyError::Report)? else {
        return Ok(());
    };
    for report in &reports {
        let received = transact(io, report)?;
        let accepted = if report.as_bytes()[2] == COMMAND_USER_ANIM {
            let subcommand = u16::from_be_bytes([report.as_bytes()[3], report.as_bytes()[4]]);
            user_animation_accepted(subcommand, &received)
        } else {
            command_accepted(report.as_bytes(), &received)
        };
        if !accepted {
            return Err(ApplyError::Rejected {
                command: report.as_bytes()[2],
            });
        }
    }
    state.dirty = false;
    Ok(())
}

/// # Errors
///
/// Returns packing, transport, or NAK errors. `dirty_dim` stays set on failure.
pub fn update_dim<T, E>(io: &mut T, state: &mut ControllerState) -> Result<(), ApplyError<E>>
where
    T: FeatureWriter<HIDAPI_REPORT_SIZE, Error = E> + FeatureReader<HIDAPI_REPORT_SIZE, Error = E>,
{
    let Some(reports) = state.dim_reports().map_err(ApplyError::Report)? else {
        return Ok(());
    };
    for report in &reports {
        let received = transact(io, report)?;
        if !command_accepted(report.as_bytes(), &received) {
            return Err(ApplyError::Rejected {
                command: COMMAND_DIM,
            });
        }
    }
    state.dirty_dim = false;
    Ok(())
}

/// Native `UpdateDirect`. Not used by the RGB controller (`@direct :x:`).
///
/// # Errors
///
/// Returns packing, transport, or NAK errors.
pub fn update_direct<T, E>(io: &mut T, state: &ControllerState) -> Result<(), ApplyError<E>>
where
    T: FeatureWriter<HIDAPI_REPORT_SIZE, Error = E> + FeatureReader<HIDAPI_REPORT_SIZE, Error = E>,
{
    for report in state.direct_reports().map_err(ApplyError::Report)? {
        let received = transact(io, &report)?;
        if !command_accepted(report.as_bytes(), &received) {
            return Err(ApplyError::Rejected {
                command: COMMAND_SET_COLOR,
            });
        }
    }
    Ok(())
}

/// Sends [`reset_report`] unless the controller has no zones.
///
/// # Errors
///
/// Returns transport or NAK errors.
pub fn reset<T, E>(io: &mut T, state: &ControllerState) -> Result<(), ApplyError<E>>
where
    T: FeatureWriter<HIDAPI_REPORT_SIZE, Error = E> + FeatureReader<HIDAPI_REPORT_SIZE, Error = E>,
{
    if state.zones.is_empty() {
        return Ok(());
    }
    let report = reset_report();
    let received = transact(io, &report)?;
    if reset_accepted(&received) {
        Ok(())
    } else {
        Err(ApplyError::Rejected {
            command: COMMAND_RESET,
        })
    }
}

fn transact<T, E>(
    io: &mut T,
    report: &OutputReport<HIDAPI_REPORT_SIZE>,
) -> Result<[u8; HIDAPI_REPORT_SIZE], ApplyError<E>>
where
    T: FeatureWriter<HIDAPI_REPORT_SIZE, Error = E> + FeatureReader<HIDAPI_REPORT_SIZE, Error = E>,
{
    send_feature(io, report).map_err(ApplyError::Transport)?;
    thread::sleep(delay_after(report));
    let mut received = [0u8; HIDAPI_REPORT_SIZE];
    match io.get_feature_report(&mut received) {
        Ok(_) | Err(_) => {}
    }
    Ok(received)
}

fn zone_actions(zone_idx: usize, zone: ZoneState) -> Vec<Action> {
    let morph = |color| Action {
        mode: Mode::Morph as u8,
        duration: zone.period,
        tempo: zone.tempo,
        color,
    };
    match zone.mode {
        Mode::Color => vec![Action {
            mode: zone.mode as u8,
            duration: PERIOD_DEFAULT,
            tempo: TEMPO_MAX,
            color: zone.color[0],
        }],
        Mode::Pulse => vec![Action {
            mode: zone.mode as u8,
            duration: zone.period,
            tempo: zone.tempo,
            color: zone.color[0],
        }],
        Mode::Morph => vec![morph(zone.color[0]), morph(zone.color[1])],
        Mode::Spectrum => rainbow_colors(0).into_iter().map(morph).collect(),
        Mode::Rainbow => rainbow_colors(zone_idx).into_iter().map(morph).collect(),
        Mode::Breathing => vec![morph(zone.color[0]), morph(Rgb8::BLACK)],
    }
}

fn dim_groups(zones: &[ZoneState]) -> Result<Vec<OutputReport<HIDAPI_REPORT_SIZE>>, ReportError> {
    let mut groups: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    for (index, zone) in zones.iter().enumerate() {
        let zone_id = u8::try_from(index).map_err(|_| ReportError::ZoneIndex {
            zone: index,
            count: zones.len(),
        })?;
        groups.entry(zone.dim).or_default().push(zone_id);
    }
    let mut reports = Vec::new();
    for (dim, ids) in groups {
        if let Some(report) = dim_report(dim, &ids)? {
            reports.push(report);
        }
    }
    Ok(reports)
}

fn direct_groups(
    zones: &[ZoneState],
) -> Result<Vec<OutputReport<HIDAPI_REPORT_SIZE>>, ReportError> {
    let mut groups: BTreeMap<u32, (Rgb8, Vec<u8>)> = BTreeMap::new();
    for (index, zone) in zones.iter().enumerate() {
        let zone_id = u8::try_from(index).map_err(|_| ReportError::ZoneIndex {
            zone: index,
            count: zones.len(),
        })?;
        let color = zone.color[0];
        groups
            .entry(openrgb_color(color))
            .or_insert_with(|| (color, Vec::new()))
            .1
            .push(zone_id);
    }
    let mut reports = Vec::new();
    for (_, (color, ids)) in groups {
        if let Some(report) = set_color_direct_report(color, &ids)? {
            reports.push(report);
        }
    }
    Ok(reports)
}

const fn inverted_brightness() -> BrightnessRange {
    BrightnessRange {
        min: 100,
        max: 0,
        current: 0,
    }
}

fn require_colors(expected: usize, colors: &[Rgb8]) -> Result<(), ReportError> {
    if colors.len() == expected {
        Ok(())
    } else {
        Err(ReportError::ColorCount {
            expected,
            actual: colors.len(),
        })
    }
}

fn blank() -> [u8; HIDAPI_REPORT_SIZE] {
    let mut bytes = [0u8; HIDAPI_REPORT_SIZE];
    bytes[1] = PACKET_TYPE;
    bytes
}

fn write_be_u16(bytes: &mut [u8; HIDAPI_REPORT_SIZE], offset: usize, value: u16) {
    let parts = value.to_be_bytes();
    bytes[offset] = parts[0];
    bytes[offset + 1] = parts[1];
}

fn write_zone_ids(
    bytes: &mut [u8; HIDAPI_REPORT_SIZE],
    count_at: usize,
    ids_at: usize,
    zones: &[u8],
) {
    write_be_u16(
        bytes,
        count_at,
        u16::try_from(zones.len()).unwrap_or(u16::MAX),
    );
    bytes[ids_at..ids_at + zones.len()].copy_from_slice(zones);
}

#[cfg(test)]
mod tests {
    use std::convert::Infallible;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct Capture {
        reports: Vec<[u8; HIDAPI_REPORT_SIZE]>,
        replies: Vec<[u8; HIDAPI_REPORT_SIZE]>,
        fail_get: bool,
    }

    impl FeatureWriter<HIDAPI_REPORT_SIZE> for Capture {
        type Error = Infallible;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<HIDAPI_REPORT_SIZE>,
        ) -> Result<(), Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(())
        }
    }

    impl FeatureReader<HIDAPI_REPORT_SIZE> for Capture {
        type Error = Infallible;

        fn get_feature_report(
            &mut self,
            report: &mut [u8; HIDAPI_REPORT_SIZE],
        ) -> Result<usize, Self::Error> {
            if self.fail_get {
                return Ok(0);
            }
            let sent = self
                .reports
                .last()
                .copied()
                .unwrap_or([0; HIDAPI_REPORT_SIZE]);
            let reply = if self.replies.is_empty() {
                auto_ack(&sent)
            } else {
                self.replies.remove(0)
            };
            *report = reply;
            Ok(HIDAPI_REPORT_SIZE)
        }
    }

    fn auto_ack(sent: &[u8; HIDAPI_REPORT_SIZE]) -> [u8; HIDAPI_REPORT_SIZE] {
        let mut reply = *sent;
        reply[1] = PACKET_TYPE;
        reply[5] = 0;
        reply[7] = 0;
        if reply == *sent {
            reply[HIDAPI_REPORT_SIZE - 1] = 0xAA;
        }
        reply
    }

    fn endpoint(
        vendor: u16,
        product: u16,
        interface: i32,
        page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"alienware-test"[..]),
            vendor,
            product,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    fn prefix(report: &OutputReport<HIDAPI_REPORT_SIZE>, len: usize) -> &[u8] {
        &report.as_bytes()[..len]
    }

    #[test]
    fn detector_matches_vid_pid_only() {
        assert!(matches(&endpoint(VID, G_SERIES_PID1, -1, 0, 0)));
        assert!(matches(&endpoint(VID, G_SERIES_PID2, 3, 0xFF00, 1)));
        assert!(!matches(&endpoint(VID, 0x0552, 0, 0, 0)));
        assert!(!matches(&endpoint(0x187D, G_SERIES_PID1, 0, 0, 0)));
        assert_eq!(MATCH_PID1.interface_number, None);
        assert_eq!(MATCH_PID1.usage_page, None);
        assert_eq!(MATCH_PID1.usage, None);
        assert_eq!(hid_location("/dev/hidraw0"), "HID: /dev/hidraw0");
    }

    #[test]
    fn feature_reports_match_native_layout() {
        assert_eq!(
            prefix(&report_command(REPORT_FIRMWARE), 4),
            &[0x00, 0x03, 0x20, 0x00]
        );
        assert_eq!(
            prefix(&report_command(REPORT_CONFIG), 4),
            &[0x00, 0x03, 0x20, 0x02]
        );
        assert_eq!(
            prefix(&user_animation_report(USER_ANIM_NEW, ANIM_KEYBOARD, 0), 9),
            &[0x00, 0x03, 0x21, 0x00, 0x01, 0xFF, 0xFF, 0x00, 0x00]
        );
        let select = select_zones_report(&[0, 2]).unwrap();
        assert_eq!(
            prefix(&select, 8),
            &[0x00, 0x03, 0x23, 0x01, 0x00, 0x02, 0x00, 0x02]
        );
        let action = add_action_report(&[Action {
            mode: Mode::Color as u8,
            duration: PERIOD_DEFAULT,
            tempo: TEMPO_MAX,
            color: Rgb8::new(0x11, 0x22, 0x33),
        }])
        .unwrap();
        assert_eq!(
            prefix(&action, 11),
            &[
                0x00, 0x03, 0x24, 0x00, 0x07, 0xD0, 0x00, 0xFA, 0x11, 0x22, 0x33
            ]
        );
        let dim = dim_report(40, &[1, 3]).unwrap().unwrap();
        assert_eq!(
            prefix(&dim, 8),
            &[0x00, 0x03, 0x26, 40, 0x00, 0x02, 0x01, 0x03]
        );
        let direct = set_color_direct_report(Rgb8::new(1, 2, 3), &[0])
            .unwrap()
            .unwrap();
        assert_eq!(
            prefix(&direct, 9),
            &[0x00, 0x03, 0x27, 1, 2, 3, 0x00, 0x01, 0x00]
        );
        assert_eq!(prefix(&reset_report(), 3), &[0x00, 0x03, 0x28]);
        assert_eq!(prefix(&erase_flash_report(), 3), &[0x00, 0x03, 0xFF]);
        assert!(select_zones_report(&[]).is_err());
        assert!(dim_report(0, &[]).unwrap().is_none());
        assert!(
            add_action_report(
                &[Action {
                    mode: 0,
                    duration: 0,
                    tempo: 0,
                    color: Rgb8::BLACK,
                }; 4]
            )
            .is_err()
        );
    }

    #[test]
    fn firmware_get_parses_platform_quirks_and_version() {
        let mut config = [0u8; HIDAPI_REPORT_SIZE];
        config[4] = 0x0C;
        config[5] = 0x01;
        config[6] = 99;
        let (platform, zones) = parse_config(&config);
        assert_eq!(platform, PlatformId(0x0C01));
        assert_eq!(zones, 4);
        assert_eq!(
            zone_names(platform, zones),
            ["Left", "Middle", "Right", "Numpad"]
        );

        config[4] = 0x0A;
        config[5] = 0x01;
        let (platform, zones) = parse_config(&config);
        assert_eq!(zones, 16);
        assert_eq!(zone_names(platform, zones)[15], "Light Bar 12");

        let unknown = PlatformId(0x1234);
        assert_eq!(zone_count_from_config(unknown, 3), 3);
        assert_eq!(zone_names(unknown, 3), ["Unknown", "Unknown", "Unknown"]);

        let mut fw = [0u8; HIDAPI_REPORT_SIZE];
        fw[4] = 1;
        fw[5] = 2;
        fw[6] = 3;
        assert_eq!(firmware_version_from_report(&fw), "1.2.3");
        let mut hidapi = [0u8; HIDAPI_REPORT_SIZE];
        hidapi[1] = 0x03;
        hidapi[2] = 0x20;
        assert_eq!(status_payload(&hidapi)[0], 0x03);
        assert_eq!(status_payload(&hidapi).len(), REPORT_SIZE);
    }

    #[test]
    fn description_preserves_modes_inverted_brightness_and_no_direct() {
        let identity = Identity {
            platform_id: PlatformId(0x0E03),
            zone_count: 4,
            firmware: "0.0.1".into(),
        };
        let desc = description(&identity);
        assert_eq!(desc.name, DETECTOR_NAME);
        assert_eq!(desc.vendor, VENDOR);
        assert_eq!(desc.description, DEVICE_DESCRIPTION);
        assert_eq!(desc.device_type, DeviceType::Keyboard);
        assert_eq!(desc.zone_names, ["Left", "Middle", "Right", "Numpad"]);
        assert_eq!(desc.led_names[0], "Left LED");
        let names: Vec<_> = desc.modes.iter().map(|mode| mode.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Static",
                "Flashing",
                "Morph",
                "Spectrum Cycle",
                "Rainbow Wave",
                "Breathing"
            ]
        );
        assert_eq!(desc.modes[2].color_mode, ModeColorMode::ModeSpecific);
        assert_eq!(desc.modes[3].color_mode, ModeColorMode::None);
        assert_eq!(desc.modes[0].speed, None);
        assert_eq!(desc.modes[1].speed.unwrap().min, u32::from(TEMPO_MIN));
        assert_eq!(desc.modes[3].speed.unwrap().min, u32::from(TEMPO_SPECTRUM));
        assert_eq!(desc.modes[0].brightness.unwrap(), inverted_brightness());
        assert!(desc.capabilities.contains(ControllerCapabilities::EFFECTS));
        assert!(
            desc.capabilities
                .contains(ControllerCapabilities::PER_LED_COLOR)
        );
        assert!(
            desc.capabilities
                .contains(ControllerCapabilities::BRIGHTNESS)
        );
        assert!(
            !desc
                .capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
    }

    #[test]
    fn color_mode_sequence_uses_unsaved_slot_and_hardcoded_static_tempo() {
        let mut state = ControllerState::new(1);
        state
            .apply_device_mode(&DeviceMode {
                mode: Mode::Color,
                speed: TEMPO_MIN,
                brightness: 0,
                colors: vec![Rgb8::new(0xAA, 0xBB, 0xCC)],
            })
            .unwrap();
        let reports = state.mode_reports().unwrap().unwrap();
        assert_eq!(
            prefix(&reports[0], 9),
            &[0x00, 0x03, 0x21, 0x00, 0x01, 0xFF, 0xFF, 0x00, 0x00]
        );
        assert_eq!(
            prefix(&reports[1], 7),
            &[0x00, 0x03, 0x23, 0x01, 0x00, 0x01, 0x00]
        );
        assert_eq!(
            prefix(&reports[2], 11),
            &[
                0x00, 0x03, 0x24, 0x00, 0x07, 0xD0, 0x00, 0xFA, 0xAA, 0xBB, 0xCC
            ]
        );
        assert_eq!(
            prefix(&reports[3], 9),
            &[0x00, 0x03, 0x21, 0x00, 0x03, 0xFF, 0xFF, 0x00, 0x00]
        );
        assert_eq!(delay_after(&reports[3]), COMMAND_DELAY);
        assert_eq!(
            delay_after(&user_animation_report(0x0300, ANIM_KEYBOARD, 0)),
            ANIM_FINISH_DELAY
        );
    }

    #[test]
    fn morph_spectrum_rainbow_and_breathing_expand_to_morph_actions() {
        let red = Rgb8::new(0xFF, 0, 0);
        let blue = Rgb8::new(0, 0, 0xFF);
        let mut morph = ControllerState::new(1);
        morph
            .apply_device_mode(&DeviceMode {
                mode: Mode::Morph,
                speed: TEMPO_MIN,
                brightness: 10,
                colors: vec![red, blue],
            })
            .unwrap();
        let reports = morph.mode_reports().unwrap().unwrap();
        assert_eq!(reports[2].as_bytes()[3], Mode::Morph as u8);
        assert_eq!(reports[2].as_bytes()[8..11], [0xFF, 0, 0]);
        assert_eq!(reports[2].as_bytes()[11], Mode::Morph as u8);
        assert_eq!(reports[2].as_bytes()[16..19], [0, 0, 0xFF]);

        let mut spectrum = ControllerState::new(1);
        spectrum.set_mode(0, Mode::Spectrum).unwrap();
        spectrum.set_period(0, DURATION_SPECTRUM).unwrap();
        spectrum.set_tempo(0, TEMPO_SPECTRUM).unwrap();
        let spectrum_reports = spectrum.mode_reports().unwrap().unwrap();
        assert_eq!(spectrum_reports.len(), 1 + 1 + 3 + 1);
        let first = rainbow_colors(0)[0];
        assert_eq!(
            spectrum_reports[2].as_bytes()[8..11],
            [first.r, first.g, first.b]
        );
        assert_eq!(from_openrgb_color(0x00FF_0000), Rgb8::new(0, 0, 0xFF));

        let mut rainbow = ControllerState::new(5);
        rainbow.set_mode(4, Mode::Rainbow).unwrap();
        let rainbow_actions = zone_actions(4, rainbow.zones()[4]);
        assert_eq!(rainbow_actions[0].color, rainbow_colors(0)[0]);
        assert_eq!(rainbow_colors(4), rainbow_colors(0));

        let mut breathe = ControllerState::new(1);
        breathe
            .apply_device_mode(&DeviceMode {
                mode: Mode::Breathing,
                speed: TEMPO_MIN,
                brightness: 0,
                colors: vec![red],
            })
            .unwrap();
        let breathe_reports = breathe.mode_reports().unwrap().unwrap();
        assert_eq!(breathe_reports[2].as_bytes()[16..19], [0, 0, 0]);
        assert_eq!(
            ControllerState::new(1)
                .apply_device_mode(&DeviceMode {
                    mode: Mode::Color,
                    speed: 0,
                    brightness: 0,
                    colors: vec![],
                })
                .unwrap_err(),
            ReportError::ColorCount {
                expected: 1,
                actual: 0
            }
        );
    }

    #[test]
    fn dim_and_direct_group_in_map_order() {
        let mut state = ControllerState::new(3);
        state.set_dim(0, 10).unwrap();
        state.set_dim(1, 0).unwrap();
        state.set_dim(2, 10).unwrap();
        let dims = state.dim_reports().unwrap().unwrap();
        assert_eq!(
            prefix(&dims[0], 7),
            &[0x00, 0x03, 0x26, 0, 0x00, 0x01, 0x01]
        );
        assert_eq!(
            prefix(&dims[1], 8),
            &[0x00, 0x03, 0x26, 10, 0x00, 0x02, 0x00, 0x02]
        );

        state.set_color(0, Rgb8::new(1, 0, 0)).unwrap();
        state.set_color(1, Rgb8::new(0, 1, 0)).unwrap();
        state.set_color(2, Rgb8::new(1, 0, 0)).unwrap();
        let direct = state.direct_reports().unwrap();
        assert_eq!(direct[0].as_bytes()[3..6], [1, 0, 0]);
        assert_eq!(direct[0].as_bytes()[8], 0);
        assert_eq!(direct[0].as_bytes()[9], 2);
        assert_eq!(direct[1].as_bytes()[3..6], [0, 1, 0]);
    }

    #[test]
    fn apply_reads_identity_and_stops_on_nak() {
        let mut io = Capture::default();
        let mut config = auto_ack(&[0; HIDAPI_REPORT_SIZE]);
        config[4] = 0x0E;
        config[5] = 0x0A;
        config[6] = 9;
        let mut firmware = auto_ack(&[0; HIDAPI_REPORT_SIZE]);
        firmware[4] = 2;
        firmware[5] = 0;
        firmware[6] = 1;
        io.replies = vec![config, firmware];
        let identity = read_identity(&mut io).unwrap();
        assert_eq!(identity.platform_id, PlatformId(0x0E0A));
        assert_eq!(identity.zone_count, 4);
        assert_eq!(identity.firmware, "2.0.1");
        assert_eq!(io.reports.len(), 2);

        let mut nack = Capture {
            replies: vec![[0u8; HIDAPI_REPORT_SIZE]],
            ..Capture::default()
        };
        let mut state = ControllerState::new(1);
        let error = update_mode(&mut nack, &mut state).unwrap_err();
        assert!(matches!(
            error,
            ApplyError::Rejected {
                command: COMMAND_USER_ANIM
            }
        ));
        assert!(state.is_dirty());
        assert_eq!(nack.reports.len(), 1);

        let mut dim_io = Capture::default();
        let mut dim_state = ControllerState::new(1);
        update_dim(&mut dim_io, &mut dim_state).unwrap();
        assert!(!dim_state.is_dim_dirty());
        assert_eq!(dim_io.reports[0][2], COMMAND_DIM);
        assert!(user_animation_accepted(
            USER_ANIM_FINISH_PLAY,
            &[
                0, 3, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0, 0
            ]
        ));
        assert!(!user_animation_accepted(
            USER_ANIM_NEW,
            &[0; HIDAPI_REPORT_SIZE]
        ));
        assert!(reset_accepted(&[
            0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0
        ]));
    }
}
