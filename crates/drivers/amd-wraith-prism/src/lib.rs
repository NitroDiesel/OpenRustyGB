#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport, OutputWriter,
};

pub const REPORT_LEN: usize = 65;
pub const INPUT_LEN: usize = 64;
pub const LED_COUNT: usize = 17;
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x2516,
    product_id: 0x0051,
    interface_number: Some(1),
    usage_page: Some(0xFF00),
    usage: None,
};
pub const LED_IDS: [u8; LED_COUNT] = [
    0x00, 0x01, 0x08, 0x07, 0x06, 0x05, 0x04, 0x03, 0x02, 0x10, 0x0F, 0x0E, 0x0D, 0x0C, 0x0B, 0x0A,
    0x09,
];

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Mode {
    Breathing = 0x01,
    SpectrumCycle = 0x02,
    RainbowWave = 0x07,
    Bounce = 0x08,
    Chase = 0x09,
    Swirl = 0x0A,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectColors {
    None,
    Random,
    Specific([Rgb8; 3]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Effect {
    pub mode: Mode,
    pub speed: u8,
    pub brightness: u8,
    pub colors: EffectColors,
}

#[derive(Debug)]
pub enum Error<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    InvalidSpeed(u8),
    InvalidBrightness { mode: Mode, value: u8 },
    InvalidColors(Mode),
    InvalidColorCount(usize),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "AMD Wraith Prism HID transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short AMD Wraith Prism write: expected {expected}, got {actual}"
                )
            }
            Self::InvalidSpeed(value) => {
                write!(f, "AMD Wraith Prism speed {value} is outside 0..=4")
            }
            Self::InvalidBrightness { mode, value } => {
                write!(
                    f,
                    "AMD Wraith Prism {mode:?} brightness {value} is out of range"
                )
            }
            Self::InvalidColors(mode) => {
                write!(f, "invalid color selection for AMD Wraith Prism {mode:?}")
            }
            Self::InvalidColorCount(value) => {
                write!(f, "AMD Wraith Prism Direct requires 17 colors, got {value}")
            }
        }
    }
}
impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

fn exchange<T, E>(io: &mut T, report: [u8; REPORT_LEN]) -> Result<[u8; INPUT_LEN], Error<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<INPUT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let actual = io
        .write_output(&OutputReport::from_array(report))
        .map_err(Error::Transport)?;
    if actual != REPORT_LEN {
        return Err(Error::ShortWrite {
            expected: REPORT_LEN,
            actual,
        });
    }
    let mut response = [0_u8; INPUT_LEN];
    let _ = io.read_input(&mut response).map_err(Error::Transport)?;
    Ok(response)
}

/// Performs the native firmware request and parses alternating response bytes 8..=22.
///
/// # Errors
/// Returns transport or short-write errors.
pub fn firmware<T, E>(io: &mut T) -> Result<String, Error<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<INPUT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let mut report = [0_u8; REPORT_LEN];
    report[1] = 0x12;
    report[2] = 0x20;
    let response = exchange(io, report)?;
    let mut output = String::new();
    for index in (0x08..0x18).step_by(2) {
        if response[index] == 0 {
            break;
        }
        output.push(char::from(response[index]));
    }
    Ok(output)
}

fn enable_report(direct: bool) -> [u8; REPORT_LEN] {
    let mut report = [0_u8; REPORT_LEN];
    report[1] = 0x41;
    report[2] = if direct { 0x03 } else { 0x80 };
    report
}

fn apply_report() -> [u8; REPORT_LEN] {
    let mut report = [0_u8; REPORT_LEN];
    report[1..6].copy_from_slice(&[0x51, 0x28, 0, 0, 0xE0]);
    report
}

fn direct_report(ids: &[u8], colors: &[Rgb8]) -> [u8; REPORT_LEN] {
    let mut report = [0_u8; REPORT_LEN];
    report[1] = 0xC0;
    report[2] = 0x01;
    report[3] = u8::try_from(ids.len()).expect("native direct packet contains at most 15 LEDs");
    for (index, (&id, color)) in ids.iter().zip(colors).enumerate() {
        let offset = 5 + index * 4;
        report[offset..offset + 4].copy_from_slice(&[id, color.r, color.g, color.b]);
    }
    report
}

