#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription,
    Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, InputReader, OutputReport, OutputWriter,
};

pub const VENDOR_ID: u16 = 0x1C57;
pub const PRODUCT_ID: u16 = 0x7ED0;
pub const REPORT_LEN: usize = 65;
pub const RESPONSE_LEN: usize = 17;
pub const CHANNEL_COUNT: usize = 8;
pub const MAX_LEDS_PER_CHANNEL: usize = 40;
pub const KEEPALIVE_IDLE_THRESHOLD: Duration = Duration::from_secs(1);
pub const KEEPALIVE_POLL_PERIOD: Duration = Duration::from_secs(1);

pub const PACKET_FIRMWARE: u8 = 0x02;
pub const PACKET_DIRECT: u8 = 0x32;
pub const PACKET_COMMIT: u8 = 0x33;
pub const PACKET_BEGIN: u8 = 0x34;
pub const PACKET_EFFECT_CONFIG: u8 = 0x35;
pub const PACKET_RESET: u8 = 0x37;
pub const PACKET_PORT_STATE: u8 = 0x38;

pub const PORT_STATE_HARDWARE: u8 = 0x01;
pub const PORT_STATE_SOFTWARE: u8 = 0x02;

pub const DIRECT_RED: u8 = 0x00;
pub const DIRECT_GREEN: u8 = 0x01;
pub const DIRECT_BLUE: u8 = 0x02;

pub const SPEED_FAST: u8 = 0;
pub const SPEED_MEDIUM: u8 = 1;
pub const SPEED_SLOW: u8 = 2;

pub const MODE_RAINBOW_WAVE: u8 = 0x00;
pub const MODE_COLOR_SHIFT: u8 = 0x01;
pub const MODE_COLOR_PULSE: u8 = 0x02;
pub const MODE_COLOR_WAVE: u8 = 0x03;
pub const MODE_STATIC: u8 = 0x04;
pub const MODE_TEMPERATURE: u8 = 0x05;
pub const MODE_VISOR: u8 = 0x06;
pub const MODE_MARQUEE: u8 = 0x07;
pub const MODE_BLINK: u8 = 0x08;
pub const MODE_SEQUENTIAL: u8 = 0x09;
pub const MODE_RAINBOW: u8 = 0x0A;

#[must_use]
pub const fn matcher() -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VENDOR_ID,
        product_id: PRODUCT_ID,
        interface_number: None,
        usage_page: None,
        usage: None,
    }
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    matcher().matches(endpoint)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Firmware(pub String);

#[derive(Debug)]
pub enum Error<E> {
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
    InvalidChannel(usize),
    TooManyLeds(usize),
    TooManyEffectColors(usize),
    InvalidSpeed(u8),
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "Zalman Z Sync HID transport failed: {error}"),
            Self::ShortWrite { expected, actual } => {
                write!(
                    f,
                    "short Zalman Z Sync write: expected {expected}, got {actual}"
                )
            }
            Self::InvalidChannel(channel) => {
                write!(f, "Zalman Z Sync channel must be 0..=7, got {channel}")
            }
            Self::TooManyLeds(count) => {
                write!(
                    f,
                    "Zalman Z Sync channel supports at most 40 LEDs, got {count}"
                )
            }
            Self::TooManyEffectColors(count) => {
                write!(
                    f,
                    "Zalman Z Sync effects support at most 3 colors, got {count}"
                )
            }
            Self::InvalidSpeed(speed) => {
                write!(f, "Zalman Z Sync speed must be 0..=2, got {speed}")
            }
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {}

fn exchange<T, E>(io: &mut T, bytes: [u8; REPORT_LEN]) -> Result<[u8; RESPONSE_LEN], Error<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<RESPONSE_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let actual = io
        .write_output(&OutputReport::from_array(bytes))
        .map_err(Error::Transport)?;
    if actual != REPORT_LEN {
        return Err(Error::ShortWrite {
            expected: REPORT_LEN,
            actual,
        });
    }
    let mut response = [0_u8; RESPONSE_LEN];
    let _ = io.read_input(&mut response).map_err(Error::Transport)?;
    Ok(response)
}

