//! HP Omen 4-zone laptop keyboard (native `HPOmenLaptopController`).
//!
//! Lighting uses the Windows `WMI` method `hpqBIOSInt128` on `hpqBIntM` in
//! `ROOT\WMI`. Every call carries the sign `SECU`. The detector registers only
//! when lighting bit 0 is set and the keyboard type byte plus one is
//! without-numpad (`3`). Colors are written in reverse zone order at offset
//! 25. This crate does not open `WMI`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

pub const SIGN: [u8; 4] = [83, 69, 67, 85];
pub const COMMAND_LIGHTING: i32 = 131_081;
pub const COMMAND_KEYBOARD: i32 = 131_080;
pub const TYPE_SUPPORTED: i32 = 1;
pub const TYPE_READ_COLORS: i32 = 2;
pub const TYPE_WRITE_COLORS: i32 = 3;
pub const TYPE_KEYBOARD: i32 = 43;
pub const TYPE_MODE: i32 = 5;

pub const COLOR_OFFSET: usize = 25;
pub const ZONE_COUNT: usize = 4;
pub const COLOR_BYTES: usize = ZONE_COUNT * 3;
pub const MIN_COLOR_BUFFER: usize = COLOR_OFFSET + COLOR_BYTES;

pub const TYPE_INVALID: u16 = 0;
pub const TYPE_NORMAL: u16 = 1;
pub const TYPE_WITH_NUMPAD: u16 = 2;
pub const TYPE_WITHOUT_NUMPAD: u16 = 3;
pub const TYPE_RGB: u16 = 4;

pub const MODE_OFF: u8 = 0;
pub const MODE_DIRECT: u8 = 1;
pub const OFF_PAYLOAD: [u8; 4] = [100, 0, 0, 0];
pub const DIRECT_PAYLOAD: [u8; 4] = [228, 0, 0, 0];

/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR` (`1 << 5`).
pub const MODE_FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;

pub const NAME: &str = "Omen 4-Zone Laptop Keyboard";
pub const VENDOR: &str = "HP";
pub const DESCRIPTION: &str = "WMI Device";
pub const LOCATION: &str = "ROOT\\\\WMI:hpqBIntM";
pub const INSTANCE: &str = "hpqBIntM.InstanceName='ACPI\\PNP0C14\\0_0'";
pub const ZONE_NAME: &str = "Keyboard";
pub const LED_NAMES: [&str; 4] = [
    "Keyboard WASD",
    "Keyboard Left",
    "Keyboard Middle",
    "Keyboard Right",
];
pub const LEDS_MIN: usize = 0;
pub const LEDS_MAX: usize = 4;
pub const ACTIVE_MODE: usize = 0;
pub const ZONE_TYPE_LINEAR: u32 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WmiRequest {
    pub sign: [u8; 4],
    pub command: i32,
    pub command_type: i32,
    pub data: Vec<u8>,
}

impl WmiRequest {
    fn new(command: i32, command_type: i32, data: Vec<u8>) -> Self {
        Self {
            sign: SIGN,
            command,
            command_type,
            data,
        }
    }
}

#[must_use]
pub fn support_request() -> WmiRequest {
    WmiRequest::new(COMMAND_LIGHTING, TYPE_SUPPORTED, Vec::new())
}

#[must_use]
pub fn keyboard_request() -> WmiRequest {
    WmiRequest::new(COMMAND_KEYBOARD, TYPE_KEYBOARD, Vec::new())
}

#[must_use]
pub fn color_query_request() -> WmiRequest {
    WmiRequest::new(COMMAND_LIGHTING, TYPE_READ_COLORS, Vec::new())
}

#[must_use]
pub fn color_write_request(data: Vec<u8>) -> WmiRequest {
    WmiRequest::new(COMMAND_LIGHTING, TYPE_WRITE_COLORS, data)
}

#[must_use]
pub fn mode_request(mode: u8) -> Option<WmiRequest> {
    let data = match mode {
        MODE_OFF => OFF_PAYLOAD.to_vec(),
        MODE_DIRECT => DIRECT_PAYLOAD.to_vec(),
        _ => return None,
    };
    Some(WmiRequest::new(COMMAND_LIGHTING, TYPE_MODE, data))
}

#[must_use]
pub fn lighting_supported(reply: &[u8]) -> bool {
    reply.first().is_some_and(|byte| byte & 1 == 1)
}

/// Native `getKeyboardType` returns `returnData[0] + 1` as an int.
#[must_use]
pub fn keyboard_type_value(byte: u8) -> u16 {
    u16::from(byte) + 1
}

#[must_use]
pub fn keyboard_type(reply: &[u8]) -> Option<u16> {
    reply.first().copied().map(keyboard_type_value)
}

pub trait OmenWmi {
    type Error;

    /// # Errors
    ///
    /// Returns the transport error when the `WMI` call fails. Native `execute`
    /// then returns `1` and the caller skips the reply.
    fn execute(&mut self, request: &WmiRequest) -> Result<Vec<u8>, Self::Error>;
}

/// Detector body. A failed or unsupported lighting query does not ask for the
/// keyboard type. Only without-numpad (`3`) is registered.
pub fn detect<B: OmenWmi>(bus: &mut B) -> bool {
    let supported = match bus.execute(&support_request()) {
        Ok(reply) => lighting_supported(&reply),
        Err(_) => return false,
    };
    if !supported {
        return false;
    }
    match bus.execute(&keyboard_request()) {
        Ok(reply) => keyboard_type(&reply) == Some(TYPE_WITHOUT_NUMPAD),
        Err(_) => false,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    ColorCount(usize),
    ShortBuffer(usize),
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "HP Omen laptop requires {ZONE_COUNT} colors, got {count}"
                )
            }
            Self::ShortBuffer(len) => {
                write!(
                    formatter,
                    "HP Omen color buffer is {len} bytes, needs {MIN_COLOR_BUFFER}"
                )
            }
        }
    }
}

impl std::error::Error for PrepareError {}

/// Twelve color bytes in native order: zone 3, zone 2, zone 1, then zone 0.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` does not hold four colors.
pub fn color_triples(colors: &[Rgb8]) -> Result<[[u8; 3]; 4], PrepareError> {
    let [zone0, zone1, zone2, zone3] = colors else {
        return Err(PrepareError::ColorCount(colors.len()));
    };
    Ok([
        [zone3.r, zone3.g, zone3.b],
        [zone2.r, zone2.g, zone2.b],
        [zone1.r, zone1.g, zone1.b],
        [zone0.r, zone0.g, zone0.b],
    ])
}

