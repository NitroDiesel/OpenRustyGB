//! Framework Desktop ARGB header, driven by the `ChromeOS` Embedded Controller.
//!
//! Direct colors travel as `EC_CMD_RGBKBD_SET_COLOR` host commands through the
//! `/dev/cros_ec` v2 ioctl. This crate owns detection, command encoding, LED
//! bookkeeping and the zone layout. It has no production [`CrosEcTransport`]:
//! issuing the ioctl needs `unsafe`, which this workspace forbids.

#![forbid(unsafe_code)]

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};

pub const DETECTOR_NAME: &str = "Framework Desktop";
pub const DEVICE_NAME: &str = "Framework Desktop";
pub const VENDOR_NAME: &str = "Framework";
pub const DEVICE_DESCRIPTION: &str = "Framework Desktop ARGB Header (cros_ec)";
pub const DEFAULT_ZONE_NAME: &str = "ARGB Header";
pub const CROS_EC_DEVICE: &str = "/dev/cros_ec";
/// Native reads `board_vendor` and `product_name` through two sysfs aliases of
/// this one directory.
pub const DMI_DIR: &str = "/sys/class/dmi/id";

/// `EC_RGBKBD_MAX_KEY_COUNT` in the EC firmware.
pub const MAX_LEDS: usize = 128;
pub const LEDS_PER_COMMAND: usize = 64;
/// LEDs on the Cooler Master fan sold with the Framework Desktop.
pub const FAN_LEDS: usize = 8;

pub const EC_CMD_RGBKBD_SET_COLOR: u32 = 0x013A;
/// `_IOWR(0xEC, 0, struct cros_ec_command_v2)`. The size field covers only the
/// 20-byte header because the kernel structure ends in a flexible array.
pub const CROS_EC_DEV_IOCXCMD_V2: u32 = 0xC014_EC00;
pub const HEADER_LEN: usize = 20;
pub const DATA_LEN: usize = 256;

/// Matches the DMI board vendor and product name. Framework laptops and
/// Chromebooks also expose `cros_ec`, so the product prefix is required.
#[must_use]
pub fn matches_system(board_vendor: &str, product_name: &str) -> bool {
    board_vendor == "Framework" && product_name.starts_with("Desktop")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Detection {
    /// The DMI identity is not a Framework Desktop.
    OtherSystem,
    /// The system matches but the EC character device is absent.
    DeviceMissing,
    /// The system matches and the EC character device exists.
    Found,
}

/// Checks the DMI identity, then whether the EC device exists. The device is
/// never opened, so `Found` does not prove read/write permission.
///
/// # Errors
///
/// Returns the error when the EC device path cannot be examined.
pub fn detect_at(dmi_dir: &Path, device: &Path) -> io::Result<Detection> {
    let board_vendor = read_dmi_value(&dmi_dir.join("board_vendor"));
    let product_name = read_dmi_value(&dmi_dir.join("product_name"));
    if !matches_system(&board_vendor, &product_name) {
        return Ok(Detection::OtherSystem);
    }
    if device.try_exists()? {
        Ok(Detection::Found)
    } else {
        Ok(Detection::DeviceMissing)
    }
}

/// First line of a DMI attribute. Unreadable attributes are empty, as in native.
fn read_dmi_value(path: &Path) -> String {
    fs::read_to_string(path)
        .ok()
        .and_then(|contents| contents.lines().next().map(str::to_owned))
        .unwrap_or_default()
}

/// `struct cros_ec_command_v2` with the native 256-byte data buffer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrosEcCommand {
    pub version: u32,
    pub command: u32,
    pub outsize: u32,
    pub insize: u32,
    /// Filled in by the EC. Zero means success.
    pub result: u32,
    pub data: [u8; DATA_LEN],
}

impl CrosEcCommand {
    fn set_color(start: u8, colors: &[Rgb8]) -> Self {
        let count = u8::try_from(colors.len()).expect("a chunk holds at most 64 LEDs");
        let mut data = [0; DATA_LEN];
        data[0] = start;
        data[1] = count;
        for (slot, color) in data[2..].as_chunks_mut::<3>().0.iter_mut().zip(colors) {
            slot.copy_from_slice(&[color.r, color.g, color.b]);
        }
        Self {
            version: 0,
            command: EC_CMD_RGBKBD_SET_COLOR,
            outsize: 2 + 3 * u32::from(count),
            insize: 0,
            result: 0,
            data,
        }
    }

