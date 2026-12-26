//! MSI Mystic Light over `SMBus` (native `MSIMysticLightSMBusController`).
//!
//! One board is supported. The DMI board name must equal
//! `X470 GAMING PRO CARBON (MS-7B78)`, the bus must be the AMD FCH host with
//! MSI subsystem `1462:7B78`, and address `0x29` must answer with the board ID
//! and signature. There are eight analog zones and one digital header zone.
//!
//! [`Controller`] owns the native state and runs semantic updates only. A
//! [`Register`] cannot be built outside this crate, so a bus never receives a
//! caller-chosen register. This crate does not sleep and does not open a bus.

#![forbid(unsafe_code)]

use std::convert::Infallible;
use std::fmt;
use std::time::Duration;

use openrustygb_domain::{
    ControllerCapabilities, ControllerDescription, DeviceType, ModeColorMode, ModeDescription, Rgb8,
};

/// Registered detector name.
pub const DETECTOR: &str = "MSI Mystic Light SMBus";
/// Controller name.
pub const NAME: &str = "MSI X470 Gaming Pro Carbon";
/// Vendor string.
pub const VENDOR: &str = "MSI";
/// Controller description.
pub const DESCRIPTION: &str = "MSI Mystic Light SMBus";
/// The only device address.
pub const ADDRESS: u8 = 0x29;
/// Board ID byte for the MS-7B78.
pub const BOARD_ID: u8 = 0x78;
/// Signature byte.
pub const SIGNATURE: u8 = 0x0A;
/// Digital header zone name. The firmware applies its modes to `JCORSAIR` too.
pub const JRAINBOW_ZONE_NAME: &str = "JRAINBOW1";
/// Analog zones, with one LED each.
pub const ANALOG_ZONE_COUNT: usize = AnalogZone::ALL.len();
/// Pause after each command write.
pub const COMMAND_DELAY: Duration = Duration::from_millis(30);
/// Pause between the fixed lightning color and its command.
pub const LIGHTNING_DELAY: Duration = Duration::from_millis(50);

/// Times each command is sent.
const COMMAND_REPEATS: usize = 3;
const ALL_ANALOG_ZONES: u32 = 0x07FF;
const SUPPORTED_ZONES: u32 = 0x047F;
const DIGITAL_ZONES: u32 = 0xFFFF_F800;
const MODE_GLOBAL_RESET: u8 = 0x00;
const MODE_STATIC: u8 = 0x02;

/// A device register chosen by this driver.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Register(u8);

impl Register {
    const ZONE_LOW: Self = Self(0x80);
    const ZONE_HIGH: Self = Self(0x81);
    const ZONE_EXT_LOW: Self = Self(0x82);
    const ZONE_EXT_HIGH: Self = Self(0x83);
    const RED: Self = Self(0x88);
    const GREEN: Self = Self(0x89);
    /// The color commits when this byte arrives.
    const BLUE: Self = Self(0x8A);
    const DIGITAL_STATIC: Self = Self(0x8F);
    const DIGITAL_PRESET: Self = Self(0x9B);
    const DIGITAL_ENABLE: Self = Self(0x9D);
    const MODE: Self = Self(0x9F);
    const DIGITAL_EFFECT: Self = Self(0xAF);
    const BOARD_ID: Self = Self(0xF1);
    const SIGNATURE: Self = Self(0xF2);

    /// `SMBus` command byte.
    #[must_use]
    pub const fn address(self) -> u8 {
        self.0
    }
}

/// `SMBus` byte-data access bound to [`ADDRESS`].
pub trait SmBus {
    /// Transfer error.
    type Error;

    /// Reads one register.
    ///
    /// # Errors
    ///
    /// Returns the bus error when the transfer fails.
    fn read_byte_data(&mut self, register: Register) -> Result<u8, Self::Error>;

    /// Writes one register.
    ///
    /// # Errors
    ///
    /// Returns the bus error when the transfer fails.
    fn write_byte_data(&mut self, register: Register, value: u8) -> Result<(), Self::Error>;

    /// Waits before the next transfer.
    fn delay(&mut self, duration: Duration);
}

/// A failed register write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WriteError<E> {
    /// Register that failed.
    pub register: Register,
    /// Bus error.
    pub source: E,
}

impl<E: fmt::Display> fmt::Display for WriteError<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "MSI Mystic Light SMBus write failed at register 0x{:02X}: {}",
            self.register.address(),
            self.source
        )
    }
}

impl<E: std::error::Error + 'static> std::error::Error for WriteError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// PCI identity of an `SMBus` host.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BusIdentity {
    /// PCI vendor.
    pub vendor: u16,
    /// PCI device.
    pub device: u16,
    /// PCI subsystem vendor.
    pub subsystem_vendor: u16,
    /// PCI subsystem device.
    pub subsystem_device: u16,
}

/// One native detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Board {
    /// Exact DMI board name.
    pub mainboard: &'static str,
    /// Exact host identity.
    pub bus: BusIdentity,
}

/// Native `device_list`.
pub const BOARDS: [Board; 1] = [Board {
    mainboard: "X470 GAMING PRO CARBON (MS-7B78)",
    bus: BusIdentity {
        vendor: 0x1022,
        device: 0x790B,
        subsystem_vendor: 0x1462,
        subsystem_device: 0x7B78,
    },
}];

/// Exact board and host match. No transfer is needed.
#[must_use]
pub fn match_host(mainboard: &str, bus: BusIdentity) -> bool {
    BOARDS
        .iter()
        .any(|board| board.mainboard == mainboard && board.bus == bus)
}

/// Compares the two identity bytes.
#[must_use]
pub const fn identity_matches(board_id: u8, signature: u8) -> bool {
    board_id == BOARD_ID && signature == SIGNATURE
}

/// Reads the board ID, then the signature. A failed or different board ID
/// skips the second read.
pub fn is_supported<B: SmBus>(bus: &mut B) -> bool {
    let Ok(board_id) = bus.read_byte_data(Register::BOARD_ID) else {
        return false;
    };
    board_id == BOARD_ID
        && bus
            .read_byte_data(Register::SIGNATURE)
            .is_ok_and(|signature| identity_matches(board_id, signature))
}

/// Runs the native detector and returns the first matching bus.
///
/// Only a bus with the exact board and PCI identity is read.
pub fn detect<B: SmBus>(
    mainboard: &str,
    buses: impl IntoIterator<Item = (BusIdentity, B)>,
) -> Option<Controller<B>> {
    buses
        .into_iter()
        .filter(|(identity, _)| match_host(mainboard, *identity))
        .find_map(|(_, mut bus)| is_supported(&mut bus).then(|| Controller::new(bus)))
}

/// Native location text.
#[must_use]
pub fn location(bus_name: &str) -> String {
    format!("I2C: {bus_name}, address 0x{ADDRESS:02X}")
}

