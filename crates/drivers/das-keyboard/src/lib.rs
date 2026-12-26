#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    FeatureReader, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport,
};

pub const LED_COUNT: usize = 131;
pub const MATRIX_WIDTH: usize = 21;
pub const MATRIX_HEIGHT: usize = 7;
pub const FEATURE_READ_LEN: usize = 8;
pub const MODERN_COLOR_REPORT_LEN: usize = 11;
pub const MODERN_Q_REPORT_LEN: usize = 9;
pub const MODERN_APPLY_REPORT_LEN: usize = 6;
pub const MODERN_INIT_REPORT_LEN: usize = 5;
pub const TRADITIONAL_REPORT_LEN: usize = 8;
pub const FIRMWARE_DELAY: Duration = Duration::from_micros(300);

pub const MATCH_Q4: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x24F0,
    product_id: 0x2037,
    interface_number: Some(1),
    usage_page: Some(0x0001),
    usage: Some(0x0080),
};
pub const MATCH_Q5: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x24F0,
    product_id: 0x2020,
    interface_number: Some(1),
    usage_page: None,
    usage: None,
};
pub const MATCH_Q5S: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x24F0,
    product_id: 0x209A,
    interface_number: Some(1),
    usage_page: None,
    usage: None,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Q4,
    Q5,
    Q5S,
}

impl Model {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Q4 => "Das Keyboard Q4 RGB",
            Self::Q5 => "Das Keyboard Q5 RGB",
            Self::Q5S => "Das Keyboard Q5S RGB",
        }
    }
    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        match self {
            Self::Q4 => MATCH_Q4,
            Self::Q5 => MATCH_Q5,
            Self::Q5S => MATCH_Q5S,
        }
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    [Model::Q4, Model::Q5, Model::Q5S]
        .into_iter()
        .find(|model| model.matcher().matches(endpoint))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Mode {
    Direct = 0x01,
    Flashing = 0x1F,
    Breathing = 0x08,
    SpectrumCycle = 0x14,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layout {
    Us,
    Eu,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransferMode {
    Modern,
    Traditional,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Initialization {
    pub transfer: TransferMode,
    pub version: String,
    pub layout: Layout,
}

#[derive(Debug)]
pub enum InitializeError<E> {
    Transport(E),
    InvalidResponse,
    UnsupportedLayout,
}
impl<E: fmt::Display> fmt::Display for InitializeError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "Das Keyboard HID transaction failed: {e}"),
            Self::InvalidResponse => {
                f.write_str("Das Keyboard returned an invalid feature response")
            }
            Self::UnsupportedLayout => {
                f.write_str("Das Keyboard firmware did not expose a supported layout")
            }
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for InitializeError<E> {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidColorCount(pub usize);
impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Das Keyboard requires {LED_COUNT} colors, got {}",
            self.0
        )
    }
}
impl std::error::Error for InvalidColorCount {}

#[must_use]
pub const fn modern_initialize_report() -> OutputReport<MODERN_INIT_REPORT_LEN> {
    OutputReport::from_array([0x01, 0xEA, 0x02, 0xB0, 0x58])
}

#[must_use]
pub const fn modern_apply_report() -> OutputReport<MODERN_APPLY_REPORT_LEN> {
    OutputReport::from_array([0x01, 0xEA, 0x03, 0x78, 0x0A, 0x9B])
}

#[must_use]
pub const fn modern_color_report(
    key_id: u8,
    mode: Mode,
    color: Rgb8,
) -> OutputReport<MODERN_COLOR_REPORT_LEN> {
    let data = [
        0xEA, 0x08, 0x78, 0x08, key_id, mode as u8, color.r, color.g, color.b,
    ];
    OutputReport::from_array([
        0x01,
        data[0],
        data[1],
        data[2],
        data[3],
        data[4],
        data[5],
        data[6],
        data[7],
        data[8],
        xor(&data),
    ])
}

#[must_use]
pub const fn modern_q_button_report(color: Rgb8) -> OutputReport<MODERN_Q_REPORT_LEN> {
    let data = [0xEA, 0x06, 0x78, 0x06, color.r, color.g, color.b];
    OutputReport::from_array([
        0x01,
        data[0],
        data[1],
        data[2],
        data[3],
        data[4],
        data[5],
        data[6],
        xor(&data),
    ])
}

