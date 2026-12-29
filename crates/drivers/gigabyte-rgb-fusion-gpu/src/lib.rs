//! Gigabyte RGB Fusion GPU lighting (native `GigabyteRGBFusionGPUController`).
//!
//! Commands are `SMBus` send-byte and receive-byte transfers
//! (`i2c_smbus_write_byte` / `i2c_smbus_read_byte`), not byte-data pairs.
//! Address `0x62` pads every command with four extra `0x00` bytes. Address
//! `0x48` forces the identity check to pass after the reads. This crate does
//! not open `SMBus`.

#![forbid(unsafe_code)]

mod detectors;

use std::fmt;

pub use detectors::{DETECTORS, Detector};
use openrustygb_domain::Rgb8;

pub const REG_COLOR: u8 = 0x40;
pub const REG_MODE: u8 = 0x88;
pub const REG_SAVE: u8 = 0xAA;
pub const PAD_ADDRESS: u8 = 0x62;
pub const FORCE_PASS_ADDRESS: u8 = 0x48;
pub const IDENTITY_COMMAND: u8 = 0xAB;

pub const MODE_STATIC: u8 = 0x01;
pub const MODE_BREATHING: u8 = 0x02;
pub const MODE_FLASHING: u8 = 0x04;
pub const MODE_DUAL_FLASHING: u8 = 0x08;
pub const MODE_COLOR_CYCLE: u8 = 0x10;
pub const MODE_SPECTRUM_CYCLE: u8 = 0x11;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED` (`1 << 0`).
pub const MODE_FLAG_HAS_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_BRIGHTNESS` (`1 << 4`).
pub const MODE_FLAG_HAS_BRIGHTNESS: u32 = 1 << 4;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR` (`1 << 5`).
pub const MODE_FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_MANUAL_SAVE` (`1 << 8`).
pub const MODE_FLAG_MANUAL_SAVE: u32 = 1 << 8;

/// Native Color Cycle `mode.value` before the `unsigned char` cast.
///
/// The controller ORs the brightness and manual-save flags into the value.
/// Brightness is `0x10`, the same bit as the color-cycle opcode, so the low
/// byte stays `0x10`. Manual save is `0x100` and the cast drops that high byte.
pub const COLOR_CYCLE_MODE_VALUE: u32 =
    widen(MODE_COLOR_CYCLE) | MODE_FLAG_HAS_BRIGHTNESS | MODE_FLAG_MANUAL_SAVE;

/// Low byte of [`COLOR_CYCLE_MODE_VALUE`], which is what `DeviceUpdateMode` sends.
pub const COLOR_CYCLE_WIRE: u8 = COLOR_CYCLE_MODE_VALUE.to_le_bytes()[0];

#[allow(clippy::cast_lossless)]
const fn widen(value: u8) -> u32 {
    value as u32
}

pub const SPEED_SLOWEST: u8 = 0x00;
pub const SPEED_NORMAL: u8 = 0x05;
pub const SPEED_FASTEST: u8 = 0x09;
pub const BRIGHTNESS_MIN: u8 = 0x00;
pub const BRIGHTNESS_MAX: u8 = 0x63;

pub const IDENTITY_VERSIONS: [u8; 4] = [0x10, 0x11, 0x12, 0x14];

pub const VENDOR: &str = "Gigabyte";
pub const DESCRIPTION: &str = "RGB Fusion GPU Device";
pub const ZONE_NAME: &str = "GPU Zone";
pub const LED_NAME: &str = "GPU LED";
pub const ACTIVE_MODE: usize = 0;

/// PCI ids compared by the detector. There is no GPU-port field.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciIds {
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
}

impl Detector {
    #[must_use]
    pub const fn matches(self, ids: PciIds) -> bool {
        self.vendor == ids.vendor
            && self.device == ids.device
            && self.subsystem_vendor == ids.subsystem_vendor
            && self.subsystem_device == ids.subsystem_device
    }
}

