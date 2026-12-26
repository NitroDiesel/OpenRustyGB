//! ASUS Aura Core Laptop feature reports.
//!
//! Board metadata comes from the supplied DMI name. Direct always sends the
//! 167 keyboard slots, then one tail report for anything past that index.

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{FeatureWriter, OutputReport, send_feature};

use crate::{
    CMD_APPLY, CMD_BRIGHTNESS, CMD_DIRECT, CMD_POWER, CMD_QUERY, CMD_SET, CMD_UPDATE,
    MAX_REPORT_LEN, MODE_BREATHING, MODE_COMET, MODE_DIRECT, MODE_FLASH_AND_DASH, MODE_FLASHING,
    MODE_KEYSTONE, MODE_OFF, MODE_RAIN, MODE_RAINBOW, MODE_REACT_FADE, MODE_REACT_LASER,
    MODE_REACT_RIPPLE, MODE_SPECTRUM, MODE_STARRY_NIGHT, MODE_STATIC, ReportError, SPEED_FAST,
    SPEED_NORMAL, SPEED_SLOW, WriteError, paint_colors, require_len, zero_report,
};

pub const REPORT_ID: u8 = 0x5D;
pub const BRIGHTNESS_C5: u8 = 0xC5;
pub const BRIGHTNESS_C4: u8 = 0xC4;
pub const BRIGHTNESS_MIN: u8 = 0;
pub const BRIGHTNESS_MAX: u8 = 3;
pub const LAYOUT_ANSI: u8 = 0x01;
pub const LAYOUT_ISO: u8 = 0x02;

/// `SetLedsDirect` keyboard span. Native calls this `key_set`.
pub const KEY_SET: usize = 167;
pub const LEDS_PER_PACKET: usize = 16;
pub const DATA_OFFSET: usize = 9;

/// Tail colors have to fit in the bytes after [`DATA_OFFSET`].
pub const DIRECT_COLOR_MIN: usize = KEY_SET;
pub const DIRECT_COLOR_MAX: usize = KEY_SET + (MAX_REPORT_LEN - DATA_OFFSET) / 3;

const KEY_HEADER: [u8; 6] = [REPORT_ID, CMD_DIRECT, 0x00, 0x01, 0x01, 0x01];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LaptopBoard {
    pub dmi_name: &'static str,
    pub zone_names: &'static [&'static str],
}

const G814_ZONES: &[&str] = &["Keyboard", "Lightbar"];

/// Native `aura_core_laptop_device_list`, in registration order.
pub const BOARDS: &[LaptopBoard] = &[
    LaptopBoard {
        dmi_name: "G533ZM",
        zone_names: &["Keyboard"],
    },
    LaptopBoard {
        dmi_name: "G533ZW",
        zone_names: &["Keyboard", "Lid", "Lightbar"],
    },
    LaptopBoard {
        dmi_name: "G614JZ",
        zone_names: &["Keyboard", "Lightbar"],
    },
    LaptopBoard {
        dmi_name: "G713RW",
        zone_names: &["Keyboard", "Lightbar"],
    },
    LaptopBoard {
        dmi_name: "G733QR",
        zone_names: &["Keyboard", "Lid", "Lightbar", "Keystone"],
    },
    LaptopBoard {
        dmi_name: "G814JV",
        zone_names: G814_ZONES,
    },
    LaptopBoard {
        dmi_name: "G814JIR",
        zone_names: G814_ZONES,
    },
];

/// Exact DMI mainboard string match. `G733ZM` is not in the native device list.
#[must_use]
pub fn lookup_board(dmi_name: &str) -> Option<&'static LaptopBoard> {
    BOARDS.iter().find(|board| board.dmi_name == dmi_name)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PowerWhen {
    Boot,
    Awake,
    Sleeping,
    Off,
}

impl PowerWhen {
    const ALL: [Self; 4] = [Self::Boot, Self::Awake, Self::Sleeping, Self::Off];