const fn xor(bytes: &[u8]) -> u8 {
    let mut value = 0;
    let mut i = 0;
    while i < bytes.len() {
        value ^= bytes[i];
        i += 1;
    }
    value
}

#[must_use]
pub fn traditional_reports(command: &[u8]) -> Vec<OutputReport<TRADITIONAL_REPORT_LEN>> {
    let checksum = xor(command);
    let mut payload = command.to_vec();
    payload.push(checksum);
    let mut reports = Vec::new();
    for chunk in payload.chunks(7) {
        let mut bytes = [0; TRADITIONAL_REPORT_LEN];
        bytes[0] = 1;
        bytes[1..=chunk.len()].copy_from_slice(chunk);
        reports.push(OutputReport::from_array(bytes));
    }
    reports
}

fn read_response<R, E>(io: &mut R) -> Result<Vec<u8>, InitializeError<E>>
where
    R: FeatureReader<FEATURE_READ_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let mut received = Vec::new();
    let mut checksum = 0u8;
    loop {
        let mut report = [0; FEATURE_READ_LEN];
        report[0] = 1;
        io.get_feature_report(&mut report)
            .map_err(InitializeError::Transport)?;
        if report[0] == 0 {
            break;
        }
        for byte in report {
            checksum ^= byte;
            received.push(byte);
        }
    }
    if checksum != 0 {
        return Err(InitializeError::InvalidResponse);
    }
    if received.len() <= 1 {
        return Ok(Vec::new());
    }
    let response_size = usize::from(received[1]);
    if response_size + 2 > received.len() || response_size == 0 {
        return Err(InitializeError::InvalidResponse);
    }
    Ok(received[2..2 + response_size.saturating_sub(1)].to_vec())
}

