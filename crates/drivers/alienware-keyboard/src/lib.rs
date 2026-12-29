#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    ExactWriteError, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter,
    send_feature, write_exact,
};

pub const VENDOR_ID: u16 = 0x04F2;
pub const AW410K_PID: u16 = 0x1968;
pub const AW510K_PID: u16 = 0x1830;
pub const INTERFACE_NUMBER: i32 = 0x02;
pub const USAGE_PAGE: u16 = 0xFF00;
pub const USAGE: u16 = 0x01;
pub const REPORT_LEN: usize = 65;
pub const AW410K_LED_COUNT: usize = 107;
pub const AW510K_LED_COUNT: usize = 106;
pub const KEYS_PER_PACKET: usize = 4;
pub const COMMIT_IDLE: Duration = Duration::from_millis(20);
pub const FEATURE_IDLE: Duration = Duration::from_millis(10);
pub const WRITE_IDLE: Duration = Duration::from_millis(2);

pub const AW410K_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: AW410K_PID,
    interface_number: Some(INTERFACE_NUMBER),
    usage_page: Some(USAGE_PAGE),
    usage: Some(USAGE),
};

pub const AW510K_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: VENDOR_ID,
    product_id: AW510K_PID,
    interface_number: Some(INTERFACE_NUMBER),
    usage_page: Some(USAGE_PAGE),
    usage: Some(USAGE),
};

pub const MATCHES: [HidDeviceMatch; 2] = [AW410K_MATCH, AW510K_MATCH];

pub const AW410K_LED_INDICES: [u8; AW410K_LED_COUNT] = [
    0xB0, 0x98, 0x90, 0x88, 0x80, 0x70, 0x68, 0x60, 0x58, 0x50, 0x48, 0x40, 0x38, 0x30, 0x28, 0x20,
    0x18, 0x10, 0x08, 0xB1, 0xA1, 0x99, 0x91, 0x89, 0x81, 0x79, 0x71, 0x69, 0x61, 0x59, 0x51, 0x49,
    0x39, 0x31, 0x29, 0x21, 0x19, 0x11, 0x09, 0x01, 0xB2, 0xA2, 0x9A, 0x92, 0x8A, 0x82, 0x7A, 0x72,
    0x6A, 0x62, 0x5A, 0x52, 0x4A, 0x42, 0x32, 0x2A, 0x22, 0x1A, 0x12, 0x0A, 0x03, 0xB3, 0xA3, 0x9B,
    0x93, 0x8B, 0x83, 0x7B, 0x73, 0x6B, 0x63, 0x5B, 0x53, 0x43, 0x1B, 0x13, 0x0B, 0xB4, 0xA4, 0x9C,
    0x94, 0x8C, 0x84, 0x7C, 0x74, 0x6C, 0x64, 0x5C, 0x4C, 0x2C, 0x1C, 0x14, 0x0C, 0x05, 0xB5, 0xAD,
    0xA5, 0x85, 0x65, 0x5D, 0x55, 0x4D, 0x35, 0x2D, 0x25, 0x1D, 0x0D,
];

