//! `ZOTAC` 30/40 series GPU (native `ZotacV2GPUController`).
//!
//! Sixteen `REGISTER_I2C_PCI_DETECTOR` rows share address `0x49`. Identity is a
//! raw `I2C` read. The version block is a separate write. This crate does not
//! open a bus. The UI exposes one zone. Hardware zones stay synchronized.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// `I2C` address on every detector row.
pub const ADDRESS: u8 = 0x49;
/// NVIDIA vendor.
pub const NVIDIA_VENDOR: u16 = 0x10DE;
/// `ZOTAC` subsystem vendor.
pub const ZOTAC_SUBVENDOR: u16 = 0x19DA;
/// RGB register, stored as the first byte of the raw block.
pub const REG_RGB: u8 = 0xA0;
/// Block length of `SendCommand`.
pub const PACKET_LEN: usize = 21;
/// Idle config index.
pub const CONFIG_IDLE: u8 = 0x00;
/// Active config index.
pub const CONFIG_ACTIVE: u8 = 0x01;
/// Synchronized internal zones. This is the only sync mode the UI writes.
pub const SYNC_SYNCHRONIZED: u8 = 0x01;
/// Synchronized including the external strip. The UI does not select this.
pub const SYNC_WITH_EXTERNAL: u8 = 0x02;
/// `MODE_DIRECTION_RIGHT`.
pub const DIRECTION_RIGHT: u32 = 1;
/// Vendor string.
pub const VENDOR: &str = "ZOTAC";
/// The RGB controller creates one single-LED zone.
pub const ZONE_NAME: &str = "GPU Zone";
/// The one LED.
pub const LED_NAME: &str = "GPU LED";

/// Static.
pub const MODE_STATIC: u8 = 0x00;
/// Breath.
pub const MODE_BREATH: u8 = 0x01;
/// Fade.
pub const MODE_FADE: u8 = 0x02;
/// Wink.
pub const MODE_WINK: u8 = 0x03;
/// Flash. Present only when the card has more than one zone.
pub const MODE_FLASH: u8 = 0x04;
/// Shine. The UI does not register it.
pub const MODE_SHINE: u8 = 0x05;
/// Random.
pub const MODE_RANDOM: u8 = 0x06;
/// Slide.
pub const MODE_SLIDE: u8 = 0x07;
/// Rainbow.
pub const MODE_RAINBOW: u8 = 0x08;
/// Marquee.
pub const MODE_MARQUEE: u8 = 0x09;
/// Drip.
pub const MODE_DRIP: u8 = 0x0A;
/// Dance. The UI does not register it.
pub const MODE_DANCE: u8 = 0x0B;
/// Duet.
pub const MODE_DUET: u8 = 0x17;
/// Path.
pub const MODE_PATH: u8 = 0x18;

/// Circuit enabled. The byte is `0x00` when the mode name contains `(circuit)`.
pub const CIRCUIT_ON: u8 = 0x00;
/// Circuit disabled.
pub const CIRCUIT_OFF: u8 = 0x01;
/// Modes other than rainbow, marquee, drip, and duet write circuit `0`.
pub const CIRCUIT_UNUSED: u8 = 0xFF;

/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_MODE_SPECIFIC`.
pub const COLOR_SPECIFIC: u32 = 2;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_DIRECTION_LR`.
pub const FLAG_DIRECTION: u32 = 1 << 1;
/// `OpenRGB` `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_BRIGHTNESS: u32 = 1 << 4;
/// `OpenRGB` `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_SPECIFIC: u32 = 1 << 6;
/// `OpenRGB` `MODE_FLAG_AUTOMATIC_SAVE`.
pub const FLAG_AUTOMATIC_SAVE: u32 = 1 << 9;

/// Version query. Eight bytes, including the register.
pub const VERSION_PACKET: [u8; 8] = [REG_RGB, 0xF1, 0, 0, 0, 0, 0, 0];

const SPECIFIC_BRIGHT: u32 = FLAG_AUTOMATIC_SAVE | FLAG_BRIGHTNESS | FLAG_SPECIFIC;
const SPECIFIC_SPEED: u32 = SPECIFIC_BRIGHT | FLAG_SPEED;
const SPECIFIC_MOVE: u32 = SPECIFIC_SPEED | FLAG_DIRECTION;

