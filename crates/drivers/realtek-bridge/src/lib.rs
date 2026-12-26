#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo};
use openrustygb_driver_realtek_argb::{IoCommand, ProtocolError, RealtekIo, execute};

pub const HEADER_SIZE: usize = 64;
pub const DATA_SIZE: usize = 3220;
pub const MAX_LEDS: usize = 20;
pub const ROWS: usize = 43;
pub const RECORD_SIZE: usize = ROWS * 3 + 32;
pub const MATCHES: [HidDeviceMatch; 3] = [matcher(0x9220), matcher(0x9201), matcher(0x9210)];

const fn matcher(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: 0x0BDA,
        product_id,
        interface_number: None,
        usage_page: Some(0xFF00),
        usage: Some(1),
    }
}
const SET_PREFIX: [u8; 31] = [
    0x56, 0x53, 0x42, 0x43, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10, 0xE3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0,
];
const GET_PREFIX: [u8; 31] = [
    0x56, 0x53, 0x42, 0x43, 0x78, 0x56, 0x34, 0x12, 0, 0, 0, 0, 0x80, 0, 0x10, 0xE2, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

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
}
impl Mode {
    pub const ALL: [Self; 11] = [
        Self::Direct,
        Self::Static,
        Self::Blink,
        Self::Breathing,
        Self::Spectrum,
        Self::Scroll,
        Self::RainbowScroll,
        Self::RunningWater,
        Self::Sliding,
        Self::NewtonCradle,
        Self::Meteor,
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
            Self::NewtonCradle => "Newton Cradle",
            Self::Meteor => "Meteor",
        }
    }
    #[must_use]
    pub const fn has_color(self) -> bool {
        matches!(
            self,
            Self::Static
                | Self::Blink
                | Self::Breathing
                | Self::Scroll
                | Self::RunningWater
                | Self::Meteor
        )
    }
    #[must_use]
    pub const fn has_speed(self) -> bool {
        !matches!(self, Self::Direct | Self::Static)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    LedCount(usize),
    Speed(u8),
    ColorCount { expected: usize, actual: usize },
}
impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LedCount(n) => write!(f, "Realtek bridge LED count must be 1..=20, got {n}"),
            Self::Speed(n) => write!(f, "Realtek bridge speed must be 1..=100, got {n}"),
            Self::ColorCount { expected, actual } => {
                write!(f, "Realtek bridge expects {expected} colors, got {actual}")
            }
        }
    }
}
impl std::error::Error for InvalidSettings {}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<usize> {
    MATCHES.iter().position(|m| m.matches(endpoint))
}
#[must_use]
pub fn command_unlock() -> IoCommand {
    let mut c = GET_PREFIX;
    c[19] = 0x92;
    c[23..27].copy_from_slice(&0xAC00_4000_u32.to_le_bytes());
    IoCommand::read(c, 96, 0)
}
#[must_use]
pub fn command_support() -> IoCommand {
    let mut c = GET_PREFIX;
    c[19] = 0xCC;
    c[20] = 4;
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
    c[20] = 2;
    IoCommand::read(c, HEADER_SIZE, 0)
}
#[must_use]
pub fn command_data_read() -> IoCommand {
    let mut c = GET_PREFIX;
    c[19] = 0xCC;
    c[20] = 2;
    c[23..27].copy_from_slice(&u32::try_from(HEADER_SIZE).unwrap_or(0).to_le_bytes());
    IoCommand::read(c, DATA_SIZE, 0)
}
#[must_use]
pub fn command_appctl(enabled: bool) -> IoCommand {
    let mut c = SET_PREFIX;
    c[19] = 0x4C;
    c[20] = 1;
    c[21] = u8::from(enabled);
    IoCommand::write(c, &[u8::from(enabled)])
}
#[must_use]
pub fn command_header_write(header: &[u8; HEADER_SIZE]) -> IoCommand {
    let mut c = SET_PREFIX;
    c[19] = 0x4C;
    c[20] = 2;
    IoCommand::write(c, header)
}
#[must_use]
pub fn command_data_write(data: &[u8; DATA_SIZE]) -> IoCommand {
    let mut c = SET_PREFIX;
    c[19] = 0x4C;
    c[20] = 2;
    c[23..27].copy_from_slice(&u32::try_from(HEADER_SIZE).unwrap_or(0).to_le_bytes());
    IoCommand::write(c, data)
}
/// Builds a Direct command.
/// # Errors
/// Returns an error unless `1..=20` colors are supplied.
pub fn command_direct(colors: &[Rgb8]) -> Result<IoCommand, InvalidSettings> {
    if colors.is_empty() || colors.len() > MAX_LEDS {
        return Err(InvalidSettings::LedCount(colors.len()));
    }
    let mut c = SET_PREFIX;
    c[19] = 0x4C;
    c[20] = 3;
    c[21] = 6;
    c[23..27].copy_from_slice(&u32::try_from(colors.len()).unwrap_or(0).to_le_bytes());
    let mut d = Vec::with_capacity(colors.len() * 3);
    for x in colors {
        d.extend_from_slice(&[x.r, x.g, x.b]);
    }
    Ok(IoCommand::write(c, &d))
}