impl PciIds {
    #[must_use]
    pub const fn from_detector(detector: Detector) -> Self {
        Self {
            vendor: detector.vendor,
            device: detector.device,
            subsystem_vendor: detector.subsystem_vendor,
            subsystem_device: detector.subsystem_device,
        }
    }
}

/// Every registered row for these PCI ids, in registration order.
#[must_use]
pub fn matching_detectors(ids: PciIds) -> Vec<&'static Detector> {
    DETECTORS.iter().filter(|row| row.matches(ids)).collect()
}

/// First registered row for these PCI ids.
#[must_use]
pub fn match_detector(ids: PciIds) -> Option<&'static Detector> {
    DETECTORS.iter().find(|row| row.matches(ids))
}

#[must_use]
pub const fn pads_address(address: u8) -> bool {
    address == PAD_ADDRESS
}

fn with_pad(address: u8, mut bytes: Vec<u8>) -> Vec<u8> {
    if pads_address(address) {
        bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    }
    bytes
}

/// `SetColor`: register `0x40`, then red, green, blue.
#[must_use]
pub fn color_bytes(address: u8, color: Rgb8) -> Vec<u8> {
    with_pad(address, vec![REG_COLOR, color.r, color.g, color.b])
}

/// `SetMode`: register `0x88`, then mode, speed, and brightness.
///
/// Speed and brightness are stored as given. The metadata range is not a clamp.
#[must_use]
pub fn mode_bytes(address: u8, mode: u8, speed: u8, brightness: u8) -> Vec<u8> {
    with_pad(address, vec![REG_MODE, mode, speed, brightness])
}

/// `Save`: register `0xAA`, then three zero bytes.
#[must_use]
pub fn save_bytes(address: u8) -> Vec<u8> {
    with_pad(address, vec![REG_SAVE, 0x00, 0x00, 0x00])
}

/// `DeviceSaveMode` sends `SetMode` and then `Save`.
#[must_use]
pub fn save_mode_bytes(address: u8, mode: u8, speed: u8, brightness: u8) -> Vec<u8> {
    let mut bytes = mode_bytes(address, mode, speed, brightness);
    bytes.extend(save_bytes(address));
    bytes
}

/// UI mode copied from `RGBController_RGBFusionGPU`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    pub name: &'static str,
    pub value: u32,
    pub wire: u8,
    pub flags: u32,
    pub speed_min: u8,
    pub speed_max: u8,
    pub speed: u8,
    pub brightness_min: u8,
    pub brightness_max: u8,
    pub brightness: u8,
    pub per_led_color: bool,
}

#[allow(clippy::too_many_arguments)]
const fn mode_spec(
    name: &'static str,
    value: u32,
    wire: u8,
    flags: u32,
    speed_min: u8,
    speed_max: u8,
    speed: u8,
    brightness_min: u8,
    brightness_max: u8,
    brightness: u8,
    per_led_color: bool,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        wire,
        flags,
        speed_min,
        speed_max,
        speed,
        brightness_min,
        brightness_max,
        brightness,
        per_led_color,
    }
}

