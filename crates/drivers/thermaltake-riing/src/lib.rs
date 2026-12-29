#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription,
    Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, TimedInputReader,
    write_exact,
};

pub const VID: u16 = 0x264A;
pub const LEGACY_REPORT_LEN: usize = 65;
pub const QUAD_REPORT_LEN: usize = 193;
pub const TRIO_REPORT_LEN: usize = 65;
pub const CHANNELS: usize = 5;
pub const LEGACY_MAX_LEDS: usize = 20;
pub const QUAD_MAX_LEDS: usize = 60;
pub const TRIO_MAX_LEDS: usize = 54;
pub const QUAD_KEEPALIVE: Duration = Duration::from_secs(3);
pub const LEGACY_TIMEOUT_MS: i32 = 100;
pub const QUAD_TRIO_TIMEOUT_MS: i32 = 250;
const TRIO_CHUNK_LEDS: usize = 19;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    Legacy,
    Quad,
    Trio,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Model {
    pub protocol: Protocol,
    pub product_id: u16,
}

pub const LEGACY_PIDS: [u16; 17] = [
    0x1FA5, 0x1FA6, 0x1FA7, 0x1FA8, 0x1FA9, 0x1FAA, 0x1FAB, 0x1FAC, 0x1FAD, 0x1FAE, 0x1FAF, 0x1FB0,
    0x1FB1, 0x1FB2, 0x1FB3, 0x1FB4, 0x1FB5,
];
pub const QUAD_PIDS: [u16; 18] = [
    0x2260, 0x2261, 0x2262, 0x2263, 0x2264, 0x2265, 0x2266, 0x2267, 0x2268, 0x2269, 0x226A, 0x226B,
    0x226C, 0x226D, 0x226E, 0x226F, 0x2270, 0x232B,
];
pub const TRIO_PIDS: [u16; 16] = [
    0x2135, 0x2136, 0x2137, 0x2138, 0x2139, 0x213A, 0x213B, 0x213C, 0x213D, 0x213E, 0x213F, 0x2141,
    0x2142, 0x2143, 0x2144, 0x2145,
];

