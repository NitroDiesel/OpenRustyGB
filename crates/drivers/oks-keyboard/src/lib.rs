#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter};

pub const USB_VENDOR_ID: u16 = 0x1C4F;
pub const USB_PRODUCT_ID: u16 = 0xEE88;
pub const INTERFACE_NUMBER: i32 = 1;
pub const REPORT_LEN: usize = 65;
pub const REPORT_ID: u8 = 0x04;
pub const PHYSICAL_ROWS: usize = 6;
pub const PHYSICAL_COLUMNS: usize = 21;
pub const PHYSICAL_LED_COUNT: usize = PHYSICAL_ROWS * PHYSICAL_COLUMNS;
pub const TKL_COLUMNS: usize = 17;
pub const TKL_LED_COUNT: usize = PHYSICAL_ROWS * TKL_COLUMNS;
pub const CHUNK_LED_COUNT: usize = 14;
pub const FRAME_REPORT_COUNT: usize = PHYSICAL_LED_COUNT / CHUNK_LED_COUNT;
pub const MODE_PACKET_DELAY_MS: u64 = 2;
pub const FRAME_DELAY_MS: u64 = 5;
pub const MATRIX_NA: u32 = u32::MAX;

pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: USB_VENDOR_ID,
    product_id: USB_PRODUCT_ID,
    interface_number: Some(INTERFACE_NUMBER),
    usage_page: None,
    usage: None,
};

pub const OPTICAL_MATRIX: [[u32; PHYSICAL_COLUMNS]; PHYSICAL_ROWS] = [
    [
        0, MATRIX_NA, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, MATRIX_NA,
    ],
    [
        21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41,
    ],
    [
        42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62,
    ],
    [
        63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, MATRIX_NA, 76, MATRIX_NA, MATRIX_NA,
        MATRIX_NA, 80, 81, 82, MATRIX_NA,
    ],
    [
        84, MATRIX_NA, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, MATRIX_NA, 97, MATRIX_NA, 99,
        MATRIX_NA, 101, 102, 103, 104,
    ],
    [
        105, 106, 107, MATRIX_NA, MATRIX_NA, MATRIX_NA, 111, MATRIX_NA, MATRIX_NA, MATRIX_NA, 115,
        116, 117, 118, 119, 120, 121, 122, MATRIX_NA, 124, MATRIX_NA,
    ],
];

