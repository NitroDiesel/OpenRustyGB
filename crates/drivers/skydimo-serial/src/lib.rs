#![forbid(unsafe_code)]

use std::fmt::{self, Write as _};

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::SerialIo;

pub const USB_VENDOR_ID: u16 = 0x1A86;
pub const USB_PRODUCT_ID: u16 = 0x7523;
pub const BAUD_RATE: u32 = 115_200;
pub const QUERY: &[u8; 6] = b"Moni-A";
pub const QUERY_ATTEMPTS: usize = 10;
pub const READ_BUFFER_SIZE: usize = 64;
pub const MAX_RESPONSE_SIZE: usize = 63;
pub const DEFAULT_MAX_LED_COUNT: usize = 150;
pub const MATRIX_NA: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Layout {
    None,
    Strip,
    Perimeter3,
    Perimeter4,
    Sides2,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ModelEntry {
    id: &'static str,
    layout: Layout,
    zones: [usize; 4],
    total: usize,
    max: usize,
}

const MODELS: [ModelEntry; 42] = [
    m("SK0121", Layout::Perimeter3, [13, 25, 13, 0], 51, 0),
    m("SK0124", Layout::Perimeter3, [14, 26, 14, 0], 54, 0),
    m("SK0127", Layout::Perimeter3, [17, 31, 17, 0], 65, 0),
    m("SK0132", Layout::Perimeter3, [20, 37, 20, 0], 77, 0),
    m("SK0134", Layout::Perimeter3, [15, 41, 15, 0], 71, 0),
    m("SK0149", Layout::Perimeter3, [19, 69, 19, 0], 107, 0),
    m("SK0201", Layout::Sides2, [20, 20, 0, 0], 40, 0),
    m("SK0202", Layout::Sides2, [30, 30, 0, 0], 60, 0),
    m("SK0204", Layout::Sides2, [25, 25, 0, 0], 50, 0),
    m("SK0402", Layout::Strip, [72, 0, 0, 0], 72, 0),
    m("SK0403", Layout::Strip, [96, 0, 0, 0], 96, 0),
    m("SK0404", Layout::Strip, [144, 0, 0, 0], 144, 0),
    m("SK0410", Layout::None, [0, 0, 0, 0], 0, 300),
    m("SK0801", Layout::Strip, [2, 0, 0, 0], 2, 0),
    m("SK0802", Layout::Strip, [18, 0, 0, 0], 18, 0),
    m("SK0803", Layout::Strip, [10, 0, 0, 0], 10, 0),
    m("SK0901", Layout::Strip, [14, 0, 0, 0], 14, 0),
    m("SK0E01", Layout::Strip, [16, 0, 0, 0], 16, 0),
    m("SK0F01", Layout::Sides2, [29, 29, 0, 0], 58, 0),
    m("SK0F02", Layout::Sides2, [25, 25, 0, 0], 50, 0),
    m("SK0H01", Layout::Strip, [2, 0, 0, 0], 2, 0),
    m("SK0H02", Layout::Strip, [4, 0, 0, 0], 4, 0),
    m("SK0K01", Layout::Strip, [120, 0, 0, 0], 120, 0),
    m("SK0K02", Layout::Strip, [15, 0, 0, 0], 15, 0),
    m("SK0L21", Layout::Perimeter4, [13, 25, 13, 25], 76, 0),
    m("SK0L24", Layout::Perimeter4, [14, 26, 14, 26], 80, 0),
    m("SK0L27", Layout::Perimeter4, [17, 31, 17, 31], 96, 0),
    m("SK0L32", Layout::Perimeter4, [20, 37, 20, 37], 114, 0),
    m("SK0L34", Layout::Perimeter4, [15, 41, 15, 41], 112, 0),
    m("SK0M01", Layout::Strip, [24, 0, 0, 0], 24, 0),
    m("SK0N01", Layout::Strip, [256, 0, 0, 0], 256, 0),
    m("SK0N02", Layout::Strip, [1024, 0, 0, 0], 1024, 0),
    m("SK0N03", Layout::Strip, [253, 0, 0, 0], 253, 0),
    m("SK0S01", Layout::Strip, [32, 0, 0, 0], 32, 0),
    m("SKA124", Layout::Perimeter3, [18, 34, 18, 0], 70, 0),
    m("SKA127", Layout::Perimeter3, [20, 41, 20, 0], 81, 0),
    m("SKA132", Layout::Perimeter3, [25, 45, 25, 0], 95, 0),
    m("SKA134", Layout::Perimeter3, [21, 51, 21, 0], 93, 0),
    m("SKB124", Layout::Perimeter4, [18, 34, 18, 34], 104, 0),
    m("SKB127", Layout::Perimeter4, [20, 41, 20, 41], 122, 0),
    m("SKB132", Layout::Perimeter4, [25, 44, 25, 44], 138, 0),
    m("SKB134", Layout::Perimeter4, [21, 50, 21, 50], 142, 0),
];

const fn m(
    id: &'static str,
    layout: Layout,
    zones: [usize; 4],
    total: usize,
    max: usize,
) -> ModelEntry {
    ModelEntry {
        id,
        layout,
        zones,
        total,
        max,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Identity {
    pub model_id: String,
    pub serial_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Model {
    pub identity: Identity,
    pub resizable: bool,
    pub led_count: usize,
    pub min_led_count: usize,
    pub max_led_count: usize,
    pub matrix_width: usize,
    pub matrix_height: usize,
    pub matrix_map: Vec<u32>,
}

#[derive(Debug, Eq, PartialEq)]
pub enum IdentifyError<E> {
    Transport(E),
    ShortWrite { actual: usize },
    InvalidResponse,
}
impl<E: fmt::Display> fmt::Display for IdentifyError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(e) => write!(f, "Skydimo serial transport failed: {e}"),
            Self::ShortWrite { actual } => write!(
                f,
                "Skydimo query short write: expected 6 bytes, wrote {actual}"
            ),
            Self::InvalidResponse => f.write_str("invalid Skydimo identification response"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for IdentifyError<E> {}

/// Performs the native `Moni-A` identification exchange.
///
/// # Errors
/// Returns transport, short-write, or malformed-response failures.
pub fn identify<T: SerialIo>(io: &mut T) -> Result<Identity, IdentifyError<T::Error>> {
    io.clear_serial_input().map_err(IdentifyError::Transport)?;
    let written = io.write_serial(QUERY).map_err(IdentifyError::Transport)?;
    if written != QUERY.len() {
        return Err(IdentifyError::ShortWrite { actual: written });
    }
    let mut response = Vec::new();
    for _ in 0..QUERY_ATTEMPTS {
        let mut buf = [0u8; READ_BUFFER_SIZE];
        let n = io.read_serial(&mut buf).map_err(IdentifyError::Transport)?;
        response.extend_from_slice(&buf[..n]);
        if response.len() >= MAX_RESPONSE_SIZE {
            break;
        }
        if let Some(&last) = response.last() {
            let prev = response
                .get(response.len().saturating_sub(2))
                .copied()
                .unwrap_or(0);
            if last == b'\r' || last == b'\n' || prev == b'\r' {
                break;
            }
        }
    }
    while matches!(response.last(), Some(b'\r' | b'\n')) {
        response.pop();
    }
    parse_identity(&response).ok_or(IdentifyError::InvalidResponse)
}

#[must_use]
pub fn parse_identity(response: &[u8]) -> Option<Identity> {
    let response = response
        .strip_suffix(b"\r\n")
        .or_else(|| response.strip_suffix(b"\r"))
        .or_else(|| response.strip_suffix(b"\n"))
        .unwrap_or(response);
    if response.len() < 6
        || !response[0].eq_ignore_ascii_case(&b'S')
        || !response[1].eq_ignore_ascii_case(&b'K')
    {
        return None;
    }
    let comma = response
        .iter()
        .position(|b| *b == b',')
        .unwrap_or(response.len());
    if comma < 6 {
        return None;
    }
    let model_id =
        String::from_utf8(response[..6].iter().map(u8::to_ascii_uppercase).collect()).ok()?;
    let serial_id = if comma + 1 < response.len() {
        response[comma + 1..]
            .iter()
            .fold(String::new(), |mut out, byte| {
                write!(&mut out, "{byte:02X}").expect("writing into String cannot fail");
                out
            })
    } else {
        "000000".into()
    };
    Some(Identity {
        model_id,
        serial_id,
    })
}

#[must_use]
pub fn model(identity: Identity) -> Model {
    let entry = MODELS.iter().find(|e| e.id == identity.model_id);
    let mut out = Model {
        identity,
        resizable: true,
        led_count: 0,
        min_led_count: 0,
        max_led_count: entry
            .and_then(|e| (e.max != 0).then_some(e.max))
            .unwrap_or(DEFAULT_MAX_LED_COUNT),
        matrix_width: 0,
        matrix_height: 0,
        matrix_map: Vec::new(),
    };
    let Some(entry) = entry else { return out };
    if entry.layout == Layout::None {
        return out;
    }
    out.resizable = false;
    out.led_count = entry.total;
    out.min_led_count = entry.total;
    out.max_led_count = entry.total;
    if entry.layout == Layout::Strip {
        return out;
    }
    let [z1, z2, z3, z4] = entry.zones;
    match entry.layout {
        Layout::Perimeter4 => {
            out.matrix_height = z1.max(z3) + 2;
            out.matrix_width = z2.max(z4) + 2;
        }
        Layout::Perimeter3 => {
            out.matrix_height = z1.max(z3) + 1;
            out.matrix_width = z2 + 2;
        }
        Layout::Sides2 => {
            out.matrix_height = z1.max(z2) + 2;
            out.matrix_width = 3usize.max((16 * out.matrix_height + 4) / 9);
        }
        _ => {}
    }
    out.matrix_map = vec![MATRIX_NA; out.matrix_width * out.matrix_height];
    let mut i = 0u32;
    let mut set = |y: usize, x: usize| {
        if y < out.matrix_height && x < out.matrix_width {
            out.matrix_map[y * out.matrix_width + x] = i;
            i += 1;
        }
    };
    if entry.layout == Layout::Sides2 {
        for y in (1..out.matrix_height - 1).rev().take(z1) {
            set(y, 0);
        }
    } else {
        let start = if entry.layout == Layout::Perimeter3 {
            out.matrix_height - 1
        } else {
            out.matrix_height - 2
        };
        for y in (1..=start).rev().take(z1) {
            set(y, out.matrix_width - 1);
        }
    }
    if matches!(entry.layout, Layout::Perimeter3 | Layout::Perimeter4) {
        for x in (1..out.matrix_width - 1).rev().take(z2) {
            set(0, x);
        }
    } else {
        for y in (1..out.matrix_height - 1).take(z2) {
            set(y, out.matrix_width - 1);
        }
    }
    let end = if entry.layout == Layout::Perimeter3 {
        out.matrix_height - 1
    } else {
        out.matrix_height - 2
    };
    for y in (1..=end).take(z3) {
        set(y, 0);
    }
    if entry.layout == Layout::Perimeter4 {
        for x in (1..out.matrix_width - 1).take(z4) {
            set(out.matrix_height - 1, x);
        }
    }
    out
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvalidColorCount {
    pub expected: usize,
    pub actual: usize,
}
impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Skydimo frame requires {} colors, got {}",
            self.expected, self.actual
        )
    }
}
impl std::error::Error for InvalidColorCount {}

/// Serializes the native `Ada\0` RGB frame.
///
/// # Errors
/// Returns an error when fewer colors than `count` are supplied or the count
/// cannot be represented by the protocol's 16-bit field.
pub fn frame(colors: &[Rgb8], count: usize) -> Result<Vec<u8>, InvalidColorCount> {
    if colors.len() < count {
        return Err(InvalidColorCount {
            expected: count,
            actual: colors.len(),
        });
    }
    let count_u16 = u16::try_from(count).map_err(|_| InvalidColorCount {
        expected: usize::from(u16::MAX),
        actual: count,
    })?;
    let mut p = Vec::with_capacity(6 + count * 3);
    p.extend_from_slice(b"Ada\0");
    p.extend_from_slice(&count_u16.to_be_bytes());
    for c in &colors[..count] {
        p.extend_from_slice(&[c.r, c.g, c.b]);
    }
    Ok(p)
}

/// Builds the native controller-shutdown blackout frame.
///
/// # Errors
/// Returns an error if the LED count cannot be represented by the wire format.
pub fn blackout_frame(count: usize) -> Result<Vec<u8>, InvalidColorCount> {
    frame(&vec![Rgb8::BLACK; count], count)
}
/// Writes one full frame, retrying partial writes exactly as the native loop.
///
/// # Errors
/// Returns serialization, transport, or zero-progress write failures.
pub fn apply_frame<T: SerialIo>(
    io: &mut T,
    colors: &[Rgb8],
    count: usize,
) -> Result<(), IdentifyError<T::Error>> {
    let p = frame(colors, count).map_err(|_| IdentifyError::InvalidResponse)?;
    let mut off = 0;
    while off < p.len() {
        let n = io
            .write_serial(&p[off..])
            .map_err(IdentifyError::Transport)?;
        if n == 0 {
            return Err(IdentifyError::ShortWrite { actual: off });
        }
        off += n;
    }
    Ok(())
}

#[must_use]
pub fn location(port: &str) -> String {
    format!("Serial: {port}")
}
#[must_use]
pub fn description(model: &Model) -> ControllerDescription {
    ControllerDescription {
        name: format!("Skydimo {}", model.identity.model_id),
        vendor: "Skydimo".into(),
        description: "Skydimo Serial Device".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["Output 1".into()],
        led_names: (1..=model.led_count)
            .map(|i| format!("Output 1, LED {i}"))
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    #[derive(Default)]
    struct Fake {
        reads: Vec<Vec<u8>>,
        writes: Vec<Vec<u8>>,
        short: bool,
    }
    impl SerialIo for Fake {
        type Error = io::Error;
        fn write_serial(&mut self, b: &[u8]) -> Result<usize, Self::Error> {
            self.writes.push(b.to_vec());
            Ok(if self.short {
                b.len().saturating_sub(1)
            } else {
                b.len()
            })
        }
        fn read_serial(&mut self, b: &mut [u8]) -> Result<usize, Self::Error> {
            if self.reads.is_empty() {
                return Ok(0);
            }
            let v = self.reads.remove(0);
            b[..v.len()].copy_from_slice(&v);
            Ok(v.len())
        }
        fn clear_serial_input(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
        fn set_serial_dtr(&mut self, _: bool) -> Result<(), Self::Error> {
            Ok(())
        }
        fn set_serial_rts(&mut self, _: bool) -> Result<(), Self::Error> {
            Ok(())
        }
        fn send_serial_break(&mut self) -> Result<(), Self::Error> {
            Ok(())
        }
    }
    #[test]
    fn detector_and_query_constants() {
        assert_eq!(
            (USB_VENDOR_ID, USB_PRODUCT_ID, BAUD_RATE),
            (0x1A86, 0x7523, 115_200)
        );
        assert_eq!(QUERY, b"Moni-A");
    }
    #[test]
    fn identity_parsing_preserves_model_and_hex_serial() {
        let id = parse_identity(b"sk0121,\x01\xAB\r\n").unwrap();
        assert_eq!(id.model_id, "SK0121");
        assert_eq!(id.serial_id, "01AB");
        assert!(parse_identity(b"XX0121").is_none());
    }
    #[test]
    fn identify_matches_native_query_flow() {
        let mut f = Fake {
            reads: vec![b"SK0402,abc\r".to_vec()],
            ..Default::default()
        };
        let id = identify(&mut f).unwrap();
        assert_eq!(id.model_id, "SK0402");
        assert_eq!(f.writes, [b"Moni-A".to_vec()]);
    }
    #[test]
    fn model_table_and_matrix_match_native() {
        let p = model(Identity {
            model_id: "SK0121".into(),
            serial_id: "00".into(),
        });
        assert_eq!((p.led_count, p.matrix_width, p.matrix_height), (51, 27, 14));
        assert_eq!(p.matrix_map.iter().filter(|v| **v != MATRIX_NA).count(), 51);
        let r = model(Identity {
            model_id: "SK0410".into(),
            serial_id: "00".into(),
        });
        assert!(r.resizable);
        assert_eq!(r.max_led_count, 300);
    }
    #[test]
    fn frame_is_byte_exact() {
        let p = frame(&[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)], 2).unwrap();
        assert_eq!(p, b"Ada\0\0\x02\x01\x02\x03\x04\x05\x06");
    }
    #[test]
    fn frame_rejects_short_color_input() {
        assert_eq!(
            frame(&[Rgb8::BLACK], 2).unwrap_err(),
            InvalidColorCount {
                expected: 2,
                actual: 1
            }
        );
    }
    #[test]
    fn shutdown_blackout_preserves_native_lifecycle_frame() {
        assert_eq!(blackout_frame(2).unwrap(), b"Ada\0\0\x02\0\0\0\0\0\0");
    }
    #[test]
    fn model_description_preserves_names() {
        let p = model(Identity {
            model_id: "SK0801".into(),
            serial_id: "AABB".into(),
        });
        let d = description(&p);
        assert_eq!(d.name, "Skydimo SK0801");
        assert_eq!(d.vendor, "Skydimo");
        assert_eq!(d.led_names, ["Output 1, LED 1", "Output 1, LED 2"]);
        assert_eq!(location("COM8"), "Serial: COM8");
    }
}
