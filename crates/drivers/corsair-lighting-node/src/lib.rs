//! Corsair Lighting Node HID family (`Controllers/CorsairLightingNodeController`).
//!
//! Native detection is `REGISTER_HID_DETECTOR` (VID+PID only). Output reports are
//! 65 bytes with report ID `0x00`; replies are 17 bytes. Direct, commit, and port
//! state use a 15 ms timed read; every other command uses blocking `hid_read`.

#![forbid(unsafe_code)]

use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, TimedInputReader,
};

pub const VENDOR_ID: u16 = 0x1B1C;
pub const LIGHTING_NODE_CORE_PID: u16 = 0x0C1A;
pub const LIGHTING_NODE_PRO_PID: u16 = 0x0C0B;
pub const COMMANDER_PRO_PID: u16 = 0x0C10;
pub const LS100_PID: u16 = 0x0C1E;
pub const OBSIDIAN_1000D_PID: u16 = 0x1D00;
pub const SPEC_OMEGA_RGB_PID: u16 = 0x1D04;
pub const LT100_PID: u16 = 0x0C23;

pub const PRODUCT_IDS: [u16; 7] = [
    LIGHTING_NODE_CORE_PID,
    LIGHTING_NODE_PRO_PID,
    COMMANDER_PRO_PID,
    LS100_PID,
    OBSIDIAN_1000D_PID,
    SPEC_OMEGA_RGB_PID,
    LT100_PID,
];

const fn hid_match(product_id: u16) -> HidDeviceMatch {
    HidDeviceMatch {
        vendor_id: VENDOR_ID,
        product_id,
        interface_number: None,
        usage_page: None,
        usage: None,
    }
}

pub const MATCHES: [HidDeviceMatch; 7] = [
    hid_match(LIGHTING_NODE_CORE_PID),
    hid_match(LIGHTING_NODE_PRO_PID),
    hid_match(COMMANDER_PRO_PID),
    hid_match(LS100_PID),
    hid_match(OBSIDIAN_1000D_PID),
    hid_match(SPEC_OMEGA_RGB_PID),
    hid_match(LT100_PID),
];

pub const WRITE_PACKET_SIZE: usize = 65;
pub const READ_PACKET_SIZE: usize = 17;
pub const READ_TIMEOUT_MS: i32 = 15;
pub const BLOCKING_READ_TIMEOUT_MS: i32 = -1;

pub const CHANNEL_COUNT: usize = 2;
pub const MAX_LEDS_PER_CHANNEL: usize = 204;
pub const DIRECT_CHUNK_LEDS: usize = 50;

pub const KEEPALIVE_IDLE_THRESHOLD: Duration = Duration::from_secs(5);
pub const KEEPALIVE_POLL_PERIOD: Duration = Duration::from_secs(1);

pub const PACKET_FIRMWARE: u8 = 0x02;
pub const PACKET_DIRECT: u8 = 0x32;
pub const PACKET_COMMIT: u8 = 0x33;
pub const PACKET_BEGIN: u8 = 0x34;
pub const PACKET_EFFECT_CONFIG: u8 = 0x35;
pub const PACKET_TEMPERATURE: u8 = 0x36;
pub const PACKET_RESET: u8 = 0x37;
pub const PACKET_PORT_STATE: u8 = 0x38;
pub const PACKET_BRIGHTNESS: u8 = 0x39;
pub const PACKET_LED_COUNT: u8 = 0x3A;
pub const PACKET_PROTOCOL: u8 = 0x3B;

pub const DIRECT_RED: u8 = 0x00;
pub const DIRECT_GREEN: u8 = 0x01;
pub const DIRECT_BLUE: u8 = 0x02;

pub const PORT_STATE_HARDWARE: u8 = 0x01;
pub const PORT_STATE_SOFTWARE: u8 = 0x02;

pub const LED_TYPE_LED_STRIP: u8 = 0x0A;
pub const LED_TYPE_HD_FAN: u8 = 0x0C;
pub const LED_TYPE_SP_FAN: u8 = 0x01;
pub const LED_TYPE_ML_FAN: u8 = 0x02;

pub const SPEED_FAST: u8 = 0x00;
pub const SPEED_MEDIUM: u8 = 0x01;
pub const SPEED_SLOW: u8 = 0x02;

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
pub const MODE_DIRECT: u32 = 0xFFFF;

pub const BRIGHTNESS_MIN: u8 = 0;
pub const BRIGHTNESS_MAX: u8 = 100;

/// One native HID transaction: 65-byte output plus the matching read timeout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HidPacket {
    bytes: [u8; WRITE_PACKET_SIZE],
    read_timeout_ms: i32,
}

impl HidPacket {
    #[must_use]
    pub const fn bytes(&self) -> &[u8; WRITE_PACKET_SIZE] {
        &self.bytes
    }