fn remap_report(ring_channel: u8) -> [u8; REPORT_LEN] {
    let mut report = [0_u8; REPORT_LEN];
    report[..26].copy_from_slice(&[
        0, 0x51, 0xA0, 0x01, 0, 0, 0x03, 0, 0, 0x05, 0x06, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07,
        0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07, 0x07,
    ]);
    for value in &mut report[0x0B..=0x19] {
        *value = ring_channel;
    }
    report
}

fn effect_report(
    channel: u8,
    speed: u8,
    random: bool,
    mode: u8,
    brightness: u8,
    color: Rgb8,
) -> [u8; REPORT_LEN] {
    let mut report = [0xFF_u8; REPORT_LEN];
    report[0] = 0;
    report[1..5].copy_from_slice(&[0x51, 0x2C, 0x01, 0]);
    report[5] = channel;
    report[6] = speed;
    report[7] = if random { 0x80 } else { 0 };
    report[8] = mode;
    report[9] = 0xFF;
    report[10] = brightness;
    report[11..14].copy_from_slice(&[color.r, color.g, color.b]);
    report[14..17].fill(0);
    report
}

const FAN_LOGO_SPEED: [[u8; 5]; 4] = [
    [0; 5],
    [0xFF; 5],
    [0x96, 0x8C, 0x80, 0x6E, 0x68],
    [0x3C, 0x37, 0x31, 0x2C, 0x26],
];
const RING_SPEED: [[u8; 5]; 12] = [
    [0xFF; 5],
    [0x3C, 0x37, 0x31, 0x2C, 0x26],
    [0x96, 0x8C, 0x80, 0x6E, 0x68],
    [0; 5],
    [0; 5],
    [0; 5],
    [0; 5],
    [0x72, 0x68, 0x64, 0x62, 0x61],
    [0; 5],
    [0x77, 0x74, 0x6E, 0x6B, 0x67],
    [0x77, 0x74, 0x6E, 0x6B, 0x67],
    [0; 5],
];
const RING_MODE_VALUE: [u8; 12] = [0xFF, 0x03, 0xFF, 0, 0, 0, 0, 0x05, 0xFF, 0xC3, 0x4A, 0x05];

/// Applies the complete native Direct lifecycle: enable, apply, logo/fan packet, ring packet.
///
/// # Errors
/// Rejects non-17 color arrays and returns transport/short-write errors.
pub fn apply_direct<T, E>(io: &mut T, colors: &[Rgb8]) -> Result<(), Error<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<INPUT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    if colors.len() != LED_COUNT {
        return Err(Error::InvalidColorCount(colors.len()));
    }
    exchange(io, enable_report(true))?;
    exchange(io, apply_report())?;
    exchange(io, direct_report(&LED_IDS[..2], &colors[..2]))?;
    exchange(io, direct_report(&LED_IDS[2..], &colors[2..]))?;
    Ok(())
}

impl Effect {
    /// Validates and applies the native effect setup/update sequence.
    ///
    /// # Errors
    /// Rejects incompatible settings and returns transport/short-write errors.
    pub fn apply<T, E>(self, io: &mut T) -> Result<(), Error<E>>
    where
        T: OutputWriter<REPORT_LEN, Error = E> + InputReader<INPUT_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        if self.speed > 4 {
            return Err(Error::InvalidSpeed(self.speed));
        }
        let max_brightness = if self.mode == Mode::SpectrumCycle {
            0x7F
        } else {
            0xFF
        };
        if self.brightness > max_brightness {
            return Err(Error::InvalidBrightness {
                mode: self.mode,
                value: self.brightness,
            });
        }
        let color_capable = matches!(self.mode, Mode::Breathing | Mode::Chase | Mode::Swirl);
        if color_capable != !matches!(self.colors, EffectColors::None) {
            return Err(Error::InvalidColors(self.mode));
        }

        let random = self.colors == EffectColors::Random;
        let colors = match self.colors {
            EffectColors::Specific(colors) => colors,
            EffectColors::None | EffectColors::Random => [Rgb8::BLACK; 3],
        };
        let channel = self.mode as u8;
        let speed_index = usize::from(self.speed);
        let ring_speed = RING_SPEED[usize::from(channel)][speed_index];
        let ring_mode = RING_MODE_VALUE[usize::from(channel)];

