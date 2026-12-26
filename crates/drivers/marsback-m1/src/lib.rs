#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::{
    BrightnessRange, ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode,
    ModeDescription, Rgb8, SpeedRange,
};
use openrustygb_driver_api::{
    ExactWriteError, HidDeviceMatch, HidEndpointInfo, OutputReport, OutputWriter, TimedInputReader,
    write_exact,
};

mod layout;
pub use layout::{key_address, matrix_map};

const PACKET_LEN: usize = 20;
/// Report ID plus one encoded packet, in both directions.
pub const REPORT_LEN: usize = PACKET_LEN + 1;
pub const KEY_COUNT: usize = 86;
/// All keys in layout order followed by the single underglow LED.
pub const LED_COUNT: usize = KEY_COUNT + 1;

const REPORT_ID: u8 = 0x04;
const HEADER: u8 = 0x08;
const HEADER_ACK: u8 = 0x04;
const COMMAND_READ: u8 = 0x00;
const COMMAND_SETTINGS: u8 = 0x02;
const COMMAND_BACKLIGHT_MODE: u8 = 0x05;
const COMMAND_KEY_COLOR: u8 = 0x08;
const COMMAND_UNDERGLOW_MODE: u8 = 0x0B;
const COMMAND_SAVE: u8 = 0xF2;
const REPLY_SAVE_DONE: u8 = 0xFE;

const READ_BLOCK_SETTINGS: u8 = 0x01;
const REPLY_BLOCK: usize = 2;
const REPLY_CHUNK: usize = 5;
const REPLY_DATA: usize = 8;
const REPLY_DATA_LEN: usize = PACKET_LEN - REPLY_DATA;
/// The 16 readable setting bytes sit at offsets 2 to 17 of a settings packet.
const SETTINGS_DATA: std::ops::Range<usize> = 2..18;
const SETTINGS_BACKLIGHT_BRIGHTNESS: usize = 4;
const SETTINGS_UNDERGLOW_DIVIDER: usize = 6;
const SETTINGS_LAYERS: usize = 8;

const READ_TIMEOUT_MS: i32 = 100;
const READ_ATTEMPTS: usize = 4;
const SAVE_TIMEOUT_MS: i32 = 1000;
const MAX_QUEUED_REPORTS: usize = 64;

const LAYER_BACKLIGHT: u8 = 0x01;
const LAYER_CUSTOM: u8 = 0x02;
const LAYER_UNDERGLOW: u8 = 0x08;
const UNDERGLOW_STATIC: u8 = 0x07;
const UNDERGLOW_OFF_VALUE: u32 = 10;

const SEND_MASK: [u8; PACKET_LEN] = [
    0x8E, 0x96, 0xCE, 0x6A, 0xF2, 0x72, 0x99, 0x48, 0x58, 0x61, 0x27, 0x58, 0xE8, 0x9A, 0x7F, 0x01,
    0x95, 0xEE, 0xED, 0x2F,
];
const REPLY_MASK: [u8; PACKET_LEN] = [
    0x62, 0x6D, 0x64, 0x66, 0x3F, 0x2E, 0xF0, 0x43, 0x0A, 0x41, 0xEA, 0x8F, 0x2B, 0xFC, 0xE0, 0xE7,
    0xD5, 0x52, 0x7B, 0xA5,
];

pub const DETECTOR_NAME: &str = "Marsback M1";
pub const MATCH: HidDeviceMatch = HidDeviceMatch {
    vendor_id: 0x31D6,
    product_id: 0x006E,
    interface_number: Some(2),
    usage_page: None,
    usage: None,
};

#[must_use]
pub fn matches(endpoint: &HidEndpointInfo) -> bool {
    MATCH.matches(endpoint)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Zone {
    Backlight,
    Underglow,
}

/// One firmware effect. Speeds are periods, so the slowest value is the largest.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EffectSpec {
    pub name: &'static str,
    code: u8,
    /// Slowest and fastest speed, or `None` when the effect has no speed.
    pub speed: Option<(u16, u16)>,
    pub takes_color: bool,
}

const fn spec(
    name: &'static str,
    code: u8,
    speed: Option<(u16, u16)>,
    takes_color: bool,
) -> EffectSpec {
    EffectSpec {
        name,
        code,
        speed,
        takes_color,
    }
}

