//! ASUS Aura Core keyboard and GA15DH feature reports.
//!
//! `IdentifyDevice` chooses the profile. Keyboard sends 17-byte reports on id
//! `0x5D` and does not support Direct. GA15DH sends 64-byte reports on id
//! `0x5E` and Direct is `UpdateDirect`.

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription,
    Rgb8, SpeedRange,
};
use openrustygb_driver_api::{FeatureReader, FeatureWriter, OutputReport, send_feature};

use crate::{
    CMD_APPLY, CMD_BRIGHTNESS, CMD_DIRECT, CMD_QUERY, CMD_SET, CMD_UPDATE, KEYBOARD_REPORT_LEN,
    MAX_REPORT_LEN, MODE_BREATHING, MODE_COMET, MODE_DIRECT, MODE_FLASH_AND_DASH, MODE_FLASHING,
    MODE_IRRADIATION, MODE_RAINBOW, MODE_SPECTRUM, MODE_STATIC, ReportError, SPEED_FAST,
    SPEED_NORMAL, SPEED_SLOW, WriteError, paint_colors, require_len, zero_report,
};

pub const KEYBOARD_LED_COUNT: usize = 4;
pub const GA15DH_LED_COUNT: usize = 20;
pub const GA15DH_LEDS_PER_PACKET: u8 = 16;

pub const KEYBOARD_REPORT_ID: u8 = 0x5D;
pub const GA15DH_REPORT_ID: u8 = 0x5E;
/// Brightness does not use [`KEYBOARD_REPORT_ID`] or [`GA15DH_REPORT_ID`].
pub const BRIGHTNESS_REPORT_ID: u8 = 0x5A;
pub const BRIGHTNESS_C5: u8 = 0xC5;
pub const BRIGHTNESS_C4: u8 = 0xC4;
pub const DIRECT_MARKER: u8 = 0xD0;

const GA15DH_ID: &[u8] = b"ASUS Tech.Inc.\0";
const DIRECT_HEADER_LEN: usize = 9;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoreDevice {
    Keyboard,
    Ga15dh,
}

impl CoreDevice {
    #[must_use]
    pub const fn report_id(self) -> u8 {
        match self {
            Self::Keyboard => KEYBOARD_REPORT_ID,
            Self::Ga15dh => GA15DH_REPORT_ID,
        }
    }