pub const AW510K_LED_INDICES: [u8; AW510K_LED_COUNT] = [
    0xB0, 0x98, 0x90, 0x88, 0x80, 0x70, 0x68, 0x60, 0x58, 0x50, 0x48, 0x40, 0x38, 0x30, 0x28, 0x20,
    0x18, 0xB1, 0xA1, 0x99, 0x91, 0x89, 0x81, 0x79, 0x71, 0x69, 0x61, 0x59, 0x51, 0x49, 0x39, 0x31,
    0x29, 0x21, 0x19, 0x11, 0x09, 0x01, 0xB2, 0xA2, 0x9A, 0x92, 0x8A, 0x82, 0x7A, 0x72, 0x6A, 0x62,
    0x5A, 0x52, 0x4A, 0x42, 0x32, 0x2A, 0x22, 0x1A, 0x12, 0x0A, 0xB3, 0xA3, 0x9B, 0x93, 0x8B, 0x83,
    0x7B, 0x73, 0x6B, 0x63, 0x5B, 0x53, 0x43, 0x1B, 0x13, 0x0B, 0x03, 0xB4, 0xA4, 0x9C, 0x94, 0x8C,
    0x84, 0x7C, 0x74, 0x6C, 0x64, 0x5C, 0x4C, 0x2C, 0x1C, 0x14, 0x0C, 0xB5, 0xAD, 0xA5, 0x85, 0x65,
    0x5D, 0x55, 0x4D, 0x35, 0x2D, 0x25, 0x1D, 0x0D, 0x05, 0x07,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Model {
    Aw410k,
    Aw510k,
}

impl Model {
    #[must_use]
    pub const fn matcher(self) -> HidDeviceMatch {
        match self {
            Self::Aw410k => AW410K_MATCH,
            Self::Aw510k => AW510K_MATCH,
        }
    }

    #[must_use]
    pub const fn led_count(self) -> usize {
        match self {
            Self::Aw410k => AW410K_LED_COUNT,
            Self::Aw510k => AW510K_LED_COUNT,
        }
    }

    #[must_use]
    pub const fn led_indices(self) -> &'static [u8] {
        match self {
            Self::Aw410k => &AW410K_LED_INDICES,
            Self::Aw510k => &AW510K_LED_INDICES,
        }
    }

    #[must_use]
    pub const fn detector_name(self) -> &'static str {
        match self {
            Self::Aw410k => "Alienware AW410K",
            Self::Aw510k => "Alienware AW510K",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorCountError {
    pub expected: usize,
    pub actual: usize,
}

impl fmt::Display for ColorCountError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Alienware keyboard expected {} colors, got {}",
            self.expected, self.actual
        )
    }
}

impl std::error::Error for ColorCountError {}