/// One analog zone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AnalogZone {
    /// I/O cover.
    IoCover,
    /// Mystic Light 1.
    MysticLight1,
    /// Mystic Light 2.
    MysticLight2,
    /// Mystic Light 3.
    MysticLight3,
    /// Mystic Light 4.
    MysticLight4,
    /// Logo 1.
    Logo1,
    /// Logo 2.
    Logo2,
    /// `JRGB1` header.
    Jrgb1,
}

impl AnalogZone {
    /// Zones in native LED order.
    pub const ALL: [Self; 8] = [
        Self::IoCover,
        Self::MysticLight1,
        Self::MysticLight2,
        Self::MysticLight3,
        Self::MysticLight4,
        Self::Logo1,
        Self::Logo2,
        Self::Jrgb1,
    ];

    /// Zone and LED name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::IoCover => "I/O Cover",
            Self::MysticLight1 => "Mystic Light 1",
            Self::MysticLight2 => "Mystic Light 2",
            Self::MysticLight3 => "Mystic Light 3",
            Self::MysticLight4 => "Mystic Light 4",
            Self::Logo1 => "Logo 1",
            Self::Logo2 => "Logo 2",
            Self::Jrgb1 => "JRGB1",
        }
    }

    /// Hardware zone bit.
    #[must_use]
    pub const fn mask(self) -> u16 {
        match self {
            Self::IoCover => 0x0400,
            Self::MysticLight1 => 0x0002,
            Self::MysticLight2 => 0x0004,
            Self::MysticLight3 => 0x0008,
            Self::MysticLight4 => 0x0010,
            Self::Logo1 => 0x0020,
            Self::Logo2 => 0x0040,
            Self::Jrgb1 => 0x0001,
        }
    }

    /// Command-line token, such as `io-cover`.
    #[must_use]
    pub fn parse(token: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|zone| token_matches(zone.name(), token))
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// Whole-controller effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    /// One color per analog zone.
    Direct,
    /// Analog zones off.
    Off,
    /// Breathing.
    Breathing,
    /// Flashing.
    Flashing,
    /// Double flashing.
    DoubleFlashing,
    /// Marquee. Group effect.
    Marquee,
    /// Meteor. Group effect.
    Meteor,
    /// Stack. Group effect.
    Stack,
    /// Rainbow. Group effect.
    Rainbow,
    /// Lightning with a fixed red base.
    Lightning,
    /// Board default. The driver sends rainbow.
    Default,
}

impl Effect {
    /// Effects in native UI order.
    pub const ALL: [Self; 11] = [
        Self::Direct,
        Self::Off,
        Self::Breathing,
        Self::Flashing,
        Self::DoubleFlashing,
        Self::Marquee,
        Self::Meteor,
        Self::Stack,
        Self::Rainbow,
        Self::Lightning,
        Self::Default,
    ];

    /// Effects a single zone accepts, in native UI order.
    pub const ZONE: [Self; 6] = [
        Self::Direct,
        Self::Off,
        Self::Breathing,
        Self::Flashing,
        Self::DoubleFlashing,
        Self::Lightning,
    ];

    /// UI name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Direct => "Direct",
            Self::Off => "Off",
            Self::Breathing => "Breathing",
            Self::Flashing => "Flashing",
            Self::DoubleFlashing => "Double Flashing",
            Self::Marquee => "Marquee",
            Self::Meteor => "Meteor",
            Self::Stack => "Stack",
            Self::Rainbow => "Rainbow",
            Self::Lightning => "Lightning",
            Self::Default => "Default",
        }
    }

    /// Native mode value.
    #[must_use]
    pub const fn value(self) -> u8 {
        match self {
            Self::Direct => 0x00,
            Self::Off => 0x01,
            Self::Default => 0x03,
            Self::Breathing => 0x90,
            Self::Flashing => 0x91,
            Self::Marquee => 0x92,
            Self::Meteor => 0x93,
            Self::Stack => 0x94,
            Self::Rainbow => 0x95,
            Self::Lightning => 0x96,
            Self::DoubleFlashing => 0x99,
        }
    }

    /// Whether one zone can run this effect. Other effects drive the whole
    /// analog group and take precedence over zone modes.
    #[must_use]
    pub fn is_zone_effect(self) -> bool {
        Self::ZONE.contains(&self)
    }

    /// Whether the effect takes one mode color.
    #[must_use]
    pub const fn has_mode_color(self) -> bool {
        matches!(
            self,
            Self::Breathing
                | Self::Flashing
                | Self::DoubleFlashing
                | Self::Marquee
                | Self::Meteor
                | Self::Stack
        )
    }

    /// Command-line token, such as `double-flashing`.
    #[must_use]
    pub fn parse(token: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|effect| token_matches(effect.name(), token))
    }

    /// Command value and parameters. Direct and Off have no firmware effect.
    const fn command(self) -> Option<EffectCommand> {
        let (register, value, parameters): (u8, u8, &'static [(Register, u8)]) = match self {
            Self::Direct | Self::Off => return None,
            Self::Breathing => (
                0x90,
                0x02,
                &[(Register(0xE0), 0x00), (Register(0xE1), 0x0D)],
            ),
            Self::Flashing => (
                0x91,
                0x02,
                &[
                    (Register(0xE0), 0x00),
                    (Register(0xE1), 0x32),
                    (Register(0xE2), 0x64),
                ],
            ),
            Self::DoubleFlashing => (
                0x99,
                0x02,
                &[
                    (Register(0xE0), 0x02),
                    (Register(0xE1), 0x32),
                    (Register(0xE2), 0x19),
                    (Register(0xE3), 0x00),
                    (Register(0xE5), 0x64),
                ],
            ),
            Self::Marquee => (0x92, 0x00, &[]),
            Self::Meteor => (0x93, 0x00, &[]),
            Self::Stack => (
                0x94,
                0x00,
                &[(Register(0xE0), 0x00), (Register(0xE1), 0x00)],
            ),
            Self::Rainbow | Self::Default => (0x95, 0x00, &[(Register(0xE1), 0x03)]),
            Self::Lightning => (0x96, 0x02, &[]),
        };
        Some(EffectCommand {
            register: Register(register),
            value,
            parameters,
        })
    }
}

#[derive(Clone, Copy)]
struct EffectCommand {
    register: Register,
    value: u8,
    parameters: &'static [(Register, u8)],
}

/// Digital header mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JRainbowMode {
    /// Off.
    Off,
    /// One color.
    Static,
    /// Rainbow wave.
    RainbowWave,
    /// Color ring.
    ColorRing,
    /// Planetary.
    Planetary,
    /// Double meteor.
    DoubleMeteor,
    /// Energy.
    Energy,
    /// Adagio.
    Adagio,
    /// Blink.
    Blink,
    /// Clock.
    Clock,
    /// Color pulse.
    ColorPulse,
    /// Color shift.
    ColorShift,
    /// Color wave.
    ColorWave,
    /// Marquee.
    Marquee,
    /// Rainbow.
    Rainbow,
    /// Visor.
    Visor,
}