/// One detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciCard {
    /// Detector name.
    pub name: &'static str,
    /// PCI device.
    pub device: u16,
    /// PCI subsystem device.
    pub subdevice: u16,
}

/// Controller version entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GpuConfig {
    /// Independently configurable hardware zones.
    pub zones: u8,
    /// External LED strip.
    pub external: bool,
}

/// UI mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// Wire mode.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// `MODE_COLORS_*`.
    pub color_mode: u32,
    /// Colors the mode stores.
    pub color_count: u8,
    /// Default speed. Unset modes stay 0.
    pub speed: u8,
    /// Default brightness. Unset modes stay 0.
    pub brightness: u8,
    /// Circuit byte written by `DeviceUpdateMode`.
    pub circuit: u8,
    /// Flash is omitted when the card has one zone.
    pub flash_only: bool,
}

/// Zone fields carried by one command.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ZoneConfig {
    /// Wire mode.
    pub mode: u8,
    /// First color.
    pub color1: Rgb8,
    /// Second color.
    pub color2: Rgb8,
    /// Speed low byte.
    pub speed: u8,
    /// Brightness low byte.
    pub brightness: u8,
    /// Wire direction.
    pub direction: u8,
    /// Circuit byte.
    pub circuit: u8,
    /// Duet preset, or 0 for every other mode.
    pub preset: u8,
}

/// Parsed second read from `GetMode`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParsedReply {
    /// Non-zero first byte.
    pub on: bool,
    /// Non-zero second byte. A set reset bit does not fail the match.
    pub reset: bool,
    /// Idle or active index.
    pub idle: u8,
    /// Zone index.
    pub zone: u8,
    /// Sync byte.
    pub sync: u8,
    /// Remaining zone fields.
    pub config: ZoneConfig,
}

/// Registered controller. The version text is the bytes before the first NUL.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Detection {
    /// Controller version.
    pub version: String,
    /// Zone map entry.
    pub config: GpuConfig,
}

/// Rejected before any block is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Color count does not match the mode.
    ColorCount,
    /// Flash was requested for a one-zone card.
    Mode,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ColorCount => "ZOTAC V2 GPU color count does not match the mode",
            Self::Mode => "ZOTAC V2 GPU flash mode requires more than one zone",
        })
    }
}

impl std::error::Error for PrepareError {}

/// Raw `I2C` block bus. A failed block does not stop the next block.
pub trait ZotacBus {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// `i2c_write_block`.
    ///
    /// # Errors
    /// Returns the bus error. Later blocks still run.
    fn write_block(&mut self, address: u8, data: &[u8]) -> Result<(), Self::Error>;
}

const fn row(
    name: &'static str,
    value: u8,
    flags: u32,
    color_mode: u32,
    color_count: u8,
    speed: u8,
    brightness: u8,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        color_count,
        speed,
        brightness,
        circuit: CIRCUIT_UNUSED,
        flash_only: false,
    }
}

const fn moving(name: &'static str, value: u8) -> ModeSpec {
    let mut spec = row(
        name,
        value,
        FLAG_AUTOMATIC_SAVE | FLAG_SPEED | FLAG_DIRECTION,
        COLOR_NONE,
        0,
        20,
        0,
    );
    spec.circuit = CIRCUIT_OFF;
    spec
}

const fn named_circuit(spec: ModeSpec, name: &'static str) -> ModeSpec {
    ModeSpec {
        name,
        circuit: CIRCUIT_ON,
        ..spec
    }
}

