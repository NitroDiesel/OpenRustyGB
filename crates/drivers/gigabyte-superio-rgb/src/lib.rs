//! Gigabyte Super I/O RGB (native `GigabyteSuperIORGBController`).
//!
//! The detector accepts manufacturer `Gigabyte Technology Co., Ltd.` and a
//! DMI board name containing `X570 UD`. It then enters Super I/O at `0x2E`
//! and `0x4E` and keeps an `ITE8688` id (`0x8688` through `0x868F`). Lighting
//! commands are index/data port writes. There is no save command. This crate
//! does not open `/dev/port`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

pub const SIO_ADDRESSES: [u16; 2] = [0x2E, 0x4E];
pub const MANUFACTURER: &str = "Gigabyte Technology Co., Ltd.";
pub const BOARD_TOKEN: &str = "X570 UD";
pub const SIO_REG_DEVID: u8 = 0x20;
pub const SIO_ID_MASK: u16 = 0xFFF8;
pub const SIO_ITE8688_ID: u16 = 0x8688;
pub const ENTER_VALUE: u8 = 0x87;

pub const VENDOR: &str = "Gigabyte";
pub const DESCRIPTION: &str = "Gigabyte SuperIO RGB Device";
pub const ZONE_NAME: &str = "Gigabyte Zone";
pub const LED_NAME: &str = "LED_C1";
pub const ACTIVE_MODE: usize = 0;

pub const MODE_STATIC: i32 = 0x00;
pub const MODE_RAINBOW: i32 = 0x01;
pub const MODE_BREATHING: i32 = 0x02;
pub const MODE_FLASHING: i32 = 0x03;

