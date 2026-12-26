//! MSI-RGB motherboard lighting (native `MSIRGBController`).
//!
//! A board matches when DMI manufacturer is one of the three `MSI` strings and
//! the board name contains the first compatible id in source order. `SuperIO`
//! addresses `0x2E` and `0x4E` are accepted only when the device id masked with
//! `0xFFF8` is `NCT6795` or `NCT6797`. Direct color shifts each channel to 4
//! bits and duplicates that nibble across the eight sequence registers. Native
//! `SetMode` and `GetMode` have no definition, so this crate does not invent a
//! mode write. This crate does not enter `SuperIO`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

pub const SIO_ADDRESSES: [u16; 2] = [0x2E, 0x4E];
pub const SIO_REG_LOGDEV: u8 = 0x07;
pub const SIO_REG_DEVID: u8 = 0x20;
pub const SIO_ID_MASK: u16 = 0xFFF8;
pub const SIO_NCT6795_ID: u16 = 0xD350;
pub const SIO_NCT6797_ID: u16 = 0xD450;
pub const LOGDEV_PULSE_SETUP: u8 = 0x09;
pub const LOGDEV_RGB: u8 = 0x12;
pub const REG_CFG_AUX: u8 = 0x2C;
pub const REG_ENABLE: u8 = 0xE0;
pub const REG_CFG_1: u8 = 0xE4;
pub const REG_RED_1_0: u8 = 0xF0;
pub const REG_RED_3_2: u8 = 0xF1;
pub const REG_RED_5_4: u8 = 0xF2;
pub const REG_RED_7_6: u8 = 0xF3;
pub const REG_GREEN_1_0: u8 = 0xF4;
pub const REG_GREEN_3_2: u8 = 0xF5;
pub const REG_GREEN_5_4: u8 = 0xF6;
pub const REG_GREEN_7_6: u8 = 0xF7;
pub const REG_BLUE_1_0: u8 = 0xF8;
pub const REG_BLUE_3_2: u8 = 0xF9;
pub const REG_BLUE_5_4: u8 = 0xFA;
pub const REG_BLUE_7_6: u8 = 0xFB;
pub const REG_RAINBOW: u8 = 0xFD;
pub const REG_CFG_3: u8 = 0xFF;
pub const ENABLE_MASK: u8 = 0xE0;
pub const ENABLE_ON: u8 = 0xE0;
pub const AUX_CLEAR: u8 = 0b1111_0111;
pub const AUX_SET: u8 = 0b0001_0000;
pub const CFG3_BASE: u8 = 0b1110_0010;
pub const CFG3_INVERT: u8 = 0b0001_1100;

pub const ZONE_NAME: &str = "MSI Zone";
pub const LED_NAME: &str = "MSI LED";
pub const LED_COUNT: usize = 1;
pub const MODE_DIRECT_NAME: &str = "Direct";
pub const MODE_DIRECT_VALUE: u8 = 0;
pub const VENDOR: &str = "MSI";
pub const DESCRIPTION: &str = "MSI-RGB Device";

pub const MANUFACTURER_PERIOD: &str = "Micro-Star International Co., Ltd.";
pub const MANUFACTURER_NO_PERIOD: &str = "Micro-Star International Co., Ltd";
pub const MANUFACTURER_SHORT: &str = "MSI";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Board {
    pub code: &'static str,
    pub invert: bool,
}

const fn board(code: &'static str, invert: bool) -> Board {
    Board { code, invert }
}

