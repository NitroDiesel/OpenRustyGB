//! Corsair Hydro Series PRO RGB AIO family (`Controllers/CorsairHydroController`).
//!
//! Native detection opens libusb by VID/PID and claims interface 0. Lighting is
//! bulk OUT `0x01` / IN `0x81` after two vendor control transfers. Direct is
//! `SetFixed`: color packet `0x56` then apply-shift `0x55 0x01`. Hardware
//! effects (blink/pulse/shift) persist on the device and are not on the one-shot
//! Direct CLI.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription,
    Rgb8, SpeedRange,
};
use openrustygb_driver_api::{BulkIo, ControlOut};

pub const VENDOR_ID: u16 = 0x1B1C;
pub const H150I_PRO_RGB_PID: u16 = 0x0C12;
pub const H115I_PRO_RGB_PID: u16 = 0x0C13;
pub const H100I_PRO_RGB_PID: u16 = 0x0C15;
pub const INTERFACE_NUMBER: u8 = 0;
pub const BULK_OUT: u8 = 0x01;
pub const BULK_IN: u8 = 0x81;
pub const APPLY_REPLY_LEN: usize = 3;
pub const FIRMWARE_REPLY_LEN: usize = 7;
pub const MAX_COLORS: usize = 7;

pub const PRODUCT_IDS: [u16; 3] = [H100I_PRO_RGB_PID, H115I_PRO_RGB_PID, H150I_PRO_RGB_PID];

pub const CMD_FIRMWARE: u8 = 0xAA;
pub const CMD_SPEED: u8 = 0x53;
pub const CMD_APPLY_PULSE: u8 = 0x52;
pub const CMD_APPLY_SHIFT: u8 = 0x55;
pub const CMD_COLORS: u8 = 0x56;
pub const CMD_APPLY_BLINK: u8 = 0x58;

pub const MODE_DIRECT: u32 = 0;
pub const MODE_BLINKING: u32 = 1;
pub const MODE_COLOR_SHIFT: u32 = 2;
pub const MODE_PULSING: u32 = 3;

#[derive(Debug)]
pub enum Error<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    EmptyColors,
    TooManyColors(usize),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => {
                write!(formatter, "Corsair Hydro USB transport failed: {error}")
            }
            Self::ShortWrite { expected, actual } => {
                write!(
                    formatter,
                    "short Corsair Hydro write: expected {expected}, got {actual}"
                )
            }
            Self::EmptyColors => formatter.write_str("Corsair Hydro requires at least one color"),
            Self::TooManyColors(count) => write!(
                formatter,
                "Corsair Hydro color count {count} does not fit the native 23-byte buffer"
            ),
        }
    }
}

impl<E: fmt::Debug + fmt::Display> std::error::Error for Error<E> {}

#[must_use]
pub const fn matches_ids(vendor_id: u16, product_id: u16) -> bool {
    vendor_id == VENDOR_ID
        && (product_id == H100I_PRO_RGB_PID
            || product_id == H115I_PRO_RGB_PID
            || product_id == H150I_PRO_RGB_PID)
}

#[must_use]
pub const fn device_name(product_id: u16) -> Option<&'static str> {
    match product_id {
        H100I_PRO_RGB_PID => Some("Corsair H100i PRO RGB"),
        H115I_PRO_RGB_PID => Some("Corsair H115i PRO RGB"),
        H150I_PRO_RGB_PID => Some("Corsair H150i PRO RGB"),
        _ => None,
    }
}

/// Native constructor control transfers (`0x40/0x00/0xFFFF` then `0x40/0x02/0x0002`).
///
/// # Errors
///
/// Returns the first control-transfer error.
pub fn initialize<D>(device: &mut D) -> Result<(), Error<<D as ControlOut>::Error>>
where
    D: ControlOut,
{
    device
        .write_control(0x40, 0x00, 0xFFFF, 0x0000)
        .map_err(Error::Transport)?;
    device
        .write_control(0x40, 0x02, 0x0002, 0x0000)
        .map_err(Error::Transport)?;
    Ok(())
}