        let (fan_logo_mode, fan_logo_brightness) = match self.mode {
            Mode::Breathing => (3_u8, self.brightness),
            Mode::RainbowWave | Mode::Bounce => (2, self.brightness >> 1),
            Mode::SpectrumCycle => (2, self.brightness),
            Mode::Chase | Mode::Swirl if random => (2, self.brightness),
            Mode::Chase | Mode::Swirl => (1, self.brightness),
        };
        let fan_logo_speed = FAN_LOGO_SPEED[usize::from(fan_logo_mode)][speed_index];

        exchange(io, enable_report(false))?;
        exchange(
            io,
            effect_report(
                5,
                fan_logo_speed,
                random,
                fan_logo_mode,
                fan_logo_brightness,
                colors[0],
            ),
        )?;
        exchange(
            io,
            effect_report(
                6,
                fan_logo_speed,
                random,
                fan_logo_mode,
                fan_logo_brightness,
                colors[1],
            ),
        )?;
        exchange(io, remap_report(channel))?;
        exchange(
            io,
            effect_report(
                channel,
                ring_speed,
                random,
                ring_mode,
                self.brightness,
                colors[2],
            ),
        )?;
        exchange(io, apply_report())?;
        Ok(())
    }
}

#[must_use]
pub fn description() -> ControllerDescription {
    let speed = Some(SpeedRange {
        min: 0,
        max: 4,
        current: 2,
    });
    let normal_brightness = Some(BrightnessRange {
        min: 0,
        max: 255,
        current: 255,
    });
    let cycle_brightness = Some(BrightnessRange {
        min: 0,
        max: 127,
        current: 127,
    });
    let mode = |name: &str, value: Mode, colors: ModeColorMode, brightness| ModeDescription {
        name: name.into(),
        value: u32::from(value as u8),
        color_mode: colors,
        speed,
        brightness,
    };
    ControllerDescription {
        name: "AMD Wraith Prism".into(),
        vendor: "Cooler Master".into(),
        description: "AMD Wraith Prism Device".into(),
        device_type: DeviceType::Cooler,
        modes: vec![
            ModeDescription {
                name: "Direct".into(),
                value: 0xFF,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: 0,
                    current: 0,
                }),
            },
            mode(
                "Breathing",
                Mode::Breathing,
                ModeColorMode::ModeSpecific,
                normal_brightness,
            ),
            mode(
                "Spectrum Cycle",
                Mode::SpectrumCycle,
                ModeColorMode::None,
                cycle_brightness,
            ),
            mode(
                "Rainbow Wave",
                Mode::RainbowWave,
                ModeColorMode::None,
                normal_brightness,
            ),
            mode(
                "Bounce",
                Mode::Bounce,
                ModeColorMode::None,
                normal_brightness,
            ),
            mode(
                "Chase",
                Mode::Chase,
                ModeColorMode::ModeSpecific,
                normal_brightness,
            ),
            mode(
                "Swirl",
                Mode::Swirl,
                ModeColorMode::ModeSpecific,
                normal_brightness,
            ),
        ],
        zone_names: vec!["Logo".into(), "Fan".into(), "Ring".into()],
        led_names: std::iter::once("Logo LED".into())
            .chain(std::iter::once("Fan LED".into()))
            .chain((0..15).map(|_| "Ring LED".into()))
            .collect(),
        capabilities: ControllerCapabilities::PER_LED_COLOR
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;
    use std::sync::Arc;

    struct FakeIo {
        writes: Vec<[u8; REPORT_LEN]>,
        reads: usize,
        response: [u8; INPUT_LEN],
    }
    impl Default for FakeIo {
        fn default() -> Self {
            Self {
                writes: Vec::new(),
                reads: 0,
                response: [0; INPUT_LEN],
            }
        }
    }
    impl OutputWriter<REPORT_LEN> for FakeIo {
        type Error = Infallible;
        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(REPORT_LEN)
        }
    }
    impl InputReader<INPUT_LEN> for FakeIo {
        type Error = Infallible;
        fn read_input(&mut self, report: &mut [u8; INPUT_LEN]) -> Result<usize, Self::Error> {
            *report = self.response;
            self.reads += 1;
            Ok(INPUT_LEN)
        }
    }
    fn endpoint(interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"amd"[..]),
            0x2516,
            0x0051,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detector_is_exact_ip_with_wildcard_usage() {
        assert!(matches(&endpoint(1, 0xFF00, 1)));
        assert!(matches(&endpoint(1, 0xFF00, 0x77)));
        assert!(!matches(&endpoint(0, 0xFF00, 1)));
        assert!(!matches(&endpoint(1, 0xFF01, 1)));
    }

    #[test]
    fn firmware_request_and_parser_match_native_offsets() {
        let mut io = FakeIo::default();
        for (offset, byte) in [(8, b'1'), (10, b'.'), (12, b'2'), (14, b'.'), (16, b'3')] {
            io.response[offset] = byte;
        }
        assert_eq!(firmware(&mut io).unwrap(), "1.2.3");
        assert_eq!(&io.writes[0][..4], &[0, 0x12, 0x20, 0]);
    }

    #[test]
    fn direct_is_enable_apply_then_two_native_led_packets() {
        let colors: Vec<_> = (0..17).map(|i| Rgb8::new(i, i + 1, i + 2)).collect();
        let mut io = FakeIo::default();
        apply_direct(&mut io, &colors).unwrap();
        assert_eq!(io.writes.len(), 4);
        assert_eq!(&io.writes[0][..3], &[0, 0x41, 0x03]);
        assert_eq!(&io.writes[1][..6], &[0, 0x51, 0x28, 0, 0, 0xE0]);
        assert_eq!(
            &io.writes[2][..13],
            &[0, 0xC0, 1, 2, 0, 0, 0, 1, 2, 1, 1, 2, 3]
        );
        assert_eq!(io.writes[3][3], 15);
        assert_eq!(io.writes[3][5], 0x08);
        assert_eq!(io.reads, 4);
    }

    #[test]
    fn breathing_sequence_and_speed_table_are_exact() {
        let mut io = FakeIo::default();
        Effect {
            mode: Mode::Breathing,
            speed: 2,
            brightness: 200,
            colors: EffectColors::Specific([
                Rgb8::new(1, 2, 3),
                Rgb8::new(4, 5, 6),
                Rgb8::new(7, 8, 9),
            ]),
        }
        .apply(&mut io)
        .unwrap();
        assert_eq!(io.writes.len(), 6);
        assert_eq!(&io.writes[0][..3], &[0, 0x41, 0x80]);
        assert_eq!(&io.writes[1][5..14], &[5, 0x31, 0, 3, 0xFF, 200, 1, 2, 3]);
        assert_eq!(io.writes[3][0x0B], 1);
        assert_eq!(&io.writes[4][5..14], &[1, 0x31, 0, 3, 0xFF, 200, 7, 8, 9]);
    }

    #[test]
    fn rainbow_halves_fan_logo_brightness_only() {
        let mut io = FakeIo::default();
        Effect {
            mode: Mode::RainbowWave,
            speed: 4,
            brightness: 200,
            colors: EffectColors::None,
        }
        .apply(&mut io)
        .unwrap();
        assert_eq!(io.writes[1][10], 100);
        assert_eq!(io.writes[2][10], 100);
        assert_eq!(io.writes[4][6], 0x61);
        assert_eq!(io.writes[4][10], 200);
    }

    #[test]
    fn chase_random_switches_fan_logo_to_color_cycle() {
        let mut io = FakeIo::default();
        Effect {
            mode: Mode::Chase,
            speed: 0,
            brightness: 255,
            colors: EffectColors::Random,
        }
        .apply(&mut io)
        .unwrap();
        assert_eq!(io.writes[1][8], 2);
        assert_eq!(io.writes[1][7], 0x80);
        assert_eq!(io.writes[4][8], 0xC3);
    }

    #[test]
    fn invalid_settings_are_rejected_before_io() {
        let mut io = FakeIo::default();
        assert!(
            Effect {
                mode: Mode::SpectrumCycle,
                speed: 5,
                brightness: 0,
                colors: EffectColors::None
            }
            .apply(&mut io)
            .is_err()
        );
        assert!(
            Effect {
                mode: Mode::SpectrumCycle,
                speed: 2,
                brightness: 128,
                colors: EffectColors::None
            }
            .apply(&mut io)
            .is_err()
        );
        assert!(
            Effect {
                mode: Mode::Breathing,
                speed: 2,
                brightness: 255,
                colors: EffectColors::None
            }
            .apply(&mut io)
            .is_err()
        );
        assert_eq!(io.writes.len(), 0);
    }

    #[test]
    fn metadata_preserves_modes_zones_and_leds() {
        let d = description();
        assert_eq!(d.modes.len(), 7);
        assert_eq!(d.zone_names, ["Logo", "Fan", "Ring"]);
        assert_eq!(d.led_names.len(), 17);
    }
}
