#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    ExactWriteError, FeatureReader, HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport,
    OutputWriter, write_exact,
};

pub const SONY_VENDOR_ID: u16 = 0x054C;
pub const DS4_V1_PRODUCT_ID: u16 = 0x05C4;
pub const DS4_V2_PRODUCT_ID: u16 = 0x09CC;
pub const DS4_RECEIVER_PRODUCT_ID: u16 = 0x0BA0;
pub const DUALSENSE_PRODUCT_ID: u16 = 0x0CE6;
pub const DUALSENSE_EDGE_PRODUCT_ID: u16 = 0x0DF2;

pub const DS4_USB_REPORT_LEN: usize = 11;
pub const BLUETOOTH_REPORT_LEN: usize = 78;
pub const DUALSENSE_USB_REPORT_LEN: usize = 48;
pub const DS4_DETECTION_REPORT_LEN: usize = 64;
pub const DUALSENSE_LED_COUNT: usize = 6;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SonyModel {
    DualShock4,
    DualSense,
    DualSenseEdge,
}

impl SonyModel {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::DualShock4 => "Sony DualShock 4",
            Self::DualSense => "Sony DualSense",
            Self::DualSenseEdge => "Sony DualSense Edge",
        }
    }
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<SonyModel> {
    if endpoint.vendor_id != SONY_VENDOR_ID {
        return None;
    }
    match endpoint.product_id {
        DS4_V1_PRODUCT_ID | DS4_V2_PRODUCT_ID | DS4_RECEIVER_PRODUCT_ID => {
            Some(SonyModel::DualShock4)
        }
        DUALSENSE_PRODUCT_ID => Some(SonyModel::DualSense),
        DUALSENSE_EDGE_PRODUCT_ID => Some(SonyModel::DualSenseEdge),
        _ => None,
    }
}