/// UI modes in registration order. Flash is skipped for a one-zone card.
pub const MODES: [ModeSpec; 16] = [
    row(
        "Static",
        MODE_STATIC,
        SPECIFIC_BRIGHT,
        COLOR_SPECIFIC,
        1,
        0,
        100,
    ),
    row(
        "Breath",
        MODE_BREATH,
        SPECIFIC_SPEED,
        COLOR_SPECIFIC,
        1,
        20,
        100,
    ),
    row(
        "Fade",
        MODE_FADE,
        FLAG_AUTOMATIC_SAVE | FLAG_SPEED,
        COLOR_NONE,
        0,
        20,
        0,
    ),
    row(
        "Wink",
        MODE_WINK,
        SPECIFIC_SPEED,
        COLOR_SPECIFIC,
        1,
        20,
        100,
    ),
    ModeSpec {
        name: "Flash",
        value: MODE_FLASH,
        flags: FLAG_AUTOMATIC_SAVE | FLAG_SPEED,
        color_mode: COLOR_NONE,
        color_count: 0,
        speed: 20,
        brightness: 0,
        circuit: CIRCUIT_UNUSED,
        flash_only: true,
    },
    row(
        "Random",
        MODE_RANDOM,
        SPECIFIC_SPEED,
        COLOR_SPECIFIC,
        1,
        20,
        100,
    ),
    row(
        "Slide",
        MODE_SLIDE,
        SPECIFIC_MOVE,
        COLOR_SPECIFIC,
        1,
        20,
        100,
    ),
    moving("Rainbow", MODE_RAINBOW),
    named_circuit(moving("Rainbow", MODE_RAINBOW), "Rainbow (circuit)"),
    {
        let mut spec = row(
            "Marquee",
            MODE_MARQUEE,
            SPECIFIC_MOVE,
            COLOR_SPECIFIC,
            1,
            20,
            100,
        );
        spec.circuit = CIRCUIT_OFF;
        spec
    },
    named_circuit(
        {
            let mut spec = row(
                "Marquee",
                MODE_MARQUEE,
                SPECIFIC_MOVE,
                COLOR_SPECIFIC,
                1,
                20,
                100,
            );
            spec.circuit = CIRCUIT_OFF;
            spec
        },
        "Marquee (circuit)",
    ),
    {
        let mut spec = row("Drip", MODE_DRIP, SPECIFIC_MOVE, COLOR_SPECIFIC, 1, 20, 100);
        spec.circuit = CIRCUIT_OFF;
        spec
    },
    named_circuit(
        {
            let mut spec = row("Drip", MODE_DRIP, SPECIFIC_MOVE, COLOR_SPECIFIC, 1, 20, 100);
            spec.circuit = CIRCUIT_OFF;
            spec
        },
        "Drip (circuit)",
    ),
    {
        let mut spec = row(
            "Duet",
            MODE_DUET,
            FLAG_AUTOMATIC_SAVE | FLAG_SPEED | FLAG_SPECIFIC | FLAG_DIRECTION,
            COLOR_SPECIFIC,
            2,
            20,
            0,
        );
        spec.circuit = CIRCUIT_OFF;
        spec
    },
    named_circuit(
        {
            let mut spec = row(
                "Duet",
                MODE_DUET,
                FLAG_AUTOMATIC_SAVE | FLAG_SPEED | FLAG_SPECIFIC | FLAG_DIRECTION,
                COLOR_SPECIFIC,
                2,
                20,
                0,
            );
            spec.circuit = CIRCUIT_OFF;
            spec
        },
        "Duet (circuit)",
    ),
    row(
        "Path",
        MODE_PATH,
        FLAG_AUTOMATIC_SAVE | FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_DIRECTION,
        COLOR_NONE,
        0,
        20,
        100,
    ),
];

/// Duet presets. A custom pair uses the preset count, which is 4.
pub const DUET_PRESETS: [(Rgb8, Rgb8); 4] = [
    (Rgb8::new(0x32, 0xCF, 0xA7), Rgb8::new(0x93, 0x34, 0xC2)),
    (Rgb8::new(0x00, 0xC9, 0x14), Rgb8::new(0x00, 0x20, 0xF5)),
    (Rgb8::new(0xD1, 0xFC, 0x00), Rgb8::new(0xF1, 0x0C, 0x00)),
    (Rgb8::new(0xFF, 0x68, 0x7C), Rgb8::new(0xD4, 0x00, 0x4D)),
];

