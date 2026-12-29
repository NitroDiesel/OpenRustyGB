//! Fractal Design Scape headset.
//!
//! Every report is 64 bytes with report ID `02`. Family `A4` uploads and selects
//! stored effects, family `A5` streams unacknowledged Direct frames. Upstream
//! marks Custom and Off as saved automatically. Off consists only of a slot
//! selection, and Direct selects slot 1 before streaming, so all three modes can
//! change what the headset keeps.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::{Duration, Instant};

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, PendingInputReader,
    TimedInputReader,
};

pub const REPORT_LEN: usize = 64;
pub const LEDS_PER_CUP: usize = 6;
pub const LED_COUNT: usize = 12;
pub const FRAME_LEN: usize = LED_COUNT * 3;
pub const EFFECT_HEADER_LEN: usize = 48;
pub const EFFECT_LEN: usize = EFFECT_HEADER_LEN + FRAME_LEN;
pub const MAX_CHUNK: usize = 60;
/// Upstream measured dropped chunks at eight or more outstanding.
pub const CHUNKS_IN_FLIGHT: usize = 4;
pub const REPLY_TIMEOUT_MS: i32 = 2000;
pub const READ_ATTEMPTS: usize = 10;
pub const UPLOAD_DELAY: Duration = Duration::from_millis(500);
pub const KEEP_ALIVE: Duration = Duration::from_secs(2);
/// Native default for every LED ("Fractal blue").
pub const DEFAULT_COLOR: Rgb8 = Rgb8::new(0x00, 0x74, 0xC5);

pub const MODE_DIRECT: u32 = 0xFE;
pub const MODE_CUSTOM: u32 = 0xFF;
pub const MODE_OFF: u32 = 0x0A;

const REPORT_ID: u8 = 0x02;
const EFFECT_SLOT: u8 = 1;
const OFF_SLOT: u8 = 0;
const EFFECT_STILL: u8 = 0x01;
const FRAME_RATE: u8 = 20;

const FAMILY_EFFECT: u8 = 0xA4;
const EFFECT_SET: u8 = 0x01;
const EFFECT_SEND: u8 = 0x02;
const EFFECT_COMMIT: u8 = 0x03;
const EFFECT_SELECT: u8 = 0x04;
const FAMILY_STREAM: u8 = 0xA5;
const STREAM_FRAME: u8 = 0x01;
const STREAM_START: u8 = 0xF0;
const STREAM_STOP: u8 = 0xF1;
const STREAM_BRIGHTNESS: u8 = 0xFF;
const FAMILY_HEADSET: u8 = 0xF1;
const HEADSET_FIRMWARE: u8 = 0x01;

/// The native drain loop is unbounded. This cap keeps a chatty device from
/// stalling a command.
const MAX_STALE_REPORTS: usize = 64;

pub const MATCHES: [HidDeviceMatch; 2] = [detector(0x0001), detector(0x2001)];

const fn detector(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: 0x36BC,
        product_id,
        interface_number: None,
        usage_page: Some(0xFF00),
        usage: Some(0x01),
    }
}

#[must_use]
pub fn matcher(endpoint: &HidEndpointInfo) -> Option<HidDeviceMatch> {
    MATCHES
        .into_iter()
        .find(|candidate| candidate.matches(endpoint))
}

#[must_use]
pub const fn device_name(product_id: u16) -> Option<&'static str> {
    match product_id {
        0x0001 => Some("Fractal Design Scape"),
        0x2001 => Some("Fractal Design Scape (Wired)"),
        _ => None,
    }
}

/// A transport that can write reports, drain stale input and wait for replies.
pub trait ScapeIo:
    OutputWriter<REPORT_LEN, Error = <Self as ScapeIo>::IoError>
    + PendingInputReader<REPORT_LEN, Error = <Self as ScapeIo>::IoError>
    + TimedInputReader<REPORT_LEN, Error = <Self as ScapeIo>::IoError>
{
    type IoError: std::error::Error + Send + Sync + 'static;
}