pub const TKL_MATRIX: [[u32; TKL_COLUMNS]; PHYSICAL_ROWS] = [
    [
        0, MATRIX_NA, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
    ],
    [
        17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33,
    ],
    [
        34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50,
    ],
    [
        51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, MATRIX_NA, 64, MATRIX_NA, MATRIX_NA,
        MATRIX_NA,
    ],
    [
        68, MATRIX_NA, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, MATRIX_NA, 81, MATRIX_NA, 83,
        MATRIX_NA,
    ],
    [
        85, 86, 87, MATRIX_NA, MATRIX_NA, MATRIX_NA, 91, MATRIX_NA, MATRIX_NA, MATRIX_NA, 95, 96,
        97, 98, 99, 100, 101,
    ],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum OksMode {
    Direct = 0x00,
    User1 = 0x01,
    User2 = 0x02,
    User3 = 0x03,
    User4 = 0x04,
    User5 = 0x05,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSettings {
    pub mode: OksMode,
    pub brightness: u8,
    pub speed: u8,
    pub direction: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Topology {
    Optical,
    Tkl,
}

impl Topology {
    #[must_use]
    pub fn from_serial(serial: &str) -> Self {
        if serial.as_bytes().first() == Some(&b'B') {
            Self::Tkl
        } else {
            Self::Optical
        }
    }

    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::Optical => PHYSICAL_LED_COUNT,
            Self::Tkl => TKL_LED_COUNT,
        }
    }

    #[must_use]
    pub const fn matrix_width(self) -> usize {
        match self {
            Self::Optical => PHYSICAL_COLUMNS,
            Self::Tkl => TKL_COLUMNS,
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum Error<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    InvalidColorCount { expected: usize, actual: usize },
    InvalidBrightness(u8),
    InvalidSpeed(u8),
    InvalidDirection(u8),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "OKS HID transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short OKS HID write: expected {expected}, wrote {actual}"
                )
            }
            Self::InvalidColorCount { expected, actual } => {
                write!(f, "OKS topology requires {expected} colors, got {actual}")
            }
            Self::InvalidBrightness(value) => write!(f, "OKS brightness {value} is outside 0..=5"),
            Self::InvalidSpeed(value) => write!(f, "OKS speed {value} is outside 0..=6"),
            Self::InvalidDirection(value) => write!(f, "OKS direction {value} is outside 0..=1"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

fn checksum(packet: &[u8]) -> u8 {
    let length = packet[1];
    let mut value = 0x35_u8
        .wrapping_add(packet[0])
        .wrapping_add(length)
        .wrapping_add(packet[2]);
    if length > 0 {
        value = value.wrapping_add(packet[3 + usize::from(length)]);
    }
    value
}

fn wrap_report(payload: &[u8]) -> OutputReport<REPORT_LEN> {
    let mut report = [0_u8; REPORT_LEN];
    report[0] = REPORT_ID;
    report[1..=payload.len()].copy_from_slice(payload);
    OutputReport::from_array(report)
}

/// Builds the native WRGB mode packet.
///
/// # Errors
/// Returns an error for brightness, speed, or direction values outside the native UI ranges.
pub fn mode_report(
    settings: ModeSettings,
) -> Result<OutputReport<REPORT_LEN>, Error<std::io::Error>> {
    if settings.brightness > 5 {
        return Err(Error::InvalidBrightness(settings.brightness));
    }
    if settings.speed > 6 {
        return Err(Error::InvalidSpeed(settings.speed));
    }
    if settings.direction > 1 {
        return Err(Error::InvalidDirection(settings.direction));
    }
    let mut payload = [0_u8; 13];
    payload[0] = 0x5C;
    payload[1] = 9;
    payload[2] = 0x15;
    payload[4] = settings.brightness;
    payload[8] = settings.mode as u8;
    payload[9] = settings.speed;
    payload[10] = settings.direction;
    payload[11] = 0xFF;
    payload[12] = 0xFF;
    payload[3] = checksum(&payload);
    Ok(wrap_report(&payload))
}

/// Returns the constructor's exact native initialization report.
///
/// # Errors
/// This uses fixed native values and therefore only fails if those values become invalid.
pub fn initialization_report() -> Result<OutputReport<REPORT_LEN>, Error<std::io::Error>> {
    mode_report(ModeSettings {
        mode: OksMode::Direct,
        brightness: 0,
        speed: 2,
        direction: 1,
    })
}

/// Builds all nine WLED reports for one logical topology frame.
///
/// # Errors
/// Returns an error unless the logical color count exactly matches the selected topology.
pub fn frame_reports(
    topology: Topology,
    colors: &[Rgb8],
) -> Result<[OutputReport<REPORT_LEN>; FRAME_REPORT_COUNT], Error<std::io::Error>> {
    if colors.len() != topology.led_count() {
        return Err(Error::InvalidColorCount {
            expected: topology.led_count(),
            actual: colors.len(),
        });
    }
    let width = topology.matrix_width();
    let mut physical = [Rgb8::BLACK; PHYSICAL_LED_COUNT];
    for (index, color) in colors.iter().enumerate() {
        let row = index / width;
        let column = index % width;
        physical[row * PHYSICAL_COLUMNS + column] = *color;
    }

    Ok(std::array::from_fn(|chunk| {
        let mut payload = [0_u8; 62];
        payload[0] = 0x5C;
        payload[1] = 58;
        payload[2] = 0x17;
        for offset in 0..CHUNK_LED_COUNT {
            let position = chunk * CHUNK_LED_COUNT + offset;
            let color = physical[position];
            let data = 4 + offset * 4;
            payload[data] = position.to_le_bytes()[0];
            payload[data + 1] = color.r;
            payload[data + 2] = color.g;
            payload[data + 3] = color.b;
        }
        payload[60] = 0xFF;
        payload[61] = 0xFF;
        payload[3] = checksum(&payload);
        wrap_report(&payload)
    }))
}

/// Sends the constructor initialization transaction and preserves its 2 ms pacing.
///
/// # Errors
/// Returns transport or short-write failures.
pub fn initialize<W: OutputWriter<REPORT_LEN>>(writer: &mut W) -> Result<(), Error<W::Error>> {
    let report = initialization_report().map_err(|error| match error {
        Error::InvalidBrightness(value) => Error::InvalidBrightness(value),
        Error::InvalidSpeed(value) => Error::InvalidSpeed(value),
        Error::InvalidDirection(value) => Error::InvalidDirection(value),
        _ => unreachable!("initialization does not perform I/O"),
    })?;
    write_report(writer, &report)?;
    thread::sleep(Duration::from_millis(MODE_PACKET_DELAY_MS));
    Ok(())
}

/// Sends one hardware-mode transaction and preserves the native 2 ms pacing.
///
/// # Errors
/// Returns validation, transport, or short-write failures.
pub fn apply_mode<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    settings: ModeSettings,
) -> Result<(), Error<W::Error>> {
    let report = mode_report(settings).map_err(|error| match error {
        Error::InvalidBrightness(value) => Error::InvalidBrightness(value),
        Error::InvalidSpeed(value) => Error::InvalidSpeed(value),
        Error::InvalidDirection(value) => Error::InvalidDirection(value),
        _ => unreachable!("mode construction does not perform I/O"),
    })?;
    write_report(writer, &report)?;
    thread::sleep(Duration::from_millis(MODE_PACKET_DELAY_MS));
    Ok(())
}

/// Sends all nine per-LED reports and then preserves the native 5 ms frame delay.
///
/// # Errors
/// Returns color-count, transport, or short-write failures.
pub fn apply_frame<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    topology: Topology,
    colors: &[Rgb8],
) -> Result<(), Error<W::Error>> {
    let reports = frame_reports(topology, colors).map_err(|error| match error {
        Error::InvalidColorCount { expected, actual } => {
            Error::InvalidColorCount { expected, actual }
        }
        _ => unreachable!("frame construction does not perform I/O"),
    })?;
    for report in &reports {
        write_report(writer, report)?;
    }
    thread::sleep(Duration::from_millis(FRAME_DELAY_MS));
    Ok(())
}

fn write_report<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    report: &OutputReport<REPORT_LEN>,
) -> Result<(), Error<W::Error>> {
    let actual = writer.write_output(report).map_err(Error::Transport)?;
    if actual != REPORT_LEN {
        return Err(Error::ShortWrite {
            expected: REPORT_LEN,
            actual,
        });
    }
    Ok(())
}