    #[must_use]
    pub const fn read_timeout_ms(&self) -> i32 {
        self.read_timeout_ms
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Effect {
    pub mode: u8,
    pub speed: u8,
    pub direction_right: bool,
    pub random: bool,
    pub colors: Vec<Rgb8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProtocolError {
    InvalidChannel(usize),
    InvalidMode(u32),
    ColorCount {
        mode: u32,
        expected: usize,
        actual: usize,
    },
    TooManyLeds(usize),
    InvalidSpeed(u8),
    RandomColor {
        mode: u8,
    },
}

impl fmt::Display for ProtocolError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(channel) => {
                write!(
                    formatter,
                    "Corsair Lighting Node channel must be 0..=1, got {channel}"
                )
            }
            Self::InvalidMode(mode) => {
                write!(formatter, "invalid Corsair Lighting Node mode {mode:#06x}")
            }
            Self::ColorCount {
                mode,
                expected,
                actual,
            } => write!(
                formatter,
                "Corsair Lighting Node mode {mode:#06x} requires {expected} colors, got {actual}"
            ),
            Self::TooManyLeds(count) => write!(
                formatter,
                "Corsair Lighting Node channel supports at most {MAX_LEDS_PER_CHANNEL} LEDs, got {count}"
            ),
            Self::InvalidSpeed(speed) => {
                write!(
                    formatter,
                    "Corsair Lighting Node speed must be 0..=2, got {speed}"
                )
            }
            Self::RandomColor { mode } => write!(
                formatter,
                "random color is not valid for Corsair Lighting Node mode {mode:#04x}"
            ),
        }
    }
}

impl std::error::Error for ProtocolError {}

#[derive(Debug)]
pub enum Error<E> {
    Protocol(ProtocolError),
    Transport(E),
    ShortWrite { expected: usize, actual: usize },
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protocol(error) => write!(formatter, "{error}"),
            Self::Transport(error) => {
                write!(
                    formatter,
                    "Corsair Lighting Node HID transport failed: {error}"
                )
            }
            Self::ShortWrite { expected, actual } => write!(
                formatter,
                "short Corsair Lighting Node write: expected {expected}, got {actual}"
            ),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Protocol(error) => Some(error),
            Self::Transport(error) => Some(error),
            Self::ShortWrite { .. } => None,
        }
    }
}

#[must_use]
pub const fn matcher() -> [HidDeviceMatch; 7] {
    MATCHES
}

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCHES.iter().any(|candidate| candidate.matches(endpoint))
}

#[must_use]
pub const fn device_name(product_id: u16) -> Option<&'static str> {
    match product_id {
        LIGHTING_NODE_CORE_PID => Some("Corsair Lighting Node Core"),
        LIGHTING_NODE_PRO_PID => Some("Corsair Lighting Node Pro"),
        COMMANDER_PRO_PID => Some("Corsair Commander Pro"),
        LS100_PID => Some("Corsair LS100 Lighting Kit"),
        OBSIDIAN_1000D_PID => Some("Corsair 1000D Obsidian"),
        SPEC_OMEGA_RGB_PID => Some("Corsair SPEC OMEGA RGB"),
        LT100_PID => Some("Corsair LT100"),
        _ => None,
    }
}

/// Detector comments mark Core and LS100 as 1-channel. `SetupZones` still always
/// creates [`CHANNEL_COUNT`] headers; that comment is not executed native code.
#[must_use]
pub const fn detector_channel_comment(product_id: u16) -> Option<usize> {
    match product_id {
        LIGHTING_NODE_CORE_PID | LS100_PID => Some(1),
        LIGHTING_NODE_PRO_PID
        | COMMANDER_PRO_PID
        | OBSIDIAN_1000D_PID
        | SPEC_OMEGA_RGB_PID
        | LT100_PID => Some(2),
        _ => None,
    }
}

#[must_use]
pub fn firmware_request_packet() -> HidPacket {
    let mut bytes = [0_u8; WRITE_PACKET_SIZE];
    bytes[0x01] = PACKET_FIRMWARE;
    HidPacket {
        bytes,
        read_timeout_ms: BLOCKING_READ_TIMEOUT_MS,
    }
}

/// Parses firmware after `WriteAndRead` overwrites the write buffer in place.
///
/// Native formats bytes `1..=3` whenever the read length is greater than zero,
/// including a short read that leaves write-packet tail bytes in those slots.
#[must_use]
pub fn parse_firmware_version(buffer: &[u8; READ_PACKET_SIZE], bytes_read: usize) -> String {
    if bytes_read == 0 {
        String::new()
    } else {
        format!("{}.{}.{}", buffer[1], buffer[2], buffer[3])
    }
}

#[must_use]
pub fn commit_packet() -> HidPacket {
    let mut bytes = [0_u8; WRITE_PACKET_SIZE];
    bytes[0x01] = PACKET_COMMIT;
    bytes[0x02] = 0xFF;
    HidPacket {
        bytes,
        read_timeout_ms: READ_TIMEOUT_MS,
    }
}

/// Builds both native brightness packets. Values above 100 clamp like C++.
#[must_use]
pub fn brightness_packets(brightness: u8) -> [HidPacket; CHANNEL_COUNT] {
    [brightness_for(0, brightness), brightness_for(1, brightness)]
}

/// # Errors
/// Returns [`ProtocolError::InvalidChannel`] unless `channel` is 0 or 1.
pub fn brightness_packet(channel: usize, brightness: u8) -> Result<HidPacket, ProtocolError> {
    let channel = require_channel(channel)?;
    Ok(brightness_for(channel, brightness))
}

