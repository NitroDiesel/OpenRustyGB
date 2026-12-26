#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, FeatureReader, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport,
    OutputWriter, PendingInputReader, TimedInputReader, send_feature, write_exact,
};

pub const CERBERUS_REPORT_LEN: usize = 8;
pub const SAGARIS_REPORT_LEN: usize = 65;
pub const STRIX_REPORT_LEN: usize = 9;
pub const CERBERUS_LED_COUNT: usize = 105;
pub const SAGARIS_COLOR_COUNT: usize = 7;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AsusLegacyDevice {
    CerberusMech,
    SagarisGk1100,
    RogStrixClaw,
}

impl AsusLegacyDevice {
    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        match self {
            Self::CerberusMech => HidDeviceMatch {
                vendor_id: 0x195D,
                product_id: 0x2047,
                interface_number: Some(1),
                usage_page: Some(0xFF01),
                usage: Some(1),
            },
            Self::SagarisGk1100 => HidDeviceMatch {
                vendor_id: 0x0B05,
                product_id: 0x1835,
                interface_number: Some(1),
                usage_page: Some(0xFF02),
                usage: Some(2),
            },
            Self::RogStrixClaw => HidDeviceMatch {
                vendor_id: 0x195D,
                product_id: 0x1016,
                interface_number: Some(0),
                usage_page: Some(0xFF01),
                usage: Some(1),
            },
        }
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::CerberusMech => "ASUS Cerberus Mech",
            Self::SagarisGk1100 => "ASUS Sagaris GK1100",
            Self::RogStrixClaw => "ASUS ROG Strix Claw",
        }
    }
}

#[must_use]
pub fn match_device(endpoint: &HidEndpointInfo) -> Option<AsusLegacyDevice> {
    [
        AsusLegacyDevice::CerberusMech,
        AsusLegacyDevice::SagarisGk1100,
        AsusLegacyDevice::RogStrixClaw,
    ]
    .into_iter()
    .find(|device| device.matcher().matches(endpoint))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum CerberusMode {
    Static = 0,
    Breathing = 1,
    Reactive = 2,
    Explosion = 3,
    SpectrumCycle = 4,
    RainbowWave = 6,
    Custom = 7,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CerberusDirection {
    Vertical,
    Horizontal,
    Left,
    Right,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InvalidCerberusSettings {
    Brightness(u8),
    ColorCount(usize),
}

impl fmt::Display for InvalidCerberusSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Brightness(value) => write!(f, "brightness must be 0..=4, got {value}"),
            Self::ColorCount(value) => write!(
                f,
                "Cerberus Custom requires exactly {CERBERUS_LED_COUNT} colors, got {value}"
            ),
        }
    }
}

impl std::error::Error for InvalidCerberusSettings {}

pub const CERBERUS_LED_IDS: [u8; CERBERUS_LED_COUNT] = [
    0x0B, 0x0E, 0x09, 0x11, 0x79, 0x06, 0x0F, 0x13, 0x7C, 0x16, 0x17, 0x08, 0x0A, 0x0C, 0x4B, 0x1E,
    0x1F, 0x10, 0x12, 0x14, 0x19, 0x27, 0x18, 0x1A, 0x1C, 0x1B, 0x26, 0x20, 0x22, 0x24, 0x2E, 0x21,
    0x23, 0x25, 0x5B, 0x07, 0x2F, 0x29, 0x2B, 0x2D, 0x33, 0x37, 0x28, 0x2A, 0x2C, 0x39, 0x3F, 0x30,
    0x32, 0x34, 0x3E, 0x47, 0x38, 0x3A, 0x3C, 0x4D, 0x56, 0x46, 0x40, 0x42, 0x45, 0x7D, 0x57, 0x36,
    0x41, 0x43, 0x3D, 0x53, 0x51, 0x31, 0x44, 0x7A, 0x55, 0x54, 0x04, 0x4F, 0x66, 0x5E, 0x75, 0x48,
    0x76, 0x77, 0x73, 0x5D, 0x00, 0x6E, 0x6F, 0x65, 0x5C, 0x58, 0x59, 0x5A, 0x63, 0x64, 0x60, 0x61,
    0x62, 0x6C, 0x68, 0x69, 0x6A, 0x6B, 0x6D, 0x70, 0x72,
];

