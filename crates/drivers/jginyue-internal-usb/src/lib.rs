#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    FeatureWriter, HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport, OutputWriter,
    send_feature,
};

pub const VENDOR_ID: u16 = 0x0416;
pub const PRODUCT_ID: u16 = 0xA125;
pub const OUTPUT_REPORT_LEN: usize = 16;
pub const INPUT_REPORT_LEN: usize = 16;
pub const FEATURE_REPORT_LEN: usize = 302;
pub const ZONE_COUNT: usize = 2;
pub const MAX_LEDS_PER_ZONE: usize = 100;
pub const WRITE_PACING_MS: u64 = 20;

pub const MODE_OFF: u8 = 0x10;
pub const MODE_STATIC: u8 = 0x11;
pub const MODE_BREATHING: u8 = 0x12;
pub const MODE_STROBE: u8 = 0x13;
pub const MODE_CYCLING: u8 = 0x14;
pub const MODE_RANDOM: u8 = 0x15;
pub const MODE_WAVE: u8 = 0x17;
pub const MODE_WATER: u8 = 0x19;
pub const MODE_DIRECT: u8 = 0x20;

pub const DIRECTION_RIGHT: u8 = 0;
pub const DIRECTION_LEFT: u8 = 1;

const GENERAL_COMMAND: u8 = 0x01;
const PER_LED_COMMAND: u8 = 0x04;
const LED_STRIPE_COMMAND: u8 = 0x05;
const MODE_SET_COMMAND: u8 = 0x06;
const GET_FIRMWARE: u8 = 0xA0;
const FIRMWARE_REPLY: u8 = 0x5A;

#[must_use]
pub fn matcher() -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VENDOR_ID,
        product_id: PRODUCT_ID,
        interface_number: None,
        usage_page: None,
        usage: None,
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    matcher().matches(endpoint)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Zone {
    Header1,
    Header2,
}

