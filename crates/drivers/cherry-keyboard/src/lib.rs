#![forbid(unsafe_code)]

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, TimedInputReader,
    write_exact,
};
use std::fmt;

pub const REPORT_LEN: usize = 64;
// Bound the wait for unplugged or unresponsive keyboards. Never retry a write.
const ACK_TIMEOUT_MS: i32 = 2_000;
pub const LED_COUNT: usize = 126;
pub const COLOR_BYTES: usize = LED_COUNT * 3;
pub const MAX_DATA_BYTES: usize = 0x36;
pub const VID: u16 = 0x046A;
pub const USAGE_PAGE: u16 = 0xFF1C;
pub const MATRIX_MAP: [[Option<u8>; 21]; 6] = [
    [
        Some(0),
        None,
        Some(12),
        Some(18),
        Some(24),
        Some(30),
        Some(36),
        Some(42),
        Some(48),
        Some(54),
        Some(60),
        Some(66),
        Some(72),
        Some(78),
        Some(84),
        Some(90),
        Some(96),
        Some(102),
        Some(108),
        Some(114),
        Some(120),
    ],
    [
        Some(1),
        Some(7),
        Some(13),
        Some(19),
        Some(25),
        Some(31),
        Some(37),
        Some(43),
        Some(49),
        Some(55),
        Some(61),
        Some(67),
        Some(73),
        Some(79),
        Some(85),
        Some(91),
        Some(97),
        Some(103),
        Some(109),
        Some(115),
        Some(121),
    ],
    [
        Some(2),
        Some(8),
        Some(14),
        Some(20),
        Some(26),
        Some(32),
        Some(38),
        Some(44),
        Some(50),
        Some(56),
        Some(62),
        Some(68),
        Some(74),
        Some(80),
        Some(86),
        Some(92),
        Some(98),
        Some(104),
        Some(110),
        Some(116),
        None,
    ],
    [
        Some(3),
        Some(9),
        Some(15),
        Some(21),
        Some(27),
        Some(33),
        Some(39),
        Some(45),
        Some(51),
        Some(57),
        Some(63),
        Some(69),
        Some(75),
        Some(81),
        None,
        None,
        None,
        Some(105),
        Some(111),
        Some(117),
        Some(122),
    ],
    [
        Some(4),
        Some(10),
        Some(16),
        Some(22),
        Some(28),
        Some(34),
        Some(40),
        Some(46),
        Some(52),
        Some(58),
        Some(64),
        Some(70),
        None,
        Some(82),
        None,
        Some(94),
        None,
        Some(106),
        Some(112),
        Some(118),
        None,
    ],
    [
        Some(5),
        Some(11),
        Some(17),
        None,
        None,
        None,
        Some(41),
        None,
        None,
        None,
        Some(65),
        Some(71),
        Some(77),
        Some(83),
        Some(89),
        Some(95),
        Some(101),
        Some(113),
        None,
        Some(119),
        Some(124),
    ],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CherryModel {
    pub product_id: u16,
    pub name: &'static str,
    pub unofficial_modes: bool,
}

pub const MODELS: [CherryModel; 25] = [
    CherryModel {
        product_id: 0x0077,
        name: "Cherry Keyboard MX BOARD 3.0S FL NBL",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x0079,
        name: "Cherry Keyboard MX BOARD 3.0S FL RGB",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x0083,
        name: "Cherry Keyboard MX BOARD 3.0S FL RGB KOREAN",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00AB,
        name: "Cherry Keyboard MX 1.0 FL BL",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00AC,
        name: "Cherry Keyboard MX BOARD 1.0 TKL RGB",
        unofficial_modes: true,
    },
    CherryModel {
        product_id: 0x00B7,
        name: "Cherry Keyboard MX BOARD 8.0 TKL RGB",
        unofficial_modes: true,
    },
    CherryModel {
        product_id: 0x00BB,
        name: "Cherry Keyboard MX BOARD 10.0 FL RGB",
        unofficial_modes: true,
    },
    CherryModel {
        product_id: 0x00C3,
        name: "Cherry Keyboard G80-3000 TKL NBL",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x01A6,
        name: "Cherry Keyboard MX BOARD 2.0S FL RGB (EU)",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00C4,
        name: "Cherry Keyboard MX BOARD 2.0S FL RGB (US)",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00CE,
        name: "Cherry Keyboard MX BOARD 2.0S FL NBL",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00C5,
        name: "Cherry Keyboard G80-3000 TKL RGB",
        unofficial_modes: true,
    },
    CherryModel {
        product_id: 0x00C7,
        name: "Cherry Keyboard MV BOARD 3.0 FL RGB",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00C9,
        name: "Cherry Keyboard CCF MX 8.0 TKL BL",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00CA,
        name: "Cherry Keyboard CCF MX 1.0 TKL BL",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00CB,
        name: "Cherry Keyboard CCF MX 1.0 TKL NBL",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00CD,
        name: "Cherry Keyboard G80-3000 TKL NBL KOREAN",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00D2,
        name: "Cherry Keyboard MX 1.0 FL NBL",
        unofficial_modes: false,
    },
    CherryModel {
        product_id: 0x00D3,
        name: "Cherry Keyboard MX 1.0 FL RGB",
        unofficial_modes: true,
    },
    CherryModel {
        product_id: 0x00DD,
        name: "Cherry Keyboard G80-3000N TKL RGB (EU)",
        unofficial_modes: true,
    },
    CherryModel {
        product_id: 0x00E0,
        name: "Cherry Keyboard G80-3000N TKL RGB (US)",
        unofficial_modes: true,
    },
    CherryModel {
        product_id: 0x00DE,
        name: "Cherry Keyboard G80-3000N FL RGB (EU)",
        unofficial_modes: true,
    },
    CherryModel {
        product_id: 0x00E1,
        name: "Cherry Keyboard G80-3000N FL RGB (US)",
        unofficial_modes: true,
    },
    CherryModel {
        product_id: 0x00DF,
        name: "Cherry Keyboard MX BOARD 10.0N FL RGB (EU)",
        unofficial_modes: true,
    },
    CherryModel {
        product_id: 0x00E2,
        name: "Cherry Keyboard MX BOARD 10.0N FL RGB (US)",
        unofficial_modes: true,
    },
];

pub const fn matcher(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VID,
        product_id,
        interface_number: Some(1),
        usage_page: Some(USAGE_PAGE),
        usage: None,
    }
}
pub fn match_model(info: &HidEndpointInfo) -> Option<CherryModel> {
    MODELS
        .iter()
        .copied()
        .find(|m| matcher(m.product_id).matches(info))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CherryMode {
    Wave,
    Spectrum,
    Breathing,
    Static,
    Radar,
    Vortex,
    Fire,
    Stars,
    Custom,
    Rolling,
    Rain,
    Curve,
    WaveMid,
    Scan,
    Radiation,
    Ripples,
    SingleKey,
}
impl CherryMode {
    pub const fn value(self) -> u8 {
        match self {
            Self::Wave => 0x00,
            Self::Spectrum => 0x01,
            Self::Breathing => 0x02,
            Self::Static => 0x03,
            Self::Radar => 0x04,
            Self::Vortex => 0x05,
            Self::Fire => 0x06,
            Self::Stars => 0x07,
            Self::Custom => 0x08,
            Self::Rolling => 0x0A,
            Self::Rain => 0x0B,
            Self::Curve => 0x0C,
            Self::WaveMid => 0x0E,
            Self::Scan => 0x0F,
            Self::Radiation => 0x12,
            Self::Ripples => 0x13,
            Self::SingleKey => 0x15,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSettings {
    pub mode: CherryMode,
    pub brightness: u8,
    pub speed: u8,
    pub direction: u8,
    pub random: bool,
    pub color: Rgb8,
}
#[derive(Debug, Eq, PartialEq)]
pub enum SettingsError {
    Brightness(u8),
    Speed(u8),
    ColorCount(usize),
}
impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(v) => write!(f, "brightness {v} is outside 0..=4"),
            Self::Speed(v) => write!(f, "speed {v} is outside 0..=4"),
            Self::ColorCount(v) => write!(f, "expected {LED_COUNT} colors, got {v}"),
        }
    }
}
impl std::error::Error for SettingsError {}

fn checksum(mut report: [u8; REPORT_LEN]) -> [u8; REPORT_LEN] {
    let sum = report[3..]
        .iter()
        .fold(0u16, |a, &b| a.wrapping_add((b as i8 as i16) as u16));
    report[1] = sum as u8;
    report[2] = (sum >> 8) as u8;
    report
}
pub fn begin_report() -> OutputReport<REPORT_LEN> {
    let mut b = [0; REPORT_LEN];
    b[0] = 0x04;
    b[1] = 0x01;
    b[3] = 0x01;
    OutputReport::from_array(b)
}
pub fn end_report() -> OutputReport<REPORT_LEN> {
    let mut b = [0; REPORT_LEN];
    b[0] = 0x04;
    b[1] = 0x02;
    b[3] = 0x02;
    OutputReport::from_array(b)
}
pub fn mode_report(settings: ModeSettings) -> Result<OutputReport<REPORT_LEN>, SettingsError> {
    if settings.brightness > 4 {
        return Err(SettingsError::Brightness(settings.brightness));
    }
    if settings.speed > 4 {
        return Err(SettingsError::Speed(settings.speed));
    }
    let mut b = [0; REPORT_LEN];
    b[0] = 0x04;
    b[3] = 0x06;
    b[4] = 9;
    b[5] = 0;
    b[7] = 0x55;
    b[8] = 0;
    b[9] = settings.mode.value();
    b[10] = settings.brightness;
    b[11] = settings.speed;
    b[12] = settings.direction;
    b[13] = u8::from(settings.random);
    b[14] = settings.color.r;
    b[15] = settings.color.g;
    b[16] = settings.color.b;
    Ok(OutputReport::from_array(checksum(b)))
}
pub fn color_reports(colors: &[Rgb8]) -> Result<Vec<OutputReport<REPORT_LEN>>, SettingsError> {
    if colors.len() != LED_COUNT {
        return Err(SettingsError::ColorCount(colors.len()));
    }
    let mut raw = Vec::with_capacity(COLOR_BYTES);
    for c in colors {
        raw.extend_from_slice(&[c.r, c.g, c.b]);
    }
    let mut out = Vec::new();
    for (i, chunk) in raw.chunks(MAX_DATA_BYTES).enumerate() {
        let offset = i * MAX_DATA_BYTES;
        let mut b = [0; REPORT_LEN];
        b[0] = 0x04;
        b[3] = 0x0B;
        b[4] = chunk.len() as u8;
        b[5] = offset as u8;
        b[6] = (offset >> 8) as u8;
        b[8..8 + chunk.len()].copy_from_slice(chunk);
        out.push(OutputReport::from_array(checksum(b)));
    }
    Ok(out)
}

#[derive(Debug)]
pub enum IoError<E> {
    Write(ExactWriteError<E>),
    Read(E),
    Timeout,
}
impl<E: fmt::Display> fmt::Display for IoError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Write(e) => write!(f, "write failed: {e}"),
            Self::Read(e) => write!(f, "input acknowledgement failed: {e}"),
            Self::Timeout => write!(f, "no keyboard acknowledgement after {ACK_TIMEOUT_MS} ms"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for IoError<E> {}
fn exchange<T, E>(io: &mut T, report: &OutputReport<REPORT_LEN>) -> Result<(), IoError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + TimedInputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    write_exact(io, report).map_err(IoError::Write)?;
    let mut ack = [0; REPORT_LEN];
    if io
        .read_input_timeout(&mut ack, ACK_TIMEOUT_MS)
        .map_err(IoError::Read)?
        == 0
    {
        return Err(IoError::Timeout);
    }
    Ok(())
}
pub fn apply_mode<T, E>(io: &mut T, settings: ModeSettings) -> Result<(), CherryApplyError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + TimedInputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let report = mode_report(settings).map_err(CherryApplyError::Settings)?;
    exchange(io, &report).map_err(CherryApplyError::Io)
}
pub fn apply_colors<T, E>(io: &mut T, colors: &[Rgb8]) -> Result<(), CherryApplyError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + TimedInputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let reports = color_reports(colors).map_err(CherryApplyError::Settings)?;
    let begin = exchange(io, &begin_report());
    if let Err(e @ IoError::Write(_)) = begin {
        return Err(CherryApplyError::Io(e));
    }
    // A complete Begin may have reached the keyboard even if its reply
    // was lost. Stop on the first error and attempt End on the same handle.
    let data = begin.and_then(|()| reports.iter().try_for_each(|r| exchange(io, r)));
    match (data, exchange(io, &end_report())) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(data), Err(end)) => Err(CherryApplyError::CloseFailed { data, end }),
        // The protocol does not give us a verified command identifier in
        // replies. After a missed read, this may be the earlier packet's reply.
        (Err(data @ (IoError::Timeout | IoError::Read(_))), Ok(())) => {
            Err(CherryApplyError::CloseUnconfirmed { data })
        }
        (Err(e), Ok(())) | (Ok(()), Err(e)) => Err(CherryApplyError::Io(e)),
    }
}
#[derive(Debug)]
pub enum CherryApplyError<E> {
    Settings(SettingsError),
    Io(IoError<E>),
    CloseUnconfirmed { data: IoError<E> },
    CloseFailed { data: IoError<E>, end: IoError<E> },
}
impl<E: fmt::Display> fmt::Display for CherryApplyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Settings(e) => write!(f, "invalid Cherry settings: {e}"),
            Self::Io(e) => write!(f, "Cherry transport error: {e}"),
            Self::CloseUnconfirmed { data } => {
                write!(
                    f,
                    "Cherry update failed ({data}). End is unconfirmed because a reply may have arrived late."
                )
            }
            Self::CloseFailed { data, end } => {
                write!(f, "Cherry update failed ({data}) and End failed ({end})")
            }
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for CherryApplyError<E> {}