/// Native `SetChannelLEDs`: software port state, 50-LED RGB planes, then commit.
///
/// # Errors
/// Rejects channel `>= 2` or more than 204 colors.
pub fn direct_packets(channel: usize, colors: &[Rgb8]) -> Result<Vec<HidPacket>, ProtocolError> {
    let channel_u8 = require_channel(channel)?;
    if colors.len() > MAX_LEDS_PER_CHANNEL {
        return Err(ProtocolError::TooManyLeds(colors.len()));
    }
    let mut packets = vec![port_state_packet(channel_u8, PORT_STATE_SOFTWARE)];
    for (chunk_index, chunk) in colors.chunks(DIRECT_CHUNK_LEDS).enumerate() {
        let start = chunk_index
            .checked_mul(DIRECT_CHUNK_LEDS)
            .and_then(|value| u8::try_from(value).ok())
            .ok_or(ProtocolError::TooManyLeds(colors.len()))?;
        let count =
            u8::try_from(chunk.len()).map_err(|_| ProtocolError::TooManyLeds(colors.len()))?;
        let red: Vec<u8> = chunk.iter().map(|color| color.r).collect();
        let green: Vec<u8> = chunk.iter().map(|color| color.g).collect();
        let blue: Vec<u8> = chunk.iter().map(|color| color.b).collect();
        packets.push(direct_plane(channel_u8, start, count, DIRECT_RED, &red));
        packets.push(direct_plane(channel_u8, start, count, DIRECT_GREEN, &green));
        packets.push(direct_plane(channel_u8, start, count, DIRECT_BLUE, &blue));
    }
    packets.push(commit_packet());
    Ok(packets)
}

/// Native `SetChannelEffect`: reset, begin, hardware port state, config, commit.
///
/// Byte 3 of the config packet is always 0. Byte 4 is the LED count stuffed into
/// the native `led_type` field, not [`LED_TYPE_LED_STRIP`] or the other type IDs.
///
/// # Errors
/// Rejects an invalid channel, LED count, mode, speed, random flag, or color count.
pub fn effect_packets(
    channel: usize,
    led_count: usize,
    effect: &Effect,
) -> Result<Vec<HidPacket>, ProtocolError> {
    let channel_u8 = require_channel(channel)?;
    if led_count > MAX_LEDS_PER_CHANNEL {
        return Err(ProtocolError::TooManyLeds(led_count));
    }
    let spec =
        hardware_mode(effect.mode).ok_or(ProtocolError::InvalidMode(u32::from(effect.mode)))?;
    if effect.speed > SPEED_SLOW {
        return Err(ProtocolError::InvalidSpeed(effect.speed));
    }
    if effect.random && !spec.allows_random {
        return Err(ProtocolError::RandomColor { mode: effect.mode });
    }
    let expected = if effect.random { 0 } else { spec.colors };
    if effect.colors.len() != expected {
        return Err(ProtocolError::ColorCount {
            mode: u32::from(effect.mode),
            expected,
            actual: effect.colors.len(),
        });
    }
    let led_count_u8 =
        u8::try_from(led_count).map_err(|_| ProtocolError::TooManyLeds(led_count))?;
    Ok(vec![
        command_packet(PACKET_RESET, channel_u8, BLOCKING_READ_TIMEOUT_MS),
        command_packet(PACKET_BEGIN, channel_u8, BLOCKING_READ_TIMEOUT_MS),
        port_state_packet(channel_u8, PORT_STATE_HARDWARE),
        effect_config_packet(channel_u8, led_count_u8, effect),
        commit_packet(),
    ])
}

/// Dispatches Direct (`0xFFFF`) to [`direct_packets`] and hardware modes to
/// [`effect_packets`]. Direct requires `colors.len() == led_count`.
///
/// # Errors
/// Fails on invalid mode or color count before any packet is produced.
#[allow(clippy::too_many_arguments)]
pub fn mode_packets(
    channel: usize,
    led_count: usize,
    mode: u32,
    speed: u8,
    direction_right: bool,
    random: bool,
    colors: &[Rgb8],
) -> Result<Vec<HidPacket>, ProtocolError> {
    if mode == MODE_DIRECT {
        if random {
            return Err(ProtocolError::RandomColor {
                mode: u8::try_from(mode).unwrap_or(u8::MAX),
            });
        }
        if colors.len() != led_count {
            return Err(ProtocolError::ColorCount {
                mode,
                expected: led_count,
                actual: colors.len(),
            });
        }
        return direct_packets(channel, colors);
    }
    let mode_u8 = u8::try_from(mode).map_err(|_| ProtocolError::InvalidMode(mode))?;
    effect_packets(
        channel,
        led_count,
        &Effect {
            mode: mode_u8,
            speed,
            direction_right,
            random,
            colors: colors.to_vec(),
        },
    )
}

/// Performs the constructor firmware request. A zero-length read is empty
/// firmware, matching native `if (actual > 0)`.
///
/// # Errors
/// Returns transport or short-write failures.
pub fn read_firmware<T, E>(io: &mut T) -> Result<String, Error<E>>
where
    T: OutputWriter<WRITE_PACKET_SIZE, Error = E> + TimedInputReader<READ_PACKET_SIZE, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let (buffer, bytes_read) = exchange(io, &firmware_request_packet())?;
    Ok(parse_firmware_version(&buffer, bytes_read))
}

/// Sends already-validated packets. Callers must build packets first so invalid
/// mode or color count cannot reach HID.
///
/// # Errors
/// Returns the first transport or short-write failure.
pub fn apply_packets<T, E>(io: &mut T, packets: &[HidPacket]) -> Result<(), Error<E>>
where
    T: OutputWriter<WRITE_PACKET_SIZE, Error = E> + TimedInputReader<READ_PACKET_SIZE, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    for packet in packets {
        let _ = exchange(io, packet)?;
    }
    Ok(())
}

