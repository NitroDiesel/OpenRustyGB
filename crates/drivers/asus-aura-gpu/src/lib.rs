//! ASUS Aura GPU lighting (native `AsusAuraGPUController`).
//!
//! Registers are `SMBus` byte-data pairs (`i2c_smbus_read_byte_data` /
//! `i2c_smbus_write_byte_data`). Off and Direct both write static mode `01`.
//! `SaveOnlyApplies` returns false for every subsystem, including Vega 64
//! Strix, so a color or mode update does not write the apply register.
//! This crate does not open `SMBus`.

#![forbid(unsafe_code)]

mod detectors;

pub use detectors::{DETECTORS, Detector};
use openrustygb_domain::Rgb8;

pub const REG_RED: u8 = 0x04;
pub const REG_GREEN: u8 = 0x05;
pub const REG_BLUE: u8 = 0x06;
pub const REG_MODE: u8 = 0x07;
pub const REG_SYNC: u8 = 0x0C;
pub const REG_APPLY: u8 = 0x0E;
pub const APPLY_VALUE: u8 = 0x01;

pub const MODE_OFF: u8 = 0;
pub const MODE_STATIC: u8 = 1;
pub const MODE_BREATHING: u8 = 2;
pub const MODE_FLASHING: u8 = 3;
pub const MODE_SPECTRUM_CYCLE: u8 = 4;
pub const MODE_DIRECT: u8 = 5;

pub const MAGIC_HIGH_REG: u8 = 0x20;
pub const MAGIC_LOW_REG: u8 = 0x21;
pub const MAGIC: u16 = 0x1589;

pub const AMD_GPU_VENDOR: u16 = 0x1002;
pub const NVIDIA_VENDOR: u16 = 0x10DE;
pub const ASUS_SUB_VENDOR: u16 = 0x1043;
pub const VEGA64_STRIX: u16 = 0x04C4;

/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR` (`1 << 5`).
pub const MODE_FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_MANUAL_SAVE` (`1 << 8`).
pub const MODE_FLAG_MANUAL_SAVE: u32 = 1 << 8;

pub const VENDOR: &str = "ASUS";
pub const DESCRIPTION: &str = "ASUS Aura GPU Device";
pub const ZONE_NAME: &str = "GPU";
pub const LED_NAME: &str = "GPU";

/// Linux and Windows bus names from `is_amd_gpu_i2c_bus`. The name must start
/// with one of these strings.
pub const AMD_GPU_I2C_NAMES: [&str; 3] = [
    "AMD ADL",
    "AMDGPU DM i2c OEM bus",
    "AMDGPU i2c bit bus OEM 0x97",
];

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

#[must_use]
pub fn matching_detectors(ids: PciIds) -> Vec<&'static Detector> {
    DETECTORS.iter().filter(|row| row.matches(ids)).collect()
}

#[must_use]
pub fn match_detector(ids: PciIds) -> Option<&'static Detector> {
    DETECTORS.iter().find(|row| row.matches(ids))
}

#[must_use]
pub fn amd_gpu_i2c_bus(device_name: &str) -> bool {
    AMD_GPU_I2C_NAMES
        .iter()
        .any(|name| device_name.starts_with(name))
}