/// Native `compatible_devices`, in source order. The first substring wins.
pub const BOARDS: [Board; 50] = [
    board("7A40", false),
    board("7A34", false),
    board("7A39", false),
    board("7A38", false),
    board("7B79", false),
    board("7B73", false),
    board("7B61", false),
    board("7B54", false),
    board("7B49", false),
    board("7B48", false),
    board("7B45", false),
    board("7B44", false),
    board("7A59", false),
    board("7A57", false),
    board("7A68", false),
    board("7B40", false),
    board("7A94", false),
    board("7B06", false),
    board("7B08", false),
    board("7B09", false),
    board("7A58", false),
    board("7A62", false),
    board("7A69", false),
    board("7A70", false),
    board("7A72", false),
    board("7A78", false),
    board("7A79", false),
    board("7A37", false),
    board("7B89", true),
    board("7B90", true),
    board("7B19", true),
    board("7C02", true),
    board("7B75", true),
    board("7B22", true),
    board("7B23", true),
    board("7B24", true),
    board("7B27", true),
    board("7B30", true),
    board("7B31", true),
    board("7B51", true),
    board("7C04", true),
    board("7C00", true),
    board("7B98", true),
    board("7C22", true),
    board("7C24", true),
    board("7C01", true),
    board("7C39", true),
    board("7B86", true),
    board("7B87", true),
    board("7D95", false),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChipId {
    pub address: u16,
    pub device_id: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candidate {
    pub address: u16,
    pub invert: bool,
    pub code: &'static str,
    pub name: String,
    pub location: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DirectPlan {
    pub address: u16,
    pub cfg3: u8,
    pub color: [(u8, u8); 13],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    ColorCount(usize),
    Address(u16),
    AddressText,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ColorCount(count) => {
                write!(formatter, "MSI-RGB Direct requires 1 color, got {count}")
            }
            Self::Address(address) => {
                write!(
                    formatter,
                    "MSI-RGB SuperIO address {address:#X} is not 0x2E or 0x4E"
                )
            }
            Self::AddressText => {
                formatter.write_str("MSI-RGB SuperIO address must be hex 0x2E or 0x4E")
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
            Self::Bus(error) => write!(formatter, "MSI-RGB SuperIO transfer failed: {error}"),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

pub trait SuperIo {
    type Error;

    /// # Errors
    ///
    /// Returns the port error when the index register cannot be read.
    fn read_reg(&mut self, reg: u8) -> Result<u8, Self::Error>;

    /// # Errors
    ///
    /// Returns the port error when the index register cannot be written.
    fn write_reg(&mut self, reg: u8, value: u8) -> Result<(), Self::Error>;
}

#[must_use]
pub fn manufacturer_matches(name: &str) -> bool {
    name == MANUFACTURER_PERIOD || name == MANUFACTURER_NO_PERIOD || name == MANUFACTURER_SHORT
}

#[must_use]
pub fn match_board(board_name: &str) -> Option<&'static Board> {
    let mut index = 0;
    while index < BOARDS.len() {
        if board_name.contains(BOARDS[index].code) {
            return Some(&BOARDS[index]);
        }
        index += 1;
    }
    None
}

#[must_use]
pub const fn chip_matches(device_id: u16) -> bool {
    let id = device_id & SIO_ID_MASK;
    id == SIO_NCT6795_ID || id == SIO_NCT6797_ID
}

#[must_use]
pub const fn accepts_sio_address(address: u16) -> bool {
    address == SIO_ADDRESSES[0] || address == SIO_ADDRESSES[1]
}

#[must_use]
pub fn device_name(board_name: &str) -> String {
    format!("MSI {board_name}")
}

#[must_use]
pub fn device_location(address: u16) -> String {
    format!("SIO: {address:#X}")
}

#[must_use]
pub fn detect(manufacturer: &str, board_name: &str, chips: &[ChipId]) -> Vec<Candidate> {
    if !manufacturer_matches(manufacturer) {
        return Vec::new();
    }
    let Some(board) = match_board(board_name) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for address in SIO_ADDRESSES {
        let Some(chip) = chips.iter().find(|chip| chip.address == address) else {
            continue;
        };
        if chip_matches(chip.device_id) {
            found.push(Candidate {
                address,
                invert: board.invert,
                code: board.code,
                name: device_name(board_name),
                location: device_location(address),
            });
        }
    }
    found
}

#[must_use]
pub const fn aux_value(reg_2c: u8) -> u8 {
    (reg_2c & AUX_CLEAR) | AUX_SET
}

#[must_use]
pub const fn cfg3_value(invert: bool) -> u8 {
    if invert {
        CFG3_BASE | CFG3_INVERT
    } else {
        CFG3_BASE
    }
}

#[must_use]
pub const fn enable_required(enable: u8) -> bool {
    (enable & ENABLE_MASK) != ENABLE_MASK
}

#[must_use]
pub const fn duplicated_nibble(channel: u8) -> u8 {
    let nibble = channel >> 4;
    nibble | (nibble << 4)
}

#[must_use]
pub fn init_writes(invert: bool, reg_2c: u8, enable: u8) -> Vec<(u8, u8)> {
    let mut writes = vec![
        (SIO_REG_LOGDEV, LOGDEV_PULSE_SETUP),
        (REG_CFG_AUX, aux_value(reg_2c)),
        (SIO_REG_LOGDEV, LOGDEV_RGB),
    ];
    if enable_required(enable) {
        writes.push((REG_ENABLE, ENABLE_ON));
    }
    writes.extend([
        (REG_CFG_1, 0x00),
        (REG_CFG_3, cfg3_value(invert)),
        (REG_RAINBOW, 0x00),
    ]);
    writes
}

#[must_use]
pub const fn color_writes(color: Rgb8) -> [(u8, u8); 13] {
    let red = duplicated_nibble(color.r);
    let green = duplicated_nibble(color.g);
    let blue = duplicated_nibble(color.b);
    [
        (SIO_REG_LOGDEV, LOGDEV_RGB),
        (REG_RED_1_0, red),
        (REG_RED_3_2, red),
        (REG_RED_5_4, red),
        (REG_RED_7_6, red),
        (REG_GREEN_1_0, green),
        (REG_GREEN_3_2, green),
        (REG_GREEN_5_4, green),
        (REG_GREEN_7_6, green),
        (REG_BLUE_1_0, blue),
        (REG_BLUE_3_2, blue),
        (REG_BLUE_5_4, blue),
        (REG_BLUE_7_6, blue),
    ]
}

/// # Errors
///
/// Returns [`PrepareError::AddressText`] when `text` is not hexadecimal, and
/// [`PrepareError::Address`] when the value is not `0x2E` or `0x4E`.
pub fn parse_sio_address(text: &str) -> Result<u16, PrepareError> {
    let hex = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    let value = u16::from_str_radix(hex, 16).map_err(|_| PrepareError::AddressText)?;
    if accepts_sio_address(value) {
        Ok(value)
    } else {
        Err(PrepareError::Address(value))
    }
}

/// # Errors
///
/// Returns [`PrepareError::Address`] or [`PrepareError::ColorCount`] before any
/// register value is meaningful to a port.
pub fn prepare_direct(
    address: u16,
    invert: bool,
    colors: &[Rgb8],
) -> Result<DirectPlan, PrepareError> {
    if !accepts_sio_address(address) {
        return Err(PrepareError::Address(address));
    }
    let color = one_color(colors)?;
    Ok(DirectPlan {
        address,
        cfg3: cfg3_value(invert),
        color: color_writes(color),
    })
}

/// Runs the native constructor register sequence.
///
/// # Errors
///
/// Returns the port error on the first failed read or write. Later registers
/// are left untouched.
pub fn initialize<P: SuperIo>(port: &mut P, invert: bool) -> Result<(), P::Error> {
    port.write_reg(SIO_REG_LOGDEV, LOGDEV_PULSE_SETUP)?;
    let reg_2c = port.read_reg(REG_CFG_AUX)?;
    port.write_reg(REG_CFG_AUX, aux_value(reg_2c))?;
    port.write_reg(SIO_REG_LOGDEV, LOGDEV_RGB)?;
    let enable = port.read_reg(REG_ENABLE)?;
    if enable_required(enable) {
        port.write_reg(REG_ENABLE, ENABLE_ON)?;
    }
    port.write_reg(REG_CFG_1, 0)?;
    port.write_reg(REG_CFG_3, cfg3_value(invert))?;
    port.write_reg(REG_RAINBOW, 0)?;
    Ok(())
}

/// # Errors
///
/// Returns the port error on the first failed color-register write.
pub fn set_color<P: SuperIo>(port: &mut P, color: Rgb8) -> Result<(), P::Error> {
    for (reg, value) in color_writes(color) {
        port.write_reg(reg, value)?;
    }
    Ok(())
}

/// Initializes, then writes one Direct color.
///
/// # Errors
///
/// Returns [`Error::Prepare`] before any register access when `colors` is not
/// one color. Returns [`Error::Bus`] on the first failed transfer. A failed
/// initialization does not continue into the color writes.
pub fn apply_direct<P: SuperIo>(
    port: &mut P,
    invert: bool,
    colors: &[Rgb8],
) -> Result<(), Error<P::Error>> {
    let color = one_color(colors).map_err(Error::Prepare)?;
    initialize(port, invert).map_err(Error::Bus)?;
    set_color(port, color).map_err(Error::Bus)
}

fn one_color(colors: &[Rgb8]) -> Result<Rgb8, PrepareError> {
    if colors.len() == LED_COUNT {
        Ok(colors[0])
    } else {
        Err(PrepareError::ColorCount(colors.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct PortError;

    impl fmt::Display for PortError {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("port")
        }
    }

    impl std::error::Error for PortError {}

    struct Port {
        mem: [u8; 256],
        log: Vec<(&'static str, u8, u8)>,
        ops: usize,
        fail_on: Option<usize>,
    }

    impl Port {
        fn new(reg_2c: u8, enable: u8) -> Self {
            let mut mem = [0; 256];
            mem[usize::from(REG_CFG_AUX)] = reg_2c;
            mem[usize::from(REG_ENABLE)] = enable;
            Self {
                mem,
                log: Vec::new(),
                ops: 0,
                fail_on: None,
            }
        }

        fn bump(&mut self) -> Result<(), PortError> {
            let op = self.ops;
            self.ops += 1;
            if self.fail_on == Some(op) {
                Err(PortError)
            } else {
                Ok(())
            }
        }

        fn writes(&self) -> Vec<(u8, u8)> {
            self.log
                .iter()
                .filter_map(|(kind, reg, value)| (*kind == "w").then_some((*reg, *value)))
                .collect()
        }
    }

    impl SuperIo for Port {
        type Error = PortError;

        fn read_reg(&mut self, reg: u8) -> Result<u8, Self::Error> {
            let value = self.mem[usize::from(reg)];
            self.log.push(("r", reg, value));
            self.bump()?;
            Ok(value)
        }

        fn write_reg(&mut self, reg: u8, value: u8) -> Result<(), Self::Error> {
            self.log.push(("w", reg, value));
            self.mem[usize::from(reg)] = value;
            self.bump()
        }
    }

    #[test]
    fn detectors_follow_manufacturer_board_order_and_chip_mask() {
        assert_eq!(BOARDS.len(), 50);
        assert_eq!(ZONE_NAME, "MSI Zone");
        assert_eq!(LED_NAME, "MSI LED");
        assert_eq!(LED_COUNT, 1);
        assert_eq!(MODE_DIRECT_NAME, "Direct");
        assert_eq!(MODE_DIRECT_VALUE, 0);
        assert!(manufacturer_matches(MANUFACTURER_PERIOD));
        assert!(manufacturer_matches(MANUFACTURER_NO_PERIOD));
        assert!(manufacturer_matches(MANUFACTURER_SHORT));
        assert!(!manufacturer_matches("Micro-Star International Co., Ltd. "));
        assert!(!manufacturer_matches("msi"));

        let overlapped = match_board("MS-7A40-7B89").expect("first code");
        assert_eq!(overlapped.code, "7A40");
        assert!(!overlapped.invert);
        let inverted = match_board("B350 GAMING 7B89").expect("invert");
        assert_eq!((inverted.code, inverted.invert), ("7B89", true));
        assert!(match_board("MS-7B08").is_some_and(|board| !board.invert));
        assert!(match_board("7D95").is_some_and(|board| !board.invert));
        assert!(match_board("7A4").is_none());

        assert!(chip_matches(0xD350));
        assert!(chip_matches(0xD357));
        assert!(!chip_matches(0xD358));
        assert!(chip_matches(0xD450));
        assert!(chip_matches(0xD457));
        assert!(!chip_matches(0xD120));
        assert!(!chip_matches(0xD420));

        let chips = [
            ChipId {
                address: 0x4E,
                device_id: 0xD451,
            },
            ChipId {
                address: 0x2E,
                device_id: 0xD352,
            },
            ChipId {
                address: 0x2F,
                device_id: 0xD350,
            },
        ];
        let found = detect(MANUFACTURER_SHORT, "ABC7C02DEF", &chips);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].address, 0x2E);
        assert_eq!(found[0].location, "SIO: 0x2E");
        assert_eq!(found[1].address, 0x4E);
        assert_eq!(found[1].location, "SIO: 0x4E");
        assert!(found.iter().all(|candidate| candidate.invert));
        assert_eq!(found[0].code, "7C02");
        assert_eq!(found[0].name, "MSI ABC7C02DEF");
        assert!(detect("ASUS", "ABC7C02DEF", &chips).is_empty());
        assert!(detect(MANUFACTURER_SHORT, "no-board", &chips).is_empty());
        assert!(
            detect(
                MANUFACTURER_PERIOD,
                "7A40",
                &[ChipId {
                    address: 0x2E,
                    device_id: 0xD358,
                }]
            )
            .is_empty()
        );
    }

    #[test]
    fn init_and_color_bytes_match_native_registers() {
        let color = Rgb8::new(0xAB, 0x10, 0x0F);
        assert_eq!(duplicated_nibble(0xAB), 0xAA);
        assert_eq!(duplicated_nibble(0x10), 0x11);
        assert_eq!(duplicated_nibble(0x0F), 0x00);
        assert_eq!(aux_value(0x00), 0x10);
        assert_eq!(aux_value(0xFF), 0xF7);
        assert_eq!(cfg3_value(false), 0xE2);
        assert_eq!(cfg3_value(true), 0xFE);
        assert!(!enable_required(0xE0));
        assert!(!enable_required(0xE1));
        assert!(enable_required(0x00));

        assert_eq!(
            init_writes(false, 0x00, 0x00),
            vec![
                (0x07, 0x09),
                (0x2C, 0x10),
                (0x07, 0x12),
                (0xE0, 0xE0),
                (0xE4, 0x00),
                (0xFF, 0xE2),
                (0xFD, 0x00),
            ]
        );
        assert_eq!(
            init_writes(true, 0xFF, 0xE0),
            vec![
                (0x07, 0x09),
                (0x2C, 0xF7),
                (0x07, 0x12),
                (0xE4, 0x00),
                (0xFF, 0xFE),
                (0xFD, 0x00),
            ]
        );
        assert_eq!(
            color_writes(color),
            [
                (0x07, 0x12),
                (0xF0, 0xAA),
                (0xF1, 0xAA),
                (0xF2, 0xAA),
                (0xF3, 0xAA),
                (0xF4, 0x11),
                (0xF5, 0x11),
                (0xF6, 0x11),
                (0xF7, 0x11),
                (0xF8, 0x00),
                (0xF9, 0x00),
                (0xFA, 0x00),
                (0xFB, 0x00),
            ]
        );

        let mut plain = Port::new(0x00, 0x00);
        initialize(&mut plain, false).expect("init");
        assert_eq!(plain.writes(), init_writes(false, 0x00, 0x00));
        set_color(&mut plain, color).expect("color");
        assert_eq!(plain.writes()[7..], color_writes(color));

        let mut inverted = Port::new(0xFF, 0xE1);
        initialize(&mut inverted, true).expect("invert init");
        assert_eq!(inverted.writes(), init_writes(true, 0xFF, 0xE1));
        assert!(!inverted.writes().contains(&(REG_ENABLE, ENABLE_ON)));
    }

    #[test]
    fn apply_rejects_bad_input_before_writing_and_stops_on_transport_failure() {
        let color = [Rgb8::new(0xFF, 0x00, 0x10)];
        let mut port = Port::new(0x08, 0x60);
        assert!(matches!(
            apply_direct(&mut port, false, &[]),
            Err(Error::Prepare(PrepareError::ColorCount(0)))
        ));
        assert!(matches!(
            prepare_direct(0x2F, false, &color),
            Err(PrepareError::Address(0x2F))
        ));
        assert!(matches!(
            parse_sio_address("2f"),
            Err(PrepareError::Address(0x2F))
        ));
        assert!(matches!(
            parse_sio_address("zz"),
            Err(PrepareError::AddressText)
        ));
        assert!(port.log.is_empty());

        let plan = prepare_direct(0x4E, true, &color).expect("plan");
        assert_eq!(plan.address, 0x4E);
        assert_eq!(plan.cfg3, 0xFE);
        assert_eq!(plan.color, color_writes(color[0]));
        assert_eq!(parse_sio_address("0x2e").expect("addr"), 0x2E);

        apply_direct(&mut port, false, &color).expect("apply");
        assert_eq!(
            port.writes(),
            init_writes(false, 0x08, 0x60)
                .into_iter()
                .chain(color_writes(color[0]))
                .collect::<Vec<_>>()
        );

        let mut failing_read = Port::new(0x00, 0x00);
        failing_read.fail_on = Some(1);
        assert!(initialize(&mut failing_read, false).is_err());
        assert_eq!(
            failing_read.writes(),
            vec![(SIO_REG_LOGDEV, LOGDEV_PULSE_SETUP)]
        );
        assert!(
            failing_read
                .writes()
                .iter()
                .all(|write| write.0 != REG_CFG_AUX)
        );

        let mut failing_color = Port::new(0x00, 0xE0);
        failing_color.fail_on = Some(10);
        assert!(apply_direct(&mut failing_color, false, &color).is_err());
        let writes = failing_color.writes();
        assert_eq!(&writes[..6], init_writes(false, 0x00, 0xE0).as_slice());
        assert_eq!(writes.len(), 9);
        assert_eq!(writes[6], color_writes(color[0])[0]);
        assert_eq!(writes[8], color_writes(color[0])[2]);
        assert_ne!(
            writes.last().copied(),
            color_writes(color[0]).last().copied()
        );
    }
}