/// # Errors
///
/// Returns [`PrepareError::ColorCount`] or [`PrepareError::ShortBuffer`] before
/// the buffer is changed.
pub fn paint_colors(buffer: &mut [u8], colors: &[Rgb8]) -> Result<(), PrepareError> {
    if buffer.len() < MIN_COLOR_BUFFER {
        return Err(PrepareError::ShortBuffer(buffer.len()));
    }
    let triples = color_triples(colors)?;
    for (index, triple) in triples.iter().enumerate() {
        let at = COLOR_OFFSET + index * 3;
        buffer[at] = triple[0];
        buffer[at + 1] = triple[1];
        buffer[at + 2] = triple[2];
    }
    Ok(())
}

#[derive(Debug)]
pub enum Error<E> {
    Prepare(PrepareError),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prepare(error) => write!(formatter, "{error}"),
            Self::Bus(error) => write!(formatter, "HP Omen WMI call failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

/// `setColors`. A short color list does not query. A failed or short query
/// does not write.
///
/// # Errors
///
/// Returns [`PrepareError`] before the write, or the bus error from the query
/// or the write.
pub fn apply_colors<B: OmenWmi>(bus: &mut B, colors: &[Rgb8]) -> Result<(), Error<B::Error>> {
    let triples = color_triples(colors).map_err(Error::Prepare)?;
    let mut buffer = bus.execute(&color_query_request()).map_err(Error::Bus)?;
    if buffer.len() < MIN_COLOR_BUFFER {
        return Err(Error::Prepare(PrepareError::ShortBuffer(buffer.len())));
    }
    for (index, triple) in triples.iter().enumerate() {
        let at = COLOR_OFFSET + index * 3;
        buffer[at] = triple[0];
        buffer[at + 1] = triple[1];
        buffer[at + 2] = triple[2];
    }
    bus.execute(&color_write_request(buffer))
        .map(|_| ())
        .map_err(Error::Bus)
}

/// `changeMode`. Values other than Off and Direct send nothing.
///
/// # Errors
///
/// Returns the bus error when the mode call fails.
pub fn apply_mode<B: OmenWmi>(bus: &mut B, mode: u8) -> Result<bool, B::Error> {
    let Some(request) = mode_request(mode) else {
        return Ok(false);
    };
    bus.execute(&request).map(|_| true)
}

#[cfg(test)]
mod tests {
    use super::{
        ACTIVE_MODE, COLOR_OFFSET, COMMAND_KEYBOARD, COMMAND_LIGHTING, DESCRIPTION, DIRECT_PAYLOAD,
        Error, LED_NAMES, LEDS_MAX, LEDS_MIN, LOCATION, MIN_COLOR_BUFFER, MODE_DIRECT,
        MODE_FLAG_HAS_PER_LED_COLOR, MODE_OFF, NAME, OFF_PAYLOAD, OmenWmi, PrepareError, SIGN,
        TYPE_KEYBOARD, TYPE_MODE, TYPE_READ_COLORS, TYPE_WITHOUT_NUMPAD, TYPE_WRITE_COLORS, VENDOR,
        WmiRequest, ZONE_NAME, ZONE_TYPE_LINEAR, apply_colors, apply_mode, color_triples, detect,
        keyboard_type_value, lighting_supported, mode_request, paint_colors,
    };
    use openrustygb_domain::Rgb8;

    struct Fake {
        replies: Vec<Result<Vec<u8>, &'static str>>,
        calls: Vec<WmiRequest>,
    }

    impl Fake {
        fn new(replies: Vec<Result<Vec<u8>, &'static str>>) -> Self {
            Self {
                replies,
                calls: Vec::new(),
            }
        }
    }

    impl OmenWmi for Fake {
        type Error = &'static str;

        fn execute(&mut self, request: &WmiRequest) -> Result<Vec<u8>, Self::Error> {
            self.calls.push(request.clone());
            self.replies.pop().unwrap_or(Err("short"))
        }
    }

    fn colors() -> [Rgb8; 4] {
        [
            Rgb8::new(0x11, 0x22, 0x33),
            Rgb8::new(0x44, 0x55, 0x66),
            Rgb8::new(0x77, 0x88, 0x99),
            Rgb8::new(0xAA, 0xBB, 0xCC),
        ]
    }

    #[test]
    fn colors_are_reversed_and_a_short_query_does_not_write() {
        let zones = colors();
        assert_eq!(
            color_triples(&zones).unwrap(),
            [
                [0xAA, 0xBB, 0xCC],
                [0x77, 0x88, 0x99],
                [0x44, 0x55, 0x66],
                [0x11, 0x22, 0x33],
            ]
        );
        assert!(matches!(
            color_triples(&zones[..3]).unwrap_err(),
            PrepareError::ColorCount(3)
        ));

        let mut buffer = vec![0x5A; MIN_COLOR_BUFFER];
        buffer[0] = 0x10;
        buffer[24] = 0x21;
        buffer[MIN_COLOR_BUFFER - 1] = 0x32;
        paint_colors(&mut buffer, &zones).unwrap();
        assert_eq!(buffer[0], 0x10);
        assert_eq!(buffer[24], 0x21);
        assert_eq!(
            &buffer[COLOR_OFFSET..COLOR_OFFSET + 12],
            &[
                0xAA, 0xBB, 0xCC, 0x77, 0x88, 0x99, 0x44, 0x55, 0x66, 0x11, 0x22, 0x33,
            ]
        );
        assert!(matches!(
            paint_colors(&mut [0; 36], &zones).unwrap_err(),
            PrepareError::ShortBuffer(36)
        ));

        let mut empty = Fake::new(vec![]);
        assert!(matches!(
            apply_colors(&mut empty, &zones[..1]).unwrap_err(),
            Error::Prepare(PrepareError::ColorCount(1))
        ));
        assert!(empty.calls.is_empty());

        let mut failed = Fake::new(vec![Err("nack")]);
        assert!(matches!(
            apply_colors(&mut failed, &zones).unwrap_err(),
            Error::Bus("nack")
        ));
        assert_eq!(failed.calls.len(), 1);
        assert_eq!(failed.calls[0].command_type, TYPE_READ_COLORS);

        let mut short = Fake::new(vec![Ok(vec![0; 36])]);
        assert!(matches!(
            apply_colors(&mut short, &zones).unwrap_err(),
            Error::Prepare(PrepareError::ShortBuffer(36))
        ));
        assert_eq!(short.calls.len(), 1);

        let mut query = vec![0x7E; MIN_COLOR_BUFFER];
        let mut bus = Fake::new(vec![Ok(Vec::new()), Ok(query.clone())]);
        apply_colors(&mut bus, &zones).unwrap();
        assert_eq!(bus.calls.len(), 2);
        assert_eq!(bus.calls[0].sign, SIGN);
        assert_eq!(bus.calls[0].command, COMMAND_LIGHTING);
        assert_eq!(bus.calls[0].command_type, TYPE_READ_COLORS);
        assert!(bus.calls[0].data.is_empty());
        assert_eq!(bus.calls[1].command_type, TYPE_WRITE_COLORS);
        paint_colors(&mut query, &zones).unwrap();
        assert_eq!(bus.calls[1].data, query);
    }

    #[test]
    fn detector_registers_only_the_without_numpad_keyboard() {
        assert!(lighting_supported(&[0x01]));
        assert!(lighting_supported(&[0x03]));
        assert!(!lighting_supported(&[0x02]));
        assert!(!lighting_supported(&[]));
        assert_eq!(keyboard_type_value(2), TYPE_WITHOUT_NUMPAD);
        assert_eq!(keyboard_type_value(0), 1);
        assert_eq!(keyboard_type_value(1), 2);
        assert_eq!(keyboard_type_value(3), 4);
        assert_eq!(keyboard_type_value(255), 256);

        let mut unsupported = Fake::new(vec![Ok(vec![0x00])]);
        assert!(!detect(&mut unsupported));
        assert_eq!(unsupported.calls.len(), 1);
        assert_eq!(unsupported.calls[0].command_type, 1);

        let mut wrong = Fake::new(vec![Ok(vec![1]), Ok(vec![0x01])]);
        assert!(!detect(&mut wrong));
        assert_eq!(wrong.calls[1].command, COMMAND_KEYBOARD);
        assert_eq!(wrong.calls[1].command_type, TYPE_KEYBOARD);

        let mut registered = Fake::new(vec![Ok(vec![2]), Ok(vec![0x01])]);
        assert!(detect(&mut registered));
        assert_eq!(registered.calls.len(), 2);

        let mut dead = Fake::new(vec![Err("nack")]);
        assert!(!detect(&mut dead));
        assert_eq!(dead.calls.len(), 1);

        let mut type_failed = Fake::new(vec![Err("nack"), Ok(vec![0x01])]);
        assert!(!detect(&mut type_failed));
        assert_eq!(type_failed.calls.len(), 2);

        assert_eq!(NAME, "Omen 4-Zone Laptop Keyboard");
        assert_eq!(VENDOR, "HP");
        assert_eq!(DESCRIPTION, "WMI Device");
        assert_eq!(LOCATION, "ROOT\\\\WMI:hpqBIntM");
        assert_eq!(ZONE_NAME, "Keyboard");
        assert_eq!(LED_NAMES[0], "Keyboard WASD");
        assert_eq!(LEDS_MIN, 0);
        assert_eq!(LEDS_MAX, 4);
        assert_eq!(ZONE_TYPE_LINEAR, 1);
        assert_eq!(ACTIVE_MODE, 0);
        assert_eq!(MODE_FLAG_HAS_PER_LED_COLOR, 1 << 5);
    }

    #[test]
    fn mode_payloads_are_four_bytes_and_unknown_modes_send_nothing() {
        let off = mode_request(MODE_OFF).unwrap();
        assert_eq!(off.command, COMMAND_LIGHTING);
        assert_eq!(off.command_type, TYPE_MODE);
        assert_eq!(off.data, OFF_PAYLOAD);
        assert_eq!(off.sign, SIGN);
        let direct = mode_request(MODE_DIRECT).unwrap();
        assert_eq!(direct.data, DIRECT_PAYLOAD);
        assert!(mode_request(2).is_none());

        let mut bus = Fake::new(vec![Ok(Vec::new())]);
        assert!(apply_mode(&mut bus, MODE_OFF).unwrap());
        assert_eq!(bus.calls[0].data, OFF_PAYLOAD);

        let mut skipped = Fake::new(vec![]);
        assert!(!apply_mode(&mut skipped, 9).unwrap());
        assert!(skipped.calls.is_empty());

        let mut failed = Fake::new(vec![Err("nack")]);
        assert_eq!(apply_mode(&mut failed, MODE_DIRECT).unwrap_err(), "nack");
        assert_eq!(failed.calls[0].data, DIRECT_PAYLOAD);
    }
}
