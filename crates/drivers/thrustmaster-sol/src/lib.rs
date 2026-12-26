//! Thrustmaster Sol series joystick lighting over raw USB interface 1.
#![forbid(unsafe_code)]

use std::fmt;
use std::thread;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};
use openrustygb_driver_api::InterruptOut;

pub const VENDOR_ID: u16 = 0x044F;
pub const SOL_R_RIGHT_PID: u16 = 0x0422;
pub const SOL_R_LEFT_PID: u16 = 0x042A;
pub const SOL_F16_RIGHT_PID: u16 = 0x0420;
pub const SOL_F18_RIGHT_PID: u16 = 0x0421;
pub const SOL_F16_LEFT_PID: u16 = 0x0428;
pub const SOL_F18_LEFT_PID: u16 = 0x0429;

/// Vendor-specific lighting interface. Interface 0 is joystick HID and must not be claimed.
pub const INTERFACE: u8 = 1;
pub const INTERFACE_CLASS: u8 = 255;
pub const ENDPOINT_OUT: u8 = 0x02;
pub const ENDPOINT_IN: u8 = 0x82;
pub const PACKET_SIZE: usize = 64;
pub const MAX_ENTRIES: usize = 15;
pub const LED_COUNT: usize = 21;
pub const GRIP_FLAG: u16 = 0x100;
pub const MARKER: u8 = 0xFF;
pub const PACKET_DELAY: Duration = Duration::from_millis(2);

pub const REPORT_BASE_LO: u8 = 0x01;
pub const REPORT_BASE_HI: u8 = 0x08;
pub const REPORT_GRIP_LO: u8 = 0x01;
pub const REPORT_GRIP_HI: u8 = 0x88;
pub const VOLATILE: u8 = 0x00;
pub const PERSISTENT: u8 = 0x80;
pub const READ_BASE_LO: u8 = 0x02;
pub const READ_BASE_HI: u8 = 0x00;
pub const READ_GRIP_LO: u8 = 0x02;
pub const READ_GRIP_HI: u8 = 0x80;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Product {
    pub product_id: u16,
    pub name: &'static str,
}

pub const PRODUCTS: [Product; 6] = [
    Product {
        product_id: SOL_R_RIGHT_PID,
        name: "Thrustmaster Sol-R Right",
    },
    Product {
        product_id: SOL_R_LEFT_PID,
        name: "Thrustmaster Sol-R Left",
    },
    Product {
        product_id: SOL_F16_RIGHT_PID,
        name: "Thrustmaster Sol F16 Right",
    },
    Product {
        product_id: SOL_F18_RIGHT_PID,
        name: "Thrustmaster Sol F18 Right",
    },
    Product {
        product_id: SOL_F16_LEFT_PID,
        name: "Thrustmaster Sol F16 Left",
    },
    Product {
        product_id: SOL_F18_LEFT_PID,
        name: "Thrustmaster Sol F18 Left",
    },
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LedSpec {
    pub name: &'static str,
    pub zone: u16,
}

/// Native `SetupZones` LED order. Zone `0x00` is the base logo on the base report
/// and the thumbstick on the grip report (`GRIP_FLAG` selects the grip).
pub const LEDS: [LedSpec; LED_COUNT] = [
    LedSpec {
        name: "Thumbstick",
        zone: GRIP_FLAG,
    },
    LedSpec {
        name: "TM Logo Top Left",
        zone: 0x01,
    },
    LedSpec {
        name: "TM Logo Bottom Left",
        zone: 0x02,
    },
    LedSpec {
        name: "TM Logo Bottom Right",
        zone: 0x03,
    },
    LedSpec {
        name: "TM Logo Top Right",
        zone: 0x00,
    },
    LedSpec {
        name: "Button 5",
        zone: 0x11,
    },
    LedSpec {
        name: "Button 6",
        zone: 0x10,
    },
    LedSpec {
        name: "Button 7",
        zone: 0x12,
    },
    LedSpec {
        name: "Button 8",
        zone: 0x13,
    },
    LedSpec {
        name: "Upper",
        zone: 0x04,
    },
    LedSpec {
        name: "Upper Right",
        zone: 0x05,
    },
    LedSpec {
        name: "Right",
        zone: 0x06,
    },
    LedSpec {
        name: "Bottom Right",
        zone: 0x0B,
    },
    LedSpec {
        name: "Bottom",
        zone: 0x0C,
    },
    LedSpec {
        name: "Bottom Left",
        zone: 0x0D,
    },
    LedSpec {
        name: "Left",
        zone: 0x0E,
    },
    LedSpec {
        name: "Upper Left",
        zone: 0x0F,
    },
    LedSpec {
        name: "Button 17",
        zone: 0x07,
    },
    LedSpec {
        name: "Button 16",
        zone: 0x08,
    },
    LedSpec {
        name: "Button 19",
        zone: 0x0A,
    },
    LedSpec {
        name: "Button 18",
        zone: 0x09,
    },
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LedUpdate {
    pub zone: u16,
    pub color: Rgb8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Persistence {
    Volatile,
    Persistent,
}

impl Persistence {
    #[must_use]
    pub const fn flag(self) -> u8 {
        match self {
            Self::Volatile => VOLATILE,
            Self::Persistent => PERSISTENT,
        }
    }
}

#[derive(Debug)]
pub enum Error<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    ColorCount(usize),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => {
                write!(formatter, "Thrustmaster Sol USB transport failed: {error}")
            }
            Self::ShortWrite { expected, actual } => {
                write!(
                    formatter,
                    "short Thrustmaster Sol write: expected {expected}, got {actual}"
                )
            }
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "Thrustmaster Sol requires {LED_COUNT} colors, got {count}"
                )
            }
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

/// Interrupt IN used by EEPROM color reads. Writes still go through [`InterruptOut`].
pub trait InterruptIn {
    type Error: std::error::Error + Send + Sync + 'static;

    /// Reads one USB interrupt IN transfer from `endpoint`.
    ///
    /// # Errors
    ///
    /// Returns the transport's error when the transfer fails.
    fn read_interrupt(&mut self, endpoint: u8, data: &mut [u8]) -> Result<usize, Self::Error>;
}

#[must_use]
pub fn match_product(vendor_id: u16, product_id: u16) -> Option<&'static Product> {
    if vendor_id != VENDOR_ID {
        return None;
    }
    PRODUCTS
        .iter()
        .find(|product| product.product_id == product_id)
}