/// Modes in native push order. Index 0 is Direct, the initial active mode.
pub const MODES: [ModeSpec; 6] = [
    mode_spec(
        "Direct",
        widen(MODE_STATIC),
        MODE_STATIC,
        MODE_FLAG_HAS_PER_LED_COLOR | MODE_FLAG_HAS_BRIGHTNESS | MODE_FLAG_MANUAL_SAVE,
        0,
        0,
        0,
        BRIGHTNESS_MIN,
        BRIGHTNESS_MAX,
        BRIGHTNESS_MAX,
        true,
    ),
    mode_spec(
        "Breathing",
        widen(MODE_BREATHING),
        MODE_BREATHING,
        MODE_FLAG_HAS_SPEED
            | MODE_FLAG_HAS_PER_LED_COLOR
            | MODE_FLAG_HAS_BRIGHTNESS
            | MODE_FLAG_MANUAL_SAVE,
        SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_NORMAL,
        BRIGHTNESS_MIN,
        BRIGHTNESS_MAX,
        BRIGHTNESS_MAX,
        true,
    ),
    mode_spec(
        "Flashing",
        widen(MODE_FLASHING),
        MODE_FLASHING,
        MODE_FLAG_HAS_SPEED
            | MODE_FLAG_HAS_PER_LED_COLOR
            | MODE_FLAG_HAS_BRIGHTNESS
            | MODE_FLAG_MANUAL_SAVE,
        SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_NORMAL,
        BRIGHTNESS_MIN,
        BRIGHTNESS_MAX,
        BRIGHTNESS_MAX,
        true,
    ),
    mode_spec(
        "Dual Flashing",
        widen(MODE_DUAL_FLASHING),
        MODE_DUAL_FLASHING,
        MODE_FLAG_HAS_SPEED
            | MODE_FLAG_HAS_PER_LED_COLOR
            | MODE_FLAG_HAS_BRIGHTNESS
            | MODE_FLAG_MANUAL_SAVE,
        SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_NORMAL,
        BRIGHTNESS_MIN,
        BRIGHTNESS_MAX,
        BRIGHTNESS_MAX,
        true,
    ),
    mode_spec(
        "Color Cycle",
        COLOR_CYCLE_MODE_VALUE,
        COLOR_CYCLE_WIRE,
        MODE_FLAG_HAS_SPEED,
        SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_NORMAL,
        0,
        0,
        0,
        false,
    ),
    mode_spec(
        "Spectrum Cycle",
        widen(MODE_SPECTRUM_CYCLE),
        MODE_SPECTRUM_CYCLE,
        MODE_FLAG_HAS_SPEED | MODE_FLAG_HAS_BRIGHTNESS | MODE_FLAG_MANUAL_SAVE,
        SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_NORMAL,
        BRIGHTNESS_MIN,
        BRIGHTNESS_MAX,
        BRIGHTNESS_MAX,
        false,
    ),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FusionMode {
    Direct,
    Breathing,
    Flashing,
    DualFlashing,
    ColorCycle,
    SpectrumCycle,
}

impl FusionMode {
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "direct" => Some(Self::Direct),
            "breathing" => Some(Self::Breathing),
            "flashing" => Some(Self::Flashing),
            "dual-flashing" => Some(Self::DualFlashing),
            "color-cycle" => Some(Self::ColorCycle),
            "spectrum-cycle" => Some(Self::SpectrumCycle),
            _ => None,
        }
    }

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Direct => 0,
            Self::Breathing => 1,
            Self::Flashing => 2,
            Self::DualFlashing => 3,
            Self::ColorCycle => 4,
            Self::SpectrumCycle => 5,
        }
    }

    #[must_use]
    pub const fn spec(self) -> &'static ModeSpec {
        &MODES[self.index()]
    }

    #[must_use]
    pub const fn wire(self) -> u8 {
        self.spec().wire
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    ColorCount(usize),
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "RGB Fusion GPU color update requires 1 color, got {count}"
                )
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
            Self::Bus(error) => write!(formatter, "RGB Fusion GPU SMBus transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

/// Send-byte / receive-byte bus. This is not `write_byte_data`.
pub trait FusionByteBus {
    type Error;

    /// # Errors
    ///
    /// Returns the bus error when the send-byte fails.
    fn write_byte(&mut self, address: u8, value: u8) -> Result<(), Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the receive-byte fails.
    fn read_byte(&mut self, address: u8) -> Result<u8, Self::Error>;
}

/// Sends every byte. A failed transfer does not stop the remaining bytes.
///
/// # Errors
///
/// Returns the first bus error after every byte has been attempted.
pub fn send_bytes<B: FusionByteBus>(
    bus: &mut B,
    address: u8,
    bytes: &[u8],
) -> Result<(), B::Error> {
    let mut failure = None;
    for value in bytes {
        if let Err(error) = bus.write_byte(address, *value)
            && failure.is_none()
        {
            failure = Some(error);
        }
    }
    match failure {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// One LED color. The native `colors[0]` read is undefined when the list is empty.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` does not hold one color.
/// No bus transfer is started.
pub fn apply_color<B: FusionByteBus>(
    bus: &mut B,
    address: u8,
    colors: &[Rgb8],
) -> Result<(), Error<B::Error>> {
    let color = match colors {
        [color] => *color,
        _ => return Err(Error::Prepare(PrepareError::ColorCount(colors.len()))),
    };
    send_bytes(bus, address, &color_bytes(address, color)).map_err(Error::Bus)
}

/// # Errors
///
/// Returns the first bus error after every mode byte has been attempted.
pub fn apply_mode<B: FusionByteBus>(
    bus: &mut B,
    address: u8,
    mode: u8,
    speed: u8,
    brightness: u8,
) -> Result<(), B::Error> {
    send_bytes(bus, address, &mode_bytes(address, mode, speed, brightness))
}

/// `DeviceSaveMode`: mode bytes, then save bytes, including across a failed write.
///
/// # Errors
///
/// Returns the first bus error after every byte has been attempted.
pub fn apply_save_mode<B: FusionByteBus>(
    bus: &mut B,
    address: u8,
    mode: u8,
    speed: u8,
    brightness: u8,
) -> Result<(), B::Error> {
    send_bytes(
        bus,
        address,
        &save_mode_bytes(address, mode, speed, brightness),
    )
}

/// Native `TestForGigabyteRGBFusionGPUController`.
///
/// The first `0xAB` send must succeed or the check stops. Later failures are
/// ignored. Four receive-bytes always follow a successful prefix. Address
/// `0x48` passes after those reads even when the received bytes do not.
#[must_use]
pub fn test_for_controller<B: FusionByteBus>(bus: &mut B, address: u8) -> bool {
    if bus.write_byte(address, IDENTITY_COMMAND).is_err() {
        return false;
    }
    for _ in 0..3 {
        drop(bus.write_byte(address, 0x00));
    }
    if pads_address(address) {
        for _ in 0..4 {
            drop(bus.write_byte(address, 0x00));
        }
    }
    let first = bus.read_byte(address).ok();
    let second = bus.read_byte(address).ok();
    drop(bus.read_byte(address));
    drop(bus.read_byte(address));
    let mut pass = first == Some(IDENTITY_COMMAND);
    if !second.is_some_and(|byte| IDENTITY_VERSIONS.contains(&byte)) {
        pass = false;
    }
    if address == FORCE_PASS_ADDRESS {
        pass = true;
    }
    pass
}

#[cfg(test)]
mod tests {
    use super::{
        ACTIVE_MODE, BRIGHTNESS_MAX, COLOR_CYCLE_MODE_VALUE, COLOR_CYCLE_WIRE, DESCRIPTION,
        DETECTORS, Error, FORCE_PASS_ADDRESS, FusionByteBus, FusionMode, IDENTITY_COMMAND,
        IDENTITY_VERSIONS, LED_NAME, MODE_FLAG_HAS_BRIGHTNESS, MODE_FLAG_HAS_SPEED,
        MODE_FLAG_MANUAL_SAVE, MODE_STATIC, MODES, PAD_ADDRESS, PciIds, PrepareError, VENDOR,
        ZONE_NAME, apply_color, apply_save_mode, color_bytes, match_detector, matching_detectors,
        mode_bytes, save_bytes, save_mode_bytes, test_for_controller,
    };
    use openrustygb_domain::Rgb8;

    #[derive(Clone, Debug, Eq, PartialEq)]
    enum BusOp {
        Write { address: u8, value: u8 },
        Read { address: u8 },
    }

    struct FakeBus {
        ops: Vec<BusOp>,
        fail_from: Option<usize>,
        writes: usize,
        reads: Vec<Result<u8, &'static str>>,
        read_at: usize,
    }

    impl FakeBus {
        fn idle() -> Self {
            Self {
                ops: Vec::new(),
                fail_from: None,
                writes: 0,
                reads: Vec::new(),
                read_at: 0,
            }
        }

        fn with_reads(reads: Vec<Result<u8, &'static str>>) -> Self {
            Self {
                reads,
                ..Self::idle()
            }
        }

        fn values(&self) -> Vec<u8> {
            self.ops
                .iter()
                .filter_map(|op| match op {
                    BusOp::Write { value, .. } => Some(*value),
                    BusOp::Read { .. } => None,
                })
                .collect()
        }
    }

    impl FusionByteBus for FakeBus {
        type Error = &'static str;

        fn write_byte(&mut self, address: u8, value: u8) -> Result<(), Self::Error> {
            let index = self.writes;
            self.writes += 1;
            self.ops.push(BusOp::Write { address, value });
            if self.fail_from.is_some_and(|start| index >= start) {
                Err("nack")
            } else {
                Ok(())
            }
        }

        fn read_byte(&mut self, address: u8) -> Result<u8, Self::Error> {
            self.ops.push(BusOp::Read { address });
            let result = self
                .reads
                .get(self.read_at)
                .copied()
                .unwrap_or(Err("short"));
            self.read_at += 1;
            result
        }
    }

    fn ids(vendor: u16, device: u16, subsystem_vendor: u16, subsystem_device: u16) -> PciIds {
        PciIds {
            vendor,
            device,
            subsystem_vendor,
            subsystem_device,
        }
    }

    #[test]
    fn packets_keep_native_bytes_and_continue_after_nack() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(color_bytes(0x47, color), vec![0x40, 0x11, 0x22, 0x33]);
        assert_eq!(
            color_bytes(PAD_ADDRESS, color),
            vec![0x40, 0x11, 0x22, 0x33, 0x00, 0x00, 0x00, 0x00]
        );
        assert_eq!(
            mode_bytes(0x47, MODE_STATIC, 0x20, 0xFF),
            vec![0x88, 0x01, 0x20, 0xFF]
        );
        assert_eq!(
            mode_bytes(PAD_ADDRESS, 0x02, 0x05, BRIGHTNESS_MAX),
            vec![0x88, 0x02, 0x05, 0x63, 0x00, 0x00, 0x00, 0x00]
        );
        assert_eq!(save_bytes(0x47), vec![0xAA, 0x00, 0x00, 0x00]);
        assert_eq!(
            save_bytes(PAD_ADDRESS),
            vec![0xAA, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
        assert_eq!(COLOR_CYCLE_MODE_VALUE, 0x0000_0110);
        assert_eq!(COLOR_CYCLE_MODE_VALUE.to_le_bytes()[1], 0x01);
        assert_eq!(COLOR_CYCLE_WIRE, 0x10);
        assert_eq!(MODE_FLAG_HAS_BRIGHTNESS, 0x10);
        assert_eq!(MODE_FLAG_MANUAL_SAVE, 0x0000_0100);
        assert_eq!(FusionMode::from_name("color-cycle").unwrap().wire(), 0x10);
        assert_eq!(FusionMode::from_name("direct").unwrap().wire(), MODE_STATIC);
        assert_eq!(
            FusionMode::from_name("spectrum-cycle").unwrap().wire(),
            0x11
        );
        assert!(FusionMode::from_name("static").is_none());
        assert_eq!(MODES[4].flags, MODE_FLAG_HAS_SPEED);
        assert_eq!(MODES[4].brightness, 0);
        assert_eq!(MODES[4].brightness_max, 0);
        assert_eq!(MODES[0].name, "Direct");
        assert_eq!(MODES[0].speed, 0);
        assert_eq!(MODES[0].brightness, BRIGHTNESS_MAX);
        assert_eq!(ACTIVE_MODE, 0);
        assert_eq!(VENDOR, "Gigabyte");
        assert_eq!(DESCRIPTION, "RGB Fusion GPU Device");
        assert_eq!(ZONE_NAME, "GPU Zone");
        assert_eq!(LED_NAME, "GPU LED");
        let mut saved = mode_bytes(PAD_ADDRESS, COLOR_CYCLE_WIRE, SPEED_SENT, 0);
        saved.extend(save_bytes(PAD_ADDRESS));
        assert_eq!(
            save_mode_bytes(PAD_ADDRESS, COLOR_CYCLE_WIRE, SPEED_SENT, 0),
            saved
        );

        let mut bus = FakeBus {
            fail_from: Some(0),
            ..FakeBus::idle()
        };
        let error = apply_color(&mut bus, 0x47, &[color]).unwrap_err();
        assert!(matches!(error, Error::Bus("nack")));
        assert_eq!(bus.values(), color_bytes(0x47, color));

        let mut wide = FakeBus {
            fail_from: Some(0),
            ..FakeBus::idle()
        };
        let error = apply_save_mode(&mut wide, PAD_ADDRESS, COLOR_CYCLE_WIRE, 0x05, 0).unwrap_err();
        assert_eq!(error, "nack");
        assert_eq!(
            wide.values(),
            save_mode_bytes(PAD_ADDRESS, COLOR_CYCLE_WIRE, 0x05, 0)
        );

        let mut empty = FakeBus::idle();
        let error = apply_color(&mut empty, 0x47, &[]).unwrap_err();
        assert!(matches!(error, Error::Prepare(PrepareError::ColorCount(0))));
        assert_eq!(empty.ops, []);
        let error = apply_color(&mut empty, 0x47, &[color, color]).unwrap_err();
        assert!(matches!(error, Error::Prepare(PrepareError::ColorCount(2))));
        assert_eq!(empty.ops, []);
    }

    const SPEED_SENT: u8 = 0x05;

    #[test]
    fn matcher_is_first_row_and_rejects_other_cards() {
        assert_eq!(DETECTORS.len(), 88);
        assert!(DETECTORS.iter().all(|row| row.vendor == 0x10DE));
        assert!(DETECTORS.iter().all(|row| row.subsystem_vendor == 0x1458));
        assert_eq!(
            DETECTORS
                .iter()
                .filter(|row| row.address == PAD_ADDRESS)
                .count(),
            12
        );

        let gtx1050 = match_detector(ids(0x10DE, 0x1C81, 0x1458, 0x372B)).unwrap();
        assert_eq!(gtx1050.name, "Gigabyte GTX 1050 G1 Gaming");
        assert_eq!(gtx1050.address, 0x47);

        let ti = ids(0x10DE, 0x1C82, 0x1458, 0x372A);
        assert_eq!(
            match_detector(ti).unwrap().name,
            "Gigabyte GeForce GTX 1050 Ti G1 Gaming Rev A1"
        );
        assert_eq!(match_detector(ti).unwrap().address, 0x47);
        let ti_rows = matching_detectors(ti);
        assert_eq!(ti_rows.len(), 2);
        assert_eq!(ti_rows[1].address, FORCE_PASS_ADDRESS);
        assert_eq!(ti_rows[1].name, "Gigabyte GeForce GTX 1050 Ti G1 Gaming");

        let super_oc = ids(0x10DE, 0x1E84, 0x1458, 0x4008);
        let super_rows = matching_detectors(super_oc);
        assert_eq!(super_rows.len(), 2);
        assert_eq!(super_rows[0].address, 0x47);
        assert_eq!(super_rows[1].address, 0x55);
        assert_eq!(match_detector(super_oc).unwrap().address, 0x47);

        let gaming_a = match_detector(ids(0x10DE, 0x1F02, 0x1458, 0x37AD)).unwrap();
        let gaming_b = match_detector(ids(0x10DE, 0x1F07, 0x1458, 0x37AD)).unwrap();
        assert_eq!(gaming_a.name, "Gigabyte GeForce RTX 2070 Gaming OC");
        assert_eq!(gaming_b.name, gaming_a.name);
        assert_ne!(gaming_a.device, gaming_b.device);
        assert_eq!(
            matching_detectors(ids(0x10DE, 0x1F02, 0x1458, 0x37AD)).len(),
            1
        );

        let last = DETECTORS
            .iter()
            .find(|d| d.name == "Gigabyte GeForce RTX 4070 Ti SUPER EAGLE OC")
            .unwrap();
        assert_eq!(last.device, 0x2705);
        assert_eq!(last.address, 0x71);
        assert_eq!(
            match_detector(PciIds::from_detector(*last))
                .unwrap()
                .address,
            0x71
        );

        assert!(match_detector(ids(0x10DE, 0x1C81, 0x1043, 0x372B)).is_none());
        assert!(match_detector(ids(0x1002, 0x1C81, 0x1458, 0x372B)).is_none());
        assert!(match_detector(ids(0x10DE, 0x0000, 0x1458, 0x0000)).is_none());
        assert!(FusionMode::from_name("explosion").is_none());
    }

    #[test]
    fn identity_stops_on_the_first_nack_and_forces_address_48() {
        for version in IDENTITY_VERSIONS {
            let mut bus =
                FakeBus::with_reads(vec![Ok(IDENTITY_COMMAND), Ok(version), Ok(0), Ok(0)]);
            assert!(test_for_controller(&mut bus, 0x47));
            assert_eq!(bus.values(), vec![IDENTITY_COMMAND, 0x00, 0x00, 0x00]);
            assert_eq!(
                bus.ops
                    .iter()
                    .filter(|op| matches!(op, BusOp::Read { .. }))
                    .count(),
                4
            );
        }

        let mut wrong = FakeBus::with_reads(vec![Ok(IDENTITY_COMMAND), Ok(0x13), Ok(0), Ok(0)]);
        assert!(!test_for_controller(&mut wrong, 0x47));
        assert_eq!(wrong.read_at, 4);

        let mut echo = FakeBus::with_reads(vec![Ok(0x00), Ok(0x10), Ok(0), Ok(0)]);
        assert!(!test_for_controller(&mut echo, 0x47));
        assert_eq!(echo.read_at, 4);

        let mut forced = FakeBus::with_reads(vec![Ok(0x00), Ok(0x13), Err("nack"), Err("nack")]);
        assert!(test_for_controller(&mut forced, FORCE_PASS_ADDRESS));
        assert_eq!(forced.read_at, 4);
        assert_eq!(forced.values(), vec![IDENTITY_COMMAND, 0x00, 0x00, 0x00]);

        let mut wide = FakeBus::with_reads(vec![Ok(IDENTITY_COMMAND), Ok(0x14), Ok(1), Ok(2)]);
        assert!(test_for_controller(&mut wide, PAD_ADDRESS));
        assert_eq!(
            wide.values(),
            vec![IDENTITY_COMMAND, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
        );

        let mut dead = FakeBus {
            fail_from: Some(0),
            ..FakeBus::with_reads(vec![Ok(IDENTITY_COMMAND), Ok(0x10), Ok(0), Ok(0)])
        };
        assert!(!test_for_controller(&mut dead, FORCE_PASS_ADDRESS));
        assert_eq!(dead.ops.len(), 1);
        assert_eq!(dead.read_at, 0);

        let mut later = FakeBus {
            fail_from: Some(1),
            ..FakeBus::with_reads(vec![Ok(IDENTITY_COMMAND), Ok(0x11), Ok(0), Ok(0)])
        };
        assert!(test_for_controller(&mut later, 0x47));
        assert_eq!(later.values(), vec![IDENTITY_COMMAND, 0x00, 0x00, 0x00]);
        assert_eq!(later.read_at, 4);

        let mut broken_read = FakeBus::with_reads(vec![Err("nack"), Ok(0x10), Ok(0), Ok(0)]);
        assert!(!test_for_controller(&mut broken_read, 0x47));
        assert_eq!(broken_read.read_at, 4);
        let mut broken_forced =
            FakeBus::with_reads(vec![Err("nack"), Err("nack"), Err("nack"), Err("nack")]);
        assert!(test_for_controller(&mut broken_forced, FORCE_PASS_ADDRESS));
        assert_eq!(broken_forced.read_at, 4);
    }
}
