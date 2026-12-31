#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::{Duration, Instant};

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter,
    PendingInputReader, write_exact,
};

pub const REPORT_LEN: usize = 64;
pub const LED_COUNT: usize = 108;
pub const MATRIX_WIDTH: usize = 12;
pub const MATRIX_HEIGHT: usize = 9;
pub const LEDS_PER_PACKET: usize = 20;
pub const COLOR_PACKET_COUNT: usize = LED_COUNT.div_ceil(LEDS_PER_PACKET);
pub const RESPONSE_TIMEOUT: Duration = Duration::from_secs(2);
pub const RESPONSE_POLL_INTERVAL: Duration = Duration::from_millis(10);
pub const KEEPALIVE_AFTER: Duration = Duration::from_secs(1);
pub const KEEPALIVE_POLL_INTERVAL: Duration = Duration::from_millis(250);
pub const ERROR_WINDOW: Duration = Duration::from_secs(10);
pub const ERROR_FLUSH_THRESHOLD: u32 = 5;
pub const ERROR_PAUSE_THRESHOLD: u32 = 10;
pub const ERROR_PAUSE_DURATION: Duration = Duration::from_secs(5);

pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x03F0,
    product_id: 0x02B5,
    interface_number: Some(1),
    usage_page: Some(0xFF13),
    usage: Some(0xFF00),
};

pub const MATRIX_MAP: [u8; LED_COUNT] = [
    26, 27, 44, 45, 62, 63, 80, 81, 98, 99, 8, 9, 25, 28, 43, 46, 61, 64, 79, 82, 97, 100, 7, 10,
    24, 29, 42, 47, 60, 65, 78, 83, 96, 101, 6, 11, 23, 30, 41, 48, 59, 66, 77, 84, 95, 102, 5, 12,
    22, 31, 40, 49, 58, 67, 76, 85, 94, 103, 4, 13, 21, 32, 39, 50, 57, 68, 75, 86, 93, 104, 3, 14,
    20, 33, 38, 51, 56, 69, 74, 87, 92, 105, 2, 15, 19, 34, 37, 52, 55, 70, 73, 88, 91, 106, 1, 16,
    18, 35, 36, 53, 54, 71, 72, 89, 90, 107, 0, 17,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidColorCount(pub usize);

impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "HyperX QuadCast 2 S requires exactly {LED_COUNT} colors, got {}",
            self.0
        )
    }
}

impl std::error::Error for InvalidColorCount {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectColorTransaction([OutputReport<REPORT_LEN>; COLOR_PACKET_COUNT + 1]);

impl DirectColorTransaction {
    /// Builds the native direct-mode header followed by six color packets.
    ///
    /// # Errors
    /// Returns [`InvalidColorCount`] unless all 108 logical LEDs are supplied.
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidColorCount> {
        if colors.len() != LED_COUNT {
            return Err(InvalidColorCount(colors.len()));
        }
        let mut reports = [[0; REPORT_LEN]; COLOR_PACKET_COUNT + 1];
        reports[0][0] = 0x44;
        reports[0][1] = 0x01;
        reports[0][2] = 0x06;
        fill_color_reports(&mut reports[1..], colors, 0x02);
        Ok(Self(reports.map(OutputReport::from_array)))
    }

    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<REPORT_LEN>; COLOR_PACKET_COUNT + 1] {
        &self.0
    }