/// Sixteen PCI rows. Address is [`ADDRESS`] for every row.
pub const CARDS: [PciCard; 17] = [
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3070 AMP Holo LHR",
        device: 0x2488,
        subdevice: 0x8617,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3070 Ti",
        device: 0x2207,
        subdevice: 0xC612,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3070 Ti Trinity OC/AMP Holo",
        device: 0x2482,
        subdevice: 0x1653,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3080 Trinity OC",
        device: 0x2206,
        subdevice: 0x1612,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3080 Trinity LHR",
        device: 0x2216,
        subdevice: 0x1612,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3080 AMP Holo",
        device: 0x2206,
        subdevice: 0x3612,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3080 AMP Holo LHR",
        device: 0x2216,
        subdevice: 0x3612,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3080 12GB Trinity OC LHR",
        device: 0x220A,
        subdevice: 0xB612,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3080 Ti AMP Holo",
        device: 0x2208,
        subdevice: 0x2612,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3090 AMP Extreme Holo",
        device: 0x2204,
        subdevice: 0x1619,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 3090 Trinity",
        device: 0x2204,
        subdevice: 0x1613,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 4070 Ti Trinity OC",
        device: 0x2782,
        subdevice: 0x1696,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 4080 AMP Extreme AIRO",
        device: 0x2704,
        subdevice: 0x1688,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 4080 AMP Extreme AIRO",
        device: 0x2704,
        subdevice: 0x2688,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 4090 Trinity OC",
        device: 0x2684,
        subdevice: 0x3675,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 4090 AMP Extreme AIRO",
        device: 0x2684,
        subdevice: 0x4675,
    },
    PciCard {
        name: "ZOTAC GAMING GeForce RTX 4070 Ti Trinity OC",
        device: 0x2782,
        subdevice: 0x5696,
    },
];

/// Match one PCI 4-tuple. The two 4080 rows differ by subsystem device.
#[must_use]
pub fn match_pci(
    vendor: u16,
    device: u16,
    subvendor: u16,
    subdevice: u16,
) -> Option<&'static PciCard> {
    if vendor != NVIDIA_VENDOR || subvendor != ZOTAC_SUBVENDOR {
        return None;
    }
    CARDS
        .iter()
        .find(|card| card.device == device && card.subdevice == subdevice)
}

/// Version text. Bytes after the first NUL are ignored. Address 0 skips the read.
#[must_use]
pub fn version_from_bytes(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    bytes[..end].iter().map(|byte| char::from(*byte)).collect()
}

/// Zone map. An unknown version is not registered.
#[must_use]
pub fn config_for(version: &str) -> Option<GpuConfig> {
    let (zones, external) = match version {
        "N653A-1013" | "N696E-1040" => (1, false),
        "N653E-1013" | "N612E-1011" | "N612A-1012" => (2, false),
        "N617E-1011" => (3, false),
        "N618E-1013" | "N618A-1015" => (4, true),
        "N675E-1019" | "N675E-1062" => (1, true),
        "N675A-1019" | "N675A-1062" => (5, true),
        _ => return None,
    };
    Some(GpuConfig { zones, external })
}

/// Identity read, then the version block when the address is non-zero.
///
/// A negative read ignores the version. Zero zones are not registered.
#[must_use]
pub fn detect(identity: i32, address: u8, version_bytes: &[u8]) -> Option<Detection> {
    if identity < 0 {
        return None;
    }
    let version = if address == 0 {
        String::new()
    } else {
        version_from_bytes(version_bytes)
    };
    let config = config_for(&version)?;
    if config.zones == 0 {
        return None;
    }
    Some(Detection { version, config })
}

/// Description stored on the RGB controller.
#[must_use]
pub fn description(version: &str) -> String {
    format!("ZOTAC 30/40 series RGB GPU Device ({version})")
}

/// Text appended to the controller version field.
#[must_use]
pub fn zone_summary(zones: u8, external: bool) -> String {
    let support = if external { "with" } else { "without" };
    format!("{zones} zones, {support} external LED strip support")
}

/// Synchronized zone index from `FindSynchronizedZoneNum`.
#[must_use]
pub fn synchronized_zone(zones: u8, external: bool, sync: u8) -> Option<u8> {
    let mut last = i32::from(zones) - 1;
    if external {
        last += 1;
    }
    let zone = match sync {
        SYNC_SYNCHRONIZED => last + 1,
        SYNC_WITH_EXTERNAL if external => last + 2,
        _ => return None,
    };
    u8::try_from(zone).ok()
}

/// UI mode for this zone count. `shine` and `dance` are absent.
///
/// `rainbow-circuit` matches `Rainbow (circuit)`.
#[must_use]
pub fn mode_from_name(zones: u8, name: &str) -> Option<&'static ModeSpec> {
    MODES.iter().find(|mode| {
        let hyphenated = mode
            .name
            .to_ascii_lowercase()
            .replace(" (circuit)", "-circuit");
        (name.eq_ignore_ascii_case(mode.name) || name.eq_ignore_ascii_case(&hyphenated))
            && (zones > 1 || !mode.flash_only)
    })
}