/// How a digital mode is sent after the header is enabled.
#[derive(Clone, Copy)]
enum DigitalCommand {
    Off,
    Static,
    Preset(u8, Option<u32>),
    Effect(Register, u8, Option<u32>),
}

impl JRainbowMode {
    /// Modes in native UI order. The index is the native mode value.
    pub const ALL: [Self; 16] = [
        Self::Off,
        Self::Static,
        Self::RainbowWave,
        Self::ColorRing,
        Self::Planetary,
        Self::DoubleMeteor,
        Self::Energy,
        Self::Adagio,
        Self::Blink,
        Self::Clock,
        Self::ColorPulse,
        Self::ColorShift,
        Self::ColorWave,
        Self::Marquee,
        Self::Rainbow,
        Self::Visor,
    ];

    /// UI name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Static => "Static",
            Self::RainbowWave => "Rainbow Wave",
            Self::ColorRing => "Color Ring",
            Self::Planetary => "Planetary",
            Self::DoubleMeteor => "Double Meteor",
            Self::Energy => "Energy",
            Self::Adagio => "Adagio",
            Self::Blink => "Blink",
            Self::Clock => "Clock",
            Self::ColorPulse => "Color Pulse",
            Self::ColorShift => "Color Shift",
            Self::ColorWave => "Color Wave",
            Self::Marquee => "Marquee",
            Self::Rainbow => "Rainbow",
            Self::Visor => "Visor",
        }
    }

    /// Native mode value.
    #[must_use]
    pub const fn value(self) -> u8 {
        self as u8
    }

    /// Whether the mode takes one color.
    #[must_use]
    pub const fn has_mode_color(self) -> bool {
        matches!(
            self,
            Self::Static | Self::Energy | Self::Adagio | Self::Marquee
        )
    }

    /// Command-line token, such as `rainbow-wave`.
    #[must_use]
    pub fn parse(token: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|mode| token_matches(mode.name(), token))
    }

    const fn command(self) -> DigitalCommand {
        use DigitalCommand::{Effect, Preset};
        match self {
            Self::Off => DigitalCommand::Off,
            Self::Static => DigitalCommand::Static,
            Self::RainbowWave => Effect(Register(0xA8), 0x08, None),
            Self::ColorRing => Effect(Register(0xA6), 0x08, None),
            Self::Planetary => Preset(0x02, None),
            Self::DoubleMeteor => Preset(0x03, None),
            Self::Energy => Preset(0x04, Some(0x0000_1000)),
            Self::Adagio => Preset(0x05, Some(0x0003_F000)),
            Self::Blink => Effect(Register(0xA0), 0x08, None),
            Self::Clock => Effect(Register(0xA1), 0x08, None),
            Self::ColorPulse => Effect(Register(0xA2), 0x09, None),
            Self::ColorShift => Effect(Register(0xA3), 0x09, None),
            Self::ColorWave => Effect(Register(0xA5), 0x09, None),
            Self::Marquee => Effect(Register(0xA6), 0x08, Some(DIGITAL_ZONES)),
            Self::Rainbow => Effect(Register(0xA7), 0x08, None),
            Self::Visor => Effect(Register(0xAA), 0x09, None),
        }
    }
}

fn token_matches(name: &str, token: &str) -> bool {
    name.to_ascii_lowercase().replace('/', "").replace(' ', "-") == token
}

/// Settings rejected before any transfer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// The named mode needs one color.
    MissingColor(&'static str),
    /// The named mode does not take a mode color.
    UnexpectedColor(&'static str),
    /// The named effect drives the whole analog group.
    GroupEffect(&'static str),
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingColor(name) => write!(formatter, "MSI Mystic Light {name} needs a color"),
            Self::UnexpectedColor(name) => {
                write!(formatter, "MSI Mystic Light {name} does not take a color")
            }
            Self::GroupEffect(name) => {
                write!(formatter, "MSI Mystic Light {name} cannot run on one zone")
            }
        }
    }
}

impl std::error::Error for PrepareError {}

/// Colorless modes use black, as the native controller does.
fn mode_color(
    name: &'static str,
    takes_color: bool,
    color: Option<Rgb8>,
) -> Result<Rgb8, PrepareError> {
    match (takes_color, color) {
        (true, Some(color)) => Ok(color),
        (true, None) => Err(PrepareError::MissingColor(name)),
        (false, Some(_)) => Err(PrepareError::UnexpectedColor(name)),
        (false, None) => Ok(Rgb8::BLACK),
    }
}

/// Validated whole-controller mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GlobalMode {
    effect: Effect,
    color: Rgb8,
}

impl GlobalMode {
    /// Direct. Colors come from the zone colors.
    pub const DIRECT: Self = Self {
        effect: Effect::Direct,
        color: Rgb8::BLACK,
    };

    /// Builds a mode. Direct takes its colors per zone, not here.
    ///
    /// # Errors
    ///
    /// Returns [`PrepareError`] when a color is missing or not accepted.
    pub fn new(effect: Effect, color: Option<Rgb8>) -> Result<Self, PrepareError> {
        let color = mode_color(effect.name(), effect.has_mode_color(), color)?;
        Ok(Self { effect, color })
    }
}

/// Validated override for one analog zone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ZoneMode {
    effect: Effect,
    color: Rgb8,
}

impl ZoneMode {
    /// Builds a zone override. Unlike [`GlobalMode`], Direct needs a color.
    ///
    /// # Errors
    ///
    /// Returns [`PrepareError`] for a group effect, a missing color or a color
    /// the effect does not take.
    pub fn new(effect: Effect, color: Option<Rgb8>) -> Result<Self, PrepareError> {
        if !effect.is_zone_effect() {
            return Err(PrepareError::GroupEffect(effect.name()));
        }
        let takes_color = effect == Effect::Direct || effect.has_mode_color();
        let color = mode_color(effect.name(), takes_color, color)?;
        Ok(Self { effect, color })
    }
}

/// Validated digital header mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DigitalMode {
    mode: JRainbowMode,
    color: Rgb8,
}

impl DigitalMode {
    /// Builds a digital header mode.
    ///
    /// # Errors
    ///
    /// Returns [`PrepareError`] when a color is missing or not accepted.
    pub fn new(mode: JRainbowMode, color: Option<Rgb8>) -> Result<Self, PrepareError> {
        let color = mode_color(mode.name(), mode.has_mode_color(), color)?;
        Ok(Self { mode, color })
    }
}

