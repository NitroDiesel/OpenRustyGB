#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport, OutputWriter,
};

pub const REPORT_LEN: usize = 65;
pub const MAX_LED_COUNT: usize = 48;
pub const CPU_BLOCK_LED_COUNT: usize = 16;
pub const FAN_LED_MAX: usize = 32;
pub const PACKET_DELAY: Duration = Duration::from_millis(5);
pub const VENDOR_ID: u16 = 0x1B1C;

pub const PRODUCTS: &[(u16, &str, bool)] = &[
    (0x0C18, "Corsair Hydro H100i Platinum", true),
    (0x0C19, "Corsair Hydro H100i Platinum SE", true),
    (0x0C17, "Corsair Hydro H115i Platinum", true),
    (0x0C29, "Corsair Hydro H60i Pro XT", true),
    (0x0C20, "Corsair Hydro H100i Pro XT", true),
    (0x0C2D, "Corsair Hydro H100i Pro XT v2", true),
    (0x0C21, "Corsair Hydro H115i Pro XT", true),
    (0x0C22, "Corsair Hydro H150i Pro XT", true),
    (0x0C35, "Corsair Hydro H100i Elite", false),
    (0x0C36, "Corsair Hydro H115i Elite", false),
    (0x0C37, "Corsair Hydro H150i Elite", false),
    (0x0C40, "Corsair Hydro H100i Elite White", false),
    (0x0C41, "Corsair Hydro H150i Elite White", false),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Model {
    pub product_id: u16,
    pub name: &'static str,
    pub has_rgb_fan: bool,
}

#[must_use]
pub fn match_model(endpoint: &HidEndpointInfo) -> Option<Model> {
    PRODUCTS.iter().find_map(|&(pid, name, has_rgb_fan)| {
        (endpoint.vendor_id == VENDOR_ID && endpoint.product_id == pid).then_some(Model {
            product_id: pid,
            name,
            has_rgb_fan,
        })
    })
}

#[must_use]
pub const fn matcher(model: Model) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VENDOR_ID,
        product_id: model.product_id,
        interface_number: None,
        usage_page: None,
        usage: None,
    }
}

const MAGIC_1: [u8; 61] = [
    1, 1, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 127, 127, 127, 127, 255,
    0, 255, 255, 255, 255, 0, 255, 255, 255, 255, 0, 255, 255, 255, 255, 0, 255, 255, 255, 255, 0,
    255, 255, 255, 255, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255,
];
const MAGIC_2: [u8; 61] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
];
const MAGIC_3: [u8; 61] = [
    40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
    64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
];
const HARDWARE_MAGIC_1: [u8; 61] = [
    0, 1, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 127, 127, 127, 127, 127,
    9, 32, 7, 0, 11, 0, 255, 255, 255, 255, 0, 255, 255, 255, 255, 0, 255, 255, 255, 255, 0, 255,
    255, 255, 255, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
];
const HARDWARE_MAGIC_2: [u8; 61] = [
    10, 1, 4, 7, 5, 6, 7, 8, 9, 10, 11, 0, 1, 2, 3, 4, 1, 10, 7, 4, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2,
    1, 0, 1, 10, 7, 4, 1, 10, 9, 8, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255,
];
const HARDWARE_MAGIC_3: [u8; 61] = [
    7, 6, 5, 4, 3, 2, 1, 0, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12,
    12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 12, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
];
const HARDWARE_MAGIC_4: [u8; 61] = [
    0, 0, 255, 0, 74, 255, 0, 148, 255, 0, 223, 255, 0, 255, 170, 0, 255, 21, 127, 127, 0, 250, 0,
    6, 219, 0, 50, 215, 0, 88, 246, 0, 118, 148, 0, 180, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

#[derive(Debug)]
pub enum Error<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    TooManyColors(usize),
    TooFewColors(usize),
}
impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "Corsair Hydro Platinum HID transport failed: {e}"),
            Self::ShortWrite { expected, actual } => write!(
                f,
                "short Corsair Hydro Platinum write: expected {expected}, got {actual}"
            ),
            Self::TooManyColors(n) => write!(
                f,
                "Corsair Hydro Platinum supports at most 48 LEDs, got {n}"
            ),
            Self::TooFewColors(n) => write!(
                f,
                "Corsair Hydro Platinum requires at least 16 CPU block colors, got {n}"
            ),
        }
    }
}
impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub struct State {
    sequence: u8,
}
impl State {
    fn next(&mut self) -> u8 {
        self.sequence = if self.sequence < 31 {
            self.sequence + 1
        } else {
            1
        };
        self.sequence << 3
    }
}

fn crc8(data: &[u8]) -> u8 {
    let mut crc = 0_u8;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ 0x07
            } else {
                crc << 1
            };
        }
    }
    crc
}