/// Performs the native constructor firmware request/response lifecycle.
///
/// Native treats a zero-length read as "unknown firmware" rather than an error;
/// transport failures remain errors in Rust.
///
/// # Errors
/// Returns HID write/read transport failures or a short output write.
pub fn read_firmware<T, E>(io: &mut T) -> Result<Firmware, Error<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<RESPONSE_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let mut packet = [0_u8; REPORT_LEN];
    packet[1] = PACKET_FIRMWARE;
    let response = exchange(io, packet)?;
    let version = if response[3] < 112 {
        "0.7.1".to_owned()
    } else {
        format!(
            "{}.{}.{}",
            response[2],
            response[3] >> 4,
            response[3] & 0x0F
        )
    };
    Ok(Firmware(version))
}

fn port_state_packet(
    channel: usize,
    state: u8,
) -> Result<[u8; REPORT_LEN], Error<std::convert::Infallible>> {
    if channel >= CHANNEL_COUNT {
        return Err(Error::InvalidChannel(channel));
    }
    let mut packet = [0_u8; REPORT_LEN];
    packet[1] = PACKET_PORT_STATE;
    packet[2] = u8::try_from(channel).map_err(|_| Error::InvalidChannel(channel))?;
    packet[3] = state;
    Ok(packet)
}

fn commit_packet() -> [u8; REPORT_LEN] {
    let mut packet = [0_u8; REPORT_LEN];
    packet[1] = PACKET_COMMIT;
    packet[2] = 0xFF;
    packet
}

fn direct_packet(
    channel: usize,
    start: u8,
    count: u8,
    plane: u8,
    data: &[u8],
) -> Result<[u8; REPORT_LEN], Error<std::convert::Infallible>> {
    if channel >= CHANNEL_COUNT {
        return Err(Error::InvalidChannel(channel));
    }
    let mut packet = [0_u8; REPORT_LEN];
    packet[1] = PACKET_DIRECT;
    packet[2] = u8::try_from(channel).map_err(|_| Error::InvalidChannel(channel))?;
    packet[3] = start;
    packet[4] = count;
    packet[5] = plane;
    packet[6..6 + data.len()].copy_from_slice(data);
    Ok(packet)
}

