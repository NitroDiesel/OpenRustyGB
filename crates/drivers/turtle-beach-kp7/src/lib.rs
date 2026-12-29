#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    ExactWriteError, FeatureWriter, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter,
    send_feature, write_exact,
};

pub const LED_COUNT: usize = 33;
pub const OUTPUT_REPORT_LEN: usize = 64;
pub const FEATURE_REPORT_LEN: usize = 5;
/// The keypad returns to its onboard effect unless the last frame is repeated.
pub const KEEPALIVE_INTERVAL: Duration = Duration::from_millis(50);

const DIRECT_REPORT_ID: u8 = 0xEF;
const ENTER_DIRECT_REPORT_ID: u8 = 14;
const PAGE_LED_BYTES: usize = OUTPUT_REPORT_LEN - 2;

pub const DETECTOR_NAME: &str = "Turtle Beach Command Series KP7";
/// The KB7 dock's internal hub uses product 503E and is a different device.
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x10F5,
    product_id: 0x503A,
    interface_number: Some(4),
    usage_page: None,
    usage: None,
};

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

/// Number of consecutive LEDs in each zone, in presentation order.
pub const ZONES: [(&str, usize); 3] = [("Indicators", 3), ("Keypad", 28), ("Wrist Rest", 2)];

/// Device color slot for each LED in presentation order.
const DEVICE_SLOTS: [usize; LED_COUNT] = [
    28, 29, 30, // Indicators
    21, 0, 7, 14, // F13 to F15 and profile switch
    8, 22, 15, 1, 11, //
    23, 2, 9, 4, 18, //
    10, 24, 16, 25, 5, //
    17, 3, 13, 12, 19, //
    27, 6, 20, //
    26, // Space
    31, 32, // Wrist rest
];

/// Physical grid of the Keypad zone. Values are LED indices within that zone.
pub const KEYPAD_MATRIX: [[Option<u8>; 5]; 7] = [
    [Some(0), Some(1), Some(2), Some(3), None],
    [Some(4), Some(5), Some(6), Some(7), Some(8)],
    [Some(9), Some(10), Some(11), Some(12), Some(13)],
    [Some(14), Some(15), Some(16), Some(17), Some(18)],
    [Some(19), Some(20), Some(21), Some(22), Some(23)],
    [Some(24), None, Some(25), Some(26), None],
    [None, None, None, Some(27), None],
];

const LED_NAMES: [&str; LED_COUNT] = [
    "Num Lock Indicator",
    "Shift Mode Indicator",
    "Key: Shift Mode",
    "Key: F13",
    "Key: F14",
    "Key: F15",
    "Key: Profile Switch",
    "Key: Num Lock",
    "Key: Number Pad /",
    "Key: Number Pad *",
    "Key: Number Pad -",
    "Key: Mode 1",
    "Key: Number Pad 7",
    "Key: Number Pad 8",
    "Key: Number Pad 9",
    "Key: Number Pad +",
    "Key: Mode 2",
    "Key: Number Pad 4",
    "Key: Number Pad 5",
    "Key: Number Pad 6",
    "Key: Number Pad +",
    "Key: Mode 3",
    "Key: Number Pad 1",
    "Key: Number Pad 2",
    "Key: Number Pad 3",
    "Key: Number Pad Enter",
    "Key: Mode 4",
    "Key: Number Pad 0",
    "Key: Number Pad .",
    "Key: Number Pad Enter",
    "Key: Space",
    "Wrist Rest 1",
    "Wrist Rest 2",
];

#[derive(Debug, Eq, PartialEq)]
pub enum StreamError<E> {
    EnterDirect(E),
    Frame(ExactWriteError<E>),
}

