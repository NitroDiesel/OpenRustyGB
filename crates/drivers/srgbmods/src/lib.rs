#![forbid(unsafe_code)]

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, write_exact,
};
use std::fmt;
use std::time::Duration;

pub const OUTPUT_REPORT_LEN: usize = 65;
pub const COLORS_PER_PACKET: usize = 20;
pub const PICO_MAX_LEDS_PER_CHANNEL: usize = 512;
pub const V1_MAX_LEDS: usize = 800;
pub const V1_CONFIG_DELAY: Duration = Duration::from_millis(200);
pub const PICO_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(5);

pub const PICO_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x16D0,
    product_id: 0x1123,
    interface_number: None,
    usage_page: None,
    usage: None,
};

pub const V1_MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x16D0,
    product_id: 0x1205,
    interface_number: None,
    usage_page: None,
    usage: None,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeviceKind {
    Pico,
    LedControllerV1,
}

#[must_use]
pub fn detector_name(endpoint: &HidEndpointInfo) -> Option<&'static str> {
    if PICO_MATCH.matches(endpoint) {
        Some("SRGBmods Pico LED Controller")
    } else if V1_MATCH.matches(endpoint) {
        Some("SRGBMods LED Controller v1")
    } else {
        None
    }
}

/// Preserves the native detector's product-string discriminator after its
/// VID/PID registration filter. It intentionally does not infer the model
/// from PID alone.
#[must_use]
pub fn match_device(endpoint: &HidEndpointInfo) -> Option<DeviceKind> {
    detector_name(endpoint)?;
    match endpoint.product.as_deref() {
        Some("SRGBmods Pico LED Controller" | "Pico LED Controller") => Some(DeviceKind::Pico),
        Some("LED Controller v1") => Some(DeviceKind::LedControllerV1),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidColorCount {
    pub actual: usize,
    pub max: usize,
}

impl fmt::Display for InvalidColorCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "color count {} exceeds native maximum {}",
            self.actual, self.max
        )
    }
}

impl std::error::Error for InvalidColorCount {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidPicoChannel(pub u8);

impl fmt::Display for InvalidPicoChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Pico channel {} is invalid; expected 0 or 1", self.0)
    }
}

impl std::error::Error for InvalidPicoChannel {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PicoPacket(OutputReport<OUTPUT_REPORT_LEN>);

impl PicoPacket {
    fn colors(
        channel: u8,
        packet_id: u8,
        last_packet_id: u8,
        colors: &[Rgb8],
    ) -> Result<Self, InvalidPicoChannel> {
        if channel > 1 {
            return Err(InvalidPicoChannel(channel));
        }
        let mut bytes = [0; OUTPUT_REPORT_LEN];
        bytes[1] = packet_id;
        bytes[2] = 0;
        bytes[3] = last_packet_id;
        bytes[4] = channel + 1;
        for (index, color) in colors.iter().enumerate() {
            let offset = 5 + index * 3;
            bytes[offset] = color.r;
            bytes[offset + 1] = color.g;
            bytes[offset + 2] = color.b;
        }
        Ok(Self(OutputReport::from_array(bytes)))
    }