#[must_use]
pub const fn matcher(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VID,
        product_id,
        interface_number: None,
        usage_page: None,
        usage: None,
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    if endpoint.vendor_id != VID {
        return None;
    }
    let protocol = if LEGACY_PIDS.contains(&endpoint.product_id) {
        Protocol::Legacy
    } else if QUAD_PIDS.contains(&endpoint.product_id) {
        Protocol::Quad
    } else if TRIO_PIDS.contains(&endpoint.product_id) {
        Protocol::Trio
    } else {
        return None;
    };
    Some(Model {
        protocol,
        product_id: endpoint.product_id,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum LegacyMode {
    Flow = 0x00,
    Spectrum = 0x04,
    Ripple = 0x08,
    Blink = 0x0C,
    Pulse = 0x10,
    Wave = 0x14,
    Direct = 0x18,
    Static = 0x19,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LegacySettings {
    pub mode: LegacyMode,
    pub speed: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Channel(usize),
    TooManyColors {
        protocol: Protocol,
        actual: usize,
        max: usize,
    },
    Speed(u8),
    EmptyTrio,
}
impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Channel(channel) => write!(f, "Thermaltake channel must be 0..4, got {channel}"),
            Self::TooManyColors {
                protocol,
                actual,
                max,
            } => {
                write!(
                    f,
                    "{protocol:?} supports at most {max} LEDs per channel, got {actual}"
                )
            }
            Self::Speed(speed) => write!(f, "Thermaltake effect speed must be 0..3, got {speed}"),
            Self::EmptyTrio => {
                f.write_str("Thermaltake Riing Trio ignores zero-length channel updates")
            }
        }
    }
}
impl std::error::Error for InvalidSettings {}

#[derive(Debug)]
pub enum ApplyError<E> {
    Settings(InvalidSettings),
    Write(ExactWriteError<E>),
    Read(E),
}
impl<E: fmt::Display> fmt::Display for ApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Settings(error) => write!(f, "invalid Thermaltake settings: {error}"),
            Self::Write(error) => write!(f, "Thermaltake HID write failed: {error}"),
            Self::Read(error) => write!(f, "Thermaltake HID acknowledgement failed: {error}"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for ApplyError<E> {}

#[must_use]
pub fn init_report<const N: usize>() -> OutputReport<N> {
    let mut bytes = [0; N];
    bytes[1] = 0xFE;
    bytes[2] = 0x33;
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn firmware_query_report() -> OutputReport<LEGACY_REPORT_LEN> {
    let mut bytes = [0; LEGACY_REPORT_LEN];
    bytes[1] = 0x33;
    bytes[2] = 0x50;
    OutputReport::from_array(bytes)
}

fn encode_grb(bytes: &mut [u8], colors: &[Rgb8]) {
    for (slot, color) in bytes
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(colors.iter().copied())
    {
        slot.copy_from_slice(&[color.g, color.r, color.b]);
    }
}

/// Builds one native legacy Riing channel report.
///
/// # Errors
/// Returns an error for an invalid channel, speed, or color count.
pub fn legacy_report(
    channel: usize,
    settings: LegacySettings,
    colors: &[Rgb8],
) -> Result<OutputReport<LEGACY_REPORT_LEN>, InvalidSettings> {
    if channel >= CHANNELS {
        return Err(InvalidSettings::Channel(channel));
    }
    if colors.len() > LEGACY_MAX_LEDS {
        return Err(InvalidSettings::TooManyColors {
            protocol: Protocol::Legacy,
            actual: colors.len(),
            max: LEGACY_MAX_LEDS,
        });
    }
    if settings.speed > 3 {
        return Err(InvalidSettings::Speed(settings.speed));
    }
    let mut bytes = [0; LEGACY_REPORT_LEN];
    bytes[1] = 0x32;
    bytes[2] = 0x52;
    bytes[3] = u8::try_from(channel + 1).unwrap_or(0);
    bytes[4] = settings.mode as u8 + (settings.speed & 0x03);
    encode_grb(&mut bytes[5..5 + colors.len() * 3], colors);
    Ok(OutputReport::from_array(bytes))
}

/// Builds one native Riing Quad channel report.
///
/// # Errors
/// Returns an error for an invalid channel or color count.
pub fn quad_report(
    channel: usize,
    colors: &[Rgb8],
) -> Result<OutputReport<QUAD_REPORT_LEN>, InvalidSettings> {
    if channel >= CHANNELS {
        return Err(InvalidSettings::Channel(channel));
    }
    if colors.len() > QUAD_MAX_LEDS {
        return Err(InvalidSettings::TooManyColors {
            protocol: Protocol::Quad,
            actual: colors.len(),
            max: QUAD_MAX_LEDS,
        });
    }
    let mut bytes = [0; QUAD_REPORT_LEN];
    bytes[1] = 0x32;
    bytes[2] = 0x52;
    bytes[3] = u8::try_from(channel + 1).unwrap_or(0);
    bytes[4] = 0x24;
    encode_grb(&mut bytes[5..5 + colors.len() * 3], colors);
    Ok(OutputReport::from_array(bytes))
}

/// Builds the native Riing Trio chunk sequence.
///
/// # Errors
/// Returns an error for an invalid channel or color count.
pub fn trio_reports(
    channel: usize,
    colors: &[Rgb8],
) -> Result<Vec<OutputReport<TRIO_REPORT_LEN>>, InvalidSettings> {
    if channel >= CHANNELS {
        return Err(InvalidSettings::Channel(channel));
    }
    if colors.is_empty() {
        return Err(InvalidSettings::EmptyTrio);
    }
    if colors.len() > TRIO_MAX_LEDS {
        return Err(InvalidSettings::TooManyColors {
            protocol: Protocol::Trio,
            actual: colors.len(),
            max: TRIO_MAX_LEDS,
        });
    }
    let count = colors.len().div_ceil(TRIO_CHUNK_LEDS).max(2);
    let mut reports = Vec::with_capacity(count);
    for chunk_index in 0..count {
        let mut bytes = [0; TRIO_REPORT_LEN];
        bytes[1] = 0x32;
        bytes[2] = 0x52;
        bytes[3] = u8::try_from(channel + 1).unwrap_or(0);
        bytes[4] = 0x24;
        bytes[5] = 0x03;
        bytes[6] = u8::try_from(chunk_index + 1).unwrap_or(0);
        bytes[7] = 0;
        let start = chunk_index * TRIO_CHUNK_LEDS;
        let end = colors.len().min(start + TRIO_CHUNK_LEDS);
        if start < end {
            encode_grb(&mut bytes[8..8 + (end - start) * 3], &colors[start..end]);
        }
        reports.push(OutputReport::from_array(bytes));
    }
    Ok(reports)
}

/// Performs the native initialization write and bounded acknowledgement read.
///
/// # Errors
/// Returns a transport or short-write error.
pub fn initialize<const N: usize, T, E>(io: &mut T, timeout_ms: i32) -> Result<(), ApplyError<E>>
where
    T: OutputWriter<N, Error = E> + TimedInputReader<N, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    write_exact(io, &init_report()).map_err(ApplyError::Write)?;
    let mut response = [0; N];
    io.read_input_timeout(&mut response, timeout_ms)
        .map_err(ApplyError::Read)?;
    Ok(())
}

/// Applies one legacy channel update and waits for the native acknowledgement.
///
/// # Errors
/// Returns settings or transport errors.
pub fn apply_legacy<T, E>(
    io: &mut T,
    channel: usize,
    settings: LegacySettings,
    colors: &[Rgb8],
) -> Result<(), ApplyError<E>>
where
    T: OutputWriter<LEGACY_REPORT_LEN, Error = E> + TimedInputReader<LEGACY_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let report = legacy_report(channel, settings, colors).map_err(ApplyError::Settings)?;
    write_exact(io, &report).map_err(ApplyError::Write)?;
    let mut response = [0; LEGACY_REPORT_LEN];
    io.read_input_timeout(&mut response, LEGACY_TIMEOUT_MS)
        .map_err(ApplyError::Read)?;
    Ok(())
}

/// Applies one Riing Quad direct channel update.
///
/// # Errors
/// Returns settings or transport errors.
pub fn apply_quad<W, E>(
    io: &mut W,
    channel: usize,
    colors: &[Rgb8],
) -> Result<OutputReport<QUAD_REPORT_LEN>, ApplyError<E>>
where
    W: OutputWriter<QUAD_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let report = quad_report(channel, colors).map_err(ApplyError::Settings)?;
    write_exact(io, &report).map_err(ApplyError::Write)?;
    Ok(report)
}