const BACKLIGHT_EFFECTS: [EffectSpec; 8] = [
    spec("Static", 0x02, None, true),
    spec("Breathing", 0x03, Some((14_000, 6_000)), true),
    spec("Gradient", 0x04, Some((50_000, 10_000)), false),
    spec("Stream", 0x05, Some((12_000, 4_000)), false),
    spec("Star", 0x06, Some((5_000, 3_000)), false),
    spec("Roll", 0x07, Some((12_000, 4_000)), false),
    spec("Ripple", 0x08, Some((6_000, 3_000)), false),
    spec("Wind", 0x09, Some((8_000, 4_500)), false),
];

const UNDERGLOW_EFFECTS: [EffectSpec; 5] = [
    spec("Breathing", 0x03, Some((160, 40)), true),
    spec("Gradient", 0x04, Some((500, 100)), false),
    spec("Stream", 0x05, Some((130, 30)), false),
    spec("Star", 0x06, Some((60, 20)), false),
    spec("Blink", 0x08, Some((10, 3)), true),
];

impl Zone {
    #[must_use]
    pub const fn effects(self) -> &'static [EffectSpec] {
        match self {
            Self::Backlight => &BACKLIGHT_EFFECTS,
            Self::Underglow => &UNDERGLOW_EFFECTS,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InvalidEffect {
    UnknownName,
    Speed { slowest: u16, fastest: u16 },
    SpeedNotSupported,
    ColorRequired,
    ColorNotSupported,
}

impl fmt::Display for InvalidEffect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownName => f.write_str("this Marsback M1 zone has no such effect"),
            Self::Speed { slowest, fastest } => write!(
                f,
                "this effect needs a speed from {slowest} (slowest) to {fastest} (fastest)"
            ),
            Self::SpeedNotSupported => f.write_str("this effect has no speed"),
            Self::ColorRequired => f.write_str("this effect needs a color"),
            Self::ColorNotSupported => f.write_str("this effect does not take a color"),
        }
    }
}

impl std::error::Error for InvalidEffect {}

/// A validated firmware effect for one zone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Effect {
    zone: Zone,
    code: u8,
    speed: u16,
    color: Option<Rgb8>,
}

impl Effect {
    /// Looks up `name` without regard to ASCII case and checks its parameters.
    ///
    /// # Errors
    /// Returns an error for an unknown effect, a missing or unsupported
    /// parameter, or a speed outside the effect's range.
    pub fn new(
        zone: Zone,
        name: &str,
        speed: Option<u16>,
        color: Option<Rgb8>,
    ) -> Result<Self, InvalidEffect> {
        let spec = zone
            .effects()
            .iter()
            .find(|spec| spec.name.eq_ignore_ascii_case(name))
            .ok_or(InvalidEffect::UnknownName)?;
        let speed = match (spec.speed, speed) {
            (None, None) => 0,
            (None, Some(_)) => return Err(InvalidEffect::SpeedNotSupported),
            (Some((slowest, fastest)), speed) => speed
                .filter(|speed| (fastest..=slowest).contains(speed))
                .ok_or(InvalidEffect::Speed { slowest, fastest })?,
        };
        match (spec.takes_color, color) {
            (true, None) => return Err(InvalidEffect::ColorRequired),
            (false, Some(_)) => return Err(InvalidEffect::ColorNotSupported),
            _ => {}
        }
        Ok(Self {
            zone,
            code: spec.code,
            speed,
            color,
        })
    }

    fn packet(self) -> Packet {
        let color = self.color.unwrap_or(Rgb8::BLACK);
        let custom = u8::from(self.color.is_some());
        match self.zone {
            Zone::Backlight => {
                let [low, high] = self.speed.to_le_bytes();
                packet(&[
                    HEADER,
                    COMMAND_BACKLIGHT_MODE,
                    self.code,
                    low,
                    high,
                    0,
                    0,
                    custom,
                    color.r,
                    color.g,
                    color.b,
                ])
            }
            Zone::Underglow => underglow_packet(self.code, self.speed, custom, color),
        }
    }
}

type Packet = [u8; PACKET_LEN];

fn packet(prefix: &[u8]) -> Packet {
    let mut packet = [0; PACKET_LEN];
    packet[..prefix.len()].copy_from_slice(prefix);
    packet
}

fn underglow_packet(code: u8, speed: u16, custom: u8, color: Rgb8) -> Packet {
    let [low, high] = speed.to_le_bytes();
    // The device takes a 32-bit speed. Every supported speed fits in 16 bits.
    packet(&[
        HEADER,
        COMMAND_UNDERGLOW_MODE,
        0,
        code,
        low,
        high,
        0,
        0,
        custom,
        color.r,
        color.g,
        color.b,
    ])
}