/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR` (`1 << 5`).
pub const MODE_FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PortOp {
    Index { port: u16, value: u8 },
    Data { port: u16, value: u8 },
    Read { port: u16 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SuperIoMode {
    Direct,
    Static,
    Rainbow,
    Breathing,
    Flashing,
}

impl SuperIoMode {
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "direct" => Some(Self::Direct),
            "static" => Some(Self::Static),
            "rainbow" => Some(Self::Rainbow),
            "breathing" => Some(Self::Breathing),
            "flashing" => Some(Self::Flashing),
            _ => None,
        }
    }

    #[must_use]
    pub const fn value(self) -> i32 {
        match self {
            Self::Direct | Self::Static => MODE_STATIC,
            Self::Rainbow => MODE_RAINBOW,
            Self::Breathing => MODE_BREATHING,
            Self::Flashing => MODE_FLASHING,
        }
    }
}

#[must_use]
pub fn board_matches(manufacturer: &str, board: &str) -> bool {
    manufacturer == MANUFACTURER && board.contains(BOARD_TOKEN)
}

#[must_use]
pub const fn chip_matches(id: u16) -> bool {
    (id & SIO_ID_MASK) == SIO_ITE8688_ID
}

#[must_use]
pub const fn accepts_sio_address(address: u16) -> bool {
    address == SIO_ADDRESSES[0] || address == SIO_ADDRESSES[1]
}

#[must_use]
pub fn location(address: u16) -> String {
    format!("SIO: {address:#X}")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    Address(u16),
    AddressText,
    ColorCount(usize),
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Address(address) => {
                write!(
                    formatter,
                    "Gigabyte Super I/O address {address:#X} is not 0x2E or 0x4E"
                )
            }
            Self::AddressText => {
                formatter.write_str("Gigabyte Super I/O address must be hex 0x2E or 0x4E")
            }
            Self::ColorCount(count) => {
                write!(
                    formatter,
                    "Gigabyte Super I/O color update requires 1 color, got {count}"
                )
            }
        }
    }
}

impl std::error::Error for PrepareError {}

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

pub trait SuperIo {
    type Error;

    /// # Errors
    ///
    /// Returns the port error when the index write fails.
    fn write_index(&mut self, port: u16, value: u8) -> Result<(), Self::Error>;

    /// # Errors
    ///
    /// Returns the port error when the data write fails.
    fn write_data(&mut self, port: u16, value: u8) -> Result<(), Self::Error>;

    /// # Errors
    ///
    /// Returns the port error when the data read fails.
    fn read_data(&mut self, port: u16) -> Result<u8, Self::Error>;
}

#[derive(Clone, Debug, Default)]
struct Recorder {
    ops: Vec<PortOp>,
}

impl SuperIo for Recorder {
    type Error = InfallibleError;

    fn write_index(&mut self, port: u16, value: u8) -> Result<(), Self::Error> {
        self.ops.push(PortOp::Index { port, value });
        Ok(())
    }

    fn write_data(&mut self, port: u16, value: u8) -> Result<(), Self::Error> {
        self.ops.push(PortOp::Data { port, value });
        Ok(())
    }

    fn read_data(&mut self, port: u16) -> Result<u8, Self::Error> {
        self.ops.push(PortOp::Read { port });
        Ok(0)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InfallibleError;

fn enter<B: SuperIo>(bus: &mut B, port: u16) {
    if bus.write_index(port, ENTER_VALUE).is_err() {
        return;
    }
    drop(bus.write_index(port, ENTER_VALUE));
}

fn outb<B: SuperIo>(bus: &mut B, port: u16, register: u8, value: u8) {
    if bus.write_index(port, register).is_err() {
        return;
    }
    drop(bus.write_data(port.wrapping_add(1), value));
}

fn chip_entry<B: SuperIo>(bus: &mut B, port: u16) {
    enter(bus, port);
    outb(bus, port, 0x01, 0x00);
    outb(bus, port, 0x55, 0x00);
    outb(bus, port, 0x55, 0x00);
    outb(bus, port, 0x07, 0x00);
}

fn chip_exit<B: SuperIo>(bus: &mut B, port: u16) {
    outb(bus, port, 0x02, 0x01);
}

fn write_color<B: SuperIo>(bus: &mut B, port: u16, color: Rgb8) {
    outb(bus, port, 0xB3, color.r);
    outb(bus, port, 0xB4, color.g);
    outb(bus, port, 0xB5, color.b);
    outb(bus, port, 0xC3, color.r);
    outb(bus, port, 0xC4, color.g);
    outb(bus, port, 0xC5, color.b);
}

fn write_mode<B: SuperIo>(bus: &mut B, port: u16, mode: i32) {
    if (MODE_STATIC..=MODE_FLASHING).contains(&mode) {
        chip_entry(bus, port);
    }
    match mode {
        MODE_STATIC => {
            outb(bus, port, 0xB0, 0x0F);
            outb(bus, port, 0xB1, 0x00);
            outb(bus, port, 0xB2, 0x20);
            outb(bus, port, 0xC0, 0x0F);
            outb(bus, port, 0xC1, 0x00);
            outb(bus, port, 0xC2, 0x10);
        }
        MODE_RAINBOW => {
            outb(bus, port, 0xB0, 0x00);
            outb(bus, port, 0xB1, 0x00);
            outb(bus, port, 0xB2, 0xA0);
            outb(bus, port, 0xB0, 0x7F);
            outb(bus, port, 0xC0, 0x00);
            outb(bus, port, 0xC1, 0x00);
            outb(bus, port, 0xC2, 0x90);
            outb(bus, port, 0xC0, 0x7F);
        }
        MODE_BREATHING => {
            outb(bus, port, 0xB0, 0x8F);
            outb(bus, port, 0xB1, 0x00);
            outb(bus, port, 0xB2, 0x20);
            outb(bus, port, 0xC0, 0x8F);
            outb(bus, port, 0xC1, 0x00);
            outb(bus, port, 0xC2, 0x10);
        }
        MODE_FLASHING => {
            outb(bus, port, 0xB0, 0x0F);
            outb(bus, port, 0xB1, 0x08);
            outb(bus, port, 0xB2, 0x20);
            outb(bus, port, 0xC0, 0x0F);
            outb(bus, port, 0xC1, 0x08);
            outb(bus, port, 0xC2, 0x10);
        }
        _ => {}
    }
    if (MODE_STATIC..=MODE_FLASHING).contains(&mode) {
        chip_exit(bus, port);
    }
}

/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before any port write when `colors`
/// does not hold one color.
pub fn apply_color<B: SuperIo>(
    bus: &mut B,
    port: u16,
    colors: &[Rgb8],
) -> Result<(), PrepareError> {
    let [color] = colors else {
        return Err(PrepareError::ColorCount(colors.len()));
    };
    chip_entry(bus, port);
    write_color(bus, port, *color);
    chip_exit(bus, port);
    Ok(())
}

pub fn apply_mode<B: SuperIo>(bus: &mut B, port: u16, mode: i32) {
    write_mode(bus, port, mode);
}

/// Detection enters both Super I/O addresses when the manufacturer matches,
/// before the board-name test. A failed first enter byte skips the second.
pub fn apply_detection<B: SuperIo>(bus: &mut B, manufacturer: &str) {
    if manufacturer != MANUFACTURER {
        return;
    }
    for port in SIO_ADDRESSES {
        enter(bus, port);
        if bus.write_index(port, SIO_REG_DEVID).is_ok() {
            drop(bus.read_data(port.wrapping_add(1)));
        }
        if bus.write_index(port, SIO_REG_DEVID + 1).is_ok() {
            drop(bus.read_data(port.wrapping_add(1)));
        }
    }
}

/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` does not hold one color.
pub fn color_ops(port: u16, colors: &[Rgb8]) -> Result<Vec<PortOp>, PrepareError> {
    let mut recorder = Recorder::default();
    apply_color(&mut recorder, port, colors)?;
    Ok(recorder.ops)
}