    /// The `outsize` request bytes: start index, LED count, then RGB triplets.
    #[must_use]
    pub fn payload(&self) -> &[u8] {
        let len = usize::try_from(self.outsize).unwrap_or(DATA_LEN);
        &self.data[..len.min(DATA_LEN)]
    }

    /// The exact ioctl argument in the kernel's native byte order.
    #[must_use]
    pub fn to_ne_bytes(&self) -> [u8; HEADER_LEN + DATA_LEN] {
        let mut bytes = [0; HEADER_LEN + DATA_LEN];
        let header = [
            self.version,
            self.command,
            self.outsize,
            self.insize,
            self.result,
        ];
        for (slot, value) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(header) {
            slot.copy_from_slice(&value.to_ne_bytes());
        }
        bytes[HEADER_LEN..].copy_from_slice(&self.data);
        bytes
    }
}

/// Builds the host commands for one update. Colors past [`MAX_LEDS`] are
/// dropped and the rest are split into chunks of [`LEDS_PER_COMMAND`].
#[must_use]
pub fn color_commands(colors: &[Rgb8]) -> Vec<CrosEcCommand> {
    let colors = &colors[..colors.len().min(MAX_LEDS)];
    (0u8..)
        .step_by(LEDS_PER_COMMAND)
        .zip(colors.chunks(LEDS_PER_COMMAND))
        .map(|(start, chunk)| CrosEcCommand::set_color(start, chunk))
        .collect()
}

/// Executes one host command against an already opened EC device.
pub trait CrosEcTransport {
    /// Issues `request` with `command`, then stores the EC status in
    /// [`CrosEcCommand::result`].
    ///
    /// # Errors
    ///
    /// Returns the ioctl error.
    fn transfer(&mut self, request: u32, command: &mut CrosEcCommand) -> io::Result<()>;
}

#[derive(Debug)]
pub enum FailureReason {
    Transport(io::Error),
    EcResult(u32),
}

#[derive(Debug)]
pub struct CommandFailure {
    pub start_led: u8,
    pub reason: FailureReason,
}

/// Every command that failed during one update. Native logs each failure and
/// still sends the remaining chunks, so this can hold more than one.
#[derive(Debug)]
pub struct UpdateError(pub Vec<CommandFailure>);

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EC_CMD_RGBKBD_SET_COLOR failed")?;
        for failure in &self.0 {
            write!(f, "; from LED {}: ", failure.start_led)?;
            match &failure.reason {
                FailureReason::Transport(error) => write!(f, "ioctl error: {error}")?,
                FailureReason::EcResult(code) => write!(f, "EC error {code}")?,
            }
        }
        Ok(())
    }
}

impl std::error::Error for UpdateError {}

/// Direct-mode writer that remembers the previous LED count.
#[derive(Debug)]
pub struct FrameworkDesktop<T> {
    transport: T,
    last_led_count: usize,
}

impl<T: CrosEcTransport> FrameworkDesktop<T> {
    pub const fn new(transport: T) -> Self {
        Self {
            transport,
            last_led_count: 0,
        }
    }

    /// Sends one Direct update. The EC keeps refreshing every LED it has been
    /// sent since boot, so LEDs dropped since the last update go black once.
    ///
    /// # Errors
    ///
    /// Returns every failed command after attempting all of them.
    pub fn set_leds(&mut self, colors: &[Rgb8]) -> Result<(), UpdateError> {
        let mut frame = colors.to_vec();
        frame.resize(colors.len().max(self.last_led_count), Rgb8::BLACK);
        self.last_led_count = colors.len();

        let mut failures = Vec::new();
        for mut command in color_commands(&frame) {
            let reason = match self
                .transport
                .transfer(CROS_EC_DEV_IOCXCMD_V2, &mut command)
            {
                Err(error) => FailureReason::Transport(error),
                Ok(()) if command.result != 0 => FailureReason::EcResult(command.result),
                Ok(()) => continue,
            };
            failures.push(CommandFailure {
                start_led: command.data[0],
                reason,
            });
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(UpdateError(failures))
        }
    }
}

