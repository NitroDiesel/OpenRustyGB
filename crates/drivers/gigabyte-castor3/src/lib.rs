#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, TimedInputReader,
    write_exact,
};

pub const OUTPUT_REPORT_LEN: usize = 6144;
pub const INPUT_REPORT_LEN: usize = 255;
pub const REPORT_ID: u8 = 0x99;
pub const INPUT_TIMEOUT_MS: i32 = 2000;
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x0414,
    product_id: 0x7A5E,
    interface_number: Some(0),
    usage_page: Some(0x0000),
    usage: Some(0x0002),
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Castor3Mode {
    Static = 0x01,
    Pulse = 0x02,
    SpectrumCycle = 0x03,
    Flash = 0x04,
    DoubleFlash = 0x05,
    Gradient = 0x06,
    ColorShift = 0x07,
    Wave = 0x08,
    Rainbow = 0x0A,
    TriColor = 0x0B,
    Spin = 0x0C,
    Switch = 0x0D,
    Off = 0xFF,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    Speed(u8),
    Brightness(u8),
    ColorCount {
        mode: Castor3Mode,
        count: usize,
        min: usize,
        max: usize,
    },
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Speed(v) => write!(f, "Castor3 speed must be in 1..=5, got {v}"),
            Self::Brightness(v) => write!(f, "Castor3 brightness must be in 1..=10, got {v}"),
            Self::ColorCount {
                mode,
                count,
                min,
                max,
            } => {
                write!(
                    f,
                    "Castor3 {mode:?} requires {min}..={max} colors, got {count}"
                )
            }
        }
    }
}
impl std::error::Error for InvalidSettings {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EffectTransaction(Vec<OutputReport<OUTPUT_REPORT_LEN>>);

impl EffectTransaction {
    /// Builds the exact native Castor3 LED effect transaction.
    ///
    /// # Errors
    /// Rejects invalid speed, brightness, or mode-specific color counts.
    pub fn new(
        mode: Castor3Mode,
        speed: u8,
        brightness: u8,
        colors: &[Rgb8],
    ) -> Result<Self, InvalidSettings> {
        if mode == Castor3Mode::Off {
            return Ok(Self(vec![
                packet(&[0xC9, 0x01, 0x00, 10, 0x02, 0x01]),
                packet(&[0xCD, 0, 0, 0]),
                packet(&[0xB6]),
            ]));
        }
        if !(1..=10).contains(&brightness) {
            return Err(InvalidSettings::Brightness(brightness));
        }
        let has_speed = mode != Castor3Mode::Static;
        if has_speed && !(1..=5).contains(&speed) {
            return Err(InvalidSettings::Speed(speed));
        }
        let (min_colors, max_colors) = color_range(mode);
        if !(min_colors..=max_colors).contains(&colors.len()) {
            return Err(InvalidSettings::ColorCount {
                mode,
                count: colors.len(),
                min: min_colors,
                max: max_colors,
            });
        }
        let (b4, b5) = match mode {
            Castor3Mode::Gradient => (brightness, 0x01),
            Castor3Mode::ColorShift => (0x08, 0x02),
            _ => (0x02, 0x01),
        };
        let wire_speed = if has_speed { speed * 20 } else { 5 * 20 };
        let mut reports = vec![packet(&[0xC9, mode as u8, wire_speed, brightness, b4, b5])];
        match color_kind(mode) {
            ColorKind::None => {}
            ColorKind::Single => {
                let c = colors[0];
                reports.push(packet(&[0xCD, c.r, c.g, c.b]));
            }
            ColorKind::Palette => {
                let mut palette = [Rgb8::new(0xFF, 0, 0); 8];
                for (i, slot) in palette.iter_mut().enumerate() {
                    *slot = colors
                        .get(i)
                        .copied()
                        .unwrap_or_else(|| colors[colors.len() - 1]);
                }
                for (i, register) in [0xB0, 0xB1, 0xB2, 0xB3].into_iter().enumerate() {
                    let a = palette[i * 2];
                    let b = palette[i * 2 + 1];
                    reports.push(packet(&[
                        register, mode as u8, a.r, a.g, a.b, b.r, b.g, b.b, 0,
                    ]));
                }
            }
        }
        reports.push(packet(&[0xB6]));
        Ok(Self(reports))
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<OUTPUT_REPORT_LEN>] {
        &self.0
    }