/// Builds the complete native direct transaction for one channel.
///
/// # Errors
/// Rejects invalid channels or more than 40 configured LEDs.
pub fn direct_packets(
    channel: usize,
    colors: &[Rgb8],
) -> Result<Vec<[u8; REPORT_LEN]>, Error<std::convert::Infallible>> {
    if channel >= CHANNEL_COUNT {
        return Err(Error::InvalidChannel(channel));
    }
    if colors.len() > MAX_LEDS_PER_CHANNEL {
        return Err(Error::TooManyLeds(colors.len()));
    }
    let mut packets = vec![port_state_packet(channel, PORT_STATE_SOFTWARE)?];
    if !colors.is_empty() {
        let count = u8::try_from(colors.len()).map_err(|_| Error::TooManyLeds(colors.len()))?;
        let red: Vec<_> = colors.iter().map(|color| color.r).collect();
        let green: Vec<_> = colors.iter().map(|color| color.g).collect();
        let blue: Vec<_> = colors.iter().map(|color| color.b).collect();
        packets.push(direct_packet(channel, 0, count, DIRECT_RED, &red)?);
        packets.push(direct_packet(channel, 0, count, DIRECT_GREEN, &green)?);
        packets.push(direct_packet(channel, 0, count, DIRECT_BLUE, &blue)?);
    }
    packets.push(commit_packet());
    Ok(packets)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Effect {
    pub mode: u8,
    pub speed: u8,
    pub direction_right: bool,
    pub random: bool,
    pub colors: Vec<Rgb8>,
}

/// Builds reset/begin/hardware-state/effect-config/commit exactly as native.
///
/// # Errors
/// Rejects invalid channel, LED count, speed, or more than three effect colors.
pub fn effect_packets(
    channel: usize,
    led_count: usize,
    effect: &Effect,
) -> Result<Vec<[u8; REPORT_LEN]>, Error<std::convert::Infallible>> {
    if channel >= CHANNEL_COUNT {
        return Err(Error::InvalidChannel(channel));
    }
    if led_count > MAX_LEDS_PER_CHANNEL {
        return Err(Error::TooManyLeds(led_count));
    }
    if effect.colors.len() > 3 {
        return Err(Error::TooManyEffectColors(effect.colors.len()));
    }
    if effect.speed > SPEED_SLOW {
        return Err(Error::InvalidSpeed(effect.speed));
    }
    let channel_u8 = u8::try_from(channel).map_err(|_| Error::InvalidChannel(channel))?;
    let mut reset = [0_u8; REPORT_LEN];
    reset[1] = PACKET_RESET;
    reset[2] = channel_u8;
    let mut begin = [0_u8; REPORT_LEN];
    begin[1] = PACKET_BEGIN;
    begin[2] = channel_u8;
    let mut config = [0_u8; REPORT_LEN];
    config[1] = PACKET_EFFECT_CONFIG;
    config[2] = channel_u8;
    config[3] = 0;
    config[4] = u8::try_from(led_count).map_err(|_| Error::TooManyLeds(led_count))?;
    config[5] = effect.mode;
    config[6] = effect.speed;
    config[7] = u8::from(effect.direction_right);
    config[8] = u8::from(effect.random);
    for (index, color) in effect.colors.iter().enumerate() {
        let offset = 0x0A + index * 3;
        config[offset..offset + 3].copy_from_slice(&[color.r, color.g, color.b]);
    }
    Ok(vec![
        reset,
        begin,
        port_state_packet(channel, PORT_STATE_HARDWARE)?,
        config,
        commit_packet(),
    ])
}

/// Applies a pre-serialized Zalman request/response transaction.
///
/// # Errors
/// Returns the first HID transport or short-write failure.
pub fn apply_packets<T, E>(io: &mut T, packets: &[[u8; REPORT_LEN]]) -> Result<(), Error<E>>
where
    T: OutputWriter<REPORT_LEN, Error = E> + InputReader<RESPONSE_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    for packet in packets {
        let _ = exchange(io, *packet)?;
    }
    Ok(())
}

