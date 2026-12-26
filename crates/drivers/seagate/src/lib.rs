//! Seagate `FireCuda` HDD lighting (native `SeagateController`).
//!
//! A drive matches when the SCSI vendor begins with `Seagate` and the product
//! begins with `FireCuda HDD`. Each of six LEDs is one vendor command: CDB
//! `D2` plus `SetLed`, then the mode payload. Spectrum ignores the save flag.
//! This crate does not open a SCSI device.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

pub const LED_COUNT: usize = 6;
pub const CDB_LEN: usize = 12;
pub const SENSE_LEN: usize = 32;
pub const VENDOR_PREFIX: &str = "Seagate";
pub const PRODUCT_PREFIX: &str = "FireCuda HDD";

pub const MODE_STATIC: u8 = 0x01;
pub const MODE_BLINK: u8 = 0x02;
pub const MODE_BREATHING: u8 = 0x03;
pub const MODE_SPECTRUM: u8 = 0x05;
pub const SAVE_MARK: u8 = 0x03;

pub const NAME: &str = "Seagate Device";
pub const VENDOR: &str = "Seagate";
pub const DESCRIPTION: &str = "Seagate Device";
pub const ZONE_NAME: &str = "LED Strip";
pub const LED_NAME: &str = "LED Strip LED";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Direct,
    Flashing,
    Breathing,
    Spectrum,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScsiCommand {
    pub cdb: [u8; CDB_LEN],
    pub payload: Vec<u8>,
    pub sense_len: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    ColorCount(usize),
    Mode,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "Seagate FireCuda requires {LED_COUNT} colors, got {count}"
                )
            }
            Self::Mode => {
                formatter.write_str("Seagate mode must be direct, flashing, breathing, or spectrum")
            }
        }
    }
}

impl std::error::Error for PrepareError {}

