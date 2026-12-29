#![forbid(unsafe_code)]

pub mod serial;

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter};

pub const HIGH_SPEED_REPORT_LEN: usize = 1_025;
pub const FULL_SPEED_REPORT_LEN: usize = 65;
pub const FULL_SPEED_COLORS_PER_PACKET: usize = 21;
pub const FLAG_DELAY_MS: u64 = 8;
pub const FLAG1_CHANNEL: u8 = 15;
pub const FLAG2_CHANNEL: u8 = 31;
pub const MOS_TRIGGER_ZONE: usize = 26;
pub const MOS_TRIGGER_LED_COUNT: usize = 20;

const DEFAULT_MAP: [u8; 32] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31,
];
const CH32_MAP: [u8; 32] = [
    5, 4, 3, 2, 1, 0, 15, 14, 26, 27, 28, 29, 30, 31, 8, 9, 19, 18, 17, 16, 7, 6, 25, 24, 23, 22,
    21, 20, 13, 12, 11, 10,
];
const CH16_MAP: [u8; 32] = [
    19, 18, 17, 16, 24, 25, 26, 27, 20, 21, 22, 23, 31, 30, 29, 28, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9,
    10, 11, 12, 13, 14, 15,
];
const N16_MAP: [u8; 16] = [3, 2, 1, 0, 8, 9, 10, 11, 4, 5, 6, 7, 15, 14, 13, 12];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    HighSpeed,
    FullSpeed { interval: u8, swap_red_green: bool },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Nollie32,
    Nollie16,
    Nollie8,
    Nollie1,
    Nollie28_12,
    Nollie28L1,
    Nollie28L2,
    Nollie32Os2,
    Nollie16Os2,
    Nollie8Os2,
    Nollie1Os2,
    Nollie32Os2_1,
    Nollie16Os2_1,
    Nollie8Os2_1,
    Prism8Os2_1,
    Nollie1Os2_1,
}

impl Model {
    #[must_use]
    pub const fn vendor_id(self) -> u16 {
        match self {
            Self::Nollie32 | Self::Nollie16 => 0x3061,
            Self::Nollie8
            | Self::Nollie1
            | Self::Nollie28_12
            | Self::Nollie28L1
            | Self::Nollie28L2 => 0x16D2,
            _ => 0x16D5,
        }
    }

    #[must_use]
    pub const fn product_id(self) -> u16 {
        match self {
            Self::Nollie32 | Self::Nollie32Os2 => 0x4714,
            Self::Nollie16 | Self::Nollie16Os2 => 0x4716,
            Self::Nollie8 | Self::Nollie8Os2 => 0x1F01,
            Self::Nollie1 | Self::Nollie1Os2 => 0x1F11,
            Self::Nollie28_12 => 0x1616,
            Self::Nollie28L1 => 0x1617,
            Self::Nollie28L2 => 0x1618,
            Self::Nollie32Os2_1 => 0x2A32,
            Self::Nollie16Os2_1 => 0x2A16,
            Self::Nollie8Os2_1 => 0x2A08,
            Self::Prism8Os2_1 => 0x2C08,
            Self::Nollie1Os2_1 => 0x2A01,
        }
    }

