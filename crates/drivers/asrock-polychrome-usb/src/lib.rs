#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription,
    Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport, OutputWriter,
};

pub const VENDOR_ID: u16 = 0x26CE;
pub const MOTHERBOARD_PRODUCT_ID: u16 = 0x01A2;
pub const DESKMINI_PRODUCT_ID: u16 = 0x01A6;
pub const OUTPUT_REPORT_LEN: usize = 65;
pub const INPUT_REPORT_LEN: usize = 64;
pub const SHORT_OUTPUT_REPORT_LEN: usize = 64;
pub const ZONE_SLOTS: usize = 8;
pub const ADDRESSABLE_MAX_LEDS: usize = 100;
pub const ZONE_UNAVAILABLE: u8 = 0x1E;

pub const MODE_OFF: u8 = 0x00;
pub const MODE_STATIC: u8 = 0x01;
pub const MODE_BREATHING: u8 = 0x02;
pub const MODE_STROBE: u8 = 0x03;
pub const MODE_SPECTRUM_CYCLE: u8 = 0x04;
pub const MODE_RANDOM: u8 = 0x05;
pub const MODE_MUSIC: u8 = 0x06;
pub const MODE_WAVE: u8 = 0x07;
pub const MODE_SPRING: u8 = 0x08;
pub const MODE_STACK: u8 = 0x09;
pub const MODE_CRAM: u8 = 0x0A;
pub const MODE_SCAN: u8 = 0x0B;
pub const MODE_NEON: u8 = 0x0C;
pub const MODE_WATER: u8 = 0x0D;
pub const MODE_RAINBOW: u8 = 0x0E;
pub const MODE_DIRECT: u8 = 0x0F;

pub const SPEED_SLOWEST: u8 = 0xFF;
pub const SPEED_DEFAULT: u8 = 0xE0;
pub const SPEED_FASTEST: u8 = 0x00;

const READ_ZONE_CONFIG: u8 = 0x11;
const READ_HEADER: u8 = 0x14;
const WRITE_HEADER: u8 = 0x15;
const SET_ZONE: u8 = 0x10;
const INITIAL_CHUNK: u8 = 0xE3;
const SEND_CHUNK: u8 = 0xE4;
const COMMIT: u8 = 0x12;
const LEDCOUNT_CFG: u8 = 0x02;
const RGSWAP_CFG: u8 = 0x03;

pub const ZONE_NAMES: [&str; ZONE_SLOTS] = [
    "RGB LED 1 Header",
    "RGB LED 2 Header",
    "Addressable Header 1",
    "Addressable Header 2",
    "PCH",
    "IO Cover",
    "PCB",
    "Addressable Header 3/Audio",
];

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    if endpoint.vendor_id != VENDOR_ID {
        return None;
    }
    match endpoint.product_id {
        MOTHERBOARD_PRODUCT_ID => Some(Model::Motherboard),
        DESKMINI_PRODUCT_ID => Some(Model::DeskMini),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Motherboard,
    DeskMini,
}

impl Model {
    #[must_use]
    pub const fn product_id(self) -> u16 {
        match self {
            Self::Motherboard => MOTHERBOARD_PRODUCT_ID,
            Self::DeskMini => DESKMINI_PRODUCT_ID,
        }
    }

    #[must_use]
    pub fn matcher(self) -> HidDeviceMatch {
        HidDeviceMatch {
            vendor_id: VENDOR_ID,
            product_id: self.product_id(),
            interface_number: None,
            usage_page: None,
            usage: None,
        }
    }