const fn cerberus_feature(command: u8, payload: [u8; 6]) -> OutputReport<CERBERUS_REPORT_LEN> {
    OutputReport::from_array([
        0x07, command, payload[0], payload[1], payload[2], payload[3], payload[4], payload[5],
    ])
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerberusInitialization(OutputReport<CERBERUS_REPORT_LEN>);

impl Default for CerberusInitialization {
    fn default() -> Self {
        Self(cerberus_feature(0x03, [1, 0, 0, 0, 0, 0]))
    }
}

impl CerberusInitialization {
    /// Selects profile one, matching native construction.
    /// # Errors
    /// Returns the feature-report transport error.
    pub fn apply<W: FeatureWriter<CERBERUS_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        send_feature(writer, &self.0)
    }
}

fn cerberus_direction(mode: CerberusMode, direction: CerberusDirection) -> u8 {
    match mode {
        CerberusMode::Explosion => u8::from(direction == CerberusDirection::Horizontal),
        CerberusMode::SpectrumCycle => u8::from(direction != CerberusDirection::Horizontal),
        CerberusMode::RainbowWave => match direction {
            CerberusDirection::Right => 1,
            _ => 0,
        },
        CerberusMode::Custom => 1,
        _ => 0,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerberusModeTransaction(Vec<OutputReport<CERBERUS_REPORT_LEN>>);

impl CerberusModeTransaction {
    /// Builds the native mode transaction. These modes are automatic-save in upstream.
    /// # Errors
    /// Rejects brightness outside 0..=4.
    pub fn new(
        mode: CerberusMode,
        color: Rgb8,
        direction: CerberusDirection,
        brightness: u8,
    ) -> Result<Self, InvalidCerberusSettings> {
        if brightness > 4 {
            return Err(InvalidCerberusSettings::Brightness(brightness));
        }
        let mut reports = Vec::new();
        if mode == CerberusMode::Custom {
            for index in 0..4 {
                reports.push(cerberus_feature(0x0E, [1, index, 0, 0, 0, 0]));
            }
        }
        reports.push(cerberus_feature(
            0x0A,
            [1, mode as u8, cerberus_direction(mode, direction), 0, 0, 0],
        ));
        reports.push(cerberus_feature(
            0x0B,
            [1, mode as u8, color.r, color.g, color.b, 0],
        ));
        reports.push(cerberus_feature(0x0C, [1, brightness, 0, 0, 0, 0]));
        Ok(Self(reports))
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<CERBERUS_REPORT_LEN>] {
        &self.0
    }

    /// Sends the mode transaction.
    /// # Errors
    /// Returns the first feature-report transport error.
    pub fn apply<W: FeatureWriter<CERBERUS_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.0 {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CerberusCustomColors(Vec<OutputReport<CERBERUS_REPORT_LEN>>);

impl CerberusCustomColors {
    /// Builds 105 native key reports plus the `key=255` terminator.
    /// # Errors
    /// Rejects any color count other than 105.
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidCerberusSettings> {
        if colors.len() != CERBERUS_LED_COUNT {
            return Err(InvalidCerberusSettings::ColorCount(colors.len()));
        }
        let mut reports = Vec::with_capacity(CERBERUS_LED_COUNT + 1);
        for (key, color) in CERBERUS_LED_IDS.into_iter().zip(colors.iter().copied()) {
            reports.push(cerberus_feature(
                0x0D,
                [1, key, color.r, color.g, color.b, 0],
            ));
        }
        reports.push(cerberus_feature(0x0D, [1, 0xFF, 0, 0, 0, 0]));
        Ok(Self(reports))
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<CERBERUS_REPORT_LEN>] {
        &self.0
    }

    /// Sends the per-key reports.
    /// # Errors
    /// Returns the first feature-report transport error.
    pub fn apply<W: FeatureWriter<CERBERUS_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.0 {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum SagarisMode {
    Off = 0,
    Static = 1,
    Spiral = 2,
    Custom = 3,
    Breathing = 4,
    Reactive = 5,
    StarryNight = 6,
    Laser = 7,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SagarisState {
    pub mode: u8,
    pub brightness: u8,
    pub speed: u8,
    pub color_index: u8,
}

impl Default for SagarisState {
    fn default() -> Self {
        Self {
            mode: 1,
            brightness: 3,
            speed: 0,
            color_index: 0,
        }
    }
}

#[derive(Debug)]
pub enum SagarisIoError<E> {
    Output(ExactWriteError<E>),
    Input(E),
}

impl<E: fmt::Display> fmt::Display for SagarisIoError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Output(error) => write!(f, "Sagaris output failed: {error}"),
            Self::Input(error) => write!(f, "Sagaris input failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for SagarisIoError<E> {}

fn clear_pending<W>(io: &mut W) -> Result<(), W::Error>
where
    W: PendingInputReader<SAGARIS_REPORT_LEN>,
{
    let mut buffer = [0; SAGARIS_REPORT_LEN];
    while io.read_pending(&mut buffer)? > 0 {}
    Ok(())
}

/// Reads the native Sagaris mode state after flushing pending responses.
/// # Errors
/// Returns a HID transport error. A 100 ms timeout returns the same native default state.
pub fn query_sagaris_state<W>(
    io: &mut W,
) -> Result<SagarisState, SagarisIoError<<W as OutputWriter<SAGARIS_REPORT_LEN>>::Error>>
where
    W: OutputWriter<SAGARIS_REPORT_LEN>
        + PendingInputReader<
            SAGARIS_REPORT_LEN,
            Error = <W as OutputWriter<SAGARIS_REPORT_LEN>>::Error,
        > + TimedInputReader<SAGARIS_REPORT_LEN, Error = <W as OutputWriter<SAGARIS_REPORT_LEN>>::Error>,
{
    clear_pending(io).map_err(SagarisIoError::Input)?;
    let mut request_bytes = [0; SAGARIS_REPORT_LEN];
    request_bytes[..3].copy_from_slice(&[0x06, 0x0B, 0x03]);
    let request = OutputReport::from_array(request_bytes);
    write_exact(io, &request).map_err(SagarisIoError::Output)?;
    let mut response = [0; SAGARIS_REPORT_LEN];
    let read = io
        .read_input_timeout(&mut response, 100)
        .map_err(SagarisIoError::Input)?;
    if read == 0 {
        return Ok(SagarisState::default());
    }
    Ok(SagarisState {
        mode: response[3],
        brightness: response[4],
        speed: response[5],
        color_index: response[6],
    })
}

/// Reads all seven native Sagaris 4-bit global colors.
/// # Errors
/// Returns the HID transport error; an individual 100 ms timeout preserves native black fallback.
pub fn query_sagaris_colors<W>(
    io: &mut W,
) -> Result<
    [Rgb8; SAGARIS_COLOR_COUNT],
    SagarisIoError<<W as OutputWriter<SAGARIS_REPORT_LEN>>::Error>,
>
where
    W: OutputWriter<SAGARIS_REPORT_LEN>
        + PendingInputReader<
            SAGARIS_REPORT_LEN,
            Error = <W as OutputWriter<SAGARIS_REPORT_LEN>>::Error,
        > + TimedInputReader<SAGARIS_REPORT_LEN, Error = <W as OutputWriter<SAGARIS_REPORT_LEN>>::Error>,
{
    clear_pending(io).map_err(SagarisIoError::Input)?;
    let mut request_bytes = [0; SAGARIS_REPORT_LEN];
    request_bytes[..3].copy_from_slice(&[0x06, 0x0B, 0x05]);
    let request = OutputReport::from_array(request_bytes);
    write_exact(io, &request).map_err(SagarisIoError::Output)?;
    let mut colors = [Rgb8::BLACK; SAGARIS_COLOR_COUNT];
    for color in &mut colors {
        let mut response = [0; SAGARIS_REPORT_LEN];
        if io
            .read_input_timeout(&mut response, 100)
            .map_err(SagarisIoError::Input)?
            > 0
        {
            *color = Rgb8::new(
                response[4].saturating_mul(16),
                response[5].saturating_mul(16),
                response[6].saturating_mul(16),
            );
        }
    }
    Ok(colors)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SagarisModeTransaction {
    reports: Vec<OutputReport<SAGARIS_REPORT_LEN>>,
}

impl SagarisModeTransaction {
    /// Builds the native automatic-save update. If `mode_changed` is false, global colors are rewritten first.
    /// # Errors
    /// Rejects brightness/speed outside 0..=3.
    pub fn new(
        mode: SagarisMode,
        brightness: u8,
        speed: u8,
        colors: &[Rgb8],
        mode_changed: bool,
    ) -> Result<Self, &'static str> {
        if brightness > 3 {
            return Err("brightness must be 0..=3");
        }
        if speed > 3 {
            return Err("speed must be 0..=3");
        }
        let expected = match mode {
            SagarisMode::Off => 0,
            SagarisMode::Static | SagarisMode::Reactive => 1,
            _ => 7,
        };
        if colors.len() != expected {
            return Err("Sagaris mode color count does not match upstream");
        }
        let mut reports = Vec::new();
        if !mode_changed {
            for (index, color) in (0u8..).zip(colors.iter()) {
                let mut bytes = [0; SAGARIS_REPORT_LEN];
                bytes[..8].copy_from_slice(&[
                    0x06,
                    0x0B,
                    0x04,
                    0,
                    index,
                    color.r / 16,
                    color.g / 16,
                    color.b / 16,
                ]);
                reports.push(OutputReport::from_array(bytes));
            }
        }
        let color_index = u8::from(mode == SagarisMode::StarryNight) * 7;
        let mut bytes = [0; SAGARIS_REPORT_LEN];
        bytes[..7].copy_from_slice(&[0x06, 0x0B, 0x01, mode as u8, brightness, speed, color_index]);
        reports.push(OutputReport::from_array(bytes));
        Ok(Self { reports })
    }

    #[must_use]
    pub fn reports(&self) -> &[OutputReport<SAGARIS_REPORT_LEN>] {
        &self.reports
    }

    /// Sends native color/mode reports and consumes the 20 ms mode acknowledgement.
    /// # Errors
    /// Returns the first HID transport error or short write.
    pub fn apply<W>(
        &self,
        io: &mut W,
    ) -> Result<(), SagarisIoError<<W as OutputWriter<SAGARIS_REPORT_LEN>>::Error>>
    where
        W: OutputWriter<SAGARIS_REPORT_LEN>
            + PendingInputReader<
                SAGARIS_REPORT_LEN,
                Error = <W as OutputWriter<SAGARIS_REPORT_LEN>>::Error,
            > + TimedInputReader<
                SAGARIS_REPORT_LEN,
                Error = <W as OutputWriter<SAGARIS_REPORT_LEN>>::Error,
            >,
    {
        if let Some((mode_report, color_reports)) = self.reports.split_last() {
            for report in color_reports {
                write_exact(io, report).map_err(SagarisIoError::Output)?;
            }
            clear_pending(io).map_err(SagarisIoError::Input)?;
            write_exact(io, mode_report).map_err(SagarisIoError::Output)?;
        }
        let mut response = [0; SAGARIS_REPORT_LEN];
        io.read_input_timeout(&mut response, 20)
            .map_err(SagarisIoError::Input)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StrixMode {
    Off,
    On,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StrixModeTransaction([OutputReport<STRIX_REPORT_LEN>; 2]);

impl StrixModeTransaction {
    #[must_use]
    pub fn new(mode: StrixMode) -> Self {
        let on = mode == StrixMode::On;
        Self([
            OutputReport::from_array([0x07, 0x07, 0x01, u8::from(on), 0, 0, 0, 0, 0]),
            OutputReport::from_array([0x07, 0x0A, 0x01, 0, u8::from(on) * 255, 0, 0, 0, 0]),
        ])
    }

    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<STRIX_REPORT_LEN>; 2] {
        &self.0
    }

    /// Sends the two native automatic-save feature reports.
    /// # Errors
    /// Returns the first feature-report transport error.
    pub fn apply<W: FeatureWriter<STRIX_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), W::Error> {
        for report in &self.0 {
            send_feature(writer, report)?;
        }
        Ok(())
    }
}

/// Executes the native Strix firmware feature exchange (`07 80`, then report-id 07 read).
/// # Errors
/// Returns the feature transport error.
pub fn query_strix_firmware<W>(
    io: &mut W,
) -> Result<String, <W as FeatureWriter<STRIX_REPORT_LEN>>::Error>
where
    W: FeatureWriter<STRIX_REPORT_LEN>
        + FeatureReader<STRIX_REPORT_LEN, Error = <W as FeatureWriter<STRIX_REPORT_LEN>>::Error>,
{
    send_feature(
        io,
        &OutputReport::from_array([0x07, 0x80, 0, 0, 0, 0, 0, 0, 0]),
    )?;
    let mut response = [0; STRIX_REPORT_LEN];
    response[0] = 0x07;
    io.get_feature_report(&mut response)?;
    Ok(format!("{}{}", response[1], response[2]))
}

fn mode(
    name: &str,
    value: u8,
    color_mode: ModeColorMode,
    brightness: Option<BrightnessRange>,
    speed: Option<SpeedRange>,
) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value: u32::from(value),
        color_mode,
        brightness,
        speed,
    }
}

#[must_use]
#[allow(clippy::too_many_lines)]
pub fn description(device: AsusLegacyDevice) -> ControllerDescription {
    match device {
        AsusLegacyDevice::CerberusMech => ControllerDescription {
            name: device.name().into(),
            vendor: "ASUS".into(),
            description: "ASUS Cerberus Keyboard Device".into(),
            device_type: DeviceType::Keyboard,
            modes: vec![
                mode(
                    "Custom",
                    0,
                    ModeColorMode::PerLed,
                    Some(BrightnessRange {
                        min: 0,
                        max: 4,
                        current: 4,
                    }),
                    None,
                ),
                mode(
                    "Static",
                    0,
                    ModeColorMode::ModeSpecific,
                    Some(BrightnessRange {
                        min: 0,
                        max: 4,
                        current: 4,
                    }),
                    None,
                ),
                mode(
                    "Breathing",
                    1,
                    ModeColorMode::ModeSpecific,
                    Some(BrightnessRange {
                        min: 0,
                        max: 4,
                        current: 4,
                    }),
                    None,
                ),
                mode(
                    "Reactive",
                    2,
                    ModeColorMode::ModeSpecific,
                    Some(BrightnessRange {
                        min: 0,
                        max: 4,
                        current: 4,
                    }),
                    None,
                ),
                mode(
                    "Explosion",
                    3,
                    ModeColorMode::ModeSpecific,
                    Some(BrightnessRange {
                        min: 0,
                        max: 4,
                        current: 4,
                    }),
                    None,
                ),
                mode(
                    "Spectrum Cycle",
                    4,
                    ModeColorMode::None,
                    Some(BrightnessRange {
                        min: 0,
                        max: 4,
                        current: 4,
                    }),
                    None,
                ),
                mode(
                    "Rainbow Wave",
                    6,
                    ModeColorMode::None,
                    Some(BrightnessRange {
                        min: 0,
                        max: 4,
                        current: 4,
                    }),
                    None,
                ),
            ],
            zone_names: vec!["Keyboard".into()],
            led_names: (1..=CERBERUS_LED_COUNT)
                .map(|i| format!("Key {i}"))
                .collect(),
            capabilities: ControllerCapabilities::PER_LED_COLOR
                .union(ControllerCapabilities::EFFECTS)
                .union(ControllerCapabilities::BRIGHTNESS),
        },
        AsusLegacyDevice::SagarisGk1100 => ControllerDescription {
            name: device.name().into(),
            vendor: "ASUS".into(),
            description: "ASUS Sagaris Keyboard Device".into(),
            device_type: DeviceType::Keyboard,
            modes: vec![
                mode("Off", 0, ModeColorMode::None, None, None),
                mode(
                    "Static",
                    1,
                    ModeColorMode::ModeSpecific,
                    Some(BrightnessRange {
                        min: 0,
                        max: 3,
                        current: 3,
                    }),
                    None,
                ),
                mode(
                    "Spiral",
                    2,
                    ModeColorMode::ModeSpecific,
                    Some(BrightnessRange {
                        min: 0,
                        max: 3,
                        current: 3,
                    }),
                    Some(SpeedRange {
                        min: 0,
                        max: 3,
                        current: 2,
                    }),
                ),
                mode(
                    "Custom",
                    3,
                    ModeColorMode::ModeSpecific,
                    Some(BrightnessRange {
                        min: 0,
                        max: 3,
                        current: 3,
                    }),
                    None,
                ),
                mode(
                    "Breathing",
                    4,
                    ModeColorMode::ModeSpecific,
                    None,
                    Some(SpeedRange {
                        min: 0,
                        max: 3,
                        current: 3,
                    }),
                ),
                mode(
                    "Reactive",
                    5,
                    ModeColorMode::ModeSpecific,
                    Some(BrightnessRange {
                        min: 0,
                        max: 3,
                        current: 3,
                    }),
                    Some(SpeedRange {
                        min: 0,
                        max: 3,
                        current: 2,
                    }),
                ),
                mode(
                    "Starry Night",
                    6,
                    ModeColorMode::ModeSpecific,
                    Some(BrightnessRange {
                        min: 0,
                        max: 3,
                        current: 2,
                    }),
                    Some(SpeedRange {
                        min: 0,
                        max: 3,
                        current: 3,
                    }),
                ),
                mode(
                    "Laser",
                    7,
                    ModeColorMode::ModeSpecific,
                    Some(BrightnessRange {
                        min: 0,
                        max: 3,
                        current: 2,
                    }),
                    Some(SpeedRange {
                        min: 0,
                        max: 3,
                        current: 3,
                    }),
                ),
            ],
            zone_names: vec!["Keyboard".into()],
            led_names: vec![],
            capabilities: ControllerCapabilities::EFFECTS.union(ControllerCapabilities::BRIGHTNESS),
        },
        AsusLegacyDevice::RogStrixClaw => ControllerDescription {
            name: device.name().into(),
            vendor: "ASUS".into(),
            description: "ASUS Legacy Mouse Device".into(),
            device_type: DeviceType::Mouse,
            modes: vec![
                mode("Off", 0, ModeColorMode::None, None, None),
                mode("On", 1, ModeColorMode::None, None, None),
            ],
            zone_names: vec!["Scroll Wheel".into(), "Logo".into()],
            led_names: vec!["Scroll Wheel LED".into(), "Logo LED".into()],
            capabilities: ControllerCapabilities::EFFECTS,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::Arc;

    fn endpoint(device: AsusLegacyDevice) -> HidEndpointInfo {
        let m = device.matcher();
        HidEndpointInfo::new(
            Arc::from(&b"asus-legacy-test"[..]),
            m.vendor_id,
            m.product_id,
            m.interface_number.unwrap(),
            m.usage_page.unwrap(),
            m.usage.unwrap(),
            None,
            None,
            None,
        )
    }

    #[test]
    fn exact_detectors_match_all_three_submodels() {
        for device in [
            AsusLegacyDevice::CerberusMech,
            AsusLegacyDevice::SagarisGk1100,
            AsusLegacyDevice::RogStrixClaw,
        ] {
            assert_eq!(match_device(&endpoint(device)), Some(device));
        }
        let mut wrong = endpoint(AsusLegacyDevice::CerberusMech);
        wrong.interface_number = 0;
        assert_eq!(match_device(&wrong), None);
    }

    #[test]
    fn cerberus_packets_preserve_profile_mode_and_key_protocol() {
        let tx = CerberusModeTransaction::new(
            CerberusMode::Static,
            Rgb8::new(1, 2, 3),
            CerberusDirection::Vertical,
            4,
        )
        .unwrap();
        assert_eq!(tx.reports()[0].as_bytes(), &[7, 0x0A, 1, 0, 0, 0, 0, 0]);
        assert_eq!(tx.reports()[1].as_bytes(), &[7, 0x0B, 1, 0, 1, 2, 3, 0]);
        let colors = [Rgb8::new(4, 5, 6); CERBERUS_LED_COUNT];
        let custom = CerberusCustomColors::new(&colors).unwrap();
        assert_eq!(
            custom.reports()[0].as_bytes(),
            &[7, 0x0D, 1, 0x0B, 4, 5, 6, 0]
        );
        assert_eq!(
            custom.reports().last().unwrap().as_bytes(),
            &[7, 0x0D, 1, 0xFF, 0, 0, 0, 0]
        );
    }

    #[test]
    fn cerberus_custom_mode_sends_four_mode_bitmask_reports() {
        let tx = CerberusModeTransaction::new(
            CerberusMode::Custom,
            Rgb8::BLACK,
            CerberusDirection::Left,
            4,
        )
        .unwrap();
        assert_eq!(tx.reports().len(), 7);
        assert_eq!(tx.reports()[0].as_bytes(), &[7, 0x0E, 1, 0, 0, 0, 0, 0]);
        assert_eq!(tx.reports()[4].as_bytes(), &[7, 0x0A, 1, 7, 1, 0, 0, 0]);
    }

    #[test]
    fn sagaris_serializer_preserves_4bit_colors_and_starry_index() {
        let colors = [Rgb8::new(0xFF, 0x80, 0x10); 7];
        let tx =
            SagarisModeTransaction::new(SagarisMode::StarryNight, 2, 3, &colors, false).unwrap();
        assert_eq!(
            &tx.reports()[0].as_bytes()[..8],
            &[6, 0x0B, 4, 0, 0, 15, 8, 1]
        );
        assert_eq!(
            &tx.reports().last().unwrap().as_bytes()[..7],
            &[6, 0x0B, 1, 6, 2, 3, 7]
        );
    }

    #[test]
    fn strix_on_off_reports_are_exact() {
        let on = StrixModeTransaction::new(StrixMode::On);
        assert_eq!(on.reports()[0].as_bytes(), &[7, 7, 1, 1, 0, 0, 0, 0, 0]);
        assert_eq!(on.reports()[1].as_bytes(), &[7, 10, 1, 0, 255, 0, 0, 0, 0]);
    }

    #[derive(Debug, Default)]
    struct QueryIo {
        writes: Vec<[u8; 65]>,
        reads: Vec<[u8; 65]>,
    }
    impl OutputWriter<65> for QueryIo {
        type Error = io::Error;
        fn write_output(&mut self, r: &OutputReport<65>) -> Result<usize, Self::Error> {
            self.writes.push(*r.as_bytes());
            Ok(65)
        }
    }
    impl PendingInputReader<65> for QueryIo {
        type Error = io::Error;
        fn read_pending(&mut self, _: &mut [u8; 65]) -> Result<usize, Self::Error> {
            Ok(0)
        }
    }
    impl TimedInputReader<65> for QueryIo {
        type Error = io::Error;
        fn read_input_timeout(&mut self, b: &mut [u8; 65], _: i32) -> Result<usize, Self::Error> {
            if self.reads.is_empty() {
                return Ok(0);
            }
            *b = self.reads.remove(0);
            Ok(65)
        }
    }

    #[test]
    fn sagaris_queries_preserve_request_and_timeout_fallback() {
        let mut io = QueryIo::default();
        assert_eq!(
            query_sagaris_state(&mut io).unwrap(),
            SagarisState::default()
        );
        assert_eq!(&io.writes[0][..3], &[6, 0x0B, 3]);
    }

    #[test]
    fn metadata_shapes_match_upstream() {
        let c = description(AsusLegacyDevice::CerberusMech);
        assert_eq!(c.modes.len(), 7);
        assert_eq!(c.led_names.len(), 105);
        let s = description(AsusLegacyDevice::SagarisGk1100);
        assert_eq!(s.modes.len(), 8);
        let m = description(AsusLegacyDevice::RogStrixClaw);
        assert_eq!(m.zone_names, ["Scroll Wheel", "Logo"]);
    }
}