    #[must_use]
    pub const fn interface_number(self) -> Option<i32> {
        match self {
            Self::Nollie32Os2_1 | Self::Nollie16Os2_1 => Some(0),
            Self::Nollie8Os2_1 | Self::Prism8Os2_1 | Self::Nollie1Os2_1 => Some(2),
            _ => None,
        }
    }

    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Nollie32 | Self::Nollie32Os2 | Self::Nollie32Os2_1 => 32,
            Self::Nollie16 | Self::Nollie16Os2 | Self::Nollie16Os2_1 => 16,
            Self::Nollie8
            | Self::Nollie28L1
            | Self::Nollie28L2
            | Self::Nollie8Os2
            | Self::Nollie8Os2_1
            | Self::Prism8Os2_1 => 8,
            Self::Nollie1 | Self::Nollie28_12 | Self::Nollie1Os2 | Self::Nollie1Os2_1 => 1,
        }
    }

    #[must_use]
    pub const fn max_leds_per_channel(self) -> usize {
        match self {
            Self::Nollie32
            | Self::Nollie16
            | Self::Nollie32Os2
            | Self::Nollie16Os2
            | Self::Nollie32Os2_1
            | Self::Nollie16Os2_1 => 256,
            Self::Nollie8 | Self::Nollie8Os2 | Self::Nollie8Os2_1 | Self::Prism8Os2_1 => 126,
            Self::Nollie1 | Self::Nollie1Os2 | Self::Nollie1Os2_1 => 630,
            Self::Nollie28_12 => 42,
            Self::Nollie28L1 | Self::Nollie28L2 => 525,
        }
    }

    #[must_use]
    pub const fn protocol(self) -> Protocol {
        match self {
            Self::Nollie32
            | Self::Nollie16
            | Self::Nollie32Os2
            | Self::Nollie16Os2
            | Self::Nollie32Os2_1
            | Self::Nollie16Os2_1 => Protocol::HighSpeed,
            Self::Nollie28_12 => Protocol::FullSpeed {
                interval: 2,
                swap_red_green: false,
            },
            Self::Nollie8 | Self::Nollie8Os2 | Self::Nollie8Os2_1 | Self::Prism8Os2_1 => {
                Protocol::FullSpeed {
                    interval: 6,
                    swap_red_green: true,
                }
            }
            Self::Nollie1 | Self::Nollie1Os2 | Self::Nollie1Os2_1 => Protocol::FullSpeed {
                interval: 30,
                swap_red_green: true,
            },
            Self::Nollie28L1 | Self::Nollie28L2 => Protocol::FullSpeed {
                interval: 25,
                swap_red_green: false,
            },
        }
    }

    #[must_use]
    pub fn channel_map(self) -> &'static [u8] {
        match self {
            Self::Nollie32 | Self::Nollie32Os2 | Self::Nollie32Os2_1 => &CH32_MAP,
            Self::Nollie16 => &CH16_MAP[..16],
            Self::Nollie16Os2 | Self::Nollie16Os2_1 => &N16_MAP,
            _ => &DEFAULT_MAP[..self.channels()],
        }
    }

    #[must_use]
    pub const fn legacy_mos_control(self) -> bool {
        matches!(self, Self::Nollie32)
    }

    #[must_use]
    pub const fn legacy_led_count_init(self) -> bool {
        matches!(self, Self::Nollie1)
    }

    #[must_use]
    pub const fn detector_name(self) -> &'static str {
        match self {
            Self::Nollie32 => "Nollie 32CH",
            Self::Nollie16 => "Nollie 16CH",
            Self::Nollie8 => "Nollie 8CH",
            Self::Nollie1 => "Nollie 1CH",
            Self::Nollie28_12 => "Nollie 28 12",
            Self::Nollie28L1 => "Nollie 28 L1",
            Self::Nollie28L2 => "Nollie 28 L2",
            Self::Nollie32Os2 => "Nollie 32_OS2",
            Self::Nollie16Os2 => "Nollie 16_OS2",
            Self::Nollie8Os2 => "Nollie 8_OS2",
            Self::Nollie1Os2 => "Nollie 1_OS2",
            Self::Nollie32Os2_1 => "Nollie 32_OS2_1",
            Self::Nollie16Os2_1 => "Nollie 16_OS2_1",
            Self::Nollie8Os2_1 => "Nollie 8_OS2_1",
            Self::Prism8Os2_1 => "Prism8 8_OS2_1",
            Self::Nollie1Os2_1 => "Nollie 1_OS2_1",
        }
    }
}

pub const ALL_MODELS: [Model; 16] = [
    Model::Nollie32,
    Model::Nollie16,
    Model::Nollie8,
    Model::Nollie1,
    Model::Nollie28_12,
    Model::Nollie28L1,
    Model::Nollie28L2,
    Model::Nollie32Os2,
    Model::Nollie16Os2,
    Model::Nollie8Os2,
    Model::Nollie1Os2,
    Model::Nollie32Os2_1,
    Model::Nollie16Os2_1,
    Model::Nollie8Os2_1,
    Model::Prism8Os2_1,
    Model::Nollie1Os2_1,
];