    /// Applies all output reports in native order.
    ///
    /// # Errors
    /// Returns the first transport or short-write error.
    pub fn apply<W: OutputWriter<OUTPUT_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        for report in &self.0 {
            write_exact(writer, report)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum ColorKind {
    None,
    Single,
    Palette,
}

const fn color_kind(mode: Castor3Mode) -> ColorKind {
    match mode {
        Castor3Mode::SpectrumCycle
        | Castor3Mode::Wave
        | Castor3Mode::Rainbow
        | Castor3Mode::Off => ColorKind::None,
        Castor3Mode::Static
        | Castor3Mode::Pulse
        | Castor3Mode::Flash
        | Castor3Mode::DoubleFlash
        | Castor3Mode::Gradient => ColorKind::Single,
        Castor3Mode::ColorShift
        | Castor3Mode::TriColor
        | Castor3Mode::Spin
        | Castor3Mode::Switch => ColorKind::Palette,
    }
}

const fn color_range(mode: Castor3Mode) -> (usize, usize) {
    match color_kind(mode) {
        ColorKind::None => (0, 0),
        ColorKind::Single => (1, 1),
        ColorKind::Palette => match mode {
            Castor3Mode::ColorShift => (1, 8),
            Castor3Mode::TriColor | Castor3Mode::Spin => (1, 3),
            Castor3Mode::Switch => (1, 2),
            _ => (0, 0),
        },
    }
}

fn packet(payload: &[u8]) -> OutputReport<OUTPUT_REPORT_LEN> {
    let mut bytes = [0; OUTPUT_REPORT_LEN];
    bytes[0] = REPORT_ID;
    bytes[1..=payload.len()].copy_from_slice(payload);
    OutputReport::from_array(bytes)
}

#[derive(Debug)]
pub enum FirmwareError<E> {
    Transport(E),
    ShortWrite(usize),
}
impl<E: fmt::Display> fmt::Display for FirmwareError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "Castor3 firmware query transport failed: {e}"),
            Self::ShortWrite(n) => write!(f, "Castor3 firmware query short write: {n} bytes"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for FirmwareError<E> {}

/// Performs the native `DE 00` firmware query and returns the decimal version byte.
///
/// # Errors
/// Returns transport or short-write failures. Nonmatching/short replies preserve native behavior as an empty version.
pub fn query_firmware<T, E>(io: &mut T) -> Result<String, FirmwareError<E>>
where
    T: OutputWriter<OUTPUT_REPORT_LEN, Error = E> + TimedInputReader<INPUT_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let report = packet(&[0xDE, 0x00]);
    let written = io.write_output(&report).map_err(FirmwareError::Transport)?;
    if written != OUTPUT_REPORT_LEN {
        return Err(FirmwareError::ShortWrite(written));
    }
    let mut response = [0; INPUT_REPORT_LEN];
    let n = io
        .read_input_timeout(&mut response, INPUT_TIMEOUT_MS)
        .map_err(FirmwareError::Transport)?;
    if n <= 1 {
        return Ok(String::new());
    }
    let offset = usize::from(response[0] == REPORT_ID);
    if n > offset + 1 && response[offset] == 0xDE {
        Ok(response[offset + 1].to_string())
    } else {
        Ok(String::new())
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

fn mode_desc(
    name: &str,
    mode: Castor3Mode,
    colors: ModeColorMode,
    speed: bool,
    brightness: bool,
) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value: mode as u32,
        color_mode: colors,
        speed: speed.then_some(SpeedRange {
            min: 1,
            max: 5,
            current: 5,
        }),
        brightness: brightness.then_some(BrightnessRange {
            min: 1,
            max: 10,
            current: 10,
        }),
    }
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "Gigabyte Aorus Waterforce X II 360".into(),
        vendor: "Gigabyte".into(),
        description: "Gigabyte Aorus Waterforce X II 360 AIO Cooler".into(),
        device_type: DeviceType::Cooler,
        modes: vec![
            mode_desc("Off", Castor3Mode::Off, ModeColorMode::None, false, false),
            mode_desc(
                "Static",
                Castor3Mode::Static,
                ModeColorMode::ModeSpecific,
                false,
                true,
            ),
            mode_desc(
                "Pulse",
                Castor3Mode::Pulse,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_desc(
                "Flash",
                Castor3Mode::Flash,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_desc(
                "Double Flash",
                Castor3Mode::DoubleFlash,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_desc(
                "Spectrum Cycle",
                Castor3Mode::SpectrumCycle,
                ModeColorMode::None,
                true,
                true,
            ),
            mode_desc(
                "Gradient",
                Castor3Mode::Gradient,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_desc(
                "Color Shift",
                Castor3Mode::ColorShift,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_desc("Wave", Castor3Mode::Wave, ModeColorMode::None, true, true),
            mode_desc(
                "Rainbow",
                Castor3Mode::Rainbow,
                ModeColorMode::None,
                true,
                true,
            ),
            mode_desc(
                "Tri-Color",
                Castor3Mode::TriColor,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_desc(
                "Spin",
                Castor3Mode::Spin,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
            mode_desc(
                "Switch",
                Castor3Mode::Switch,
                ModeColorMode::ModeSpecific,
                true,
                true,
            ),
        ],
        zone_names: vec!["LED Ring".into()],
        led_names: vec!["LED Ring".into()],
        capabilities: ControllerCapabilities::EFFECTS.union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::Arc;

    fn endpoint(interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"castor3"[..]),
            0x0414,
            0x7A5E,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn exact_matcher() {
        assert!(matches(&endpoint(0, 0, 2)));
        assert!(!matches(&endpoint(1, 0, 2)));
        assert!(!matches(&endpoint(0, 1, 2)));
        assert!(!matches(&endpoint(0, 0, 1)));
    }

    #[test]
    fn off_is_exact_three_packet_native_sequence() {
        let t = EffectTransaction::new(Castor3Mode::Off, 255, 255, &[]).unwrap();
        assert_eq!(
            &t.reports()[0].as_bytes()[..7],
            &[0x99, 0xC9, 1, 0, 10, 2, 1]
        );
        assert_eq!(&t.reports()[1].as_bytes()[..5], &[0x99, 0xCD, 0, 0, 0]);
        assert_eq!(&t.reports()[2].as_bytes()[..2], &[0x99, 0xB6]);
        assert!(
            t.reports()
                .iter()
                .all(|r| r.as_bytes()[16..].iter().all(|b| *b == 0))
        );
    }

    #[test]
    fn gradient_and_firmware_color_modes_encode_parameters() {
        let g = EffectTransaction::new(Castor3Mode::Gradient, 3, 7, &[Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(
            &g.reports()[0].as_bytes()[..7],
            &[0x99, 0xC9, 6, 60, 7, 7, 1]
        );
        let cycle = EffectTransaction::new(Castor3Mode::SpectrumCycle, 5, 10, &[]).unwrap();
        assert_eq!(cycle.reports().len(), 2);
        assert_eq!(
            &cycle.reports()[0].as_bytes()[..7],
            &[0x99, 0xC9, 3, 100, 10, 2, 1]
        );
    }

    #[test]
    fn palette_repeats_last_color_to_eight_slots() {
        let t = EffectTransaction::new(
            Castor3Mode::Switch,
            2,
            9,
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        )
        .unwrap();
        assert_eq!(t.reports().len(), 6);
        assert_eq!(
            &t.reports()[1].as_bytes()[..10],
            &[0x99, 0xB0, 0x0D, 1, 2, 3, 4, 5, 6, 0]
        );
        assert_eq!(
            &t.reports()[4].as_bytes()[..10],
            &[0x99, 0xB3, 0x0D, 4, 5, 6, 4, 5, 6, 0]
        );
    }

    #[test]
    fn validates_surface_and_model() {
        assert!(EffectTransaction::new(Castor3Mode::Pulse, 0, 10, &[Rgb8::BLACK]).is_err());
        assert!(EffectTransaction::new(Castor3Mode::Static, 255, 0, &[Rgb8::BLACK]).is_err());
        assert!(EffectTransaction::new(Castor3Mode::TriColor, 1, 1, &[]).is_err());
        let d = description();
        assert_eq!(d.modes.len(), 13);
        assert_eq!(d.zone_names, ["LED Ring"]);
        assert_eq!(d.device_type, DeviceType::Cooler);
    }

    struct Io {
        writes: Vec<[u8; OUTPUT_REPORT_LEN]>,
        response: [u8; INPUT_REPORT_LEN],
    }
    impl Default for Io {
        fn default() -> Self {
            Self {
                writes: Vec::new(),
                response: [0; INPUT_REPORT_LEN],
            }
        }
    }
    impl OutputWriter<OUTPUT_REPORT_LEN> for Io {
        type Error = io::Error;
        fn write_output(
            &mut self,
            r: &OutputReport<OUTPUT_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*r.as_bytes());
            Ok(OUTPUT_REPORT_LEN)
        }
    }
    impl TimedInputReader<INPUT_REPORT_LEN> for Io {
        type Error = io::Error;
        fn read_input_timeout(
            &mut self,
            r: &mut [u8; INPUT_REPORT_LEN],
            timeout: i32,
        ) -> Result<usize, Self::Error> {
            assert_eq!(timeout, 2000);
            *r = self.response;
            Ok(3)
        }
    }
    #[test]
    fn firmware_query_strips_optional_report_id() {
        let mut io = Io {
            response: {
                let mut r = [0; INPUT_REPORT_LEN];
                r[..3].copy_from_slice(&[0x99, 0xDE, 2]);
                r
            },
            ..Io::default()
        };
        assert_eq!(query_firmware(&mut io).unwrap(), "2");
        assert_eq!(&io.writes[0][..3], &[0x99, 0xDE, 0]);
    }
}
