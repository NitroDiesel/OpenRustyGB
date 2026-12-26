//! MSI motherboard function LED (native `MSIFunctionLEDSuperIOController`).
//!
//! One board is supported. The DMI board name must equal
//! `X470 GAMING PRO CARBON (MS-7B78)` and the `NCT6795D` must answer at `0x4E`.
//! The LED has a fixed color and three modes in the low nibble of register
//! `0xE4` in logical device `0x12`. The update reads the chip ID again, keeps
//! the high nibble, verifies the write and restores the logical device.
//!
//! Ports accept only the four named [`Register`] values. This crate does not
//! open a Super I/O port.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription,
};

/// Registered detector name.
pub const DETECTOR: &str = "MSI Function LED Super-IO";
/// Vendor string.
pub const VENDOR: &str = "MSI";
/// Controller description.
pub const DESCRIPTION: &str = "MSI Function LED Super-IO";
/// Zone and LED name.
pub const LED_NAME: &str = "MB Function LED";
/// One fixed-color LED.
pub const LED_COUNT: usize = 1;
/// Bits compared in the chip ID.
pub const SIO_ID_MASK: u16 = 0xFFF8;
/// `NCT6795D` chip ID after masking.
pub const SIO_NCT6795_ID: u16 = 0xD350;
/// Logical device that owns the function LED.
pub const LOGICAL_DEVICE: u8 = 0x12;
/// Register bits that an update keeps.
pub const PRESERVED_MASK: u8 = 0xF0;

/// One native detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Board {
    /// Exact DMI board name.
    pub mainboard: &'static str,
    /// Controller name.
    pub name: &'static str,
    /// Super I/O index port.
    pub sio_port: u16,
    /// Masked chip ID.
    pub sio_id: u16,
}

/// Native `device_list`.
pub const BOARDS: [Board; 1] = [Board {
    mainboard: "X470 GAMING PRO CARBON (MS-7B78)",
    name: "MSI X470 Gaming Pro Carbon Function LED",
    sio_port: 0x4E,
    sio_id: SIO_NCT6795_ID,
}];

/// The only registers this family uses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Register {
    /// Logical device select, `0x07`.
    LogicalDevice,
    /// Chip ID high byte, `0x20`.
    ChipIdHigh,
    /// Chip ID low byte, `0x21`.
    ChipIdLow,
    /// Function LED mode, `0xE4` in logical device `0x12`.
    FunctionLedMode,
}

impl Register {
    /// Configuration index.
    #[must_use]
    pub const fn index(self) -> u8 {
        match self {
            Self::LogicalDevice => 0x07,
            Self::ChipIdHigh => 0x20,
            Self::ChipIdLow => 0x21,
            Self::FunctionLedMode => 0xE4,
        }
    }
}

/// Function LED mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Always on.
    Steady,
    /// Off.
    Off,
    /// Hardware breathing.
    Breathing,
}

impl Mode {
    /// Modes in native UI order.
    pub const ALL: [Self; 3] = [Self::Steady, Self::Off, Self::Breathing];

    /// Register nibble.
    #[must_use]
    pub const fn value(self) -> u8 {
        match self {
            Self::Steady => 0x00,
            Self::Off => 0x01,
            Self::Breathing => 0x09,
        }
    }

    /// UI name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Steady => "Steady",
            Self::Off => "Off",
            Self::Breathing => "Breathing",
        }
    }

    /// Native mode value. Any other value is absent.
    #[must_use]
    pub fn from_value(value: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.value() == value)
    }

    /// Command-line token.
    #[must_use]
    pub fn parse(token: &str) -> Option<Self> {
        match token {
            "steady" => Some(Self::Steady),
            "off" => Some(Self::Off),
            "breathing" => Some(Self::Breathing),
            _ => None,
        }
    }
}

/// Super I/O configuration port, already bound to [`Board::sio_port`].
///
/// Like the native helpers, `enter` and `write` report nothing. The update
/// checks its writes by reading them back.
pub trait SuperIo {
    /// Enters configuration mode. The native driver never leaves it.
    fn enter(&mut self);

    /// Reads one register, or `None` when the transfer fails.
    fn read(&mut self, register: Register) -> Option<u8>;

    /// Writes one register.
    fn write(&mut self, register: Register, value: u8);
}

/// Why an update did not take effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateError {
    /// The chip ID was unreadable or belongs to another chip. Nothing was written.
    ChipId,
    /// The active logical device was unreadable. Nothing was written.
    LogicalDeviceRead,
    /// Logical device `0x12` was not selected. The LED register was not written.
    LogicalDeviceSelect,
    /// The current LED register was unreadable, so it was not written.
    ModeRead,
    /// The LED register did not read back as written.
    ModeVerify,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ChipId => "MSI function LED chip ID is not NCT6795D",
            Self::LogicalDeviceRead => "MSI function LED logical device could not be read",
            Self::LogicalDeviceSelect => "MSI function LED logical device 0x12 was not selected",
            Self::ModeRead => "MSI function LED mode register could not be read",
            Self::ModeVerify => "MSI function LED mode did not read back as written",
        })
    }
}