#[must_use]
pub fn led_count(header: &[u8; HEADER_SIZE]) -> usize {
    usize::try_from(u32::from_le_bytes([
        header[24], header[25], header[26], header[27],
    ]))
    .unwrap_or(usize::MAX)
}
#[must_use]
pub fn brightness(header: &[u8; HEADER_SIZE]) -> u8 {
    u16::from_le_bytes([header[28], header[29]]).to_le_bytes()[1]
}
pub fn set_brightness(header: &mut [u8; HEADER_SIZE], value: u8) {
    header[28..30].copy_from_slice(&(u16::from(value) << 8).to_le_bytes());
}
#[must_use]
pub fn parse_firmware(data: &[u8]) -> Option<String> {
    if data.len() < 20 {
        return None;
    }
    let w = |i| u32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
    Some(format!("{}.{}.{}.{}", w(0), w(4), w(8), w(16)))
}
#[must_use]
pub fn cycle(speed: u8) -> u16 {
    let s = u32::from(speed.min(100));
    u16::try_from(10_000 - (9_800 * s / 100)).unwrap_or(10_000)
}

const SPECTRUM_COLORS: [Rgb8; 6] = [
    Rgb8::new(0xFF, 0, 0),
    Rgb8::new(0xFF, 0x50, 0),
    Rgb8::new(0xFF, 0x80, 0),
    Rgb8::new(0, 0xFF, 0),
    Rgb8::new(0, 0, 0xFF),
    Rgb8::new(0x80, 0, 0xFF),
];

/// Serializes the native 3220-byte hardware-effect table.
/// # Errors
/// Returns an error for invalid topology, speed, or color count.
pub fn effect_data(
    mode: Mode,
    leds: usize,
    speed: u8,
    colors: &[Rgb8],
) -> Result<[u8; DATA_SIZE], InvalidSettings> {
    if leds == 0 || leds > MAX_LEDS {
        return Err(InvalidSettings::LedCount(leds));
    }
    if mode.has_speed() && !(1..=100).contains(&speed) {
        return Err(InvalidSettings::Speed(speed));
    }
    let expected = usize::from(mode.has_color());
    if colors.len() != expected {
        return Err(InvalidSettings::ColorCount {
            expected,
            actual: colors.len(),
        });
    }
    let mut out = [0u8; DATA_SIZE];
    paint_effect(&mut out, mode, leds, cycle(speed), colors);
    Ok(out)
}

fn paint_effect(out: &mut [u8; DATA_SIZE], mode: Mode, leds: usize, cyc: u16, colors: &[Rgb8]) {
    let color = colors.first().copied().unwrap_or(Rgb8::BLACK);
    match mode {
        Mode::Static => paint_static(out, leds, color),
        Mode::Blink => paint_pulse(out, leds, 2, cyc, 1, color),
        Mode::Breathing => paint_pulse(out, leds, 4, cyc, 2, color),
        Mode::Spectrum => paint_spectrum(out, leds, cyc),
        Mode::Scroll => paint_bounce(out, leds, cyc, 4, |_| color),
        Mode::RainbowScroll => {
            let table = rainbow(leds);
            paint_bounce(out, leds, cyc, 0x85, move |index| table[index]);
        }
        Mode::RunningWater => paint_running_water(out, leds, cyc, color),
        Mode::Sliding => paint_sliding(out, leds, cyc),
        Mode::NewtonCradle => newton(out, leds, cyc),
        Mode::Meteor => paint_meteor(out, leds, cyc, color),
        Mode::Direct => {}
    }
}

fn paint_static(out: &mut [u8; DATA_SIZE], leds: usize, color: Rgb8) {
    for index in 0..leds {
        record(out, index, 1, 1, 0, 0, 0, 0, &[color]);
    }
}

fn paint_pulse(out: &mut [u8; DATA_SIZE], leds: usize, kind: u8, cyc: u16, sub: u8, color: Rgb8) {
    for index in 0..leds {
        record(out, index, kind, 2, cyc, 0, 0, sub, &[color, Rgb8::BLACK]);
    }
}

fn paint_spectrum(out: &mut [u8; DATA_SIZE], leds: usize, cyc: u16) {
    for index in 0..leds {
        record(out, index, 4, 6, cyc, 0, 0, 3, &SPECTRUM_COLORS);
    }
}