impl<E: fmt::Display> fmt::Display for StreamError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EnterDirect(error) => {
                write!(f, "Turtle Beach KP7 did not accept direct mode: {error}")
            }
            Self::Frame(error) => write!(f, "Turtle Beach KP7 color frame failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for StreamError<E> {}

/// Feature report that lets the host control the LEDs until it stops sending.
///
/// The upstream constructor sends this. Here only [`DirectFrame::hold`] does.
#[must_use]
pub const fn enter_direct_report() -> OutputReport<FEATURE_REPORT_LEN> {
    OutputReport::from_array([ENTER_DIRECT_REPORT_ID, 0x00, 0x01, 0x00, 0x00])
}

/// Both pages of one complete color frame. Building it performs no I/O.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectFrame([OutputReport<OUTPUT_REPORT_LEN>; 2]);

impl DirectFrame {
    /// Takes one color per LED in presentation order.
    #[must_use]
    pub fn new(colors: &[Rgb8; LED_COUNT]) -> Self {
        let mut led_data = [0; PAGE_LED_BYTES * 2];
        for (color, slot) in colors.iter().zip(DEVICE_SLOTS) {
            led_data[slot * 3..slot * 3 + 3].copy_from_slice(&[color.r, color.g, color.b]);
        }
        let (first, second) = led_data.split_at(PAGE_LED_BYTES);
        let page = |index, data: &[u8]| {
            let mut bytes = [0; OUTPUT_REPORT_LEN];
            bytes[0] = DIRECT_REPORT_ID;
            bytes[1] = index;
            bytes[2..].copy_from_slice(data);
            OutputReport::from_array(bytes)
        };
        Self([page(0, first), page(1, second)])
    }

    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<OUTPUT_REPORT_LEN>; 2] {
        &self.0
    }

    /// Sends both pages once. The keypad ignores them outside direct mode.
    ///
    /// # Errors
    /// Stops at the first transport failure or short write.
    pub fn send<W: OutputWriter<OUTPUT_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        self.0
            .iter()
            .try_for_each(|report| write_exact(writer, report))
    }

    /// Enters direct mode and repeats this frame for as long as `wait` allows.
    ///
    /// `wait` receives [`KEEPALIVE_INTERVAL`] before every repeat. It pauses for
    /// that time and returns true, or returns false to stop. Returns the number
    /// of frames sent. There is no exit command: the keypad resumes its onboard
    /// effect after the frames stop.
    ///
    /// # Errors
    /// Stops at the first transport failure or short write.
    pub fn hold<IO, E>(
        &self,
        io: &mut IO,
        mut wait: impl FnMut(Duration) -> bool,
    ) -> Result<u32, StreamError<E>>
    where
        IO: FeatureWriter<FEATURE_REPORT_LEN, Error = E>
            + OutputWriter<OUTPUT_REPORT_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        send_feature(io, &enter_direct_report()).map_err(StreamError::EnterDirect)?;
        let mut frames = 0;
        loop {
            self.send(io).map_err(StreamError::Frame)?;
            frames += 1;
            if !wait(KEEPALIVE_INTERVAL) {
                return Ok(frames);
            }
        }
    }
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: DETECTOR_NAME.into(),
        vendor: "Turtle Beach".into(),
        description: "Turtle Beach Command Series KP7 Keypad".into(),
        device_type: DeviceType::Keypad,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: ZONES.iter().map(|(name, _)| (*name).into()).collect(),
        led_names: LED_NAMES.iter().map(|name| (*name).into()).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::sync::Arc;

    #[derive(Default)]
    struct FakeKeypad {
        sent: Vec<Vec<u8>>,
        fail_at: Option<usize>,
        short: bool,
    }

    impl FakeKeypad {
        fn record(&mut self, bytes: &[u8]) -> Result<(), io::Error> {
            if self.fail_at == Some(self.sent.len()) {
                return Err(io::Error::other("unplugged"));
            }
            self.sent.push(bytes.to_vec());
            Ok(())
        }
    }

    impl FeatureWriter<FEATURE_REPORT_LEN> for FakeKeypad {
        type Error = io::Error;

        fn send_feature_report(
            &mut self,
            report: &OutputReport<FEATURE_REPORT_LEN>,
        ) -> Result<(), io::Error> {
            self.record(report.as_bytes())
        }
    }

    impl OutputWriter<OUTPUT_REPORT_LEN> for FakeKeypad {
        type Error = io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<OUTPUT_REPORT_LEN>,
        ) -> Result<usize, io::Error> {
            self.record(report.as_bytes())?;
            Ok(OUTPUT_REPORT_LEN - usize::from(self.short))
        }
    }

    fn frame() -> DirectFrame {
        DirectFrame::new(&std::array::from_fn(|index| {
            let value = u8::try_from(index).unwrap();
            Rgb8::new(value + 1, value + 101, value + 201)
        }))
    }

    #[test]
    fn matcher_uses_the_interface_and_ignores_usage() {
        let endpoint = |pid, interface, usage| {
            HidEndpointInfo::new(
                Arc::from(&b"kp7"[..]),
                0x10F5,
                pid,
                interface,
                0xFF00,
                usage,
                None,
                None,
                None,
            )
        };
        assert!(matches(&endpoint(0x503A, 4, 1)));
        assert!(matches(&endpoint(0x503A, 4, 2)));
        assert!(!matches(&endpoint(0x503A, 3, 1)));
        assert!(!matches(&endpoint(0x503E, 4, 1)));
    }

    #[test]
    fn pages_split_the_device_ordered_buffer() {
        let frame = frame();
        let [first, second] = frame.reports();
        let (first, second) = (first.as_bytes(), second.as_bytes());
        assert_eq!(first[..2], [0xEF, 0x00]);
        assert_eq!(second[..2], [0xEF, 0x01]);
        // Slot 0 is F14, presentation LED 4.
        assert_eq!(first[2..5], [5, 105, 205]);
        // Slot 20 (upper-page boundary) is Number Pad Enter, LED 29.
        assert_eq!(first[62..], [30, 130]);
        assert_eq!(second[2], 230);
        // Slots 31 and 32 are the wrist rest.
        assert_eq!(second[33..39], [32, 132, 232, 33, 133, 233]);
        assert!(second[39..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn every_led_has_one_slot_and_one_place() {
        let mut slots = DEVICE_SLOTS;
        slots.sort_unstable();
        assert!(slots.into_iter().eq(0..LED_COUNT));
        assert!(KEYPAD_MATRIX.iter().flatten().flatten().copied().eq(0..28));
        assert_eq!(ZONES.iter().map(|zone| zone.1).sum::<usize>(), LED_COUNT);
        let device = description();
        assert_eq!(device.device_type, DeviceType::Keypad);
        assert_eq!(device.led_names[3 + 27], "Key: Space");
        assert_eq!(device.zone_names, ["Indicators", "Keypad", "Wrist Rest"]);
    }

    #[test]
    fn hold_enters_direct_mode_once_and_repeats_the_frame() {
        let frame = frame();
        let mut keypad = FakeKeypad::default();
        let mut waits = 0;
        let frames = frame
            .hold(&mut keypad, |interval| {
                assert_eq!(interval, Duration::from_millis(50));
                waits += 1;
                waits < 3
            })
            .unwrap();
        assert_eq!(frames, 3);
        assert_eq!(keypad.sent.len(), 7);
        assert_eq!(keypad.sent[0], [14, 0, 1, 0, 0]);
        for pages in keypad.sent[1..].chunks(2) {
            assert_eq!(pages[0], frame.reports()[0].as_bytes());
            assert_eq!(pages[1], frame.reports()[1].as_bytes());
        }
    }

    #[test]
    fn failures_stop_the_stream() {
        let mut keypad = FakeKeypad {
            fail_at: Some(0),
            ..FakeKeypad::default()
        };
        assert!(matches!(
            frame().hold(&mut keypad, |_| true),
            Err(StreamError::EnterDirect(_))
        ));
        assert_eq!(keypad.sent.len(), 0);

        let mut keypad = FakeKeypad {
            fail_at: Some(4),
            ..FakeKeypad::default()
        };
        assert!(matches!(
            frame().hold(&mut keypad, |_| true),
            Err(StreamError::Frame(ExactWriteError::Transport(_)))
        ));

        let mut keypad = FakeKeypad {
            short: true,
            ..FakeKeypad::default()
        };
        assert!(matches!(
            frame().hold(&mut keypad, |_| true),
            Err(StreamError::Frame(ExactWriteError::ShortWrite { .. }))
        ));
        assert_eq!(keypad.sent.len(), 2);
    }
}