#[must_use]
pub fn matcher_for_endpoint(endpoint: &HidEndpointInfo) -> Option<HidDeviceMatch> {
    match_model(endpoint)?;
    Some(HidDeviceMatch {
        vendor_id: SONY_VENDOR_ID,
        product_id: endpoint.product_id,
        interface_number: None,
        usage_page: None,
        usage: None,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Connection {
    Usb,
    Bluetooth,
}

impl Connection {
    #[must_use]
    pub const fn dualsense_from_endpoint(endpoint: &HidEndpointInfo) -> Self {
        if endpoint.interface_number == -1 {
            Self::Bluetooth
        } else {
            Self::Usb
        }
    }
}

/// Reproduces the native `DualShock` 4 transport classification: request feature
/// report `02`, then inspect up to five input reports for Bluetooth report ID
/// `11` (`0x11`).
///
/// # Errors
/// Returns the first HID read error instead of continuing with uninitialized
/// native memory.
pub fn detect_ds4_connection<T, E>(transport: &mut T) -> Result<Connection, E>
where
    T: FeatureReader<DS4_DETECTION_REPORT_LEN, Error = E>
        + InputReader<DS4_DETECTION_REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let mut feature = [0; DS4_DETECTION_REPORT_LEN];
    feature[0] = 0x02;
    transport.get_feature_report(&mut feature)?;
    for _ in 0..5 {
        let mut input = [0; DS4_DETECTION_REPORT_LEN];
        let read = transport.read_input(&mut input)?;
        if read > 0 && input[0] == 0x11 {
            return Ok(Connection::Bluetooth);
        }
    }
    Ok(Connection::Usb)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Ds4ColorTransaction {
    Usb(OutputReport<DS4_USB_REPORT_LEN>),
    Bluetooth(OutputReport<BLUETOOTH_REPORT_LEN>),
}

impl Ds4ColorTransaction {
    #[must_use]
    pub fn new(connection: Connection, color: Rgb8) -> Self {
        match connection {
            Connection::Usb => {
                let bytes = [
                    0x05, 0x07, 0x00, 0x00, 0x00, 0x00, color.r, color.g, color.b, 0x00, 0x00,
                ];
                Self::Usb(OutputReport::from_array(bytes))
            }
            Connection::Bluetooth => {
                let mut signed = [0; BLUETOOTH_REPORT_LEN + 1];
                signed[..12].copy_from_slice(&[
                    0xA2, 0x11, 0xC0, 0x00, 0x07, 0x00, 0x00, 0x00, 0x00, color.r, color.g, color.b,
                ]);
                let crc = crc32(&signed[..75]).to_le_bytes();
                let mut output = [0; BLUETOOTH_REPORT_LEN];
                output.copy_from_slice(&signed[1..]);
                output[74..78].copy_from_slice(&crc);
                Self::Bluetooth(OutputReport::from_array(output))
            }
        }
    }

    /// Writes the one native lightbar report and verifies the full write.
    ///
    /// # Errors
    /// Returns the first HID transport or short-write error.
    pub fn apply<T, E>(&self, transport: &mut T) -> Result<(), ExactWriteError<E>>
    where
        T: OutputWriter<DS4_USB_REPORT_LEN, Error = E>
            + OutputWriter<BLUETOOTH_REPORT_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        match self {
            Self::Usb(report) => write_exact(transport, report),
            Self::Bluetooth(report) => write_exact(transport, report),
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DualSenseMode {
    MicOff = 0x00,
    Direct = 0x01,
    MicPulse = 0x02,
}

impl DualSenseMode {
    pub const ALL: [Self; 3] = [Self::Direct, Self::MicOff, Self::MicPulse];

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Direct => "Direct",
            Self::MicOff => "Mic Off (Direct)",
            Self::MicPulse => "Mic Pulse (Direct)",
        }
    }
}

impl std::str::FromStr for DualSenseMode {
    type Err = InvalidDualSenseSettings;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "direct" => Ok(Self::Direct),
            "mic-off" => Ok(Self::MicOff),
            "mic-pulse" => Ok(Self::MicPulse),
            _ => Err(InvalidDualSenseSettings::Mode),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidDualSenseSettings {
    Mode,
    Brightness(u8),
    ColorCount(usize),
}

impl fmt::Display for InvalidDualSenseSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mode => f.write_str("unknown Sony DualSense mode"),
            Self::Brightness(value) => write!(f, "brightness must be 0..=2, got {value}"),
            Self::ColorCount(value) => write!(
                f,
                "Sony DualSense requires one lightbar color and five player-LED colors, got {value}"
            ),
        }
    }
}

impl std::error::Error for InvalidDualSenseSettings {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DualSenseColorTransaction {
    Usb(OutputReport<DUALSENSE_USB_REPORT_LEN>),
    Bluetooth(OutputReport<BLUETOOTH_REPORT_LEN>),
}

impl DualSenseColorTransaction {
    /// Builds the native USB or Bluetooth packet. Player LED colors are used as
    /// on/off values exactly like upstream; only the lightbar carries RGB bytes.
    ///
    /// # Errors
    /// Rejects brightness outside `0..=2` and color counts other than six.
    pub fn new(
        connection: Connection,
        mode: DualSenseMode,
        brightness: u8,
        colors: &[Rgb8],
    ) -> Result<Self, InvalidDualSenseSettings> {
        if brightness > 2 {
            return Err(InvalidDualSenseSettings::Brightness(brightness));
        }
        if colors.len() != DUALSENSE_LED_COUNT {
            return Err(InvalidDualSenseSettings::ColorCount(colors.len()));
        }

        let mut player_mask = 0x20;
        for (index, color) in colors[1..].iter().enumerate() {
            if *color != Rgb8::BLACK {
                player_mask |= 1 << index;
            }
        }

        Ok(match connection {
            Connection::Usb => {
                let mut bytes = [0; DUALSENSE_USB_REPORT_LEN];
                bytes[0] = 0x02;
                bytes[1] = 0x0F;
                bytes[2] = 0x55;
                bytes[9] = mode as u8;
                bytes[39] = 0xFF;
                bytes[43] = 0x02 - brightness;
                bytes[44] = player_mask;
                bytes[45..48].copy_from_slice(&[colors[0].r, colors[0].g, colors[0].b]);
                Self::Usb(OutputReport::from_array(bytes))
            }
            Connection::Bluetooth => {
                let mut signed = [0; BLUETOOTH_REPORT_LEN + 1];
                signed[0] = 0xA2;
                signed[1] = 0x31;
                signed[2] = 0x02;
                signed[3] = 0x0F;
                signed[4] = 0x55;
                signed[11] = mode as u8;
                signed[41] = 0xFF;
                signed[44] = 0x02;
                signed[45] = 0x02 - brightness;
                signed[46] = player_mask;
                signed[47..50].copy_from_slice(&[colors[0].r, colors[0].g, colors[0].b]);
                let crc = crc32(&signed[..75]).to_le_bytes();
                let mut output = [0; BLUETOOTH_REPORT_LEN];
                output.copy_from_slice(&signed[1..]);
                output[74..78].copy_from_slice(&crc);
                Self::Bluetooth(OutputReport::from_array(output))
            }
        })
    }

    /// Writes the one native `DualSense` packet and verifies the full write.
    ///
    /// # Errors
    /// Returns the first HID transport or short-write error.
    pub fn apply<T, E>(&self, transport: &mut T) -> Result<(), ExactWriteError<E>>
    where
        T: OutputWriter<DUALSENSE_USB_REPORT_LEN, Error = E>
            + OutputWriter<BLUETOOTH_REPORT_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        match self {
            Self::Usb(report) => write_exact(transport, report),
            Self::Bluetooth(report) => write_exact(transport, report),
        }
    }
}

#[must_use]
pub fn ds4_description() -> ControllerDescription {
    ControllerDescription {
        name: "Sony DualShock 4".into(),
        vendor: "Sony".into(),
        description: "Sony DualShock 4 Device".into(),
        device_type: DeviceType::Gamepad,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Controller Zone".into()],
        led_names: vec!["Controller LED".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[must_use]
pub fn dualsense_description(model: SonyModel, connection: Connection) -> ControllerDescription {
    let mut name = model.name().to_owned();
    if connection == Connection::Bluetooth {
        name.push_str(" (BT)");
    }
    ControllerDescription {
        name,
        vendor: "Sony".into(),
        description: "Sony DualSense Device".into(),
        device_type: DeviceType::Gamepad,
        modes: DualSenseMode::ALL
            .into_iter()
            .map(|mode| ModeDescription {
                name: mode.name().into(),
                value: mode as u32,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: Some(BrightnessRange {
                    min: 0,
                    max: 2,
                    current: 1,
                }),
            })
            .collect(),
        zone_names: vec!["Lightbar".into(), "Player LEDs".into()],
        led_names: vec![
            "LED 1".into(),
            "Player 1".into(),
            "Player 2".into(),
            "Player 3".into(),
            "Player 4".into(),
            "Player 5".into(),
        ],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use std::{io, sync::Arc};

    use super::*;

    fn endpoint(vendor: u16, product: u16, interface: i32) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"sony-test"[..]),
            vendor,
            product,
            interface,
            0x0001,
            0x0005,
            None,
            None,
            None,
        )
    }

    #[test]
    fn matcher_preserves_all_five_native_product_ids_without_extra_constraints() {
        assert_eq!(
            match_model(&endpoint(SONY_VENDOR_ID, DS4_V1_PRODUCT_ID, 7)),
            Some(SonyModel::DualShock4)
        );
        assert_eq!(
            match_model(&endpoint(SONY_VENDOR_ID, DS4_V2_PRODUCT_ID, 3)),
            Some(SonyModel::DualShock4)
        );
        assert_eq!(
            match_model(&endpoint(SONY_VENDOR_ID, DS4_RECEIVER_PRODUCT_ID, 2)),
            Some(SonyModel::DualShock4)
        );
        assert_eq!(
            match_model(&endpoint(SONY_VENDOR_ID, DUALSENSE_PRODUCT_ID, -1)),
            Some(SonyModel::DualSense)
        );
        assert_eq!(
            match_model(&endpoint(SONY_VENDOR_ID, DUALSENSE_EDGE_PRODUCT_ID, 0)),
            Some(SonyModel::DualSenseEdge)
        );
        assert_eq!(
            match_model(&endpoint(0x054D, DUALSENSE_PRODUCT_ID, 0)),
            None
        );
        assert_eq!(match_model(&endpoint(SONY_VENDOR_ID, 0xFFFF, 0)), None);
    }

    #[derive(Debug, Default)]
    struct DetectorTransport {
        inputs: Vec<[u8; DS4_DETECTION_REPORT_LEN]>,
        next: usize,
        feature_ids: Vec<u8>,
    }

    impl FeatureReader<DS4_DETECTION_REPORT_LEN> for DetectorTransport {
        type Error = io::Error;

        fn get_feature_report(
            &mut self,
            report: &mut [u8; DS4_DETECTION_REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            self.feature_ids.push(report[0]);
            Ok(report.len())
        }
    }

    impl InputReader<DS4_DETECTION_REPORT_LEN> for DetectorTransport {
        type Error = io::Error;

        fn read_input(
            &mut self,
            report: &mut [u8; DS4_DETECTION_REPORT_LEN],
        ) -> Result<usize, Self::Error> {
            let source = self.inputs.get(self.next).copied().unwrap_or([0; 64]);
            self.next += 1;
            *report = source;
            Ok(report.len())
        }
    }

    #[test]
    fn ds4_connection_probe_preserves_feature_and_five_input_read_rule() {
        let mut usb = DetectorTransport::default();
        assert_eq!(detect_ds4_connection(&mut usb).unwrap(), Connection::Usb);
        assert_eq!(usb.feature_ids, [0x02]);
        assert_eq!(usb.next, 5);

        let mut bluetooth = DetectorTransport {
            inputs: vec![[0; 64]; 3],
            ..DetectorTransport::default()
        };
        bluetooth.inputs[2][0] = 0x11;
        assert_eq!(
            detect_ds4_connection(&mut bluetooth).unwrap(),
            Connection::Bluetooth
        );
        assert_eq!(bluetooth.next, 3);
    }

    #[test]
    fn crc_and_ds4_packets_match_native_wire_bytes() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let usb = Ds4ColorTransaction::new(Connection::Usb, Rgb8::new(0x12, 0x34, 0x56));
        let Ds4ColorTransaction::Usb(report) = usb else {
            panic!("expected USB packet");
        };
        assert_eq!(
            report.as_bytes(),
            &[0x05, 0x07, 0, 0, 0, 0, 0x12, 0x34, 0x56, 0, 0]
        );

        let bluetooth =
            Ds4ColorTransaction::new(Connection::Bluetooth, Rgb8::new(0x12, 0x34, 0x56));
        let Ds4ColorTransaction::Bluetooth(report) = bluetooth else {
            panic!("expected Bluetooth packet");
        };
        assert_eq!(
            &report.as_bytes()[..11],
            &[0x11, 0xC0, 0, 0x07, 0, 0, 0, 0, 0x12, 0x34, 0x56]
        );
        assert_eq!(&report.as_bytes()[74..], &[0x0C, 0x2C, 0xC8, 0x53]);
    }

    #[test]
    fn dualsense_usb_and_bluetooth_packets_keep_brightness_player_mask_and_crc() {
        let colors = [
            Rgb8::new(1, 2, 3),
            Rgb8::BLACK,
            Rgb8::new(4, 0, 0),
            Rgb8::BLACK,
            Rgb8::new(0, 0, 1),
            Rgb8::BLACK,
        ];
        let usb =
            DualSenseColorTransaction::new(Connection::Usb, DualSenseMode::MicPulse, 1, &colors)
                .unwrap();
        let DualSenseColorTransaction::Usb(report) = usb else {
            panic!("expected USB packet");
        };
        assert_eq!(&report.as_bytes()[..3], &[0x02, 0x0F, 0x55]);
        assert_eq!(report.as_bytes()[9], 0x02);
        assert_eq!(report.as_bytes()[39], 0xFF);
        assert_eq!(report.as_bytes()[43], 1);
        assert_eq!(report.as_bytes()[44], 0x2A);
        assert_eq!(&report.as_bytes()[45..48], &[1, 2, 3]);

        let bluetooth = DualSenseColorTransaction::new(
            Connection::Bluetooth,
            DualSenseMode::MicPulse,
            1,
            &colors,
        )
        .unwrap();
        let DualSenseColorTransaction::Bluetooth(report) = bluetooth else {
            panic!("expected Bluetooth packet");
        };
        assert_eq!(&report.as_bytes()[..4], &[0x31, 0x02, 0x0F, 0x55]);
        assert_eq!(report.as_bytes()[10], 0x02);
        assert_eq!(report.as_bytes()[40], 0xFF);
        assert_eq!(report.as_bytes()[43], 0x02);
        assert_eq!(report.as_bytes()[44], 1);
        assert_eq!(report.as_bytes()[45], 0x2A);
        assert_eq!(&report.as_bytes()[46..49], &[1, 2, 3]);
        assert_eq!(&report.as_bytes()[74..], &[0x01, 0x30, 0x9C, 0x46]);
    }

    #[test]
    fn dualsense_ranges_and_metadata_preserve_native_shape() {
        assert!(
            DualSenseColorTransaction::new(
                Connection::Usb,
                DualSenseMode::Direct,
                3,
                &[Rgb8::BLACK; 6]
            )
            .is_err()
        );
        assert!(
            DualSenseColorTransaction::new(
                Connection::Usb,
                DualSenseMode::Direct,
                1,
                &[Rgb8::BLACK; 5]
            )
            .is_err()
        );
        assert_eq!(
            "mic-off".parse::<DualSenseMode>().unwrap(),
            DualSenseMode::MicOff
        );
        assert!("static".parse::<DualSenseMode>().is_err());

        let ds4 = ds4_description();
        assert_eq!(ds4.zone_names, ["Controller Zone"]);
        assert_eq!(ds4.led_names, ["Controller LED"]);
        let dualsense = dualsense_description(SonyModel::DualSenseEdge, Connection::Bluetooth);
        assert_eq!(dualsense.name, "Sony DualSense Edge (BT)");
        assert_eq!(dualsense.modes.len(), 3);
        assert_eq!(dualsense.zone_names, ["Lightbar", "Player LEDs"]);
        assert_eq!(dualsense.led_names.len(), 6);
        assert!(
            dualsense
                .capabilities
                .contains(ControllerCapabilities::BRIGHTNESS)
        );
    }

    #[derive(Debug, Default)]
    struct Writer {
        usb11: Vec<[u8; DS4_USB_REPORT_LEN]>,
        usb48: Vec<[u8; DUALSENSE_USB_REPORT_LEN]>,
        bt78: Vec<[u8; BLUETOOTH_REPORT_LEN]>,
    }

    impl OutputWriter<DS4_USB_REPORT_LEN> for Writer {
        type Error = io::Error;
        fn write_output(
            &mut self,
            report: &OutputReport<DS4_USB_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.usb11.push(*report.as_bytes());
            Ok(DS4_USB_REPORT_LEN)
        }
    }

    impl OutputWriter<DUALSENSE_USB_REPORT_LEN> for Writer {
        type Error = io::Error;
        fn write_output(
            &mut self,
            report: &OutputReport<DUALSENSE_USB_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.usb48.push(*report.as_bytes());
            Ok(DUALSENSE_USB_REPORT_LEN)
        }
    }

    impl OutputWriter<BLUETOOTH_REPORT_LEN> for Writer {
        type Error = io::Error;
        fn write_output(
            &mut self,
            report: &OutputReport<BLUETOOTH_REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.bt78.push(*report.as_bytes());
            Ok(BLUETOOTH_REPORT_LEN)
        }
    }

    #[test]
    fn transport_dispatches_the_exact_selected_report_size() {
        let mut writer = Writer::default();
        Ds4ColorTransaction::new(Connection::Usb, Rgb8::BLACK)
            .apply(&mut writer)
            .unwrap();
        DualSenseColorTransaction::new(
            Connection::Bluetooth,
            DualSenseMode::Direct,
            1,
            &[Rgb8::BLACK; 6],
        )
        .unwrap()
        .apply(&mut writer)
        .unwrap();
        assert_eq!(writer.usb11.len(), 1);
        assert_eq!(writer.usb48.len(), 0);
        assert_eq!(writer.bt78.len(), 1);
    }
}