impl<T, E> ScapeIo for T
where
    T: OutputWriter<REPORT_LEN, Error = E>
        + PendingInputReader<REPORT_LEN, Error = E>
        + TimedInputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    type IoError = E;
}

type ScapeResult<T, IO> = Result<T, ScapeError<<IO as ScapeIo>::IoError>>;

#[derive(Debug, Eq, PartialEq)]
pub enum ScapeError<E> {
    Transport(E),
    ShortWrite { actual: usize },
    Timeout { family: u8, command: u8 },
    NoMatchingReply { family: u8, command: u8 },
    Rejected { family: u8, command: u8, status: u8 },
}

impl<E: fmt::Display> fmt::Display for ScapeError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "Fractal Design Scape HID I/O failed: {error}"),
            Self::ShortWrite { actual } => write!(
                f,
                "short Fractal Design Scape write: expected {REPORT_LEN} bytes, wrote {actual}"
            ),
            Self::Timeout { family, command } => write!(
                f,
                "Fractal Design Scape did not answer command {family:02X} {command:02X}"
            ),
            Self::NoMatchingReply { family, command } => write!(
                f,
                "Fractal Design Scape sent no matching reply to command {family:02X} {command:02X}"
            ),
            Self::Rejected {
                family,
                command,
                status,
            } => write!(
                f,
                "Fractal Design Scape rejected command {family:02X} {command:02X} with status {status:02X}"
            ),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for ScapeError<E> {}

fn report(family: u8, command: u8, payload: &[u8]) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0; REPORT_LEN];
    bytes[..3].copy_from_slice(&[REPORT_ID, family, command]);
    bytes[3..3 + payload.len()].copy_from_slice(payload);
    OutputReport::from_array(bytes)
}

fn frame(colors: &[Rgb8; LED_COUNT]) -> [u8; FRAME_LEN] {
    let mut bytes = [0; FRAME_LEN];
    for (target, color) in bytes.as_chunks_mut::<3>().0.iter_mut().zip(colors) {
        target.copy_from_slice(&[color.r, color.g, color.b]);
    }
    bytes
}

fn stream_report(command: u8, frame: &[u8; FRAME_LEN]) -> OutputReport<REPORT_LEN> {
    let mut payload = [0; 2 + FRAME_LEN];
    payload[1] = STREAM_BRIGHTNESS;
    payload[2..].copy_from_slice(frame);
    report(FAMILY_STREAM, command, &payload)
}

fn write<IO: ScapeIo>(io: &mut IO, report: &OutputReport<REPORT_LEN>) -> ScapeResult<(), IO> {
    let actual = io.write_output(report).map_err(ScapeError::Transport)?;
    // The Windows backend returns the padded length, so more is still complete.
    if actual < REPORT_LEN {
        return Err(ScapeError::ShortWrite { actual });
    }
    Ok(())
}

fn send_command<IO: ScapeIo>(
    io: &mut IO,
    family: u8,
    command: u8,
    payload: &[u8],
) -> ScapeResult<[u8; REPORT_LEN], IO> {
    let mut stale = [0; REPORT_LEN];
    for _ in 0..MAX_STALE_REPORTS {
        if io.read_pending(&mut stale).map_err(ScapeError::Transport)? == 0 {
            break;
        }
    }
    write(io, &report(family, command, payload))?;
    read_reply(io, family, command)
}

fn read_reply<IO: ScapeIo>(
    io: &mut IO,
    family: u8,
    command: u8,
) -> ScapeResult<[u8; REPORT_LEN], IO> {
    for _ in 0..READ_ATTEMPTS {
        let mut response = [0; REPORT_LEN];
        let count = io
            .read_input_timeout(&mut response, REPLY_TIMEOUT_MS)
            .map_err(ScapeError::Transport)?;
        if count == 0 {
            return Err(ScapeError::Timeout { family, command });
        }
        // A reply too short to hold a status byte cannot confirm anything.
        if count < 4 || response[1] != family || response[2] != command {
            continue;
        }
        return match response[3] {
            0 => Ok(response),
            status => Err(ScapeError::Rejected {
                family,
                command,
                status,
            }),
        };
    }
    Err(ScapeError::NoMatchingReply { family, command })
}

