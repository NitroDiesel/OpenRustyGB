//! EVGA GP102 GPU lighting (native `EVGAGP102GPUController`).
//!
//! Eight PCI rows share EVGA subsystem vendor `3842` and GPU port 1. The
//! registered `I2C` address `00` is ignored. Every card probes Nameplate
//! `4A` and two Backplate addresses. Register `04` must read `1F` or `91`.
//! Direct color writes RGB only after register `0E` reads that zone's ready
//! byte. `SaveSettings` sends nothing. This crate does not open `SMBus`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::SmbusByte;

pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const EVGA_SUBSYSTEM_VENDOR: u16 = 0x3842;
pub const GPU_I2C_PORT: u8 = 1;
/// Passed by `REGISTER_I2C_PCI_DETECTOR` and ignored. Zone addresses come from [`ZONES`].
pub const REGISTERED_I2C_ADDRESS: u8 = 0x00;

pub const REG_MODE: u8 = 0x0C;
pub const REG_CMD: u8 = 0x0E;
pub const REG_VALID: u8 = 0x04;
pub const MODE_OFF: u8 = 0x00;
pub const MODE_CUSTOM: u8 = 0x01;
pub const CMD_BEGIN: u8 = 0xE5;
pub const CMD_COLOR: u8 = 0xE9;
pub const CMD_END: u8 = 0xE0;
pub const VALID_A: u8 = 0x1F;
pub const VALID_B: u8 = 0x91;
pub const VALID_ATTEMPTS: usize = 3;

pub const VENDOR: &str = "EVGA";
pub const DESCRIPTION: &str = "EVGA GP102-based RGB GPU Device";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Zone {
    pub key: &'static str,
    pub name: &'static str,
    pub address: u8,
    pub color_registers: [u8; 3],
    pub resp_ready: u8,
    pub resp_clear: u8,
}

const fn zone(
    key: &'static str,
    name: &'static str,
    address: u8,
    color_registers: [u8; 3],
    resp_ready: u8,
    resp_clear: u8,
) -> Zone {
    Zone {
        key,
        name,
        address,
        color_registers,
        resp_ready,
        resp_clear,
    }
}

/// Native `gpuzoneinfos`, in source order.
pub const ZONES: [Zone; 3] = [
    zone(
        "nameplate",
        "Nameplate",
        0x4A,
        [0x09, 0x0A, 0x0B],
        0x03,
        0x00,
    ),
    zone(
        "backplate-kingpin",
        "Backplate",
        0x2A,
        [0x30, 0x31, 0x32],
        0xE9,
        0xE0,
    ),
    zone(
        "backplate-ftw3",
        "Backplate",
        0x4F,
        [0x30, 0x31, 0x32],
        0x03,
        0x00,
    ),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    pub name: &'static str,
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
}

const fn detector(name: &'static str, device: u16, subsystem_device: u16) -> Detector {
    Detector {
        name,
        vendor: NVIDIA_VENDOR,
        device,
        subsystem_vendor: EVGA_SUBSYSTEM_VENDOR,
        subsystem_device,
    }
}

