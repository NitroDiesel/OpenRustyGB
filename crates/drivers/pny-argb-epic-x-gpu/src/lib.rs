//! PNY `ARGB` Epic-X GPU lighting (native `PNYARGBEpicXGPUController`).
//!
//! Six PCI rows share NVIDIA `10DE`, PNY subsystem vendor `196E`, `I2C`
//! address `0x60`, and GPU port 1. The 5080 and 5090 are the large variant.
//! Every update is a 7-byte `I2C` block. Explosion and Supernova are commented
//! out upstream and do not match. This crate does not open `I2C`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::I2cBlock;

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const PNY_SUBSYSTEM_VENDOR: u16 = 0x196E;
pub const I2C_ADDRESS: u8 = 0x60;
pub const GPU_I2C_PORT: u8 = 1;
pub const PACKET_LEN: usize = 7;

pub const ZONE_ARROW: u8 = 0x02;
pub const ZONE_FRONT: u8 = 0x04;
pub const ZONE_LOGO: u8 = 0x0F;

pub const MODE_OFF: u8 = 0x00;
pub const MODE_CYCLE: u8 = 0x03;
pub const MODE_NEON: u8 = 0x04;
pub const MODE_INFINITY: u8 = 0x07;
pub const MODE_STREAMER: u8 = 0x08;
pub const MODE_DIRECT: u8 = 0x09;
pub const MODE_WAVE: u8 = 0x0A;

pub const SMALL_LED_COUNT: usize = 41;
pub const LARGE_LED_COUNT: usize = 44;
pub const CYCLE_SPEED_MIN: u8 = 0x0F;
pub const EFFECT_SPEED_MIN: u8 = 0x5F;
pub const SPEED_MAX: u8 = 0x00;
pub const SPEED_DEFAULT: u8 = 0x09;
pub const BRIGHTNESS_DEFAULT: u8 = 0xFF;

pub const VENDOR: &str = "PNY";
pub const DESCRIPTION: &str = "PNY ARGB Epic-X GPU Device";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
    pub i2c_address: u8,
    pub large: bool,
}

const fn detector(name: &'static str, device: u16, subsystem_device: u16, large: bool) -> Detector {
    Detector {
        name,
        vendor: NVIDIA_VENDOR,
        device,
        subsystem_vendor: PNY_SUBSYSTEM_VENDOR,
        subsystem_device,
        i2c_address: I2C_ADDRESS,
        large,
    }
}