fn paint_bounce(
    out: &mut [u8; DATA_SIZE],
    leds: usize,
    cyc: u16,
    sub: u8,
    pick: impl Fn(usize) -> Rgb8,
) {
    let rows = leds * 2 - 2;
    for index in 0..leds {
        let mut frames = vec![Rgb8::BLACK; rows];
        let chosen = pick(index);
        frames[index] = chosen;
        if index > 0 {
            frames[rows - index] = chosen;
        }
        record(out, index, 2, rows, cyc, 0, 0, sub, &frames);
    }
}

fn paint_running_water(out: &mut [u8; DATA_SIZE], leds: usize, cyc: u16, color: Rgb8) {
    let rows = leds * 2;
    for index in 0..leds {
        let mut frames = vec![Rgb8::BLACK; rows];
        for frame in frames.iter_mut().take(rows / 2).skip(index) {
            *frame = color;
        }
        record(out, index, 2, rows, cyc, 0, 0, 5, &frames);
    }
}

fn paint_sliding(out: &mut [u8; DATA_SIZE], leds: usize, cyc: u16) {
    let table = rainbow(leds);
    for index in 0..leds {
        let frames = (0..leds)
            .map(|offset| table[(index + offset) % leds])
            .collect::<Vec<_>>();
        record(out, index, 4, leds, cyc, 0, 0, 0x83, &frames);
    }
}