/// Performs the native firmware/layout handshake and selects the modern or legacy transfer path.
///
/// # Errors
/// Returns a transport error, malformed-response error, or unsupported-layout error.
pub fn initialize<T, E>(io: &mut T) -> Result<Initialization, InitializeError<E>>
where
    T: FeatureWriter<MODERN_INIT_REPORT_LEN, Error = E>
        + FeatureWriter<TRADITIONAL_REPORT_LEN, Error = E>
        + FeatureReader<FEATURE_READ_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    FeatureWriter::<MODERN_INIT_REPORT_LEN>::send_feature_report(io, &modern_initialize_report())
        .map_err(InitializeError::Transport)?;
    let mut response = read_response(io)?;
    let transfer;
    if response.is_empty() {
        for report in traditional_reports(&[0xEA, 0x02, 0xB0]) {
            FeatureWriter::<TRADITIONAL_REPORT_LEN>::send_feature_report(io, &report)
                .map_err(InitializeError::Transport)?;
            thread::sleep(FIRMWARE_DELAY);
        }
        response = read_response(io)?;
        transfer = TransferMode::Traditional;
    } else {
        transfer = TransferMode::Modern;
    }
    let mut native_buffer = [0u8; 65];
    let copy = response.len().min(native_buffer.len());
    native_buffer[..copy].copy_from_slice(&response[..copy]);
    let version_bytes = &native_buffer[2..];
    let end = version_bytes
        .iter()
        .position(|b| *b == 0)
        .unwrap_or(version_bytes.len());
    let version = String::from_utf8_lossy(&version_bytes[..end]).into_owned();
    if version.len() < 5 {
        return Err(InitializeError::UnsupportedLayout);
    }
    let layout_id = &version[3..5];
    let layout = if layout_id == "16" || layout_id == "63" {
        Layout::Us
    } else {
        Layout::Eu
    };
    Ok(Initialization {
        transfer,
        version,
        layout,
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ColorTransaction {
    mode: Mode,
    colors: [Rgb8; LED_COUNT],
}
impl ColorTransaction {
    /// Builds one native per-key lighting transaction.
    ///
    /// # Errors
    /// Returns [`InvalidColorCount`] unless exactly 131 logical colors are supplied.
    pub fn new(mode: Mode, colors: &[Rgb8]) -> Result<Self, InvalidColorCount> {
        let colors: [Rgb8; LED_COUNT] = colors
            .try_into()
            .map_err(|_| InvalidColorCount(colors.len()))?;
        Ok(Self { mode, colors })
    }
    /// Sends all changed key packets as a complete native transaction followed by Apply.
    ///
    /// # Errors
    /// Returns the first HID feature-report transport error.
    ///
    /// # Panics
    /// The fixed 131-entry color array guarantees every enumerated key index fits in `u8`.
    pub fn apply<T, E>(&self, io: &mut T, transfer: TransferMode) -> Result<(), E>
    where
        T: FeatureWriter<MODERN_COLOR_REPORT_LEN, Error = E>
            + FeatureWriter<MODERN_Q_REPORT_LEN, Error = E>
            + FeatureWriter<MODERN_APPLY_REPORT_LEN, Error = E>
            + FeatureWriter<TRADITIONAL_REPORT_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        for (index, color) in self.colors.iter().copied().enumerate() {
            let key = u8::try_from(index).expect("131 Das Keyboard LEDs fit in u8");
            match (transfer, key) {
                (TransferMode::Modern, 130) => {
                    FeatureWriter::<MODERN_Q_REPORT_LEN>::send_feature_report(
                        io,
                        &modern_q_button_report(color),
                    )?;
                }
                (TransferMode::Modern, _) => {
                    FeatureWriter::<MODERN_COLOR_REPORT_LEN>::send_feature_report(
                        io,
                        &modern_color_report(key, self.mode, color),
                    )?;
                }
                (TransferMode::Traditional, 130) => {
                    for report in
                        traditional_reports(&[0xEA, 0x06, 0x78, 0x06, color.r, color.g, color.b])
                    {
                        FeatureWriter::<TRADITIONAL_REPORT_LEN>::send_feature_report(io, &report)?;
                        thread::sleep(FIRMWARE_DELAY);
                    }
                }
                (TransferMode::Traditional, _) => {
                    for report in traditional_reports(&[
                        0xEA,
                        0x08,
                        0x78,
                        0x08,
                        key,
                        self.mode as u8,
                        color.r,
                        color.g,
                        color.b,
                    ]) {
                        FeatureWriter::<TRADITIONAL_REPORT_LEN>::send_feature_report(io, &report)?;
                        thread::sleep(FIRMWARE_DELAY);
                    }
                }
            }
            if transfer == TransferMode::Modern {
                thread::sleep(FIRMWARE_DELAY);
            }
        }
        match transfer {
            TransferMode::Modern => FeatureWriter::<MODERN_APPLY_REPORT_LEN>::send_feature_report(
                io,
                &modern_apply_report(),
            )?,
            TransferMode::Traditional => {
                for report in traditional_reports(&[0xEA, 0x03, 0x78, 0x0A]) {
                    FeatureWriter::<TRADITIONAL_REPORT_LEN>::send_feature_report(io, &report)?;
                    thread::sleep(FIRMWARE_DELAY);
                }
            }
        }
        Ok(())
    }
}

pub const US_MATRIX: [[Option<u8>; MATRIX_WIDTH]; MATRIX_HEIGHT] = [
    [
        None, None, None, None, None, None, None, None, None, None, None, None, None, None, None,
        None, None, None, None, None, None,
    ],
    [
        Some(5),
        None,
        Some(17),
        Some(23),
        Some(29),
        Some(35),
        Some(41),
        Some(47),
        Some(53),
        Some(59),
        Some(65),
        Some(71),
        Some(77),
        Some(83),
        Some(89),
        Some(95),
        Some(101),
        Some(127),
        Some(128),
        Some(129),
        Some(130),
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
        Some(76),
        Some(82),
        Some(88),
        Some(94),
        Some(100),
        Some(106),
        Some(112),
        Some(118),
        Some(124),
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
        Some(7),
        Some(87),
        Some(93),
        Some(99),
        Some(105),
        Some(111),
        Some(117),
        Some(123),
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
        None,
        Some(80),
        None,
        None,
        None,
        Some(104),
        Some(110),
        Some(116),
        None,
    ],
    [
        Some(1),
        None,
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
        Some(79),
        None,
        None,
        Some(91),
        None,
        Some(103),
        Some(109),
        Some(115),
        Some(122),
    ],
    [
        Some(0),
        Some(6),
        Some(12),
        None,
        None,
        None,
        Some(36),
        None,
        None,
        None,
        Some(60),
        Some(66),
        Some(72),
        Some(78),
        Some(84),
        Some(90),
        Some(96),
        Some(102),
        None,
        Some(114),
        None,
    ],
];
pub const EU_MATRIX: [[Option<u8>; MATRIX_WIDTH]; MATRIX_HEIGHT] = [
    [
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(126),
        None,
        None,
        None,
    ],
    US_MATRIX[1],
    US_MATRIX[2],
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
        None,
        Some(87),
        Some(93),
        Some(99),
        Some(105),
        Some(111),
        Some(117),
        Some(123),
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
        Some(81),
        Some(80),
        None,
        None,
        None,
        Some(104),
        Some(110),
        Some(116),
        None,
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
        Some(79),
        None,
        None,
        Some(91),
        None,
        Some(103),
        Some(109),
        Some(115),
        Some(122),
    ],
    US_MATRIX[6],
];