/// Default layout of the single resizable zone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ZoneLayout {
    /// The eight-LED fan ring: index 0 on top, then counter-clockwise when
    /// facing the fan. `None` marks the empty center.
    FanMatrix([[Option<u8>; 3]; 3]),
    Linear,
}

pub const FAN_MATRIX: [[Option<u8>; 3]; 3] = [
    [Some(1), Some(0), Some(7)],
    [Some(2), None, Some(6)],
    [Some(3), Some(4), Some(5)],
];

#[must_use]
pub const fn zone_layout(led_count: usize) -> ZoneLayout {
    if led_count == FAN_LEDS {
        ZoneLayout::FanMatrix(FAN_MATRIX)
    } else {
        ZoneLayout::Linear
    }
}

/// Describes the controller for a zone name and size. Sizes are limited to
/// [`MAX_LEDS`]. Use [`DEFAULT_ZONE_NAME`] and [`FAN_LEDS`] for the defaults.
#[must_use]
pub fn description(zone_name: &str, led_count: usize) -> ControllerDescription {
    ControllerDescription {
        name: DEVICE_NAME.into(),
        vendor: VENDOR_NAME.into(),
        description: DEVICE_DESCRIPTION.into(),
        device_type: DeviceType::Motherboard,
        modes: vec![ModeDescription {
            name: "Direct".into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec![zone_name.into()],
        led_names: (1..=led_count.min(MAX_LEDS))
            .map(|number| format!("{zone_name}, LED {number}"))
            .collect(),
        capabilities: ControllerCapabilities::PER_LED_COLOR,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Recorder {
        commands: Vec<CrosEcCommand>,
        ioctl_errors: Vec<u8>,
        ec_result: u32,
    }

    impl CrosEcTransport for Recorder {
        fn transfer(&mut self, request: u32, command: &mut CrosEcCommand) -> io::Result<()> {
            assert_eq!(request, CROS_EC_DEV_IOCXCMD_V2);
            self.commands.push(command.clone());
            if self.ioctl_errors.contains(&command.data[0]) {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            command.result = self.ec_result;
            Ok(())
        }
    }

    fn spans(commands: &[CrosEcCommand]) -> Vec<(u8, u8, u32)> {
        commands
            .iter()
            .map(|command| (command.data[0], command.data[1], command.outsize))
            .collect()
    }

    #[test]
    fn only_framework_desktops_match() {
        assert!(matches_system("Framework", "Desktop"));
        assert!(matches_system(
            "Framework",
            "Desktop (AMD Ryzen AI Max 300 Series)"
        ));
        assert!(!matches_system("Framework", "Laptop 16"));
        assert!(!matches_system("Framework", "My Desktop"));
        assert!(!matches_system("framework", "Desktop"));
        assert!(!matches_system("Framework Computer", "Desktop"));
        assert!(!matches_system("", ""));
    }

    #[test]
    fn detection_reads_first_dmi_line_and_requires_the_device() {
        let root = tempfile::tempdir().unwrap();
        let device = root.path().join("cros_ec");
        let detect = || detect_at(root.path(), &device).unwrap();

        assert_eq!(detect(), Detection::OtherSystem);
        fs::write(root.path().join("board_vendor"), "Framework\n").unwrap();
        fs::write(root.path().join("product_name"), "Laptop 13\n").unwrap();
        fs::write(&device, "").unwrap();
        assert_eq!(detect(), Detection::OtherSystem);

        fs::write(root.path().join("product_name"), "Desktop (AMD)\n").unwrap();
        assert_eq!(detect(), Detection::Found);
        fs::remove_file(&device).unwrap();
        assert_eq!(detect(), Detection::DeviceMissing);
    }

    #[test]
    fn ioctl_number_encodes_read_write_header_size_and_type() {
        let size = u32::try_from(HEADER_LEN).unwrap();
        assert_eq!(
            CROS_EC_DEV_IOCXCMD_V2,
            (3 << 30) | (size << 16) | (0xEC << 8)
        );
    }

    #[test]
    fn set_color_command_matches_the_native_structure() {
        let commands = color_commands(&[Rgb8::new(1, 2, 3), Rgb8::new(0xFF, 0x80, 0)]);
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].payload(), [0, 2, 1, 2, 3, 0xFF, 0x80, 0]);

        let bytes = commands[0].to_ne_bytes();
        assert_eq!(bytes.len(), 276);
        assert_eq!(bytes[0..4], 0u32.to_ne_bytes());
        assert_eq!(bytes[4..8], 0x013Au32.to_ne_bytes());
        assert_eq!(bytes[8..12], 8u32.to_ne_bytes());
        assert_eq!(bytes[12..20], [0; 8]);
        assert_eq!(bytes[20..28], [0, 2, 1, 2, 3, 0xFF, 0x80, 0]);
        assert!(bytes[28..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn updates_split_at_64_and_stop_at_128() {
        let frame = |count| vec![Rgb8::new(9, 8, 7); count];
        assert_eq!(color_commands(&[]), []);
        assert_eq!(spans(&color_commands(&frame(64))), [(0, 64, 194)]);
        assert_eq!(
            spans(&color_commands(&frame(65))),
            [(0, 64, 194), (64, 1, 5)]
        );
        let full = [(0, 64, 194), (64, 64, 194)];
        assert_eq!(spans(&color_commands(&frame(128))), full);
        assert_eq!(spans(&color_commands(&frame(200))), full);
        assert_eq!(color_commands(&frame(128))[1].payload()[191..], [9, 8, 7]);
    }

    #[test]
    fn shrinking_blanks_dropped_leds_once() {
        let mut device = FrameworkDesktop::new(Recorder::default());
        let red = Rgb8::new(255, 0, 0);
        device.set_leds(&[red; 3]).unwrap();
        device.set_leds(&[red]).unwrap();
        device.set_leds(&[red]).unwrap();
        device.set_leds(&[]).unwrap();
        device.set_leds(&[]).unwrap();

        let sent: Vec<_> = device
            .transport
            .commands
            .iter()
            .map(CrosEcCommand::payload)
            .collect();
        assert_eq!(
            sent,
            [
                &[0, 3, 255, 0, 0, 255, 0, 0, 255, 0, 0][..],
                &[0, 3, 255, 0, 0, 0, 0, 0, 0, 0, 0],
                &[0, 1, 255, 0, 0],
                &[0, 1, 0, 0, 0],
            ]
        );
    }

    #[test]
    fn a_failed_chunk_does_not_stop_the_next_one() {
        let mut device = FrameworkDesktop::new(Recorder {
            ioctl_errors: vec![0],
            ec_result: 3,
            ..Recorder::default()
        });
        let UpdateError(failures) = device.set_leds(&[Rgb8::BLACK; 65]).unwrap_err();
        assert_eq!(device.transport.commands.len(), 2);
        assert_eq!(failures.len(), 2);
        assert_eq!(failures[0].start_led, 0);
        assert!(matches!(failures[0].reason, FailureReason::Transport(_)));
        assert_eq!(failures[1].start_led, 64);
        assert!(matches!(failures[1].reason, FailureReason::EcResult(3)));
        assert!(UpdateError(failures).to_string().contains("EC error 3"));
    }

    #[test]
    fn description_and_layout_follow_the_zone_size() {
        let fan = description(DEFAULT_ZONE_NAME, FAN_LEDS);
        assert_eq!(fan.name, "Framework Desktop");
        assert_eq!(fan.device_type, DeviceType::Motherboard);
        assert_eq!(fan.modes.len(), 1);
        assert_eq!(fan.zone_names, ["ARGB Header"]);
        assert_eq!(fan.led_names.len(), 8);
        assert_eq!(fan.led_names[0], "ARGB Header, LED 1");
        assert_eq!(zone_layout(FAN_LEDS), ZoneLayout::FanMatrix(FAN_MATRIX));

        assert_eq!(zone_layout(0), ZoneLayout::Linear);
        assert_eq!(zone_layout(9), ZoneLayout::Linear);
        assert_eq!(description("Strip", 0).led_names.len(), 0);
        assert_eq!(description("Strip", 500).led_names.len(), MAX_LEDS);
        assert_eq!(description("Strip", 2).led_names[1], "Strip, LED 2");
    }
}