    #[must_use]
    pub const fn buffer_len(self) -> usize {
        match self {
            Self::Keyboard => KEYBOARD_REPORT_LEN,
            Self::Ga15dh => MAX_REPORT_LEN,
        }
    }

    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::Keyboard => KEYBOARD_LED_COUNT,
            Self::Ga15dh => GA15DH_LED_COUNT,
        }
    }

    #[must_use]
    pub const fn supports_direct(self) -> bool {
        match self {
            Self::Keyboard => false,
            Self::Ga15dh => true,
        }
    }

    /// Native leaves this unset for the keyboard. Direct never reads it there.
    #[must_use]
    pub const fn max_leds_per_message(self) -> Option<u8> {
        match self {
            Self::Keyboard => None,
            Self::Ga15dh => Some(GA15DH_LEDS_PER_PACKET),
        }
    }

    /// `SendUpdate` does `zone += 1` only for the keyboard profile.
    #[must_use]
    pub const fn wire_zone(self, led: u8) -> u8 {
        match self {
            Self::Keyboard => led.wrapping_add(1),
            Self::Ga15dh => led,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CoreUpdate {
    pub led: u8,
    pub mode: u8,
    pub speed: u8,
    pub direction: u8,
    pub color: Rgb8,
}

/// `IdentifyDevice` read outcome. `Failed` is the native `-1` from hidapi.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Probe {
    Count(usize),
    Failed,
}

/// Maps the two identify probes onto a profile.
///
/// A keyboard read of zero bytes stays unknown. The GA15DH probe runs only
/// after the `0x5D` read fails.
#[must_use]
pub fn classify_identify(keyboard: Probe, ga15dh: Option<Probe>) -> Option<CoreDevice> {
    match keyboard {
        Probe::Count(count) if count > 0 => Some(CoreDevice::Keyboard),
        Probe::Count(_) => None,
        Probe::Failed => match ga15dh {
            Some(Probe::Count(count)) if count > 0 => Some(CoreDevice::Ga15dh),
            _ => None,
        },
    }
}

/// Reads identify the way `AuraCoreController::IdentifyDevice` does.
///
/// A feature-report error is the native `-1` and is not returned. The second
/// read is skipped unless the first read fails.
pub fn apply_identify<R: FeatureReader<MAX_REPORT_LEN>>(reader: &mut R) -> Option<CoreDevice> {
    let keyboard = read_probe(reader, KEYBOARD_REPORT_ID);
    let ga15dh = if keyboard == Probe::Failed {
        Some(read_probe(reader, GA15DH_REPORT_ID))
    } else {
        None
    };
    classify_identify(keyboard, ga15dh)
}

/// `Handshake` for GA15DH. Keyboard profiles send nothing.
///
/// The two `hid_get_feature_report` results are ignored, matching native.
///
/// # Errors
///
/// Returns the feature-report error from the id-string or query write.
pub fn apply_handshake<W, R>(
    writer: &mut W,
    reader: &mut R,
    device: CoreDevice,
) -> Result<(), W::Error>
where
    W: FeatureWriter<MAX_REPORT_LEN>,
    R: FeatureReader<MAX_REPORT_LEN>,
{
    if device != CoreDevice::Ga15dh {
        return Ok(());
    }
    send_feature(writer, &ga15dh_id_report())?;
    let _probe = read_probe(reader, GA15DH_REPORT_ID);
    send_feature(writer, &ga15dh_query_report())?;
    let _probe = read_probe(reader, GA15DH_REPORT_ID);
    Ok(())
}

#[must_use]
pub fn identify_request(report_id: u8) -> OutputReport<MAX_REPORT_LEN> {
    zero_report(&[report_id])
}

#[must_use]
pub fn ga15dh_id_report() -> OutputReport<MAX_REPORT_LEN> {
    let mut bytes = [0u8; MAX_REPORT_LEN];
    bytes[0] = GA15DH_REPORT_ID;
    for (slot, byte) in bytes[1..].iter_mut().zip(GA15DH_ID) {
        *slot = *byte;
    }
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn ga15dh_query_report() -> OutputReport<MAX_REPORT_LEN> {
    zero_report(&[GA15DH_REPORT_ID, CMD_QUERY, 0x20, 0x31, 0x00, 0x10])
}

/// `SendBrightness`. Byte 0 is [`BRIGHTNESS_REPORT_ID`], then `0xBA 0xC5 0xC4`.
///
/// # Errors
///
/// Returns [`ReportError::ReportLength`] when `N` is not this profile's buffer.
pub fn brightness_report<const N: usize>(
    device: CoreDevice,
    brightness: u8,
) -> Result<OutputReport<N>, ReportError> {
    require_len::<N>(device.buffer_len())?;
    Ok(zero_report(&[
        BRIGHTNESS_REPORT_ID,
        CMD_BRIGHTNESS,
        BRIGHTNESS_C5,
        BRIGHTNESS_C4,
        brightness,
    ]))
}

/// One `SendUpdate` packet. The keyboard zone is [`CoreDevice::wire_zone`].
///
/// # Errors
///
/// Returns [`ReportError::ReportLength`] when `N` is not this profile's buffer.
pub fn update_report<const N: usize>(
    device: CoreDevice,
    update: CoreUpdate,
) -> Result<OutputReport<N>, ReportError> {
    require_len::<N>(device.buffer_len())?;
    Ok(zero_report(&[
        device.report_id(),
        CMD_UPDATE,
        device.wire_zone(update.led),
        update.mode,
        update.color.r,
        update.color.g,
        update.color.b,
        update.speed,
        update.direction,
    ]))
}

/// `SendSet`.
///
/// # Errors
///
/// Returns [`ReportError::ReportLength`] when `N` is not this profile's buffer.
pub fn set_report<const N: usize>(device: CoreDevice) -> Result<OutputReport<N>, ReportError> {
    require_len::<N>(device.buffer_len())?;
    Ok(zero_report(&[device.report_id(), CMD_SET]))
}

/// `SendApply`.
///
/// # Errors
///
/// Returns [`ReportError::ReportLength`] when `N` is not this profile's buffer.
pub fn apply_report<const N: usize>(device: CoreDevice) -> Result<OutputReport<N>, ReportError> {
    require_len::<N>(device.buffer_len())?;
    Ok(zero_report(&[device.report_id(), CMD_APPLY]))
}

/// `DeviceUpdateSingleLED`: update, then set, then apply.
///
/// # Errors
///
/// Returns [`ReportError::ReportLength`] before any packet is built when `N`
/// does not match the profile buffer.
pub fn single_led_reports<const N: usize>(
    device: CoreDevice,
    update: CoreUpdate,
) -> Result<[OutputReport<N>; 3], ReportError> {
    Ok([
        update_report(device, update)?,
        set_report(device)?,
        apply_report(device)?,
    ])
}

/// Per-LED `DeviceUpdateLEDs` for a non-Direct mode.
///
/// # Errors
///
/// Returns [`ReportError`] before any report is built when `N` is wrong or
/// `colors.len()` is not [`CoreDevice::led_count`].
pub fn per_led_reports<const N: usize>(
    device: CoreDevice,
    mode: u8,
    speed: u8,
    direction: u8,
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<N>>, ReportError> {
    if colors.len() != device.led_count() {
        return Err(ReportError::ColorCount {
            min: device.led_count(),
            max: device.led_count(),
            actual: colors.len(),
        });
    }
    let mut reports = Vec::with_capacity(colors.len().saturating_mul(3));
    for (index, color) in colors.iter().enumerate() {
        let Some(led) = u8::try_from(index).ok() else {
            return Err(ReportError::ColorCount {
                min: device.led_count(),
                max: device.led_count(),
                actual: colors.len(),
            });
        };
        let update = CoreUpdate {
            led,
            mode,
            speed,
            direction,
            color: *color,
        };
        reports.extend(single_led_reports(device, update)?);
    }
    Ok(reports)
}

/// `InitDirectMode` for GA15DH. No color bytes. Not used for keyboards.
///
/// The first report is only report id, `0xBC`, `0xD0`. Later reports add the
/// `01 02 00` counter header.
#[must_use]
pub fn ga15dh_init_direct_reports() -> [OutputReport<MAX_REPORT_LEN>; 3] {
    let mut led_count = GA15DH_LED_COUNT;
    let mut message = 0u8;
    let mut packets = [
        zero_report(&[GA15DH_REPORT_ID, CMD_DIRECT, DIRECT_MARKER]),
        zero_report(&[0]),
        zero_report(&[0]),
    ];
    let mut slot = 1;
    while led_count > 0 && slot < packets.len() {
        let count = led_count.min(usize::from(GA15DH_LEDS_PER_PACKET));
        packets[slot] = zero_report(&direct_header(message, count));
        message = message.wrapping_add(1);
        led_count -= count;
        slot += 1;
    }
    packets
}

/// `UpdateDirect` for GA15DH. Twenty colors become a 16-LED report then a 4-LED report.
///
/// # Errors
///
/// Returns [`ReportError::ColorCount`] unless `colors` has length 20.
pub fn ga15dh_direct_reports(
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<MAX_REPORT_LEN>>, ReportError> {
    if colors.len() != GA15DH_LED_COUNT {
        return Err(ReportError::ColorCount {
            min: GA15DH_LED_COUNT,
            max: GA15DH_LED_COUNT,
            actual: colors.len(),
        });
    }
    let mut reports = Vec::with_capacity(2);
    let mut offset = 0;
    let mut message = 0u8;
    while offset < colors.len() {
        let count = (colors.len() - offset).min(usize::from(GA15DH_LEDS_PER_PACKET));
        reports.push(direct_packet(message, &colors[offset..offset + count])?);
        offset += count;
        message = message.wrapping_add(1);
    }
    Ok(reports)
}

#[must_use]
pub fn description(device: CoreDevice) -> ControllerDescription {
    match device {
        CoreDevice::Keyboard => ControllerDescription {
            name: "ASUS Aura Keyboard".to_owned(),
            vendor: "ASUS".to_owned(),
            description: "ASUS Aura Core Device".to_owned(),
            device_type: DeviceType::Keyboard,
            modes: vec![
                mode("Static", MODE_STATIC, ModeColorMode::PerLed, false),
                mode("Breathing", MODE_BREATHING, ModeColorMode::PerLed, false),
                mode("Color Cycle", MODE_SPECTRUM, ModeColorMode::None, false),
            ],
            zone_names: vec!["Keyboard".to_owned()],
            led_names: led_names("Keyboard", KEYBOARD_LED_COUNT),
            capabilities: ControllerCapabilities::PER_LED_COLOR
                .union(ControllerCapabilities::EFFECTS),
        },
        CoreDevice::Ga15dh => ControllerDescription {
            name: "ASUS Aura GA15DH".to_owned(),
            vendor: "ASUS".to_owned(),
            description: "ASUS Aura Core Device".to_owned(),
            device_type: DeviceType::LedStrip,
            modes: vec![
                mode("Static", MODE_STATIC, ModeColorMode::ModeSpecific, false),
                mode(
                    "Breathing",
                    MODE_BREATHING,
                    ModeColorMode::ModeSpecific,
                    true,
                ),
                mode("Color Cycle", MODE_SPECTRUM, ModeColorMode::None, true),
                mode("Rainbow", MODE_RAINBOW, ModeColorMode::None, true),
                mode("Strobe", MODE_FLASHING, ModeColorMode::ModeSpecific, false),
                mode("Comet", MODE_COMET, ModeColorMode::ModeSpecific, false),
                mode(
                    "Flash & Dash",
                    MODE_FLASH_AND_DASH,
                    ModeColorMode::ModeSpecific,
                    false,
                ),
                mode("Irradiation", MODE_IRRADIATION, ModeColorMode::None, false),
                mode("Direct", MODE_DIRECT, ModeColorMode::PerLed, false),
            ],
            zone_names: vec!["GA15DH".to_owned()],
            led_names: led_names("GA15DH", GA15DH_LED_COUNT),
            capabilities: ControllerCapabilities::PER_LED_COLOR
                .union(ControllerCapabilities::EFFECTS)
                .union(ControllerCapabilities::DIRECT_COLOR),
        },
    }
}

/// Sends one brightness report after the length check.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before a write when `N` is wrong, or
/// [`WriteError::Transport`] when the feature write fails.
pub fn apply_brightness<const N: usize, W: FeatureWriter<N>>(
    writer: &mut W,
    device: CoreDevice,
    brightness: u8,
) -> Result<(), WriteError<W::Error>> {
    let report = brightness_report(device, brightness).map_err(WriteError::Report)?;
    send_feature(writer, &report).map_err(WriteError::Transport)
}

/// Sends update, set, and apply for one LED.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before a write when `N` is wrong, or
/// [`WriteError::Transport`] when a feature write fails.
pub fn apply_single_led<const N: usize, W: FeatureWriter<N>>(
    writer: &mut W,
    device: CoreDevice,
    update: CoreUpdate,
) -> Result<(), WriteError<W::Error>> {
    let reports = single_led_reports(device, update).map_err(WriteError::Report)?;
    for report in &reports {
        send_feature(writer, report).map_err(WriteError::Transport)?;
    }
    Ok(())
}

/// Sends per-LED update/set/apply after checking the color count.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before a write when the length or color count
/// is wrong, or [`WriteError::Transport`] when a feature write fails.
pub fn apply_per_led<const N: usize, W: FeatureWriter<N>>(
    writer: &mut W,
    device: CoreDevice,
    mode: u8,
    speed: u8,
    direction: u8,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let reports =
        per_led_reports(device, mode, speed, direction, colors).map_err(WriteError::Report)?;
    for report in &reports {
        send_feature(writer, report).map_err(WriteError::Transport)?;
    }
    Ok(())
}

/// Sends `UpdateDirect`.
///
/// # Errors
///
/// Returns [`WriteError::Report`] before a write when the color count is not 20,
/// or [`WriteError::Transport`] when a feature write fails.
pub fn apply_direct<W: FeatureWriter<MAX_REPORT_LEN>>(
    writer: &mut W,
    colors: &[Rgb8],
) -> Result<(), WriteError<W::Error>> {
    let reports = ga15dh_direct_reports(colors).map_err(WriteError::Report)?;
    for report in &reports {
        send_feature(writer, report).map_err(WriteError::Transport)?;
    }
    Ok(())
}

/// Sends `InitDirectMode`.
///
/// # Errors
///
/// Returns the feature-report error from the first failed write.
pub fn apply_init_direct<W: FeatureWriter<MAX_REPORT_LEN>>(writer: &mut W) -> Result<(), W::Error> {
    for report in &ga15dh_init_direct_reports() {
        send_feature(writer, report)?;
    }
    Ok(())
}

fn read_probe<R: FeatureReader<MAX_REPORT_LEN>>(reader: &mut R, report_id: u8) -> Probe {
    let mut report = *identify_request(report_id).as_bytes();
    match reader.get_feature_report(&mut report) {
        Ok(count) => Probe::Count(count),
        Err(_) => Probe::Failed,
    }
}

fn direct_header(message: u8, count: usize) -> [u8; DIRECT_HEADER_LEN] {
    let count = u8::try_from(count).unwrap_or(0);
    [
        GA15DH_REPORT_ID,
        CMD_DIRECT,
        DIRECT_MARKER,
        0x01,
        0x02,
        0x00,
        message,
        count,
        0x00,
    ]
}

fn direct_packet(
    message: u8,
    colors: &[Rgb8],
) -> Result<OutputReport<MAX_REPORT_LEN>, ReportError> {
    let mut bytes = [0u8; MAX_REPORT_LEN];
    let header = direct_header(message, colors.len());
    bytes[..DIRECT_HEADER_LEN].copy_from_slice(&header);
    if !paint_colors(&mut bytes[DIRECT_HEADER_LEN..], colors) {
        return Err(ReportError::ColorCount {
            min: GA15DH_LED_COUNT,
            max: GA15DH_LED_COUNT,
            actual: colors.len(),
        });
    }
    Ok(OutputReport::from_array(bytes))
}

fn mode(name: &str, value: u8, color_mode: ModeColorMode, speed: bool) -> ModeDescription {
    ModeDescription {
        name: name.to_owned(),
        value: u32::from(value),
        color_mode,
        speed: speed.then(aura_speed),
        brightness: None,
    }
}

fn aura_speed() -> SpeedRange {
    SpeedRange {
        min: u32::from(SPEED_SLOW),
        max: u32::from(SPEED_FAST),
        current: u32::from(SPEED_NORMAL),
    }
}

fn led_names(zone: &str, count: usize) -> Vec<String> {
    (1..=count).map(|index| format!("{zone} {index}")).collect()
}