impl std::error::Error for UpdateError {}

/// Exact, case-sensitive DMI board match.
#[must_use]
pub fn match_board(mainboard: &str) -> Option<&'static Board> {
    BOARDS.iter().find(|board| board.mainboard == mainboard)
}

/// Compares a chip ID with a row after masking its revision bits.
#[must_use]
pub const fn chip_matches(board: &Board, chip_id: u16) -> bool {
    (chip_id & SIO_ID_MASK) == board.sio_id
}

/// Runs the native detector. A board mismatch does not touch the port.
///
/// `open` binds a port to the matched [`Board::sio_port`].
pub fn detect<P: SuperIo>(
    mainboard: &str,
    open: impl FnOnce(u16) -> P,
) -> Option<(&'static Board, P)> {
    let board = match_board(mainboard)?;
    let mut port = open(board.sio_port);
    port.enter();
    read_chip_id(&mut port)
        .is_some_and(|chip_id| chip_matches(board, chip_id))
        .then_some((board, port))
}

/// Native location text.
#[must_use]
pub fn location(sio_port: u16) -> String {
    format!("Super-IO: 0x{sio_port:02X}, LDN 0x{LOGICAL_DEVICE:02X}")
}

/// Controller identity, zone and modes.
#[must_use]
pub fn describe(board: &Board) -> ControllerDescription {
    ControllerDescription {
        name: board.name.to_owned(),
        vendor: VENDOR.to_owned(),
        description: DESCRIPTION.to_owned(),
        device_type: DeviceType::Motherboard,
        modes: Mode::ALL
            .into_iter()
            .map(|mode| ModeDescription {
                name: mode.name().to_owned(),
                value: u32::from(mode.value()),
                color_mode: ModeColorMode::None,
                speed: None,
                brightness: None,
            })
            .collect(),
        zone_names: vec![LED_NAME.to_owned()],
        led_names: vec![LED_NAME.to_owned()],
        capabilities: ControllerCapabilities::EFFECTS,
    }
}

/// LED register value. The high nibble of `current` is kept.
#[must_use]
pub const fn mode_register(current: u8, mode: Mode) -> u8 {
    (current & PRESERVED_MASK) | mode.value()
}

/// Runs the native mode transaction.
///
/// Once a logical device select was attempted, the previous one is restored
/// on every path. Like the native driver, this does not check the restore.
///
/// # Errors
///
/// Returns the first [`UpdateError`]. The native method returns `false` for
/// the same cases.
pub fn set_mode<P: SuperIo>(port: &mut P, mode: Mode) -> Result<(), UpdateError> {
    port.enter();
    if read_chip_id(port).is_none_or(|chip_id| (chip_id & SIO_ID_MASK) != SIO_NCT6795_ID) {
        return Err(UpdateError::ChipId);
    }
    let previous = port
        .read(Register::LogicalDevice)
        .ok_or(UpdateError::LogicalDeviceRead)?;
    port.write(Register::LogicalDevice, LOGICAL_DEVICE);
    let updated = write_selected(port, mode);
    port.write(Register::LogicalDevice, previous);
    updated
}

fn write_selected<P: SuperIo>(port: &mut P, mode: Mode) -> Result<(), UpdateError> {
    if port.read(Register::LogicalDevice) != Some(LOGICAL_DEVICE) {
        return Err(UpdateError::LogicalDeviceSelect);
    }
    let current = port
        .read(Register::FunctionLedMode)
        .ok_or(UpdateError::ModeRead)?;
    let value = mode_register(current, mode);
    port.write(Register::FunctionLedMode, value);
    if port.read(Register::FunctionLedMode) == Some(value) {
        Ok(())
    } else {
        Err(UpdateError::ModeVerify)
    }
}

/// Reads both ID bytes, even when the first read fails.
fn read_chip_id<P: SuperIo>(port: &mut P) -> Option<u16> {
    let high = port.read(Register::ChipIdHigh);
    let low = port.read(Register::ChipIdLow);
    Some(u16::from_be_bytes([high?, low?]))
}

/// One planned transfer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    /// Enter configuration mode.
    Enter,
    /// Read a register. The plan assumes `value`.
    Read {
        /// Register.
        register: Register,
        /// Assumed value.
        value: u8,
    },
    /// Write a register.
    Write {
        /// Register.
        register: Register,
        /// Value.
        value: u8,
    },
}

/// Register state assumed by a software-only plan.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Snapshot {
    /// Logical device that is active before the update.
    pub logical_device: u8,
    /// Function LED register before the update.
    pub mode_register: u8,
}

