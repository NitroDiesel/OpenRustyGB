#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription,
    Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport, OutputWriter,
};

pub const VENDOR_ID: u16 = 0x1E71;
pub const PRODUCT_ID: u16 = 0x1714;
pub const REPORT_LEN: usize = 65;
pub const INIT_INPUT_LEN: usize = 21;
pub const MAX_LEDS: usize = 40;

pub const MODE_FIXED: u8 = 0x00;
pub const MODE_FADING: u8 = 0x01;
pub const MODE_SPECTRUM: u8 = 0x02;
pub const MODE_MARQUEE: u8 = 0x03;
pub const MODE_COVER_MARQUEE: u8 = 0x04;
pub const MODE_ALTERNATING: u8 = 0x05;
pub const MODE_PULSING: u8 = 0x06;
pub const MODE_BREATHING: u8 = 0x07;
pub const MODE_ALERT: u8 = 0x08;
pub const MODE_CANDLELIGHT: u8 = 0x09;
pub const MODE_WINGS: u8 = 0x0C;
pub const MODE_WAVE: u8 = 0x0D;

pub const SPEED_SLOWEST: u8 = 0;
pub const SPEED_NORMAL: u8 = 2;
pub const SPEED_FASTEST: u8 = 4;

#[must_use]
pub fn matcher() -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VENDOR_ID,
        product_id: PRODUCT_ID,
        interface_number: None,
        usage_page: None,
        usage: None,
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    matcher().matches(endpoint)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccessoryType {
    Strip,
    Fan,
    Other(u8),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Identity {
    pub firmware_version: String,
    pub accessory_type: AccessoryType,
    pub led_count: usize,
}

impl Identity {
    #[must_use]
    pub fn parse(report: &[u8; INIT_INPUT_LEN]) -> Self {
        let raw_type = report[0x10] >> 3;
        let accessory_type = match raw_type {
            0 => AccessoryType::Strip,
            1 => AccessoryType::Fan,
            other => AccessoryType::Other(other),
        };
        let per_accessory = if raw_type == 0 { 10 } else { 8 };
        Self {
            firmware_version: format!("{}.{}", report[0x0B], report[0x0E]),
            accessory_type,
            led_count: usize::from(report[0x11]) * per_accessory,
        }
    }
}

#[derive(Debug)]
pub enum ProtocolError<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    TooManyColors(usize),
    IndexedColorCount(usize),
}

impl<E: fmt::Display> fmt::Display for ProtocolError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "HID transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(f, "short HID write: expected {expected}, got {actual}")
            }
            Self::TooManyColors(count) => {
                write!(f, "NZXT Hue 1 supports at most 40 colors, got {count}")
            }
            Self::IndexedColorCount(count) => {
                write!(
                    f,
                    "indexed NZXT Hue 1 effects support at most 8 colors, got {count}"
                )
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for ProtocolError<E> {}

fn write_exact<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    bytes: [u8; REPORT_LEN],
) -> Result<(), ProtocolError<W::Error>> {
    let report = OutputReport::from_array(bytes);
    let actual = writer
        .write_output(&report)
        .map_err(ProtocolError::Transport)?;
    if actual != REPORT_LEN {
        return Err(ProtocolError::ShortWrite {
            expected: REPORT_LEN,
            actual,
        });
    }
    Ok(())
}

/// Performs the exact native startup lifecycle: initialize, start reporting, then
/// block and discard reads until a complete 21-byte status report arrives.
///
/// # Errors
/// Returns a transport error, or a short-write error when HID accepts fewer than 65 bytes.
pub fn initialize<T, E>(io: &mut T) -> Result<Identity, ProtocolError<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<INIT_INPUT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let mut initialize = [0_u8; REPORT_LEN];
    initialize[0] = 0x01;
    initialize[1] = 0x5C;
    write_exact(io, initialize)?;

    let mut start_reporting = [0_u8; REPORT_LEN];
    start_reporting[0] = 0x01;
    start_reporting[1] = 0x5D;
    write_exact(io, start_reporting)?;

    let mut input = [0_u8; INIT_INPUT_LEN];
    loop {
        let read = io
            .read_input(&mut input)
            .map_err(ProtocolError::Transport)?;
        if read == INIT_INPUT_LEN {
            return Ok(Identity::parse(&input));
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Effect<'a> {
    pub mode: u8,
    pub speed: u8,
    pub direction_left: bool,
    pub colors: &'a [Rgb8],
}

impl Effect<'_> {
    /// Serializes an effect to the exact pair(s) of native 65-byte output reports.
    ///
    /// # Errors
    /// Returns an error for more than 40 per-LED colors or more than eight indexed colors.
    pub fn reports(self) -> Result<Vec<[u8; REPORT_LEN]>, ProtocolError<std::convert::Infallible>> {
        if self.colors.len() > MAX_LEDS {
            return Err(ProtocolError::TooManyColors(self.colors.len()));
        }
        if (1..=8).contains(&self.colors.len()) {
            let mut reports = Vec::with_capacity(self.colors.len() * 2);
            for (index, &color) in self.colors.iter().enumerate() {
                let repeated = vec![color; MAX_LEDS];
                reports.extend(packet_pair(
                    self.mode,
                    self.direction_left,
                    u8::try_from(index).unwrap_or(0),
                    self.speed,
                    &repeated,
                ));
            }
            return Ok(reports);
        }
        if self.colors.is_empty() {
            return Ok(packet_pair(self.mode, self.direction_left, 0, self.speed, &[]).to_vec());
        }
        Ok(packet_pair(self.mode, self.direction_left, 0, self.speed, self.colors).to_vec())
    }
}