/// Builds the native `0x56` color payload. A single color is duplicated because
/// the firmware requires two RGB triples before it will update.
///
/// # Errors
///
/// Returns empty or overflow errors.
pub fn color_packet(colors: &[Rgb8]) -> Result<Vec<u8>, Error<std::io::Error>> {
    if colors.is_empty() {
        return Err(Error::EmptyColors);
    }
    let wire_count = if colors.len() == 1 { 2 } else { colors.len() };
    if wire_count > MAX_COLORS {
        return Err(Error::TooManyColors(colors.len()));
    }
    let count = u8::try_from(wire_count).map_err(|_| Error::TooManyColors(colors.len()))?;
    let mut packet = vec![CMD_COLORS, count];
    for color in colors {
        packet.extend_from_slice(&[color.r, color.g, color.b]);
    }
    if colors.len() == 1 {
        packet.extend_from_slice(&[colors[0].r, colors[0].g, colors[0].b]);
    }
    Ok(packet)
}

#[must_use]
pub fn apply_command(command: u8) -> [u8; 2] {
    [command, 0x01]
}

#[must_use]
pub fn speed_packet(speed: u8) -> [u8; 2] {
    [CMD_SPEED, speed]
}

#[must_use]
pub fn firmware_request() -> [u8; 1] {
    [CMD_FIRMWARE]
}

#[must_use]
pub fn parse_firmware(reply: &[u8]) -> Option<String> {
    if reply.len() < FIRMWARE_REPLY_LEN {
        return None;
    }
    Some(format!(
        "{}.{}.{}.{}",
        reply[3], reply[4], reply[5], reply[6]
    ))
}

fn write_then_read<D>(
    device: &mut D,
    packet: &[u8],
    reply_len: usize,
) -> Result<usize, Error<<D as BulkIo>::Error>>
where
    D: BulkIo,
{
    let written = device
        .write_bulk(BULK_OUT, packet)
        .map_err(Error::Transport)?;
    if written != packet.len() {
        return Err(Error::ShortWrite {
            expected: packet.len(),
            actual: written,
        });
    }
    let mut reply = vec![0_u8; reply_len];
    device
        .read_bulk(BULK_IN, &mut reply)
        .map_err(Error::Transport)
}

/// Native constructor firmware query (`0xAA` then a 7-byte read).
///
/// # Errors
///
/// Returns a short write or transport error.
pub fn query_firmware<D>(device: &mut D) -> Result<Option<String>, Error<<D as BulkIo>::Error>>
where
    D: BulkIo,
{
    let mut reply = [0_u8; FIRMWARE_REPLY_LEN];
    let written = device
        .write_bulk(BULK_OUT, &firmware_request())
        .map_err(Error::Transport)?;
    if written != 1 {
        return Err(Error::ShortWrite {
            expected: 1,
            actual: written,
        });
    }
    let read = device
        .read_bulk(BULK_IN, &mut reply)
        .map_err(Error::Transport)?;
    Ok(parse_firmware(&reply[..read.min(FIRMWARE_REPLY_LEN)]))
}

/// One-shot Direct: constructor init, color packet, apply-shift. Does not send
/// blink/pulse hardware effects.
///
/// # Errors
///
/// Returns a color-count, short-write, or transport error.
pub fn apply_direct<D>(device: &mut D, colors: &[Rgb8]) -> Result<(), Error<<D as BulkIo>::Error>>
where
    D: BulkIo + ControlOut<Error = <D as BulkIo>::Error>,
{
    let packet = match color_packet(colors) {
        Ok(packet) => packet,
        Err(Error::EmptyColors) => return Err(Error::EmptyColors),
        Err(Error::TooManyColors(count)) => return Err(Error::TooManyColors(count)),
        Err(Error::Transport(_) | Error::ShortWrite { .. }) => {
            return Err(Error::EmptyColors);
        }
    };
    initialize(device)?;
    write_then_read(device, &packet, APPLY_REPLY_LEN)?;
    write_then_read(device, &apply_command(CMD_APPLY_SHIFT), APPLY_REPLY_LEN)?;
    Ok(())
}