    const fn index(self) -> usize {
        match self {
            Self::Boot => 0,
            Self::Awake => 1,
            Self::Sleeping => 2,
            Self::Off => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PowerStates {
    on: [bool; 4],
}

impl PowerStates {
    #[must_use]
    pub const fn all(on: bool) -> Self {
        Self {
            on: [on, on, on, on],
        }
    }

    #[must_use]
    pub const fn get(self, when: PowerWhen) -> bool {
        self.on[when.index()]
    }

    #[must_use]
    pub const fn with(mut self, when: PowerWhen, on: bool) -> Self {
        self.on[when.index()] = on;
        self
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PowerConfig {
    pub logo: PowerStates,
    pub keyboard: PowerStates,
    pub lightbar: PowerStates,
    pub lid: PowerStates,
}

impl PowerConfig {
    fn indexed(self) -> [bool; 16] {
        let zones = [self.logo, self.keyboard, self.lightbar, self.lid];
        let mut indexed = [false; 16];
        for (zone_index, zone) in zones.into_iter().enumerate() {
            for when in PowerWhen::ALL {
                indexed[zone_index * 4 + when.index()] = zone.get(when);
            }
        }
        indexed
    }
}

#[must_use]
pub const fn default_power_config() -> PowerConfig {
    let on = PowerStates::all(true);
    PowerConfig {
        logo: on,
        keyboard: on,
        lightbar: on,
        lid: on,
    }
}

/// Native `PackPowerFlags` after the fixed permutation in `SetPowerConfigFromJSON`.
#[must_use]
pub fn pack_power_flags(config: PowerConfig) -> u32 {
    let state = config.indexed();
    let mut flags = [false; 32];
    flags[0] = state[0];
    flags[1] = state[4];
    flags[2] = state[1];
    flags[3] = state[5];
    flags[4] = !state[2];
    flags[5] = !state[6];
    flags[6] = !state[3];
    flags[7] = !state[7];
    flags[9] = state[8];
    flags[10] = state[9];
    flags[11] = !state[10];
    flags[12] = !state[11];
    flags[16] = state[12];
    flags[17] = state[13];
    flags[18] = !state[14];
    flags[19] = !state[15];
    // Bits 8, 13, 14, and 15 stay clear. Native hardcodes them.
    let mut packed = 0u32;
    for (index, on) in flags.iter().enumerate() {
        let Ok(bit) = u32::try_from(index) else {
            break;
        };
        packed |= u32::from(*on) << bit;
    }
    packed
}

#[must_use]
pub fn default_power_flags() -> u32 {
    pack_power_flags(default_power_config())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LaptopUpdate {
    pub mode: u8,
    pub speed: u8,
    pub brightness: u8,
    pub first: Rgb8,
    pub second: Rgb8,
    pub random: u8,
    pub direction: u8,
}

#[must_use]
pub fn init_direct_report() -> OutputReport<MAX_REPORT_LEN> {
    zero_report(&[REPORT_ID, CMD_DIRECT])
}

#[must_use]
pub fn brightness_report(brightness: u8) -> OutputReport<MAX_REPORT_LEN> {
    zero_report(&brightness_prefix(brightness))
}

#[must_use]
pub fn update_report(update: LaptopUpdate) -> OutputReport<MAX_REPORT_LEN> {
    zero_report(&update_prefix(update))
}

#[must_use]
pub fn apply_report() -> OutputReport<MAX_REPORT_LEN> {
    zero_report(&[REPORT_ID, CMD_APPLY])
}

#[must_use]
pub fn set_report() -> OutputReport<MAX_REPORT_LEN> {
    zero_report(&[REPORT_ID, CMD_SET])
}

#[must_use]
pub fn power_report(flags: u32) -> OutputReport<MAX_REPORT_LEN> {
    zero_report(&[
        REPORT_ID,
        CMD_POWER,
        0x01,
        low_byte(flags),
        low_byte(flags >> 8),
        low_byte(flags >> 16),
    ])
}

#[must_use]
pub fn layout_query_report() -> OutputReport<MAX_REPORT_LEN> {
    zero_report(&[REPORT_ID, CMD_QUERY, 0x20, 0x31, 0x00, 0x10])
}

/// Byte 12 of a successful layout feature read. A failed read is ANSI.
#[must_use]
pub fn keyboard_layout_byte(bytes_read: usize, report: &[u8]) -> u8 {
    if bytes_read > 0 {
        report.get(12).copied().unwrap_or(LAYOUT_ANSI)
    } else {
        LAYOUT_ANSI
    }
}

/// `SetMode` packets. Direct is brightness then `SendInitDirectMode`.
/// Other modes are update, apply, then brightness.
///
/// Native skips the send when every field matches the previous call. These
/// packets are the send itself. Sending them again writes the same bytes.
///
/// # Errors
///
/// Returns [`ReportError::ReportLength`] when `N` is not 64.
pub fn mode_reports<const N: usize>(
    update: LaptopUpdate,
) -> Result<Vec<OutputReport<N>>, ReportError> {
    require_len::<N>(MAX_REPORT_LEN)?;
    let brightness = brightness_prefix(update.brightness);
    if update.mode == MODE_DIRECT {
        Ok(vec![
            zero_report(&brightness),
            zero_report(&[REPORT_ID, CMD_DIRECT]),
        ])
    } else {
        Ok(vec![
            zero_report(&update_prefix(update)),
            zero_report(&[REPORT_ID, CMD_APPLY]),
            zero_report(&brightness),
        ])
    }
}

/// `SetLedsDirect`.
///
/// Counts below 167 are the native out-of-bounds read. Counts above
/// [`DIRECT_COLOR_MAX`] do not fit in the tail report. Both fail before a
/// buffer is returned.
///
/// The tail report keeps count bytes at zero and still copies the colors.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] when the slice is outside
/// [`DIRECT_COLOR_MIN`]..=[`DIRECT_COLOR_MAX`].
pub fn direct_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<MAX_REPORT_LEN>>, ReportError> {
    if colors.len() < DIRECT_COLOR_MIN || colors.len() > DIRECT_COLOR_MAX {
        return Err(ReportError::ColorCount {
            min: DIRECT_COLOR_MIN,
            max: DIRECT_COLOR_MAX,
            actual: colors.len(),
        });
    }
    let mut reports = Vec::with_capacity(12);
    let mut start = 0;
    while start < KEY_SET {
        let count = (KEY_SET - start).min(LEDS_PER_PACKET);
        let end = start + count;
        reports.push(key_packet(start, &colors[start..end])?);
        start = end;
    }
    reports.push(tail_packet(&colors[KEY_SET..])?);
    Ok(reports)
}

/// Power config, then `SendInitDirectMode`. Call this only after [`lookup_board`]
/// returns a board. An unknown DMI name sends nothing in native.
#[must_use]
pub fn startup_reports(flags: u32) -> [OutputReport<MAX_REPORT_LEN>; 2] {
    [power_report(flags), init_direct_report()]
}

fn modes() -> Vec<ModeDescription> {
    vec![
        ModeDescription {
            name: "Direct".to_owned(),
            value: u32::from(MODE_DIRECT),
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: Some(laptop_brightness()),
        },
        effect(
            "Static",
            MODE_STATIC,
            ModeColorMode::ModeSpecific,
            false,
            true,
        ),
        effect(
            "Breathing",
            MODE_BREATHING,
            ModeColorMode::ModeSpecific,
            true,
            true,
        ),
        effect(
            "Flashing",
            MODE_FLASHING,
            ModeColorMode::ModeSpecific,
            true,
            true,
        ),
        effect(
            "Spectrum Cycle",
            MODE_SPECTRUM,
            ModeColorMode::None,
            true,
            true,
        ),
        effect(
            "Rainbow Wave",
            MODE_RAINBOW,
            ModeColorMode::None,
            true,
            true,
        ),
        effect(
            "Starry Night",
            MODE_STARRY_NIGHT,
            ModeColorMode::ModeSpecific,
            true,
            true,
        ),
        effect("Rain", MODE_RAIN, ModeColorMode::None, true, true),
        effect(
            "Reactive - Fade",
            MODE_REACT_FADE,
            ModeColorMode::ModeSpecific,
            true,
            true,
        ),
        effect(
            "Reactive - Laser",
            MODE_REACT_LASER,
            ModeColorMode::ModeSpecific,
            true,
            true,
        ),
        effect(
            "Reactive - Ripple",
            MODE_REACT_RIPPLE,
            ModeColorMode::ModeSpecific,
            true,
            true,
        ),
        effect("Comet", MODE_COMET, ModeColorMode::ModeSpecific, true, true),
        effect(
            "Flash N Dash",
            MODE_FLASH_AND_DASH,
            ModeColorMode::ModeSpecific,
            true,
            true,
        ),
        effect(
            "Keystone",
            MODE_KEYSTONE,
            ModeColorMode::ModeSpecific,
            true,
            true,
        ),
        effect("Off", MODE_OFF, ModeColorMode::None, false, false),
    ]
}

#[must_use]
pub fn description(board: &LaptopBoard) -> ControllerDescription {
    ControllerDescription {
        name: board.dmi_name.to_owned(),
        vendor: "Asus".to_owned(),
        description: "ASUS Aura Core Laptop".to_owned(),
        device_type: DeviceType::Laptop,
        modes: modes(),
        zone_names: board
            .zone_names
            .iter()
            .map(|name| (*name).to_owned())
            .collect(),
        led_names: Vec::new(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

/// Sends `SetLedsDirect` after the color-count check.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before a write when the count is out of range,
/// or [`WriteError::Transport`] when a feature write fails.
pub fn apply_direct<W: FeatureWriter<MAX_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let reports = direct_reports(colors).map_err(WriteError::Report)?;
    for report in &reports {
        send_feature(writer, report).map_err(WriteError::Transport)?;
    }
    Ok(())
}

/// Sends the `SetMode` sequence.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before a write when `N` is not 64, or
/// [`WriteError::Transport`] when a feature write fails.
pub fn apply_mode<const N: usize, W: FeatureWriter<N>>(
    writer: &mut W,
    update: LaptopUpdate,
) -> Result<(), WriteError<W::Error>> {
    let reports = mode_reports(update).map_err(WriteError::Report)?;
    for report in &reports {
        send_feature(writer, report).map_err(WriteError::Transport)?;
    }
    Ok(())
}

/// Sends power, then init-direct.
///
/// # Errors
///
/// Returns the feature-report error from the first failed write.
pub fn apply_startup<W: FeatureWriter<MAX_REPORT_LEN>>(
    writer: &mut W,
    flags: u32,
) -> Result<(), W::Error> {
    for report in &startup_reports(flags) {
        send_feature(writer, report)?;
    }
    Ok(())
}

fn key_packet(start: usize, colors: &[Rgb8]) -> Result<OutputReport<MAX_REPORT_LEN>, ReportError> {
    let mut bytes = [0u8; MAX_REPORT_LEN];
    bytes[..KEY_HEADER.len()].copy_from_slice(&KEY_HEADER);
    let Some(start_byte) = u8::try_from(start).ok() else {
        return Err(count_error(colors.len()));
    };
    let Some(count_byte) = u8::try_from(colors.len()).ok() else {
        return Err(count_error(colors.len()));
    };
    bytes[6] = start_byte;
    bytes[7] = count_byte;
    if !paint_colors(&mut bytes[DATA_OFFSET..], colors) {
        return Err(count_error(colors.len()));
    }
    Ok(OutputReport::from_array(bytes))
}

fn tail_packet(colors: &[Rgb8]) -> Result<OutputReport<MAX_REPORT_LEN>, ReportError> {
    let mut bytes = [0u8; MAX_REPORT_LEN];
    bytes[0] = REPORT_ID;
    bytes[1] = CMD_DIRECT;
    bytes[3] = 0x01;
    bytes[4] = 0x04;
    if !paint_colors(&mut bytes[DATA_OFFSET..], colors) {
        return Err(count_error(KEY_SET + colors.len()));
    }
    Ok(OutputReport::from_array(bytes))
}

fn count_error(actual: usize) -> ReportError {
    ReportError::ColorCount {
        min: DIRECT_COLOR_MIN,
        max: DIRECT_COLOR_MAX,
        actual,
    }
}

fn brightness_prefix(brightness: u8) -> [u8; 5] {
    [
        REPORT_ID,
        CMD_BRIGHTNESS,
        BRIGHTNESS_C5,
        BRIGHTNESS_C4,
        brightness,
    ]
}

fn update_prefix(update: LaptopUpdate) -> [u8; 13] {
    [
        REPORT_ID,
        CMD_UPDATE,
        0x00,
        update.mode,
        update.first.r,
        update.first.g,
        update.first.b,
        update.speed,
        update.direction,
        update.random,
        update.second.r,
        update.second.g,
        update.second.b,
    ]
}

fn low_byte(value: u32) -> u8 {
    value.to_le_bytes()[0]
}

fn aura_speed() -> SpeedRange {
    SpeedRange {
        min: u32::from(SPEED_SLOW),
        max: u32::from(SPEED_FAST),
        current: u32::from(SPEED_NORMAL),
    }
}

fn laptop_brightness() -> BrightnessRange {
    BrightnessRange {
        min: BRIGHTNESS_MIN,
        max: BRIGHTNESS_MAX,
        current: BRIGHTNESS_MAX,
    }
}

fn effect(
    name: &str,
    value: u8,
    color_mode: ModeColorMode,
    speed: bool,
    brightness: bool,
) -> ModeDescription {
    ModeDescription {
        name: name.to_owned(),
        value: u32::from(value),
        color_mode,
        speed: speed.then(aura_speed),
        brightness: brightness.then(laptop_brightness),
    }
}