    #[must_use]
    pub const fn detector_name(self) -> &'static str {
        match self {
            Self::Motherboard => "ASRock Polychrome USB",
            Self::DeskMini => "ASRock Deskmini Addressable LED Strip",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ZoneKind {
    Fixed,
    Addressable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceInfo {
    pub zone_type: u8,
    pub num_leds: u8,
    pub rg_swap: bool,
    pub kind: ZoneKind,
}

impl DeviceInfo {
    #[must_use]
    pub fn name(self) -> &'static str {
        ZONE_NAMES
            .get(usize::from(self.zone_type))
            .copied()
            .unwrap_or("Unknown Device")
    }

    #[must_use]
    pub const fn leds_max(self) -> usize {
        match self.kind {
            ZoneKind::Addressable => ADDRESSABLE_MAX_LEDS,
            ZoneKind::Fixed => self.num_leds as usize,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ZoneState {
    pub mode: u8,
    pub zone_type: u8,
    pub speed: u8,
    pub color: Rgb8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Discovery {
    pub led_counts: [u8; ZONE_SLOTS],
    pub hardware_rg_swap_mask: u8,
    pub available_mask: u8,
    pub devices: Vec<DeviceInfo>,
    pub zones: Vec<ZoneState>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    ZoneIndex(usize),
    ZoneType(u8),
    LedCount { requested: usize, maximum: usize },
    ColorCount { expected: usize, actual: usize },
    UnsupportedMode(u8),
    EmptyTopology,
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZoneIndex(index) => write!(f, "ASRock Polychrome zone index {index} is invalid"),
            Self::ZoneType(zone) => write!(f, "ASRock Polychrome zone type {zone} is invalid"),
            Self::LedCount { requested, maximum } => {
                write!(
                    f,
                    "ASRock Polychrome LED count {requested} exceeds maximum {maximum}"
                )
            }
            Self::ColorCount { expected, actual } => write!(
                f,
                "ASRock Polychrome Direct requires exactly {expected} colors, got {actual}"
            ),
            Self::UnsupportedMode(mode) => {
                write!(f, "unsupported ASRock Polychrome mode 0x{mode:02X}")
            }
            Self::EmptyTopology => f.write_str("ASRock Polychrome topology has no available zones"),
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
            Self::Transport(error) => write!(f, "ASRock Polychrome HID transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short ASRock Polychrome HID write: expected {expected}, got {actual}"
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

fn write_exact<T: OutputWriter<OUTPUT_REPORT_LEN>>(
    io: &mut T,
    report: [u8; OUTPUT_REPORT_LEN],
) -> Result<(), ProtocolError<T::Error>> {
    let actual = io
        .write_output(&OutputReport::from_array(report))
        .map_err(ProtocolError::Transport)?;
    if actual != OUTPUT_REPORT_LEN {
        return Err(ProtocolError::ShortWrite {
            expected: OUTPUT_REPORT_LEN,
            actual,
        });
    }
    Ok(())
}

fn exchange<T, E>(
    io: &mut T,
    report: [u8; OUTPUT_REPORT_LEN],
) -> Result<[u8; INPUT_REPORT_LEN], ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + InputReader<INPUT_REPORT_LEN, Error = E>,
{
    write_exact(io, report)?;
    let mut response = [0; INPUT_REPORT_LEN];
    io.read_input(&mut response)
        .map_err(ProtocolError::Transport)?;
    Ok(response)
}

fn exchange_short<T, E>(
    io: &mut T,
    report: [u8; SHORT_OUTPUT_REPORT_LEN],
) -> Result<[u8; INPUT_REPORT_LEN], ProtocolError<E>>
where
    T: OutputWriter<SHORT_OUTPUT_REPORT_LEN, Error = E> + InputReader<INPUT_REPORT_LEN, Error = E>,
{
    let actual = io
        .write_output(&OutputReport::from_array(report))
        .map_err(ProtocolError::Transport)?;
    if actual != SHORT_OUTPUT_REPORT_LEN {
        return Err(ProtocolError::ShortWrite {
            expected: SHORT_OUTPUT_REPORT_LEN,
            actual,
        });
    }
    let mut response = [0; INPUT_REPORT_LEN];
    io.read_input(&mut response)
        .map_err(ProtocolError::Transport)?;
    Ok(response)
}

#[must_use]
pub fn header_read_report(config: u8) -> [u8; OUTPUT_REPORT_LEN] {
    let mut report = [0; OUTPUT_REPORT_LEN];
    report[1] = READ_HEADER;
    report[3] = config;
    report
}

#[must_use]
pub fn zone_read_report(zone_type: u8) -> [u8; OUTPUT_REPORT_LEN] {
    let mut report = [0; OUTPUT_REPORT_LEN];
    report[1] = READ_ZONE_CONFIG;
    report[3] = zone_type;
    report
}

fn devices_from_tables(
    led_counts: [u8; ZONE_SLOTS],
    hardware_rg_swap_mask: u8,
    available_mask: u8,
    settings_force_rg_swap_mask: u8,
) -> Vec<DeviceInfo> {
    (0..ZONE_SLOTS)
        .filter(|zone| led_counts[*zone] != ZONE_UNAVAILABLE && available_mask & (1 << zone) != 0)
        .map(|zone| DeviceInfo {
            zone_type: u8::try_from(zone).unwrap_or(0),
            num_leds: led_counts[zone],
            rg_swap: ((hardware_rg_swap_mask | settings_force_rg_swap_mask) & (1 << zone)) != 0,
            kind: if matches!(zone, 2 | 3 | 7) {
                ZoneKind::Addressable
            } else {
                ZoneKind::Fixed
            },
        })
        .collect()
}

fn parse_zone_state(response: &[u8; INPUT_REPORT_LEN], device: DeviceInfo) -> ZoneState {
    let raw_mode = response[4];
    let mode = if raw_mode != 0xE2 && raw_mode != 0xE3 && raw_mode < MODE_DIRECT {
        raw_mode
    } else {
        MODE_DIRECT
    };
    let raw = Rgb8::new(response[5], response[6], response[7]);
    let color = if device.rg_swap {
        raw
    } else {
        Rgb8::new(raw.g, raw.r, raw.b)
    };
    ZoneState {
        mode,
        zone_type: response[3],
        speed: response[8],
        color,
    }
}

/// Reads the three native header tables and every available zone configuration.
/// This intentionally does not reproduce the constructor's no-op RG-swap rewrite;
/// callers perform that mutation only after an explicit write guard.
///
/// # Errors
/// Returns HID transport or short-write failures.
pub fn discover<T, E>(
    io: &mut T,
    settings_force_rg_swap_mask: u8,
) -> Result<Discovery, ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E>
        + OutputWriter<SHORT_OUTPUT_REPORT_LEN, Error = E>
        + InputReader<INPUT_REPORT_LEN, Error = E>,
{
    let led_response = exchange(io, header_read_report(LEDCOUNT_CFG))?;
    let mut led_counts = [0; ZONE_SLOTS];
    led_counts.copy_from_slice(&led_response[4..12]);

    let swap_response = exchange(io, header_read_report(RGSWAP_CFG))?;
    let hardware_rg_swap_mask = swap_response[4];

    let mut availability_report = [0; SHORT_OUTPUT_REPORT_LEN];
    availability_report[1] = READ_HEADER;
    availability_report[3] = 0x01;
    let available_response = exchange_short(io, availability_report)?;
    let available_mask = available_response[4];

    let devices = devices_from_tables(
        led_counts,
        hardware_rg_swap_mask,
        available_mask,
        settings_force_rg_swap_mask,
    );
    let mut zones = Vec::with_capacity(devices.len());
    for device in &devices {
        let response = exchange(io, zone_read_report(device.zone_type))?;
        zones.push(parse_zone_state(&response, *device));
    }
    Ok(Discovery {
        led_counts,
        hardware_rg_swap_mask,
        available_mask,
        devices,
        zones,
    })
}

fn valid_mode(mode: u8) -> bool {
    mode <= MODE_DIRECT
}

/// Builds the native 65-byte per-zone effect report.
///
/// # Errors
/// Returns validation errors for invalid zone index or mode.
pub fn zone_report(
    devices: &[DeviceInfo],
    zone_index: usize,
    mode: u8,
    speed: u8,
    color: Rgb8,
    all_zones: bool,
) -> Result<[u8; OUTPUT_REPORT_LEN], InvalidSettings> {
    if !valid_mode(mode) {
        return Err(InvalidSettings::UnsupportedMode(mode));
    }
    let device = devices
        .get(zone_index)
        .ok_or(InvalidSettings::ZoneIndex(zone_index))?;
    let mut report = [0; OUTPUT_REPORT_LEN];
    report[1] = SET_ZONE;
    report[3] = device.zone_type;
    report[4] = mode;
    if device.rg_swap {
        report[5] = color.r;
        report[6] = color.g;
    } else {
        report[5] = color.g;
        report[6] = color.r;
    }
    report[7] = color.b;
    report[8] = speed;
    report[9] = 0xFF;
    report[16] = u8::from(all_zones);
    Ok(report)
}

/// Builds the native write-header packet.
///
/// # Errors
/// Returns an error when the payload exceeds the report.
pub fn header_write_report(
    config: u8,
    payload: &[u8],
) -> Result<[u8; OUTPUT_REPORT_LEN], InvalidSettings> {
    if payload.len() > OUTPUT_REPORT_LEN - 4 {
        return Err(InvalidSettings::ColorCount {
            expected: OUTPUT_REPORT_LEN - 4,
            actual: payload.len(),
        });
    }
    let mut report = [0; OUTPUT_REPORT_LEN];
    report[1] = WRITE_HEADER;
    report[3] = config;
    report[4..4 + payload.len()].copy_from_slice(payload);
    Ok(report)
}

/// Builds the native RG-swap header write.
#[must_use]
pub fn rg_swap_report(mask: u8) -> [u8; OUTPUT_REPORT_LEN] {
    let mut report = [0; OUTPUT_REPORT_LEN];
    report[1] = WRITE_HEADER;
    report[3] = RGSWAP_CFG;
    report[4] = mask;
    report
}

/// Builds the native configurable-zone-size header write.
///
/// # Errors
/// Returns validation errors for invalid/raw fixed zones or counts above 100.
pub fn zone_size_report(
    discovery: &Discovery,
    zone_type: u8,
    new_size: usize,
) -> Result<[u8; OUTPUT_REPORT_LEN], InvalidSettings> {
    let slot = usize::from(zone_type);
    if slot >= ZONE_SLOTS {
        return Err(InvalidSettings::ZoneType(zone_type));
    }
    let device = discovery
        .devices
        .iter()
        .find(|device| device.zone_type == zone_type)
        .ok_or(InvalidSettings::ZoneType(zone_type))?;
    if device.kind != ZoneKind::Addressable {
        return Err(InvalidSettings::ZoneType(zone_type));
    }
    if new_size > ADDRESSABLE_MAX_LEDS {
        return Err(InvalidSettings::LedCount {
            requested: new_size,
            maximum: ADDRESSABLE_MAX_LEDS,
        });
    }
    let mut counts = discovery.led_counts;
    counts[slot] = u8::try_from(new_size).map_err(|_| InvalidSettings::LedCount {
        requested: new_size,
        maximum: ADDRESSABLE_MAX_LEDS,
    })?;
    header_write_report(LEDCOUNT_CFG, &counts)
}

/// Builds the otherwise-unused native commit packet (`00 12 ...`).
#[must_use]
pub fn commit_report() -> [u8; OUTPUT_REPORT_LEN] {
    let mut report = [0; OUTPUT_REPORT_LEN];
    report[1] = COMMIT;
    report
}

fn direct_bytes(
    devices: &[DeviceInfo],
    zone_colors: &[Vec<Rgb8>],
) -> Result<Vec<u8>, InvalidSettings> {
    if devices.is_empty() {
        return Err(InvalidSettings::EmptyTopology);
    }
    if zone_colors.len() != devices.len() {
        return Err(InvalidSettings::ColorCount {
            expected: devices.len(),
            actual: zone_colors.len(),
        });
    }
    let mut combined = Vec::new();
    let mut max_led_count = 0_usize;
    for (device, colors) in devices.iter().zip(zone_colors) {
        if colors.len() > device.leds_max() {
            return Err(InvalidSettings::LedCount {
                requested: colors.len(),
                maximum: device.leds_max(),
            });
        }
        for color in colors {
            if device.rg_swap {
                combined.extend_from_slice(&[color.r, color.g, color.b]);
            } else {
                combined.extend_from_slice(&[color.g, color.r, color.b]);
            }
        }
        max_led_count += device.leds_max();
    }
    combined.resize((max_led_count + ZONE_SLOTS) * 3, 0);
    Ok(combined)
}

/// Serializes native Direct/Chroma chunks for all discovered zones.
///
/// # Errors
/// Returns topology, zone-count, or LED-bound validation errors.
pub fn direct_reports(
    devices: &[DeviceInfo],
    zone_colors: &[Vec<Rgb8>],
) -> Result<Vec<[u8; OUTPUT_REPORT_LEN]>, InvalidSettings> {
    let combined = direct_bytes(devices, zone_colors)?;
    let mut reports = Vec::new();
    let mut index = 0_usize;
    let mut first = true;
    while index < combined.len() {
        let mut report = [0; OUTPUT_REPORT_LEN];
        report[1] = SET_ZONE;
        report[3] = 0xFF;
        if first {
            report[4] = INITIAL_CHUNK;
            report[7] = 0xFF;
            report[64] = 0x65;
            let amount = (combined.len() - index).min(54);
            report[9..9 + amount].copy_from_slice(&combined[index..index + amount]);
            index += amount;
            first = false;
        } else {
            report[4] = SEND_CHUNK;
            report[64] = 0x65;
            let amount = (combined.len() - index).min(57);
            report[5..5 + amount].copy_from_slice(&combined[index..index + amount]);
            index += amount;
        }
        reports.push(report);
    }
    Ok(reports)
}

/// Applies one report and consumes the native 64-byte acknowledgement.
///
/// # Errors
/// Returns HID transport or short-write failures.
pub fn apply_report<T, E>(
    io: &mut T,
    report: [u8; OUTPUT_REPORT_LEN],
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + InputReader<INPUT_REPORT_LEN, Error = E>,
{
    let _ = exchange(io, report)?;
    Ok(())
}

/// Applies all Direct reports in order, consuming one acknowledgement after each.
///
/// # Errors
/// Returns validation, HID transport, or short-write failures.
pub fn apply_direct<T, E>(
    io: &mut T,
    devices: &[DeviceInfo],
    zone_colors: &[Vec<Rgb8>],
) -> Result<(), ProtocolError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + InputReader<INPUT_REPORT_LEN, Error = E>,
{
    for report in direct_reports(devices, zone_colors)? {
        apply_report(io, report)?;
    }
    Ok(())
}

#[must_use]
pub fn effective_rg_swap_mask(devices: &[DeviceInfo]) -> u8 {
    devices.iter().fold(0_u8, |mask, device| {
        if device.rg_swap {
            mask | (1 << device.zone_type)
        } else {
            mask
        }
    })
}

#[must_use]
pub fn description(mainboard: &str, devices: &[DeviceInfo]) -> ControllerDescription {
    let speed = Some(SpeedRange {
        min: u32::from(SPEED_SLOWEST),
        max: u32::from(SPEED_FASTEST),
        current: u32::from(SPEED_DEFAULT),
    });
    let modes = [
        ("Off", MODE_OFF, ModeColorMode::None, None),
        ("Static", MODE_STATIC, ModeColorMode::PerLed, None),
        ("Breathing", MODE_BREATHING, ModeColorMode::PerLed, speed),
        ("Strobe", MODE_STROBE, ModeColorMode::PerLed, speed),
        (
            "Spectrum Cycle",
            MODE_SPECTRUM_CYCLE,
            ModeColorMode::None,
            speed,
        ),
        ("Random", MODE_RANDOM, ModeColorMode::None, speed),
        // Pinned upstream accidentally pushes a second Random entry instead of Music.
        ("Random", MODE_RANDOM, ModeColorMode::None, None),
        ("Wave", MODE_WAVE, ModeColorMode::None, speed),
        ("Spring", MODE_SPRING, ModeColorMode::None, speed),
        ("Stack", MODE_STACK, ModeColorMode::None, speed),
        ("Cram", MODE_CRAM, ModeColorMode::None, speed),
        ("Scan", MODE_SCAN, ModeColorMode::None, speed),
        ("Neon", MODE_NEON, ModeColorMode::None, None),
        ("Water", MODE_WATER, ModeColorMode::None, speed),
        ("Rainbow", MODE_RAINBOW, ModeColorMode::None, speed),
        ("Direct", MODE_DIRECT, ModeColorMode::PerLed, None),
    ];
    ControllerDescription {
        name: format!("ASRock {mainboard}"),
        vendor: "ASRock".into(),
        description: "ASRock Polychrome USB Device".into(),
        device_type: DeviceType::Motherboard,
        modes: modes
            .into_iter()
            .map(|(name, value, color_mode, speed)| ModeDescription {
                name: name.into(),
                value: u32::from(value),
                color_mode,
                speed,
                brightness: None,
            })
            .collect(),
        zone_names: devices.iter().map(|device| device.name().into()).collect(),
        led_names: Vec::new(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::Arc;

    fn endpoint(vid: u16, pid: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"asrock"[..]),
            vid,
            pid,
            4,
            0xFF00,
            9,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detector_preserves_both_vid_pid_only_models() {
        assert_eq!(
            match_model(&endpoint(VENDOR_ID, MOTHERBOARD_PRODUCT_ID)),
            Some(Model::Motherboard)
        );
        assert_eq!(
            match_model(&endpoint(VENDOR_ID, DESKMINI_PRODUCT_ID)),
            Some(Model::DeskMini)
        );
        assert_eq!(match_model(&endpoint(0x26CF, MOTHERBOARD_PRODUCT_ID)), None);
    }

    #[derive(Debug, Default)]
    struct Fake {
        writes: Vec<[u8; OUTPUT_REPORT_LEN]>,
        short_writes: Vec<[u8; SHORT_OUTPUT_REPORT_LEN]>,
        reads: Vec<[u8; INPUT_REPORT_LEN]>,
    }

    impl OutputWriter<OUTPUT_REPORT_LEN> for Fake {
        type Error = io::Error;
        fn write_output(
            &mut self,
            report: &OutputReport<OUTPUT_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(OUTPUT_REPORT_LEN)
        }
    }

    impl InputReader<INPUT_REPORT_LEN> for Fake {
        type Error = io::Error;
        fn read_input(
            &mut self,
            report: &mut [u8; INPUT_REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            *report = self.reads.remove(0);
            Ok(INPUT_REPORT_LEN)
        }
    }

    impl OutputWriter<SHORT_OUTPUT_REPORT_LEN> for Fake {
        type Error = io::Error;
        fn write_output(
            &mut self,
            report: &OutputReport<SHORT_OUTPUT_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.short_writes.push(*report.as_bytes());
            Ok(SHORT_OUTPUT_REPORT_LEN)
        }
    }

    #[test]
    fn discovery_reads_tables_and_zone_config_in_native_order() {
        let mut leds = [0; INPUT_REPORT_LEN];
        leds[4..12].copy_from_slice(&[4, ZONE_UNAVAILABLE, 12, 0, 3, 2, 1, 20]);
        let mut swap = [0; INPUT_REPORT_LEN];
        swap[4] = 0b0001_0001;
        let mut available = [0; INPUT_REPORT_LEN];
        available[4] = 0b1001_0101;
        let mut z0 = [0; INPUT_REPORT_LEN];
        z0[3..9].copy_from_slice(&[0, MODE_BREATHING, 1, 2, 3, 0xE0]);
        let mut z2 = [0; INPUT_REPORT_LEN];
        z2[3..9].copy_from_slice(&[2, 0xE3, 4, 5, 6, 0xD0]);
        let mut z4 = [0; INPUT_REPORT_LEN];
        z4[3..9].copy_from_slice(&[4, MODE_STATIC, 7, 8, 9, 0xC0]);
        let mut z7 = [0; INPUT_REPORT_LEN];
        z7[3..9].copy_from_slice(&[7, MODE_RAINBOW, 10, 11, 12, 0xB0]);
        let mut io = Fake {
            reads: vec![leds, swap, available, z0, z2, z4, z7],
            ..Fake::default()
        };
        let found = discover(&mut io, 0).unwrap();
        assert_eq!(found.devices.len(), 4);
        assert_eq!(found.devices[1].kind, ZoneKind::Addressable);
        assert!(found.devices[0].rg_swap);
        assert_eq!(found.zones[1].mode, MODE_DIRECT);
        assert_eq!(found.zones[0].color, Rgb8::new(1, 2, 3));
        assert_eq!(&io.writes[0][..4], &[0, READ_HEADER, 0, LEDCOUNT_CFG]);
        assert_eq!(&io.short_writes[0][..4], &[0, READ_HEADER, 0, 1]);
        assert_eq!(&io.writes[2][..4], &[0, READ_ZONE_CONFIG, 0, 0]);
    }

    #[test]
    fn zone_packet_preserves_swap_speed_and_allzone_offset() {
        let devices = [DeviceInfo {
            zone_type: 2,
            num_leds: 5,
            rg_swap: false,
            kind: ZoneKind::Addressable,
        }];
        let report =
            zone_report(&devices, 0, MODE_BREATHING, 0xE0, Rgb8::new(1, 2, 3), true).unwrap();
        assert_eq!(&report[..10], &[0, 0x10, 0, 2, 2, 2, 1, 3, 0xE0, 0xFF]);
        assert_eq!(report[16], 1);
    }

    #[test]
    fn direct_chunks_preserve_initial_and_followup_layout_and_padding() {
        let devices = [DeviceInfo {
            zone_type: 2,
            num_leds: 2,
            rg_swap: false,
            kind: ZoneKind::Addressable,
        }];
        let reports =
            direct_reports(&devices, &[vec![Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]]).unwrap();
        assert!(reports.len() > 1);
        assert_eq!(
            &reports[0][..10],
            &[0, 0x10, 0, 0xFF, 0xE3, 0, 0, 0xFF, 0, 2]
        );
        assert_eq!(&reports[0][10..15], &[1, 3, 5, 4, 6]);
        assert_eq!(reports[0][64], 0x65);
        assert_eq!(&reports[1][..5], &[0, 0x10, 0, 0xFF, 0xE4]);
        assert_eq!(reports[1][64], 0x65);
    }

    #[test]
    fn config_writes_preserve_masks_counts_and_commit_packet() {
        let discovery = Discovery {
            led_counts: [1, 2, 3, 4, 5, 6, 7, 8],
            hardware_rg_swap_mask: 0,
            available_mask: 0xFF,
            devices: devices_from_tables([1, 2, 3, 4, 5, 6, 7, 8], 0, 0xFF, 0),
            zones: Vec::new(),
        };
        assert_eq!(&rg_swap_report(0xA5)[..5], &[0, 0x15, 0, 3, 0xA5]);
        let resized = zone_size_report(&discovery, 2, 99).unwrap();
        assert_eq!(&resized[3..12], &[2, 1, 2, 99, 4, 5, 6, 7, 8]);
        assert_eq!(&commit_report()[..3], &[0, 0x12, 0]);
    }

    #[test]
    fn model_preserves_native_duplicate_random_bug_and_zone_metadata() {
        let devices = devices_from_tables(
            [
                1,
                ZONE_UNAVAILABLE,
                12,
                ZONE_UNAVAILABLE,
                2,
                ZONE_UNAVAILABLE,
                ZONE_UNAVAILABLE,
                3,
            ],
            0,
            0x95,
            0,
        );
        let desc = description("B550", &devices);
        assert_eq!(desc.name, "ASRock B550");
        assert_eq!(desc.modes.len(), 16);
        assert_eq!(desc.modes[5].name, "Random");
        assert_eq!(desc.modes[6].name, "Random");
        assert_eq!(desc.modes[6].value, u32::from(MODE_RANDOM));
        assert_eq!(
            desc.zone_names,
            [
                "RGB LED 1 Header",
                "Addressable Header 1",
                "PCH",
                "Addressable Header 3/Audio"
            ]
        );
    }
}