#[must_use]
pub fn matches(vendor_id: u16, product_id: u16) -> bool {
    match_product(vendor_id, product_id).is_some()
}

fn zone_byte(zone: u16) -> u8 {
    zone.to_le_bytes()[0]
}

#[must_use]
pub fn grip_packet(zone: u16, color: Rgb8, persistence: Persistence) -> [u8; PACKET_SIZE] {
    let mut packet = [0_u8; PACKET_SIZE];
    packet[0] = REPORT_GRIP_LO;
    packet[1] = REPORT_GRIP_HI;
    packet[2] = persistence.flag() | 0x01;
    packet[3] = MARKER;
    packet[4] = zone_byte(zone);
    packet[5] = color.r;
    packet[6] = color.g;
    packet[7] = color.b;
    packet
}

#[must_use]
pub fn base_packet(entries: &[(u8, Rgb8)], persistence: Persistence) -> [u8; PACKET_SIZE] {
    let entries = &entries[..entries.len().min(MAX_ENTRIES)];
    let mut packet = [0_u8; PACKET_SIZE];
    packet[0] = REPORT_BASE_LO;
    packet[1] = REPORT_BASE_HI;
    packet[2] = persistence.flag() | u8::try_from(entries.len()).unwrap_or(0);
    packet[3] = MARKER;
    for (index, &(zone, color)) in entries.iter().enumerate() {
        let offset = 4 + index * 4;
        packet[offset] = zone;
        packet[offset + 1] = color.r;
        packet[offset + 2] = color.g;
        packet[offset + 3] = color.b;
    }
    packet
}

/// Builds native interrupt OUT packets. Grip reports are emitted in encounter
/// order, then base reports in collection order, batched 15 entries at a time.
#[must_use]
pub fn write_packets(updates: &[LedUpdate], persistence: Persistence) -> Vec<[u8; PACKET_SIZE]> {
    let mut packets = Vec::new();
    let mut base = Vec::new();
    for update in updates {
        if update.zone & GRIP_FLAG == 0 {
            base.push((zone_byte(update.zone), update.color));
        } else {
            packets.push(grip_packet(update.zone, update.color, persistence));
        }
    }
    for chunk in base.chunks(MAX_ENTRIES) {
        packets.push(base_packet(chunk, persistence));
    }
    packets
}

fn send<W: InterruptOut>(io: &mut W, packet: &[u8; PACKET_SIZE]) -> Result<(), Error<W::Error>> {
    let written = io
        .write_interrupt(ENDPOINT_OUT, packet)
        .map_err(Error::Transport)?;
    if written != PACKET_SIZE {
        return Err(Error::ShortWrite {
            expected: PACKET_SIZE,
            actual: written,
        });
    }
    Ok(())
}