#[derive(Clone, Debug)]
pub struct QuadState {
    buffers: [[u8; QUAD_REPORT_LEN]; CHANNELS],
}

impl Default for QuadState {
    fn default() -> Self {
        let mut buffers = [[0; QUAD_REPORT_LEN]; CHANNELS];
        for buffer in &mut buffers {
            buffer[1] = 0x32;
            buffer[2] = 0x52;
        }
        Self { buffers }
    }
}

impl QuadState {
    /// Updates a Riing Quad channel while preserving native stale trailing bytes.
    ///
    /// # Errors
    /// Returns an error for an invalid channel or color count.
    pub fn update(
        &mut self,
        channel: usize,
        colors: &[Rgb8],
    ) -> Result<OutputReport<QUAD_REPORT_LEN>, InvalidSettings> {
        if channel >= CHANNELS {
            return Err(InvalidSettings::Channel(channel));
        }
        if colors.len() > QUAD_MAX_LEDS {
            return Err(InvalidSettings::TooManyColors {
                protocol: Protocol::Quad,
                actual: colors.len(),
                max: QUAD_MAX_LEDS,
            });
        }
        let buffer = &mut self.buffers[channel];
        buffer[3] = u8::try_from(channel + 1).unwrap_or(0);
        buffer[4] = 0x24;
        encode_grb(&mut buffer[5..5 + colors.len() * 3], colors);
        Ok(OutputReport::from_array(*buffer))
    }

    #[must_use]
    pub fn keepalive_reports(&self) -> [OutputReport<QUAD_REPORT_LEN>; CHANNELS] {
        self.buffers.map(OutputReport::from_array)
    }
}
/// Applies all native Riing Trio chunks for one channel.
///
/// # Errors
/// Returns settings or transport errors.
pub fn apply_trio<W, E>(io: &mut W, channel: usize, colors: &[Rgb8]) -> Result<(), ApplyError<E>>
where
    W: OutputWriter<TRIO_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let reports = trio_reports(channel, colors).map_err(ApplyError::Settings)?;
    for report in &reports {
        write_exact(io, report).map_err(ApplyError::Write)?;
    }
    Ok(())
}