#[derive(Debug)]
pub enum Error<E> {
    Prepare(PrepareError),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Prepare(error) => write!(formatter, "{error}"),
            Self::Bus(error) => write!(formatter, "Seagate SCSI transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

pub trait ScsiOut {
    type Error;

    /// # Errors
    ///
    /// Returns the transport error when the SCSI write fails.
    fn write_command(
        &mut self,
        cdb: &[u8; CDB_LEN],
        payload: &[u8],
        sense_len: usize,
    ) -> Result<(), Self::Error>;
}

#[must_use]
pub fn matches_inquiry(vendor: &str, product: &str) -> bool {
    vendor.starts_with(VENDOR_PREFIX) && product.starts_with(PRODUCT_PREFIX)
}

#[must_use]
pub fn mode_from_name(name: &str) -> Option<Mode> {
    match name {
        "direct" => Some(Mode::Direct),
        "flashing" => Some(Mode::Flashing),
        "breathing" => Some(Mode::Breathing),
        "spectrum" => Some(Mode::Spectrum),
        _ => None,
    }
}

#[must_use]
pub fn location(path: &str) -> String {
    format!("SCSI: {path}")
}

#[must_use]
pub fn cdb(packet_len: u8) -> [u8; CDB_LEN] {
    [
        0xD2, b'S', b'e', b't', b'L', b'e', b'd', 0x00, 0x00, 0x30, packet_len, 0x00,
    ]
}

#[must_use]
pub fn static_packet(led: u8, color: Rgb8, save: bool) -> [u8; 0x0E] {
    [
        0x0E,
        0x00,
        0x01,
        0x09,
        0x01,
        0x06,
        led,
        MODE_STATIC,
        if save { SAVE_MARK } else { 0x00 },
        color.r,
        color.g,
        color.b,
        0xFF,
        0xFF,
    ]
}

#[must_use]
pub fn blink_packet(led: u8, color: Rgb8, save: bool) -> [u8; 0x10] {
    [
        0x10,
        0x00,
        0x01,
        0x09,
        0x01,
        0x06,
        led,
        MODE_BLINK,
        if save { SAVE_MARK } else { 0x00 },
        0x10,
        0x10,
        color.r,
        color.g,
        color.b,
        0xFF,
        0xFF,
    ]
}

#[must_use]
pub fn breathing_packet(led: u8, color: Rgb8, save: bool) -> [u8; 0x14] {
    [
        0x14,
        0x00,
        0x01,
        0x09,
        0x01,
        0x06,
        led,
        MODE_BREATHING,
        if save { SAVE_MARK } else { 0x00 },
        0x0F,
        0x0F,
        0x0F,
        0x0F,
        color.r,
        color.g,
        color.b,
        0xFF,
        0xFF,
        0xFF,
        0x00,
    ]
}

/// Spectrum always writes `02 B4`. The native save argument is unused.
#[must_use]
pub fn spectrum_packet(led: u8, _save: bool) -> [u8; 0x0A] {
    [
        0x0A,
        0x00,
        0x01,
        0x09,
        0x01,
        0x06,
        led,
        MODE_SPECTRUM,
        0x02,
        0xB4,
    ]
}

#[must_use]
pub fn command_from_payload(payload: &[u8]) -> ScsiCommand {
    let length = u8::try_from(payload.len()).unwrap_or(0);
    ScsiCommand {
        cdb: cdb(length),
        payload: payload.to_vec(),
        sense_len: SENSE_LEN,
    }
}

/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before any command when `colors` is
/// not six LEDs.
pub fn plan(mode: Mode, colors: &[Rgb8], save: bool) -> Result<Vec<ScsiCommand>, PrepareError> {
    if colors.len() != LED_COUNT {
        return Err(PrepareError::ColorCount(colors.len()));
    }
    let mut commands = Vec::with_capacity(LED_COUNT);
    for (led, color) in colors.iter().enumerate() {
        let led = u8::try_from(led).unwrap_or(0);
        let payload = match mode {
            Mode::Direct => static_packet(led, *color, save).to_vec(),
            Mode::Flashing => blink_packet(led, *color, save).to_vec(),
            Mode::Breathing => breathing_packet(led, *color, save).to_vec(),
            Mode::Spectrum => spectrum_packet(led, save).to_vec(),
        };
        commands.push(command_from_payload(&payload));
    }
    Ok(commands)
}

/// # Errors
///
/// Returns [`Error::Prepare`] before a write when the color count is wrong.
/// A failed SCSI write does not stop the remaining LEDs.
pub fn apply<T: ScsiOut>(
    transport: &mut T,
    mode: Mode,
    colors: &[Rgb8],
    save: bool,
) -> Result<(), Error<T::Error>> {
    let commands = plan(mode, colors, save).map_err(Error::Prepare)?;
    let mut first = None;
    for command in &commands {
        if let Err(error) =
            transport.write_command(&command.cdb, &command.payload, command.sense_len)
            && first.is_none()
        {
            first = Some(error);
        }
    }
    match first {
        Some(error) => Err(Error::Bus(error)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct BusError;

    impl fmt::Display for BusError {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("scsi")
        }
    }

    impl std::error::Error for BusError {}

    struct Bus {
        writes: Vec<([u8; CDB_LEN], Vec<u8>, usize)>,
        fail: bool,
    }

    impl ScsiOut for Bus {
        type Error = BusError;

        fn write_command(
            &mut self,
            cdb: &[u8; CDB_LEN],
            payload: &[u8],
            sense_len: usize,
        ) -> Result<(), Self::Error> {
            self.writes.push((*cdb, payload.to_vec(), sense_len));
            if self.fail { Err(BusError) } else { Ok(()) }
        }
    }

    fn colors() -> [Rgb8; 6] {
        [
            Rgb8::new(0x11, 0x22, 0x33),
            Rgb8::new(0x44, 0x55, 0x66),
            Rgb8::new(1, 2, 3),
            Rgb8::new(4, 5, 6),
            Rgb8::new(7, 8, 9),
            Rgb8::new(0xAA, 0xBB, 0xCC),
        ]
    }

    #[test]
    fn inquiry_matches_only_the_firecuda_prefix() {
        assert!(matches_inquiry("Seagate", "FireCuda HDD"));
        assert!(matches_inquiry("Seagate ", "FireCuda HDD 2TB"));
        assert!(!matches_inquiry("seagate", "FireCuda HDD"));
        assert!(!matches_inquiry("Seagat", "FireCuda HDD"));
        assert!(!matches_inquiry("Seagate", "FireCuda SSD"));
        assert!(!matches_inquiry("Seagate", "FireCuda HD"));
        assert_eq!(mode_from_name("direct"), Some(Mode::Direct));
        assert_eq!(mode_from_name("flashing"), Some(Mode::Flashing));
        assert_eq!(mode_from_name("static"), None);
        assert_eq!(location("/dev/sg2"), "SCSI: /dev/sg2");
        assert_eq!(ZONE_NAME, "LED Strip");
        assert_eq!(LED_NAME, "LED Strip LED");
        assert_eq!(LED_COUNT, 6);
        assert_eq!(NAME, DESCRIPTION);
    }

    #[test]
    fn packets_and_cdb_match_native_bytes_including_ignored_spectrum_save() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            static_packet(2, color, false),
            [
                0x0E, 0x00, 0x01, 0x09, 0x01, 0x06, 2, 0x01, 0x00, 0x11, 0x22, 0x33, 0xFF, 0xFF
            ]
        );
        assert_eq!(static_packet(2, color, true)[8], SAVE_MARK);
        assert_eq!(
            blink_packet(1, color, true),
            [
                0x10, 0x00, 0x01, 0x09, 0x01, 0x06, 1, 0x02, 0x03, 0x10, 0x10, 0x11, 0x22, 0x33,
                0xFF, 0xFF,
            ]
        );
        assert_eq!(
            breathing_packet(0, color, false),
            [
                0x14, 0x00, 0x01, 0x09, 0x01, 0x06, 0, 0x03, 0x00, 0x0F, 0x0F, 0x0F, 0x0F, 0x11,
                0x22, 0x33, 0xFF, 0xFF, 0xFF, 0x00,
            ]
        );
        assert_eq!(spectrum_packet(4, false), spectrum_packet(4, true));
        assert_eq!(
            spectrum_packet(4, true),
            [0x0A, 0x00, 0x01, 0x09, 0x01, 0x06, 4, 0x05, 0x02, 0xB4]
        );
        let command = command_from_payload(&static_packet(2, color, false));
        assert_eq!(
            command.cdb,
            [
                0xD2, b'S', b'e', b't', b'L', b'e', b'd', 0, 0, 0x30, 0x0E, 0
            ]
        );
        assert_eq!(command.sense_len, SENSE_LEN);
        assert_eq!(
            command.cdb[10],
            u8::try_from(command.payload.len()).unwrap_or(0)
        );
    }

    #[test]
    fn apply_rejects_a_short_strip_and_still_sends_every_led_after_a_failure() {
        let colors = colors();
        let mut bus = Bus {
            writes: Vec::new(),
            fail: false,
        };
        assert!(matches!(
            apply(&mut bus, Mode::Direct, &colors[..5], false),
            Err(Error::Prepare(PrepareError::ColorCount(5)))
        ));
        assert!(bus.writes.is_empty());

        let planned = plan(Mode::Spectrum, &colors, true).expect("spectrum");
        assert_eq!(planned.len(), LED_COUNT);
        assert_eq!(planned[0].payload, spectrum_packet(0, true));
        assert_eq!(planned[5].payload, spectrum_packet(5, true));
        assert!(
            !planned[3]
                .payload
                .windows(3)
                .any(|chunk| chunk == [0x44, 0x55, 0x66])
        );

        apply(&mut bus, Mode::Direct, &colors, false).expect("direct");
        assert_eq!(bus.writes.len(), LED_COUNT);
        assert_eq!(bus.writes[2].1, static_packet(2, colors[2], false));
        assert_eq!(bus.writes[2].0[10], 0x0E);
        assert_eq!(bus.writes[2].2, SENSE_LEN);

        bus.fail = true;
        let before = bus.writes.len();
        assert!(apply(&mut bus, Mode::Flashing, &colors, true).is_err());
        assert_eq!(bus.writes.len() - before, LED_COUNT);
        assert_eq!(bus.writes[before].1, blink_packet(0, colors[0], true));
        assert_eq!(bus.writes[before + 5].1, blink_packet(5, colors[5], true));
    }
}