/// Right is wire `1`. Every other UI direction is left.
#[must_use]
pub const fn wire_direction(ui_direction: u32) -> u8 {
    if ui_direction == DIRECTION_RIGHT {
        1
    } else {
        0
    }
}

/// Duet preset. The last matching pair wins. Anything else is 4.
#[must_use]
pub fn duet_preset(color1: Rgb8, color2: Rgb8) -> u8 {
    let mut preset = u8::try_from(DUET_PRESETS.len()).unwrap_or(4);
    for (index, (first, second)) in DUET_PRESETS.iter().enumerate() {
        if *first == color1 && *second == color2 {
            preset = u8::try_from(index).unwrap_or(preset);
        }
    }
    preset
}

fn packet(
    on: bool,
    reset: bool,
    zone: u8,
    idle: u8,
    sync: u8,
    config: &ZoneConfig,
) -> [u8; PACKET_LEN] {
    [
        REG_RGB,
        u8::from(on),
        u8::from(reset),
        0,
        0,
        idle,
        zone,
        config.mode,
        config.color1.r,
        config.color1.g,
        config.color1.b,
        config.speed,
        config.brightness,
        config.direction,
        0,
        sync,
        config.circuit,
        config.color2.r,
        config.color2.g,
        config.color2.b,
        config.preset,
    ]
}

/// `TurnOnOff(true)`.
#[must_use]
pub fn turn_on_packet() -> [u8; PACKET_LEN] {
    packet(true, false, 0, 0, 0, &ZoneConfig::default())
}

/// `ResetToDefaults`. The RGB controller does not call this.
#[must_use]
pub fn reset_packet() -> [u8; PACKET_LEN] {
    packet(true, true, 0, 0, 0, &ZoneConfig::default())
}

/// `GetMode` query write. The following read is discarded. The parse uses a second read.
#[must_use]
pub fn get_mode_query(idle: u8, zone: u8) -> [u8; 8] {
    [REG_RGB, 0xF0, 0, 0, 0, idle, zone, 0]
}

/// Parse the second `GetMode` read. Missing bytes stay 0, matching the cleared buffer.
#[must_use]
pub fn parse_reply(bytes: &[u8]) -> ParsedReply {
    let byte = |index: usize| bytes.get(index).copied().unwrap_or(0);
    ParsedReply {
        on: byte(0) != 0,
        reset: byte(1) != 0,
        idle: byte(4),
        zone: byte(5),
        sync: byte(14),
        config: ZoneConfig {
            mode: byte(6),
            color1: Rgb8::new(byte(7), byte(8), byte(9)),
            speed: byte(10),
            brightness: byte(11),
            direction: byte(12),
            circuit: byte(15),
            color2: Rgb8::new(byte(16), byte(17), byte(18)),
            preset: byte(19),
        },
    }
}

/// Zone and idle must match the query. A non-zero reset byte still matches.
#[must_use]
pub fn reply_matches(reply: &ParsedReply, zone: u8, idle: u8) -> bool {
    reply.zone == zone && reply.idle == idle
}

/// `DeviceUpdateMode`: turn on, then the same config for idle and active.
///
/// The circuit byte comes from the mode. Color-none modes send black. Duet looks
/// up the preset. A short color list builds nothing.
///
/// # Errors
/// Returns [`PrepareError::ColorCount`] or [`PrepareError::Mode`] before any block is built.
pub fn update_mode(
    zones: u8,
    external: bool,
    spec: &ModeSpec,
    brightness: u8,
    speed: u8,
    ui_direction: u32,
    colors: &[Rgb8],
) -> Result<[[u8; PACKET_LEN]; 3], PrepareError> {
    if spec.flash_only && zones <= 1 {
        return Err(PrepareError::Mode);
    }
    if colors.len() != usize::from(spec.color_count) {
        return Err(PrepareError::ColorCount);
    }
    let primary = colors.first().copied().unwrap_or(Rgb8::BLACK);
    let secondary = colors.get(1).copied().unwrap_or(Rgb8::BLACK);
    let preset = if spec.value == MODE_DUET {
        duet_preset(primary, secondary)
    } else {
        0
    };
    let circuit = if spec.circuit == CIRCUIT_UNUSED {
        0
    } else {
        spec.circuit
    };
    let config = ZoneConfig {
        mode: spec.value,
        color1: primary,
        color2: secondary,
        speed,
        brightness,
        direction: wire_direction(ui_direction),
        circuit,
        preset,
    };
    let zone = synchronized_zone(zones, external, SYNC_SYNCHRONIZED).unwrap_or(0);
    Ok([
        turn_on_packet(),
        packet(true, false, zone, CONFIG_IDLE, SYNC_SYNCHRONIZED, &config),
        packet(true, false, zone, CONFIG_ACTIVE, SYNC_SYNCHRONIZED, &config),
    ])
}

