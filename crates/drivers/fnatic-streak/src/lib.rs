#![forbid(unsafe_code)]

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, write_exact,
};

pub const REPORT_LEN: usize = 65;
pub const STREAK65_REPORT_LEN: usize = 64;
pub const VID: u16 = 0x2F0E;
pub const PID_STREAK: u16 = 0x0101;
pub const PID_MINI: u16 = 0x0102;
pub const PID_STREAK65: u16 = 0x0105;
pub const INTERFACE: i32 = 1;
pub const KEEPALIVE_IDLE_MS: u64 = 500;
pub const KEEPALIVE_POLL_MS: u64 = 100;
pub const NA: u32 = u32::MAX;

pub const MATCH_STREAK: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VID,
    product_id: PID_STREAK,
    interface_number: Some(INTERFACE),
    usage_page: None,
    usage: None,
};
pub const MATCH_MINI: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VID,
    product_id: PID_MINI,
    interface_number: Some(INTERFACE),
    usage_page: None,
    usage: None,
};
pub const MATCH_STREAK65: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VID,
    product_id: PID_STREAK65,
    interface_number: Some(INTERFACE),
    usage_page: None,
    usage: None,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Model {
    Streak,
    MiniStreak,
    Streak65,
}
impl Model {
    pub const fn matcher(self) -> HidDeviceMatch {
        match self {
            Self::Streak => MATCH_STREAK,
            Self::MiniStreak => MATCH_MINI,
            Self::Streak65 => MATCH_STREAK65,
        }
    }
    pub const fn name(self) -> &'static str {
        match self {
            Self::Streak => "Fnatic Streak",
            Self::MiniStreak => "Fnatic miniStreak",
            Self::Streak65 => "Fnatic Streak65",
        }
    }
    pub const fn led_count(self) -> usize {
        match self {
            Self::MiniStreak => 106,
            _ => 124,
        }
    }
    pub const fn matrix_cols(self) -> usize {
        match self {
            Self::MiniStreak => 18,
            _ => 22,
        }
    }
}
pub const MODELS: [Model; 3] = [Model::Streak, Model::MiniStreak, Model::Streak65];
pub fn match_model(ep: &HidEndpointInfo) -> Option<Model> {
    MODELS.into_iter().find(|m| m.matcher().matches(ep))
}

