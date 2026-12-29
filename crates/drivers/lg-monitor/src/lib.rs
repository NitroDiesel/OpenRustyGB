#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, write_exact,
};

pub const OUTPUT_REPORT_LEN: usize = 65;
pub const LED_COUNT: usize = 48;
pub const DIRECT_KEEPALIVE_INTERVAL: Duration = Duration::from_millis(500);
pub const KEEPALIVE_POLL_INTERVAL: Duration = Duration::from_millis(15);

#[must_use]
pub const fn direct_keepalive_due(elapsed: Duration) -> bool {
    elapsed.as_millis() > DIRECT_KEEPALIVE_INTERVAL.as_millis()
}

pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x043E,
    product_id: 0x9A8A,
    interface_number: Some(1),
    usage_page: Some(0xFF01),
    usage: Some(0x0001),
};

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LgMode {
    Off = 0x00,
    Static = 0x01,
    SpectrumCycle = 0x05,
    RainbowWave = 0x06,
    Direct = 0x08,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ControllerState {
    pub on: bool,
    pub direct_mode_enabled: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidSettings {
    ColorCount { expected: usize, actual: usize },
    Brightness(u8),
    StaticColorMissing,
    DirectIsNotPersistent,
}

impl fmt::Display for InvalidSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount { expected, actual } => {
                write!(f, "LG Direct mode requires {expected} colors, got {actual}")
            }
            Self::Brightness(value) => write!(f, "LG brightness must be 1..=12, got {value}"),
            Self::StaticColorMissing => f.write_str("LG Static mode requires one color"),
            Self::DirectIsNotPersistent => {
                f.write_str("LG Direct mode is a reversible per-LED path, not a persistent mode")
            }
        }
    }
}

impl std::error::Error for InvalidSettings {}

fn xor(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |value, byte| value ^ byte)
}

fn command_report(command: u8, payload: &[u8]) -> OutputReport<OUTPUT_REPORT_LEN> {
    let mut bytes = [0; OUTPUT_REPORT_LEN];
    bytes[1] = 0x53;
    bytes[2] = 0x43;
    bytes[3] = command;
    bytes[4] = 0x02;
    bytes[5] = u8::try_from(payload.len()).expect("LG command payloads are at most four bytes");
    bytes[6..6 + payload.len()].copy_from_slice(payload);
    let checksum_index = 6 + payload.len();
    bytes[checksum_index] = xor(&bytes[1..checksum_index]);
    bytes[checksum_index + 1] = 0x45;
    bytes[checksum_index + 2] = 0x44;
    OutputReport::from_array(bytes)
}

fn mode_report(mode: LgMode) -> OutputReport<OUTPUT_REPORT_LEN> {
    command_report(0xCA, &[0x03, mode as u8])
}

fn brightness_report(brightness: u8) -> OutputReport<OUTPUT_REPORT_LEN> {
    command_report(0xCF, &[0x01, brightness])
}

fn power_report(on: bool) -> OutputReport<OUTPUT_REPORT_LEN> {
    command_report(0xCF, &[if on { 0x01 } else { 0x02 }, 0x00])
}