/// Queries the BCD firmware version. This writes a request, so it is not part of
/// an enumeration-only probe.
///
/// # Errors
///
/// Returns [`ScapeError`] when the request fails or is not acknowledged.
pub fn read_firmware_version<IO: ScapeIo>(io: &mut IO) -> ScapeResult<String, IO> {
    let reply = send_command(io, FAMILY_HEADSET, HEADSET_FIRMWARE, &[])?;
    Ok(format!(
        "{:02X}.{:02X}.{:02X}",
        reply[4], reply[5], reply[6]
    ))
}

/// Builds the one-frame still effect that Custom mode stores.
#[must_use]
pub fn still_effect(colors: &[Rgb8; LED_COUNT]) -> [u8; EFFECT_LEN] {
    let mut package = [0; EFFECT_LEN];
    // Magic, frame count, brightness, frame rate, seconds, reserved, effect type.
    package[..8].copy_from_slice(&[0xA5, 0x5A, 1, 0xFF, FRAME_RATE, 1, 0, EFFECT_STILL]);
    package[EFFECT_HEADER_LEN..].copy_from_slice(&frame(colors));
    package
}

/// A stored-effect change: an optional upload followed by a slot selection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredUpdate {
    package: Option<[u8; EFFECT_LEN]>,
    slot: u8,
}

impl StoredUpdate {
    #[must_use]
    pub fn custom(colors: &[Rgb8; LED_COUNT]) -> Self {
        Self {
            package: Some(still_effect(colors)),
            slot: EFFECT_SLOT,
        }
    }

    #[must_use]
    pub const fn off() -> Self {
        Self {
            package: None,
            slot: OFF_SLOT,
        }
    }

    /// Uploads the effect, if any, and selects its slot. The headset keeps the
    /// result. The slot is not selected when the upload fails.
    ///
    /// # Errors
    ///
    /// Returns [`ScapeError`] at the first failed, missing or rejected step.
    pub fn apply<IO: ScapeIo>(&self, io: &mut IO) -> ScapeResult<(), IO> {
        if let Some(package) = &self.package {
            upload(io, self.slot, package)?;
        }
        select_slot(io, self.slot)
    }
}

fn select_slot<IO: ScapeIo>(io: &mut IO, slot: u8) -> ScapeResult<(), IO> {
    send_command(io, FAMILY_EFFECT, EFFECT_SELECT, &[slot]).map(drop)
}

fn upload<IO: ScapeIo>(io: &mut IO, slot: u8, package: &[u8; EFFECT_LEN]) -> ScapeResult<(), IO> {
    let checksum = package
        .iter()
        .fold(0_u8, |sum, byte| sum.wrapping_add(*byte));
    let length = u16::try_from(EFFECT_LEN)
        .expect("effect length fits in u16")
        .to_le_bytes();
    send_command(
        io,
        FAMILY_EFFECT,
        EFFECT_SET,
        &[slot, checksum, length[0], length[1]],
    )?;
    send_chunks(io, package)?;
    send_command(io, FAMILY_EFFECT, EFFECT_COMMIT, &[]).map(drop)
}