/// Attempt every block. The count includes blocks whose transfer failed.
pub fn apply_blocks<B: ZotacBus>(bus: &mut B, address: u8, blocks: &[[u8; PACKET_LEN]]) -> usize {
    let mut attempts = 0usize;
    for block in blocks {
        attempts += 1;
        let _ = bus.write_block(address, block);
    }
    attempts
}

#[cfg(test)]
mod tests {
    use super::{
        ADDRESS, CARDS, CIRCUIT_OFF, CIRCUIT_ON, COLOR_NONE, COLOR_SPECIFIC, CONFIG_ACTIVE,
        CONFIG_IDLE, DUET_PRESETS, FLAG_AUTOMATIC_SAVE, FLAG_BRIGHTNESS, FLAG_SPECIFIC, LED_NAME,
        MODE_DANCE, MODE_DUET, MODE_FADE, MODE_FLASH, MODE_RAINBOW, MODE_SHINE, MODE_STATIC,
        NVIDIA_VENDOR, PACKET_LEN, REG_RGB, SYNC_SYNCHRONIZED, SYNC_WITH_EXTERNAL, VENDOR,
        VERSION_PACKET, ZONE_NAME, ZOTAC_SUBVENDOR, ZoneConfig, apply_blocks, config_for,
        description, detect, duet_preset, get_mode_query, match_pci, mode_from_name, parse_reply,
        reply_matches, reset_packet, synchronized_zone, turn_on_packet, update_mode,
        version_from_bytes, zone_summary,
    };
    use openrustygb_domain::Rgb8;

    fn version_bytes() -> Vec<u8> {
        let mut bytes = b"N612E-1011".to_vec();
        bytes.push(0);
        bytes.extend_from_slice(&[0xFF, 0xFF]);
        bytes
    }