/// Sends one interrupt OUT packet per native `SendPacket` call, with the 2 ms gap.
///
/// Native Direct does not black out on close. Callers must not append a destructor write.
///
/// # Errors
///
/// Returns a transport error or a short write.
pub fn apply_updates<W: InterruptOut>(
    io: &mut W,
    updates: &[LedUpdate],
    persistence: Persistence,
) -> Result<(), Error<W::Error>> {
    for packet in write_packets(updates, persistence) {
        send(io, &packet)?;
        thread::sleep(PACKET_DELAY);
    }
    Ok(())
}

fn named_updates(colors: &[Rgb8]) -> Result<[LedUpdate; LED_COUNT], usize> {
    if colors.len() != LED_COUNT {
        return Err(colors.len());
    }
    Ok(std::array::from_fn(|index| LedUpdate {
        zone: LEDS[index].zone,
        color: colors[index],
    }))
}

/// Writes all 21 native Direct LEDs as volatile interrupt packets.
///
/// # Errors
///
/// Returns a color-count error before any transfer, a transport error, or a short write.
pub fn apply_colors<W: InterruptOut>(io: &mut W, colors: &[Rgb8]) -> Result<(), Error<W::Error>> {
    let updates = named_updates(colors).map_err(Error::ColorCount)?;
    apply_updates(io, &updates, Persistence::Volatile)
}

/// Writes all 21 native LEDs with the EEPROM persist flag.
///
/// # Errors
///
/// Returns a color-count error before any transfer, a transport error, or a short write.
pub fn save_colors<W: InterruptOut>(io: &mut W, colors: &[Rgb8]) -> Result<(), Error<W::Error>> {
    let updates = named_updates(colors).map_err(Error::ColorCount)?;
    apply_updates(io, &updates, Persistence::Persistent)
}

#[must_use]
pub fn base_read_query(start: u8) -> [u8; PACKET_SIZE] {
    let mut query = [0_u8; PACKET_SIZE];
    query[0] = READ_BASE_LO;
    query[1] = READ_BASE_HI;
    query[2] = start;
    query
}

#[must_use]
pub fn grip_read_query() -> [u8; PACKET_SIZE] {
    let mut query = [0_u8; PACKET_SIZE];
    query[0] = READ_GRIP_LO;
    query[1] = READ_GRIP_HI;
    query
}

#[must_use]
pub fn parse_color_page(resp: &[u8], grip: bool) -> Vec<LedUpdate> {
    if resp.len() < 4 {
        return Vec::new();
    }
    let count = usize::from(resp[2] & 0x0F);
    let mut updates = Vec::new();
    for index in 0..count {
        let offset = 4 + index * 4;
        if offset + 3 >= resp.len() {
            break;
        }
        let zone = if grip {
            GRIP_FLAG | u16::from(resp[offset])
        } else {
            u16::from(resp[offset])
        };
        updates.push(LedUpdate {
            zone,
            color: Rgb8::new(resp[offset + 1], resp[offset + 2], resp[offset + 3]),
        });
    }
    updates
}

/// Reads EEPROM colors with native paging: up to four base pages, then one grip page.
///
/// Base zone `0x00` and grip zone `GRIP_FLAG | 0x00` are both returned when present.
///
/// # Errors
///
/// Returns a transport error or a short write on the query packets.
pub fn read_colors<D>(io: &mut D) -> Result<Vec<LedUpdate>, Error<<D as InterruptOut>::Error>>
where
    D: InterruptOut + InterruptIn<Error = <D as InterruptOut>::Error>,
{
    let mut updates = Vec::new();
    let mut start = 0_u8;
    for _ in 0..4 {
        send(io, &base_read_query(start))?;
        let mut resp = [0_u8; PACKET_SIZE];
        let actual = io
            .read_interrupt(ENDPOINT_IN, &mut resp)
            .map_err(Error::Transport)?;
        if actual < 4 {
            break;
        }
        let n = resp[2] & 0x0F;
        if n == 0 {
            break;
        }
        let page = parse_color_page(&resp[..actual], false);
        let mut last = start;
        if let Some(update) = page.last() {
            last = zone_byte(update.zone);
        }
        updates.extend(page);
        start = last.wrapping_add(1);
        if n < 14 || start > 0x20 {
            break;
        }
    }

    send(io, &grip_read_query())?;
    let mut grip_resp = [0_u8; PACKET_SIZE];
    let grip_actual = io
        .read_interrupt(ENDPOINT_IN, &mut grip_resp)
        .map_err(Error::Transport)?;
    if grip_actual >= 8 {
        updates.extend(parse_color_page(&grip_resp[..grip_actual], true));
    }
    Ok(updates)
}