#[derive(Debug)]
pub enum Error<E> {
    ColorCount(ColorCountError),
    Output(ExactWriteError<E>),
    Feature(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(error) => write!(formatter, "{error}"),
            Self::Output(error) => write!(formatter, "Alienware keyboard output failed: {error}"),
            Self::Feature(error) => write!(formatter, "Alienware keyboard feature failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ColorCount(error) => Some(error),
            Self::Output(error) => Some(error),
            Self::Feature(error) => Some(error),
        }
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    match_model(endpoint).is_some()
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    if AW410K_MATCH.matches(endpoint) {
        Some(Model::Aw410k)
    } else if AW510K_MATCH.matches(endpoint) {
        Some(Model::Aw510k)
    } else {
        None
    }
}

#[must_use]
pub fn feature_report(b1: u8, b2: u8, b3: u8, b4: u8) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = b1;
    bytes[2] = b2;
    bytes[3] = b3;
    bytes[4] = b4;
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn commit_report() -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x05;
    bytes[2] = 0x01;
    bytes[0x0A] = 0x10;
    bytes[0x0B] = 0x0A;
    bytes[0x0C] = 0x01;
    bytes[0x0D] = 0x02;
    bytes[0x0E] = 0x01;
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn initialize_report() -> OutputReport<REPORT_LEN> {
    let mut bytes = [0_u8; REPORT_LEN];
    bytes[1] = 0x0E;
    bytes[2] = 0x01;
    bytes[3] = 0x00;
    bytes[4] = 0x01;
    bytes[5] = 0xAD;
    bytes[6] = 0x80;
    bytes[7] = 0x10;
    bytes[8] = 0xA5;
    bytes[0x0A] = 0x0A;
    bytes[0x12] = 0x01;
    OutputReport::from_array(bytes)
}

#[must_use]
pub fn direct_setup_feature() -> OutputReport<REPORT_LEN> {
    feature_report(0x05, 0x01, 0x51, 0x00)
}

#[must_use]
pub fn direct_on_header(key_count: u8) -> OutputReport<REPORT_LEN> {
    feature_report(0x0E, key_count, 0x00, 0x01)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeyColor {
    pub idx: u8,
    pub color: Rgb8,
}

/// Native `SendDirectOn` comments "Guarantee the data are always %4 =0" but the loop
/// appends `size % 4` zeros, which is not a pad-to-multiple-of-4 for 107 keys and then
/// indexes past the vector. This pads to the next multiple of 4 so every key is sent.
#[must_use]
pub fn pad_native(keys: &[KeyColor]) -> Vec<KeyColor> {
    let mut padded = keys.to_vec();
    let extra = (KEYS_PER_PACKET - keys.len() % KEYS_PER_PACKET) % KEYS_PER_PACKET;
    padded.extend(std::iter::repeat_n(
        KeyColor {
            idx: 0,
            color: Rgb8::BLACK,
        },
        extra,
    ));
    padded
}

fn slot(bytes: &mut [u8; REPORT_LEN], base: usize, key: KeyColor) {
    bytes[base] = key.idx;
    bytes[base + 1] = 0x81;
    bytes[base + 2] = 0x00;
    bytes[base + 3] = 0xA5;
    bytes[base + 5] = 0x0A;
    bytes[base + 6] = key.color.r;
    bytes[base + 7] = key.color.g;
    bytes[base + 8] = key.color.b;
    bytes[base + 13] = 0x01;
}

/// Native `SendDirectOn` output packets after padding `size % 4` zeros.
#[must_use]
pub fn direct_on_packets(keys: &[KeyColor]) -> Vec<OutputReport<REPORT_LEN>> {
    let padded = pad_native(keys);
    let mut packets = Vec::new();
    let mut frame_idx = 0_u8;
    for chunk in padded.as_chunks::<KEYS_PER_PACKET>().0 {
        frame_idx = frame_idx.saturating_add(1);
        let mut bytes = [0_u8; REPORT_LEN];
        bytes[1] = 0x0E;
        bytes[2] = 0x01;
        bytes[3] = 0x00;
        bytes[4] = frame_idx;
        slot(&mut bytes, 0x05, chunk[0]);
        slot(&mut bytes, 0x14, chunk[1]);
        slot(&mut bytes, 0x23, chunk[2]);
        slot(&mut bytes, 0x32, chunk[3]);
        packets.push(OutputReport::from_array(bytes));
    }
    packets
}

fn frame_keys(model: Model, colors: &[Rgb8]) -> Result<Vec<KeyColor>, ColorCountError> {
    if colors.len() != model.led_count() {
        return Err(ColorCountError {
            expected: model.led_count(),
            actual: colors.len(),
        });
    }
    Ok(model
        .led_indices()
        .iter()
        .zip(colors)
        .map(|(&idx, &color)| KeyColor { idx, color })
        .collect())
}

/// Sends native Direct: initialize, feature `05 01 51 00`, commit, then `SendDirectOn`.
///
/// # Errors
///
/// Returns [`Error::ColorCount`] before any write when the color count is wrong.
pub fn apply_direct<W>(
    writer: &mut W,
    model: Model,
    colors: &[Rgb8],
) -> Result<(), Error<<W as OutputWriter<REPORT_LEN>>::Error>>
where
    W: OutputWriter<REPORT_LEN>
        + FeatureWriter<REPORT_LEN, Error = <W as OutputWriter<REPORT_LEN>>::Error>,
{
    let keys = frame_keys(model, colors).map_err(Error::ColorCount)?;
    write_exact(writer, &initialize_report()).map_err(Error::Output)?;
    thread::sleep(WRITE_IDLE);
    send_feature(writer, &direct_setup_feature()).map_err(Error::Feature)?;
    thread::sleep(FEATURE_IDLE);
    write_exact(writer, &commit_report()).map_err(Error::Output)?;
    thread::sleep(COMMIT_IDLE);
    let count = u8::try_from(keys.len()).unwrap_or(u8::MAX);
    send_feature(writer, &direct_on_header(count)).map_err(Error::Feature)?;
    thread::sleep(FEATURE_IDLE);
    for packet in direct_on_packets(&keys) {
        write_exact(writer, &packet).map_err(Error::Output)?;
    }
    Ok(())
}

#[must_use]
pub fn description(model: Model) -> ControllerDescription {
    ControllerDescription {
        name: model.detector_name().into(),
        vendor: "Alienware".into(),
        description: format!("{} Keyboard Device", model.detector_name()),
        device_type: DeviceType::Keyboard,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 1,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec![model.detector_name().into()],
        led_names: (1..=model.led_count())
            .map(|index| format!("LED {index}"))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn endpoint(
        vendor_id: u16,
        product_id: u16,
        interface_number: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"alienware-keyboard"[..]),
            vendor_id,
            product_id,
            interface_number,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    struct Recording {
        features: Vec<[u8; REPORT_LEN]>,
        outputs: Vec<[u8; REPORT_LEN]>,
    }

    impl Recording {
        fn new() -> Self {
            Self {
                features: Vec::new(),
                outputs: Vec::new(),
            }
        }
    }

    impl FeatureWriter<REPORT_LEN> for Recording {
        type Error = std::io::Error;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            self.features.push(*report.as_bytes());
            Ok(())
        }
    }

    impl OutputWriter<REPORT_LEN> for Recording {
        type Error = std::io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.outputs.push(*report.as_bytes());
            Ok(REPORT_LEN)
        }
    }

    struct Closed;

    impl FeatureWriter<REPORT_LEN> for Closed {
        type Error = std::io::Error;

        fn send_feature_report(
            &mut self,
            _report: &OutputReport<REPORT_LEN>,
        ) -> Result<(), Self::Error> {
            panic!("must not write")
        }
    }

    impl OutputWriter<REPORT_LEN> for Closed {
        type Error = std::io::Error;

        fn write_output(
            &mut self,
            _report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            panic!("must not write")
        }
    }

    #[test]
    fn matcher_positives_and_negatives() {
        let aw410k = endpoint(VENDOR_ID, AW410K_PID, INTERFACE_NUMBER, USAGE_PAGE, USAGE);
        let aw510k = endpoint(VENDOR_ID, AW510K_PID, INTERFACE_NUMBER, USAGE_PAGE, USAGE);
        assert_eq!(match_model(&aw410k), Some(Model::Aw410k));
        assert_eq!(match_model(&aw510k), Some(Model::Aw510k));
        assert!(!matches(&endpoint(
            VENDOR_ID, AW410K_PID, 0, USAGE_PAGE, USAGE
        )));
        assert!(!matches(&endpoint(
            VENDOR_ID,
            AW410K_PID,
            INTERFACE_NUMBER,
            0x0001,
            USAGE
        )));
        assert!(!matches(&endpoint(
            0x1234,
            AW410K_PID,
            INTERFACE_NUMBER,
            USAGE_PAGE,
            USAGE
        )));
        assert!(!matches(&endpoint(
            VENDOR_ID,
            0x0001,
            INTERFACE_NUMBER,
            USAGE_PAGE,
            USAGE
        )));
    }

    #[test]
    fn commit_and_initialize_match_native() {
        let commit = *commit_report().as_bytes();
        assert_eq!(commit[1], 0x05);
        assert_eq!(commit[2], 0x01);
        assert_eq!(commit[0x0A], 0x10);
        assert_eq!(commit[0x0B], 0x0A);
        assert_eq!(commit[0x0C], 0x01);
        assert_eq!(commit[0x0D], 0x02);
        assert_eq!(commit[0x0E], 0x01);
        let init = *initialize_report().as_bytes();
        assert_eq!(
            &init[1..=8],
            &[0x0E, 0x01, 0x00, 0x01, 0xAD, 0x80, 0x10, 0xA5]
        );
        assert_eq!(init[0x0A], 0x0A);
        assert_eq!(init[0x12], 0x01);
    }

    #[test]
    fn direct_on_four_keys_one_packet() {
        let keys = [
            KeyColor {
                idx: 0xB0,
                color: Rgb8::new(1, 2, 3),
            },
            KeyColor {
                idx: 0x98,
                color: Rgb8::new(4, 5, 6),
            },
            KeyColor {
                idx: 0x90,
                color: Rgb8::new(7, 8, 9),
            },
            KeyColor {
                idx: 0x88,
                color: Rgb8::new(10, 11, 12),
            },
        ];
        let packets = direct_on_packets(&keys);
        assert_eq!(packets.len(), 1);
        let bytes = *packets[0].as_bytes();
        assert_eq!(bytes[1], 0x0E);
        assert_eq!(bytes[4], 0x01);
        assert_eq!(bytes[0x05], 0xB0);
        assert_eq!(bytes[0x0B], 1);
        assert_eq!(bytes[0x0C], 2);
        assert_eq!(bytes[0x0D], 3);
        assert_eq!(bytes[0x14], 0x98);
        assert_eq!(bytes[0x1A], 4);
        assert_eq!(bytes[0x32], 0x88);
        assert_eq!(bytes[0x3A], 12);
        assert_eq!(pad_native(&keys).len(), 4);
    }

    #[test]
    fn padding_reaches_multiple_of_four() {
        let one = [KeyColor {
            idx: 0x01,
            color: Rgb8::BLACK,
        }];
        assert_eq!(pad_native(&one).len(), 4);
        let three = [KeyColor {
            idx: 0,
            color: Rgb8::BLACK,
        }; 3];
        assert_eq!(pad_native(&three).len(), 4);
        assert_eq!(direct_on_packets(&three).len(), 1);
        assert_eq!(
            pad_native(&vec![
                KeyColor {
                    idx: 0,
                    color: Rgb8::BLACK
                };
                AW410K_LED_COUNT
            ])
            .len(),
            108
        );
        assert_eq!(
            pad_native(&vec![
                KeyColor {
                    idx: 0,
                    color: Rgb8::BLACK
                };
                AW510K_LED_COUNT
            ])
            .len(),
            108
        );
    }

    #[test]
    fn aw410k_direct_rejects_wrong_count_before_write() {
        let err = apply_direct(&mut Closed, Model::Aw410k, &[Rgb8::BLACK]).unwrap_err();
        match err {
            Error::ColorCount(error) => {
                assert_eq!(error.expected, AW410K_LED_COUNT);
                assert_eq!(error.actual, 1);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn aw510k_apply_writes_init_feature_commit_then_direct() {
        let colors = [Rgb8::new(9, 8, 7); AW510K_LED_COUNT];
        let mut io = Recording::new();
        apply_direct(&mut io, Model::Aw510k, &colors).unwrap();
        assert_eq!(io.outputs[0], *initialize_report().as_bytes());
        assert_eq!(io.features[0], *direct_setup_feature().as_bytes());
        assert_eq!(io.outputs[1], *commit_report().as_bytes());
        assert_eq!(io.features[1][2], u8::try_from(AW510K_LED_COUNT).unwrap());
        assert_eq!(
            io.outputs.len(),
            2 + direct_on_packets(&frame_keys(Model::Aw510k, &colors).unwrap()).len()
        );
        assert_eq!(AW410K_LED_INDICES[0], 0xB0);
        assert_eq!(AW510K_LED_INDICES[AW510K_LED_COUNT - 1], 0x07);
    }

    #[test]
    fn aw410k_apply_sends_twenty_seven_direct_packets() {
        let colors = [Rgb8::new(1, 2, 3); AW410K_LED_COUNT];
        let mut io = Recording::new();
        apply_direct(&mut io, Model::Aw410k, &colors).unwrap();
        assert_eq!(io.features.len(), 2);
        assert_eq!(io.features[1][2], u8::try_from(AW410K_LED_COUNT).unwrap());
        assert_eq!(io.outputs.len(), 29);
        assert_eq!(io.outputs[2][0x05], AW410K_LED_INDICES[0]);
        assert_eq!(io.outputs[2][0x0B], 1);
        let last = io.outputs.last().copied().unwrap();
        assert_eq!(last[0x05], AW410K_LED_INDICES[104]);
        assert_eq!(last[0x14], AW410K_LED_INDICES[105]);
        assert_eq!(last[0x23], AW410K_LED_INDICES[106]);
        assert_eq!(last[0x32], 0);
    }
}
