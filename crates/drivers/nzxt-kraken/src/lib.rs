#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription,
    Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport, OutputWriter,
};

pub const VENDOR_ID: u16 = 0x1E71;
pub const X2_PRODUCT_ID: u16 = 0x170E;
pub const M2_PRODUCT_ID: u16 = 0x1715;
pub const REPORT_LEN: usize = 64;
pub const LED_COUNT: usize = 9;
pub const LOGO_LED_COUNT: usize = 1;
pub const RING_LED_COUNT: usize = 8;

pub const CHANNEL_SYNC: u8 = 0x00;
pub const CHANNEL_LOGO: u8 = 0x01;
pub const CHANNEL_RING: u8 = 0x02;

pub const MODE_FIXED: u8 = 0x00;
pub const MODE_FADING: u8 = 0x01;
pub const MODE_SPECTRUM: u8 = 0x02;
pub const MODE_MARQUEE: u8 = 0x03;
pub const MODE_COVER_MARQUEE: u8 = 0x04;
pub const MODE_ALTERNATING: u8 = 0x05;
pub const MODE_BREATHING: u8 = 0x06;
pub const MODE_PULSE: u8 = 0x07;
pub const MODE_TAI_CHI: u8 = 0x08;
pub const MODE_WATER_COOLER: u8 = 0x09;
pub const MODE_LOADING: u8 = 0x0A;
pub const MODE_WINGS: u8 = 0x0C;

pub const SPEED_SLOWEST: u8 = 0;
pub const SPEED_NORMAL: u8 = 2;
pub const SPEED_FASTEST: u8 = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    X2,
    M2,
}

impl Model {
    #[must_use]
    pub const fn product_id(self) -> u16 {
        match self {
            Self::X2 => X2_PRODUCT_ID,
            Self::M2 => M2_PRODUCT_ID,
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::X2 => "NZXT Kraken X2",
            Self::M2 => "NZXT Kraken M2",
        }
    }
}

#[must_use]
pub const fn matcher(model: Model) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VENDOR_ID,
        product_id: model.product_id(),
        interface_number: None,
        usage_page: None,
        usage: None,
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    [Model::X2, Model::M2]
        .into_iter()
        .find(|model| matcher(*model).matches(endpoint))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub liquid_temperature_c: f32,
    pub fan_speed_rpm: u16,
    pub pump_speed_rpm: u16,
    pub firmware_version: String,
}