#[must_use]
pub fn mode_ops(port: u16, mode: i32) -> Vec<PortOp> {
    let mut recorder = Recorder::default();
    apply_mode(&mut recorder, port, mode);
    recorder.ops
}

#[must_use]
pub fn detection_ops(manufacturer: &str) -> Vec<PortOp> {
    let mut recorder = Recorder::default();
    apply_detection(&mut recorder, manufacturer);
    recorder.ops
}

#[cfg(test)]
mod tests {
    use super::{
        ACTIVE_MODE, BOARD_TOKEN, DESCRIPTION, LED_NAME, MANUFACTURER, MODE_FLAG_HAS_PER_LED_COLOR,
        MODE_FLASHING, MODE_STATIC, PortOp, SIO_ADDRESSES, SIO_ITE8688_ID, SuperIo, SuperIoMode,
        VENDOR, ZONE_NAME, apply_color, apply_detection, board_matches, chip_matches, color_ops,
        detection_ops, location, mode_ops, parse_sio_address,
    };
    use openrustygb_domain::Rgb8;

    struct FailBus {
        ops: Vec<PortOp>,
        fail_from: Option<usize>,
        writes: usize,
    }

    impl SuperIo for FailBus {
        type Error = &'static str;

        fn write_index(&mut self, port: u16, value: u8) -> Result<(), Self::Error> {
            let index = self.writes;
            self.writes += 1;
            self.ops.push(PortOp::Index { port, value });
            if self.fail_from.is_some_and(|start| index >= start) {
                Err("nack")
            } else {
                Ok(())
            }
        }

        fn write_data(&mut self, port: u16, value: u8) -> Result<(), Self::Error> {
            self.ops.push(PortOp::Data { port, value });
            Ok(())
        }

        fn read_data(&mut self, port: u16) -> Result<u8, Self::Error> {
            self.ops.push(PortOp::Read { port });
            Ok(0)
        }
    }