fn mode(name: &str, value: u32, color_mode: ModeColorMode, speed: bool) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value,
        color_mode,
        speed: speed.then_some(SpeedRange {
            min: 4,
            max: 0,
            current: 2,
        }),
        brightness: Some(BrightnessRange {
            min: 0,
            max: 4,
            current: 4,
        }),
    }
}
pub fn description(model: CherryModel) -> ControllerDescription {
    let mut modes = vec![
        mode("Custom", 8, ModeColorMode::PerLed, false),
        mode("Wave", 0, ModeColorMode::ModeSpecific, true),
        mode("Spectrum", 1, ModeColorMode::None, true),
        mode("Breathing", 2, ModeColorMode::ModeSpecific, true),
        mode("Static", 3, ModeColorMode::ModeSpecific, false),
        mode("Rolling", 0x0A, ModeColorMode::None, true),
        mode("Curve", 0x0C, ModeColorMode::ModeSpecific, true),
        mode("Scan", 0x0F, ModeColorMode::ModeSpecific, false),
        mode("Radiation", 0x12, ModeColorMode::ModeSpecific, true),
        mode("Ripples", 0x13, ModeColorMode::ModeSpecific, true),
        mode("Single Key", 0x15, ModeColorMode::ModeSpecific, true),
    ];
    if model.unofficial_modes {
        for (n, v, c) in [
            ("Radar", 4, true),
            ("Vortex", 5, true),
            ("Fire", 6, true),
            ("Stars", 7, false),
            ("Rain", 0x0B, true),
            ("Wave Mid", 0x0E, false),
        ] {
            modes.push(mode(
                n,
                v,
                if c {
                    ModeColorMode::ModeSpecific
                } else {
                    ModeColorMode::None
                },
                true,
            ));
        }
    }
    ControllerDescription {
        name: model.name.into(),
        vendor: "Cherry".into(),
        description: "Cherry Keyboard Device".into(),
        device_type: DeviceType::Keyboard,
        modes,
        zone_names: vec!["Keyboard".into()],
        led_names: (0..LED_COUNT)
            .map(|i| format!("Keyboard LED {i}"))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[must_use]
pub const fn supports_mode(model: CherryModel, mode: CherryMode) -> bool {
    model.unofficial_modes
        || !matches!(
            mode,
            CherryMode::Radar
                | CherryMode::Vortex
                | CherryMode::Fire
                | CherryMode::Stars
                | CherryMode::Rain
                | CherryMode::WaveMid
        )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_models_match_exact_identity() {
        for m in MODELS {
            let ok = HidEndpointInfo::new(
                std::sync::Arc::from(&b"x"[..]),
                VID,
                m.product_id,
                1,
                USAGE_PAGE,
                1,
                None,
                None,
                None,
            );
            assert_eq!(match_model(&ok), Some(m));
            let mut bad = ok.clone();
            bad.interface_number = 0;
            assert_eq!(match_model(&bad), None);
        }
    }
    #[test]
    fn mode_packet_matches_native_layout() {
        let r = mode_report(ModeSettings {
            mode: CherryMode::Static,
            brightness: 4,
            speed: 2,
            direction: 0,
            random: false,
            color: Rgb8 {
                r: 0x11,
                g: 0x22,
                b: 0x33,
            },
        })
        .unwrap();
        let b = r.as_bytes();
        assert_eq!(
            &b[3..17],
            &[0x06, 9, 0, 0, 0x55, 0, 3, 4, 2, 0, 0, 0x11, 0x22, 0x33]
        );
        let sum = b[3..].iter().fold(0u16, |a, &v| a.wrapping_add(v as u16));
        assert_eq!([b[1], b[2]], [sum as u8, (sum >> 8) as u8]);
    }
    #[test]
    fn custom_color_chunking_preserves_offsets() {
        let colors = vec![Rgb8 { r: 1, g: 2, b: 3 }; LED_COUNT];
        let r = color_reports(&colors).unwrap();
        assert_eq!(r.len(), 7);
        assert_eq!(r[0].as_bytes()[4], 0x36);
        assert_eq!([r[6].as_bytes()[5], r[6].as_bytes()[6]], [0x44, 0x01]);
        assert_eq!(r[6].as_bytes()[4], 54);
    }
    #[test]
    fn description_shape() {
        let d = description(MODELS[1]);
        assert_eq!(d.led_names.len(), LED_COUNT);
        assert_eq!(d.zone_names, ["Keyboard"]);
        assert!(d.modes.iter().any(|m| m.name == "Custom"));
    }

    #[test]
    fn checksum_keeps_native_signed_char_semantics() {
        let report = mode_report(ModeSettings {
            mode: CherryMode::Static,
            brightness: 4,
            speed: 2,
            direction: 0,
            random: false,
            color: Rgb8 {
                r: 0xFF,
                g: 0x80,
                b: 0x7F,
            },
        })
        .unwrap();
        let bytes = report.as_bytes();
        let expected = bytes[3..].iter().fold(0u16, |sum, &byte| {
            sum.wrapping_add((byte as i8 as i16) as u16)
        });
        assert_eq!(
            [bytes[1], bytes[2]],
            [expected as u8, (expected >> 8) as u8]
        );
    }

    #[derive(Default)]
    struct FakeIo {
        writes: Vec<[u8; REPORT_LEN]>,
        reads: usize,
        timeout_at: Option<usize>,
        late_reply: Option<[u8; REPORT_LEN]>,
        fail_end: bool,
    }

    impl OutputWriter<REPORT_LEN> for FakeIo {
        type Error = std::io::Error;
        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            if self.fail_end && report.as_bytes()[3] == 2 {
                return Err(std::io::Error::other("disconnected during End"));
            }
            Ok(REPORT_LEN)
        }
    }

    impl TimedInputReader<REPORT_LEN> for FakeIo {
        type Error = std::io::Error;
        fn read_input_timeout(
            &mut self,
            report: &mut [u8; REPORT_LEN],
            timeout_ms: i32,
        ) -> Result<usize, Self::Error> {
            assert_eq!(timeout_ms, 2_000);
            self.reads += 1;
            if self.timeout_at == Some(self.reads) {
                self.late_reply = self.writes.last().copied();
                return Ok(0);
            }
            // The next read gets the delayed packet. No separate End reply arrives.
            *report = self.late_reply.take().unwrap_or([0; REPORT_LEN]);
            Ok(REPORT_LEN)
        }
    }

    #[test]
    fn matrix_matches_native_layout_sentinels() {
        assert_eq!(MATRIX_MAP.len(), 6);
        assert_eq!(MATRIX_MAP[0].len(), 21);
        assert_eq!(MATRIX_MAP[0][0], Some(0));
        assert_eq!(MATRIX_MAP[0][1], None);
        assert_eq!(MATRIX_MAP[3][17], Some(105));
        assert_eq!(MATRIX_MAP[5][20], Some(124));
    }

    struct ShortWriteIo;

    impl OutputWriter<REPORT_LEN> for ShortWriteIo {
        type Error = std::io::Error;
        fn write_output(
            &mut self,
            _report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            Ok(REPORT_LEN - 1)
        }
    }

    impl TimedInputReader<REPORT_LEN> for ShortWriteIo {
        type Error = std::io::Error;
        fn read_input_timeout(
            &mut self,
            _report: &mut [u8; REPORT_LEN],
            _: i32,
        ) -> Result<usize, Self::Error> {
            panic!("short writes must stop before an input acknowledgement")
        }
    }

    #[test]
    fn short_write_is_rejected_before_acknowledgement() {
        let mut io = ShortWriteIo;
        let err = apply_mode(
            &mut io,
            ModeSettings {
                mode: CherryMode::Static,
                brightness: 4,
                speed: 2,
                direction: 0,
                random: false,
                color: Rgb8 { r: 1, g: 2, b: 3 },
            },
        )
        .unwrap_err();
        assert!(matches!(err, CherryApplyError::Io(IoError::Write(_))));
    }

    #[test]
    fn an_invalid_frame_or_failed_begin_never_opens_a_color_session() {
        let mut io = FakeIo::default();
        assert!(matches!(
            apply_colors(&mut io, &[]),
            Err(CherryApplyError::Settings(_))
        ));
        assert_eq!((io.writes.len(), io.reads), (0, 0));
        assert!(matches!(
            apply_colors(&mut ShortWriteIo, &[Rgb8::new(1, 2, 3); LED_COUNT]),
            Err(CherryApplyError::Io(IoError::Write(_)))
        ));
    }

    #[test]
    fn a_late_reply_after_a_timeout_cannot_confirm_end() {
        for failed in [1, 3] {
            let mut io = FakeIo {
                timeout_at: Some(failed),
                ..FakeIo::default()
            };
            let colors = [Rgb8::new(1, 2, 3); LED_COUNT];
            let err = apply_colors(&mut io, &colors).unwrap_err();
            assert!(matches!(
                err,
                CherryApplyError::CloseUnconfirmed {
                    data: IoError::Timeout
                }
            ));
            assert!(err.to_string().contains("no keyboard acknowledgement"));
            assert!(err.to_string().contains("End is unconfirmed"), "{err}");
            assert_eq!(io.writes.len(), failed + 1);
            assert_eq!(io.writes.last().unwrap()[3], 2);
            assert_eq!(io.reads, failed + 1);
        }
    }

    #[test]
    fn failed_end_preserves_both_the_timeout_and_the_write_failure() {
        let mut io = FakeIo {
            timeout_at: Some(1),
            fail_end: true,
            ..FakeIo::default()
        };
        let error = apply_colors(&mut io, &[Rgb8::new(1, 2, 3); LED_COUNT]).unwrap_err();
        assert!(matches!(
            error,
            CherryApplyError::CloseFailed {
                data: IoError::Timeout,
                end: IoError::Write(_)
            }
        ));
        assert_eq!((io.writes.len(), io.reads), (2, 1));
    }

    #[test]
    fn timeouts_stop_custom_data_and_close_the_transaction_once() {
        for failed in [1, 3, 9] {
            let mut io = FakeIo {
                timeout_at: Some(failed),
                ..FakeIo::default()
            };
            let colors = [Rgb8::new(1, 2, 3); LED_COUNT];
            assert!(apply_colors(&mut io, &colors).is_err());
            let commands: Vec<_> = io.writes.iter().map(|r| r[3]).collect();
            assert_eq!(commands.len(), (failed + 1).min(9));
            assert_eq!(commands.last(), Some(&2));
            assert_eq!(commands.iter().filter(|&&cmd| cmd == 2).count(), 1);
        }
    }

    #[test]
    fn custom_transaction_acknowledges_every_native_chunk() {
        let colors = vec![Rgb8 { r: 1, g: 2, b: 3 }; LED_COUNT];
        let mut io = FakeIo::default();
        apply_colors(&mut io, &colors).unwrap();
        assert_eq!((io.writes.len(), io.reads), (9, 9));
        assert_eq!(&io.writes[0][..4], &[4, 1, 0, 1]);
        assert!(io.writes[1..8].iter().all(|r| r[3] == 0x0b));
        assert_eq!(&io.writes[8][..4], &[4, 2, 0, 2]);
    }
}