#[must_use]
pub fn description(name: &str, serial: &str) -> ControllerDescription {
    let topology = Topology::from_serial(serial);
    let modes = [
        ("Direct", OksMode::Direct, 2, 2, 1),
        ("User mode1", OksMode::User1, 2, 0, 0),
        ("User mode2", OksMode::User2, 2, 0, 0),
        ("User mode3", OksMode::User3, 2, 0, 0),
        ("User mode4", OksMode::User4, 2, 0, 0),
        ("User mode5", OksMode::User5, 2, 0, 0),
    ]
    .into_iter()
    .map(
        |(mode_name, mode, brightness, speed, _direction)| ModeDescription {
            name: mode_name.into(),
            value: mode as u32,
            color_mode: ModeColorMode::PerLed,
            speed: Some(SpeedRange {
                min: 6,
                max: 0,
                current: speed,
            }),
            brightness: Some(BrightnessRange {
                min: 0,
                max: 5,
                current: brightness,
            }),
        },
    )
    .collect();
    ControllerDescription {
        name: name.into(),
        vendor: "OKS".into(),
        description: "OKS Keyboard Device".into(),
        device_type: DeviceType::Keyboard,
        modes,
        zone_names: vec!["Keyboard".into()],
        led_names: (0..topology.led_count())
            .map(|index| format!("Key {index}"))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use super::*;

    #[derive(Default)]
    struct FakeWriter {
        reports: Vec<[u8; REPORT_LEN]>,
        short_by: usize,
    }

    impl OutputWriter<REPORT_LEN> for FakeWriter {
        type Error = io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.reports.push(*report.as_bytes());
            Ok(REPORT_LEN.saturating_sub(self.short_by))
        }
    }

    fn endpoint(interface_number: i32) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"oks-test"[..]),
            USB_VENDOR_ID,
            USB_PRODUCT_ID,
            interface_number,
            0,
            0,
            None,
            Some(Arc::from("OKS Optical Axis RGB")),
            Some(Arc::from("A123")),
        )
    }

    #[test]
    fn detector_match_is_exact_to_interface_one() {
        assert!(matches(&endpoint(1)));
        assert!(!matches(&endpoint(0)));
    }

    #[test]
    fn init_packet_is_byte_exact() {
        let report = initialization_report().unwrap();
        assert_eq!(report.as_bytes()[0], 0x04);
        assert_eq!(
            &report.as_bytes()[1..14],
            &[0x5C, 9, 0x15, 0xAE, 0, 0, 0, 0, 0, 2, 1, 0xFF, 0xFF]
        );
    }

    #[test]
    fn user_mode_packet_preserves_native_fields() {
        let report = mode_report(ModeSettings {
            mode: OksMode::User3,
            brightness: 5,
            speed: 6,
            direction: 0,
        })
        .unwrap();
        assert_eq!(
            &report.as_bytes()[1..14],
            &[0x5C, 9, 0x15, 0xAE, 5, 0, 0, 0, 3, 6, 0, 0xFF, 0xFF]
        );
    }

    #[test]
    fn optical_frame_is_nine_wled_reports_with_rgb_and_position() {
        let mut colors = [Rgb8::BLACK; PHYSICAL_LED_COUNT];
        colors[0] = Rgb8::new(1, 2, 3);
        colors[14] = Rgb8::new(4, 5, 6);
        let reports = frame_reports(Topology::Optical, &colors).unwrap();
        assert_eq!(reports.len(), 9);
        assert_eq!(
            &reports[0].as_bytes()[1..9],
            &[0x5C, 58, 0x17, 0xE1, 0, 1, 2, 3]
        );
        assert_eq!(&reports[1].as_bytes()[5..9], &[14, 4, 5, 6]);
        assert_eq!(&reports[8].as_bytes()[61..63], &[0xFF, 0xFF]);
    }

    #[test]
    fn tkl_colors_keep_native_21_column_physical_stride() {
        let mut colors = [Rgb8::BLACK; TKL_LED_COUNT];
        colors[17] = Rgb8::new(9, 8, 7);
        let reports = frame_reports(Topology::Tkl, &colors).unwrap();
        let position = 21_usize;
        let chunk = position / CHUNK_LED_COUNT;
        let offset = position % CHUNK_LED_COUNT;
        let base = 5 + offset * 4;
        assert_eq!(&reports[chunk].as_bytes()[base..base + 4], &[21, 9, 8, 7]);
    }

    #[test]
    fn topology_switches_on_serial_b_prefix() {
        assert_eq!(Topology::from_serial("B123"), Topology::Tkl);
        assert_eq!(Topology::from_serial("A123"), Topology::Optical);
        assert_eq!(Topology::Tkl.led_count(), 102);
        assert_eq!(Topology::Optical.led_count(), 126);
    }

    #[test]
    fn validation_rejects_bad_mode_and_frame_values() {
        assert!(
            mode_report(ModeSettings {
                mode: OksMode::Direct,
                brightness: 6,
                speed: 2,
                direction: 1
            })
            .is_err()
        );
        assert!(frame_reports(Topology::Optical, &[Rgb8::BLACK; 125]).is_err());
    }

    #[test]
    fn apply_detects_short_hid_write() {
        let mut writer = FakeWriter {
            short_by: 1,
            ..Default::default()
        };
        assert!(matches!(
            apply_mode(
                &mut writer,
                ModeSettings {
                    mode: OksMode::Direct,
                    brightness: 2,
                    speed: 2,
                    direction: 1,
                }
            ),
            Err(Error::ShortWrite { .. })
        ));
    }
}