fn encode(packet: &Packet) -> OutputReport<REPORT_LEN> {
    let mut bytes = [0; REPORT_LEN];
    bytes[0] = REPORT_ID;
    for ((target, value), mask) in bytes[1..].iter_mut().zip(packet).zip(SEND_MASK) {
        *target = value ^ mask;
    }
    OutputReport::from_array(bytes)
}

fn decode(report: &[u8; REPORT_LEN], read: usize) -> Option<Packet> {
    if read != REPORT_LEN || report[0] != REPORT_ID {
        return None;
    }
    Some(std::array::from_fn(|index| {
        report[index + 1] ^ REPLY_MASK[index]
    }))
}

/// The device divides full underglow brightness by this value. Zero is off.
fn underglow_divider(brightness: u8) -> u8 {
    let brightness = u16::from(brightness);
    if brightness == 0 {
        return 0;
    }
    u8::try_from((255 + brightness / 2) / brightness).unwrap_or(u8::MAX)
}

/// What the keys show once their settings are applied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Backlight<'a> {
    Direct {
        keys: &'a [Rgb8; KEY_COUNT],
        brightness: u8,
    },
    Effect {
        effect: Effect,
        brightness: u8,
    },
}

/// What the underglow shows once its settings are applied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Underglow {
    Off,
    Direct { color: Rgb8, brightness: u8 },
    Effect { effect: Effect, brightness: u8 },
}

#[derive(Debug, Eq, PartialEq)]
pub enum M1Error<E> {
    Write(ExactWriteError<E>),
    Read(E),
    /// The settings could not be read, so nothing was changed.
    SettingsUnavailable,
    SaveUnconfirmed,
    WrongZone,
}