/// # Errors
/// Returns a protocol error before any write, or a transport/short-write error.
pub fn apply_direct<T, E>(io: &mut T, channel: usize, colors: &[Rgb8]) -> Result<(), Error<E>>
where
    T: OutputWriter<WRITE_PACKET_SIZE, Error = E> + TimedInputReader<READ_PACKET_SIZE, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let packets = direct_packets(channel, colors).map_err(Error::Protocol)?;
    apply_packets(io, &packets)
}

/// Native `DeviceUpdateMode` brightness. Direct has no `HAS_BRIGHTNESS` flag, so
/// both channels are set to 100; every other mode uses the active brightness.
#[must_use]
pub fn mode_brightness(mode: u32, brightness: u8) -> u8 {
    if mode == MODE_DIRECT {
        BRIGHTNESS_MAX
    } else {
        brightness.min(BRIGHTNESS_MAX)
    }
}

/// Native `SetBrightness`: one 0x39 packet per channel, blocking read.
///
/// # Errors
/// Returns a transport or short-write failure after packets are built.
pub fn apply_brightness<T, E>(io: &mut T, brightness: u8) -> Result<(), Error<E>>
where
    T: OutputWriter<WRITE_PACKET_SIZE, Error = E> + TimedInputReader<READ_PACKET_SIZE, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    apply_packets(io, &brightness_packets(brightness))
}

/// # Errors
/// Returns a protocol error before any write, or a transport/short-write error.
pub fn apply_effect<T, E>(
    io: &mut T,
    channel: usize,
    led_count: usize,
    effect: &Effect,
) -> Result<(), Error<E>>
where
    T: OutputWriter<WRITE_PACKET_SIZE, Error = E> + TimedInputReader<READ_PACKET_SIZE, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let packets = effect_packets(channel, led_count, effect).map_err(Error::Protocol)?;
    apply_packets(io, &packets)
}

