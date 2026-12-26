#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    FeatureReader, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport,
};

pub const GROUP_COUNT: usize = 5;
pub const MAX_LED_COUNT: usize = 400;
pub const HEADER_SIZE: usize = 80;
pub const GROUP_DATA_SIZE: usize = 96;
pub const COMMAND_REPORT_LEN: usize = 31;
pub const END_REPORT_LEN: usize = 13;
pub const CH1_LEN: usize = 4096;
pub const CH2_LEN: usize = 64;
pub const CH3_LEN: usize = 512;
pub const CH4_LEN: usize = 1200;
pub const CH5_LEN: usize = 2048;
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x0BDA,
    product_id: 0x9209,
    interface_number: None,
    usage_page: Some(0xFF00),
    usage: Some(0x0001),
};

const SET_PREFIX: [u8; COMMAND_REPORT_LEN] = [
    0x56, 0x53, 0x42, 0x43, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10, 0xE3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0,
];
const GET_PREFIX: [u8; COMMAND_REPORT_LEN] = [
    0x56, 0x53, 0x42, 0x43, 0x78, 0x56, 0x34, 0x12, 0, 0, 0, 0, 0x80, 0, 0x10, 0xE2, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
const END_PREFIX: [u8; END_REPORT_LEN] = [0x58, 0x53, 0x42, 0x53, 0, 0, 0, 0, 0, 0, 0, 0, 0];

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Direct = 0,
    Static = 1,
    Blink = 2,
    Breathing = 3,
    Spectrum = 4,
    Scroll = 5,
    RainbowScroll = 6,
    RunningWater = 7,
    Sliding = 8,
    NewtonCradle = 9,
    Meteor = 10,
    RainbowSliding = 11,
    RainbowFadeSliding = 12,
    WideSliding = 13,
    ZigZag = 16,
    StarryNight = 17,
    Stack = 18,
}