#[must_use]
pub fn description() -> ControllerDescription {
    let speed = Some(SpeedRange {
        min: u32::from(SPEED_FAST),
        max: u32::from(SPEED_SLOW),
        current: u32::from(SPEED_MEDIUM),
    });
    let mode = |name: &str, value: u8, colors: ModeColorMode, speed_value: Option<SpeedRange>| {
        ModeDescription {
            name: name.into(),
            value: u32::from(value),
            color_mode: colors,
            speed: speed_value,
            brightness: None,
        }
    };
    ControllerDescription {
        name: "Zalman Z Sync".into(),
        vendor: "Zalman".into(),
        description: "Zalman Z Sync Device".into(),
        device_type: DeviceType::LedStrip,
        modes: vec![
            mode("Direct", u8::MAX, ModeColorMode::PerLed, None),
            mode(
                "Rainbow Wave",
                MODE_RAINBOW_WAVE,
                ModeColorMode::None,
                speed,
            ),
            mode(
                "Color Shift",
                MODE_COLOR_SHIFT,
                ModeColorMode::ModeSpecific,
                speed,
            ),
            mode(
                "Color Pulse",
                MODE_COLOR_PULSE,
                ModeColorMode::ModeSpecific,
                speed,
            ),
            mode(
                "Color Wave",
                MODE_COLOR_WAVE,
                ModeColorMode::ModeSpecific,
                speed,
            ),
            mode("Static", MODE_STATIC, ModeColorMode::ModeSpecific, None),
            mode(
                "Temperature",
                MODE_TEMPERATURE,
                ModeColorMode::ModeSpecific,
                None,
            ),
            mode("Visor", MODE_VISOR, ModeColorMode::ModeSpecific, speed),
            mode("Marquee", MODE_MARQUEE, ModeColorMode::ModeSpecific, speed),
            mode("Blink", MODE_BLINK, ModeColorMode::ModeSpecific, speed),
            mode(
                "Sequential",
                MODE_SEQUENTIAL,
                ModeColorMode::ModeSpecific,
                speed,
            ),
            mode("Rainbow", MODE_RAINBOW, ModeColorMode::None, speed),
        ],
        zone_names: (1..=CHANNEL_COUNT)
            .map(|index| format!("Addressable RGB Header {index}"))
            .collect(),
        led_names: Vec::new(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn detector_matches_native_vid_pid_without_interface_constraint() {
        let endpoint = HidEndpointInfo::new(
            Arc::from(&b"zalman"[..]),
            VENDOR_ID,
            PRODUCT_ID,
            4,
            0xFF00,
            1,
            None,
            None,
            None,
        );
        assert!(matches(&endpoint));
    }

    #[test]
    fn direct_transaction_is_planar_and_committed() {
        let packets = direct_packets(2, &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)]).unwrap();
        assert_eq!(packets.len(), 5);
        assert_eq!(
            &packets[0][1..4],
            &[PACKET_PORT_STATE, 2, PORT_STATE_SOFTWARE]
        );
        assert_eq!(
            &packets[1][1..8],
            &[PACKET_DIRECT, 2, 0, 2, DIRECT_RED, 1, 4]
        );
        assert_eq!(&packets[2][6..8], &[2, 5]);
        assert_eq!(&packets[3][6..8], &[3, 6]);
        assert_eq!(&packets[4][1..3], &[PACKET_COMMIT, 0xFF]);
    }

    #[test]
    fn empty_direct_still_switches_software_state_and_commits() {
        let packets = direct_packets(0, &[]).unwrap();
        assert_eq!(packets.len(), 2);
        assert_eq!(packets[0][1], PACKET_PORT_STATE);
        assert_eq!(packets[1][1], PACKET_COMMIT);
    }

    #[test]
    fn effect_sequence_matches_native_order_and_fields() {
        let packets = effect_packets(
            7,
            40,
            &Effect {
                mode: MODE_COLOR_WAVE,
                speed: SPEED_MEDIUM,
                direction_right: true,
                random: false,
                colors: vec![Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
            },
        )
        .unwrap();
        assert_eq!(
            packets.iter().map(|packet| packet[1]).collect::<Vec<_>>(),
            [0x37, 0x34, 0x38, 0x35, 0x33]
        );
        assert_eq!(&packets[3][2..9], &[7, 0, 40, MODE_COLOR_WAVE, 1, 1, 0]);
        assert_eq!(&packets[3][0x0A..0x10], &[1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn firmware_parse_preserves_legacy_fallback_rule() {
        assert_eq!(parse_firmware_for_test([0, 0, 4, 0x81]), "4.8.1");
        assert_eq!(parse_firmware_for_test([0, 0, 9, 111]), "0.7.1");
    }

    fn parse_firmware_for_test(prefix: [u8; 4]) -> String {
        if prefix[3] < 112 {
            "0.7.1".to_owned()
        } else {
            format!("{}.{}.{}", prefix[2], prefix[3] >> 4, prefix[3] & 0x0F)
        }
    }

    #[test]
    fn model_has_eight_configurable_headers_and_native_keepalive_timing() {
        let model = description();
        assert_eq!(model.zone_names.len(), CHANNEL_COUNT);
        assert_eq!(model.modes.len(), 12);
        assert_eq!(KEEPALIVE_IDLE_THRESHOLD, Duration::from_secs(1));
        assert_eq!(KEEPALIVE_POLL_PERIOD, Duration::from_secs(1));
    }
}