impl Status {
    #[must_use]
    pub fn parse(report: &[u8; REPORT_LEN]) -> Self {
        let liquid_temperature_c = f32::from(report[1]) + f32::from(report[2]) * 0.1;
        let fan_speed_rpm = u16::from_be_bytes([report[3], report[4]]);
        let pump_speed_rpm = u16::from_be_bytes([report[5], report[6]]);
        let major = report[0x0B];
        let minor = u16::from_be_bytes([report[0x0C], report[0x0D]]);
        let patch = report[0x0E];
        Self {
            liquid_temperature_c,
            fan_speed_rpm,
            pump_speed_rpm,
            firmware_version: format!("{major}.{minor}.{patch}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    Right,
    Left,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Effect {
    pub mode: u8,
    pub speed: u8,
    pub direction: Direction,
    pub colors: Vec<Rgb8>,
}

#[derive(Debug)]
pub enum Error<E> {
    Transport(E),
    ShortRead { expected: usize, actual: usize },
    ShortWrite { expected: usize, actual: usize },
    TooManyColors(usize),
    InvalidSpeed(u8),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "NZXT Kraken HID transport failed: {error}"),
            Self::ShortRead { expected, actual } => {
                write!(
                    f,
                    "short NZXT Kraken status read: expected {expected}, got {actual}"
                )
            }
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short NZXT Kraken HID write: expected {expected}, got {actual}"
                )
            }
            Self::TooManyColors(actual) => {
                write!(
                    f,
                    "NZXT Kraken effect supports at most 9 colors, got {actual}"
                )
            }
            Self::InvalidSpeed(speed) => write!(f, "NZXT Kraken speed must be 0..=4, got {speed}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {}

/// Performs the exact native constructor status read and parses cooler metadata.
///
/// # Errors
/// Returns transport failures or a short input report.
pub fn read_status<T: InputReader<REPORT_LEN>>(io: &mut T) -> Result<Status, Error<T::Error>> {
    let mut report = [0_u8; REPORT_LEN];
    let actual = io.read_input(&mut report).map_err(Error::Transport)?;
    if actual != REPORT_LEN {
        return Err(Error::ShortRead {
            expected: REPORT_LEN,
            actual,
        });
    }
    Ok(Status::parse(&report))
}

fn logo_color(color: Rgb8) -> Rgb8 {
    Rgb8::new(color.g, color.r, color.b)
}

/// Serializes one native 64-byte Kraken effect report.
///
/// `sequence` is stored in the native CIS bits 5..7, preserving multi-color
/// mode-specific sequencing behavior.
///
/// # Errors
/// Rejects more than nine colors or a speed above the native maximum.
pub fn effect_report(
    channel: u8,
    effect: &Effect,
    sequence: u8,
) -> Result<[u8; REPORT_LEN], Error<std::convert::Infallible>> {
    if effect.colors.len() > LED_COUNT {
        return Err(Error::TooManyColors(effect.colors.len()));
    }
    if effect.speed > SPEED_FASTEST {
        return Err(Error::InvalidSpeed(effect.speed));
    }
    let mut report = [0_u8; REPORT_LEN];
    report[0] = 0x02;
    report[1] = 0x4C;
    report[2] = channel
        | if effect.direction == Direction::Left {
            1 << 4
        } else {
            0
        };
    report[3] = effect.mode;
    report[4] = effect.speed | ((sequence & 0x07) << 5);

    for (index, mut color) in effect.colors.iter().copied().enumerate() {
        if channel != CHANNEL_RING && index == 0 {
            color = logo_color(color);
        }
        let offset = 5 + index * 3;
        report[offset..offset + 3].copy_from_slice(&[color.r, color.g, color.b]);
    }
    Ok(report)
}

/// Applies one serialized effect report and requires a full 64-byte HID write.
///
/// # Errors
/// Returns validation, transport, or short-write failures.
pub fn apply_effect<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    channel: u8,
    effect: &Effect,
    sequence: u8,
) -> Result<(), Error<W::Error>> {
    let bytes = effect_report(channel, effect, sequence).map_err(|error| match error {
        Error::TooManyColors(value) => Error::TooManyColors(value),
        Error::InvalidSpeed(value) => Error::InvalidSpeed(value),
        _ => unreachable!(),
    })?;
    let actual = writer
        .write_output(&OutputReport::from_array(bytes))
        .map_err(Error::Transport)?;
    if actual != REPORT_LEN {
        return Err(Error::ShortWrite {
            expected: REPORT_LEN,
            actual,
        });
    }
    Ok(())
}

#[must_use]
pub const fn logo_supports(mode: u8) -> bool {
    matches!(
        mode,
        MODE_FIXED | MODE_FADING | MODE_SPECTRUM | MODE_BREATHING | MODE_PULSE
    )
}

#[must_use]
pub fn direct_updates(colors: &[Rgb8]) -> Option<Vec<(u8, Effect, u8)>> {
    if colors.len() != LED_COUNT {
        return None;
    }
    Some(vec![
        (
            CHANNEL_LOGO,
            Effect {
                mode: MODE_FIXED,
                speed: SPEED_NORMAL,
                direction: Direction::Right,
                colors: vec![colors[0]],
            },
            0,
        ),
        (
            CHANNEL_RING,
            Effect {
                mode: MODE_FIXED,
                speed: SPEED_NORMAL,
                direction: Direction::Right,
                colors: colors[1..].to_vec(),
            },
            0,
        ),
    ])
}

#[must_use]
pub fn description(model: Model) -> ControllerDescription {
    let speed = Some(SpeedRange {
        min: u32::from(SPEED_SLOWEST),
        max: u32::from(SPEED_FASTEST),
        current: u32::from(SPEED_NORMAL),
    });
    let mode =
        |name: &str, value: u8, color_mode: ModeColorMode, with_speed: bool| ModeDescription {
            name: name.into(),
            value: u32::from(value),
            color_mode,
            speed: with_speed.then_some(speed).flatten(),
            brightness: None,
        };
    let mut led_names = vec!["Logo LED".into()];
    led_names.extend((1..=RING_LED_COUNT).map(|index| format!("Ring LED {index}")));
    ControllerDescription {
        name: model.name().into(),
        vendor: "NZXT".into(),
        description: "NZXT Kraken X42/X52/X62/X72/M22".into(),
        device_type: DeviceType::Cooler,
        modes: vec![
            mode("Direct", MODE_FIXED, ModeColorMode::PerLed, false),
            mode("Fading", MODE_FADING, ModeColorMode::ModeSpecific, true),
            mode("Spectrum Cycle", MODE_SPECTRUM, ModeColorMode::None, true),
            mode("Marquee", MODE_MARQUEE, ModeColorMode::ModeSpecific, true),
            mode(
                "Cover Marquee",
                MODE_COVER_MARQUEE,
                ModeColorMode::ModeSpecific,
                true,
            ),
            mode(
                "Alternating",
                MODE_ALTERNATING,
                ModeColorMode::ModeSpecific,
                true,
            ),
            mode("Pulse", MODE_PULSE, ModeColorMode::ModeSpecific, true),
            mode(
                "Breathing",
                MODE_BREATHING,
                ModeColorMode::ModeSpecific,
                true,
            ),
            mode("Thai Chi", MODE_TAI_CHI, ModeColorMode::ModeSpecific, true),
            mode("Water Cooler", MODE_WATER_COOLER, ModeColorMode::None, true),
            mode("Loading", MODE_LOADING, ModeColorMode::ModeSpecific, false),
            mode("Wings", MODE_WINGS, ModeColorMode::ModeSpecific, true),
        ],
        zone_names: vec!["Logo".into(), "Ring".into()],
        led_names,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn detector_matches_both_native_products() {
        for model in [Model::X2, Model::M2] {
            let endpoint = HidEndpointInfo::new(
                Arc::from(&b"kraken"[..]),
                VENDOR_ID,
                model.product_id(),
                0,
                0,
                0,
                None,
                None,
                None,
            );
            assert_eq!(match_model(&endpoint), Some(model));
        }
    }

    #[test]
    fn status_parser_matches_native_offsets() {
        let mut report = [0_u8; REPORT_LEN];
        report[1] = 31;
        report[2] = 7;
        report[3..7].copy_from_slice(&[0x04, 0xD2, 0x09, 0xC4]);
        report[0x0B] = 5;
        report[0x0C] = 0x01;
        report[0x0D] = 0x2C;
        report[0x0E] = 9;
        let status = Status::parse(&report);
        assert!((status.liquid_temperature_c - 31.7).abs() < f32::EPSILON);
        assert_eq!(status.fan_speed_rpm, 1234);
        assert_eq!(status.pump_speed_rpm, 2500);
        assert_eq!(status.firmware_version, "5.300.9");
    }

    #[test]
    fn effect_packet_preserves_header_direction_sequence_and_logo_swap() {
        let report = effect_report(
            CHANNEL_LOGO,
            &Effect {
                mode: MODE_FADING,
                speed: 3,
                direction: Direction::Left,
                colors: vec![Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
            },
            2,
        )
        .unwrap();
        assert_eq!(&report[..5], &[0x02, 0x4C, 0x11, MODE_FADING, 0x43]);
        assert_eq!(&report[5..11], &[2, 1, 3, 4, 5, 6]);
    }

    #[test]
    fn ring_does_not_apply_logo_color_swap() {
        let report = effect_report(
            CHANNEL_RING,
            &Effect {
                mode: MODE_FIXED,
                speed: 2,
                direction: Direction::Right,
                colors: vec![Rgb8::new(1, 2, 3)],
            },
            0,
        )
        .unwrap();
        assert_eq!(&report[5..8], &[1, 2, 3]);
    }

    #[test]
    fn direct_update_splits_logo_and_ring_exactly() {
        let colors = [Rgb8::new(1, 2, 3); LED_COUNT];
        let updates = direct_updates(&colors).unwrap();
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].0, CHANNEL_LOGO);
        assert_eq!(updates[0].1.colors.len(), 1);
        assert_eq!(updates[1].0, CHANNEL_RING);
        assert_eq!(updates[1].1.colors.len(), 8);
    }

    #[test]
    fn model_shape_and_mode_order_match_native() {
        let model = description(Model::X2);
        assert_eq!(model.device_type, DeviceType::Cooler);
        assert_eq!(model.zone_names, ["Logo", "Ring"]);
        assert_eq!(model.led_names.len(), LED_COUNT);
        assert_eq!(model.modes.len(), 12);
        assert_eq!(model.modes[8].name, "Thai Chi");
        assert!(logo_supports(MODE_PULSE));
        assert!(!logo_supports(MODE_WINGS));
    }
}