    /// Applies the whole direct transaction while preserving the native echoed-response checks.
    /// Communication timeouts and bad echoes are tracked but do not abort later packets, matching
    /// the native controller. Transport errors still fail the command explicitly.
    ///
    /// # Errors
    /// Returns a transport error if an output write or non-blocking input read fails.
    pub fn apply<IO, E>(
        &self,
        io: &mut IO,
        state: &mut CommunicationState,
    ) -> Result<ApplySummary, TransportError<E>>
    where
        IO: OutputWriter<REPORT_LEN, Error = E> + PendingInputReader<REPORT_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        apply_reports(&self.0, io, state)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SaveColorTransaction([OutputReport<REPORT_LEN>; COLOR_PACKET_COUNT + 3]);

impl SaveColorTransaction {
    /// Serializes the native persistent save sequence. Calling this constructor performs no I/O.
    ///
    /// # Errors
    /// Returns [`InvalidColorCount`] unless all 108 logical LEDs are supplied.
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidColorCount> {
        if colors.len() != LED_COUNT {
            return Err(InvalidColorCount(colors.len()));
        }
        let mut reports = [[0; REPORT_LEN]; COLOR_PACKET_COUNT + 3];
        reports[0][0] = 0x44;
        reports[0][1] = 0x03;
        reports[0][2] = 0x01;
        reports[0][3] = 0x06;
        fill_color_reports(&mut reports[1..=COLOR_PACKET_COUNT], colors, 0x04);
        reports[COLOR_PACKET_COUNT + 1][0] = 0x42;
        reports[COLOR_PACKET_COUNT + 1][1] = 0x02;
        reports[COLOR_PACKET_COUNT + 1][5] = 0xE8;
        reports[COLOR_PACKET_COUNT + 1][6] = 0x03;
        reports[COLOR_PACKET_COUNT + 2][0] = 0x40;
        reports[COLOR_PACKET_COUNT + 2][1] = 0x01;
        reports[COLOR_PACKET_COUNT + 2][4] = 0xFF;
        Ok(Self(reports.map(OutputReport::from_array)))
    }

    #[must_use]
    pub const fn reports(&self) -> &[OutputReport<REPORT_LEN>; COLOR_PACKET_COUNT + 3] {
        &self.0
    }

    /// Applies the native persistent save sequence. Applications must gate this operation behind
    /// an explicit persistent-write confirmation.
    ///
    /// # Errors
    /// Returns a transport error if an output write or non-blocking input read fails.
    pub fn apply<IO, E>(
        &self,
        io: &mut IO,
        state: &mut CommunicationState,
    ) -> Result<ApplySummary, TransportError<E>>
    where
        IO: OutputWriter<REPORT_LEN, Error = E> + PendingInputReader<REPORT_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        apply_reports(&self.0, io, state)
    }
}