fn build_magic(state: &mut State, magic: &[u8; 61], command: u8) -> [u8; REPORT_LEN] {
    let mut report = [0_u8; REPORT_LEN];
    report[1] = 0x3F;
    report[2] = state.next() | command;
    report[3..64].copy_from_slice(magic);
    report[64] = crc8(&report[2..64]);
    report
}

fn build_colors(state: &mut State, colors: &[Rgb8], command: u8) -> [u8; REPORT_LEN] {
    let mut report = [0_u8; REPORT_LEN];
    report[1] = 0x3F;
    report[2] = state.next() | command;
    for (index, color) in colors.iter().enumerate() {
        let offset = 3 + index * 3;
        report[offset..offset + 3].copy_from_slice(&[color.b, color.g, color.r]);
    }
    report[64] = crc8(&report[2..64]);
    report
}

fn write_exact<W: OutputWriter<REPORT_LEN>>(
    io: &mut W,
    report: [u8; REPORT_LEN],
) -> Result<(), Error<W::Error>> {
    let actual = io
        .write_output(&OutputReport::from_array(report))
        .map_err(Error::Transport)?;
    if actual != REPORT_LEN {
        return Err(Error::ShortWrite {
            expected: REPORT_LEN,
            actual,
        });
    }
    Ok(())
}

fn magic_exchange<T, E>(
    io: &mut T,
    state: &mut State,
    magic: &[u8; 61],
    command: u8,
) -> Result<[u8; REPORT_LEN], Error<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    write_exact(io, build_magic(state, magic, command))?;
    let mut response = [0_u8; REPORT_LEN];
    let _ = io.read_input(&mut response).map_err(Error::Transport)?;
    thread::sleep(PACKET_DELAY);
    Ok(response)
}

/// Sends the native three software-lighting magic packets and returns firmware parsed from the first response seen.
///
/// # Errors
/// Returns transport or short-write errors.
pub fn initialize<T, E>(io: &mut T, state: &mut State) -> Result<String, Error<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let first = magic_exchange(io, state, &MAGIC_1, 0b001)?;
    let _ = magic_exchange(io, state, &MAGIC_2, 0b010)?;
    let _ = magic_exchange(io, state, &MAGIC_3, 0b011)?;
    Ok(format!(
        "{}.{}.{}",
        first[2] >> 4,
        first[2] & 0x0F,
        first[3]
    ))
}

/// Restores native hardware-lighting state in the exact destructor order 2,3,4,1.
///
/// # Errors
/// Returns transport or short-write errors.
pub fn shutdown<T, E>(io: &mut T, state: &mut State) -> Result<(), Error<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let _ = magic_exchange(io, state, &HARDWARE_MAGIC_2, 0b010)?;
    let _ = magic_exchange(io, state, &HARDWARE_MAGIC_3, 0b011)?;
    let _ = magic_exchange(io, state, &HARDWARE_MAGIC_4, 0b100)?;
    let _ = magic_exchange(io, state, &HARDWARE_MAGIC_1, 0b001)?;
    Ok(())
}

/// Sends Direct colors in native 20/20/8 BGR packet chunks with 5 ms pacing.
///
/// # Errors
/// Requires 16..=48 colors and returns transport/short-write errors.
pub fn apply_colors<W: OutputWriter<REPORT_LEN>>(
    io: &mut W,
    state: &mut State,
    colors: &[Rgb8],
) -> Result<(), Error<W::Error>> {
    if colors.len() < CPU_BLOCK_LED_COUNT {
        return Err(Error::TooFewColors(colors.len()));
    }
    if colors.len() > MAX_LED_COUNT {
        return Err(Error::TooManyColors(colors.len()));
    }
    for (chunk_index, chunk) in colors.chunks(20).enumerate() {
        let Ok(index) = u8::try_from(chunk_index) else {
            return Err(Error::TooManyColors(colors.len()));
        };
        write_exact(io, build_colors(state, chunk, 0b100 + index))?;
        thread::sleep(PACKET_DELAY);
    }
    Ok(())
}