fn legacy_modes() -> Vec<ModeDescription> {
    let speed = |current| {
        Some(SpeedRange {
            min: 3,
            max: 0,
            current,
        })
    };
    vec![
        ModeDescription {
            name: "Direct".into(),
            value: LegacyMode::Direct as u32,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        },
        ModeDescription {
            name: "Static".into(),
            value: LegacyMode::Static as u32,
            color_mode: ModeColorMode::ModeSpecific,
            speed: None,
            brightness: None,
        },
        ModeDescription {
            name: "Flow".into(),
            value: LegacyMode::Flow as u32,
            color_mode: ModeColorMode::None,
            speed: speed(2),
            brightness: None,
        },
        ModeDescription {
            name: "Spectrum".into(),
            value: LegacyMode::Spectrum as u32,
            color_mode: ModeColorMode::None,
            speed: speed(2),
            brightness: None,
        },
        ModeDescription {
            name: "Ripple".into(),
            value: LegacyMode::Ripple as u32,
            color_mode: ModeColorMode::PerLed,
            speed: speed(2),
            brightness: None,
        },
        ModeDescription {
            name: "Blink".into(),
            value: LegacyMode::Blink as u32,
            color_mode: ModeColorMode::PerLed,
            speed: speed(2),
            brightness: None,
        },
        ModeDescription {
            name: "Pulse".into(),
            value: LegacyMode::Pulse as u32,
            color_mode: ModeColorMode::PerLed,
            speed: speed(2),
            brightness: None,
        },
        ModeDescription {
            name: "Wave".into(),
            value: LegacyMode::Wave as u32,
            color_mode: ModeColorMode::PerLed,
            speed: speed(2),
            brightness: None,
        },
    ]
}