#[must_use]
pub fn description(product: &Product) -> ControllerDescription {
    ControllerDescription {
        name: product.name.into(),
        vendor: "Thrustmaster".into(),
        description: "Thrustmaster Sol Series Joystick".into(),
        device_type: DeviceType::Gamepad,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec![
            "Thumbstick".into(),
            "TM Logo".into(),
            "Left Buttons".into(),
            "Base Ring".into(),
            "Right Buttons".into(),
        ],
        led_names: LEDS.iter().map(|led| led.name.into()).collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Recorder {
        out: Vec<(u8, Vec<u8>)>,
        inn: Vec<Vec<u8>>,
        short: bool,
    }

    impl InterruptOut for Recorder {
        type Error = std::io::Error;

        fn write_interrupt(&mut self, endpoint: u8, data: &[u8]) -> Result<usize, Self::Error> {
            self.out.push((endpoint, data.to_vec()));
            Ok(if self.short { 1 } else { data.len() })
        }
    }

    impl InterruptIn for Recorder {
        type Error = std::io::Error;

        fn read_interrupt(&mut self, _endpoint: u8, data: &mut [u8]) -> Result<usize, Self::Error> {
            let packet = self.inn.remove(0);
            let len = packet.len().min(data.len());
            data[..len].copy_from_slice(&packet[..len]);
            Ok(len)
        }
    }

    fn colors() -> [Rgb8; LED_COUNT] {
        std::array::from_fn(|index| Rgb8::new(u8::try_from(index).unwrap_or(0), 0x10, 0x20))
    }

    #[test]
    fn pid_table_matches_native_detector() {
        let expected = [
            (SOL_R_RIGHT_PID, "Thrustmaster Sol-R Right"),
            (SOL_R_LEFT_PID, "Thrustmaster Sol-R Left"),
            (SOL_F16_RIGHT_PID, "Thrustmaster Sol F16 Right"),
            (SOL_F18_RIGHT_PID, "Thrustmaster Sol F18 Right"),
            (SOL_F16_LEFT_PID, "Thrustmaster Sol F16 Left"),
            (SOL_F18_LEFT_PID, "Thrustmaster Sol F18 Left"),
        ];
        assert_eq!(PRODUCTS.len(), expected.len());
        for (index, (pid, name)) in expected.iter().enumerate() {
            assert_eq!(PRODUCTS[index].product_id, *pid);
            assert_eq!(PRODUCTS[index].name, *name);
            assert!(matches(VENDOR_ID, *pid));
            assert_eq!(
                match_product(VENDOR_ID, *pid).map(|product| product.name),
                Some(*name)
            );
        }
        assert!(!matches(VENDOR_ID, 0x0000));
        assert!(!matches(0x0000, SOL_R_RIGHT_PID));
    }

    #[test]
    fn led_table_matches_native_setup_zones() {
        assert_eq!(LEDS.len(), 21);
        assert_eq!(LEDS[0].zone, GRIP_FLAG);
        assert_eq!(LEDS[4].zone, 0x00);
        assert_eq!(LEDS[0].name, "Thumbstick");
        assert_eq!(LEDS[4].name, "TM Logo Top Right");
    }

    #[test]
    fn grip_packet_matches_native_layout() {
        let packet = grip_packet(GRIP_FLAG, Rgb8::new(1, 2, 3), Persistence::Volatile);
        assert_eq!(packet[0], 0x01);
        assert_eq!(packet[1], 0x88);
        assert_eq!(packet[2], 0x01);
        assert_eq!(packet[3], 0xFF);
        assert_eq!(packet[4], 0x00);
        assert_eq!(&packet[5..8], &[1, 2, 3]);
        assert!(packet[8..].iter().all(|byte| *byte == 0));
        let saved = grip_packet(GRIP_FLAG, Rgb8::new(1, 2, 3), Persistence::Persistent);
        assert_eq!(saved[2], 0x81);
    }

    #[test]
    fn base_packet_batches_fifteen_then_remainder() {
        let updates: Vec<LedUpdate> = LEDS
            .iter()
            .zip(colors())
            .map(|(led, color)| LedUpdate {
                zone: led.zone,
                color,
            })
            .collect();
        let packets = write_packets(&updates, Persistence::Volatile);
        assert_eq!(packets.len(), 3);
        assert_eq!(packets[0][1], REPORT_GRIP_HI);
        assert_eq!(packets[1][0], REPORT_BASE_LO);
        assert_eq!(packets[1][1], REPORT_BASE_HI);
        assert_eq!(packets[1][2], 15);
        assert_eq!(packets[1][3], MARKER);
        assert_eq!(packets[1][4], 0x01);
        assert_eq!(packets[2][2], 5);
        assert_eq!(packets[2][4], zone_byte(LEDS[16].zone));
        let saved = write_packets(&updates, Persistence::Persistent);
        assert_eq!(saved[1][2], PERSISTENT | 15);
        assert_eq!(saved[2][2], PERSISTENT | 5);
    }

    #[test]
    fn apply_writes_interrupt_out_and_rejects_wrong_count() {
        let mut recorder = Recorder {
            out: Vec::new(),
            inn: Vec::new(),
            short: false,
        };
        apply_colors(&mut recorder, &colors()).unwrap();
        assert_eq!(recorder.out.len(), 3);
        for (endpoint, packet) in &recorder.out {
            assert_eq!(*endpoint, ENDPOINT_OUT);
            assert_eq!(packet.len(), PACKET_SIZE);
        }
        recorder.out.clear();
        let error = apply_colors(&mut recorder, &[Rgb8::BLACK]).unwrap_err();
        assert!(matches!(error, Error::ColorCount(1)));
        assert!(recorder.out.is_empty());
    }

    #[test]
    fn apply_stops_on_a_short_write() {
        let mut recorder = Recorder {
            out: Vec::new(),
            inn: Vec::new(),
            short: true,
        };
        let error = apply_colors(&mut recorder, &colors()).unwrap_err();
        assert!(matches!(
            error,
            Error::ShortWrite {
                expected: 64,
                actual: 1
            }
        ));
        assert_eq!(recorder.out.len(), 1);
    }

    #[test]
    fn save_sets_persist_flag() {
        let mut recorder = Recorder {
            out: Vec::new(),
            inn: Vec::new(),
            short: false,
        };
        save_colors(&mut recorder, &colors()).unwrap();
        assert_eq!(recorder.out[0].1[2] & PERSISTENT, PERSISTENT);
        assert_eq!(recorder.out[1].1[2] & PERSISTENT, PERSISTENT);
    }

    #[test]
    fn parse_keeps_shared_zone_zero_on_both_reports() {
        let mut base = [0_u8; PACKET_SIZE];
        base[2] = 1;
        base[4] = 0x00;
        base[5] = 9;
        base[6] = 8;
        base[7] = 7;
        let parsed = parse_color_page(&base, false);
        assert_eq!(
            parsed,
            [LedUpdate {
                zone: 0x00,
                color: Rgb8::new(9, 8, 7)
            }]
        );
        let grip = parse_color_page(&base, true);
        assert_eq!(grip[0].zone, GRIP_FLAG);
    }

    #[test]
    fn read_pages_base_then_grip_and_stops_when_n_below_14() {
        let mut base = vec![0_u8; 8];
        base[2] = 1;
        base[4] = 0x04;
        base[5] = 1;
        base[6] = 2;
        base[7] = 3;
        let mut grip = vec![0_u8; 8];
        grip[2] = 1;
        grip[4] = 0x00;
        grip[5] = 4;
        grip[6] = 5;
        grip[7] = 6;
        let mut recorder = Recorder {
            out: Vec::new(),
            inn: vec![base, grip],
            short: false,
        };
        let updates = read_colors(&mut recorder).unwrap();
        assert_eq!(recorder.out.len(), 2);
        assert_eq!(recorder.out[0].1[0], READ_BASE_LO);
        assert_eq!(recorder.out[0].1[1], READ_BASE_HI);
        assert_eq!(recorder.out[1].1[1], READ_GRIP_HI);
        assert_eq!(updates[0].zone, 0x04);
        assert_eq!(updates[1].zone, GRIP_FLAG);
    }

    #[test]
    fn description_is_gamepad_direct() {
        let desc = description(&PRODUCTS[0]);
        assert_eq!(desc.vendor, "Thrustmaster");
        assert_eq!(desc.device_type, DeviceType::Gamepad);
        assert_eq!(desc.modes[0].name, "Direct");
        assert_eq!(desc.zone_names.len(), 5);
        assert_eq!(desc.led_names.len(), LED_COUNT);
        assert!(
            desc.capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        assert!(
            desc.capabilities
                .contains(ControllerCapabilities::PER_LED_COLOR)
        );
    }
}