#[must_use]
pub fn description(model: Model, fan_led_count: usize) -> ControllerDescription {
    let fan_led_count = if model.has_rgb_fan {
        fan_led_count.min(FAN_LED_MAX)
    } else {
        0
    };
    let mut zones = vec!["CPU Block".into()];
    if model.has_rgb_fan {
        zones.push("Corsair Fan Header".into());
    }
    ControllerDescription {
        name: model.name.into(),
        vendor: "Corsair".into(),
        description: "Corsair Hydro Platinum Series Device".into(),
        device_type: DeviceType::Cooler,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: zones,
        led_names: (0..CPU_BLOCK_LED_COUNT)
            .map(|i| format!("CPU Block, LED {i}"))
            .chain((0..fan_led_count).map(|i| format!("Corsair Fan Header, LED {i}")))
            .collect(),
        capabilities: ControllerCapabilities::PER_LED_COLOR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::convert::Infallible;
    use std::sync::Arc;
    #[derive(Default)]
    struct Writer(Vec<[u8; REPORT_LEN]>);
    impl OutputWriter<REPORT_LEN> for Writer {
        type Error = Infallible;
        fn write_output(&mut self, r: &OutputReport<REPORT_LEN>) -> Result<usize, Self::Error> {
            self.0.push(*r.as_bytes());
            Ok(REPORT_LEN)
        }
    }
    struct Io {
        writes: Vec<[u8; REPORT_LEN]>,
        response: [u8; REPORT_LEN],
    }
    impl Default for Io {
        fn default() -> Self {
            Self {
                writes: Vec::new(),
                response: [0; REPORT_LEN],
            }
        }
    }
    impl OutputWriter<REPORT_LEN> for Io {
        type Error = Infallible;
        fn write_output(&mut self, r: &OutputReport<REPORT_LEN>) -> Result<usize, Self::Error> {
            self.writes.push(*r.as_bytes());
            Ok(REPORT_LEN)
        }
    }
    impl InputReader<REPORT_LEN> for Io {
        type Error = Infallible;
        fn read_input(&mut self, r: &mut [u8; REPORT_LEN]) -> Result<usize, Self::Error> {
            *r = self.response;
            Ok(REPORT_LEN)
        }
    }
    fn ep(pid: u16) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"c"[..]),
            VENDOR_ID,
            pid,
            9,
            1,
            1,
            None,
            None,
            None,
        )
    }
    #[test]
    fn all_thirteen_detector_ids_match() {
        assert_eq!(PRODUCTS.len(), 13);
        for &(pid, name, fan) in PRODUCTS {
            let m = match_model(&ep(pid)).unwrap();
            assert_eq!((m.name, m.has_rgb_fan), (name, fan));
        }
        assert!(match_model(&ep(0xFFFF)).is_none());
    }
    #[test]
    fn sequence_wraps_one_through_thirty_one() {
        let mut s = State::default();
        assert_eq!(s.next(), 8);
        for _ in 1..31 {
            s.next();
        }
        assert_eq!(s.next(), 8);
    }
    #[test]
    fn crc_matches_known_polynomial_vector() {
        assert_eq!(crc8(&[0x0C]), 0x24);
        assert_eq!(crc8(&[1, 2, 3]), 0x48);
    }
    #[test]
    fn color_packet_is_bgr_and_crc() {
        let mut s = State::default();
        let p = build_colors(&mut s, &[Rgb8::new(1, 2, 3)], 4);
        assert_eq!(&p[..7], &[0, 0x3F, 0x0C, 3, 2, 1, 0]);
        assert_eq!(p[64], crc8(&p[2..64]));
    }
    #[test]
    fn initialization_is_three_magic_exchanges_and_firmware_parse() {
        let mut io = Io::default();
        io.response[2] = 0x23;
        io.response[3] = 7;
        let mut s = State::default();
        assert_eq!(initialize(&mut io, &mut s).unwrap(), "2.3.7");
        assert_eq!(io.writes.len(), 3);
        assert_eq!(
            [
                io.writes[0][2] & 7,
                io.writes[1][2] & 7,
                io.writes[2][2] & 7
            ],
            [1, 2, 3]
        );
    }
    #[test]
    fn direct_chunking_and_bounds() {
        let mut w = Writer::default();
        let mut s = State::default();
        apply_colors(&mut w, &mut s, &[Rgb8::new(1, 2, 3); 48]).unwrap();
        assert_eq!(w.0.len(), 3);
        assert_eq!([w.0[0][2] & 7, w.0[1][2] & 7, w.0[2][2] & 7], [4, 5, 6]);
        assert_eq!(&w.0[0][3..6], &[3, 2, 1]);
        assert!(apply_colors(&mut w, &mut s, &[Rgb8::BLACK; 15]).is_err());
    }
    #[test]
    fn shutdown_order_is_two_three_four_one() {
        let mut io = Io::default();
        let mut s = State::default();
        shutdown(&mut io, &mut s).unwrap();
        assert_eq!(
            io.writes.iter().map(|r| r[2] & 7).collect::<Vec<_>>(),
            [2, 3, 4, 1]
        );
    }
    #[test]
    fn metadata_preserves_elite_no_fan_and_platinum_fan_topology() {
        let elite = match_model(&ep(0x0C35)).unwrap();
        let d = description(elite, 32);
        assert_eq!(d.zone_names, ["CPU Block"]);
        assert_eq!(d.led_names.len(), 16);
        let plat = match_model(&ep(0x0C18)).unwrap();
        let d = description(plat, 32);
        assert_eq!(d.zone_names.len(), 2);
        assert_eq!(d.led_names.len(), 48);
    }
}
