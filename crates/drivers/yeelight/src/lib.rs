#![forbid(unsafe_code)]

use std::io::{self, Write};

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};

pub const CONTROL_PORT: u16 = 55_443;
pub const MUSIC_PORT_START: u16 = 55_444;
pub const SETTINGS_KEY: &str = "YeelightDevices";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConfiguredDevice {
    pub ip: String,
    pub host_ip: String,
    pub music_mode: bool,
}

impl ConfiguredDevice {
    #[must_use]
    pub fn new(ip: impl Into<String>, host_ip: impl Into<String>, music_mode: bool) -> Self {
        Self {
            ip: ip.into(),
            host_ip: host_ip.into(),
            music_mode,
        }
    }

    #[must_use]
    pub fn location(&self) -> String {
        format!("IP: {}", self.ip)
    }
}

fn normal_command_bytes(json: &str) -> Vec<u8> {
    let mut bytes = format!("{json}\r\n").into_bytes();
    bytes.push(0);
    bytes
}

fn music_command_bytes(json: &str) -> Vec<u8> {
    format!("{json}\r\n").into_bytes()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PowerOnCommand(Vec<u8>);

impl PowerOnCommand {
    #[must_use]
    pub fn new() -> Self {
        Self(normal_command_bytes(
            r#"{"id":1,"method":"set_power","params":["on","sudden",0,2]}"#,
        ))
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// Writes the native power-on command to an already-connected control stream.
    ///
    /// # Errors
    /// Returns the underlying stream error.
    pub fn apply<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&self.0)
    }
}

impl Default for PowerOnCommand {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MusicModeCommand(Vec<u8>);

impl MusicModeCommand {
    #[must_use]
    pub fn new(host_ip: &str, port: u16) -> Self {
        let json =
            format!("{{\"id\":1,\"method\":\"set_music\",\"params\":[1,\"{host_ip}\",{port}]}}");
        Self(normal_command_bytes(&json))
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// Writes the native reverse-connection request.
    ///
    /// # Errors
    /// Returns the underlying stream error.
    pub fn apply<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ColorCommand {
    rgb: u32,
    brightness: u8,
    normal: Vec<u8>,
    music: Vec<u8>,
}

impl ColorCommand {
    #[must_use]
    pub fn new(color: Rgb8) -> Self {
        let rgb = (u32::from(color.r) << 16) | (u32::from(color.g) << 8) | u32::from(color.b);
        let maximum = color.r.max(color.g).max(color.b);
        let brightness = u8::try_from((u16::from(maximum) * 100) / 255).unwrap_or(100);
        let json = format!(
            "{{\"id\":1,\"method\":\"start_cf\",\"params\":[1,1,\"50,1,{rgb},{brightness}\"]}}"
        );
        Self {
            rgb,
            brightness,
            normal: normal_command_bytes(&json),
            music: music_command_bytes(&json),
        }
    }

    #[must_use]
    pub const fn rgb(&self) -> u32 {
        self.rgb
    }
    #[must_use]
    pub const fn brightness(&self) -> u8 {
        self.brightness
    }
    #[must_use]
    pub fn normal_bytes(&self) -> &[u8] {
        &self.normal
    }
    #[must_use]
    pub fn music_bytes(&self) -> &[u8] {
        &self.music
    }

    /// Writes one normal-mode update including the native trailing NUL.
    ///
    /// # Errors
    /// Returns the underlying stream error.
    pub fn apply_normal<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&self.normal)
    }

    /// Writes one music-mode update without a trailing NUL, matching native `send()`.
    ///
    /// # Errors
    /// Returns the underlying stream error.
    pub fn apply_music<W: Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(&self.music)
    }
}

#[must_use]
pub fn description(music_mode: bool) -> ControllerDescription {
    ControllerDescription {
        name: "Yeelight".into(),
        vendor: "Yeelight".into(),
        description: "Yeelight Device".into(),
        device_type: DeviceType::Light,
        modes: vec![ModeDescription {
            name: if music_mode { "Direct" } else { "Static" }.into(),
            value: 0,
            color_mode: ModeColorMode::PerLed,
            speed: None,
            brightness: None,
        }],
        zone_names: vec!["RGB Light".into()],
        led_names: vec!["RGB Light".into()],
        capabilities: if music_mode {
            ControllerCapabilities::DIRECT_COLOR.union(ControllerCapabilities::PER_LED_COLOR)
        } else {
            ControllerCapabilities::PER_LED_COLOR
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_and_ports_match_native() {
        let device = ConfiguredDevice::new("192.0.2.10", "192.0.2.20", true);
        assert_eq!(device.location(), "IP: 192.0.2.10");
        assert_eq!(SETTINGS_KEY, "YeelightDevices");
        assert_eq!(CONTROL_PORT, 55_443);
        assert_eq!(MUSIC_PORT_START, 55_444);
    }

    #[test]
    fn power_and_music_commands_are_byte_exact() {
        assert_eq!(
            PowerOnCommand::new().bytes(),
            b"{\"id\":1,\"method\":\"set_power\",\"params\":[\"on\",\"sudden\",0,2]}\r\n\0"
        );
        assert_eq!(
            MusicModeCommand::new("10.0.0.4", 55_444).bytes(),
            b"{\"id\":1,\"method\":\"set_music\",\"params\":[1,\"10.0.0.4\",55444]}\r\n\0"
        );
    }

    #[test]
    fn color_flow_preserves_rgb_brightness_and_terminators() {
        let command = ColorCommand::new(Rgb8::new(255, 128, 0));
        assert_eq!(command.rgb(), 0x00FF_8000);
        assert_eq!(command.brightness(), 100);
        assert_eq!(
            command.normal_bytes(),
            b"{\"id\":1,\"method\":\"start_cf\",\"params\":[1,1,\"50,1,16744448,100\"]}\r\n\0"
        );
        assert_eq!(
            command.music_bytes(),
            b"{\"id\":1,\"method\":\"start_cf\",\"params\":[1,1,\"50,1,16744448,100\"]}\r\n"
        );
    }

    #[test]
    fn brightness_truncation_matches_native() {
        assert_eq!(ColorCommand::new(Rgb8::new(127, 0, 0)).brightness(), 49);
        assert_eq!(ColorCommand::new(Rgb8::BLACK).brightness(), 0);
    }

    #[test]
    fn metadata_switches_static_to_direct_for_music_mode() {
        let standard = description(false);
        assert_eq!(standard.device_type, DeviceType::Light);
        assert_eq!(standard.modes[0].name, "Static");
        assert_eq!(standard.zone_names, ["RGB Light"]);
        let music = description(true);
        assert_eq!(music.modes[0].name, "Direct");
        assert!(
            music
                .capabilities
                .contains(ControllerCapabilities::DIRECT_COLOR)
        );
    }

    #[test]
    fn writer_failures_propagate() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "test"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert_eq!(
            ColorCommand::new(Rgb8::new(1, 2, 3))
                .apply_normal(&mut Broken)
                .unwrap_err()
                .kind(),
            io::ErrorKind::BrokenPipe
        );
    }
}