/// Native `REGISTER_I2C_PCI_DETECTOR` rows, in source order.
pub const DETECTORS: [Detector; 8] = [
    detector("EVGA GeForce GTX 1070 FTW2 Gaming", 0x1B81, 0x6676),
    detector("EVGA GeForce GTX 1080 FTW2 Gaming", 0x1B80, 0x6686),
    detector("EVGA GeForce GTX 1080 FTW2 11G", 0x1B80, 0x6687),
    detector("EVGA GeForce GTX 1080 FTW2 DT", 0x1B80, 0x6684),
    detector("EVGA GeForce GTX 1080 Ti SC2 Gaming", 0x1B06, 0x6593),
    detector("EVGA GeForce GTX 1080 Ti FTW3", 0x1B06, 0x6696),
    detector("EVGA GeForce GTX 1080 Ti FTW3 Hybrid", 0x1B06, 0x6698),
    detector("EVGA GeForce GTX 1080 Ti K|NGP|N", 0x1B06, 0x6798),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciIds {
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Op {
    Write { register: u8, value: u8 },
    Read { register: u8 },
}

#[derive(Debug)]
pub enum Error<E> {
    Port(u8),
    ColorCount { expected: usize, actual: usize },
    Bus(E),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Port(port) => write!(formatter, "EVGA GP102 accepts only I2C port {port}"),
            Self::ColorCount { expected, actual } => {
                write!(
                    formatter,
                    "EVGA GP102 expected {expected} colors, got {actual}"
                )
            }
            Self::Bus(error) => write!(formatter, "EVGA GP102 SMBus transfer failed: {error}"),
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
pub fn zone_from_key(key: &str) -> Option<&'static Zone> {
    ZONES.iter().find(|zone| zone.key == key)
}

#[must_use]
pub const fn validity_matches(value: u8) -> bool {
    value == VALID_A || value == VALID_B
}

#[must_use]
pub fn mode_from_name(name: &str) -> Option<u8> {
    match name {
        "off" => Some(MODE_OFF),
        "direct" => Some(MODE_CUSTOM),
        _ => None,
    }
}

/// Native active-mode search. Off is index 0. Any other byte except Custom stays 0.
#[must_use]
pub fn mode_index(raw: u8) -> usize {
    usize::from(raw == MODE_CUSTOM)
}

/// `DeviceUpdateSingleLED` ignores the LED index and updates every zone.
#[must_use]
pub const fn single_led_zone_count(zone_count: usize, _led: usize) -> usize {
    zone_count
}

/// The RGB controller copies locations from `zones`, which is empty before `SetupZones`.
#[must_use]
pub fn initial_location(zones_before_setup: usize, controller_locations: &[&str]) -> String {
    let mut location = String::new();
    for index in 0..zones_before_setup {
        if let Some(text) = controller_locations.get(index) {
            location.push_str(text);
            location.push(' ');
        }
    }
    location
}

#[must_use]
pub fn color_commands(zone: &Zone, color: Rgb8, acknowledged: bool) -> Vec<Op> {
    let mut ops = vec![
        Op::Write {
            register: REG_CMD,
            value: CMD_BEGIN,
        },
        Op::Write {
            register: REG_CMD,
            value: CMD_COLOR,
        },
        Op::Read { register: REG_CMD },
    ];
    if acknowledged {
        ops.push(Op::Write {
            register: zone.color_registers[0],
            value: color.r,
        });
        ops.push(Op::Write {
            register: zone.color_registers[1],
            value: color.g,
        });
        ops.push(Op::Write {
            register: zone.color_registers[2],
            value: color.b,
        });
        ops.push(Op::Write {
            register: REG_CMD,
            value: CMD_END,
        });
        ops.push(Op::Read { register: REG_CMD });
    }
    ops
}

#[must_use]
pub const fn mode_write(mode: u8) -> Op {
    Op::Write {
        register: REG_MODE,
        value: mode,
    }
}

/// # Errors
///
/// Returns [`Error::Port`] before any read. A failed sample is not a match and
/// the remaining attempts still run. Three failures mean the zone is absent.
pub fn probe_zone<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    zone: &Zone,
) -> Result<bool, Error<B::Error>> {
    require_port(port_id)?;
    for _ in 0..VALID_ATTEMPTS {
        if let Ok(value) = bus.read_byte_data(zone.address, REG_VALID)
            && validity_matches(value)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// # Errors
///
/// Returns [`Error::Port`] before any transfer. A failed write is remembered and
/// the sequence continues, matching the unchecked native writes. A failed ready
/// read stops before the color bytes. A completion value other than `resp_clear`
/// is not an error.
pub fn apply_color<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    zone: &Zone,
    color: Rgb8,
) -> Result<bool, Error<B::Error>> {
    require_port(port_id)?;
    let mut first = None;
    remember(
        &mut first,
        bus.write_byte_data(zone.address, REG_CMD, CMD_BEGIN),
    );
    remember(
        &mut first,
        bus.write_byte_data(zone.address, REG_CMD, CMD_COLOR),
    );
    let acknowledged = match bus.read_byte_data(zone.address, REG_CMD) {
        Ok(value) => value == zone.resp_ready,
        Err(error) => {
            if first.is_none() {
                first = Some(error);
            }
            return finish(first, false);
        }
    };
    if acknowledged {
        remember(
            &mut first,
            bus.write_byte_data(zone.address, zone.color_registers[0], color.r),
        );
        remember(
            &mut first,
            bus.write_byte_data(zone.address, zone.color_registers[1], color.g),
        );
        remember(
            &mut first,
            bus.write_byte_data(zone.address, zone.color_registers[2], color.b),
        );
        remember(
            &mut first,
            bus.write_byte_data(zone.address, REG_CMD, CMD_END),
        );
        if let Err(error) = bus.read_byte_data(zone.address, REG_CMD)
            && first.is_none()
        {
            first = Some(error);
        }
    }
    finish(first, acknowledged)
}

/// # Errors
///
/// Returns [`Error::ColorCount`] before any transfer when `colors` is not one
/// color per zone.
pub fn apply_colors<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    zones: &[&Zone],
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    if colors.len() != zones.len() {
        return Err(Error::ColorCount {
            expected: zones.len(),
            actual: colors.len(),
        });
    }
    for (zone, color) in zones.iter().zip(colors) {
        apply_color(bus, port_id, zone, *color)?;
    }
    Ok(())
}

/// # Errors
///
/// Returns [`Error::Port`] before the mode write.
pub fn apply_mode<B: SmbusByte>(
    bus: &mut B,
    port_id: u8,
    zone: &Zone,
    mode: u8,
) -> Result<(), Error<B::Error>> {
    require_port(port_id)?;
    bus.write_byte_data(zone.address, REG_MODE, mode)
        .map_err(Error::Bus)
}

/// Native `SaveSettings` is empty. The commented `0x21`/`0x22` writes stay unsent.
///
/// # Errors
///
/// Returns [`Error::Port`] before returning. No register is touched.
pub fn save_settings<B: SmbusByte>(
    _bus: &mut B,
    port_id: u8,
    _zone: &Zone,
) -> Result<(), Error<B::Error>> {
    require_port(port_id)
}

fn require_port<E>(port_id: u8) -> Result<(), Error<E>> {
    if accepts_i2c_port(port_id) {
        Ok(())
    } else {
        Err(Error::Port(GPU_I2C_PORT))
    }
}

fn remember<E>(first: &mut Option<E>, result: Result<(), E>) {
    if let Err(error) = result
        && first.is_none()
    {
        *first = Some(error);
    }
}

fn finish<E>(first: Option<E>, acknowledged: bool) -> Result<bool, Error<E>> {
    match first {
        Some(error) => Err(Error::Bus(error)),
        None => Ok(acknowledged),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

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
        reads: VecDeque<Result<u8, BusError>>,
        log: Vec<(u8, Op)>,
        fail_write: bool,
    }

    impl Bus {
        fn script(reads: impl IntoIterator<Item = Result<u8, BusError>>) -> Self {
            Self {
                reads: reads.into_iter().collect(),
                log: Vec::new(),
                fail_write: false,
            }
        }

        fn ops_for(&self, address: u8) -> Vec<Op> {
            self.log
                .iter()
                .filter_map(|(seen, op)| (*seen == address).then_some(*op))
                .collect()
        }
    }

    impl SmbusByte for Bus {
        type Error = BusError;

        fn write_quick(&mut self, _address: u8) -> Result<(), Self::Error> {
            Ok(())
        }

        fn read_byte_data(&mut self, address: u8, command: u8) -> Result<u8, Self::Error> {
            self.log.push((address, Op::Read { register: command }));
            self.reads.pop_front().unwrap_or(Ok(0))
        }

        fn write_byte_data(
            &mut self,
            address: u8,
            command: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            self.log.push((
                address,
                Op::Write {
                    register: command,
                    value,
                },
            ));
            if self.fail_write {
                Err(BusError)
            } else {
                Ok(())
            }
        }
    }

    fn ids(device: u16, subsystem_device: u16) -> PciIds {
        PciIds {
            vendor: NVIDIA_VENDOR,
            device,
            subsystem_vendor: EVGA_SUBSYSTEM_VENDOR,
            subsystem_device,
        }
    }

    #[test]
    fn detectors_zones_and_mode_index_follow_native_tables() {
        assert_eq!(DETECTORS.len(), 8);
        assert_eq!(
            match_detector(ids(0x1B81, 0x6676)).expect("1070").name,
            "EVGA GeForce GTX 1070 FTW2 Gaming"
        );
        assert_eq!(
            match_detector(ids(0x1B06, 0x6798)).expect("kingpin").name,
            "EVGA GeForce GTX 1080 Ti K|NGP|N"
        );
        assert!(match_detector(ids(0x1B80, 0x6686)).is_some());
        assert!(match_detector(ids(0x1B80, 0x0001)).is_none());
        assert!(
            match_detector(PciIds {
                subsystem_vendor: 0x1569,
                ..ids(0x1B80, 0x6686)
            })
            .is_none()
        );
        assert!(accepts_i2c_port(1));
        assert!(!accepts_i2c_port(0));
        assert!(
            ZONES
                .iter()
                .all(|zone| zone.address != REGISTERED_I2C_ADDRESS)
        );
        assert_eq!(ZONES[0].name, "Nameplate");
        assert_eq!(ZONES[1].name, "Backplate");
        assert_eq!(ZONES[2].name, "Backplate");
        assert_eq!(
            zone_from_key("backplate-kingpin").expect("key").address,
            0x2A
        );
        assert!(zone_from_key("backplate").is_none());
        assert_eq!(mode_from_name("direct"), Some(MODE_CUSTOM));
        assert_eq!(mode_from_name("rainbow"), None);
        assert_eq!(mode_index(MODE_OFF), 0);
        assert_eq!(mode_index(MODE_CUSTOM), 1);
        assert_eq!(mode_index(0x02), 0);
        assert_eq!(single_led_zone_count(2, 99), 2);
        assert_eq!(initial_location(0, &["I2C: bus, address 0x4A"]), "");
        assert_eq!(DESCRIPTION, "EVGA GP102-based RGB GPU Device");
        assert_eq!(VENDOR, "EVGA");
        assert!(validity_matches(VALID_A));
        assert!(validity_matches(VALID_B));
        assert!(!validity_matches(0x1E));
    }

    #[test]
    fn color_bytes_depend_on_the_zone_ready_value() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            color_commands(&ZONES[0], color, true),
            vec![
                Op::Write {
                    register: 0x0E,
                    value: 0xE5
                },
                Op::Write {
                    register: 0x0E,
                    value: 0xE9
                },
                Op::Read { register: 0x0E },
                Op::Write {
                    register: 0x09,
                    value: 0x11
                },
                Op::Write {
                    register: 0x0A,
                    value: 0x22
                },
                Op::Write {
                    register: 0x0B,
                    value: 0x33
                },
                Op::Write {
                    register: 0x0E,
                    value: 0xE0
                },
                Op::Read { register: 0x0E },
            ]
        );
        assert_eq!(
            color_commands(&ZONES[0], color, false),
            vec![
                Op::Write {
                    register: 0x0E,
                    value: 0xE5
                },
                Op::Write {
                    register: 0x0E,
                    value: 0xE9
                },
                Op::Read { register: 0x0E },
            ]
        );
        assert_eq!(
            color_commands(&ZONES[1], color, true)[3],
            Op::Write {
                register: 0x30,
                value: 0x11
            }
        );
        assert_eq!(
            mode_write(MODE_OFF),
            Op::Write {
                register: 0x0C,
                value: 0x00
            }
        );
        assert_eq!(
            mode_write(0x02),
            Op::Write {
                register: 0x0C,
                value: 0x02
            }
        );
    }

    #[test]
    fn apply_stops_without_rgb_when_unready_and_save_sends_nothing() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        let nameplate = &ZONES[0];
        let kingpin = &ZONES[1];
        let mut bus = Bus::script([Ok(0x00), Ok(VALID_A)]);
        assert!(probe_zone(&mut bus, GPU_I2C_PORT, nameplate).expect("valid"));
        assert_eq!(bus.log.len(), 2);
        let mut early = Bus::script([Ok(VALID_B)]);
        assert!(probe_zone(&mut early, GPU_I2C_PORT, nameplate).expect("early"));
        assert_eq!(early.log.len(), 1);
        let mut absent = Bus::script([Ok(0x00), Ok(0x00), Ok(0x00)]);
        assert!(!probe_zone(&mut absent, GPU_I2C_PORT, nameplate).expect("absent"));
        assert_eq!(absent.log.len(), 3);
        assert!(matches!(
            probe_zone(&mut absent, 0, nameplate),
            Err(Error::Port(1))
        ));

        let mut ready = Bus::script([Ok(nameplate.resp_ready), Ok(nameplate.resp_clear)]);
        assert!(apply_color(&mut ready, GPU_I2C_PORT, nameplate, color).expect("color"));
        assert_eq!(
            ready.ops_for(nameplate.address),
            color_commands(nameplate, color, true)
        );

        let mut wrong_ready = Bus::script([Ok(CMD_COLOR)]);
        assert!(!apply_color(&mut wrong_ready, GPU_I2C_PORT, nameplate, color).expect("nack"));
        assert_eq!(
            wrong_ready.ops_for(nameplate.address),
            color_commands(nameplate, color, false)
        );

        let mut kingpin_ready = Bus::script([Ok(kingpin.resp_ready), Ok(0xFF)]);
        assert!(apply_color(&mut kingpin_ready, GPU_I2C_PORT, kingpin, color).expect("kingpin"));
        assert_eq!(
            kingpin_ready.ops_for(kingpin.address),
            color_commands(kingpin, color, true)
        );

        let mut broken_read = Bus::script([Err(BusError)]);
        assert!(apply_color(&mut broken_read, GPU_I2C_PORT, nameplate, color).is_err());
        assert_eq!(
            broken_read.ops_for(nameplate.address),
            color_commands(nameplate, color, false)
        );
        let mut missed = Bus::script([Err(BusError), Err(BusError), Err(BusError)]);
        assert!(!probe_zone(&mut missed, GPU_I2C_PORT, nameplate).expect("miss"));
        assert_eq!(missed.log.len(), VALID_ATTEMPTS);

        let mut failing = Bus::script([Ok(nameplate.resp_ready), Ok(nameplate.resp_clear)]);
        failing.fail_write = true;
        assert!(apply_color(&mut failing, GPU_I2C_PORT, nameplate, color).is_err());
        assert_eq!(
            failing.ops_for(nameplate.address),
            color_commands(nameplate, color, true)
        );

        assert!(matches!(
            apply_colors(&mut ready, GPU_I2C_PORT, &[nameplate, kingpin], &[color]),
            Err(Error::ColorCount {
                expected: 2,
                actual: 1
            })
        ));
        let before = ready.log.len();
        apply_mode(&mut ready, GPU_I2C_PORT, nameplate, MODE_CUSTOM).expect("mode");
        assert_eq!(
            ready.log[before],
            (
                nameplate.address,
                Op::Write {
                    register: REG_MODE,
                    value: MODE_CUSTOM
                }
            )
        );
        let before_save = ready.log.len();
        save_settings(&mut ready, GPU_I2C_PORT, nameplate).expect("save");
        assert_eq!(ready.log.len(), before_save);
        assert!(matches!(
            save_settings(&mut ready, 0, nameplate),
            Err(Error::Port(1))
        ));
    }
}