    #[test]
    fn pci_rows_and_version_map_choose_the_sync_zone() {
        assert_eq!(CARDS.len(), 17);
        assert_eq!(CARDS[0].device, 0x2488);
        assert_eq!(CARDS[0].subdevice, 0x8617);
        assert_eq!(CARDS[15].device, 0x2684);
        assert_eq!(CARDS[15].subdevice, 0x4675);
        assert_eq!(CARDS[12].name, CARDS[13].name);
        assert_ne!(CARDS[12].subdevice, CARDS[13].subdevice);
        for (left, card) in CARDS.iter().enumerate() {
            for other in CARDS.iter().skip(left + 1) {
                assert_ne!(
                    (card.device, card.subdevice),
                    (other.device, other.subdevice)
                );
            }
        }
        let card = match_pci(NVIDIA_VENDOR, 0x2704, ZOTAC_SUBVENDOR, 0x2688).unwrap();
        assert_eq!(card.subdevice, 0x2688);
        assert!(match_pci(0, 0x2704, ZOTAC_SUBVENDOR, 0x2688).is_none());
        assert!(match_pci(NVIDIA_VENDOR, 0x2704, ZOTAC_SUBVENDOR, 0x0001).is_none());
        assert!(detect(-1, ADDRESS, &version_bytes()).is_none());
        assert!(detect(0, 0, &version_bytes()).is_none());
        assert!(detect(1, ADDRESS, b"N612E-1011 ").is_none());
        let found = detect(0, ADDRESS, &version_bytes()).unwrap();
        assert_eq!(found.version, "N612E-1011");
        assert_eq!(found.config.zones, 2);
        assert!(!found.config.external);
        assert_eq!(config_for("N675A-1019").unwrap().zones, 5);
        assert!(config_for("N675A-1019").unwrap().external);
        assert!(config_for("n612e-1011").is_none());
        assert_eq!(synchronized_zone(2, false, SYNC_SYNCHRONIZED), Some(2));
        assert_eq!(synchronized_zone(1, false, SYNC_SYNCHRONIZED), Some(1));
        assert_eq!(synchronized_zone(1, true, SYNC_SYNCHRONIZED), Some(2));
        assert_eq!(synchronized_zone(5, true, SYNC_SYNCHRONIZED), Some(6));
        assert_eq!(synchronized_zone(5, true, SYNC_WITH_EXTERNAL), Some(7));
        assert_eq!(synchronized_zone(4, true, SYNC_SYNCHRONIZED), Some(5));
        assert_eq!(synchronized_zone(0, false, SYNC_SYNCHRONIZED), Some(0));
        assert!(synchronized_zone(1, false, SYNC_WITH_EXTERNAL).is_none());
        assert!(mode_from_name(1, "flash").is_none());
        assert_eq!(mode_from_name(2, "flash").unwrap().value, MODE_FLASH);
        assert!(mode_from_name(5, "shine").is_none());
        assert!(mode_from_name(5, "dance").is_none());
        assert_eq!(MODE_SHINE, 0x05);
        assert_eq!(MODE_DANCE, 0x0B);
        let rainbow = mode_from_name(1, "rainbow-circuit").unwrap();
        assert_eq!(rainbow.name, "Rainbow (circuit)");
        assert_eq!(rainbow.circuit, CIRCUIT_ON);
        assert_eq!(rainbow.value, MODE_RAINBOW);
        assert_eq!(mode_from_name(1, "rainbow").unwrap().circuit, CIRCUIT_OFF);
        assert_eq!(mode_from_name(1, "fade").unwrap().color_mode, COLOR_NONE);
        assert_eq!(mode_from_name(1, "static").unwrap().brightness, 100);
        assert_eq!(mode_from_name(1, "static").unwrap().speed, 0);
        assert_eq!(
            mode_from_name(1, "duet").unwrap().flags & FLAG_BRIGHTNESS,
            0
        );
        assert_eq!(mode_from_name(1, "duet").unwrap().color_count, 2);
        assert_ne!(
            mode_from_name(1, "static").unwrap().flags & FLAG_AUTOMATIC_SAVE,
            0
        );
        assert_eq!(
            description("N612E-1011"),
            "ZOTAC 30/40 series RGB GPU Device (N612E-1011)"
        );
        assert_eq!(
            zone_summary(2, false),
            "2 zones, without external LED strip support"
        );
        assert_eq!(
            zone_summary(5, true),
            "5 zones, with external LED strip support"
        );
        assert_eq!(
            (VENDOR, ZONE_NAME, LED_NAME),
            ("ZOTAC", "GPU Zone", "GPU LED")
        );
        assert_eq!(version_from_bytes(&[0x4E, 0x36, 0x31, 0x32, 0]), "N612");
    }