#[must_use]
pub fn matcher(model: Model) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: model.vendor_id(),
        product_id: model.product_id(),
        interface_number: model.interface_number(),
        usage_page: None,
        usage: None,
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    ALL_MODELS
        .into_iter()
        .find(|model| matcher(*model).matches(endpoint))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvalidZoneCount {
    pub expected: usize,
    pub actual: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvalidLedCount {
    pub zone: usize,
    pub max: usize,
    pub actual: usize,
}

#[derive(Debug, Eq, PartialEq)]
pub enum Error<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    WrongProtocol,
    InvalidZoneCount(InvalidZoneCount),
    InvalidLedCount(InvalidLedCount),
    InvalidZone(usize),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "Nollie HID transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short Nollie HID write: expected {expected}, wrote {actual}"
                )
            }
            Self::WrongProtocol => {
                f.write_str("Nollie transaction used with the wrong USB protocol")
            }
            Self::InvalidZoneCount(error) => write!(
                f,
                "Nollie model requires {} zones, got {}",
                error.expected, error.actual
            ),
            Self::InvalidLedCount(error) => write!(
                f,
                "Nollie zone {} supports at most {} LEDs, got {}",
                error.zone, error.max, error.actual
            ),
            Self::InvalidZone(zone) => write!(f, "Nollie zone {zone} is out of range"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {}

fn validate_zones(model: Model, zones: &[Vec<Rgb8>]) -> Result<(), Error<std::io::Error>> {
    if zones.len() != model.channels() {
        return Err(Error::InvalidZoneCount(InvalidZoneCount {
            expected: model.channels(),
            actual: zones.len(),
        }));
    }
    for (zone, colors) in zones.iter().enumerate() {
        if colors.len() > model.max_leds_per_channel() {
            return Err(Error::InvalidLedCount(InvalidLedCount {
                zone,
                max: model.max_leds_per_channel(),
                actual: colors.len(),
            }));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HighSpeedFrame {
    reports: Vec<(u8, OutputReport<HIGH_SPEED_REPORT_LEN>)>,
}

impl HighSpeedFrame {
    /// Builds the native sorted high-speed whole-controller transaction.
    ///
    /// # Errors
    /// Returns an error for a non-high-speed model or invalid zone/color counts.
    pub fn new(model: Model, zones: &[Vec<Rgb8>]) -> Result<Self, Error<std::io::Error>> {
        if model.protocol() != Protocol::HighSpeed {
            return Err(Error::WrongProtocol);
        }
        validate_zones(model, zones)?;
        let mut selected = Vec::new();
        for (zone, colors) in zones.iter().enumerate() {
            let physical = model.channel_map()[zone];
            if !colors.is_empty() || matches!(physical, FLAG1_CHANNEL | FLAG2_CHANNEL) {
                selected.push((physical, colors));
            }
        }
        selected.sort_unstable_by_key(|(physical, _)| *physical);
        let reports = selected
            .into_iter()
            .map(|(physical, colors)| (physical, high_speed_report(physical, colors)))
            .collect();
        Ok(Self { reports })
    }

    #[must_use]
    pub fn reports(&self) -> &[(u8, OutputReport<HIGH_SPEED_REPORT_LEN>)] {
        &self.reports
    }

    /// Applies every report in sorted physical-channel order.
    ///
    /// # Errors
    /// Returns transport or short-write failures.
    pub fn apply<W: OutputWriter<HIGH_SPEED_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), Error<W::Error>> {
        for (physical, report) in &self.reports {
            write_exact(writer, report)?;
            if matches!(*physical, FLAG1_CHANNEL | FLAG2_CHANNEL) {
                thread::sleep(Duration::from_millis(FLAG_DELAY_MS));
            }
        }
        Ok(())
    }
}

fn high_speed_report(channel: u8, colors: &[Rgb8]) -> OutputReport<HIGH_SPEED_REPORT_LEN> {
    let mut report = [0_u8; HIGH_SPEED_REPORT_LEN];
    report[1] = channel;
    report[2] = match channel {
        FLAG1_CHANNEL => 1,
        FLAG2_CHANNEL => 2,
        _ => 0,
    };
    let count = u16::try_from(colors.len()).expect("Nollie high-speed color count fits u16");
    let [high, low] = count.to_be_bytes();
    report[3] = high;
    report[4] = low;
    for (index, color) in colors.iter().enumerate() {
        let offset = 5 + index * 3;
        report[offset..offset + 3].copy_from_slice(&[color.g, color.r, color.b]);
    }
    OutputReport::from_array(report)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FullSpeedFrame {
    reports: Vec<OutputReport<FULL_SPEED_REPORT_LEN>>,
}

impl FullSpeedFrame {
    /// Builds the native full-speed whole-controller transaction including the final `FF` update.
    ///
    /// # Errors
    /// Returns an error for a high-speed model or invalid zone/color counts.
    pub fn new(model: Model, zones: &[Vec<Rgb8>]) -> Result<Self, Error<std::io::Error>> {
        let Protocol::FullSpeed {
            interval,
            swap_red_green,
        } = model.protocol()
        else {
            return Err(Error::WrongProtocol);
        };
        validate_zones(model, zones)?;
        let mut reports = Vec::new();
        for (zone, colors) in zones.iter().enumerate() {
            if colors.is_empty() {
                continue;
            }
            reports.extend(full_speed_zone_reports(
                zone.to_le_bytes()[0],
                interval,
                swap_red_green,
                colors,
            ));
        }
        reports.push(update_report());
        Ok(Self { reports })
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<FULL_SPEED_REPORT_LEN>] {
        &self.reports
    }

    /// Applies all packetized zone reports followed by the update report.
    ///
    /// # Errors
    /// Returns transport or short-write failures.
    pub fn apply<W: OutputWriter<FULL_SPEED_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), Error<W::Error>> {
        for report in &self.reports {
            write_exact(writer, report)?;
        }
        Ok(())
    }
}

fn full_speed_zone_reports(
    channel: u8,
    interval: u8,
    swap_red_green: bool,
    colors: &[Rgb8],
) -> Vec<OutputReport<FULL_SPEED_REPORT_LEN>> {
    colors
        .chunks(FULL_SPEED_COLORS_PER_PACKET)
        .enumerate()
        .map(|(packet, chunk)| {
            let mut report = [0_u8; FULL_SPEED_REPORT_LEN];
            let packet = u8::try_from(packet).expect("Nollie full-speed packet count fits u8");
            report[1] = packet.wrapping_add(channel.wrapping_mul(interval));
            for (index, color) in chunk.iter().enumerate() {
                let offset = 2 + index * 3;
                let bytes = if swap_red_green {
                    [color.g, color.r, color.b]
                } else {
                    [color.r, color.g, color.b]
                };
                report[offset..offset + 3].copy_from_slice(&bytes);
            }
            OutputReport::from_array(report)
        })
        .collect()
}

#[must_use]
pub fn update_report() -> OutputReport<FULL_SPEED_REPORT_LEN> {
    let mut report = [0_u8; FULL_SPEED_REPORT_LEN];
    report[1] = 0xFF;
    OutputReport::from_array(report)
}

/// Builds the legacy Nollie1 LED-count initialization report.
///
/// # Errors
/// Returns an error unless the model is the legacy `16D2:1F11` Nollie1 and all counts are in range.
pub fn led_count_init_report(
    model: Model,
    counts: &[usize],
) -> Result<OutputReport<FULL_SPEED_REPORT_LEN>, Error<std::io::Error>> {
    if !model.legacy_led_count_init() {
        return Err(Error::WrongProtocol);
    }
    if counts.len() != model.channels() {
        return Err(Error::InvalidZoneCount(InvalidZoneCount {
            expected: model.channels(),
            actual: counts.len(),
        }));
    }
    let mut report = [0_u8; FULL_SPEED_REPORT_LEN];
    report[1] = 0xFE;
    report[2] = 0x03;
    for (index, count) in counts.iter().copied().enumerate() {
        if count > model.max_leds_per_channel() {
            return Err(Error::InvalidLedCount(InvalidLedCount {
                zone: index,
                max: model.max_leds_per_channel(),
                actual: count,
            }));
        }
        let bytes = count.to_le_bytes();
        let low = bytes[0];
        let high = bytes[1];
        report[3 + index * 2] = low;
        report[4 + index * 2] = high;
    }
    Ok(OutputReport::from_array(report))
}

/// Builds the legacy Nollie32 MOS-control report.
///
/// # Errors
/// Returns an error unless the model is the legacy `3061:4714` Nollie32.
pub fn mos_report(
    model: Model,
    enabled: bool,
) -> Result<OutputReport<FULL_SPEED_REPORT_LEN>, Error<std::io::Error>> {
    if !model.legacy_mos_control() {
        return Err(Error::WrongProtocol);
    }
    let mut report = [0_u8; FULL_SPEED_REPORT_LEN];
    report[1] = 0x80;
    report[2] = u8::from(enabled);
    Ok(OutputReport::from_array(report))
}

/// Applies one 65-byte Nollie configuration/update report.
///
/// # Errors
/// Returns transport or short-write failures.
pub fn apply_full_speed_report<W: OutputWriter<FULL_SPEED_REPORT_LEN>>(
    writer: &mut W,
    report: &OutputReport<FULL_SPEED_REPORT_LEN>,
) -> Result<(), Error<W::Error>> {
    write_exact(writer, report)
}

/// Mirrors native zone-26 automatic MOS selection for the legacy Nollie32.
#[must_use]
pub const fn mos_enabled_for_zone_26(led_count: usize) -> bool {
    led_count <= MOS_TRIGGER_LED_COUNT
}

fn write_exact<const N: usize, W: OutputWriter<N>>(
    writer: &mut W,
    report: &OutputReport<N>,
) -> Result<(), Error<W::Error>> {
    let actual = writer.write_output(report).map_err(Error::Transport)?;
    if actual != N {
        return Err(Error::ShortWrite {
            expected: N,
            actual,
        });
    }
    Ok(())
}

#[must_use]
pub fn channel_name(channel: usize) -> String {
    match channel {
        28.. => format!("Channel EXT {}", channel + 1 - 28),
        22..=27 => format!("Channel GPU {}", channel + 1 - 22),
        16..=21 => format!("Channel ATX {}", channel + 1 - 16),
        _ => format!("Channel {}", channel + 1),
    }
}

#[must_use]
pub fn description(model: Model, name: &str) -> ControllerDescription {
    ControllerDescription {
        name: name.into(),
        vendor: "Nollie".into(),
        description: "Nollie Controller Device".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0xFFFF,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: (0..model.channels()).map(channel_name).collect(),
        led_names: Vec::new(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use super::*;

    fn endpoint(model: Model, interface: i32) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"nollie-test"[..]),
            model.vendor_id(),
            model.product_id(),
            interface,
            0,
            0,
            None,
            Some(Arc::from(model.detector_name())),
            Some(Arc::from("NOLLIE")),
        )
    }

    #[derive(Default)]
    struct Fake<const N: usize> {
        writes: Vec<[u8; N]>,
        short_by: usize,
    }

    impl<const N: usize> OutputWriter<N> for Fake<N> {
        type Error = io::Error;

        fn write_output(&mut self, report: &OutputReport<N>) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(N.saturating_sub(self.short_by))
        }
    }

    #[test]
    fn detector_table_preserves_all_sixteen_variants_and_interfaces() {
        assert_eq!(ALL_MODELS.len(), 16);
        for model in ALL_MODELS {
            let interface = model.interface_number().unwrap_or(7);
            assert_eq!(match_model(&endpoint(model, interface)), Some(model));
            if let Some(required) = model.interface_number() {
                assert_eq!(match_model(&endpoint(model, required + 1)), None);
            }
        }
    }

    #[test]
    fn model_shapes_and_channel_maps_match_native() {
        assert_eq!(
            (
                Model::Nollie32.channels(),
                Model::Nollie32.max_leds_per_channel()
            ),
            (32, 256)
        );
        assert_eq!(
            &Model::Nollie32.channel_map()[..8],
            &[5, 4, 3, 2, 1, 0, 15, 14]
        );
        assert_eq!(&Model::Nollie16.channel_map()[..4], &[19, 18, 17, 16]);
        assert_eq!(&Model::Nollie16Os2.channel_map()[..4], &[3, 2, 1, 0]);
        assert_eq!(
            (
                Model::Nollie1.channels(),
                Model::Nollie1.max_leds_per_channel()
            ),
            (1, 630)
        );
        assert_eq!(Model::Nollie28_12.max_leds_per_channel(), 42);
        assert_eq!(Model::Nollie28L1.max_leds_per_channel(), 525);
    }

    #[test]
    fn high_speed_frame_is_sorted_grb_big_endian_and_flagged() {
        let mut zones = vec![Vec::new(); 32];
        zones[0] = vec![Rgb8::new(1, 2, 3)]; // physical 5
        zones[6] = vec![Rgb8::new(4, 5, 6)]; // physical 15 flag1
        let frame = HighSpeedFrame::new(Model::Nollie32, &zones).unwrap();
        assert_eq!(frame.reports().len(), 3); // physical 15 and 31 flags are sent even when empty
        assert_eq!(frame.reports()[0].0, 5);
        assert_eq!(
            &frame.reports()[0].1.as_bytes()[1..8],
            &[5, 0, 0, 1, 2, 1, 3]
        );
        let flag1 = frame
            .reports()
            .iter()
            .find(|(channel, _)| *channel == 15)
            .unwrap();
        assert_eq!(flag1.1.as_bytes()[2], 1);
        let flag2 = frame
            .reports()
            .iter()
            .find(|(channel, _)| *channel == 31)
            .unwrap();
        assert_eq!(flag2.1.as_bytes()[2], 2);
    }

    #[test]
    fn full_speed_nollie8_chunks_swap_red_green_and_commit() {
        let mut zones = vec![Vec::new(); 8];
        zones[1] = vec![Rgb8::new(1, 2, 3); 22];
        let frame = FullSpeedFrame::new(Model::Nollie8, &zones).unwrap();
        assert_eq!(frame.reports().len(), 3);
        assert_eq!(frame.reports()[0].as_bytes()[1], 6);
        assert_eq!(&frame.reports()[0].as_bytes()[2..5], &[2, 1, 3]);
        assert_eq!(frame.reports()[1].as_bytes()[1], 7);
        assert_eq!(frame.reports()[2].as_bytes()[1], 0xFF);
    }

    #[test]
    fn full_speed_28_12_keeps_rgb_and_interval_two() {
        let zones = vec![vec![Rgb8::new(9, 8, 7); 22]];
        let frame = FullSpeedFrame::new(Model::Nollie28_12, &zones).unwrap();
        assert_eq!(frame.reports()[0].as_bytes()[1], 0);
        assert_eq!(&frame.reports()[0].as_bytes()[2..5], &[9, 8, 7]);
        assert_eq!(frame.reports()[1].as_bytes()[1], 1);
    }

    #[test]
    fn legacy_configuration_packets_are_exact() {
        let init = led_count_init_report(Model::Nollie1, &[630]).unwrap();
        assert_eq!(&init.as_bytes()[1..5], &[0xFE, 0x03, 0x76, 0x02]);
        let mos = mos_report(Model::Nollie32, false).unwrap();
        assert_eq!(&mos.as_bytes()[1..3], &[0x80, 0]);
        assert!(!mos_enabled_for_zone_26(21));
        assert!(mos_enabled_for_zone_26(20));
    }

    #[test]
    fn validation_rejects_wrong_shape_and_protocol() {
        assert!(HighSpeedFrame::new(Model::Nollie8, &vec![Vec::new(); 8]).is_err());
        assert!(FullSpeedFrame::new(Model::Nollie32, &vec![Vec::new(); 32]).is_err());
        let mut zones = vec![Vec::new(); 8];
        zones[0] = vec![Rgb8::BLACK; 127];
        assert!(FullSpeedFrame::new(Model::Nollie8, &zones).is_err());
    }

    #[test]
    fn exact_write_is_enforced() {
        let zones = vec![vec![Rgb8::new(1, 2, 3)]];
        let frame = FullSpeedFrame::new(Model::Nollie1, &zones).unwrap();
        let mut writer = Fake::<FULL_SPEED_REPORT_LEN> {
            short_by: 1,
            ..Default::default()
        };
        assert!(matches!(
            frame.apply(&mut writer),
            Err(Error::ShortWrite { .. })
        ));
    }

    #[test]
    fn metadata_uses_native_names_and_direct_mode() {
        assert_eq!(channel_name(0), "Channel 1");
        assert_eq!(channel_name(16), "Channel ATX 1");
        assert_eq!(channel_name(22), "Channel GPU 1");
        assert_eq!(channel_name(28), "Channel EXT 1");
        let device = description(Model::Nollie8, "Nollie 8CH");
        assert_eq!(device.vendor, "Nollie");
        assert_eq!(device.zone_names.len(), 8);
        assert_eq!(device.modes[0].value, 0xFFFF);
    }
}