impl<E: fmt::Display> fmt::Display for M1Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Write(error) => write!(f, "Marsback M1 write failed: {error}"),
            Self::Read(error) => write!(f, "Marsback M1 read failed: {error}"),
            Self::SettingsUnavailable => {
                f.write_str("Marsback M1 did not return its settings, so they were not changed")
            }
            Self::SaveUnconfirmed => f.write_str("Marsback M1 did not confirm the save"),
            Self::WrongZone => f.write_str("this effect belongs to the other Marsback M1 zone"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for M1Error<E> {}

/// An open keyboard. Creating it performs no I/O.
#[derive(Debug)]
pub struct MarsbackM1<IO> {
    io: IO,
    /// Last color accepted for each key. `None` makes the next update send it.
    sent: [Option<Rgb8>; KEY_COUNT],
}

impl<IO, E> MarsbackM1<IO>
where
    IO: OutputWriter<REPORT_LEN, Error = E> + TimedInputReader<REPORT_LEN, Error = E>,
    E: std::error::Error + Send + Sync + 'static,
{
    pub const fn new(io: IO) -> Self {
        Self {
            io,
            sent: [None; KEY_COUNT],
        }
    }

    /// Selects both zones in one settings write, then sends any direct colors.
    ///
    /// Like the upstream device mode update, this enables an effect's layer but
    /// does not resend the effect itself. Use [`Self::set_backlight`] or
    /// [`Self::set_underglow`] to choose one.
    ///
    /// # Errors
    /// Returns the first failure. No setting changes if the settings cannot be read.
    pub fn set_device(
        &mut self,
        backlight: &Backlight<'_>,
        underglow: &Underglow,
    ) -> Result<(), M1Error<E>> {
        check_backlight(backlight)?;
        check_underglow(underglow)?;
        self.sent = [None; KEY_COUNT];
        let (backlight_layer, backlight_brightness) = backlight_settings(backlight);
        let (underglow_layer, underglow_brightness) = underglow_settings(underglow);
        self.update_settings(
            LAYER_BACKLIGHT | LAYER_CUSTOM | LAYER_UNDERGLOW,
            backlight_layer | underglow_layer,
            Some(backlight_brightness),
            underglow_brightness,
        )?;
        if let Backlight::Direct { keys, .. } = backlight {
            self.update_keys(keys)?;
        }
        if let Underglow::Direct { color, .. } = underglow {
            self.update_underglow(*color)?;
        }
        Ok(())
    }

    /// Changes only the key backlight.
    ///
    /// # Errors
    /// Returns the first failure. No setting changes if the settings cannot be read.
    pub fn set_backlight(&mut self, backlight: &Backlight<'_>) -> Result<(), M1Error<E>> {
        check_backlight(backlight)?;
        self.sent = [None; KEY_COUNT];
        let (layer, brightness) = backlight_settings(backlight);
        self.update_settings(
            LAYER_BACKLIGHT | LAYER_CUSTOM,
            layer,
            Some(brightness),
            None,
        )?;
        match backlight {
            Backlight::Direct { keys, .. } => self.update_keys(keys),
            Backlight::Effect { effect, .. } => self.send(&effect.packet()),
        }
    }

    /// Changes only the underglow.
    ///
    /// # Errors
    /// Returns the first failure. No setting changes if the settings cannot be read.
    pub fn set_underglow(&mut self, underglow: &Underglow) -> Result<(), M1Error<E>> {
        check_underglow(underglow)?;
        let (layer, brightness) = underglow_settings(underglow);
        self.update_settings(LAYER_UNDERGLOW, layer, None, brightness)?;
        match underglow {
            Underglow::Off => Ok(()),
            Underglow::Direct { color, .. } => self.update_underglow(*color),
            Underglow::Effect { effect, .. } => self.send(&effect.packet()),
        }
    }

    /// Sends the keys whose color changed since the last accepted update.
    ///
    /// # Errors
    /// Stops at the first failed key, which the next update sends again.
    ///
    /// # Panics
    /// Never in practice: a unit test checks that every key has an address.
    pub fn update_keys(&mut self, keys: &[Rgb8; KEY_COUNT]) -> Result<(), M1Error<E>> {
        for (led, color) in keys.iter().copied().enumerate() {
            if self.sent[led] == Some(color) {
                continue;
            }
            let (row, column) = key_address(led).expect("every key has a hardware address");
            self.sent[led] = None;
            // The three ones select a single key, mark it active and make it static.
            self.send(&packet(&[
                HEADER,
                COMMAND_KEY_COLOR,
                column,
                row,
                0x01,
                0x01,
                0x01,
                color.r,
                color.g,
                color.b,
            ]))?;
            self.sent[led] = Some(color);
        }
        Ok(())
    }

    /// Sends a static underglow color.
    ///
    /// # Errors
    /// Returns a transport failure or short write.
    pub fn update_underglow(&mut self, color: Rgb8) -> Result<(), M1Error<E>> {
        self.send(&underglow_packet(UNDERGLOW_STATIC, 0, 0, color))
    }

    /// Saves the current lighting to the keyboard and waits for confirmation.
    ///
    /// # Errors
    /// Returns an error if the settings cannot be read, the write fails, or the
    /// keyboard does not confirm the save.
    pub fn save(&mut self) -> Result<(), M1Error<E>> {
        let mut packet = self.settings()?;
        packet[1] = COMMAND_SAVE;
        self.send(&packet)?;
        for _ in 0..READ_ATTEMPTS {
            let (report, read) = self.read(SAVE_TIMEOUT_MS)?;
            if read == 0 {
                break;
            }
            if decode(&report, read)
                .is_some_and(|reply| reply[0] == HEADER && reply[1] == REPLY_SAVE_DONE)
            {
                return Ok(());
            }
        }
        Err(M1Error::SaveUnconfirmed)
    }

    /// Changes selected fields and returns every other setting byte unchanged.
    fn update_settings(
        &mut self,
        layer_mask: u8,
        layers: u8,
        backlight_brightness: Option<u8>,
        underglow_brightness: Option<u8>,
    ) -> Result<(), M1Error<E>> {
        let current = self.settings()?;
        let mut changed = current;
        changed[SETTINGS_LAYERS] = (current[SETTINGS_LAYERS] & !layer_mask) | (layers & layer_mask);
        if let Some(brightness) = backlight_brightness {
            changed[SETTINGS_BACKLIGHT_BRIGHTNESS] = brightness;
        }
        if let Some(brightness) = underglow_brightness {
            changed[SETTINGS_UNDERGLOW_DIVIDER] = underglow_divider(brightness);
        }
        if changed == current {
            return Ok(());
        }
        self.send(&changed)
    }

    /// Reads the settings, with one retry in case a reply was lost.
    fn settings(&mut self) -> Result<Packet, M1Error<E>> {
        self.read_settings().or_else(|_| self.read_settings())
    }

    fn read_settings(&mut self) -> Result<Packet, M1Error<E>> {
        // Discard reports queued before this request.
        for _ in 0..MAX_QUEUED_REPORTS {
            if self.read(0)?.1 == 0 {
                break;
            }
        }
        self.send(&packet(&[HEADER, COMMAND_READ, READ_BLOCK_SETTINGS]))?;
        let mut settings = packet(&[HEADER, COMMAND_SETTINGS]);
        for (chunk, target) in (1..).zip(settings[SETTINGS_DATA].chunks_mut(REPLY_DATA_LEN)) {
            let reply = self.read_chunk(chunk)?;
            target.copy_from_slice(&reply[REPLY_DATA..REPLY_DATA + target.len()]);
            self.send(&packet(&[HEADER_ACK]))?;
        }
        Ok(settings)
    }

    fn read_chunk(&mut self, chunk: u8) -> Result<Packet, M1Error<E>> {
        for _ in 0..READ_ATTEMPTS {
            let (report, read) = self.read(READ_TIMEOUT_MS)?;
            if read == 0 {
                break;
            }
            if let Some(reply) = decode(&report, read)
                && reply[REPLY_BLOCK] == READ_BLOCK_SETTINGS
                && reply[REPLY_CHUNK] == chunk
            {
                return Ok(reply);
            }
        }
        Err(M1Error::SettingsUnavailable)
    }

    fn read(&mut self, timeout_ms: i32) -> Result<([u8; REPORT_LEN], usize), M1Error<E>> {
        let mut report = [0; REPORT_LEN];
        let read = self
            .io
            .read_input_timeout(&mut report, timeout_ms)
            .map_err(M1Error::Read)?;
        Ok((report, read))
    }

    fn send(&mut self, packet: &Packet) -> Result<(), M1Error<E>> {
        write_exact(&mut self.io, &encode(packet)).map_err(M1Error::Write)
    }
}

fn check_backlight<E>(backlight: &Backlight<'_>) -> Result<(), M1Error<E>> {
    match backlight {
        Backlight::Effect { effect, .. } if effect.zone != Zone::Backlight => {
            Err(M1Error::WrongZone)
        }
        _ => Ok(()),
    }
}

fn check_underglow<E>(underglow: &Underglow) -> Result<(), M1Error<E>> {
    match underglow {
        Underglow::Effect { effect, .. } if effect.zone != Zone::Underglow => {
            Err(M1Error::WrongZone)
        }
        _ => Ok(()),
    }
}

/// Lighting layer and brightness for the key backlight.
const fn backlight_settings(backlight: &Backlight<'_>) -> (u8, u8) {
    match backlight {
        Backlight::Direct { brightness, .. } => (LAYER_CUSTOM, *brightness),
        Backlight::Effect { brightness, .. } => (LAYER_BACKLIGHT, *brightness),
    }
}

/// Lighting layer and brightness for the underglow. Off keeps the brightness.
const fn underglow_settings(underglow: &Underglow) -> (u8, Option<u8>) {
    match underglow {
        Underglow::Off => (0, None),
        Underglow::Direct { brightness, .. } | Underglow::Effect { brightness, .. } => {
            (LAYER_UNDERGLOW, Some(*brightness))
        }
    }
}

const FULL_BRIGHTNESS: BrightnessRange = BrightnessRange {
    min: 0,
    max: u8::MAX,
    current: u8::MAX,
};

fn direct_mode() -> ModeDescription {
    ModeDescription {
        name: "Direct".into(),
        value: 0,
        color_mode: ModeColorMode::PerLed,
        speed: None,
        brightness: Some(FULL_BRIGHTNESS),
    }
}

/// Modes of one zone. As upstream, speed `min` is the slowest and largest value.
#[must_use]
pub fn zone_modes(zone: Zone) -> Vec<ModeDescription> {
    let mut modes = vec![direct_mode()];
    modes.extend(zone.effects().iter().map(|spec| ModeDescription {
        name: spec.name.into(),
        value: u32::from(spec.code),
        color_mode: if spec.takes_color {
            ModeColorMode::ModeSpecific
        } else {
            ModeColorMode::None
        },
        speed: spec.speed.map(|(slowest, fastest)| SpeedRange {
            min: u32::from(slowest),
            max: u32::from(fastest),
            current: u32::midpoint(u32::from(slowest), u32::from(fastest)),
        }),
        brightness: Some(FULL_BRIGHTNESS),
    }));
    if zone == Zone::Underglow {
        modes.push(ModeDescription {
            name: "Off".into(),
            value: UNDERGLOW_OFF_VALUE,
            color_mode: ModeColorMode::None,
            speed: None,
            brightness: None,
        });
    }
    modes
}

/// Device description. Effects belong to zones and come from [`zone_modes`].
#[must_use]
pub fn description() -> ControllerDescription {
    ControllerDescription {
        name: DETECTOR_NAME.into(),
        vendor: "Marsback".into(),
        description: "Marsback M1 Keyboard Device".into(),
        device_type: DeviceType::Keyboard,
        modes: vec![direct_mode()],
        zone_names: vec!["Keyboard".into(), "Underglow".into()],
        led_names: layout::key_names()
            .chain(["Underglow"])
            .map(Into::into)
            .collect(),
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS)
            .union(ControllerCapabilities::BRIGHTNESS),
    }
}

#[cfg(test)]
mod tests;