/// Controller identity, zones and whole-controller modes.
///
/// Zone modes are listed by [`Effect::ZONE`] and [`JRainbowMode::ALL`]. The
/// digital header zone has no LED entry.
#[must_use]
pub fn describe() -> ControllerDescription {
    let leds: Vec<String> = AnalogZone::ALL
        .into_iter()
        .map(|zone| zone.name().to_owned())
        .collect();
    let mut zones = leds.clone();
    zones.push(JRAINBOW_ZONE_NAME.to_owned());
    ControllerDescription {
        name: NAME.to_owned(),
        vendor: VENDOR.to_owned(),
        description: DESCRIPTION.to_owned(),
        device_type: DeviceType::Motherboard,
        modes: Effect::ALL
            .into_iter()
            .map(|effect| ModeDescription {
                name: effect.name().to_owned(),
                value: u32::from(effect.value()),
                color_mode: match effect {
                    Effect::Direct => ModeColorMode::PerLed,
                    _ if effect.has_mode_color() => ModeColorMode::ModeSpecific,
                    _ => ModeColorMode::None,
                },
                speed: None,
                brightness: None,
            })
            .collect(),
        zone_names: zones,
        led_names: leds,
        capabilities: ControllerCapabilities::DIRECT_COLOR
            .union(ControllerCapabilities::PER_LED_COLOR)
            .union(ControllerCapabilities::EFFECTS),
    }
}

/// Lighting state and the bus it drives.
///
/// Native updates discard transfer results. Here every update returns the
/// first error, but still runs the later steps that the native code runs.
#[derive(Debug)]
pub struct Controller<B> {
    bus: B,
    /// The analog zones were reset and put into static mode.
    static_ready: bool,
    mode: GlobalMode,
    colors: [Rgb8; ANALOG_ZONE_COUNT],
    zone_modes: [Option<ZoneMode>; ANALOG_ZONE_COUNT],
}

type Update<B> = Result<(), WriteError<<B as SmBus>::Error>>;

impl<B: SmBus> Controller<B> {
    /// Starts in Direct with black zones and no overrides. Nothing is sent.
    #[must_use]
    pub const fn new(bus: B) -> Self {
        Self {
            bus,
            static_ready: false,
            mode: GlobalMode::DIRECT,
            colors: [Rgb8::BLACK; ANALOG_ZONE_COUNT],
            zone_modes: [None; ANALOG_ZONE_COUNT],
        }
    }

    /// Bus used by this controller.
    pub const fn bus(&self) -> &B {
        &self.bus
    }

    /// Selects a whole-controller mode, then reapplies the zone overrides
    /// unless the mode is a group effect.
    ///
    /// # Errors
    ///
    /// Returns the first failed write.
    pub fn set_mode(&mut self, mode: GlobalMode) -> Update<B> {
        self.mode = mode;
        let mut result = self.set_effect(mode.effect, mode.color);
        if mode.effect == Effect::Direct {
            let colors = self.write_direct_colors();
            result = result.and(colors);
        }
        if mode.effect.is_zone_effect() {
            for zone in AnalogZone::ALL {
                if self.zone_modes[zone.index()].is_some() {
                    let applied = self.apply_zone(zone);
                    result = result.and(applied);
                }
            }
        }
        result
    }

    /// Stores all zone colors. They are sent in Direct to zones without an
    /// override.
    ///
    /// # Errors
    ///
    /// Returns the first failed write. Later zones are not written.
    pub fn set_colors(&mut self, colors: [Rgb8; ANALOG_ZONE_COUNT]) -> Update<B> {
        self.colors = colors;
        if self.mode.effect == Effect::Direct {
            self.write_direct_colors()
        } else {
            Ok(())
        }
    }

    /// Stores one zone color. It is sent in Direct when the zone has no
    /// override.
    ///
    /// # Errors
    ///
    /// Returns the first failed write.
    pub fn set_zone_color(&mut self, zone: AnalogZone, color: Rgb8) -> Update<B> {
        self.colors[zone.index()] = color;
        if self.mode.effect == Effect::Direct && self.zone_modes[zone.index()].is_none() {
            self.write_zone_color(zone)
        } else {
            Ok(())
        }
    }

    /// Sets or clears one zone override. A cleared zone returns to the
    /// whole-controller mode. During a group effect the override is only stored.
    ///
    /// # Errors
    ///
    /// Returns the first failed write.
    pub fn set_zone_mode(&mut self, zone: AnalogZone, mode: Option<ZoneMode>) -> Update<B> {
        self.zone_modes[zone.index()] = mode;
        if self.mode.effect.is_zone_effect() {
            self.apply_zone(zone)
        } else {
            Ok(())
        }
    }

    /// Sets the digital header mode. The analog state is not changed.
    ///
    /// # Errors
    ///
    /// Returns the first failed write.
    pub fn set_digital_mode(&mut self, setting: DigitalMode) -> Update<B> {
        let DigitalMode { mode, color } = setting;
        let command = mode.command();
        self.select_zones(0)?;
        if matches!(command, DigitalCommand::Off) {
            self.command(Register::DIGITAL_ENABLE, 0)?;
            self.select_zones(DIGITAL_ZONES)?;
            return self.command(Register::DIGITAL_PRESET, 0);
        }

        self.command(Register::DIGITAL_ENABLE, 1)?;
        self.command(Register(0x84), 0xFE)?;
        self.command(Register(0x85), 0)?;
        self.command(Register(0xC1), 0)?;
        self.command(Register(0xC3), 0)?;
        let color_mask = match command {
            DigitalCommand::Off => None,
            DigitalCommand::Static => {
                self.command(Register::DIGITAL_EFFECT, 0)?;
                return self.write_digital_static(color);
            }
            DigitalCommand::Preset(value, mask) => {
                self.command(Register::DIGITAL_ENABLE, 0)?;
                self.command(Register::DIGITAL_PRESET, value)?;
                mask
            }
            DigitalCommand::Effect(register, value, mask) => {
                self.command(Register::DIGITAL_EFFECT, 0)?;
                self.command(register, value)?;
                mask
            }
        };
        color_mask.map_or(Ok(()), |mask| self.write_color(mask, color))
    }

    /// Transfers the color with only the digital mask selected, which keeps
    /// the analog colors. The commit runs even when the transfer fails.
    fn write_digital_static(&mut self, color: Rgb8) -> Update<B> {
        self.write_color(DIGITAL_ZONES, color)?;
        self.select_zones(0)?;
        let colored = self
            .command(Register::DIGITAL_STATIC, 0xFE)
            .and_then(|()| self.write_color(DIGITAL_ZONES, color));
        let committed = self
            .select_zones(0)
            .and_then(|()| self.command(Register::DIGITAL_STATIC, 1));
        colored.and(committed)
    }

    fn set_effect(&mut self, effect: Effect, color: Rgb8) -> Update<B> {
        self.static_ready = false;
        if effect.is_zone_effect() {
            self.prepare_static()?;
            self.write_effect(effect, SUPPORTED_ZONES, color)
        } else {
            self.reset_analog()?;
            self.write_effect(effect, ALL_ANALOG_ZONES, color)
        }
    }

    fn write_direct_colors(&mut self) -> Update<B> {
        for zone in AnalogZone::ALL {
            if self.zone_modes[zone.index()].is_none() {
                self.write_zone_color(zone)?;
            }
        }
        Ok(())
    }