fn static_color_report(color: Rgb8) -> OutputReport<OUTPUT_REPORT_LEN> {
    command_report(0xCD, &[LgMode::Static as u8, color.r, color.g, color.b])
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectTransaction {
    reports: Vec<OutputReport<OUTPUT_REPORT_LEN>>,
    resulting_state: ControllerState,
}

impl DirectTransaction {
    /// Builds the native first/subsequent Direct update sequence for the current state.
    ///
    /// # Errors
    /// Returns [`InvalidSettings::ColorCount`] unless exactly 48 LED colors are provided.
    pub fn new(colors: &[Rgb8], state: ControllerState) -> Result<Self, InvalidSettings> {
        if colors.len() != LED_COUNT {
            return Err(InvalidSettings::ColorCount {
                expected: LED_COUNT,
                actual: colors.len(),
            });
        }
        let mut reports = Vec::with_capacity(5);
        if !state.on {
            reports.push(power_report(true));
        }
        if !state.direct_mode_enabled {
            reports.push(mode_report(LgMode::Direct));
        }

        let mut data = [0; 192];
        data[..6].copy_from_slice(&[0x53, 0x43, 0xC1, 0x02, 0x91, 0x00]);
        let mut offset = 6;
        for color in colors {
            data[offset..offset + 3].copy_from_slice(&[color.r, color.g, color.b]);
            offset += 3;
        }
        data[offset] = xor(&data[..offset]);
        data[offset + 1] = 0x45;
        data[offset + 2] = 0x44;
        for chunk in data.as_chunks::<64>().0 {
            let mut report = [0; OUTPUT_REPORT_LEN];
            report[1..].copy_from_slice(chunk);
            reports.push(OutputReport::from_array(report));
        }

        Ok(Self {
            reports,
            resulting_state: ControllerState {
                on: true,
                direct_mode_enabled: true,
            },
        })
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<OUTPUT_REPORT_LEN>] {
        &self.reports
    }

    #[must_use]
    pub const fn resulting_state(&self) -> ControllerState {
        self.resulting_state
    }

    /// # Errors
    /// Returns the first transport or short-write error and sends no later report.
    pub fn apply<W: OutputWriter<OUTPUT_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        for report in &self.reports {
            write_exact(writer, report)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PersistentModeTransaction {
    reports: Vec<OutputReport<OUTPUT_REPORT_LEN>>,
    resulting_state: ControllerState,
}

impl PersistentModeTransaction {
    /// Builds one native automatic-save hardware-mode transaction.
    ///
    /// # Errors
    /// Rejects Direct, out-of-range brightness, or Static without a color.
    pub fn new(
        mode: LgMode,
        brightness: u8,
        color: Option<Rgb8>,
        state: ControllerState,
    ) -> Result<Self, InvalidSettings> {
        if mode == LgMode::Direct {
            return Err(InvalidSettings::DirectIsNotPersistent);
        }
        if matches!(
            mode,
            LgMode::Static | LgMode::SpectrumCycle | LgMode::RainbowWave
        ) && !(1..=12).contains(&brightness)
        {
            return Err(InvalidSettings::Brightness(brightness));
        }
        let reports = match mode {
            LgMode::Off => vec![power_report(false)],
            LgMode::Static => vec![
                mode_report(mode),
                brightness_report(brightness),
                static_color_report(color.ok_or(InvalidSettings::StaticColorMissing)?),
            ],
            LgMode::SpectrumCycle | LgMode::RainbowWave => {
                vec![mode_report(mode), brightness_report(brightness)]
            }
            LgMode::Direct => unreachable!(),
        };
        Ok(Self {
            reports,
            resulting_state: ControllerState {
                on: if mode == LgMode::Off { false } else { state.on },
                direct_mode_enabled: false,
            },
        })
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<OUTPUT_REPORT_LEN>] {
        &self.reports
    }

    #[must_use]
    pub const fn resulting_state(&self) -> ControllerState {
        self.resulting_state
    }

    /// # Errors
    /// Returns the first transport or short-write error and sends no later report.
    pub fn apply<W: OutputWriter<OUTPUT_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        for report in &self.reports {
            write_exact(writer, report)?;
        }
        Ok(())
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn description(device_name: &str) -> ControllerDescription {
    let brightness = Some(BrightnessRange {
        min: 1,
        max: 12,
        current: 12,
    });
    ControllerDescription {
        name: device_name.into(),
        vendor: "LG".into(),
        description: "LG Monitor".into(),
        device_type: DeviceType::Monitor,
        modes: vec![
            ModeDescription {
                name: "Direct".into(),
                value: 0x08,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: None,
            },
            ModeDescription {
                name: "Static".into(),
                value: 0x01,
                color_mode: ModeColorMode::ModeSpecific,
                speed: None,
                brightness,
            },
            ModeDescription {
                name: "Spectrum Cycle".into(),
                value: 0x05,
                color_mode: ModeColorMode::None,
                speed: None,
                brightness,
            },
            ModeDescription {
                name: "Rainbow Wave".into(),
                value: 0x06,
                color_mode: ModeColorMode::None,
                speed: None,
                brightness,
            },
            ModeDescription {
                name: "Off".into(),
                value: 0x00,
                color_mode: ModeColorMode::None,
                speed: None,
                brightness: None,
            },
        ],
        zone_names: vec!["Screen".into()],
        led_names: (1..=LED_COUNT)
            .map(|index| format!("LED {index}"))
            .collect(),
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

    fn endpoint(interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"lg-test"[..]),
            0x043E,
            0x9A8A,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detector_match_is_exact() {
        assert!(matches(&endpoint(1, 0xFF01, 0x0001)));
        assert!(!matches(&endpoint(0, 0xFF01, 0x0001)));
        assert!(!matches(&endpoint(1, 0xFF01, 0x0002)));
    }

    #[test]
    fn first_direct_update_preserves_native_setup_and_three_fragments() {
        let colors: Vec<_> = (0..LED_COUNT)
            .map(|index| {
                let index = u8::try_from(index).unwrap();
                Rgb8::new(index, index + 1, index + 2)
            })
            .collect();
        let tx = DirectTransaction::new(&colors, ControllerState::default()).unwrap();
        assert_eq!(tx.reports.len(), 5);
        assert_eq!(
            &tx.reports[0].as_bytes()[1..11],
            &[0x53, 0x43, 0xCF, 0x02, 0x02, 0x01, 0x00, 0xDE, 0x45, 0x44]
        );
        assert_eq!(
            &tx.reports[1].as_bytes()[1..11],
            &[0x53, 0x43, 0xCA, 0x02, 0x02, 0x03, 0x08, 0xD1, 0x45, 0x44]
        );
        assert_eq!(
            &tx.reports[2].as_bytes()[1..10],
            &[0x53, 0x43, 0xC1, 0x02, 0x91, 0x00, 0x00, 0x01, 0x02]
        );
        assert_eq!(
            tx.reports[4].as_bytes()[1 + 22],
            xor(&[0x53, 0x43, 0xC1, 0x02, 0x91, 0x00]
                .into_iter()
                .chain(colors.iter().flat_map(|c| [c.r, c.g, c.b]))
                .collect::<Vec<_>>())
        );
        assert_eq!(
            tx.resulting_state(),
            ControllerState {
                on: true,
                direct_mode_enabled: true
            }
        );
    }

    #[test]
    fn subsequent_direct_update_only_sends_rgb_fragments() {
        let tx = DirectTransaction::new(
            &[Rgb8::new(1, 2, 3); LED_COUNT],
            ControllerState {
                on: true,
                direct_mode_enabled: true,
            },
        )
        .unwrap();
        assert_eq!(tx.reports.len(), 3);
    }

    #[test]
    fn persistent_mode_reports_match_native_layout() {
        let static_tx = PersistentModeTransaction::new(
            LgMode::Static,
            12,
            Some(Rgb8::new(1, 2, 3)),
            ControllerState::default(),
        )
        .unwrap();
        assert_eq!(static_tx.reports.len(), 3);
        assert_eq!(
            &static_tx.reports[0].as_bytes()[1..11],
            &[0x53, 0x43, 0xCA, 0x02, 0x02, 0x03, 0x01, 0xD8, 0x45, 0x44]
        );
        assert_eq!(
            &static_tx.reports[1].as_bytes()[1..11],
            &[0x53, 0x43, 0xCF, 0x02, 0x02, 0x01, 0x0C, 0xD2, 0x45, 0x44]
        );
        assert_eq!(
            &static_tx.reports[2].as_bytes()[1..13],
            &[
                0x53, 0x43, 0xCD, 0x02, 0x04, 0x01, 0x01, 0x02, 0x03, 0xDA, 0x45, 0x44
            ]
        );
        assert!(
            PersistentModeTransaction::new(
                LgMode::Static,
                0,
                Some(Rgb8::BLACK),
                ControllerState::default()
            )
            .is_err()
        );
        assert!(
            PersistentModeTransaction::new(LgMode::Direct, 12, None, ControllerState::default())
                .is_err()
        );
    }

    #[test]
    fn metadata_preserves_native_shape() {
        let device = description("LG 27GN950-B Monitor");
        assert_eq!(device.modes.len(), 5);
        assert_eq!(device.zone_names, ["Screen"]);
        assert_eq!(device.led_names.len(), LED_COUNT);
        assert_eq!(device.modes[1].brightness.unwrap().max, 12);
        assert!(!direct_keepalive_due(Duration::from_millis(500)));
        assert!(direct_keepalive_due(Duration::from_millis(501)));
        assert_eq!(KEEPALIVE_POLL_INTERVAL, Duration::from_millis(15));
    }
}