fn fill_color_reports(reports: &mut [[u8; REPORT_LEN]], colors: &[Rgb8], command: u8) {
    for (packet, report) in reports.iter_mut().enumerate() {
        report[0] = 0x44;
        report[1] = command;
        report[2] = u8::try_from(packet).expect("color packet index fits in u8");
        for (slot, color) in colors
            .iter()
            .skip(packet * LEDS_PER_PACKET)
            .take(LEDS_PER_PACKET)
            .enumerate()
        {
            let offset = 4 + slot * 3;
            report[offset..offset + 3].copy_from_slice(&[color.r, color.g, color.b]);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ApplySummary {
    pub acknowledged: usize,
    pub missed_or_invalid: usize,
}

#[derive(Debug)]
pub enum TransportError<E> {
    Output(ExactWriteError<E>),
    Input(E),
}

impl<E: fmt::Display> fmt::Display for TransportError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Output(error) => write!(f, "HyperX QuadCast 2 S output failed: {error}"),
            Self::Input(error) => write!(f, "HyperX QuadCast 2 S input failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for TransportError<E> {}

#[derive(Clone, Debug)]
pub struct CommunicationState {
    errors: u32,
    last_error_time: Instant,
    pause_until: Instant,
}

impl Default for CommunicationState {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            errors: 0,
            last_error_time: now,
            pause_until: now,
        }
    }
}

impl CommunicationState {
    #[must_use]
    pub fn should_pause_updates(&self) -> bool {
        Instant::now() < self.pause_until
    }

    #[must_use]
    pub const fn error_count(&self) -> u32 {
        self.errors
    }

    fn track_error<IO, E>(&mut self, io: &mut IO) -> Result<(), E>
    where
        IO: PendingInputReader<REPORT_LEN, Error = E>,
        E: std::error::Error + Send + Sync + 'static,
    {
        let now = Instant::now();
        if now.duration_since(self.last_error_time) < ERROR_WINDOW {
            self.errors += 1;
        } else {
            self.errors = 1;
        }
        self.last_error_time = now;
        if self.errors >= ERROR_FLUSH_THRESHOLD {
            flush_pending(io)?;
        }
        if self.errors >= ERROR_PAUSE_THRESHOLD {
            self.pause_until = now + ERROR_PAUSE_DURATION;
            self.errors = 0;
        }
        Ok(())
    }
}

fn apply_reports<IO, E>(
    reports: &[OutputReport<REPORT_LEN>],
    io: &mut IO,
    state: &mut CommunicationState,
) -> Result<ApplySummary, TransportError<E>>
where
    IO: OutputWriter<REPORT_LEN, Error = E> + PendingInputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    if state.should_pause_updates() {
        return Ok(ApplySummary::default());
    }
    let mut summary = ApplySummary::default();
    for report in reports {
        write_exact(io, report).map_err(TransportError::Output)?;
        if wait_for_echo(io, report.as_bytes()).map_err(TransportError::Input)? {
            summary.acknowledged += 1;
        } else {
            summary.missed_or_invalid += 1;
            state.track_error(io).map_err(TransportError::Input)?;
        }
    }
    Ok(summary)
}

fn wait_for_echo<IO, E>(io: &mut IO, sent: &[u8; REPORT_LEN]) -> Result<bool, E>
where
    IO: PendingInputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let deadline = Instant::now() + RESPONSE_TIMEOUT;
    let mut response = [0; REPORT_LEN];
    loop {
        let count = io.read_pending(&mut response)?;
        if count > 0 {
            return Ok(count > 15 && response[14] == sent[0] && response[15] == sent[1]);
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        thread::sleep(RESPONSE_POLL_INTERVAL);
    }
}

fn flush_pending<IO, E>(io: &mut IO) -> Result<(), E>
where
    IO: PendingInputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let mut discard = [0; REPORT_LEN];
    while io.read_pending(&mut discard)? > 0 {}
    Ok(())
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "HyperX QuadCast 2 S".into(),
        vendor: "HyperX".into(),
        description: "HyperX Microphone Device".into(),
        device_type: DeviceType::Microphone,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Microphone".into()],
        led_names: (0..LED_COUNT).map(|index| format!("LED {index}")).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;

    use super::*;

    #[derive(Debug, Default)]
    struct RecordingIo {
        writes: Vec<[u8; REPORT_LEN]>,
        echoes: Vec<[u8; REPORT_LEN]>,
    }

    impl OutputWriter<REPORT_LEN> for RecordingIo {
        type Error = io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<REPORT_LEN>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            let mut echo = [0; REPORT_LEN];
            echo[14] = report.as_bytes()[0];
            echo[15] = report.as_bytes()[1];
            self.echoes.push(echo);
            Ok(REPORT_LEN)
        }
    }

    impl PendingInputReader<REPORT_LEN> for RecordingIo {
        type Error = io::Error;

        fn read_pending(&mut self, report: &mut [u8; REPORT_LEN]) -> Result<usize, Self::Error> {
            if self.echoes.is_empty() {
                return Ok(0);
            }
            *report = self.echoes.remove(0);
            Ok(REPORT_LEN)
        }
    }

    fn endpoint(interface: i32, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"quadcast-2s"[..]),
            0x03F0,
            0x02B5,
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
        assert!(matches(&endpoint(1, 0xFF13, 0xFF00)));
        assert!(!matches(&endpoint(0, 0xFF13, 0xFF00)));
        assert!(!matches(&endpoint(1, 0xFF12, 0xFF00)));
        assert!(!matches(&endpoint(1, 0xFF13, 0xFF01)));
    }

    #[test]
    fn direct_packets_are_byte_exact_and_fragment_108_leds() {
        let colors = (0..LED_COUNT)
            .map(|index| {
                let index = u8::try_from(index).expect("test LED index fits in u8");
                Rgb8::new(index, index + 1, index + 2)
            })
            .collect::<Vec<_>>();
        let tx = DirectColorTransaction::new(&colors).unwrap();
        assert_eq!(&tx.reports()[0].as_bytes()[..4], &[0x44, 0x01, 0x06, 0]);
        assert_eq!(
            &tx.reports()[1].as_bytes()[..10],
            &[0x44, 0x02, 0, 0, 0, 1, 2, 1, 2, 3]
        );
        assert_eq!(tx.reports()[6].as_bytes()[2], 5);
        assert_eq!(&tx.reports()[6].as_bytes()[4..7], &[100, 101, 102]);
        assert_eq!(&tx.reports()[6].as_bytes()[25..28], &[107, 108, 109]);
        assert!(
            tx.reports()[6].as_bytes()[28..]
                .iter()
                .all(|byte| *byte == 0)
        );
        let mut io = RecordingIo::default();
        let summary = tx
            .apply(&mut io, &mut CommunicationState::default())
            .unwrap();
        assert_eq!(summary.acknowledged, 7);
        assert_eq!(summary.missed_or_invalid, 0);
        assert_eq!(io.writes.len(), 7);
    }

    #[test]
    fn save_sequence_matches_native_shape_without_performing_io() {
        let tx = SaveColorTransaction::new(&[Rgb8::new(1, 2, 3); LED_COUNT]).unwrap();
        assert_eq!(tx.reports().len(), 9);
        assert_eq!(&tx.reports()[0].as_bytes()[..4], &[0x44, 0x03, 0x01, 0x06]);
        for (packet, report) in tx.reports()[1..=6].iter().enumerate() {
            assert_eq!(
                &report.as_bytes()[..4],
                &[
                    0x44,
                    0x04,
                    u8::try_from(packet).expect("packet index fits in u8"),
                    0,
                ]
            );
        }
        assert_eq!(
            &tx.reports()[7].as_bytes()[..7],
            &[0x42, 0x02, 0, 0, 0, 0xE8, 0x03]
        );
        assert_eq!(&tx.reports()[8].as_bytes()[..5], &[0x40, 0x01, 0, 0, 0xFF]);
    }

    #[test]
    fn metadata_and_matrix_mapping_preserve_native_shape() {
        let description = description();
        assert_eq!(description.name, "HyperX QuadCast 2 S");
        assert_eq!(description.zone_names, ["Microphone"]);
        assert_eq!(description.led_names.len(), LED_COUNT);
        assert_eq!(description.led_names[0], "LED 0");
        assert_eq!(description.led_names[107], "LED 107");
        assert_eq!((MATRIX_HEIGHT, MATRIX_WIDTH), (9, 12));
        assert_eq!(MATRIX_WIDTH * MATRIX_HEIGHT, LED_COUNT);
        assert_eq!(MATRIX_MAP[MATRIX_WIDTH], 25);
        assert_eq!(
            &MATRIX_MAP[8 * MATRIX_WIDTH..],
            &[18, 35, 36, 53, 54, 71, 72, 89, 90, 107, 0, 17]
        );
        assert_eq!(
            &MATRIX_MAP[..12],
            &[26, 27, 44, 45, 62, 63, 80, 81, 98, 99, 8, 9]
        );
        let mut sorted = MATRIX_MAP;
        sorted.sort_unstable();
        assert_eq!(
            sorted,
            std::array::from_fn(|index| u8::try_from(index).expect("matrix index fits in u8"))
        );
    }

    #[test]
    fn invalid_color_count_is_rejected() {
        assert!(DirectColorTransaction::new(&[Rgb8::BLACK; LED_COUNT - 1]).is_err());
        assert!(SaveColorTransaction::new(&[Rgb8::BLACK; LED_COUNT + 1]).is_err());
    }
}