    /// A failure here makes the next update prepare the zones again.
    fn write_zone_color(&mut self, zone: AnalogZone) -> Update<B> {
        self.ensure_static()?;
        let result = self.write_color(u32::from(zone.mask()), self.colors[zone.index()]);
        self.static_ready = result.is_ok();
        result
    }

    /// Applies the zone override, or the whole-controller mode without one.
    fn apply_zone(&mut self, zone: AnalogZone) -> Update<B> {
        let (effect, color) = match self.zone_modes[zone.index()] {
            Some(mode) => (mode.effect, mode.color),
            None if self.mode.effect == Effect::Direct => {
                (Effect::Direct, self.colors[zone.index()])
            }
            None => (self.mode.effect, self.mode.color),
        };
        let mask = u32::from(zone.mask());
        self.ensure_static()?;
        self.set_analog_mode(mask, MODE_STATIC)?;
        match effect {
            Effect::Off => self.write_color(mask, Rgb8::BLACK),
            Effect::Direct => self.write_color(mask, color),
            _ => self.write_effect(effect, mask, color),
        }
    }

    fn ensure_static(&mut self) -> Update<B> {
        if self.static_ready {
            Ok(())
        } else {
            self.prepare_static()
        }
    }

    fn prepare_static(&mut self) -> Update<B> {
        self.reset_analog()?;
        self.set_analog_mode(SUPPORTED_ZONES, MODE_STATIC)?;
        self.write_color(SUPPORTED_ZONES, Rgb8::BLACK)?;
        self.static_ready = true;
        Ok(())
    }

    /// A group effect owns the analog outputs until both the mode and color
    /// are reset for its mask.
    fn reset_analog(&mut self) -> Update<B> {
        self.set_analog_mode(ALL_ANALOG_ZONES, MODE_GLOBAL_RESET)?;
        self.write_color(ALL_ANALOG_ZONES, Rgb8::BLACK)
    }

    fn set_analog_mode(&mut self, mask: u32, mode: u8) -> Update<B> {
        self.write_color(mask, Rgb8::BLACK)?;
        self.bus.delay(COMMAND_DELAY);
        self.command(Register::MODE, mode)
    }

    fn write_effect(&mut self, effect: Effect, mask: u32, color: Rgb8) -> Update<B> {
        let Some(command) = effect.command() else {
            return Ok(());
        };
        if effect == Effect::Lightning {
            self.write_color(mask, Rgb8::new(0xFF, 0x00, 0x00))?;
            self.bus.delay(LIGHTNING_DELAY);
        } else {
            self.write_color(mask, color)?;
        }
        self.select_zones(mask)?;
        for (register, value) in command.parameters {
            self.write(*register, *value)?;
        }
        self.command(command.register, command.value)
    }

    fn select_zones(&mut self, mask: u32) -> Update<B> {
        let [low, high, ext_low, ext_high] = mask.to_le_bytes();
        self.write(Register::ZONE_LOW, low)?;
        self.write(Register::ZONE_HIGH, high)?;
        self.write(Register::ZONE_EXT_LOW, ext_low)?;
        self.write(Register::ZONE_EXT_HIGH, ext_high)
    }

    fn write_color(&mut self, mask: u32, color: Rgb8) -> Update<B> {
        self.select_zones(mask)?;
        self.write(Register::RED, color.r)?;
        self.write(Register::GREEN, color.g)?;
        self.write(Register::BLUE, color.b)
    }

    fn command(&mut self, register: Register, value: u8) -> Update<B> {
        for _ in 0..COMMAND_REPEATS {
            self.write(register, value)?;
            self.bus.delay(COMMAND_DELAY);
        }
        Ok(())
    }

    fn write(&mut self, register: Register, value: u8) -> Update<B> {
        self.bus
            .write_byte_data(register, value)
            .map_err(|source| WriteError { register, source })
    }
}

/// One planned step.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    /// `SMBus` byte-data write to [`ADDRESS`].
    Write {
        /// Register.
        register: Register,
        /// Value.
        value: u8,
    },
    /// Wait before the next write.
    Delay(Duration),
}

#[derive(Debug, Default)]
struct Recorder {
    steps: Vec<Step>,
}

impl SmBus for Recorder {
    type Error = Infallible;

    /// Updates never read. Detection does not run on a plan.
    fn read_byte_data(&mut self, _register: Register) -> Result<u8, Self::Error> {
        Ok(0)
    }

    fn write_byte_data(&mut self, register: Register, value: u8) -> Result<(), Self::Error> {
        self.steps.push(Step::Write { register, value });
        Ok(())
    }

    fn delay(&mut self, duration: Duration) {
        self.steps.push(Step::Delay(duration));
    }
}

fn record(
    update: impl FnOnce(&mut Controller<Recorder>) -> Result<(), WriteError<Infallible>>,
) -> Vec<Step> {
    let mut controller = Controller::new(Recorder::default());
    let Ok(()) = update(&mut controller);
    controller.bus.steps
}

/// Plans a whole-controller mode from a new controller. `colors` is used by
/// Direct only.
#[must_use]
pub fn plan_mode(mode: GlobalMode, colors: [Rgb8; ANALOG_ZONE_COUNT]) -> Vec<Step> {
    record(|controller| {
        controller.colors = colors;
        controller.set_mode(mode)
    })
}

/// Plans one zone override from a new controller.
#[must_use]
pub fn plan_zone_mode(zone: AnalogZone, mode: ZoneMode) -> Vec<Step> {
    record(|controller| controller.set_zone_mode(zone, Some(mode)))
}