    fn data_values(ops: &[PortOp]) -> Vec<u8> {
        ops.iter()
            .filter_map(|op| match op {
                PortOp::Data { value, .. } => Some(*value),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn color_and_mode_sequences_match_native_registers() {
        let color = Rgb8::new(0x11, 0x22, 0x33);
        let ops = color_ops(0x2E, &[color]).expect("color");
        assert_eq!(
            ops[0],
            PortOp::Index {
                port: 0x2E,
                value: 0x87
            }
        );
        assert_eq!(
            ops[1],
            PortOp::Index {
                port: 0x2E,
                value: 0x87
            }
        );
        assert_eq!(
            &ops[2..4],
            &[
                PortOp::Index {
                    port: 0x2E,
                    value: 0x01
                },
                PortOp::Data {
                    port: 0x2F,
                    value: 0x00
                },
            ]
        );
        assert!(ops.windows(2).any(|pair| pair
            == [
                PortOp::Index {
                    port: 0x2E,
                    value: 0x55
                },
                PortOp::Data {
                    port: 0x2F,
                    value: 0x00
                }
            ]));
        assert_eq!(
            ops[ops.len() - 2],
            PortOp::Index {
                port: 0x2E,
                value: 0x02
            }
        );
        assert_eq!(
            ops[ops.len() - 1],
            PortOp::Data {
                port: 0x2F,
                value: 0x01
            }
        );
        assert_eq!(
            data_values(&ops),
            vec![
                0x00, 0x00, 0x00, 0x00, 0x11, 0x22, 0x33, 0x11, 0x22, 0x33, 0x01
            ]
        );
        assert!(color_ops(0x4E, &[]).is_err());
        assert!(color_ops(0x4E, &[color, color]).is_err());

        let mut bus = FailBus {
            ops: Vec::new(),
            fail_from: Some(2),
            writes: 0,
        };
        assert!(apply_color(&mut bus, 0x2E, &[color]).is_ok());
        assert!(bus.ops.len() < color_ops(0x2E, &[color]).unwrap().len());
        assert!(bus.ops.len() > 4);
    }

    #[test]
    fn mode_sequences_match_native_registers() {
        let static_mode = mode_ops(0x4E, SuperIoMode::Static.value());
        assert_eq!(static_mode, mode_ops(0x4E, SuperIoMode::Direct.value()));
        assert_eq!(
            data_values(&static_mode),
            vec![
                0x00, 0x00, 0x00, 0x00, 0x0F, 0x00, 0x20, 0x0F, 0x00, 0x10, 0x01
            ]
        );
        let rainbow = mode_ops(0x2E, SuperIoMode::Rainbow.value());
        assert_eq!(
            data_values(&rainbow),
            vec![
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xA0, 0x7F, 0x00, 0x00, 0x90, 0x7F, 0x01
            ]
        );
        assert_eq!(
            rainbow
                .iter()
                .filter(|op| matches!(op, PortOp::Index { value: 0xB0, .. }))
                .count(),
            2
        );
        assert_eq!(
            data_values(&mode_ops(0x2E, SuperIoMode::Breathing.value())),
            vec![
                0x00, 0x00, 0x00, 0x00, 0x8F, 0x00, 0x20, 0x8F, 0x00, 0x10, 0x01
            ]
        );
        assert_eq!(
            data_values(&mode_ops(0x2E, MODE_FLASHING)),
            vec![
                0x00, 0x00, 0x00, 0x00, 0x0F, 0x08, 0x20, 0x0F, 0x08, 0x10, 0x01
            ]
        );
        assert!(mode_ops(0x2E, 4).is_empty());
        assert!(mode_ops(0x2E, -1).is_empty());
        assert_eq!(
            SuperIoMode::from_name("direct").unwrap().value(),
            MODE_STATIC
        );
        assert!(SuperIoMode::from_name("off").is_none());
        assert_eq!(MODE_FLAG_HAS_PER_LED_COLOR, 1 << 5);
        assert_eq!(ACTIVE_MODE, 0);
        assert_eq!(VENDOR, "Gigabyte");
        assert_eq!(DESCRIPTION, "Gigabyte SuperIO RGB Device");
        assert_eq!(ZONE_NAME, "Gigabyte Zone");
        assert_eq!(LED_NAME, "LED_C1");
        assert_eq!(location(0x2E), "SIO: 0x2E");
    }

    #[test]
    fn matcher_is_exact_vendor_and_ite8688_only() {
        assert!(board_matches(MANUFACTURER, "X570 UD"));
        assert!(board_matches(MANUFACTURER, "X570 UD WIFI"));
        assert!(board_matches(MANUFACTURER, "AX570 UD"));
        assert!(!board_matches(MANUFACTURER, "X570UD"));
        assert!(!board_matches("Gigabyte Technology Co., Ltd", BOARD_TOKEN));
        assert!(!board_matches("Gigabyte", BOARD_TOKEN));
        assert!(!board_matches("gigabyte technology co., ltd.", BOARD_TOKEN));
        assert!(chip_matches(SIO_ITE8688_ID));
        assert!(chip_matches(0x868F));
        assert!(!chip_matches(0x8680));
        assert!(!chip_matches(0x8687));
        assert!(!chip_matches(0x8690));
        assert!(!chip_matches(0x8620));
        assert_eq!(parse_sio_address("2e").unwrap(), 0x2E);
        assert_eq!(parse_sio_address("0x4E").unwrap(), 0x4E);
        assert!(parse_sio_address("2f").is_err());
        assert!(parse_sio_address("port").is_err());
        assert_eq!(SIO_ADDRESSES, [0x2E, 0x4E]);
    }

    #[test]
    fn detection_enters_both_ports_only_for_the_manufacturer() {
        assert!(detection_ops("Gigabyte").is_empty());
        let ops = detection_ops(MANUFACTURER);
        assert_eq!(
            ops.iter()
                .filter(|op| matches!(op, PortOp::Index { value: 0x87, .. }))
                .count(),
            4
        );
        assert_eq!(
            ops.iter()
                .filter(|op| matches!(op, PortOp::Read { .. }))
                .count(),
            4
        );
        assert!(ops.iter().any(|op| matches!(
            op,
            PortOp::Index {
                port: 0x2E,
                value: 0x20
            }
        )));
        assert!(ops.iter().any(|op| matches!(
            op,
            PortOp::Index {
                port: 0x4E,
                value: 0x21
            }
        )));
        let mut blocked = FailBus {
            ops: Vec::new(),
            fail_from: Some(0),
            writes: 0,
        };
        apply_detection(&mut blocked, MANUFACTURER);
        assert_eq!(
            blocked
                .ops
                .iter()
                .filter(|op| matches!(op, PortOp::Index { value: 0x87, .. }))
                .count(),
            2
        );
        assert!(
            blocked
                .ops
                .iter()
                .any(|op| matches!(op, PortOp::Index { value: 0x20, .. }))
        );
    }
}