impl Zone {
    #[must_use]
    pub const fn wire(self) -> u8 {
        match self {
            Self::Header1 => 1,
            Self::Header2 => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ZoneConfig {
    pub led_count: u8,
    pub rg_swap: u8,
    pub direction: u8,
    pub direct_mode: bool,
    pub mode: u8,
    pub color: Rgb8,
    pub brightness: u8,
    pub speed: u8,
}

impl Default for ZoneConfig {
    fn default() -> Self {
        Self {
            led_count: 0,
            rg_swap: 1,
            direction: DIRECTION_RIGHT,
            direct_mode: false,
            mode: MODE_STATIC,
            color: Rgb8::new(0xFF, 0xFF, 0xFF),
            brightness: 0xFF,
            speed: 0x80,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    LedCount(usize),
    RgSwap(u8),
    Direction(u8),
    Mode(u8),
    ColorCount { expected: usize, actual: usize },
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LedCount(count) => write!(f, "JGINYUE headers support 0..=100 LEDs, got {count}"),
            Self::RgSwap(value) => write!(f, "JGINYUE RG swap must be 0 or 1, got {value}"),
            Self::Direction(value) => write!(f, "JGINYUE direction must be 0 or 1, got {value}"),
            Self::Mode(value) => write!(f, "unsupported JGINYUE mode 0x{value:02X}"),
            Self::ColorCount { expected, actual } => write!(
                f,
                "JGINYUE Direct expects exactly {expected} colors for the configured header, got {actual}"
            ),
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
            Self::Transport(error) => write!(f, "JGINYUE HID transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short JGINYUE HID write: expected {expected}, got {actual}"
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

fn write_exact<W: OutputWriter<OUTPUT_REPORT_LEN>>(
    io: &mut W,
    bytes: [u8; OUTPUT_REPORT_LEN],
) -> Result<(), ProtocolError<W::Error>> {
    let actual = io
        .write_output(&OutputReport::from_array(bytes))
        .map_err(ProtocolError::Transport)?;
    if actual != OUTPUT_REPORT_LEN {
        return Err(ProtocolError::ShortWrite {
            expected: OUTPUT_REPORT_LEN,
            actual,
        });
    }
    Ok(())
}

#[must_use]
pub fn firmware_request() -> [u8; OUTPUT_REPORT_LEN] {
    let mut report = [0; OUTPUT_REPORT_LEN];
    report[0] = GENERAL_COMMAND;
    report[1] = GET_FIRMWARE;
    report
}

#[must_use]
pub fn parse_firmware(response: &[u8; INPUT_REPORT_LEN]) -> Option<String> {
    (response[0] == GENERAL_COMMAND && response[1] == FIRMWARE_REPLY)
        .then(|| format!("{}.{}", response[2], response[3]))
}

/// Performs the native firmware lifecycle: one 16-byte output write and one blocking 16-byte read.
/// Invalid response signatures map to the native empty firmware string.
///
/// # Errors
/// Returns transport or short-write failures.
pub fn query_firmware<T, E>(io: &mut T) -> Result<String, ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + InputReader<INPUT_REPORT_LEN, Error = E>,
{
    write_exact(io, firmware_request())?;
    let mut response = [0; INPUT_REPORT_LEN];
    io.read_input(&mut response)
        .map_err(ProtocolError::Transport)?;
    Ok(parse_firmware(&response).unwrap_or_default())
}

fn validate_config(config: ZoneConfig) -> Result<(), InvalidSettings> {
    if usize::from(config.led_count) > MAX_LEDS_PER_ZONE {
        return Err(InvalidSettings::LedCount(usize::from(config.led_count)));
    }
    if config.rg_swap > 1 {
        return Err(InvalidSettings::RgSwap(config.rg_swap));
    }
    if config.direction > 1 {
        return Err(InvalidSettings::Direction(config.direction));
    }
    Ok(())
}

/// Builds the native 16-byte header configuration report.
///
/// # Errors
/// Returns an error for invalid LED count, RG-swap, or direction fields.
pub fn stripe_report(
    zone: Zone,
    config: ZoneConfig,
) -> Result<[u8; OUTPUT_REPORT_LEN], InvalidSettings> {
    validate_config(config)?;
    let mut report = [0; OUTPUT_REPORT_LEN];
    report[0] = LED_STRIPE_COMMAND;
    report[1] = zone.wire();
    report[2] = config.led_count;
    report[3] = config.rg_swap;
    report[4] = config.direction;
    report[5] = u8::from(config.direct_mode);
    Ok(report)
}

/// Builds the native 16-byte hardware-mode report.
///
/// # Errors
/// Returns an error for invalid settings or unsupported mode values.
pub fn mode_report(
    zone: Zone,
    config: ZoneConfig,
) -> Result<[u8; OUTPUT_REPORT_LEN], InvalidSettings> {
    validate_config(config)?;
    if !matches!(
        config.mode,
        MODE_OFF
            | MODE_STATIC
            | MODE_BREATHING
            | MODE_STROBE
            | MODE_CYCLING
            | MODE_RANDOM
            | MODE_WAVE
            | MODE_WATER
    ) {
        return Err(InvalidSettings::Mode(config.mode));
    }
    let mut report = [0; OUTPUT_REPORT_LEN];
    report[0] = MODE_SET_COMMAND;
    report[1] = zone.wire();
    report[2] = config.mode;
    report[3] = config.color.r;
    report[4] = config.color.g;
    report[5] = config.color.b;
    report[6] = config.brightness;
    report[7] = config.speed;
    Ok(report)
}

/// Builds the native 302-byte per-LED Direct feature report.
///
/// # Errors
/// Returns an error for invalid header settings or a color count different from the configured LED count.
pub fn direct_report(
    zone: Zone,
    config: ZoneConfig,
    colors: &[Rgb8],
) -> Result<[u8; FEATURE_REPORT_LEN], InvalidSettings> {
    validate_config(config)?;
    let expected = usize::from(config.led_count);
    if colors.len() != expected {
        return Err(InvalidSettings::ColorCount {
            expected,
            actual: colors.len(),
        });
    }
    let mut report = [0; FEATURE_REPORT_LEN];
    report[0] = PER_LED_COMMAND;
    report[1] = zone.wire();
    for (index, color) in colors.iter().enumerate() {
        let offset = 2 + index * 3;
        report[offset] = color.r;
        report[offset + 1] = color.g;
        report[offset + 2] = color.b;
    }
    Ok(report)
}

/// Applies the native hardware-effect transaction: stripe configuration, 20 ms pacing, then mode.
///
/// # Errors
/// Returns validation, transport, or short-write failures.
pub fn apply_mode<T: OutputWriter<OUTPUT_REPORT_LEN>>(
    io: &mut T,
    zone: Zone,
    mut config: ZoneConfig,
) -> Result<(), ProtocolError<T::Error>> {
    config.direct_mode = false;
    write_exact(io, stripe_report(zone, config)?)?;
    thread::sleep(Duration::from_millis(WRITE_PACING_MS));
    write_exact(io, mode_report(zone, config)?)
}

/// Applies Direct RGB. If the prior mode was not Direct, the native stripe enable report is sent first.
///
/// # Errors
/// Returns validation, transport, or short-write failures.
pub fn apply_direct<T, E>(
    io: &mut T,
    zone: Zone,
    mut config: ZoneConfig,
    colors: &[Rgb8],
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + FeatureWriter<FEATURE_REPORT_LEN, Error = E>,
{
    if config.mode != MODE_DIRECT {
        config.mode = MODE_DIRECT;
        config.direct_mode = true;
        write_exact(io, stripe_report(zone, config)?)?;
    }
    let report = OutputReport::from_array(direct_report(zone, config, colors)?);
    send_feature(io, &report).map_err(ProtocolError::Transport)
}

/// Applies a manually configured header size using the native stripe report.
///
/// # Errors
/// Returns validation, transport, or short-write failures.
pub fn apply_zone_size<T: OutputWriter<OUTPUT_REPORT_LEN>>(
    io: &mut T,
    zone: Zone,
    led_count: usize,
    mut config: ZoneConfig,
) -> Result<(), ProtocolError<T::Error>> {
    if led_count > MAX_LEDS_PER_ZONE {
        return Err(InvalidSettings::LedCount(led_count).into());
    }
    config.led_count = u8::try_from(led_count)
        .map_err(|_| ProtocolError::InvalidSettings(InvalidSettings::LedCount(led_count)))?;
    write_exact(io, stripe_report(zone, config)?)
}

#[must_use]
pub fn description(mainboard: &str) -> ControllerDescription {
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
        ("Off", MODE_OFF, ModeColorMode::None, None, None),
        (
            "Static",
            MODE_STATIC,
            ModeColorMode::ModeSpecific,
            None,
            None,
        ),
        (
            "Breathing",
            MODE_BREATHING,
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Strobe",
            MODE_STROBE,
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
        ("Wave", MODE_WAVE, ModeColorMode::None, speed, None),
        ("Water", MODE_WATER, ModeColorMode::None, speed, brightness),
        ("Direct", MODE_DIRECT, ModeColorMode::PerLed, None, None),
    ];
    ControllerDescription {
        name: format!("JGINYUE {mainboard}"),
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
        zone_names: vec![
            "Addressable RGB Header 1".into(),
            "Addressable RGB Header 2".into(),
        ],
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

    fn endpoint(vid: u16, pid: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"jginyue-test"[..]),
            vid,
            pid,
            7,
            0xFF00,
            1,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detector_preserves_vid_pid_only_matching() {
        assert!(matches(&endpoint(VENDOR_ID, PRODUCT_ID)));
        assert!(!matches(&endpoint(0x0417, PRODUCT_ID)));
        assert!(!matches(&endpoint(VENDOR_ID, 0xA126)));
    }

    #[test]
    fn firmware_query_and_parser_match_native_wire_image() {
        assert_eq!(&firmware_request()[..4], &[0x01, 0xA0, 0, 0]);
        let mut valid = [0; INPUT_REPORT_LEN];
        valid[..4].copy_from_slice(&[0x01, 0x5A, 3, 14]);
        assert_eq!(parse_firmware(&valid).as_deref(), Some("3.14"));
        valid[1] = 0;
        assert_eq!(parse_firmware(&valid), None);
    }

    #[test]
    fn stripe_mode_and_direct_reports_are_exact() {
        let config = ZoneConfig {
            led_count: 2,
            rg_swap: 1,
            direction: 1,
            mode: MODE_BREATHING,
            color: Rgb8::new(0x11, 0x22, 0x33),
            brightness: 0x44,
            speed: 0x55,
            ..ZoneConfig::default()
        };
        let stripe = stripe_report(Zone::Header2, config).unwrap();
        assert_eq!(&stripe[..6], &[0x05, 2, 2, 1, 1, 0]);
        let mode = mode_report(Zone::Header2, config).unwrap();
        assert_eq!(&mode[..8], &[0x06, 2, 0x12, 0x11, 0x22, 0x33, 0x44, 0x55]);
        let direct = direct_report(
            Zone::Header1,
            config,
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        )
        .unwrap();
        assert_eq!(&direct[..8], &[0x04, 1, 1, 2, 3, 4, 5, 6]);
        assert!(direct[8..].iter().all(|byte| *byte == 0));
    }

    #[derive(Debug, Default)]
    struct FakeIo {
        writes: Vec<Vec<u8>>,
        reads: Vec<[u8; INPUT_REPORT_LEN]>,
    }

    impl OutputWriter<OUTPUT_REPORT_LEN> for FakeIo {
        type Error = io::Error;
        fn write_output(
            &mut self,
            report: &OutputReport<OUTPUT_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(report.as_bytes().to_vec());
            Ok(OUTPUT_REPORT_LEN)
        }
    }

    impl InputReader<INPUT_REPORT_LEN> for FakeIo {
        type Error = io::Error;
        fn read_input(
            &mut self,
            report: &mut [u8; INPUT_REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            let value = self.reads.remove(0);
            *report = value;
            Ok(INPUT_REPORT_LEN)
        }
    }

    impl FeatureWriter<FEATURE_REPORT_LEN> for FakeIo {
        type Error = io::Error;
        fn send_feature_report(
            &mut self,
            report: &OutputReport<FEATURE_REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.writes.push(report.as_bytes().to_vec());
            Ok(())
        }
    }

    #[test]
    fn lifecycle_and_direct_enable_are_preserved() {
        let mut reply = [0; INPUT_REPORT_LEN];
        reply[..4].copy_from_slice(&[1, 0x5A, 1, 9]);
        let mut io = FakeIo {
            reads: vec![reply],
            ..FakeIo::default()
        };
        assert_eq!(query_firmware(&mut io).unwrap(), "1.9");
        let config = ZoneConfig {
            led_count: 1,
            ..ZoneConfig::default()
        };
        apply_direct(&mut io, Zone::Header1, config, &[Rgb8::new(7, 8, 9)]).unwrap();
        assert_eq!(&io.writes[0][..2], &[1, 0xA0]);
        assert_eq!(&io.writes[1][..6], &[5, 1, 1, 1, 0, 1]);
        assert_eq!(&io.writes[2][..5], &[4, 1, 7, 8, 9]);
    }

    #[test]
    fn bounds_and_model_shape_are_preserved() {
        let config = ZoneConfig {
            led_count: 101,
            ..ZoneConfig::default()
        };
        assert!(stripe_report(Zone::Header1, config).is_err());
        let description = description("B760M");
        assert_eq!(description.name, "JGINYUE B760M");
        assert_eq!(description.zone_names.len(), 2);
        assert_eq!(
            description
                .modes
                .iter()
                .map(|mode| mode.value)
                .collect::<Vec<_>>(),
            vec![0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x17, 0x19, 0x20]
        );
    }
}