/// Plans one digital header mode.
#[must_use]
pub fn plan_digital_mode(mode: DigitalMode) -> Vec<Step> {
    record(|controller| controller.set_digital_mode(mode))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAINBOARD: &str = "X470 GAMING PRO CARBON (MS-7B78)";
    const COLOR: Rgb8 = Rgb8::new(0x11, 0x22, 0x33);
    const HOST: BusIdentity = BusIdentity {
        vendor: 0x1022,
        device: 0x790B,
        subsystem_vendor: 0x1462,
        subsystem_device: 0x7B78,
    };

    /// Flat log entry: a write, or a delay in milliseconds.
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Log {
        W(u8, u8),
        D(u128),
    }
    use Log::{D, W};

    #[derive(Debug, Default)]
    struct FakeBus {
        board_id: Option<u8>,
        signature: Option<u8>,
        reads: Vec<u8>,
        log: Vec<Log>,
        writes: usize,
        /// Write numbers that fail, counted from zero.
        failing: Vec<usize>,
    }

    impl FakeBus {
        fn device() -> Self {
            Self {
                board_id: Some(0x78),
                signature: Some(0x0A),
                ..Self::default()
            }
        }

        fn failing_at(write: usize) -> Self {
            Self {
                failing: vec![write],
                ..Self::default()
            }
        }
    }

    impl SmBus for FakeBus {
        type Error = &'static str;

        fn read_byte_data(&mut self, register: Register) -> Result<u8, Self::Error> {
            self.reads.push(register.address());
            match register.address() {
                0xF1 => self.board_id,
                0xF2 => self.signature,
                other => panic!("unexpected read 0x{other:02X}"),
            }
            .ok_or("nack")
        }

        fn write_byte_data(&mut self, register: Register, value: u8) -> Result<(), Self::Error> {
            let nth = self.writes;
            self.writes += 1;
            if self.failing.contains(&nth) {
                return Err("nack");
            }
            self.log.push(W(register.address(), value));
            Ok(())
        }

        fn delay(&mut self, duration: Duration) {
            self.log.push(D(duration.as_millis()));
        }
    }

    fn flat(steps: &[Step]) -> Vec<Log> {
        steps
            .iter()
            .map(|step| match step {
                Step::Write { register, value } => W(register.address(), *value),
                Step::Delay(duration) => D(duration.as_millis()),
            })
            .collect()
    }

    fn command(register: u8, value: u8) -> Vec<Log> {
        [W(register, value), D(30)].repeat(3)
    }

    fn select(mask: [u8; 4]) -> Vec<Log> {
        vec![
            W(0x80, mask[0]),
            W(0x81, mask[1]),
            W(0x82, mask[2]),
            W(0x83, mask[3]),
        ]
    }

    fn color(mask: [u8; 4], rgb: [u8; 3]) -> Vec<Log> {
        let mut log = select(mask);
        log.extend([W(0x88, rgb[0]), W(0x89, rgb[1]), W(0x8A, rgb[2])]);
        log
    }

    fn mode(mask: [u8; 4], value: u8) -> Vec<Log> {
        [color(mask, [0; 3]), vec![D(30)], command(0x9F, value)].concat()
    }

    const ALL: [u8; 4] = [0xFF, 0x07, 0, 0];
    const SUPPORTED: [u8; 4] = [0x7F, 0x04, 0, 0];
    const DIGITAL: [u8; 4] = [0x00, 0xF8, 0xFF, 0xFF];
    const NONE: [u8; 4] = [0; 4];
    const RGB: [u8; 3] = [0x11, 0x22, 0x33];

    fn reset() -> Vec<Log> {
        [mode(ALL, 0), color(ALL, [0; 3])].concat()
    }

    fn prepare() -> Vec<Log> {
        [reset(), mode(SUPPORTED, 2), color(SUPPORTED, [0; 3])].concat()
    }

    fn global(effect: Effect, color: Option<Rgb8>) -> GlobalMode {
        GlobalMode::new(effect, color).expect("global mode")
    }

    fn zone_mode(effect: Effect, color: Option<Rgb8>) -> ZoneMode {
        ZoneMode::new(effect, color).expect("zone mode")
    }

    /// Runs `update` and returns only the log it added.
    fn added(
        controller: &mut Controller<FakeBus>,
        update: impl FnOnce(&mut Controller<FakeBus>) -> Update<FakeBus>,
    ) -> Vec<Log> {
        let before = controller.bus.log.len();
        update(controller).expect("update");
        controller.bus.log[before..].to_vec()
    }

    #[test]
    fn detection_needs_board_host_and_identity_bytes() {
        assert!(match_host(MAINBOARD, HOST));
        for other in [
            BusIdentity {
                vendor: 0x8086,
                ..HOST
            },
            BusIdentity {
                device: 0x790E,
                ..HOST
            },
            BusIdentity {
                subsystem_vendor: 0x1043,
                ..HOST
            },
            BusIdentity {
                subsystem_device: 0x7B79,
                ..HOST
            },
        ] {
            assert!(!match_host(MAINBOARD, other));
        }
        for name in ["", "MS-7B78", "X470 GAMING PRO CARBON (MS-7B78) "] {
            assert!(!match_host(name, HOST));
        }

        for (board_id, signature, expected, reads) in [
            (Some(0x78), Some(0x0A), true, vec![0xF1, 0xF2]),
            (Some(0x78), Some(0x0B), false, vec![0xF1, 0xF2]),
            (Some(0x78), None, false, vec![0xF1, 0xF2]),
            (Some(0x79), Some(0x0A), false, vec![0xF1]),
            (None, Some(0x0A), false, vec![0xF1]),
        ] {
            let mut bus = FakeBus {
                board_id,
                signature,
                ..FakeBus::default()
            };
            assert_eq!(is_supported(&mut bus), expected);
            assert_eq!(bus.reads, reads);
            assert!(bus.log.is_empty());
        }
    }

    #[test]
    fn detector_reads_only_matching_hosts_and_takes_the_first() {
        let other = BusIdentity {
            device: 0x790E,
            ..HOST
        };
        let mut visited = 0;
        let buses = [
            (other, FakeBus::device()),
            (HOST, FakeBus::default()),
            (HOST, FakeBus::device()),
            (HOST, FakeBus::device()),
        ]
        .into_iter()
        .inspect(|_| visited += 1);
        let controller = detect(MAINBOARD, buses).expect("third bus");
        assert_eq!(controller.bus().reads, [0xF1, 0xF2]);
        assert!(controller.bus().log.is_empty());
        assert_eq!(visited, 3);
        assert!(detect("MS-7B78", [(HOST, FakeBus::device())]).is_none());
        assert!(detect(MAINBOARD, [(other, FakeBus::device())]).is_none());
    }

    #[test]
    fn description_matches_the_native_controller() {
        let description = describe();
        assert_eq!(description.name, "MSI X470 Gaming Pro Carbon");
        assert_eq!(description.led_names.len(), 8);
        assert_eq!(description.zone_names.len(), 9);
        assert_eq!(description.zone_names[0], "I/O Cover");
        assert_eq!(description.zone_names[7], "JRGB1");
        assert_eq!(description.zone_names[8], "JRAINBOW1");
        let modes: Vec<_> = description
            .modes
            .iter()
            .map(|mode| (mode.name.as_str(), mode.value, mode.color_mode))
            .collect();
        assert_eq!(
            modes,
            [
                ("Direct", 0x00, ModeColorMode::PerLed),
                ("Off", 0x01, ModeColorMode::None),
                ("Breathing", 0x90, ModeColorMode::ModeSpecific),
                ("Flashing", 0x91, ModeColorMode::ModeSpecific),
                ("Double Flashing", 0x99, ModeColorMode::ModeSpecific),
                ("Marquee", 0x92, ModeColorMode::ModeSpecific),
                ("Meteor", 0x93, ModeColorMode::ModeSpecific),
                ("Stack", 0x94, ModeColorMode::ModeSpecific),
                ("Rainbow", 0x95, ModeColorMode::None),
                ("Lightning", 0x96, ModeColorMode::None),
                ("Default", 0x03, ModeColorMode::None),
            ]
        );
        assert_eq!(location("AMD SMBus"), "I2C: AMD SMBus, address 0x29");
        let masks = AnalogZone::ALL.map(AnalogZone::mask);
        assert_eq!(masks, [0x400, 2, 4, 8, 0x10, 0x20, 0x40, 1]);
        for (index, mode) in JRainbowMode::ALL.into_iter().enumerate() {
            assert_eq!(usize::from(mode.value()), index);
        }
    }

    #[test]
    fn tokens_and_colors_are_validated_before_planning() {
        assert_eq!(AnalogZone::parse("io-cover"), Some(AnalogZone::IoCover));
        assert_eq!(
            AnalogZone::parse("mystic-light-4"),
            Some(AnalogZone::MysticLight4)
        );
        assert_eq!(AnalogZone::parse("jrainbow1"), None);
        assert_eq!(
            Effect::parse("double-flashing"),
            Some(Effect::DoubleFlashing)
        );
        assert_eq!(Effect::parse("0x90"), None);
        assert_eq!(
            JRainbowMode::parse("rainbow-wave"),
            Some(JRainbowMode::RainbowWave)
        );
        assert_eq!(JRainbowMode::parse("jazz"), None);

        assert_eq!(
            GlobalMode::new(Effect::Breathing, None),
            Err(PrepareError::MissingColor("Breathing"))
        );
        assert_eq!(
            GlobalMode::new(Effect::Direct, Some(COLOR)),
            Err(PrepareError::UnexpectedColor("Direct"))
        );
        assert_eq!(
            ZoneMode::new(Effect::Direct, None),
            Err(PrepareError::MissingColor("Direct"))
        );
        assert_eq!(
            ZoneMode::new(Effect::Lightning, Some(COLOR)),
            Err(PrepareError::UnexpectedColor("Lightning"))
        );
        for effect in [
            Effect::Marquee,
            Effect::Meteor,
            Effect::Stack,
            Effect::Rainbow,
            Effect::Default,
        ] {
            assert_eq!(
                ZoneMode::new(effect, Some(COLOR)),
                Err(PrepareError::GroupEffect(effect.name()))
            );
        }
        assert_eq!(
            DigitalMode::new(JRainbowMode::Energy, None),
            Err(PrepareError::MissingColor("Energy"))
        );
        assert_eq!(
            DigitalMode::new(JRainbowMode::Visor, Some(COLOR)),
            Err(PrepareError::UnexpectedColor("Visor"))
        );
    }

    #[test]
    fn direct_prepares_static_control_and_writes_each_zone() {
        let colors = [1, 2, 3, 4, 5, 6, 7, 8].map(|value| Rgb8::new(value, 0x20, 0x30));
        let mut expected = prepare();
        for (mask, red) in [
            ([0x00, 0x04, 0, 0], 1),
            ([0x02, 0, 0, 0], 2),
            ([0x04, 0, 0, 0], 3),
            ([0x08, 0, 0, 0], 4),
            ([0x10, 0, 0, 0], 5),
            ([0x20, 0, 0, 0], 6),
            ([0x40, 0, 0, 0], 7),
            ([0x01, 0, 0, 0], 8),
        ] {
            expected.extend(color(mask, [red, 0x20, 0x30]));
        }
        assert_eq!(flat(&plan_mode(GlobalMode::DIRECT, colors)), expected);
    }

    #[test]
    fn zone_capable_effects_match_native_registers() {
        let black = [Rgb8::BLACK; ANALOG_ZONE_COUNT];
        let plan = |effect, color| flat(&plan_mode(global(effect, color), black));
        assert_eq!(plan(Effect::Off, None), prepare());

        for (effect, parameters, register) in [
            (Effect::Breathing, vec![W(0xE0, 0), W(0xE1, 0x0D)], 0x90),
            (
                Effect::Flashing,
                vec![W(0xE0, 0), W(0xE1, 0x32), W(0xE2, 0x64)],
                0x91,
            ),
            (
                Effect::DoubleFlashing,
                vec![
                    W(0xE0, 2),
                    W(0xE1, 0x32),
                    W(0xE2, 0x19),
                    W(0xE3, 0),
                    W(0xE5, 0x64),
                ],
                0x99,
            ),
        ] {
            let expected = [
                prepare(),
                color(SUPPORTED, RGB),
                select(SUPPORTED),
                parameters,
                command(register, 2),
            ]
            .concat();
            assert_eq!(plan(effect, Some(COLOR)), expected, "{effect:?}");
        }

        let lightning = [
            prepare(),
            color(SUPPORTED, [0xFF, 0, 0]),
            vec![D(50)],
            select(SUPPORTED),
            command(0x96, 2),
        ]
        .concat();
        assert_eq!(plan(Effect::Lightning, None), lightning);
    }

    #[test]
    fn group_effects_match_native_registers() {
        for (effect, mode_color, rgb, parameters, register) in [
            (Effect::Marquee, Some(COLOR), RGB, vec![], 0x92),
            (Effect::Meteor, Some(COLOR), RGB, vec![], 0x93),
            (
                Effect::Stack,
                Some(COLOR),
                RGB,
                vec![W(0xE0, 0), W(0xE1, 0)],
                0x94,
            ),
            (Effect::Rainbow, None, [0; 3], vec![W(0xE1, 3)], 0x95),
            (Effect::Default, None, [0; 3], vec![W(0xE1, 3)], 0x95),
        ] {
            let expected = [
                reset(),
                color(ALL, rgb),
                select(ALL),
                parameters,
                command(register, 0),
            ]
            .concat();
            let plan = plan_mode(global(effect, mode_color), [COLOR; ANALOG_ZONE_COUNT]);
            assert_eq!(flat(&plan), expected, "{effect:?}");
        }
    }

    #[test]
    fn zone_modes_prepare_once_and_fall_back_to_the_global_mode() {
        const LOGO: [u8; 4] = [0x20, 0, 0, 0];
        let zone = AnalogZone::Logo1;
        let breathing = zone_mode(Effect::Breathing, Some(COLOR));
        let effect = [
            mode(LOGO, 2),
            color(LOGO, RGB),
            select(LOGO),
            vec![W(0xE0, 0), W(0xE1, 0x0D)],
            command(0x90, 2),
        ]
        .concat();
        let mut controller = Controller::new(FakeBus::default());
        let first = added(&mut controller, |c| c.set_zone_mode(zone, Some(breathing)));
        assert_eq!(first, [prepare(), effect.clone()].concat());
        assert_eq!(flat(&plan_zone_mode(zone, breathing)), first);
        let again = added(&mut controller, |c| c.set_zone_mode(zone, Some(breathing)));
        assert_eq!(again, effect);

        // The stored color stays hidden until the override is cleared.
        let hidden = added(&mut controller, |c| c.set_zone_color(zone, COLOR));
        assert!(hidden.is_empty());
        let cleared = added(&mut controller, |c| c.set_zone_mode(zone, None));
        assert_eq!(cleared, [mode(LOGO, 2), color(LOGO, RGB)].concat());

        let off = zone_mode(Effect::Off, None);
        let off = added(&mut controller, |c| c.set_zone_mode(zone, Some(off)));
        assert_eq!(off, [mode(LOGO, 2), color(LOGO, [0; 3])].concat());
        let direct = zone_mode(Effect::Direct, Some(COLOR));
        let direct = added(&mut controller, |c| c.set_zone_mode(zone, Some(direct)));
        assert_eq!(direct, cleared);
    }

    #[test]
    fn global_changes_respect_zone_overrides_and_group_effects() {
        const LOGO: [u8; 4] = [0x40, 0, 0, 0];
        let zone = AnalogZone::Logo2;
        let direct = zone_mode(Effect::Direct, Some(COLOR));
        let mut controller = Controller::new(FakeBus::default());
        controller
            .set_mode(global(Effect::Rainbow, None))
            .expect("rainbow");

        // A group effect stores zone changes without writing them.
        let stored = added(&mut controller, |c| {
            c.set_zone_mode(zone, Some(direct))?;
            c.set_colors([COLOR; ANALOG_ZONE_COUNT])?;
            c.set_zone_color(AnalogZone::Jrgb1, COLOR)
        });
        assert!(stored.is_empty());

        let direct = added(&mut controller, |c| c.set_mode(GlobalMode::DIRECT));
        let mut expected = prepare();
        for mask in [
            [0x00, 0x04, 0, 0],
            [0x02, 0, 0, 0],
            [0x04, 0, 0, 0],
            [0x08, 0, 0, 0],
            [0x10, 0, 0, 0],
            [0x20, 0, 0, 0],
            [0x01, 0, 0, 0],
        ] {
            expected.extend(color(mask, RGB));
        }
        let applied = [mode(LOGO, 2), color(LOGO, RGB)].concat();
        expected.extend(applied.clone());
        assert_eq!(direct, expected);

        let off = added(&mut controller, |c| c.set_mode(global(Effect::Off, None)));
        assert_eq!(off, [prepare(), applied].concat());
    }

    #[test]
    fn digital_modes_match_native_registers() {
        let plan = |mode, color| {
            let mode = DigitalMode::new(mode, color).expect("digital mode");
            flat(&plan_digital_mode(mode))
        };
        assert_eq!(
            plan(JRainbowMode::Off, None),
            [
                select(NONE),
                command(0x9D, 0),
                select(DIGITAL),
                command(0x9B, 0)
            ]
            .concat()
        );
        let enable = [
            select(NONE),
            command(0x9D, 1),
            command(0x84, 0xFE),
            command(0x85, 0),
            command(0xC1, 0),
            command(0xC3, 0),
        ]
        .concat();
        for (mode, prepared, register, value, mask) in [
            (JRainbowMode::RainbowWave, 0xAF, 0xA8, 0x08, None),
            (JRainbowMode::ColorRing, 0xAF, 0xA6, 0x08, None),
            (JRainbowMode::Planetary, 0x9D, 0x9B, 0x02, None),
            (JRainbowMode::DoubleMeteor, 0x9D, 0x9B, 0x03, None),
            (
                JRainbowMode::Energy,
                0x9D,
                0x9B,
                0x04,
                Some([0, 0x10, 0, 0]),
            ),
            (
                JRainbowMode::Adagio,
                0x9D,
                0x9B,
                0x05,
                Some([0, 0xF0, 3, 0]),
            ),
            (JRainbowMode::Blink, 0xAF, 0xA0, 0x08, None),
            (JRainbowMode::Clock, 0xAF, 0xA1, 0x08, None),
            (JRainbowMode::ColorPulse, 0xAF, 0xA2, 0x09, None),
            (JRainbowMode::ColorShift, 0xAF, 0xA3, 0x09, None),
            (JRainbowMode::ColorWave, 0xAF, 0xA5, 0x09, None),
            (JRainbowMode::Marquee, 0xAF, 0xA6, 0x08, Some(DIGITAL)),
            (JRainbowMode::Rainbow, 0xAF, 0xA7, 0x08, None),
            (JRainbowMode::Visor, 0xAF, 0xAA, 0x09, None),
        ] {
            let mut expected = [
                enable.clone(),
                command(prepared, 0),
                command(register, value),
            ]
            .concat();
            if let Some(mask) = mask {
                expected.extend(color(mask, RGB));
            }
            assert_eq!(plan(mode, mask.map(|_| COLOR)), expected, "{mode:?}");
        }
        assert_eq!(
            plan(JRainbowMode::Static, Some(COLOR)),
            [
                enable,
                command(0xAF, 0),
                color(DIGITAL, RGB),
                select(NONE),
                command(0x8F, 0xFE),
                color(DIGITAL, RGB),
                select(NONE),
                command(0x8F, 1),
            ]
            .concat()
        );
    }

    #[test]
    fn failed_preparation_is_reported_and_retried() {
        // Write 0 fails the reset. The color pass then prepares again.
        let mut controller = Controller::new(FakeBus::failing_at(0));
        let error = controller.set_mode(GlobalMode::DIRECT).unwrap_err();
        assert_eq!(
            error.to_string(),
            "MSI Mystic Light SMBus write failed at register 0x80: nack"
        );
        let mut expected = prepare();
        for zone in AnalogZone::ALL {
            let [low, high] = zone.mask().to_le_bytes();
            expected.extend(color([low, high, 0, 0], [0; 3]));
        }
        assert_eq!(controller.bus().log, expected);
    }

    #[test]
    fn failed_color_stops_later_zones_and_prepares_again() {
        // Preparation is 34 writes and each zone color is 7.
        let mut controller = Controller::new(FakeBus::failing_at(34 + 7 + 6));
        let error = controller
            .set_colors([COLOR; ANALOG_ZONE_COUNT])
            .unwrap_err();
        assert_eq!(error.register.address(), 0x8A);
        assert_eq!(controller.bus().writes, 34 + 7 + 7);
        let retried = added(&mut controller, |c| {
            c.set_zone_color(AnalogZone::Jrgb1, COLOR)
        });
        assert_eq!(retried, [prepare(), color([1, 0, 0, 0], RGB)].concat());
    }

    #[test]
    fn failed_commands_stop_without_a_delay() {
        let mut controller = Controller::new(FakeBus::failing_at(5));
        let mode = DigitalMode::new(JRainbowMode::Off, None).expect("mode");
        let error = controller.set_digital_mode(mode).unwrap_err();
        assert_eq!(error.register.address(), 0x9D);
        assert_eq!(
            controller.bus().log,
            [select(NONE), vec![W(0x9D, 0), D(30)]].concat()
        );
    }

    #[test]
    fn digital_static_commits_after_a_failed_color_transfer() {
        // 4 select, 18 command, 7 color and 4 select writes precede 0x8F.
        let mut controller = Controller::new(FakeBus::failing_at(4 + 18 + 7 + 4));
        let mode = DigitalMode::new(JRainbowMode::Static, Some(COLOR)).expect("mode");
        let error = controller.set_digital_mode(mode).unwrap_err();
        assert_eq!(error.register.address(), 0x8F);
        let commit = [select(NONE), command(0x8F, 1)].concat();
        assert!(controller.bus().log.ends_with(&commit));
    }
}