fn send_chunks<IO: ScapeIo>(io: &mut IO, package: &[u8]) -> ScapeResult<(), IO> {
    let total = package.len().div_ceil(MAX_CHUNK);
    let mut chunks = package.chunks(MAX_CHUNK);
    let (mut sent, mut acknowledged) = (0, 0);
    while acknowledged < total {
        while sent - acknowledged < CHUNKS_IN_FLIGHT {
            let Some(chunk) = chunks.next() else { break };
            let mut payload = [0; 1 + MAX_CHUNK];
            payload[0] = u8::try_from(chunk.len()).expect("chunk length fits in u8");
            payload[1..=chunk.len()].copy_from_slice(chunk);
            write(io, &report(FAMILY_EFFECT, EFFECT_SEND, &payload))?;
            sent += 1;
        }
        read_reply(io, FAMILY_EFFECT, EFFECT_SEND)?;
        acknowledged += 1;
    }
    Ok(())
}

/// Merges rapid stored-effect changes and releases the newest one 500 ms after
/// the last request. Cancel it before starting a [`DirectStream`].
#[derive(Clone, Debug, Default)]
pub struct UpdateQueue {
    pending: Option<(StoredUpdate, Instant)>,
}

impl UpdateQueue {
    pub fn queue(&mut self, update: StoredUpdate, now: Instant) {
        self.pending = Some((update, now + UPLOAD_DELAY));
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    pub fn take_due(&mut self, now: Instant) -> Option<StoredUpdate> {
        self.pending
            .take_if(|(_, due)| now >= *due)
            .map(|(update, _)| update)
    }
}

/// Active Direct stream. Stopping or dropping it sends the stop command. The
/// previously selected effect slot cannot be read back, so it is not restored.
#[derive(Debug)]
pub struct DirectStream<'a, IO: ScapeIo> {
    io: &'a mut IO,
    frame: [u8; FRAME_LEN],
    next_keep_alive: Instant,
    active: bool,
}

impl<'a, IO: ScapeIo> DirectStream<'a, IO> {
    /// Selects the effect slot, starts streaming and sends the first frame.
    ///
    /// # Errors
    ///
    /// Returns [`ScapeError`] if any step fails. A stream that may have started
    /// is stopped first.
    pub fn start(
        io: &'a mut IO,
        colors: &[Rgb8; LED_COUNT],
        now: Instant,
    ) -> ScapeResult<Self, IO> {
        select_slot(io, EFFECT_SLOT)?;
        let mut stream = Self {
            io,
            frame: [0; FRAME_LEN],
            next_keep_alive: now + KEEP_ALIVE,
            active: true,
        };
        write(stream.io, &stream_report(STREAM_START, &[0; FRAME_LEN]))?;
        stream.send(colors)?;
        Ok(stream)
    }

    /// Sends one unacknowledged frame and keeps it for later keepalives.
    ///
    /// # Errors
    ///
    /// Returns [`ScapeError`] when the report is not fully accepted.
    pub fn send(&mut self, colors: &[Rgb8; LED_COUNT]) -> ScapeResult<(), IO> {
        self.frame = frame(colors);
        write(self.io, &stream_report(STREAM_FRAME, &self.frame))
    }

    /// Repeats the last frame every two seconds. The caller drives this clock.
    ///
    /// # Errors
    ///
    /// Returns [`ScapeError`] when the report is not fully accepted.
    pub fn keep_alive(&mut self, now: Instant) -> ScapeResult<bool, IO> {
        if now < self.next_keep_alive {
            return Ok(false);
        }
        self.next_keep_alive = now + KEEP_ALIVE;
        write(self.io, &stream_report(STREAM_FRAME, &self.frame))?;
        Ok(true)
    }

    /// Stops streaming.
    ///
    /// # Errors
    ///
    /// Returns [`ScapeError`] when the stop report is not fully accepted.
    pub fn stop(mut self) -> ScapeResult<(), IO> {
        self.stop_stream()
    }

    fn stop_stream(&mut self) -> ScapeResult<(), IO> {
        self.active = false;
        write(self.io, &stream_report(STREAM_STOP, &[0; FRAME_LEN]))
    }
}

impl<IO: ScapeIo> Drop for DirectStream<'_, IO> {
    fn drop(&mut self) {
        if self.active {
            // Best effort, like the native destructor. `stop` reports failures.
            let _ = self.stop_stream();
        }
    }
}