#[must_use]
pub fn description(protocol: Protocol, name: Option<&str>) -> ControllerDescription {
    let (controller_name, description, modes) = match protocol {
        Protocol::Legacy => (
            "Thermaltake Riing".to_owned(),
            "Thermaltake Riing Device",
            legacy_modes(),
        ),
        Protocol::Quad => (
            name.unwrap_or("Thermaltake Riing Quad").to_owned(),
            "Thermaltake Riing Quad Device",
            vec![ModeDescription {
                name: "Direct".into(),
                value: 0x24,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: None,
            }],
        ),
        Protocol::Trio => (
            "Thermaltake Trio".to_owned(),
            "Thermaltake Riing Trio Device",
            vec![ModeDescription {
                name: "Direct".into(),
                value: 0x24,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: None,
            }],
        ),
    };
    ControllerDescription {
        name: controller_name,
        vendor: "Thermaltake".into(),
        description: description.into(),
        device_type: DeviceType::Cooler,
        modes,
        zone_names: (1..=CHANNELS)
            .map(|index| format!("Thermaltake Fan Header {index}"))
            .collect(),
        led_names: Vec::new(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn endpoint(pid: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"x"[..]),
            VID,
            pid,
            7,
            0x1234,
            9,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detector_covers_all_native_pids_and_only_vendor() {
        for pid in LEGACY_PIDS {
            assert_eq!(
                match_model(&endpoint(pid)).unwrap().protocol,
                Protocol::Legacy
            );
        }
        for pid in QUAD_PIDS {
            assert_eq!(
                match_model(&endpoint(pid)).unwrap().protocol,
                Protocol::Quad
            );
        }
        for pid in TRIO_PIDS {
            assert_eq!(
                match_model(&endpoint(pid)).unwrap().protocol,
                Protocol::Trio
            );
        }
        let mut bad = endpoint(LEGACY_PIDS[0]);
        bad.vendor_id = 1;
        assert!(match_model(&bad).is_none());
        assert!(match_model(&endpoint(0xFFFF)).is_none());
    }

    #[test]
    fn legacy_packet_is_native_grb() {
        let report = legacy_report(
            2,
            LegacySettings {
                mode: LegacyMode::Wave,
                speed: 3,
            },
            &[Rgb8::new(0x11, 0x22, 0x33)],
        )
        .unwrap();
        assert_eq!(
            &report.as_bytes()[..8],
            &[0, 0x32, 0x52, 3, 0x17, 0x22, 0x11, 0x33]
        );
    }

    #[test]
    fn quad_packet_is_193_bytes_and_direct() {
        let report = quad_report(0, &[Rgb8::new(1, 2, 3); 60]).unwrap();
        assert_eq!(report.as_bytes().len(), 193);
        assert_eq!(&report.as_bytes()[..8], &[0, 0x32, 0x52, 1, 0x24, 2, 1, 3]);
        assert_eq!(&report.as_bytes()[182..185], &[2, 1, 3]);
    }

    #[test]
    fn trio_preserves_minimum_two_chunks_and_chunk_ids() {
        let one = trio_reports(4, &[Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(one.len(), 2);
        assert_eq!(
            &one[0].as_bytes()[..11],
            &[0, 0x32, 0x52, 5, 0x24, 3, 1, 0, 2, 1, 3]
        );
        assert_eq!(one[1].as_bytes()[6], 2);
        let max = trio_reports(0, &[Rgb8::BLACK; 54]).unwrap();
        assert_eq!(max.len(), 3);
        assert_eq!(
            [
                max[0].as_bytes()[6],
                max[1].as_bytes()[6],
                max[2].as_bytes()[6]
            ],
            [1, 2, 3]
        );
    }

    #[test]
    fn invalid_sizes_are_rejected() {
        assert!(
            legacy_report(
                5,
                LegacySettings {
                    mode: LegacyMode::Direct,
                    speed: 0
                },
                &[]
            )
            .is_err()
        );
        assert!(quad_report(0, &[Rgb8::BLACK; 61]).is_err());
        assert!(trio_reports(0, &[]).is_err());
        assert!(trio_reports(0, &[Rgb8::BLACK; 55]).is_err());
    }

    #[derive(Default)]
    struct Fake65 {
        writes: Vec<Vec<u8>>,
        reads: usize,
        short: bool,
    }
    impl OutputWriter<65> for Fake65 {
        type Error = std::io::Error;
        fn write_output(&mut self, report: &OutputReport<65>) -> Result<usize, Self::Error> {
            self.writes.push(report.as_bytes().to_vec());
            Ok(if self.short { 64 } else { 65 })
        }
    }
    impl TimedInputReader<65> for Fake65 {
        type Error = std::io::Error;
        fn read_input_timeout(
            &mut self,
            report: &mut [u8; 65],
            _timeout_ms: i32,
        ) -> Result<usize, Self::Error> {
            self.reads += 1;
            report.fill(0);
            Ok(0)
        }
    }

    #[test]
    fn legacy_requires_exact_write_then_native_timed_ack() {
        let mut io = Fake65::default();
        initialize::<65, _, _>(&mut io, LEGACY_TIMEOUT_MS).unwrap();
        apply_legacy(
            &mut io,
            0,
            LegacySettings {
                mode: LegacyMode::Direct,
                speed: 0,
            },
            &[Rgb8::BLACK],
        )
        .unwrap();
        assert_eq!((io.writes.len(), io.reads), (2, 2));
        io.short = true;
        assert!(matches!(
            apply_legacy(
                &mut io,
                0,
                LegacySettings {
                    mode: LegacyMode::Direct,
                    speed: 0
                },
                &[]
            ),
            Err(ApplyError::Write(ExactWriteError::ShortWrite { .. }))
        ));
    }

    #[test]
    fn metadata_preserves_five_dynamic_headers_and_modes() {
        let legacy = description(Protocol::Legacy, None);
        assert_eq!(legacy.zone_names.len(), 5);
        assert_eq!(
            legacy
                .modes
                .iter()
                .map(|mode| mode.name.as_str())
                .collect::<Vec<_>>(),
            vec![
                "Direct", "Static", "Flow", "Spectrum", "Ripple", "Blink", "Pulse", "Wave"
            ]
        );
        assert_eq!(
            description(Protocol::Quad, Some("TT Riing Quad")).name,
            "TT Riing Quad"
        );
    }
}