impl Mode {
    pub const ALL: [Self; 17] = [
        Self::Direct,
        Self::Static,
        Self::Blink,
        Self::Breathing,
        Self::Spectrum,
        Self::Scroll,
        Self::RainbowScroll,
        Self::RunningWater,
        Self::Sliding,
        Self::WideSliding,
        Self::RainbowSliding,
        Self::RainbowFadeSliding,
        Self::NewtonCradle,
        Self::Meteor,
        Self::ZigZag,
        Self::StarryNight,
        Self::Stack,
    ];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Direct => "Direct",
            Self::Static => "Static",
            Self::Blink => "Blink",
            Self::Breathing => "Breathing",
            Self::Spectrum => "Spectrum",
            Self::Scroll => "Scroll",
            Self::RainbowScroll => "Rainbow Scroll",
            Self::RunningWater => "Running Water",
            Self::Sliding => "Sliding",
            Self::WideSliding => "Wide Sliding",
            Self::RainbowSliding => "Rainbow Sliding",
            Self::RainbowFadeSliding => "Rainbow Fade Sliding",
            Self::NewtonCradle => "Newton Cradle",
            Self::Meteor => "Meteor",
            Self::ZigZag => "ZigZag",
            Self::StarryNight => "Starry Night",
            Self::Stack => "Stack",
        }
    }

    #[must_use]
    pub const fn speed_exposed(self) -> bool {
        !matches!(self, Self::Direct | Self::Static | Self::Stack)
    }

    #[must_use]
    pub const fn color_mode(self) -> ModeColorMode {
        match self {
            Self::Direct => ModeColorMode::PerLed,
            Self::Spectrum
            | Self::RainbowScroll
            | Self::RainbowSliding
            | Self::RainbowFadeSliding => ModeColorMode::None,
            _ => ModeColorMode::ModeSpecific,
        }
    }

    #[must_use]
    pub const fn color_range(self) -> (usize, usize) {
        match self {
            Self::Direct
            | Self::Spectrum
            | Self::RainbowScroll
            | Self::RainbowSliding
            | Self::RainbowFadeSliding => (0, 0),
            Self::Static | Self::StarryNight => (1, 1),
            _ => (1, 2),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectSettings {
    pub speed: u8,
    pub brightness: u8,
    pub direction_right: bool,
    pub random_color: bool,
}

impl Default for EffectSettings {
    fn default() -> Self {
        Self {
            speed: 50,
            brightness: 255,
            direction_right: false,
            random_color: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Group(usize),
    Speed(u8),
    ColorCount {
        min: usize,
        max: usize,
        actual: usize,
    },
    LedCount(usize),
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Group(group) => write!(f, "Realtek ARGB group must be 0..=4, got {group}"),
            Self::Speed(speed) => write!(f, "Realtek ARGB speed must be 1..=100, got {speed}"),
            Self::ColorCount { min, max, actual } => {
                write!(
                    f,
                    "Realtek ARGB mode expects {min}..={max} colors, got {actual}"
                )
            }
            Self::LedCount(count) => {
                write!(f, "Realtek ARGB LED count must be 1..=400, got {count}")
            }
        }
    }
}
impl std::error::Error for InvalidSettings {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GroupState {
    bytes: [u8; GROUP_DATA_SIZE],
}

impl GroupState {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; GROUP_DATA_SIZE]) -> Self {
        Self { bytes }
    }

    /// Builds the native group-state mutation for one hardware effect.
    ///
    /// # Errors
    /// Returns an error for invalid speed or mode-specific color count.
    pub fn effect(
        mut self,
        mode: Mode,
        colors: &[Rgb8],
        settings: EffectSettings,
    ) -> Result<Self, InvalidSettings> {
        if mode.speed_exposed() && !(1..=100).contains(&settings.speed) {
            return Err(InvalidSettings::Speed(settings.speed));
        }
        let (min, max) = mode.color_range();
        if colors.len() < min || colors.len() > max {
            return Err(InvalidSettings::ColorCount {
                min,
                max,
                actual: colors.len(),
            });
        }
        let cycle = if matches!(mode, Mode::Static | Mode::Stack) {
            0
        } else {
            interpolate_cycle(settings.speed)
        };
        self.bytes[0..2].copy_from_slice(&u16::from(mode as u8).to_le_bytes());
        self.bytes[2..4].copy_from_slice(&cycle.to_le_bytes());
        self.bytes[4..8].fill(0);
        if let Some(color) = colors.first() {
            self.bytes[8..12].copy_from_slice(&[color.r, color.g, color.b, 0]);
        }
        if let Some(color) = colors.get(1) {
            self.bytes[12..16].copy_from_slice(&[color.r, color.g, color.b, 0]);
        }
        let subcmd: i32 = i32::from(settings.direction_right || settings.random_color);
        self.bytes[16..20].copy_from_slice(&subcmd.to_le_bytes());
        Ok(self)
    }

    #[must_use]
    pub const fn bytes(&self) -> &[u8; GROUP_DATA_SIZE] {
        &self.bytes
    }
}

#[must_use]
pub fn interpolate_cycle(speed: u8) -> u16 {
    let speed = u32::from(speed.min(100));
    let value = 10_000_u32.saturating_sub((9_800_u32 * speed) / 100);
    u16::try_from(value).unwrap_or(10_000)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IoCommand {
    pub command: [u8; COMMAND_REPORT_LEN],
    pub data: Vec<u8>,
    pub report_id: u8,
    pub report_len: usize,
    pub read_offset: usize,
    pub is_read: bool,
}

impl IoCommand {
    #[must_use]
    pub fn read(
        mut command: [u8; COMMAND_REPORT_LEN],
        data_len: usize,
        read_offset: usize,
    ) -> Self {
        let (report_id, report_len) = channel(data_len);
        set_len(&mut command, data_len);
        Self {
            command,
            data: vec![0; data_len],
            report_id,
            report_len,
            read_offset,
            is_read: true,
        }
    }

    #[must_use]
    pub fn write(mut command: [u8; COMMAND_REPORT_LEN], data: &[u8]) -> Self {
        let (report_id, report_len) = channel(data.len());
        if let Some(first) = data.first() {
            command[4] = *first;
        }
        set_len(&mut command, data.len());
        Self {
            command,
            data: data.to_vec(),
            report_id,
            report_len,
            read_offset: 0,
            is_read: false,
        }
    }
}

fn set_len(command: &mut [u8; COMMAND_REPORT_LEN], len: usize) {
    let len = u32::try_from(len).unwrap_or(u32::MAX).to_le_bytes();
    command[8..12].copy_from_slice(&len);
    command[27..31].copy_from_slice(&len);
}

#[must_use]
pub const fn channel(data_len: usize) -> (u8, usize) {
    if data_len <= CH2_LEN {
        (0x59, CH2_LEN)
    } else if data_len <= CH3_LEN {
        (0x5A, CH3_LEN)
    } else if data_len <= CH4_LEN {
        (0x5B, CH4_LEN)
    } else if data_len <= CH5_LEN {
        (0x5C, CH5_LEN)
    } else {
        (0x57, CH1_LEN)
    }
}

#[derive(Debug)]
pub enum ProtocolError<E> {
    Transport(E),
    ShortRead(usize),
    ResponseRange,
}
impl<E: fmt::Display> fmt::Display for ProtocolError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "Realtek HID transport failed: {e}"),
            Self::ShortRead(n) => write!(f, "Realtek HID response was too short: {n} bytes"),
            Self::ResponseRange => f.write_str("Realtek HID response offset exceeds report size"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for ProtocolError<E> {}

pub trait RealtekIo<E>:
    FeatureWriter<COMMAND_REPORT_LEN, Error = E>
    + FeatureReader<END_REPORT_LEN, Error = E>
    + FeatureWriter<CH2_LEN, Error = E>
    + FeatureReader<CH2_LEN, Error = E>
    + FeatureWriter<CH3_LEN, Error = E>
    + FeatureReader<CH3_LEN, Error = E>
    + FeatureWriter<CH4_LEN, Error = E>
    + FeatureReader<CH4_LEN, Error = E>
    + FeatureWriter<CH5_LEN, Error = E>
    + FeatureReader<CH5_LEN, Error = E>
    + FeatureWriter<CH1_LEN, Error = E>
    + FeatureReader<CH1_LEN, Error = E>
where
    E: std::error::Error + Send + Sync + 'static,
{
}

impl<T, E> RealtekIo<E> for T
where
    E: std::error::Error + Send + Sync + 'static,
    T: FeatureWriter<COMMAND_REPORT_LEN, Error = E>
        + FeatureReader<END_REPORT_LEN, Error = E>
        + FeatureWriter<CH2_LEN, Error = E>
        + FeatureReader<CH2_LEN, Error = E>
        + FeatureWriter<CH3_LEN, Error = E>
        + FeatureReader<CH3_LEN, Error = E>
        + FeatureWriter<CH4_LEN, Error = E>
        + FeatureReader<CH4_LEN, Error = E>
        + FeatureWriter<CH5_LEN, Error = E>
        + FeatureReader<CH5_LEN, Error = E>
        + FeatureWriter<CH1_LEN, Error = E>
        + FeatureReader<CH1_LEN, Error = E>,
{
}

/// Executes one native three-stage Realtek feature-report exchange.
///
/// # Errors
/// Returns transport errors, short reads, or invalid response ranges.
pub fn execute<IO, E>(io: &mut IO, op: &IoCommand) -> Result<Vec<u8>, ProtocolError<E>>
where
    IO: RealtekIo<E>,
    E: std::error::Error + Send + Sync + 'static,
{
    FeatureWriter::<COMMAND_REPORT_LEN>::send_feature_report(
        io,
        &OutputReport::from_array(op.command),
    )
    .map_err(ProtocolError::Transport)?;
    let result = match op.report_len {
        CH2_LEN => transfer::<CH2_LEN, _, _>(io, op),
        CH3_LEN => transfer::<CH3_LEN, _, _>(io, op),
        CH4_LEN => transfer::<CH4_LEN, _, _>(io, op),
        CH5_LEN => transfer::<CH5_LEN, _, _>(io, op),
        _ => transfer::<CH1_LEN, _, _>(io, op),
    }?;
    let mut end = END_PREFIX;
    let read = FeatureReader::<END_REPORT_LEN>::get_feature_report(io, &mut end)
        .map_err(ProtocolError::Transport)?;
    if read == 0 {
        return Err(ProtocolError::ShortRead(read));
    }
    Ok(result)
}

fn transfer<const N: usize, IO, E>(io: &mut IO, op: &IoCommand) -> Result<Vec<u8>, ProtocolError<E>>
where
    IO: FeatureWriter<N, Error = E> + FeatureReader<N, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let mut report = [0_u8; N];
    report[..op.data.len()].copy_from_slice(&op.data);
    report[0] = op.report_id;
    if op.is_read {
        let read = FeatureReader::<N>::get_feature_report(io, &mut report)
            .map_err(ProtocolError::Transport)?;
        let end = op
            .read_offset
            .checked_add(op.data.len())
            .ok_or(ProtocolError::ResponseRange)?;
        if read < end || end > N {
            return Err(ProtocolError::ShortRead(read));
        }
        Ok(report[op.read_offset..end].to_vec())
    } else {
        FeatureWriter::<N>::send_feature_report(io, &OutputReport::from_array(report))
            .map_err(ProtocolError::Transport)?;
        Ok(Vec::new())
    }
}

#[must_use]
pub fn command_get_support() -> IoCommand {
    let mut c = GET_PREFIX;
    c[19] = 0xCC;
    c[20] = 0x04;
    c[21] = 6;
    IoCommand::read(c, 1, 0)
}
#[must_use]
pub fn command_firmware() -> IoCommand {
    let mut c = GET_PREFIX;
    c[19] = 0xA5;
    IoCommand::read(c, 20, 0)
}
#[must_use]
pub fn command_header_read() -> IoCommand {
    let mut c = GET_PREFIX;
    c[19] = 0xCC;
    c[20] = 0x02;
    IoCommand::read(c, HEADER_SIZE, 0)
}
/// Builds the native group read command.
///
/// # Errors
/// Returns [`InvalidSettings::Group`] for a group outside `0..=4`.
pub fn command_group_read(group: usize) -> Result<IoCommand, InvalidSettings> {
    if group >= GROUP_COUNT {
        return Err(InvalidSettings::Group(group));
    }
    let mut c = GET_PREFIX;
    c[19] = 0xCC;
    c[20] = 0x02;
    let off = u32::try_from(HEADER_SIZE + GROUP_DATA_SIZE * group)
        .unwrap_or(0)
        .to_le_bytes();
    c[23..27].copy_from_slice(&off);
    Ok(IoCommand::read(c, GROUP_DATA_SIZE, 0))
}
#[must_use]
pub fn command_write_unlock() -> IoCommand {
    let mut c = GET_PREFIX;
    c[19] = 0x92;
    c[23..27].copy_from_slice(&0xAC00_4000_u32.to_le_bytes());
    IoCommand::read(c, 96, 0)
}
/// Builds the native app/FW ownership command.
///
/// # Errors
/// Returns [`InvalidSettings::Group`] for a group outside `0..=4`.
pub fn command_app_control(group: usize, app: bool) -> Result<IoCommand, InvalidSettings> {
    if group >= GROUP_COUNT {
        return Err(InvalidSettings::Group(group));
    }
    let mut c = SET_PREFIX;
    c[19] = 0x4C;
    c[20] = 1;
    c[21] = u8::from(app);
    c[22] = u8::try_from(group).unwrap_or(0);
    Ok(IoCommand::write(c, &[u8::from(app)]))
}
#[must_use]
pub fn command_header_write(header: &[u8; HEADER_SIZE]) -> IoCommand {
    let mut c = SET_PREFIX;
    c[19] = 0x4C;
    c[20] = 2;
    IoCommand::write(c, header)
}
/// Builds the native group-state write command.
///
/// # Errors
/// Returns [`InvalidSettings::Group`] for a group outside `0..=4`.
pub fn command_group_write(
    group: usize,
    data: &[u8; GROUP_DATA_SIZE],
) -> Result<IoCommand, InvalidSettings> {
    if group >= GROUP_COUNT {
        return Err(InvalidSettings::Group(group));
    }
    let mut c = SET_PREFIX;
    c[19] = 0x4C;
    c[20] = 2;
    let off = u32::try_from(HEADER_SIZE + GROUP_DATA_SIZE * group)
        .unwrap_or(0)
        .to_le_bytes();
    c[23..27].copy_from_slice(&off);
    Ok(IoCommand::write(c, data))
}
/// Builds a native Direct-mode RGB payload.
///
/// # Errors
/// Returns an error for an invalid group or a color count outside `1..=400`.
pub fn command_direct(group: usize, colors: &[Rgb8]) -> Result<IoCommand, InvalidSettings> {
    if group >= GROUP_COUNT {
        return Err(InvalidSettings::Group(group));
    }
    if colors.is_empty() || colors.len() > MAX_LED_COUNT {
        return Err(InvalidSettings::LedCount(colors.len()));
    }
    let mut c = SET_PREFIX;
    c[19] = 0x4C;
    c[20] = 3;
    c[21] = 6;
    c[22] = u8::try_from(group).unwrap_or(0);
    let n = u32::try_from(colors.len()).unwrap_or(0).to_le_bytes();
    c[23..27].copy_from_slice(&n);
    let mut data = Vec::with_capacity(colors.len() * 3);
    for color in colors {
        data.extend_from_slice(&[color.r, color.g, color.b]);
    }
    Ok(IoCommand::write(c, &data))
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn parse_firmware(data: &[u8]) -> Option<String> {
    if data.len() < 20 {
        return None;
    }
    let word = |i| u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
    Some(format!("{}.{}.{}.{}", word(0), word(4), word(8), word(16)))
}

#[must_use]
pub fn zone_topology(header: &[u8; HEADER_SIZE], custled: &[u8; 16]) -> Vec<(usize, usize, bool)> {
    let fixed = custled[4];
    let enabled = custled[5];
    let mut out = Vec::new();
    for group in 0..GROUP_COUNT {
        if enabled & (1 << group) == 0 {
            continue;
        }
        let p = 32 + group * 2;
        let n = usize::from(u16::from_le_bytes([header[p], header[p + 1]]));
        out.push((group, n, fixed & (1 << group) != 0));
    }
    out
}

#[must_use]
pub fn description(brightness: u8, zones: &[(usize, usize, bool)]) -> ControllerDescription {
    let modes = Mode::ALL
        .into_iter()
        .map(|m| ModeDescription {
            name: m.name().into(),
            value: u32::from(m as u8),
            color_mode: m.color_mode(),
            speed: m.speed_exposed().then_some(SpeedRange {
                min: 1,
                max: 100,
                current: 50,
            }),
            brightness: Some(BrightnessRange {
                min: 0,
                max: 255,
                current: brightness,
            }),
        })
        .collect();
    let zone_names = (0..zones.len())
        .map(|i| format!("strip {}", i + 1))
        .collect();
    let led_names = zones
        .iter()
        .enumerate()
        .flat_map(|(i, (_, n, _))| (0..*n).map(move |j| format!("strip {}  led_{}", i + 1, j + 1)))
        .collect();
    ControllerDescription {
        name: "Realtek ARGB Device".into(),
        vendor: "Realtek".into(),
        description: "Realtek ARGB Device".into(),
        device_type: DeviceType::LedStrip,
        modes,
        zone_names,
        led_names,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrustygb_driver_api::HidEndpointInfo;
    use std::{io, sync::Arc};

    #[test]
    fn matcher_is_exact() {
        let e = HidEndpointInfo::new(
            Arc::from(&b"x"[..]),
            0x0BDA,
            0x9209,
            3,
            0xFF00,
            1,
            None,
            None,
            None,
        );
        assert!(matches(&e));
        let bad = HidEndpointInfo::new(
            Arc::from(&b"x"[..]),
            0x0BDA,
            0x9209,
            3,
            0xFF00,
            2,
            None,
            None,
            None,
        );
        assert!(!matches(&bad));
    }
    #[test]
    fn channel_boundaries() {
        assert_eq!(channel(64), (0x59, 64));
        assert_eq!(channel(65), (0x5A, 512));
        assert_eq!(channel(513), (0x5B, 1200));
        assert_eq!(channel(1201), (0x5C, 2048));
        assert_eq!(channel(2049), (0x57, 4096));
    }
    #[test]
    fn write_moves_payload_zero_into_header() {
        let mut c = SET_PREFIX;
        c[19] = 0x4C;
        let op = IoCommand::write(c, &[0xAA, 1, 2]);
        assert_eq!(op.command[4], 0xAA);
        assert_eq!(&op.command[8..12], &3u32.to_le_bytes());
    }
    #[test]
    fn effect_layout_and_cycle() {
        let base = GroupState::from_bytes([0; 96]);
        let s = EffectSettings {
            speed: 50,
            brightness: 1,
            direction_right: true,
            random_color: false,
        };
        let g = base
            .effect(
                Mode::Sliding,
                &[Rgb8 { r: 1, g: 2, b: 3 }, Rgb8 { r: 4, g: 5, b: 6 }],
                s,
            )
            .unwrap();
        assert_eq!(&g.bytes()[0..4], &[8, 0, 0xEC, 0x13]);
        assert_eq!(&g.bytes()[8..16], &[1, 2, 3, 0, 4, 5, 6, 0]);
        assert_eq!(&g.bytes()[16..20], &1i32.to_le_bytes());
    }
    #[test]
    fn topology_and_model() {
        let mut h = [0u8; 80];
        h[32..34].copy_from_slice(&12u16.to_le_bytes());
        h[34..36].copy_from_slice(&5u16.to_le_bytes());
        let mut c = [0u8; 16];
        c[4] = 1;
        c[5] = 3;
        let z = zone_topology(&h, &c);
        assert_eq!(z, vec![(0, 12, true), (1, 5, false)]);
        let d = description(77, &z);
        assert_eq!(d.modes.len(), 17);
        assert_eq!(d.led_names.len(), 17);
    }
    #[derive(Default)]
    struct Fake {
        reads: Vec<Vec<u8>>,
        writes: Vec<Vec<u8>>,
    }
    macro_rules! fw {
        ($n:expr) => {
            impl FeatureWriter<$n> for Fake {
                type Error = io::Error;
                fn send_feature_report(&mut self, r: &OutputReport<$n>) -> Result<(), Self::Error> {
                    self.writes.push(r.as_bytes().to_vec());
                    Ok(())
                }
            }
        };
    }
    macro_rules! fr {
        ($n:expr) => {
            impl FeatureReader<$n> for Fake {
                type Error = io::Error;
                fn get_feature_report(&mut self, r: &mut [u8; $n]) -> Result<usize, Self::Error> {
                    if $n == END_REPORT_LEN {
                        return Ok($n);
                    }
                    if let Some(v) = self.reads.pop() {
                        r[..v.len()].copy_from_slice(&v);
                        Ok($n)
                    } else {
                        Ok($n)
                    }
                }
            }
        };
    }
    fw!(COMMAND_REPORT_LEN);
    fw!(CH2_LEN);
    fw!(CH3_LEN);
    fw!(CH4_LEN);
    fw!(CH5_LEN);
    fw!(CH1_LEN);
    fr!(END_REPORT_LEN);
    fr!(CH2_LEN);
    fr!(CH3_LEN);
    fr!(CH4_LEN);
    fr!(CH5_LEN);
    fr!(CH1_LEN);
    #[test]
    fn executes_three_stage_write() {
        let mut f = Fake::default();
        let op = command_app_control(2, true).unwrap();
        execute(&mut f, &op).unwrap();
        assert_eq!(f.writes.len(), 2);
        assert_eq!(f.writes[0].len(), 31);
        assert_eq!(f.writes[1][0], 0x59);
    }
}