#[must_use]
pub fn description(model: Model) -> ControllerDescription {
    let mode_descriptions = [
        ("Direct", Mode::Direct),
        ("Flashing", Mode::Flashing),
        ("Breathing", Mode::Breathing),
        ("Spectrum Cycle", Mode::SpectrumCycle),
    ]
    .into_iter()
    .map(|(name, mode)| ModeDescription {
        name: name.into(),
        value: u32::from(mode as u8),
        color_mode: ModeColorMode::PerLed,
        speed: None,
        brightness: None,
    })
    .collect();
    ControllerDescription {
        name: model.name().into(),
        vendor: "Metadot".into(),
        description: "Das Keyboard Device".into(),
        device_type: DeviceType::Keyboard,
        modes: mode_descriptions,
        zone_names: vec!["Keyboard".into()],
        led_names: (0..LED_COUNT).map(|i| format!("Key {i}")).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    fn ep(pid: u16, interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"das"[..]),
            0x24F0,
            pid,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }
    #[test]
    fn detector_matches_are_exact() {
        assert_eq!(match_model(&ep(0x2037, 1, 1, 0x80)), Some(Model::Q4));
        assert!(match_model(&ep(0x2037, 1, 1, 0x81)).is_none());
        assert_eq!(match_model(&ep(0x2020, 1, 0xFF00, 7)), Some(Model::Q5));
        assert!(match_model(&ep(0x209A, 2, 0, 0)).is_none());
    }
    #[test]
    fn modern_packets_are_byte_exact() {
        assert_eq!(
            modern_initialize_report().as_bytes(),
            &[1, 0xEA, 2, 0xB0, 0x58]
        );
        assert_eq!(
            modern_color_report(3, Mode::Breathing, Rgb8::new(1, 2, 3)).as_bytes(),
            &[1, 0xEA, 8, 0x78, 8, 3, 8, 1, 2, 3, 0x99]
        );
        assert_eq!(
            modern_q_button_report(Rgb8::new(1, 2, 3)).as_bytes(),
            &[1, 0xEA, 6, 0x78, 6, 1, 2, 3, 0x92]
        );
        assert_eq!(
            modern_apply_report().as_bytes(),
            &[1, 0xEA, 3, 0x78, 0x0A, 0x9B]
        );
    }
    #[test]
    fn traditional_chunking_preserves_checksum() {
        let reports = traditional_reports(&[0xEA, 8, 0x78, 8, 3, 8, 1, 2, 3]);
        assert_eq!(reports.len(), 2);
        assert_eq!(reports[0].as_bytes(), &[1, 0xEA, 8, 0x78, 8, 3, 8, 1]);
        assert_eq!(reports[1].as_bytes(), &[1, 2, 3, 0x99, 0, 0, 0, 0]);
    }
    #[test]
    fn matrices_and_metadata_preserve_native_shape() {
        assert_eq!(US_MATRIX[1][20], Some(130));
        assert_eq!(EU_MATRIX[0][17], Some(126));
        let d = description(Model::Q4);
        assert_eq!(
            d.modes.iter().map(|m| m.value).collect::<Vec<_>>(),
            vec![1, 0x1F, 8, 0x14]
        );
        assert_eq!(d.led_names.len(), 131);
    }
    #[test]
    fn exact_color_count_is_required() {
        assert!(ColorTransaction::new(Mode::Direct, &vec![Rgb8::BLACK; 130]).is_err());
        assert!(ColorTransaction::new(Mode::Direct, &vec![Rgb8::BLACK; 131]).is_ok());
    }
}