#[must_use]
pub fn description(product_id: u16) -> Option<ControllerDescription> {
    let zones = ["Left Cup", "Right Cup"];
    let mode = |name: &str, value, color_mode| ModeDescription {
        name: name.into(),
        value,
        color_mode,
        speed: None,
        brightness: None,
    };
    Some(ControllerDescription {
        name: device_name(product_id)?.into(),
        vendor: "Fractal Design".into(),
        description: "Fractal Design Scape Headset Device".into(),
        device_type: DeviceType::Headset,
        modes: vec![
            mode("Direct", MODE_DIRECT, ModeColorMode::PerLed),
            mode("Custom", MODE_CUSTOM, ModeColorMode::PerLed),
            mode("Off", MODE_OFF, ModeColorMode::None),
        ],
        zone_names: zones.map(String::from).to_vec(),
        led_names: zones
            .iter()
            .flat_map(|zone| (1..=LEDS_PER_CUP).map(move |led| format!("{zone} LED {led}")))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::io;
    use std::sync::Arc;

    use super::*;

    /// Acknowledges every command except stream reports, like the headset.
    #[derive(Debug, Default)]
    struct Headset {
        writes: Vec<[u8; REPORT_LEN]>,
        replies: VecDeque<Vec<u8>>,
        reject: Option<(u8, u8)>,
        silent: bool,
        fail_stream: Option<u8>,
        most_in_flight: usize,
    }

    impl OutputWriter<REPORT_LEN> for Headset {
        type Error = io::Error;

        fn write_output(&mut self, report: &OutputReport<REPORT_LEN>) -> io::Result<usize> {
            let bytes = *report.as_bytes();
            self.writes.push(bytes);
            if bytes[1] == FAMILY_STREAM {
                if self.fail_stream == Some(bytes[2]) {
                    return Err(io::Error::other("unplugged"));
                }
            } else if !self.silent {
                let status = u8::from(self.reject == Some((bytes[1], bytes[2])));
                self.replies
                    .push_back(vec![2, bytes[1], bytes[2], status, 0x03, 0x30, 0x00]);
                self.most_in_flight = self.most_in_flight.max(self.replies.len());
            }
            Ok(REPORT_LEN)
        }
    }

    impl Headset {
        fn read(&mut self, report: &mut [u8; REPORT_LEN]) -> usize {
            let Some(reply) = self.replies.pop_front() else {
                return 0;
            };
            report[..reply.len()].copy_from_slice(&reply);
            reply.len()
        }

        fn commands(&self) -> Vec<[u8; 2]> {
            self.writes
                .iter()
                .map(|bytes| [bytes[1], bytes[2]])
                .collect()
        }
    }

    impl PendingInputReader<REPORT_LEN> for Headset {
        type Error = io::Error;

        fn read_pending(&mut self, report: &mut [u8; REPORT_LEN]) -> io::Result<usize> {
            Ok(self.read(report))
        }
    }

    impl TimedInputReader<REPORT_LEN> for Headset {
        type Error = io::Error;

        fn read_input_timeout(
            &mut self,
            report: &mut [u8; REPORT_LEN],
            timeout_ms: i32,
        ) -> io::Result<usize> {
            assert_eq!(timeout_ms, 2000);
            Ok(self.read(report))
        }
    }

    fn colors() -> [Rgb8; LED_COUNT] {
        std::array::from_fn(|index| {
            let base = u8::try_from(index * 3).unwrap();
            Rgb8::new(base, base + 1, base + 2)
        })
    }

    fn endpoint(vendor_id: u16, product_id: u16, page: u16, usage: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"scape"[..]),
            vendor_id,
            product_id,
            0,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn detectors_match_the_dongle_and_wired_products_only() {
        for (product_id, name) in [
            (0x0001, "Fractal Design Scape"),
            (0x2001, "Fractal Design Scape (Wired)"),
        ] {
            assert!(matcher(&endpoint(0x36BC, product_id, 0xFF00, 1)).is_some());
            assert_eq!(description(product_id).unwrap().name, name);
        }
        for other in [
            endpoint(0x36BD, 0x0001, 0xFF00, 1),
            endpoint(0x36BC, 0x0002, 0xFF00, 1),
            endpoint(0x36BC, 0x0001, 0xFF01, 1),
            endpoint(0x36BC, 0x0001, 0xFF00, 2),
        ] {
            assert!(matcher(&other).is_none());
        }
    }

    #[test]
    fn custom_uploads_two_chunks_commits_and_selects_slot_one() {
        let mut io = Headset::default();
        StoredUpdate::custom(&colors()).apply(&mut io).unwrap();
        assert_eq!(
            io.commands(),
            [[0xA4, 1], [0xA4, 2], [0xA4, 2], [0xA4, 3], [0xA4, 4]]
        );
        // Header sum: A5+5A+01+FF+14+01+01 = 0x215. Colors 0..=35 sum to 0x276.
        assert_eq!(&io.writes[0][..8], &[2, 0xA4, 1, 1, 0x8B, 84, 0, 0]);
        assert_eq!(
            &io.writes[1][..12],
            &[2, 0xA4, 2, 60, 0xA5, 0x5A, 1, 0xFF, 20, 1, 0, 1]
        );
        assert!(io.writes[1][12..52].iter().all(|byte| *byte == 0));
        assert_eq!(&io.writes[1][52..], &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        assert_eq!(&io.writes[2][..6], &[2, 0xA4, 2, 24, 12, 13]);
        assert_eq!(io.writes[2][27], 35);
        assert!(io.writes[2][28..].iter().all(|byte| *byte == 0));
        assert_eq!(&io.writes[4][..5], &[2, 0xA4, 4, 1, 0]);
    }

    #[test]
    fn long_uploads_keep_at_most_four_chunks_unacknowledged() {
        let mut io = Headset::default();
        send_chunks(&mut io, &[7; MAX_CHUNK * 9 + 1]).unwrap();
        assert_eq!(io.writes.len(), 10);
        assert_eq!(io.writes[9][3], 1);
        assert_eq!(io.most_in_flight, CHUNKS_IN_FLIGHT);
        assert!(io.replies.is_empty());
    }

    #[test]
    fn off_only_selects_slot_zero() {
        let mut io = Headset::default();
        StoredUpdate::off().apply(&mut io).unwrap();
        assert_eq!(io.writes.len(), 1);
        assert_eq!(&io.writes[0][..5], &[2, 0xA4, 4, 0, 0]);
    }

    #[test]
    fn a_rejected_upload_never_selects_the_slot() {
        for command in [EFFECT_SET, EFFECT_SEND, EFFECT_COMMIT] {
            let mut io = Headset {
                reject: Some((FAMILY_EFFECT, command)),
                ..Headset::default()
            };
            assert!(matches!(
                StoredUpdate::custom(&colors()).apply(&mut io),
                Err(ScapeError::Rejected { status: 1, .. })
            ));
            assert!(!io.commands().contains(&[0xA4, 4]));
        }
    }

    #[test]
    fn replies_skip_unrelated_reports_and_stay_bounded() {
        let mut io = Headset {
            silent: true,
            ..Headset::default()
        };
        io.replies.push_back(vec![2, 0xF1, 0x21, 0]);
        io.replies.push_back(vec![2, 0xA4, 4]);
        io.replies.push_back(vec![2, 0xA4, 4, 0]);
        assert!(read_reply(&mut io, 0xA4, 4).is_ok());

        assert!(matches!(
            read_reply(&mut io, 0xA4, 4),
            Err(ScapeError::Timeout {
                family: 0xA4,
                command: 4
            })
        ));

        io.replies = vec![vec![2, 0xF1, 0x21, 0]; READ_ATTEMPTS + 1].into();
        assert!(matches!(
            read_reply(&mut io, 0xA4, 4),
            Err(ScapeError::NoMatchingReply { .. })
        ));
        assert_eq!(io.replies.len(), 1);
    }

    #[test]
    fn commands_discard_stale_replies_first() {
        let mut io = Headset::default();
        io.replies.push_back(vec![2, 0xA4, 4, 9]);
        assert!(select_slot(&mut io, 1).is_ok());
    }

    #[test]
    fn firmware_version_is_bcd() {
        let mut io = Headset::default();
        assert_eq!(read_firmware_version(&mut io).unwrap(), "03.30.00");
        assert_eq!(&io.writes[0][..4], &[2, 0xF1, 1, 0]);
    }

    #[test]
    fn direct_stream_selects_starts_keeps_alive_and_stops() {
        let mut io = Headset::default();
        let start = Instant::now();
        let mut stream = DirectStream::start(&mut io, &colors(), start).unwrap();
        assert!(
            !stream
                .keep_alive(start + Duration::from_millis(1999))
                .unwrap()
        );
        assert!(stream.keep_alive(start + KEEP_ALIVE).unwrap());
        assert!(!stream.keep_alive(start + KEEP_ALIVE).unwrap());
        stream.stop().unwrap();
        assert_eq!(
            io.commands(),
            [[0xA4, 4], [0xA5, 0xF0], [0xA5, 1], [0xA5, 1], [0xA5, 0xF1]]
        );
        assert_eq!(&io.writes[1][..6], &[2, 0xA5, 0xF0, 0, 0xFF, 0]);
        assert_eq!(&io.writes[2][..8], &[2, 0xA5, 1, 0, 0xFF, 0, 1, 2]);
        assert_eq!(io.writes[2][40], 35);
        assert_eq!(io.writes[2], io.writes[3]);
        assert!(io.writes[4][5..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn direct_stream_failures_stop_only_a_stream_that_may_have_started() {
        let mut rejected = Headset {
            reject: Some((FAMILY_EFFECT, EFFECT_SELECT)),
            ..Headset::default()
        };
        assert!(DirectStream::start(&mut rejected, &colors(), Instant::now()).is_err());
        assert_eq!(rejected.commands(), [[0xA4, 4]]);

        for failing in [STREAM_START, STREAM_FRAME] {
            let mut io = Headset {
                fail_stream: Some(failing),
                ..Headset::default()
            };
            assert!(DirectStream::start(&mut io, &colors(), Instant::now()).is_err());
            assert_eq!(io.commands().last(), Some(&[0xA5, 0xF1]));
        }
    }

    #[test]
    fn queued_updates_merge_wait_and_cancel() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut queue = UpdateQueue::default();
        queue.queue(StoredUpdate::custom(&colors()), start);
        queue.queue(StoredUpdate::off(), at(400));
        assert_eq!(queue.take_due(at(899)), None);
        assert_eq!(queue.take_due(at(900)), Some(StoredUpdate::off()));
        assert_eq!(queue.take_due(at(2000)), None);
        queue.queue(StoredUpdate::off(), at(2000));
        queue.cancel();
        assert_eq!(queue.take_due(at(9000)), None);
    }

    #[test]
    fn metadata_matches_native_layout() {
        let description = description(0x0001).unwrap();
        assert_eq!(description.zone_names, ["Left Cup", "Right Cup"]);
        assert_eq!(description.led_names.len(), LED_COUNT);
        assert_eq!(description.led_names[0], "Left Cup LED 1");
        assert_eq!(description.led_names[11], "Right Cup LED 6");
        assert_eq!(
            description
                .modes
                .iter()
                .map(|mode| mode.value)
                .collect::<Vec<_>>(),
            [0xFE, 0xFF, 0x0A]
        );
    }
}