fn paint_meteor(out: &mut [u8; DATA_SIZE], leds: usize, cyc: u16, color: Rgb8) {
    let stable = usize::from(cyc) / 2;
    let latency = stable / leds;
    for index in 0..leds {
        record(
            out,
            index,
            4,
            2,
            0,
            u16::try_from(stable / 100).unwrap_or(0),
            u16::try_from(latency).unwrap_or(0),
            6,
            &[color, Rgb8::BLACK],
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn record(
    out: &mut [u8; DATA_SIZE],
    index: usize,
    kind: u8,
    rows: usize,
    cyc: u16,
    stable: u16,
    latency: u16,
    sub: u8,
    colors: &[Rgb8],
) {
    let p = index * RECORD_SIZE;
    out[p] = kind;
    out[p + 1] = u8::try_from(rows).unwrap_or(u8::MAX);
    out[p + 2..p + 4].copy_from_slice(&cyc.to_le_bytes());
    out[p + 6] = stable.to_le_bytes()[0];
    out[p + 7] = stable.to_le_bytes()[0];
    out[p + 8] = sub;
    out[p + 9..p + 11].copy_from_slice(&latency.to_le_bytes());
    for (j, c) in colors.iter().take(ROWS).enumerate() {
        let q = p + 32 + j * 3;
        out[q..q + 3].copy_from_slice(&[c.r, c.g, c.b]);
    }
}
fn rainbow(n: usize) -> Vec<Rgb8> {
    (0..n)
        .map(|i| hsv(u16::try_from(i * 360 / n).unwrap_or(0)))
        .collect()
}
fn hsv(h: u16) -> Rgb8 {
    let h = u32::from(h % 360);
    let sector = h / 60;
    let rem = h % 60;
    let t = u8::try_from((255 * rem) / 60).unwrap_or(255);
    let q = 255 - t;
    match sector {
        0 => Rgb8 { r: 255, g: t, b: 0 },
        1 => Rgb8 { r: q, g: 255, b: 0 },
        2 => Rgb8 { r: 0, g: 255, b: t },
        3 => Rgb8 { r: 0, g: q, b: 255 },
        4 => Rgb8 { r: t, g: 0, b: 255 },
        _ => Rgb8 { r: 255, g: 0, b: q },
    }
}
fn newton(out: &mut [u8; DATA_SIZE], leds: usize, cyc: u16) {
    if leds <= 3 {
        return;
    }
    let rows = (leds - 3) * 2;
    let mid = leds / 2;
    let balls = [
        Rgb8 {
            r: 0xFF,
            g: 0x80,
            b: 0,
        },
        Rgb8 {
            r: 0xFF,
            g: 0,
            b: 0,
        },
        Rgb8 {
            r: 0,
            g: 0xFF,
            b: 0,
        },
        Rgb8 {
            r: 0,
            g: 0,
            b: 0xFF,
        },
    ];
    for i in 0..leds {
        let mut v = vec![Rgb8::BLACK; rows];
        for (j, x) in v.iter_mut().enumerate() {
            if i > mid.saturating_sub(2) && i < mid + 2 {
                if j < mid.saturating_sub(1) || j > rows.saturating_sub(mid) {
                    *x = balls[(i - mid.saturating_sub(1)).min(3)];
                } else {
                    *x = balls[(i - mid.saturating_sub(1) + 1).min(3)];
                }
            } else if i < mid && (i == j || i + j == rows - 1) {
                *x = balls[0];
            } else if i > mid + 1 && (i == j + 3 || i + j == rows + 2) {
                *x = balls[3];
            }
        }
        record(out, i, 2, rows, cyc, 0, 0, 0x84, &v);
    }
}

/// Initializes the native bridge session and returns header/data/support.
/// # Errors
/// Returns the first HID protocol error.
pub fn initialize<IO, E>(
    io: &mut IO,
) -> Result<([u8; HEADER_SIZE], [u8; DATA_SIZE], bool), ProtocolError<E>>
where
    IO: RealtekIo<E>,
    E: std::error::Error + Send + Sync + 'static,
{
    execute(io, &command_unlock())?;
    let h = execute(io, &command_header_read())?;
    let d = execute(io, &command_data_read())?;
    execute(io, &command_appctl(true))?;
    let s = execute(io, &command_support())?;
    let mut ha = [0; HEADER_SIZE];
    ha.copy_from_slice(&h);
    let mut da = [0; DATA_SIZE];
    da.copy_from_slice(&d);
    Ok((ha, da, s.first().copied().unwrap_or(0) != 0))
}

#[must_use]
pub fn description(name: &str, vendor: &str, bright: u8, leds: usize) -> ControllerDescription {
    let modes = Mode::ALL
        .into_iter()
        .map(|m| ModeDescription {
            name: m.name().into(),
            value: u32::from(m as u8),
            color_mode: if m == Mode::Direct {
                ModeColorMode::PerLed
            } else if m.has_color() {
                ModeColorMode::ModeSpecific
            } else {
                ModeColorMode::None
            },
            speed: m.has_speed().then_some(SpeedRange {
                min: 1,
                max: 100,
                current: 50,
            }),
            brightness: Some(BrightnessRange {
                min: 0,
                max: 255,
                current: bright,
            }),
        })
        .collect();
    ControllerDescription {
        name: name.into(),
        vendor: vendor.into(),
        description: format!("{vendor}Storage Device"),
        device_type: DeviceType::Storage,
        modes,
        zone_names: vec!["strip".into()],
        led_names: (1..=leds).map(|i| format!("led {i}")).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    #[test]
    fn matchers() {
        for (pid, i) in [(0x9220, 0), (0x9201, 1), (0x9210, 2)] {
            let e = HidEndpointInfo::new(
                Arc::from(&b"x"[..]),
                0x0BDA,
                pid,
                7,
                0xFF00,
                1,
                None,
                None,
                None,
            );
            assert_eq!(match_model(&e), Some(i));
        }
    }
    #[test]
    fn header_fields() {
        let mut h = [0u8; 64];
        h[24..28].copy_from_slice(&12u32.to_le_bytes());
        set_brightness(&mut h, 77);
        assert_eq!(led_count(&h), 12);
        assert_eq!(brightness(&h), 77);
    }
    #[test]
    fn direct_command() {
        let c = command_direct(&[Rgb8 { r: 1, g: 2, b: 3 }, Rgb8 { r: 4, g: 5, b: 6 }]).unwrap();
        assert_eq!(c.command[19], 0x4C);
        assert_eq!(c.command[20], 3);
        assert_eq!(c.command[21], 6);
        assert_eq!(&c.command[23..27], &2u32.to_le_bytes());
    }
    #[test]
    fn static_and_blink_goldens() {
        let s = effect_data(Mode::Static, 2, 50, &[Rgb8 { r: 1, g: 2, b: 3 }]).unwrap();
        assert_eq!(
            &s[..35],
            &[
                1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 1, 2, 3
            ]
        );
        let b = effect_data(Mode::Blink, 1, 50, &[Rgb8 { r: 9, g: 8, b: 7 }]).unwrap();
        assert_eq!(&b[0..4], &[2, 2, 0xEC, 0x13]);
        assert_eq!(b[8], 1);
        assert_eq!(&b[32..38], &[9, 8, 7, 0, 0, 0]);
    }
    #[test]
    fn all_effects_fit_native_table() {
        for m in Mode::ALL.into_iter().filter(|m| *m != Mode::Direct) {
            let colors = if m.has_color() {
                vec![Rgb8 { r: 1, g: 2, b: 3 }]
            } else {
                vec![]
            };
            assert!(effect_data(m, 20, 50, &colors).is_ok());
        }
    }
    #[test]
    fn firmware_parser() {
        let mut d = [0u8; 20];
        d[0..4].copy_from_slice(&1u32.to_le_bytes());
        d[4..8].copy_from_slice(&2u32.to_le_bytes());
        d[8..12].copy_from_slice(&3u32.to_le_bytes());
        d[16..20].copy_from_slice(&20_260_313_u32.to_le_bytes());
        assert_eq!(parse_firmware(&d).as_deref(), Some("1.2.3.20260313"));
    }
}