#[must_use]
pub fn direct_reports(colors: &[Rgb8]) -> Option<[[u8; REPORT_LEN]; 2]> {
    (colors.len() <= MAX_LEDS).then(|| packet_pair(MODE_FIXED, false, 0, 0, colors))
}

fn packet_pair(
    mode: u8,
    direction_left: bool,
    color_index: u8,
    speed: u8,
    colors: &[Rgb8],
) -> [[u8; REPORT_LEN]; 2] {
    let mut first = [0_u8; REPORT_LEN];
    first[0] = 0x02;
    first[1] = 0x4B;
    first[2] = mode;
    first[3] = if direction_left { 1 << 4 } else { 0 };
    first[4] = (color_index << 5) | speed;

    let first_count = colors.len().min(20);
    for (index, color) in colors.iter().take(first_count).enumerate() {
        let offset = 5 + index * 3;
        first[offset] = color.g;
        first[offset + 1] = color.r;
        first[offset + 2] = color.b;
    }

    let mut second = [0_u8; REPORT_LEN];
    second[0] = 0x03;
    for (index, color) in colors.iter().skip(first_count).enumerate() {
        let offset = 1 + index * 3;
        second[offset] = color.g;
        second[offset + 1] = color.r;
        second[offset + 2] = color.b;
    }
    [first, second]
}

/// Applies serialized reports in-order to the already-open HID endpoint.
///
/// # Errors
/// Returns transport or short-write errors.
pub fn apply_reports<W: OutputWriter<REPORT_LEN>>(
    writer: &mut W,
    reports: impl IntoIterator<Item = [u8; REPORT_LEN]>,
) -> Result<(), ProtocolError<W::Error>> {
    for report in reports {
        write_exact(writer, report)?;
    }
    Ok(())
}