#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: "Corsair Lighting Node".into(),
        vendor: "Corsair".into(),
        description: "Corsair Lighting Node Device".into(),
        device_type: DeviceType::LedStrip,
        modes: native_modes(),
        zone_names: vec!["Corsair RGB Header 1".into(), "Corsair RGB Header 2".into()],
        led_names: Vec::new(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct HardwareMode {
    colors: usize,
    allows_random: bool,
}

const fn hardware_mode(mode: u8) -> Option<HardwareMode> {
    match mode {
        MODE_RAINBOW_WAVE | MODE_RAINBOW => Some(HardwareMode {
            colors: 0,
            allows_random: false,
        }),
        MODE_STATIC | MODE_MARQUEE | MODE_SEQUENTIAL => Some(HardwareMode {
            colors: 1,
            allows_random: mode != MODE_STATIC,
        }),
        MODE_COLOR_SHIFT | MODE_COLOR_PULSE | MODE_COLOR_WAVE | MODE_VISOR | MODE_BLINK => {
            Some(HardwareMode {
                colors: 2,
                allows_random: true,
            })
        }
        MODE_TEMPERATURE => Some(HardwareMode {
            colors: 3,
            allows_random: false,
        }),
        _ => None,
    }
}

fn require_channel(channel: usize) -> Result<u8, ProtocolError> {
    u8::try_from(channel)
        .ok()
        .filter(|value| usize::from(*value) < CHANNEL_COUNT)
        .ok_or(ProtocolError::InvalidChannel(channel))
}

fn command_packet(id: u8, channel: u8, read_timeout_ms: i32) -> HidPacket {
    let mut bytes = [0_u8; WRITE_PACKET_SIZE];
    bytes[0x01] = id;
    bytes[0x02] = channel;
    HidPacket {
        bytes,
        read_timeout_ms,
    }
}

fn port_state_packet(channel: u8, state: u8) -> HidPacket {
    let mut bytes = [0_u8; WRITE_PACKET_SIZE];
    bytes[0x01] = PACKET_PORT_STATE;
    bytes[0x02] = channel;
    bytes[0x03] = state;
    HidPacket {
        bytes,
        read_timeout_ms: READ_TIMEOUT_MS,
    }
}

fn direct_plane(channel: u8, start: u8, count: u8, plane: u8, data: &[u8]) -> HidPacket {
    let mut bytes = [0_u8; WRITE_PACKET_SIZE];
    bytes[0x01] = PACKET_DIRECT;
    bytes[0x02] = channel;
    bytes[0x03] = start;
    bytes[0x04] = count;
    bytes[0x05] = plane;
    bytes[0x06..0x06 + data.len()].copy_from_slice(data);
    HidPacket {
        bytes,
        read_timeout_ms: READ_TIMEOUT_MS,
    }
}

fn effect_config_packet(channel: u8, led_count: u8, effect: &Effect) -> HidPacket {
    let mut bytes = [0_u8; WRITE_PACKET_SIZE];
    bytes[0x01] = PACKET_EFFECT_CONFIG;
    bytes[0x02] = channel;
    bytes[0x03] = 0;
    bytes[0x04] = led_count;
    bytes[0x05] = effect.mode;
    bytes[0x06] = effect.speed;
    bytes[0x07] = u8::from(effect.direction_right);
    bytes[0x08] = u8::from(effect.random);
    bytes[0x09] = 0;
    for (index, color) in effect.colors.iter().enumerate() {
        let offset = 0x0A + index * 3;
        bytes[offset] = color.r;
        bytes[offset + 1] = color.g;
        bytes[offset + 2] = color.b;
    }
    HidPacket {
        bytes,
        read_timeout_ms: BLOCKING_READ_TIMEOUT_MS,
    }
}

fn brightness_for(channel: u8, brightness: u8) -> HidPacket {
    let mut bytes = [0_u8; WRITE_PACKET_SIZE];
    bytes[0x01] = PACKET_BRIGHTNESS;
    bytes[0x02] = channel;
    bytes[0x03] = brightness.min(BRIGHTNESS_MAX);
    HidPacket {
        bytes,
        read_timeout_ms: BLOCKING_READ_TIMEOUT_MS,
    }
}

fn native_modes() -> Vec<ModeDescription> {
    let speed = Some(SpeedRange {
        min: u32::from(SPEED_SLOW),
        max: u32::from(SPEED_FAST),
        current: u32::from(SPEED_MEDIUM),
    });
    let brightness = Some(BrightnessRange {
        min: BRIGHTNESS_MIN,
        max: BRIGHTNESS_MAX,
        current: BRIGHTNESS_MAX,
    });
    [
        ("Direct", MODE_DIRECT, ModeColorMode::PerLed, None, None),
        (
            "Rainbow Wave",
            u32::from(MODE_RAINBOW_WAVE),
            ModeColorMode::None,
            speed,
            brightness,
        ),
        (
            "Color Shift",
            u32::from(MODE_COLOR_SHIFT),
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Color Pulse",
            u32::from(MODE_COLOR_PULSE),
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Color Wave",
            u32::from(MODE_COLOR_WAVE),
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Static",
            u32::from(MODE_STATIC),
            ModeColorMode::ModeSpecific,
            None,
            brightness,
        ),
        (
            "Temperature",
            u32::from(MODE_TEMPERATURE),
            ModeColorMode::ModeSpecific,
            None,
            brightness,
        ),
        (
            "Visor",
            u32::from(MODE_VISOR),
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Marquee",
            u32::from(MODE_MARQUEE),
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Blink",
            u32::from(MODE_BLINK),
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Sequential",
            u32::from(MODE_SEQUENTIAL),
            ModeColorMode::ModeSpecific,
            speed,
            brightness,
        ),
        (
            "Rainbow",
            u32::from(MODE_RAINBOW),
            ModeColorMode::None,
            speed,
            brightness,
        ),
    ]
    .into_iter()
    .map(|(name, value, color_mode, speed, brightness)| {
        mode_desc(name, value, color_mode, speed, brightness)
    })
    .collect()
}

fn mode_desc(
    name: &str,
    value: u32,
    color_mode: ModeColorMode,
    speed: Option<SpeedRange>,
    brightness: Option<BrightnessRange>,
) -> ModeDescription {
    ModeDescription {
        name: name.into(),
        value,
        color_mode,
        speed,
        brightness,
    }
}

fn exchange<T, E>(
    io: &mut T,
    packet: &HidPacket,
) -> Result<([u8; READ_PACKET_SIZE], usize), Error<E>>
where
    T: OutputWriter<WRITE_PACKET_SIZE, Error = E> + TimedInputReader<READ_PACKET_SIZE, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    let written = io
        .write_output(&OutputReport::from_array(packet.bytes))
        .map_err(Error::Transport)?;
    if written != WRITE_PACKET_SIZE {
        return Err(Error::ShortWrite {
            expected: WRITE_PACKET_SIZE,
            actual: written,
        });
    }
    let mut response = [0_u8; READ_PACKET_SIZE];
    response.copy_from_slice(&packet.bytes[..READ_PACKET_SIZE]);
    let bytes_read = io
        .read_input_timeout(&mut response, packet.read_timeout_ms)
        .map_err(Error::Transport)?;
    Ok((response, bytes_read))
}