#[must_use]
pub fn description(product_id: u16) -> ControllerDescription {
    ControllerDescription {
        name: device_name(product_id)
            .unwrap_or("Corsair Hydro Series Device")
            .into(),
        vendor: "Corsair".into(),
        description: "Corsair Hydro Series Device".into(),
        device_type: DeviceType::Cooler,
        modes: vec![
            ModeDescription {
                name: "Direct".into(),
                value: MODE_DIRECT,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: None,
            },
            ModeDescription {
                name: "Blinking".into(),
                value: MODE_BLINKING,
                color_mode: ModeColorMode::ModeSpecific,
                speed: Some(SpeedRange {
                    min: 0x0F,
                    max: 0x05,
                    current: 0x0A,
                }),
                brightness: None,
            },
            ModeDescription {
                name: "Color Shift".into(),
                value: MODE_COLOR_SHIFT,
                color_mode: ModeColorMode::ModeSpecific,
                speed: Some(SpeedRange {
                    min: 0x46,
                    max: 0x0F,
                    current: 0x28,
                }),
                brightness: None,
            },
            ModeDescription {
                name: "Pulsing".into(),
                value: MODE_PULSING,
                color_mode: ModeColorMode::ModeSpecific,
                speed: Some(SpeedRange {
                    min: 0x50,
                    max: 0x1E,
                    current: 0x37,
                }),
                brightness: None,
            },
        ],
        zone_names: vec!["Pump Zone".into()],
        led_names: vec!["Pump LED".into()],
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Fake {
        out: Vec<Vec<u8>>,
        controls: Vec<(u8, u8, u16, u16)>,
        read_len: usize,
        write_limit: Option<usize>,
    }

    impl BulkIo for Fake {
        type Error = std::io::Error;

        fn write_bulk(&mut self, _endpoint: u8, data: &[u8]) -> Result<usize, Self::Error> {
            self.out.push(data.to_vec());
            Ok(self.write_limit.unwrap_or(data.len()).min(data.len()))
        }

        fn read_bulk(&mut self, _endpoint: u8, data: &mut [u8]) -> Result<usize, Self::Error> {
            Ok(self.read_len.min(data.len()))
        }
    }

    impl ControlOut for Fake {
        type Error = std::io::Error;

        fn write_control(
            &mut self,
            request_type: u8,
            request: u8,
            value: u16,
            index: u16,
        ) -> Result<(), Self::Error> {
            self.controls.push((request_type, request, value, index));
            Ok(())
        }
    }

    #[test]
    fn matcher_is_vid_pid_for_every_native_detector() {
        assert!(matches_ids(VENDOR_ID, H100I_PRO_RGB_PID));
        assert!(matches_ids(VENDOR_ID, H115I_PRO_RGB_PID));
        assert!(matches_ids(VENDOR_ID, H150I_PRO_RGB_PID));
        assert!(!matches_ids(VENDOR_ID, 0x0C09));
        assert!(!matches_ids(0x1B1D, H100I_PRO_RGB_PID));
        assert_eq!(
            device_name(H100I_PRO_RGB_PID),
            Some("Corsair H100i PRO RGB")
        );
        assert_eq!(
            device_name(H115I_PRO_RGB_PID),
            Some("Corsair H115i PRO RGB")
        );
        assert_eq!(
            device_name(H150I_PRO_RGB_PID),
            Some("Corsair H150i PRO RGB")
        );
        assert_eq!(device_name(0x0C09), None);
    }

    #[test]
    fn single_color_packet_duplicates_the_triple() {
        let packet = color_packet(&[Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(packet, vec![0x56, 2, 1, 2, 3, 1, 2, 3]);
    }

    #[test]
    fn two_color_packet_keeps_native_count() {
        let packet = color_packet(&[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(packet, vec![0x56, 2, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn empty_and_overflow_colors_are_rejected_before_write() {
        assert!(matches!(color_packet(&[]), Err(Error::EmptyColors)));
        let too_many = vec![Rgb8::BLACK; 8];
        assert!(matches!(
            color_packet(&too_many),
            Err(Error::TooManyColors(8))
        ));
    }

    #[test]
    fn apply_packets_match_native_bytes() {
        assert_eq!(apply_command(CMD_APPLY_BLINK), [0x58, 0x01]);
        assert_eq!(apply_command(CMD_APPLY_PULSE), [0x52, 0x01]);
        assert_eq!(apply_command(CMD_APPLY_SHIFT), [0x55, 0x01]);
        assert_eq!(speed_packet(0x0A), [0x53, 0x0A]);
        assert_eq!(firmware_request(), [0xAA]);
    }

    #[test]
    fn firmware_parse_uses_bytes_3_to_6() {
        assert_eq!(
            parse_firmware(&[0, 0, 0, 1, 2, 3, 4]),
            Some("1.2.3.4".into())
        );
        assert_eq!(parse_firmware(&[0, 0, 0, 1]), None);
    }

    #[test]
    fn query_firmware_writes_aa_and_parses_seven_byte_reply() {
        let mut fake = Fake {
            read_len: 7,
            ..Fake::default()
        };
        let version = query_firmware(&mut fake).unwrap();
        assert_eq!(fake.out, vec![vec![0xAA]]);
        assert_eq!(version, Some("0.0.0.0".into()));
    }

    #[test]
    fn initialize_sends_the_two_native_control_transfers() {
        let mut fake = Fake::default();
        initialize(&mut fake).unwrap();
        assert_eq!(
            fake.controls,
            [(0x40, 0x00, 0xFFFF, 0), (0x40, 0x02, 0x0002, 0)]
        );
    }

    #[test]
    fn apply_direct_inits_then_writes_colors_and_shift() {
        let mut fake = Fake {
            read_len: 3,
            ..Fake::default()
        };
        apply_direct(&mut fake, &[Rgb8::new(9, 8, 7)]).unwrap();
        assert_eq!(
            fake.controls,
            [(0x40, 0x00, 0xFFFF, 0), (0x40, 0x02, 0x0002, 0)]
        );
        assert_eq!(
            fake.out,
            vec![vec![0x56, 2, 9, 8, 7, 9, 8, 7], vec![0x55, 0x01]]
        );
    }

    #[test]
    fn apply_direct_rejects_empty_before_any_bulk_write() {
        let mut fake = Fake::default();
        assert!(matches!(
            apply_direct(&mut fake, &[]),
            Err(Error::EmptyColors)
        ));
        assert!(fake.out.is_empty());
        assert!(fake.controls.is_empty());
    }

    #[test]
    fn short_color_write_fails() {
        let mut fake = Fake {
            write_limit: Some(1),
            read_len: 3,
            ..Fake::default()
        };
        assert!(matches!(
            apply_direct(&mut fake, &[Rgb8::new(1, 2, 3)]),
            Err(Error::ShortWrite {
                expected: 8,
                actual: 1
            })
        ));
    }

    #[test]
    fn description_preserves_native_modes_zone_and_led() {
        let desc = description(H100I_PRO_RGB_PID);
        assert_eq!(desc.name, "Corsair H100i PRO RGB");
        assert_eq!(desc.vendor, "Corsair");
        assert_eq!(desc.description, "Corsair Hydro Series Device");
        assert_eq!(desc.device_type, DeviceType::Cooler);
        assert_eq!(desc.zone_names, ["Pump Zone"]);
        assert_eq!(desc.led_names, ["Pump LED"]);
        assert_eq!(desc.modes[0].name, "Direct");
        assert_eq!(desc.modes[1].name, "Blinking");
        assert_eq!(desc.modes[2].name, "Color Shift");
        assert_eq!(desc.modes[3].name, "Pulsing");
        assert_eq!(desc.modes[1].speed.unwrap().min, 0x0F);
        assert_eq!(desc.modes[1].speed.unwrap().max, 0x05);
        assert_eq!(desc.modes[1].speed.unwrap().current, 0x0A);
        assert!(
            desc.capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
        assert!(desc.capabilities.contains(ControllerCapabilities::EFFECTS));
    }
}