/// Native `REGISTER_I2C_PCI_DETECTOR` rows, in source order.
pub const DETECTORS: [Detector; 7] = [
    detector(
        "PNY GeForce RTX 5060Ti ARGB Epic-X OC",
        0x2D04,
        0x143E,
        false,
    ),
    detector("PNY GeForce RTX 5070 ARGB Epic-X OC", 0x2F04, 0x1439, false),
    detector("PNY GeForce RTX 5070Ti ARGB Epic-X", 0x2C05, 0x143B, false),
    detector(
        "PNY GeForce RTX 5070Ti ARGB Epic-X OC",
        0x2C05,
        0x143A,
        false,
    ),
    detector("PNY GeForce RTX 5080 ARGB Epic-X OC", 0x2C02, 0x1435, true),
    detector("PNY GeForce RTX 5090 ARGB Epic-X OC", 0x2B85, 0x1446, true),
    detector(
        "PNY GeForce RTX 5070Ti ARGB Epic-X OC",
        0x2C05,
        0x144A,
        false,
    ),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciIds {
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Block {
    pub register: u8,
    pub data: [u8; PACKET_LEN],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LedTarget {
    pub zone: u8,
    pub index: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    Mode,
    ColorCount { expected: usize, actual: usize },
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mode => formatter.write_str(
                "PNY ARGB Epic-X mode must be off, cycle, neon, infinity, streamer, wave, or direct",
            ),
            Self::ColorCount { expected, actual } => {
                write!(formatter, "PNY ARGB Epic-X Direct requires {expected} colors, got {actual}")
            }
        }
    }
}

impl std::error::Error for PrepareError {}

#[derive(Debug)]
pub enum Error<E> {
    Port(u8),
    Address(u8),
    Prepare(PrepareError),
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Port(port) => write!(formatter, "PNY ARGB Epic-X accepts only I2C port {port}"),
            Self::Address(address) => {
                write!(
                    formatter,
                    "PNY ARGB Epic-X accepts only I2C address {address:#04X}"
                )
            }
            Self::Prepare(error) => write!(formatter, "{error}"),
            Self::Bus(error) => write!(formatter, "PNY ARGB Epic-X I2C transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

#[must_use]
pub fn match_detector(ids: PciIds) -> Option<&'static Detector> {
    DETECTORS.iter().find(|detector| {
        detector.vendor == ids.vendor
            && detector.device == ids.device
            && detector.subsystem_vendor == ids.subsystem_vendor
            && detector.subsystem_device == ids.subsystem_device
    })
}

#[must_use]
pub const fn accepts_i2c_port(port_id: u8) -> bool {
    port_id == GPU_I2C_PORT
}

#[must_use]
pub const fn led_count(large: bool) -> usize {
    if large {
        LARGE_LED_COUNT
    } else {
        SMALL_LED_COUNT
    }
}

#[must_use]
pub fn mode_from_name(name: &str) -> Option<u8> {
    match name {
        "off" => Some(MODE_OFF),
        "cycle" => Some(MODE_CYCLE),
        "neon" => Some(MODE_NEON),
        "infinity" => Some(MODE_INFINITY),
        "streamer" => Some(MODE_STREAMER),
        "wave" => Some(MODE_WAVE),
        "direct" => Some(MODE_DIRECT),
        _ => None,
    }
}

#[must_use]
pub fn logo_zone_name(large: bool) -> &'static str {
    if large { "Side Logo" } else { "Logo" }
}

#[must_use]
pub fn led_target(large: bool, led: usize) -> Option<LedTarget> {
    let arrow = if large { 19 } else { 17 };
    if led >= led_count(large) {
        return None;
    }
    if led < 4 {
        return Some(LedTarget {
            zone: ZONE_FRONT,
            index: 20 + u8::try_from(led).unwrap_or(0),
        });
    }
    if led < 24 {
        return Some(LedTarget {
            zone: ZONE_FRONT,
            index: u8::try_from(led - 4).unwrap_or(0),
        });
    }
    let arrow_index = led - 24;
    if arrow_index < arrow {
        return Some(LedTarget {
            zone: ZONE_ARROW,
            index: u8::try_from(arrow_index).unwrap_or(0),
        });
    }
    Some(LedTarget {
        zone: ZONE_LOGO,
        index: 0,
    })
}

#[must_use]
pub const fn zone_packet(
    mode: u8,
    brightness: u8,
    speed: u8,
    subcmd: u8,
    color: Rgb8,
) -> [u8; PACKET_LEN] {
    [mode, brightness, speed, subcmd, color.r, color.g, color.b]
}

#[must_use]
pub const fn direct_packet(led: u8, color: Rgb8) -> [u8; PACKET_LEN] {
    [MODE_DIRECT, 0xFF, led, 0x00, color.r, color.g, color.b]
}

#[must_use]
pub fn mode_zones(large: bool) -> &'static [u8] {
    if large {
        &[ZONE_FRONT, ZONE_ARROW, ZONE_LOGO]
    } else {
        &[ZONE_FRONT, ZONE_ARROW]
    }
}

/// # Errors
///
/// Returns [`PrepareError::Mode`] for a mode the RGB controller does not register.
/// Explosion and Supernova are not registered.
pub fn plan_effect(
    large: bool,
    mode: u8,
    speed: u8,
    brightness: u8,
) -> Result<Vec<Block>, PrepareError> {
    if !matches!(
        mode,
        MODE_OFF | MODE_CYCLE | MODE_NEON | MODE_INFINITY | MODE_STREAMER | MODE_WAVE
    ) {
        return Err(PrepareError::Mode);
    }
    Ok(zone_blocks(large, mode, brightness, speed, Rgb8::BLACK))
}

/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before any block when `colors` is not
/// the variant's LED count.
pub fn plan_direct(large: bool, colors: &[Rgb8]) -> Result<Vec<Block>, PrepareError> {
    let expected = led_count(large);
    if colors.len() != expected {
        return Err(PrepareError::ColorCount {
            expected,
            actual: colors.len(),
        });
    }
    let mut blocks = zone_blocks(large, MODE_DIRECT, 0xFF, 0, Rgb8::BLACK);
    for (led, color) in colors.iter().enumerate() {
        let Some(target) = led_target(large, led) else {
            continue;
        };
        blocks.push(Block {
            register: target.zone,
            data: direct_packet(target.index, *color),
        });
    }
    Ok(blocks)
}