/// Native `SaveOnlyApplies`.
///
/// Vega 64 Strix (`0x04C4`) returns false. Every other subsystem device also
/// returns false, so live updates never write the apply register.
#[must_use]
pub const fn save_only_applies(_subsystem_device: u16) -> bool {
    false
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteData {
    pub register: u8,
    pub value: u8,
}

#[must_use]
pub const fn color_writes(color: Rgb8) -> [ByteData; 3] {
    [
        ByteData {
            register: REG_RED,
            value: color.r,
        },
        ByteData {
            register: REG_GREEN,
            value: color.g,
        },
        ByteData {
            register: REG_BLUE,
            value: color.b,
        },
    ]
}

#[must_use]
pub fn color_updates(colors: &[Rgb8]) -> Vec<ByteData> {
    let mut writes = Vec::new();
    for color in colors {
        writes.extend(color_writes(*color));
    }
    writes
}

#[must_use]
pub const fn mode_write(mode: u8) -> ByteData {
    ByteData {
        register: REG_MODE,
        value: mode,
    }
}

#[must_use]
pub const fn save_write() -> ByteData {
    ByteData {
        register: REG_APPLY,
        value: APPLY_VALUE,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuraMode {
    Direct,
    Off,
    Static,
    Breathing,
    Flashing,
    SpectrumCycle,
}

impl AuraMode {
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "direct" => Some(Self::Direct),
            "off" => Some(Self::Off),
            "static" => Some(Self::Static),
            "breathing" => Some(Self::Breathing),
            "flashing" => Some(Self::Flashing),
            "spectrum-cycle" => Some(Self::SpectrumCycle),
            _ => None,
        }
    }

    /// Bytes `DeviceUpdateMode` sends. Off also clears the color. Direct and
    /// Static both store mode `01`.
    #[must_use]
    pub fn updates(self) -> Vec<ByteData> {
        match self {
            Self::Off => {
                let mut writes = color_writes(Rgb8::BLACK).to_vec();
                writes.push(mode_write(MODE_STATIC));
                writes
            }
            Self::Direct | Self::Static => vec![mode_write(MODE_STATIC)],
            Self::Breathing => vec![mode_write(MODE_BREATHING)],
            Self::Flashing => vec![mode_write(MODE_FLASHING)],
            Self::SpectrumCycle => vec![mode_write(MODE_SPECTRUM_CYCLE)],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    pub name: &'static str,
    pub value: u8,
    pub flags: u32,
    pub per_led_color: bool,
}

/// Modes in native push order. Save flags are present because
/// [`save_only_applies`] is false. Direct does not receive that flag.
pub const MODES: [ModeSpec; 6] = [
    ModeSpec {
        name: "Direct",
        value: MODE_DIRECT,
        flags: MODE_FLAG_HAS_PER_LED_COLOR,
        per_led_color: true,
    },
    ModeSpec {
        name: "Off",
        value: MODE_OFF,
        flags: MODE_FLAG_MANUAL_SAVE,
        per_led_color: false,
    },
    ModeSpec {
        name: "Static",
        value: MODE_STATIC,
        flags: MODE_FLAG_HAS_PER_LED_COLOR | MODE_FLAG_MANUAL_SAVE,
        per_led_color: true,
    },
    ModeSpec {
        name: "Breathing",
        value: MODE_BREATHING,
        flags: MODE_FLAG_HAS_PER_LED_COLOR | MODE_FLAG_MANUAL_SAVE,
        per_led_color: true,
    },
    ModeSpec {
        name: "Flashing",
        value: MODE_FLASHING,
        flags: MODE_FLAG_HAS_PER_LED_COLOR | MODE_FLAG_MANUAL_SAVE,
        per_led_color: true,
    },
    ModeSpec {
        name: "Spectrum Cycle",
        value: MODE_SPECTRUM_CYCLE,
        flags: MODE_FLAG_MANUAL_SAVE,
        per_led_color: false,
    },
];

/// `GetDeviceMode`. A static register becomes Direct when the direct flag is
/// set. An unknown register leaves `previous` unchanged.
#[must_use]
pub fn resolve_active_mode(previous: usize, register: u8, direct: bool) -> usize {
    let dev_mode = if register == MODE_STATIC && direct {
        MODE_DIRECT
    } else {
        register
    };
    MODES
        .iter()
        .position(|mode| mode.value == dev_mode)
        .unwrap_or(previous)
}

/// Byte-data `SMBus` bus. This is not send-byte.
pub trait AuraBus {
    type Error;

    /// # Errors
    ///
    /// Returns the bus error when the byte-data write fails.
    fn write_byte_data(&mut self, address: u8, register: u8, value: u8) -> Result<(), Self::Error>;

    /// # Errors
    ///
    /// Returns the bus error when the byte-data read fails.
    fn read_byte_data(&mut self, address: u8, register: u8) -> Result<u8, Self::Error>;
}

/// Sends every register. A failed transfer does not stop the remaining writes.
///
/// # Errors
///
/// Returns the first bus error after every write has been attempted.
pub fn send_writes<B: AuraBus>(
    bus: &mut B,
    address: u8,
    writes: &[ByteData],
) -> Result<(), B::Error> {
    let mut failure = None;
    for write in writes {
        if let Err(error) = bus.write_byte_data(address, write.register, write.value)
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

/// # Errors
///
/// Returns the first bus error after every color byte has been attempted.
/// An empty list performs no transfer and returns `Ok`.
pub fn apply_colors<B: AuraBus>(bus: &mut B, address: u8, colors: &[Rgb8]) -> Result<(), B::Error> {
    send_writes(bus, address, &color_updates(colors))
}

/// # Errors
///
/// Returns the first bus error after every mode byte has been attempted.
pub fn apply_mode<B: AuraBus>(bus: &mut B, address: u8, mode: AuraMode) -> Result<(), B::Error> {
    send_writes(bus, address, &mode.updates())
}

/// `DeviceSaveMode` writes only the apply register.
///
/// # Errors
///
/// Returns the bus error when that write fails.
pub fn apply_save<B: AuraBus>(bus: &mut B, address: u8) -> Result<(), B::Error> {
    send_writes(bus, address, &[save_write()])
}

fn magic_word(high: u8, low: u8) -> u16 {
    (u16::from(high) << 8) + u16::from(low)
}

/// Native `TestForAsusAuraGPUController`.
///
/// An AMD bus whose name does not start with a recognized GPU `I2C` name
/// returns false before either magic read. Both magic reads happen otherwise.
/// The word is `(high << 8) + low`, compared with `0x1589`.
#[must_use]
pub fn test_for_controller<B: AuraBus>(
    bus: &mut B,
    pci_vendor: u16,
    device_name: &str,
    address: u8,
) -> bool {
    if pci_vendor == AMD_GPU_VENDOR && !amd_gpu_i2c_bus(device_name) {
        return false;
    }
    let high = bus.read_byte_data(address, MAGIC_HIGH_REG);
    let low = bus.read_byte_data(address, MAGIC_LOW_REG);
    match (high, low) {
        (Ok(high_byte), Ok(low_byte)) => magic_word(high_byte, low_byte) == MAGIC,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AMD_GPU_VENDOR, ASUS_SUB_VENDOR, AuraBus, AuraMode, ByteData, DESCRIPTION, DETECTORS,
        LED_NAME, MAGIC, MODE_DIRECT, MODE_FLAG_HAS_PER_LED_COLOR, MODE_FLAG_MANUAL_SAVE,
        MODE_STATIC, MODES, NVIDIA_VENDOR, REG_APPLY, REG_SYNC, VEGA64_STRIX, VENDOR, ZONE_NAME,
        amd_gpu_i2c_bus, apply_colors, apply_mode, apply_save, color_writes, match_detector,
        resolve_active_mode, save_only_applies, save_write, test_for_controller,
    };
    use openrustygb_domain::Rgb8;

    struct FakeBus {
        ops: Vec<(u8, u8, u8)>,
        reads: Vec<(u8, Result<u8, &'static str>)>,
        fail_from: Option<usize>,
        writes: usize,
    }

    impl FakeBus {
        fn idle() -> Self {
            Self {
                ops: Vec::new(),
                reads: Vec::new(),
                fail_from: None,
                writes: 0,
            }
        }
    }

    impl AuraBus for FakeBus {
        type Error = &'static str;

        fn write_byte_data(
            &mut self,
            address: u8,
            register: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            let index = self.writes;
            self.writes += 1;
            self.ops.push((address, register, value));
            if self.fail_from.is_some_and(|start| index >= start) {
                Err("nack")
            } else {
                Ok(())
            }
        }

        fn read_byte_data(&mut self, address: u8, register: u8) -> Result<u8, Self::Error> {
            self.ops.push((address, register, 0));
            self.reads
                .iter()
                .find(|(reg, _)| *reg == register)
                .map_or(Err("short"), |(_, value)| *value)
        }
    }

    fn ids(vendor: u16, device: u16, subsystem_device: u16) -> super::PciIds {
        super::PciIds {
            vendor,
            device,
            subsystem_vendor: ASUS_SUB_VENDOR,
            subsystem_device,
        }
    }

    fn registers(writes: &[ByteData]) -> Vec<u8> {
        writes.iter().map(|write| write.register).collect()
    }

    #[test]
    fn packets_skip_apply_and_continue_after_nack() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        assert_eq!(
            color_writes(color),
            [
                ByteData {
                    register: 0x04,
                    value: 0x11
                },
                ByteData {
                    register: 0x05,
                    value: 0x22
                },
                ByteData {
                    register: 0x06,
                    value: 0x33
                },
            ]
        );
        assert!(!registers(color_writes(color).as_slice()).contains(&REG_APPLY));
        assert!(!registers(color_writes(color).as_slice()).contains(&REG_SYNC));
        assert_eq!(AuraMode::Direct.updates(), AuraMode::Static.updates());
        assert_eq!(
            AuraMode::Direct.updates(),
            vec![ByteData {
                register: 0x07,
                value: MODE_STATIC
            }]
        );
        assert_eq!(
            AuraMode::Off.updates(),
            vec![
                ByteData {
                    register: 0x04,
                    value: 0
                },
                ByteData {
                    register: 0x05,
                    value: 0
                },
                ByteData {
                    register: 0x06,
                    value: 0
                },
                ByteData {
                    register: 0x07,
                    value: MODE_STATIC
                },
            ]
        );
        assert_eq!(AuraMode::Breathing.updates()[0].value, 2);
        assert_eq!(AuraMode::Flashing.updates()[0].value, 3);
        assert_eq!(AuraMode::SpectrumCycle.updates()[0].value, 4);
        assert_eq!(save_write().register, REG_APPLY);
        assert_eq!(save_write().value, 0x01);
        assert!(AuraMode::from_name("cycle").is_none());
        assert!(!save_only_applies(VEGA64_STRIX));
        assert!(!save_only_applies(0));
        assert_eq!(MODES[0].flags, MODE_FLAG_HAS_PER_LED_COLOR);
        assert_eq!(MODES[0].value, MODE_DIRECT);
        assert_eq!(MODES[1].flags, MODE_FLAG_MANUAL_SAVE);
        assert_eq!(
            MODES[2].flags,
            MODE_FLAG_HAS_PER_LED_COLOR | MODE_FLAG_MANUAL_SAVE
        );
        assert_eq!(MODES[5].flags, MODE_FLAG_MANUAL_SAVE);
        assert!(!MODES[5].per_led_color);
        assert_eq!(VENDOR, "ASUS");
        assert_eq!(DESCRIPTION, "ASUS Aura GPU Device");
        assert_eq!(ZONE_NAME, "GPU");
        assert_eq!(LED_NAME, "GPU");
        assert_eq!(resolve_active_mode(4, MODE_STATIC, false), 2);
        assert_eq!(resolve_active_mode(4, MODE_STATIC, true), 0);
        assert_eq!(resolve_active_mode(4, 0, false), 1);
        assert_eq!(resolve_active_mode(4, MODE_DIRECT, false), 0);
        assert_eq!(resolve_active_mode(4, 9, false), 4);

        let mut bus = FakeBus {
            fail_from: Some(0),
            ..FakeBus::idle()
        };
        assert_eq!(apply_colors(&mut bus, 0x29, &[color]).unwrap_err(), "nack");
        assert_eq!(bus.ops.len(), 3);
        let mut empty = FakeBus::idle();
        assert!(apply_colors(&mut empty, 0x29, &[]).is_ok());
        assert_eq!(empty.ops, []);
        let mut two = FakeBus::idle();
        assert!(apply_colors(&mut two, 0x2A, &[color, color]).is_ok());
        assert_eq!(two.ops.len(), 6);
        let mut off = FakeBus {
            fail_from: Some(0),
            ..FakeBus::idle()
        };
        assert_eq!(
            apply_mode(&mut off, 0x29, AuraMode::Off).unwrap_err(),
            "nack"
        );
        assert_eq!(off.ops.len(), 4);
        let mut saved = FakeBus::idle();
        assert!(apply_save(&mut saved, 0x29).is_ok());
        assert_eq!(saved.ops, vec![(0x29, REG_APPLY, 0x01)]);
    }

    #[test]
    fn matcher_accepts_nvidia_and_amd_rows() {
        assert_eq!(DETECTORS.len(), 77);
        assert_eq!(
            DETECTORS
                .iter()
                .filter(|row| row.vendor == NVIDIA_VENDOR)
                .count(),
            60
        );
        assert_eq!(
            DETECTORS
                .iter()
                .filter(|row| row.vendor == AMD_GPU_VENDOR)
                .count(),
            17
        );
        assert!(
            DETECTORS
                .iter()
                .all(|row| row.subsystem_vendor == ASUS_SUB_VENDOR)
        );
        assert_eq!(
            DETECTORS.iter().filter(|row| row.address == 0x29).count(),
            33
        );
        assert_eq!(
            DETECTORS.iter().filter(|row| row.address == 0x2A).count(),
            44
        );

        let gtx = match_detector(ids(NVIDIA_VENDOR, 0x1C81, 0x85D8)).unwrap();
        assert_eq!(gtx.name, "ASUS ROG STRIX GeForce GTX 1050 Gaming OC");
        assert_eq!(gtx.address, 0x29);
        let vega = match_detector(ids(AMD_GPU_VENDOR, 0x687F, VEGA64_STRIX)).unwrap();
        assert_eq!(vega.name, "ASUS ROG STRIX Radeon Vega 64");
        assert_eq!(vega.address, 0x29);
        let tuf = match_detector(ids(NVIDIA_VENDOR, 0x2489, 0x87C6)).unwrap();
        assert_eq!(tuf.name, "ASUS TUF GeForce RTX 3060 Ti Gaming OC");
        assert_eq!(tuf.address, 0x2A);
        assert!(match_detector(ids(0x1458, 0x1C81, 0x85D8)).is_none());
        assert!(match_detector(ids(NVIDIA_VENDOR, 0x0001, 0x0001)).is_none());
        assert_eq!(
            match_detector(ids(AMD_GPU_VENDOR, 0x731F, 0x05C3))
                .unwrap()
                .name,
            "ASUS ROG STRIX Radeon RX 5700 XT Gaming OC"
        );
    }

    #[test]
    fn identity_reads_magic_only_on_a_usable_bus() {
        assert!(amd_gpu_i2c_bus("AMD ADL"));
        assert!(amd_gpu_i2c_bus("AMDGPU DM i2c OEM bus"));
        assert!(amd_gpu_i2c_bus("AMDGPU i2c bit bus OEM 0x97 tail"));
        assert!(!amd_gpu_i2c_bus("xAMD ADL"));
        assert!(!amd_gpu_i2c_bus("AMDGPU DM aux"));

        let mut blocked = FakeBus::idle();
        assert!(!test_for_controller(
            &mut blocked,
            AMD_GPU_VENDOR,
            "AMDGPU SMU",
            0x29
        ));
        assert_eq!(blocked.ops, []);

        let mut magic = FakeBus {
            reads: vec![(0x20, Ok(0x15)), (0x21, Ok(0x89))],
            ..FakeBus::idle()
        };
        assert!(test_for_controller(
            &mut magic,
            AMD_GPU_VENDOR,
            "AMD ADL",
            0x29
        ));
        assert_eq!(magic.ops.len(), 2);
        assert_eq!(MAGIC, 0x1589);

        let mut nvidia = FakeBus {
            reads: vec![(0x20, Ok(0x15)), (0x21, Ok(0x89))],
            ..FakeBus::idle()
        };
        assert!(test_for_controller(
            &mut nvidia,
            NVIDIA_VENDOR,
            "NVIDIA i2c adapter",
            0x2A
        ));

        let mut wrong = FakeBus {
            reads: vec![(0x20, Ok(0x15)), (0x21, Ok(0x88))],
            ..FakeBus::idle()
        };
        assert!(!test_for_controller(
            &mut wrong,
            NVIDIA_VENDOR,
            "ignored",
            0x29
        ));
        assert_eq!(wrong.ops.len(), 2);

        let mut broken = FakeBus {
            reads: vec![(0x20, Err("nack")), (0x21, Ok(0x89))],
            ..FakeBus::idle()
        };
        assert!(!test_for_controller(
            &mut broken,
            NVIDIA_VENDOR,
            "ignored",
            0x29
        ));
        assert_eq!(broken.ops.len(), 2);
    }
}