pub const MATRIX_FULL: [[u32; 22]; 6] = [
    [
        1, 0, 7, 13, 19, 25, 31, 37, 43, 49, 120, 55, 67, 73, 79, 90, 93, 98, 91, 97, 92, 118,
    ],
    [
        2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 61, 62, 68, NA, 80, 89, 94, 99, 100, 108, 109, 116,
    ],
    [
        3, 9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 75, NA, 81, 88, 95, 96, 101, 107, 110, 115,
    ],
    [
        4, NA, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 70, 76, 82, NA, NA, NA, 102, 106, 111, NA,
    ],
    [
        5, 11, 17, 23, 29, 35, 41, 47, 53, 59, 65, 66, NA, 77, NA, NA, 87, NA, 103, 105, 112, 114,
    ],
    [
        6, 12, 18, NA, NA, NA, 36, NA, NA, NA, 60, 72, NA, 78, 83, 84, 85, 86, 104, NA, 113, NA,
    ],
];
pub const MATRIX_MINI: [[u32; 18]; 6] = [
    [
        1, 0, 7, 13, 19, 25, 31, 37, 43, 49, 103, 55, 67, 73, 79, 90, 93, 98,
    ],
    [
        2, 8, 14, 20, 26, 32, 38, 44, 50, 56, 61, 62, 68, NA, 80, 89, 94, 99,
    ],
    [
        3, 9, 15, 21, 27, 33, 39, 45, 51, 57, 63, 69, 75, NA, 81, 88, 95, 96,
    ],
    [
        4, NA, 10, 16, 22, 28, 34, 40, 46, 52, 58, 64, 70, 76, 82, NA, NA, NA,
    ],
    [
        5, 11, 17, 23, 29, 35, 41, 47, 53, 59, 65, 66, NA, 77, NA, NA, 87, NA,
    ],
    [
        6, 12, 18, NA, NA, NA, 36, NA, NA, NA, 60, 72, NA, 78, 83, 84, 85, 86,
    ],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Direct,
    Pulse,
    Wave,
    Reactive,
    ReactiveRipple,
    Rain,
    SpectrumCycle,
    RainbowGradient,
}
impl Mode {
    pub const fn value(self) -> u16 {
        match self {
            Self::Direct => 0xFFFF,
            Self::Pulse => 0x06,
            Self::Wave => 0x07,
            Self::Reactive => 0x09,
            Self::ReactiveRipple => 0x0A,
            Self::Rain => 0x0B,
            Self::RainbowGradient => 0x0C,
            Self::SpectrumCycle => 0x0D,
        }
    }
}
pub const MODES: [Mode; 8] = [
    Mode::Direct,
    Mode::Pulse,
    Mode::Wave,
    Mode::Reactive,
    Mode::ReactiveRipple,
    Mode::Rain,
    Mode::SpectrumCycle,
    Mode::RainbowGradient,
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    Single,
    Rainbow,
    Random,
    Gradient,
}
impl ColorMode {
    const fn raw(self) -> u8 {
        match self {
            Self::Single => 0,
            Self::Rainbow => 1,
            Self::Random => 2,
            Self::Gradient => 3,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Right,
    Left,
    Down,
    Up,
}
impl Direction {
    const fn raw(self) -> u8 {
        match self {
            Self::Right => 1,
            Self::Left => 2,
            Self::Down => 3,
            Self::Up => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidSettings {
    Brightness,
    Speed,
    ColorCount { expected: usize, actual: usize },
    Profile,
}
impl core::fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "invalid Fnatic Streak settings: {self:?}")
    }
}
impl std::error::Error for InvalidSettings {}

pub fn firmware_string(release: u16) -> String {
    format!("{:02X}.{:02X}", (release >> 8) & 0xFF, release & 0xFF)
}

pub fn packetize(prefix: &[u8], data: &[u8]) -> Vec<OutputReport<REPORT_LEN>> {
    let total = prefix.len() + data.len();
    let cmd = prefix
        .first()
        .copied()
        .or_else(|| data.first().copied())
        .unwrap_or(0);
    let mut out = Vec::new();
    let mut off = 0usize;
    while off < total {
        let mut p = [0u8; REPORT_LEN];
        p[1] = cmd;
        p[2] = (total & 0xFF) as u8;
        p[3] = ((total >> 8) & 0xFF) as u8;
        p[4] = ((total >> 16) & 0xFF) as u8;
        p[5] = (off & 0xFF) as u8;
        p[6] = ((off >> 8) & 0xFF) as u8;
        p[7] = ((off >> 16) & 0xFF) as u8;
        for i in off..usize::min(off + 57, total) {
            p[i - off + 8] = if i < prefix.len() {
                prefix[i]
            } else {
                data[i - prefix.len()]
            };
        }
        out.push(OutputReport::from_array(p));
        off += 57;
    }
    out
}
pub fn profile_refresh(profile: u8) -> Result<Vec<OutputReport<REPORT_LEN>>, InvalidSettings> {
    if !(1..=4).contains(&profile) {
        return Err(InvalidSettings::Profile);
    };
    Ok(packetize(&[0x04], &[profile]))
}
pub fn save_and_refresh(profile: u8) -> Result<Vec<OutputReport<REPORT_LEN>>, InvalidSettings> {
    let mut v = packetize(&[0x13], &[]);
    v.extend(profile_refresh(profile)?);
    Ok(v)
}

pub fn direct_packets(
    model: Model,
    colors: &[Rgb8],
    brightness: u8,
) -> Result<DirectPackets, InvalidSettings> {
    if brightness > 100 {
        return Err(InvalidSettings::Brightness);
    };
    if colors.len() != model.led_count() {
        return Err(InvalidSettings::ColorCount {
            expected: model.led_count(),
            actual: colors.len(),
        });
    };
    let mut buf = vec![0u8; model.led_count() * 3];
    for (i, c) in colors.iter().enumerate() {
        buf[i * 3] = ((c.r as u16 * brightness as u16) / 100) as u8;
        buf[i * 3 + 1] = ((c.g as u16 * brightness as u16) / 100) as u8;
        buf[i * 3 + 2] = ((c.b as u16 * brightness as u16) / 100) as u8;
    }
    if model == Model::Streak65 {
        let mut p = [0u8; 64];
        p[0] = 0x0F;
        p[1] = 0x15;
        p[7] = 0x0F;
        p[8] = 0x03;
        p[9..25].fill(0xFF);
        p[25..28].copy_from_slice(&buf[..3]);
        Ok(DirectPackets::Streak65(OutputReport::from_array(p)))
    } else {
        Ok(DirectPackets::Legacy(packetize(&[0x0F, 0x03], &buf)))
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DirectPackets {
    Legacy(Vec<OutputReport<REPORT_LEN>>),
    Streak65(OutputReport<STREAK65_REPORT_LEN>),
}

fn scaled(color: Option<Rgb8>, brightness: u8) -> (ColorMode, [u8; 3]) {
    match color {
        Some(c) => (
            ColorMode::Single,
            [
                ((c.r as u16 * brightness as u16) / 100) as u8,
                ((c.g as u16 * brightness as u16) / 100) as u8,
                ((c.b as u16 * brightness as u16) / 100) as u8,
            ],
        ),
        None => (ColorMode::Rainbow, [0, 0, 0]),
    }
}
fn effect_with_save(
    profile: u8,
    data: &[u8],
) -> Result<Vec<OutputReport<REPORT_LEN>>, InvalidSettings> {
    if !(1..=4).contains(&profile) {
        return Err(InvalidSettings::Profile);
    };
    let mut v = packetize(&[0x05, profile, 0x02], data);
    v.extend(save_and_refresh(profile)?);
    Ok(v)
}
pub fn effect_packets(
    mode: Mode,
    profile: u8,
    brightness: u8,
    speed: u8,
    direction: Direction,
    color: Option<Rgb8>,
) -> Result<Vec<OutputReport<REPORT_LEN>>, InvalidSettings> {
    if brightness > 100 {
        return Err(InvalidSettings::Brightness);
    };
    if speed > 100 {
        return Err(InvalidSettings::Speed);
    };
    let (cm, rgb) = scaled(color, brightness);
    let d = match mode {
        Mode::Pulse => vec![0x06, cm.raw(), rgb[0], rgb[1], rgb[2], speed],
        Mode::Wave => vec![
            0x07,
            cm.raw(),
            rgb[0],
            rgb[1],
            rgb[2],
            speed,
            direction.raw(),
        ],
        Mode::Reactive => vec![0x09, cm.raw(), rgb[0], rgb[1], rgb[2], speed, 1],
        Mode::ReactiveRipple => vec![0x0A, cm.raw(), rgb[0], rgb[1], rgb[2], speed, 1],
        Mode::Rain => vec![
            0x0B,
            if cm == ColorMode::Rainbow {
                ColorMode::Random.raw()
            } else {
                cm.raw()
            },
            rgb[0],
            rgb[1],
            rgb[2],
            speed,
            direction.raw(),
        ],
        Mode::SpectrumCycle => {
            let pos = [0u8, 20, 40, 60, 80, 100];
            let cols = [
                [255, 0, 0],
                [255, 255, 0],
                [0, 255, 0],
                [0, 255, 255],
                [0, 0, 255],
                [255, 0, 255],
            ];
            let mut x = vec![0x0D, ColorMode::Rainbow.raw(), 6];
            for i in 0..6 {
                for c in cols[i] {
                    x.push(((c as u16 * brightness as u16) / 100) as u8)
                }
                x.push(pos[i]);
            }
            while x.len() < 43 {
                x.push(0)
            }
            x.push(speed);
            x
        }
        Mode::RainbowGradient => {
            let pos = [0u8, 20, 40, 60, 80, 100];
            let cols = [
                [255, 0, 0],
                [255, 255, 0],
                [0, 255, 0],
                [0, 255, 255],
                [0, 0, 255],
                [255, 0, 255],
            ];
            let mut x = vec![0x0C, 6];
            for i in 0..6 {
                for c in cols[i] {
                    x.push(((c as u16 * brightness as u16) / 100) as u8)
                }
                x.push(pos[i]);
            }
            x.resize(42, 0);
            x
        }
        Mode::Direct => return Ok(Vec::new()),
    };
    effect_with_save(profile, &d)
}

pub fn keepalive_packet() -> OutputReport<REPORT_LEN> {
    packetize(&[0x07], &[]).remove(0)
}
pub fn apply_legacy<W: OutputWriter<REPORT_LEN>>(
    w: &mut W,
    packets: &[OutputReport<REPORT_LEN>],
) -> Result<(), ExactWriteError<W::Error>> {
    for p in packets {
        write_exact(w, p)?;
    }
    Ok(())
}
pub fn apply_streak65<W: OutputWriter<STREAK65_REPORT_LEN>>(
    w: &mut W,
    p: &OutputReport<STREAK65_REPORT_LEN>,
) -> Result<(), ExactWriteError<W::Error>> {
    write_exact(w, p)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ep(pid: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            std::sync::Arc::<[u8]>::from(&b"x"[..]),
            VID,
            pid,
            INTERFACE,
            0,
            0,
            None,
            None,
            None,
        )
    }
    #[test]
    fn detectors() {
        assert_eq!(match_model(&ep(PID_STREAK)), Some(Model::Streak));
        assert_eq!(match_model(&ep(PID_MINI)), Some(Model::MiniStreak));
        assert_eq!(match_model(&ep(PID_STREAK65)), Some(Model::Streak65));
    }
    #[test]
    fn layout() {
        assert_eq!(MATRIX_FULL[0][10], 120);
        assert_eq!(MATRIX_FULL[5][20], 113);
        assert_eq!(MATRIX_MINI[0][10], 103);
        assert_eq!(MATRIX_MINI[5][17], 86);
    }
    #[test]
    fn packet_framing() {
        let p = packetize(&[0x05, 1, 2], &[6, 0, 1, 2, 3, 50]);
        assert_eq!(p.len(), 1);
        let b = p[0].as_bytes();
        assert_eq!(
            &b[..17],
            &[0, 5, 9, 0, 0, 0, 0, 0, 5, 1, 2, 6, 0, 1, 2, 3, 50]
        );
    }
    #[test]
    fn legacy_direct_chunks() {
        let c = vec![Rgb8::new(1, 2, 3); 124];
        let p = direct_packets(Model::Streak, &c, 100).unwrap();
        let DirectPackets::Legacy(v) = p else {
            panic!()
        };
        assert_eq!(v.len(), 7);
        assert_eq!(v[0].as_bytes()[8], 0x0f);
        assert_eq!(v[0].as_bytes()[9], 0x03);
    }
    #[test]
    fn streak65_native_first_color() {
        let mut c = vec![Rgb8::new(0, 0, 0); 124];
        c[0] = Rgb8::new(9, 8, 7);
        c[1] = Rgb8::new(1, 2, 3);
        let DirectPackets::Streak65(p) = direct_packets(Model::Streak65, &c, 100).unwrap() else {
            panic!()
        };
        assert_eq!(&p.as_bytes()[25..28], &[9, 8, 7]);
    }
    #[test]
    fn effect_persists() {
        let p = effect_packets(
            Mode::Wave,
            2,
            100,
            50,
            Direction::Left,
            Some(Rgb8::new(10, 20, 30)),
        )
        .unwrap();
        let cmds: Vec<u8> = p.iter().map(|x| x.as_bytes()[1]).collect();
        assert_eq!(cmds, &[5, 0x13, 4]);
        assert_eq!(p[0].as_bytes()[11], 0x07);
    }
    #[test]
    fn firmware() {
        assert_eq!(firmware_string(0x1234), "12.34");
    }
}