#[cfg(test)]
#[allow(clippy::too_many_lines)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::Arc;

    #[derive(Default)]
    struct Fake {
        writes: Vec<[u8; WRITE_PACKET_SIZE]>,
        timeouts: Vec<i32>,
        replies: VecDeque<(Vec<u8>, usize)>,
    }

    impl OutputWriter<WRITE_PACKET_SIZE> for Fake {
        type Error = std::io::Error;

        fn write_output(
            &mut self,
            report: &OutputReport<WRITE_PACKET_SIZE>,
        ) -> Result<usize, Self::Error> {
            self.writes.push(*report.as_bytes());
            Ok(WRITE_PACKET_SIZE)
        }
    }

    impl TimedInputReader<READ_PACKET_SIZE> for Fake {
        type Error = std::io::Error;

        fn read_input_timeout(
            &mut self,
            report: &mut [u8; READ_PACKET_SIZE],
            timeout_ms: i32,
        ) -> Result<usize, Self::Error> {
            self.timeouts.push(timeout_ms);
            let (data, bytes_read) = self.replies.pop_front().unwrap_or_else(|| (Vec::new(), 0));
            let copy = bytes_read.min(report.len()).min(data.len());
            report[..copy].copy_from_slice(&data[..copy]);
            Ok(bytes_read)
        }
    }

    fn padded(prefix: &[u8]) -> [u8; WRITE_PACKET_SIZE] {
        let mut bytes = [0_u8; WRITE_PACKET_SIZE];
        bytes[..prefix.len()].copy_from_slice(prefix);
        bytes
    }

    fn endpoint(
        product_id: u16,
        interface_number: i32,
        usage_page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"corsair-lighting-node"[..]),
            VENDOR_ID,
            product_id,
            interface_number,
            usage_page,
            usage,
            None,
            None,
            None,
        )
    }

    #[test]
    fn matcher_is_vid_pid_only_for_every_native_detector() {
        for product_id in PRODUCT_IDS {
            assert!(matches(&endpoint(product_id, 9, 0xFF00, 0x0001)));
            assert_eq!(
                matcher()
                    .iter()
                    .filter(|item| item.product_id == product_id)
                    .count(),
                1
            );
        }
        assert!(!matches(&endpoint(0x0C09, 0, 0, 0)));
        assert!(
            !HidDeviceMatch {
                vendor_id: 0x1B1C,
                product_id: LIGHTING_NODE_PRO_PID,
                interface_number: None,
                usage_page: None,
                usage: None,
            }
            .matches(&HidEndpointInfo::new(
                Arc::from(&b"other-vid"[..]),
                0x1234,
                LIGHTING_NODE_PRO_PID,
                0,
                0,
                0,
                None,
                None,
                None,
            ))
        );
        assert_eq!(
            device_name(LIGHTING_NODE_CORE_PID),
            Some("Corsair Lighting Node Core")
        );
        assert_eq!(device_name(LT100_PID), Some("Corsair LT100"));
        assert_eq!(detector_channel_comment(LIGHTING_NODE_CORE_PID), Some(1));
        assert_eq!(detector_channel_comment(COMMANDER_PRO_PID), Some(2));
    }

    #[test]
    fn firmware_request_is_report_id_zero_command_02() {
        let packet = firmware_request_packet();
        assert_eq!(*packet.bytes(), padded(&[0x00, PACKET_FIRMWARE]));
        assert_eq!(packet.read_timeout_ms(), BLOCKING_READ_TIMEOUT_MS);
    }

    #[test]
    fn firmware_parse_uses_bytes_1_2_3_when_read_is_nonzero() {
        assert_eq!(
            parse_firmware_version(&[0, 1, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 4),
            "1.2.3"
        );
        assert_eq!(
            parse_firmware_version(
                &[
                    0xAA,
                    PACKET_FIRMWARE,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0
                ],
                1
            ),
            "2.0.0"
        );
        assert_eq!(
            parse_firmware_version(&[9, 9, 9, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 0),
            ""
        );
    }

    #[test]
    fn firmware_read_seeds_the_write_tail_like_native_in_place_hid_read() {
        let mut fake = Fake {
            replies: VecDeque::from([(vec![0xAA], 1)]),
            ..Fake::default()
        };
        let version = read_firmware(&mut fake).unwrap();
        assert_eq!(version, "2.0.0");
        assert_eq!(fake.writes, [padded(&[0x00, PACKET_FIRMWARE])]);
        assert_eq!(fake.timeouts, [BLOCKING_READ_TIMEOUT_MS]);
    }

    #[test]
    fn commit_packet_is_33_ff_with_15ms_read() {
        let packet = commit_packet();
        assert_eq!(*packet.bytes(), padded(&[0x00, PACKET_COMMIT, 0xFF]));
        assert_eq!(packet.read_timeout_ms(), READ_TIMEOUT_MS);
    }

    #[test]
    fn brightness_clamps_above_100_and_targets_both_channels() {
        let packets = brightness_packets(150);
        assert_eq!(
            *packets[0].bytes(),
            padded(&[0x00, PACKET_BRIGHTNESS, 0, 100])
        );
        assert_eq!(
            *packets[1].bytes(),
            padded(&[0x00, PACKET_BRIGHTNESS, 1, 100])
        );
        assert_eq!(packets[0].read_timeout_ms(), BLOCKING_READ_TIMEOUT_MS);
        assert_eq!(
            *brightness_packet(0, 40).unwrap().bytes(),
            padded(&[0x00, PACKET_BRIGHTNESS, 0, 40])
        );
    }

    #[test]
    fn direct_transaction_is_planar_50_led_chunks_then_commit() {
        let colors = [Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)];
        let packets = direct_packets(1, &colors).unwrap();
        assert_eq!(packets.len(), 5);
        assert_eq!(
            *packets[0].bytes(),
            padded(&[0x00, PACKET_PORT_STATE, 1, PORT_STATE_SOFTWARE])
        );
        assert_eq!(packets[0].read_timeout_ms(), READ_TIMEOUT_MS);
        assert_eq!(
            *packets[1].bytes(),
            padded(&[0x00, PACKET_DIRECT, 1, 0, 2, DIRECT_RED, 1, 4])
        );
        assert_eq!(
            *packets[2].bytes(),
            padded(&[0x00, PACKET_DIRECT, 1, 0, 2, DIRECT_GREEN, 2, 5])
        );
        assert_eq!(
            *packets[3].bytes(),
            padded(&[0x00, PACKET_DIRECT, 1, 0, 2, DIRECT_BLUE, 3, 6])
        );
        assert_eq!(*packets[4].bytes(), padded(&[0x00, PACKET_COMMIT, 0xFF]));
        for packet in &packets {
            assert_eq!(packet.read_timeout_ms(), READ_TIMEOUT_MS);
        }
    }

    #[test]
    fn direct_splits_after_fifty_leds_and_empty_still_commits() {
        let colors: Vec<Rgb8> = (0..51)
            .map(|index| Rgb8::new(index, index.saturating_add(1), index.saturating_add(2)))
            .collect();
        let packets = direct_packets(0, &colors).unwrap();
        assert_eq!(packets.len(), 8);
        assert_eq!(
            &packets[1].bytes()[1..=5],
            &[PACKET_DIRECT, 0, 0, 50, DIRECT_RED]
        );
        assert_eq!(packets[1].bytes()[6], 0);
        assert_eq!(packets[1].bytes()[55], 49);
        assert_eq!(
            &packets[4].bytes()[1..=5],
            &[PACKET_DIRECT, 0, 50, 1, DIRECT_RED]
        );
        assert_eq!(packets[4].bytes()[6], 50);
        let empty = direct_packets(0, &[]).unwrap();
        assert_eq!(empty.len(), 2);
        assert_eq!(empty[0].bytes()[1], PACKET_PORT_STATE);
        assert_eq!(empty[1].bytes()[1], PACKET_COMMIT);
    }

    #[test]
    fn effect_sequence_matches_native_order_and_led_count_in_type_field() {
        let packets = effect_packets(
            0,
            204,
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
            packets
                .iter()
                .map(|packet| packet.bytes()[1])
                .collect::<Vec<_>>(),
            [
                PACKET_RESET,
                PACKET_BEGIN,
                PACKET_PORT_STATE,
                PACKET_EFFECT_CONFIG,
                PACKET_COMMIT
            ]
        );
        assert_eq!(packets[0].read_timeout_ms(), BLOCKING_READ_TIMEOUT_MS);
        assert_eq!(packets[1].read_timeout_ms(), BLOCKING_READ_TIMEOUT_MS);
        assert_eq!(packets[2].read_timeout_ms(), READ_TIMEOUT_MS);
        assert_eq!(packets[3].read_timeout_ms(), BLOCKING_READ_TIMEOUT_MS);
        assert_eq!(packets[4].read_timeout_ms(), READ_TIMEOUT_MS);
        assert_eq!(
            *packets[3].bytes(),
            padded(&[
                0x00,
                PACKET_EFFECT_CONFIG,
                0,
                0,
                204,
                MODE_COLOR_WAVE,
                SPEED_MEDIUM,
                1,
                0,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
            ])
        );
        assert_eq!(&packets[3].bytes()[0x13..=0x18], &[0, 0, 0, 0, 0, 0]);
        assert_ne!(packets[3].bytes()[4], LED_TYPE_LED_STRIP);
    }

    #[test]
    fn temperature_effect_writes_three_colors_and_zero_temperatures() {
        let packets = effect_packets(
            1,
            8,
            &Effect {
                mode: MODE_TEMPERATURE,
                speed: SPEED_FAST,
                direction_right: false,
                random: false,
                colors: vec![
                    Rgb8::new(10, 20, 30),
                    Rgb8::new(40, 50, 60),
                    Rgb8::new(70, 80, 90),
                ],
            },
        )
        .unwrap();
        assert_eq!(
            &packets[3].bytes()[0x0A..=0x12],
            &[10, 20, 30, 40, 50, 60, 70, 80, 90]
        );
        assert_eq!(&packets[3].bytes()[0x13..=0x18], &[0, 0, 0, 0, 0, 0]);
        assert_eq!(packets[3].bytes()[7], 0);
    }

    #[test]
    fn random_color_shift_sends_zero_colors_and_change_style_one() {
        let packets = effect_packets(
            0,
            1,
            &Effect {
                mode: MODE_COLOR_SHIFT,
                speed: SPEED_SLOW,
                direction_right: false,
                random: true,
                colors: vec![],
            },
        )
        .unwrap();
        assert_eq!(packets[3].bytes()[8], 1);
        assert_eq!(
            &packets[3].bytes()[0x0A..=0x12],
            &[0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn invalid_mode_and_wrong_color_count_fail_before_any_write() {
        let mut fake = Fake::default();
        let invalid_mode = apply_effect(
            &mut fake,
            0,
            1,
            &Effect {
                mode: 0x0B,
                speed: SPEED_MEDIUM,
                direction_right: false,
                random: false,
                colors: vec![],
            },
        );
        assert!(matches!(
            invalid_mode,
            Err(Error::Protocol(ProtocolError::InvalidMode(0x0B)))
        ));
        assert_eq!(fake.writes.len(), 0);

        let wrong_colors = apply_effect(
            &mut fake,
            0,
            4,
            &Effect {
                mode: MODE_STATIC,
                speed: SPEED_FAST,
                direction_right: false,
                random: false,
                colors: vec![Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
            },
        );
        assert!(matches!(
            wrong_colors,
            Err(Error::Protocol(ProtocolError::ColorCount {
                mode: 0x04,
                expected: 1,
                actual: 2
            }))
        ));
        assert_eq!(fake.writes.len(), 0);

        let too_many = apply_direct(&mut fake, 0, &vec![Rgb8::BLACK; 205]);
        assert!(matches!(
            too_many,
            Err(Error::Protocol(ProtocolError::TooManyLeds(205)))
        ));
        assert_eq!(fake.writes.len(), 0);

        assert!(matches!(
            mode_packets(0, 0, MODE_DIRECT, 0, false, false, &[Rgb8::BLACK]),
            Err(ProtocolError::ColorCount {
                mode: MODE_DIRECT,
                expected: 0,
                actual: 1
            })
        ));
        assert!(matches!(
            effect_packets(
                0,
                1,
                &Effect {
                    mode: MODE_RAINBOW_WAVE,
                    speed: SPEED_MEDIUM,
                    direction_right: true,
                    random: true,
                    colors: vec![],
                },
            ),
            Err(ProtocolError::RandomColor {
                mode: MODE_RAINBOW_WAVE
            })
        ));
        assert!(direct_packets(2, &[]).is_err());
        assert!(mode_packets(0, 0, 0x0100, 0, false, false, &[]).is_err());
    }

    #[test]
    fn apply_direct_uses_native_timeouts_and_does_not_open_live_hid() {
        let mut fake = Fake::default();
        apply_direct(&mut fake, 0, &[Rgb8::new(9, 8, 7)]).unwrap();
        assert_eq!(fake.writes.len(), 5);
        assert_eq!(fake.timeouts, [READ_TIMEOUT_MS; 5]);
        assert_eq!(fake.writes[1][6], 9);
        assert_eq!(fake.writes[2][6], 8);
        assert_eq!(fake.writes[3][6], 7);
    }

    #[test]
    fn apply_effect_uses_mixed_native_read_timeouts() {
        let mut fake = Fake::default();
        apply_effect(
            &mut fake,
            0,
            2,
            &Effect {
                mode: MODE_STATIC,
                speed: SPEED_FAST,
                direction_right: false,
                random: false,
                colors: vec![Rgb8::new(1, 2, 3)],
            },
        )
        .unwrap();
        assert_eq!(
            fake.timeouts,
            [
                BLOCKING_READ_TIMEOUT_MS,
                BLOCKING_READ_TIMEOUT_MS,
                READ_TIMEOUT_MS,
                BLOCKING_READ_TIMEOUT_MS,
                READ_TIMEOUT_MS,
            ]
        );
        assert_eq!(
            fake.writes.iter().map(|write| write[1]).collect::<Vec<_>>(),
            [
                PACKET_RESET,
                PACKET_BEGIN,
                PACKET_PORT_STATE,
                PACKET_EFFECT_CONFIG,
                PACKET_COMMIT,
            ]
        );
    }

    #[test]
    fn firmware_zero_length_read_is_empty_version() {
        let mut fake = Fake::default();
        assert_eq!(read_firmware(&mut fake).unwrap(), "");
        assert_eq!(fake.writes.len(), 1);
        assert_eq!(fake.timeouts, [BLOCKING_READ_TIMEOUT_MS]);
    }

    #[test]
    fn device_update_mode_direct_forces_brightness_100() {
        assert_eq!(mode_brightness(MODE_DIRECT, 40), BRIGHTNESS_MAX);
        assert_eq!(mode_brightness(u32::from(MODE_STATIC), 40), 40);
        let mut fake = Fake::default();
        apply_direct(&mut fake, 0, &[Rgb8::new(1, 0, 0)]).unwrap();
        apply_brightness(&mut fake, mode_brightness(MODE_DIRECT, 40)).unwrap();
        assert_eq!(fake.writes[5][1], PACKET_BRIGHTNESS);
        assert_eq!(fake.writes[5][2], 0);
        assert_eq!(fake.writes[5][3], 100);
        assert_eq!(fake.writes[6][2], 1);
        assert_eq!(fake.writes[6][3], 100);
        assert_eq!(
            fake.timeouts[5..],
            [BLOCKING_READ_TIMEOUT_MS, BLOCKING_READ_TIMEOUT_MS]
        );
    }

    #[test]
    fn description_preserves_native_modes_zones_and_keepalive() {
        let model = description();
        assert_eq!(model.vendor, "Corsair");
        assert_eq!(model.description, "Corsair Lighting Node Device");
        assert_eq!(model.device_type, DeviceType::LedStrip);
        assert_eq!(
            model.zone_names,
            ["Corsair RGB Header 1", "Corsair RGB Header 2"]
        );
        assert_eq!(model.led_names.len(), 0);
        assert_eq!(model.modes.len(), 12);
        assert_eq!(model.modes[0].name, "Direct");
        assert_eq!(model.modes[0].value, MODE_DIRECT);
        assert_eq!(model.modes[0].color_mode, ModeColorMode::PerLed);
        assert_eq!(model.modes[0].brightness, None);
        assert_eq!(
            model.modes[1].speed,
            Some(SpeedRange {
                min: u32::from(SPEED_SLOW),
                max: u32::from(SPEED_FAST),
                current: u32::from(SPEED_MEDIUM),
            })
        );
        assert_eq!(KEEPALIVE_IDLE_THRESHOLD, Duration::from_secs(5));
        assert_eq!(KEEPALIVE_POLL_PERIOD, Duration::from_secs(1));
        assert_eq!(LED_TYPE_SP_FAN, 0x01);
        assert_eq!(LED_TYPE_ML_FAN, 0x02);
        assert_eq!(LED_TYPE_LED_STRIP, 0x0A);
        assert_eq!(LED_TYPE_HD_FAN, 0x0C);
        assert_eq!(PACKET_TEMPERATURE, 0x36);
        assert_eq!(PACKET_LED_COUNT, 0x3A);
        assert_eq!(PACKET_PROTOCOL, 0x3B);
    }
}