/// # Errors
///
/// Returns [`Error::Port`] or [`Error::Address`] before a write. A failed block
/// write does not stop the remaining blocks.
pub fn apply_blocks<B: I2cBlock>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    blocks: &[Block],
) -> Result<(), Error<B::Error>> {
    if !accepts_i2c_port(port_id) {
        return Err(Error::Port(GPU_I2C_PORT));
    }
    if address != I2C_ADDRESS {
        return Err(Error::Address(I2C_ADDRESS));
    }
    let mut first = None;
    for block in blocks {
        if let Err(error) = bus.write_block_data(address, block.register, &block.data)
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

/// # Errors
///
/// Returns [`Error::Prepare`] before a write when the color count is wrong.
pub fn apply_direct<B: I2cBlock>(
    bus: &mut B,
    port_id: u8,
    address: u8,
    large: bool,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    if !accepts_i2c_port(port_id) {
        return Err(Error::Port(GPU_I2C_PORT));
    }
    if address != I2C_ADDRESS {
        return Err(Error::Address(I2C_ADDRESS));
    }
    let blocks = plan_direct(large, colors).map_err(Error::Prepare)?;
    apply_blocks(bus, port_id, address, &blocks)
}

fn zone_blocks(large: bool, mode: u8, brightness: u8, speed: u8, color: Rgb8) -> Vec<Block> {
    mode_zones(large)
        .iter()
        .map(|register| Block {
            register: *register,
            data: zone_packet(mode, brightness, speed, 0, color),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct BusError;

    impl fmt::Display for BusError {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("bus")
        }
    }

    impl std::error::Error for BusError {}

    struct Bus {
        writes: Vec<(u8, u8, Vec<u8>)>,
        fail: bool,
    }

    impl I2cBlock for Bus {
        type Error = BusError;

        fn read_byte_data(&mut self, _address: u8, _command: u8) -> Result<u8, Self::Error> {
            Ok(0)
        }

        fn write_block_data(
            &mut self,
            address: u8,
            command: u8,
            data: &[u8],
        ) -> Result<(), Self::Error> {
            self.writes.push((address, command, data.to_vec()));
            if self.fail { Err(BusError) } else { Ok(()) }
        }
    }

    fn ids(device: u16, subsystem_device: u16) -> PciIds {
        PciIds {
            vendor: NVIDIA_VENDOR,
            device,
            subsystem_vendor: PNY_SUBSYSTEM_VENDOR,
            subsystem_device,
        }
    }

    #[test]
    fn detectors_split_large_cards_and_skip_commented_modes() {
        assert_eq!(DETECTORS.len(), 7);
        let small = match_detector(ids(0x2D04, 0x143E)).expect("5060");
        assert_eq!(small.name, "PNY GeForce RTX 5060Ti ARGB Epic-X OC");
        assert!(!small.large);
        assert_eq!(small.i2c_address, I2C_ADDRESS);
        let oc = match_detector(ids(0x2C05, 0x143A)).expect("5070ti oc");
        assert!(!oc.large);
        assert_ne!(
            match_detector(ids(0x2C05, 0x143B))
                .expect("5070ti")
                .subsystem_device,
            oc.subsystem_device
        );
        assert!(match_detector(ids(0x2C02, 0x1435)).expect("5080").large);
        assert!(match_detector(ids(0x2B85, 0x1446)).expect("5090").large);
        assert!(match_detector(ids(0x2D04, 0x0001)).is_none());
        assert!(accepts_i2c_port(1));
        assert!(!accepts_i2c_port(0));
        assert_eq!(mode_from_name("explosion"), None);
        assert_eq!(mode_from_name("supernova"), None);
        assert_eq!(mode_from_name("wave"), Some(MODE_WAVE));
        assert_eq!(logo_zone_name(false), "Logo");
        assert_eq!(logo_zone_name(true), "Side Logo");
        assert_eq!(led_count(false), SMALL_LED_COUNT);
        assert_eq!(led_count(true), LARGE_LED_COUNT);
        assert_eq!(
            led_target(false, 0),
            Some(LedTarget {
                zone: ZONE_FRONT,
                index: 20
            })
        );
        assert_eq!(
            led_target(false, 3),
            Some(LedTarget {
                zone: ZONE_FRONT,
                index: 23
            })
        );
        assert_eq!(
            led_target(false, 4),
            Some(LedTarget {
                zone: ZONE_FRONT,
                index: 0
            })
        );
        assert_eq!(
            led_target(false, 40),
            Some(LedTarget {
                zone: ZONE_ARROW,
                index: 16
            })
        );
        assert_eq!(
            led_target(true, 43),
            Some(LedTarget {
                zone: ZONE_LOGO,
                index: 0
            })
        );
        assert!(led_target(false, 41).is_none());
        assert_eq!(DESCRIPTION, "PNY ARGB Epic-X GPU Device");
        assert_eq!(VENDOR, "PNY");
        assert_eq!(CYCLE_SPEED_MIN, 0x0F);
        assert_eq!(SPEED_MAX, 0x00);
    }

    #[test]
    fn packets_keep_direct_preamble_and_unclamped_effect_speed() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            direct_packet(20, color),
            [0x09, 0xFF, 20, 0x00, 0x11, 0x22, 0x33]
        );
        assert_eq!(
            zone_packet(MODE_CYCLE, 0xFF, SPEED_DEFAULT, 0, Rgb8::BLACK),
            [0x03, 0xFF, 0x09, 0x00, 0, 0, 0]
        );
        assert_eq!(zone_packet(MODE_OFF, 0, 0, 0, Rgb8::BLACK), [0; 7]);
        let fast = plan_effect(false, MODE_CYCLE, 0x10, 0x40).expect("cycle");
        assert_eq!(fast.len(), 2);
        assert_eq!(fast[0].register, ZONE_FRONT);
        assert_eq!(fast[0].data[2], 0x10);
        assert_eq!(fast[1].register, ZONE_ARROW);
        let large_off = plan_effect(true, MODE_OFF, 0, 0).expect("off");
        assert_eq!(large_off.len(), 3);
        assert_eq!(large_off[2].register, ZONE_LOGO);
        assert!(plan_effect(false, 0x05, 0, 0).is_err());
        let mut colors = vec![Rgb8::BLACK; SMALL_LED_COUNT];
        colors[0] = color;
        let direct = plan_direct(false, &colors).expect("direct");
        assert_eq!(direct.len(), 2 + SMALL_LED_COUNT);
        assert_eq!(direct[0].data, [MODE_DIRECT, 0xFF, 0x00, 0x00, 0, 0, 0]);
        assert_eq!(direct[2].register, ZONE_FRONT);
        assert_eq!(direct[2].data, direct_packet(20, color));
        assert!(plan_direct(false, &colors[..40]).is_err());
    }

    #[test]
    fn apply_rejects_bad_input_before_writing_and_keeps_going_after_failure() {
        let mut bus = Bus {
            writes: Vec::new(),
            fail: false,
        };
        let colors = vec![Rgb8::new(1, 2, 3); SMALL_LED_COUNT];
        assert!(matches!(
            apply_direct(&mut bus, 0, I2C_ADDRESS, false, &colors),
            Err(Error::Port(1))
        ));
        assert!(matches!(
            apply_direct(&mut bus, GPU_I2C_PORT, 0x61, false, &colors),
            Err(Error::Address(0x60))
        ));
        assert!(matches!(
            apply_direct(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, false, &colors[..40]),
            Err(Error::Prepare(PrepareError::ColorCount {
                expected: 41,
                actual: 40
            }))
        ));
        assert_eq!(bus.writes, []);

        let effect = plan_effect(true, MODE_WAVE, SPEED_DEFAULT, BRIGHTNESS_DEFAULT).expect("wave");
        apply_blocks(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, &effect).expect("zones");
        assert_eq!(bus.writes.len(), 3);
        assert_eq!(bus.writes[0].1, ZONE_FRONT);
        assert_eq!(
            bus.writes[0].2,
            zone_packet(MODE_WAVE, 0xFF, 0x09, 0, Rgb8::BLACK)
        );
        assert_eq!(bus.writes[2].1, ZONE_LOGO);

        bus.fail = true;
        let before = bus.writes.len();
        assert!(apply_direct(&mut bus, GPU_I2C_PORT, I2C_ADDRESS, false, &colors).is_err());
        assert_eq!(bus.writes.len() - before, 2 + SMALL_LED_COUNT);
        assert_eq!(bus.writes[before].2, [MODE_DIRECT, 0xFF, 0, 0, 0, 0, 0]);
        assert_eq!(
            bus.writes.last().expect("last").2,
            direct_packet(16, colors[40])
        );
    }
}