#[must_use]
pub fn description(identity: &Identity) -> ControllerDescription {
    let speed = Some(SpeedRange {
        min: u32::from(SPEED_SLOWEST),
        max: u32::from(SPEED_FASTEST),
        current: u32::from(SPEED_NORMAL),
    });
    let mode = |name: &str, value: u8, color_mode: ModeColorMode, speed: Option<SpeedRange>| {
        ModeDescription {
            name: name.into(),
            value: u32::from(value),
            color_mode,
            speed,
            brightness: None,
        }
    };
    let led_names = (0..identity.led_count)
        .map(|index| format!("Hue 1 Channel, LED {}", index + 1))
        .collect();
    ControllerDescription {
        name: "NZXT Smart Device V1".into(),
        vendor: "NZXT".into(),
        description: "NZXT Hue 1 Device".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![
            mode("Direct", MODE_FIXED, ModeColorMode::PerLed, None),
            mode("Fading", MODE_FADING, ModeColorMode::ModeSpecific, speed),
            mode("Rainbow Wave", MODE_SPECTRUM, ModeColorMode::None, speed),
            mode("Marquee", MODE_MARQUEE, ModeColorMode::ModeSpecific, speed),
            mode(
                "Cover Marquee",
                MODE_COVER_MARQUEE,
                ModeColorMode::ModeSpecific,
                speed,
            ),
            mode(
                "Alternating",
                MODE_ALTERNATING,
                ModeColorMode::ModeSpecific,
                speed,
            ),
            mode("Pulsing", MODE_PULSING, ModeColorMode::ModeSpecific, speed),
            mode(
                "Breathing",
                MODE_BREATHING,
                ModeColorMode::ModeSpecific,
                speed,
            ),
            mode("Alert", MODE_ALERT, ModeColorMode::None, None),
            mode(
                "Candlelight",
                MODE_CANDLELIGHT,
                ModeColorMode::ModeSpecific,
                None,
            ),
            mode("Wings", MODE_WINGS, ModeColorMode::ModeSpecific, speed),
            mode("Wave", MODE_WAVE, ModeColorMode::PerLed, speed),
        ],
        zone_names: vec!["Hue 1 Channel".into()],
        led_names,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matcher_is_exact_vid_pid() {
        let exact = HidEndpointInfo::new(
            std::sync::Arc::from(&b"p"[..]),
            VENDOR_ID,
            PRODUCT_ID,
            0,
            0,
            0,
            None,
            None,
            None,
        );
        assert!(matches(&exact));
        let wrong = HidEndpointInfo::new(
            std::sync::Arc::from(&b"p"[..]),
            VENDOR_ID,
            PRODUCT_ID + 1,
            0,
            0,
            0,
            None,
            None,
            None,
        );
        assert!(!matches(&wrong));
    }

    #[test]
    fn identity_parses_firmware_strip_and_fan_topology() {
        let mut report = [0_u8; INIT_INPUT_LEN];
        report[0x0B] = 2;
        report[0x0E] = 7;
        report[0x10] = 0;
        report[0x11] = 4;
        let strip = Identity::parse(&report);
        assert_eq!(strip.firmware_version, "2.7");
        assert_eq!(strip.accessory_type, AccessoryType::Strip);
        assert_eq!(strip.led_count, 40);
        report[0x10] = 1 << 3;
        report[0x11] = 3;
        let fan = Identity::parse(&report);
        assert_eq!(fan.accessory_type, AccessoryType::Fan);
        assert_eq!(fan.led_count, 24);
    }

    #[test]
    fn direct_packet_pair_matches_native_grb_split() {
        let colors: Vec<_> = (0_u8..21).map(|i| Rgb8::new(i, i + 1, i + 2)).collect();
        let [first, second] = direct_reports(&colors).unwrap();
        assert_eq!(&first[..5], &[0x02, 0x4B, 0, 0, 0]);
        assert_eq!(&first[5..8], &[1, 0, 2]);
        assert_eq!(&first[62..65], &[20, 19, 21]);
        assert_eq!(second[0], 0x03);
        assert_eq!(&second[1..4], &[21, 20, 22]);
    }

    #[test]
    fn indexed_effect_repeats_color_40_times_and_emits_two_packets_each() {
        let colors = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)];
        let reports = Effect {
            mode: MODE_FADING,
            speed: 2,
            direction_left: true,
            colors: &colors,
        }
        .reports()
        .unwrap();
        assert_eq!(reports.len(), 4);
        assert_eq!(&reports[0][..5], &[2, 0x4B, MODE_FADING, 0x10, 2]);
        assert_eq!(&reports[0][5..8], &[2, 1, 3]);
        assert_eq!(reports[2][4], (1 << 5) | 2);
        assert_eq!(&reports[2][5..8], &[5, 4, 6]);
    }

    #[test]
    fn zero_color_effect_still_sends_both_native_reports() {
        let reports = Effect {
            mode: MODE_ALERT,
            speed: 0,
            direction_left: false,
            colors: &[],
        }
        .reports()
        .unwrap();
        assert_eq!(reports.len(), 2);
        assert_eq!(&reports[0][..5], &[2, 0x4B, MODE_ALERT, 0, 0]);
        assert_eq!(reports[1][0], 3);
    }

    #[derive(Debug, Default)]
    struct FakeIo {
        writes: Vec<[u8; REPORT_LEN]>,
        reads: Vec<(usize, [u8; INIT_INPUT_LEN])>,
    }

    #[derive(Debug)]
    struct FakeError;
    impl fmt::Display for FakeError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("fake")
        }
    }
    impl std::error::Error for FakeError {}

    impl OutputWriter<REPORT_LEN> for FakeIo {
        type Error = FakeError;
        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(REPORT_LEN)
        }
    }

    impl InputReader<INIT_INPUT_LEN> for FakeIo {
        type Error = FakeError;
        fn read_input(&mut self, report: &mut [u8; INIT_INPUT_LEN]) -> Result<usize, Self::Error> {
            let (len, data) = self.reads.remove(0);
            *report = data;
            Ok(len)
        }
    }

    #[test]
    fn initialization_preserves_lifecycle_and_discards_short_reads() {
        let mut valid = [0_u8; INIT_INPUT_LEN];
        valid[0x0B] = 1;
        valid[0x0E] = 9;
        valid[0x11] = 2;
        let mut io = FakeIo {
            reads: vec![(4, [0; INIT_INPUT_LEN]), (INIT_INPUT_LEN, valid)],
            ..Default::default()
        };
        let identity = initialize(&mut io).unwrap();
        assert_eq!(&io.writes[0][..2], &[1, 0x5C]);
        assert_eq!(&io.writes[1][..2], &[1, 0x5D]);
        assert_eq!(identity.firmware_version, "1.9");
        assert_eq!(identity.led_count, 20);
    }

    #[test]
    fn model_preserves_mode_order_and_dynamic_topology() {
        let model = description(&Identity {
            firmware_version: "1.0".into(),
            accessory_type: AccessoryType::Strip,
            led_count: 20,
        });
        assert_eq!(model.device_type, DeviceType::LedStrip);
        assert_eq!(model.modes.len(), 12);
        assert_eq!(model.modes[0].name, "Direct");
        assert_eq!(model.modes[11].name, "Wave");
        assert_eq!(model.zone_names, ["Hue 1 Channel"]);
        assert_eq!(model.led_names.len(), 20);
    }
}