    #[must_use]
    pub fn keepalive() -> Self {
        let mut bytes = [0; OUTPUT_REPORT_LEN];
        // Native keepalive calls SendPacket(1, 0, 0, false, nullptr, 0).
        bytes[4] = 2;
        Self(OutputReport::from_array(bytes))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<OUTPUT_REPORT_LEN> {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PicoDirectTransaction(Vec<PicoPacket>);

impl PicoDirectTransaction {
    /// Builds native 20-RGB packet chunks for one Pico channel. An empty zone
    /// produces no writes, matching the native `num_packets == 0` loop.
    ///
    /// # Errors
    /// Rejects channels outside 0/1 and zones larger than the native 512-LED
    /// configurable maximum.
    pub fn new(channel: u8, colors: &[Rgb8]) -> Result<Self, PicoTransactionError> {
        if channel > 1 {
            return Err(InvalidPicoChannel(channel).into());
        }
        if colors.len() > PICO_MAX_LEDS_PER_CHANNEL {
            return Err(InvalidColorCount {
                actual: colors.len(),
                max: PICO_MAX_LEDS_PER_CHANNEL,
            }
            .into());
        }
        let packet_count = colors.len().div_ceil(COLORS_PER_PACKET);
        let last_packet_id = u8::try_from(packet_count).map_err(|_| InvalidColorCount {
            actual: colors.len(),
            max: PICO_MAX_LEDS_PER_CHANNEL,
        })?;
        let mut packets = Vec::with_capacity(packet_count);
        for (index, chunk) in colors.chunks(COLORS_PER_PACKET).enumerate() {
            let packet_id = u8::try_from(index + 1).map_err(|_| InvalidColorCount {
                actual: colors.len(),
                max: PICO_MAX_LEDS_PER_CHANNEL,
            })?;
            packets.push(PicoPacket::colors(
                channel,
                packet_id,
                last_packet_id,
                chunk,
            )?);
        }
        Ok(Self(packets))
    }

    #[must_use]
    pub fn packets(&self) -> &[PicoPacket] {
        &self.0
    }

    /// # Errors
    /// Stops on the first transport error or short write.
    pub fn apply<W: OutputWriter<OUTPUT_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        for packet in &self.0 {
            write_exact(writer, packet.report())?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PicoTransactionError {
    Channel(InvalidPicoChannel),
    Colors(InvalidColorCount),
}

impl fmt::Display for PicoTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Channel(error) => error.fmt(f),
            Self::Colors(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for PicoTransactionError {}

impl From<InvalidPicoChannel> for PicoTransactionError {
    fn from(value: InvalidPicoChannel) -> Self {
        Self::Channel(value)
    }
}

impl From<InvalidColorCount> for PicoTransactionError {
    fn from(value: InvalidColorCount) -> Self {
        Self::Colors(value)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct V1Packet(OutputReport<OUTPUT_REPORT_LEN>);

impl V1Packet {
    fn colors(packet_id: u8, last_packet_id: u8, colors: &[Rgb8]) -> Self {
        let mut bytes = [0; OUTPUT_REPORT_LEN];
        bytes[1] = packet_id;
        bytes[2] = last_packet_id;
        bytes[3] = 0;
        bytes[4] = 0xAA;
        for (index, color) in colors.iter().enumerate() {
            let offset = 5 + index * 3;
            bytes[offset] = color.r;
            bytes[offset + 1] = color.g;
            bytes[offset + 2] = color.b;
        }
        Self(OutputReport::from_array(bytes))
    }

    fn configuration(
        hardware_lighting: bool,
        mode: u8,
        speed: u8,
        brightness: u8,
        color: Rgb8,
        status_led: bool,
        compression: bool,
    ) -> Self {
        let mut bytes = [0; OUTPUT_REPORT_LEN];
        bytes[3] = 0;
        bytes[4] = 0xBB;
        bytes[5] = u8::from(hardware_lighting);
        bytes[8] = mode;
        bytes[9] = speed;
        bytes[10] = brightness;
        bytes[11] = color.r;
        bytes[12] = color.g;
        bytes[13] = color.b;
        bytes[14] = u8::from(status_led);
        bytes[15] = u8::from(compression);
        Self(OutputReport::from_array(bytes))
    }

    #[must_use]
    pub const fn report(&self) -> &OutputReport<OUTPUT_REPORT_LEN> {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct V1DirectTransaction {
    direct: V1Packet,
    colors: Vec<V1Packet>,
}

impl V1DirectTransaction {
    /// Builds the native `SetDirect()` configuration packet followed by the
    /// 20-RGB color chunks used by `SetChannelLEDs()`.
    ///
    /// # Errors
    /// Rejects a zone larger than the native 800-LED configurable maximum.
    pub fn new(colors: &[Rgb8]) -> Result<Self, InvalidColorCount> {
        if colors.len() > V1_MAX_LEDS {
            return Err(InvalidColorCount {
                actual: colors.len(),
                max: V1_MAX_LEDS,
            });
        }
        let packet_count = colors.len().div_ceil(COLORS_PER_PACKET);
        let last_packet_id = u8::try_from(packet_count).map_err(|_| InvalidColorCount {
            actual: colors.len(),
            max: V1_MAX_LEDS,
        })?;
        let mut packets = Vec::with_capacity(packet_count);
        for (index, chunk) in colors.chunks(COLORS_PER_PACKET).enumerate() {
            let packet_id = u8::try_from(index + 1).map_err(|_| InvalidColorCount {
                actual: colors.len(),
                max: V1_MAX_LEDS,
            })?;
            packets.push(V1Packet::colors(packet_id, last_packet_id, chunk));
        }
        Ok(Self {
            direct: V1Packet::configuration(false, 0, 0, 0, Rgb8::BLACK, false, false),
            colors: packets,
        })
    }

    #[must_use]
    pub const fn direct_packet(&self) -> &V1Packet {
        &self.direct
    }

    #[must_use]
    pub fn color_packets(&self) -> &[V1Packet] {
        &self.colors
    }

    /// # Errors
    /// Stops on the first transport error or short write.
    pub fn apply<W: OutputWriter<OUTPUT_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        self.apply_with_sleep(writer, std::thread::sleep)
    }

    /// Testable form of [`Self::apply`] preserving the native 200 ms pause
    /// after the configuration write and before color data.
    ///
    /// # Errors
    /// Stops on the first transport error or short write.
    pub fn apply_with_sleep<W, F>(
        &self,
        writer: &mut W,
        mut sleep: F,
    ) -> Result<(), ExactWriteError<W::Error>>
    where
        W: OutputWriter<OUTPUT_REPORT_LEN>,
        F: FnMut(Duration),
    {
        write_exact(writer, self.direct.report())?;
        sleep(V1_CONFIG_DELAY);
        for packet in &self.colors {
            write_exact(writer, packet.report())?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum V1Mode {
    RainbowWave,
    BreathingRandom,
    Static,
    BreathingSpecific,
}

impl V1Mode {
    #[must_use]
    pub const fn wire_value(self) -> u8 {
        match self {
            Self::RainbowWave => 0x01,
            Self::BreathingRandom => 0x02,
            Self::Static => 0x03,
            Self::BreathingSpecific => 0x04,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct V1HardwareTransaction(V1Packet);

impl V1HardwareTransaction {
    #[must_use]
    pub fn new(mode: V1Mode, speed: u8, brightness: u8, color: Rgb8) -> Self {
        Self(V1Packet::configuration(
            true,
            mode.wire_value(),
            speed,
            brightness,
            color,
            false,
            false,
        ))
    }

    #[must_use]
    pub const fn packet(&self) -> &V1Packet {
        &self.0
    }

    /// # Errors
    /// Returns a transport error or short write. This configuration is
    /// device-managed and must only be exposed behind the persistent guard.
    pub fn apply<W: OutputWriter<OUTPUT_REPORT_LEN>>(
        &self,
        writer: &mut W,
    ) -> Result<(), ExactWriteError<W::Error>> {
        self.apply_with_sleep(writer, std::thread::sleep)
    }

    /// # Errors
    /// Returns a transport error or short write.
    pub fn apply_with_sleep<W, F>(
        &self,
        writer: &mut W,
        mut sleep: F,
    ) -> Result<(), ExactWriteError<W::Error>>
    where
        W: OutputWriter<OUTPUT_REPORT_LEN>,
        F: FnMut(Duration),
    {
        write_exact(writer, self.0.report())?;
        sleep(V1_CONFIG_DELAY);
        Ok(())
    }
}

#[must_use]
pub fn description(kind: DeviceKind, name: &str) -> ControllerDescription {
    match kind {
        DeviceKind::Pico => ControllerDescription {
            name: name.into(),
            vendor: "SRGBmods.net".into(),
            description: "SRGBmods Pico LED Controller Device".into(),
            device_type: DeviceType::LedStrip,
            modes: vec![ModeDescription {
                name: "Direct".into(),
                value: 0xFFFF,
                color_mode: ModeColorMode::PerLed,
                speed: None,
                brightness: None,
            }],
            zone_names: vec![
                "Addressable RGB Header 1".into(),
                "Addressable RGB Header 2".into(),
            ],
            led_names: Vec::new(),
            capabilities: ControllerCapabilities::DIRECT_COLOR
                .union(ControllerCapabilities::PER_LED_COLOR),
        },
        DeviceKind::LedControllerV1 => ControllerDescription {
            name: name.into(),
            vendor: "SRGBmods.net".into(),
            description: "SRGBmods LED Controller V1 Device".into(),
            device_type: DeviceType::LedStrip,
            modes: vec![
                ModeDescription {
                    name: "Direct".into(),
                    value: 0xFF,
                    color_mode: ModeColorMode::PerLed,
                    speed: None,
                    brightness: None,
                },
                ModeDescription {
                    name: "Rainbow Wave".into(),
                    value: 0x01,
                    color_mode: ModeColorMode::Random,
                    speed: Some(SpeedRange {
                        min: 0x0A,
                        max: 0xFF,
                        current: 0x7F,
                    }),
                    brightness: Some(BrightnessRange {
                        min: 0,
                        max: 255,
                        current: 255,
                    }),
                },
                ModeDescription {
                    name: "Breathing".into(),
                    value: 0x04,
                    color_mode: ModeColorMode::ModeSpecific,
                    speed: Some(SpeedRange {
                        min: 0x0A,
                        max: 0xFF,
                        current: 0x7F,
                    }),
                    brightness: Some(BrightnessRange {
                        min: 0,
                        max: 255,
                        current: 255,
                    }),
                },
                ModeDescription {
                    name: "Static".into(),
                    value: 0x03,
                    color_mode: ModeColorMode::ModeSpecific,
                    speed: None,
                    brightness: Some(BrightnessRange {
                        min: 0,
                        max: 255,
                        current: 255,
                    }),
                },
            ],
            zone_names: vec!["Addressable RGB Header".into()],
            led_names: Vec::new(),
            capabilities: ControllerCapabilities::DIRECT_COLOR
                .union(ControllerCapabilities::PER_LED_COLOR)
                .union(ControllerCapabilities::EFFECTS)
                .union(ControllerCapabilities::BRIGHTNESS),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn endpoint(
        pid: u16,
        product: Option<&str>,
        interface: i32,
        page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"srgbmods-test"[..]),
            0x16D0,
            pid,
            interface,
            page,
            usage,
            None,
            product.map(Arc::from),
            None,
        )
    }

    #[test]
    fn detector_preserves_vid_pid_filter_and_product_discriminator() {
        for product in ["SRGBmods Pico LED Controller", "Pico LED Controller"] {
            assert_eq!(
                match_device(&endpoint(0x1123, Some(product), 7, 0xFF00, 9)),
                Some(DeviceKind::Pico)
            );
        }
        assert_eq!(
            match_device(&endpoint(0x1205, Some("LED Controller v1"), 2, 1, 2)),
            Some(DeviceKind::LedControllerV1)
        );
        // Native callback discriminates by product string, not by which registered PID invoked it.
        assert_eq!(
            match_device(&endpoint(0x1205, Some("Pico LED Controller"), 0, 0, 0)),
            Some(DeviceKind::Pico)
        );
        assert_eq!(
            match_device(&endpoint(0x1123, Some("LED Controller v1"), 0, 0, 0)),
            Some(DeviceKind::LedControllerV1)
        );
        assert_eq!(
            match_device(&endpoint(0x9999, Some("Pico LED Controller"), 0, 0, 0)),
            None
        );
        assert_eq!(
            match_device(&endpoint(0x1123, Some("unknown"), 0, 0, 0)),
            None
        );
        assert_eq!(match_device(&endpoint(0x1123, None, 0, 0, 0)), None);
    }

    #[test]
    fn detector_registration_names_are_preserved() {
        assert_eq!(
            detector_name(&endpoint(0x1123, None, 0, 0, 0)),
            Some("SRGBmods Pico LED Controller")
        );
        assert_eq!(
            detector_name(&endpoint(0x1205, None, 0, 0, 0)),
            Some("SRGBMods LED Controller v1")
        );
    }

    #[test]
    fn pico_chunks_are_byte_exact_and_keepalive_matches_native() {
        let colors: Vec<_> = (0..21).map(|i| Rgb8::new(i, i + 1, i + 2)).collect();
        let tx = PicoDirectTransaction::new(0, &colors).unwrap();
        assert_eq!(tx.packets().len(), 2);
        let first = tx.packets()[0].report().as_bytes();
        assert_eq!(&first[..8], &[0, 1, 0, 2, 1, 0, 1, 2]);
        assert_eq!(&first[62..65], &[19, 20, 21]);
        let second = tx.packets()[1].report().as_bytes();
        assert_eq!(&second[..8], &[0, 2, 0, 2, 1, 20, 21, 22]);
        assert!(second[8..].iter().all(|byte| *byte == 0));
        let keepalive = PicoPacket::keepalive();
        assert_eq!(&keepalive.report().as_bytes()[..5], &[0, 0, 0, 0, 2]);
        assert!(
            keepalive.report().as_bytes()[5..]
                .iter()
                .all(|byte| *byte == 0)
        );
        assert_eq!(PICO_KEEPALIVE_INTERVAL, Duration::from_secs(5));
    }

    #[test]
    fn v1_direct_config_and_color_chunks_are_byte_exact() {
        let colors: Vec<_> = (0..21).map(|i| Rgb8::new(i, i + 1, i + 2)).collect();
        let tx = V1DirectTransaction::new(&colors).unwrap();
        let config = tx.direct_packet().report().as_bytes();
        assert_eq!(
            &config[..16],
            &[0, 0, 0, 0, 0xBB, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(tx.color_packets().len(), 2);
        assert_eq!(
            &tx.color_packets()[0].report().as_bytes()[..8],
            &[0, 1, 2, 0, 0xAA, 0, 1, 2]
        );
        assert_eq!(
            &tx.color_packets()[1].report().as_bytes()[..8],
            &[0, 2, 2, 0, 0xAA, 20, 21, 22]
        );
    }

    #[test]
    fn v1_hardware_modes_and_configuration_fields_are_exact() {
        assert_eq!(V1Mode::RainbowWave.wire_value(), 0x01);
        assert_eq!(V1Mode::BreathingRandom.wire_value(), 0x02);
        assert_eq!(V1Mode::Static.wire_value(), 0x03);
        assert_eq!(V1Mode::BreathingSpecific.wire_value(), 0x04);
        let tx = V1HardwareTransaction::new(V1Mode::Static, 0x7F, 0xA5, Rgb8::new(1, 2, 3));
        assert_eq!(
            &tx.packet().report().as_bytes()[..16],
            &[0, 0, 0, 0, 0xBB, 1, 0, 0, 3, 0x7F, 0xA5, 1, 2, 3, 0, 0]
        );
    }

    #[test]
    fn descriptions_preserve_native_modes_zones_and_ranges() {
        let pico = description(DeviceKind::Pico, "registered pico");
        assert_eq!(pico.name, "registered pico");
        assert_eq!(
            pico.zone_names,
            ["Addressable RGB Header 1", "Addressable RGB Header 2"]
        );
        assert_eq!(pico.modes[0].value, 0xFFFF);
        let v1 = description(DeviceKind::LedControllerV1, "registered v1");
        assert_eq!(v1.zone_names, ["Addressable RGB Header"]);
        assert_eq!(
            v1.modes.iter().map(|mode| mode.value).collect::<Vec<_>>(),
            [0xFF, 0x01, 0x04, 0x03]
        );
        assert_eq!(
            v1.modes[1].speed,
            Some(SpeedRange {
                min: 0x0A,
                max: 0xFF,
                current: 0x7F
            })
        );
    }

    #[test]
    fn native_zone_limits_and_empty_behavior_are_enforced() {
        assert!(
            PicoDirectTransaction::new(0, &[])
                .unwrap()
                .packets()
                .is_empty()
        );
        assert!(
            V1DirectTransaction::new(&[])
                .unwrap()
                .color_packets()
                .is_empty()
        );
        assert!(PicoDirectTransaction::new(2, &[]).is_err());
        assert!(
            PicoDirectTransaction::new(0, &vec![Rgb8::BLACK; PICO_MAX_LEDS_PER_CHANNEL + 1])
                .is_err()
        );
        assert!(V1DirectTransaction::new(&vec![Rgb8::BLACK; V1_MAX_LEDS + 1]).is_err());
    }
}