    #[test]
    fn three_blocks_keep_turn_on_idle_and_active() {
        let on = turn_on_packet();
        assert_eq!(on.len(), PACKET_LEN);
        assert_eq!(on[0], REG_RGB);
        assert_eq!(on[1], 0x01);
        assert!(on[2..].iter().all(|byte| *byte == 0));
        let reset = reset_packet();
        assert_eq!(reset[1], 0x01);
        assert_eq!(reset[2], 0x01);
        assert_eq!(VERSION_PACKET, [REG_RGB, 0xF1, 0, 0, 0, 0, 0, 0]);
        assert_eq!(
            get_mode_query(CONFIG_IDLE, 6),
            [REG_RGB, 0xF0, 0, 0, 0, 0, 6, 0]
        );

        let static_mode = mode_from_name(2, "static").unwrap();
        let blocks =
            update_mode(2, false, static_mode, 100, 0, 1, &[Rgb8::new(0, 0, 0xFF)]).unwrap();
        assert_eq!(blocks[0], on);
        assert_eq!(blocks[1][5], CONFIG_IDLE);
        assert_eq!(blocks[2][5], CONFIG_ACTIVE);
        assert_eq!(blocks[1][6], 2);
        assert_eq!(blocks[1][7], MODE_STATIC);
        assert_eq!(&blocks[1][8..11], &[0, 0, 0xFF]);
        assert_eq!(blocks[1][12], 100);
        assert_eq!(blocks[1][13], 1);
        assert_eq!(blocks[1][15], SYNC_SYNCHRONIZED);
        assert_eq!(blocks[1][16], 0);
        assert_eq!(blocks[2][13], 1);
        let turned = update_mode(2, false, static_mode, 100, 0, 2, &[Rgb8::new(0, 0, 1)]).unwrap();
        assert_eq!(turned[1][13], 0);

        let duet = mode_from_name(2, "duet").unwrap();
        let preset = update_mode(
            5,
            true,
            duet,
            0,
            20,
            0,
            &[DUET_PRESETS[1].0, DUET_PRESETS[1].1],
        )
        .unwrap();
        assert_eq!(preset[1][6], 6);
        assert_eq!(preset[1][7], MODE_DUET);
        assert_eq!(preset[1][20], 1);
        assert_eq!(preset[1][16], CIRCUIT_OFF);
        let custom = update_mode(
            5,
            true,
            duet,
            0,
            20,
            0,
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        )
        .unwrap();
        assert_eq!(custom[1][20], 4);
        assert_eq!(duet_preset(DUET_PRESETS[0].0, DUET_PRESETS[0].1), 0);
        let circuit = mode_from_name(5, "duet-circuit").unwrap();
        let circuit_blocks = update_mode(
            5,
            true,
            circuit,
            0,
            20,
            0,
            &[Rgb8::new(1, 2, 3), Rgb8::new(4, 5, 6)],
        )
        .unwrap();
        assert_eq!(circuit_blocks[1][16], CIRCUIT_ON);

        let fade = mode_from_name(1, "fade").unwrap();
        let faded = update_mode(1, false, fade, 0, 20, 0, &[]).unwrap();
        assert_eq!(faded[1][6], 1);
        assert_eq!(faded[1][7], MODE_FADE);
        assert_eq!(&faded[1][8..11], &[0, 0, 0]);
        assert!(update_mode(2, false, static_mode, 100, 0, 0, &[]).is_err());
        assert!(update_mode(1, false, mode_from_name(2, "flash").unwrap(), 0, 20, 0, &[]).is_err());

        let mut reply = [0u8; 20];
        reply[0] = 1;
        reply[1] = 1;
        reply[4] = CONFIG_IDLE;
        reply[5] = 6;
        reply[6] = MODE_STATIC;
        reply[9] = 0xFF;
        reply[14] = SYNC_SYNCHRONIZED;
        let parsed = parse_reply(&reply);
        assert!(parsed.on);
        assert!(parsed.reset);
        assert!(reply_matches(&parsed, 6, CONFIG_IDLE));
        assert!(!reply_matches(&parsed, 1, CONFIG_IDLE));
        assert_eq!(parsed.config.color1, Rgb8::new(0, 0, 0xFF));
        assert_eq!(parse_reply(&reply[..10]).config.preset, 0);
        let _unused = ZoneConfig::default();
        assert_eq!(
            mode_from_name(1, "static").unwrap().flags & FLAG_SPECIFIC,
            FLAG_SPECIFIC
        );
        assert_eq!(
            mode_from_name(1, "static").unwrap().color_mode,
            COLOR_SPECIFIC
        );
    }

    #[test]
    fn failed_block_still_attempts_the_later_blocks() {
        let blocks = update_mode(
            2,
            false,
            mode_from_name(2, "static").unwrap(),
            100,
            0,
            0,
            &[Rgb8::new(0, 0, 1)],
        )
        .unwrap();
        let mut bus = Bus {
            fail: true,
            writes: 0,
        };
        assert_eq!(apply_blocks(&mut bus, ADDRESS, &blocks), 3);
        assert_eq!(bus.writes, 3);
    }

    struct Bus {
        fail: bool,
        writes: usize,
    }

    impl super::ZotacBus for Bus {
        type Error = &'static str;

        fn write_block(&mut self, address: u8, data: &[u8]) -> Result<(), Self::Error> {
            assert_eq!(address, ADDRESS);
            assert_eq!(data.len(), PACKET_LEN);
            assert_eq!(data[0], REG_RGB);
            self.writes += 1;
            if self.fail { Err("nack") } else { Ok(()) }
        }
    }
}