struct PlanPort {
    state: Snapshot,
    operations: Vec<Operation>,
}

impl SuperIo for PlanPort {
    fn enter(&mut self) {
        self.operations.push(Operation::Enter);
    }

    fn read(&mut self, register: Register) -> Option<u8> {
        let [id_high, id_low] = SIO_NCT6795_ID.to_be_bytes();
        let value = match register {
            Register::LogicalDevice => self.state.logical_device,
            Register::ChipIdHigh => id_high,
            Register::ChipIdLow => id_low,
            Register::FunctionLedMode => self.state.mode_register,
        };
        self.operations.push(Operation::Read { register, value });
        Some(value)
    }

    fn write(&mut self, register: Register, value: u8) {
        match register {
            Register::LogicalDevice => self.state.logical_device = value,
            Register::FunctionLedMode => self.state.mode_register = value,
            Register::ChipIdHigh | Register::ChipIdLow => {}
        }
        self.operations.push(Operation::Write { register, value });
    }
}

/// Plans one successful update against a simulated `NCT6795D`.
#[must_use]
pub fn plan_mode(mode: Mode, before: Snapshot) -> Vec<Operation> {
    let mut port = PlanPort {
        state: before,
        operations: Vec::new(),
    };
    let result = set_mode(&mut port, mode);
    debug_assert_eq!(result, Ok(()));
    port.operations
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAINBOARD: &str = "X470 GAMING PRO CARBON (MS-7B78)";

    /// Simulated chip. `fail_read` and `drop_write` count from zero.
    struct Chip {
        id: [Option<u8>; 2],
        logical_device: u8,
        mode: u8,
        reads: Vec<Register>,
        writes: Vec<(Register, u8)>,
        entered: usize,
        fail_read: Option<usize>,
        drop_write: Option<usize>,
    }

    impl Chip {
        fn new() -> Self {
            Self {
                id: [Some(0xD3), Some(0x52)],
                logical_device: 0x0B,
                mode: 0xA9,
                reads: Vec::new(),
                writes: Vec::new(),
                entered: 0,
                fail_read: None,
                drop_write: None,
            }
        }
    }

    impl SuperIo for Chip {
        fn enter(&mut self) {
            self.entered += 1;
        }

        fn read(&mut self, register: Register) -> Option<u8> {
            let nth = self.reads.len();
            self.reads.push(register);
            if self.fail_read == Some(nth) {
                return None;
            }
            match register {
                Register::LogicalDevice => Some(self.logical_device),
                Register::ChipIdHigh => self.id[0],
                Register::ChipIdLow => self.id[1],
                Register::FunctionLedMode => Some(self.mode),
            }
        }

        fn write(&mut self, register: Register, value: u8) {
            let nth = self.writes.len();
            self.writes.push((register, value));
            if self.drop_write == Some(nth) {
                return;
            }
            match register {
                Register::LogicalDevice => self.logical_device = value,
                Register::FunctionLedMode => self.mode = value,
                Register::ChipIdHigh | Register::ChipIdLow => panic!("chip ID is read-only"),
            }
        }
    }

    #[test]
    fn detector_requires_the_exact_board_before_opening_the_port() {
        for name in [
            "",
            "X470 GAMING PRO CARBON",
            "X470 GAMING PRO CARBON (MS-7B78) ",
            "x470 gaming pro carbon (ms-7b78)",
            "X470 GAMING PRO CARBON AC (MS-7B78)",
        ] {
            let mut opened = false;
            let found = detect(name, |_| {
                opened = true;
                Chip::new()
            });
            assert!(found.is_none() && !opened, "{name:?}");
        }

        let mut opened = 0;
        let (board, chip) = detect(MAINBOARD, |port| {
            opened = port;
            Chip::new()
        })
        .expect("supported board");
        assert_eq!(opened, 0x4E);
        assert_eq!(board.name, "MSI X470 Gaming Pro Carbon Function LED");
        assert_eq!(chip.entered, 1);
        assert_eq!(chip.reads, [Register::ChipIdHigh, Register::ChipIdLow]);
        assert!(chip.writes.is_empty());
    }

    #[test]
    fn detector_masks_the_revision_and_rejects_other_chips() {
        for (id, expected) in [
            ([Some(0xD3), Some(0x50)], true),
            ([Some(0xD3), Some(0x57)], true),
            ([Some(0xD3), Some(0x58)], false),
            ([Some(0xD4), Some(0x50)], false),
            ([Some(0xFF), Some(0xFF)], false),
            ([None, Some(0x50)], false),
            ([Some(0xD3), None], false),
        ] {
            let found = detect(MAINBOARD, |_| Chip { id, ..Chip::new() });
            assert_eq!(found.is_some(), expected, "{id:?}");
        }
    }

    #[test]
    fn description_matches_the_native_controller() {
        let description = describe(&BOARDS[0]);
        assert_eq!(description.vendor, "MSI");
        assert_eq!(description.device_type, DeviceType::Motherboard);
        assert_eq!(description.zone_names, ["MB Function LED"]);
        assert_eq!(description.led_names.len(), LED_COUNT);
        let modes: Vec<_> = description
            .modes
            .iter()
            .map(|mode| (mode.name.as_str(), mode.value, mode.color_mode))
            .collect();
        assert_eq!(
            modes,
            [
                ("Steady", 0x00, ModeColorMode::None),
                ("Off", 0x01, ModeColorMode::None),
                ("Breathing", 0x09, ModeColorMode::None),
            ]
        );
        assert_eq!(location(0x4E), "Super-IO: 0x4E, LDN 0x12");
        assert_eq!(Mode::from_value(0x09), Some(Mode::Breathing));
        assert_eq!(Mode::from_value(0x02), None);
        assert_eq!(Mode::parse("Steady"), None);
        for mode in Mode::ALL {
            assert_eq!(Mode::parse(&mode.name().to_lowercase()), Some(mode));
        }
    }

    #[test]
    fn plan_matches_the_native_transaction() {
        let read = |register, value| Operation::Read { register, value };
        let write = |register, value| Operation::Write { register, value };
        assert_eq!(
            plan_mode(
                Mode::Off,
                Snapshot {
                    logical_device: 0x0B,
                    mode_register: 0xA9,
                }
            ),
            [
                Operation::Enter,
                read(Register::ChipIdHigh, 0xD3),
                read(Register::ChipIdLow, 0x50),
                read(Register::LogicalDevice, 0x0B),
                write(Register::LogicalDevice, 0x12),
                read(Register::LogicalDevice, 0x12),
                read(Register::FunctionLedMode, 0xA9),
                write(Register::FunctionLedMode, 0xA1),
                read(Register::FunctionLedMode, 0xA1),
                write(Register::LogicalDevice, 0x0B),
            ]
        );
        let indexes = [
            Register::LogicalDevice,
            Register::ChipIdHigh,
            Register::ChipIdLow,
            Register::FunctionLedMode,
        ]
        .map(Register::index);
        assert_eq!(indexes, [0x07, 0x20, 0x21, 0xE4]);
    }

    #[test]
    fn updates_replace_only_the_low_nibble() {
        for (mode, expected) in [
            (Mode::Steady, 0xA0),
            (Mode::Off, 0xA1),
            (Mode::Breathing, 0xA9),
        ] {
            let mut chip = Chip {
                mode: 0xAF,
                ..Chip::new()
            };
            assert_eq!(set_mode(&mut chip, mode), Ok(()));
            assert_eq!((chip.mode, chip.logical_device), (expected, 0x0B));
        }
    }

    #[test]
    fn failures_before_selection_write_nothing() {
        for (fail_read, expected) in [
            (0, UpdateError::ChipId),
            (1, UpdateError::ChipId),
            (2, UpdateError::LogicalDeviceRead),
        ] {
            let mut chip = Chip {
                fail_read: Some(fail_read),
                ..Chip::new()
            };
            assert_eq!(set_mode(&mut chip, Mode::Steady), Err(expected));
            assert!(chip.writes.is_empty());
        }
        let mut other = Chip {
            id: [Some(0xD4), Some(0x51)],
            ..Chip::new()
        };
        assert_eq!(set_mode(&mut other, Mode::Off), Err(UpdateError::ChipId));
        assert!(other.writes.is_empty());
    }

    #[test]
    fn failures_after_selection_restore_the_logical_device() {
        for (fail_read, drop_write, expected, mode) in [
            (None, Some(0), UpdateError::LogicalDeviceSelect, 0xA9),
            (Some(3), None, UpdateError::LogicalDeviceSelect, 0xA9),
            (Some(4), None, UpdateError::ModeRead, 0xA9),
            (None, Some(1), UpdateError::ModeVerify, 0xA9),
            (Some(5), None, UpdateError::ModeVerify, 0xA0),
        ] {
            let mut chip = Chip {
                fail_read,
                drop_write,
                ..Chip::new()
            };
            assert_eq!(set_mode(&mut chip, Mode::Steady), Err(expected));
            assert_eq!(
                chip.writes.last(),
                Some(&(Register::LogicalDevice, 0x0B)),
                "{expected:?}"
            );
            assert_eq!((chip.mode, chip.logical_device), (mode, 0x0B));
            let led_writes = chip
                .writes
                .iter()
                .filter(|(register, _)| *register == Register::FunctionLedMode)
                .count();
            assert_eq!(led_writes, usize::from(expected == UpdateError::ModeVerify));
        }
    }
}
