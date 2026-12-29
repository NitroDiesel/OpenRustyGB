//! ZOTAC Blackwell GPU lighting (native `ZotacBlackwellGPUController`).
//!
//! Detection reads register `0x10`. A lighting update writes `0x20` through
//! `0x2F` and then commits `0x17`. Native waits 3 ms between bytes and 10 ms
//! after the commit. This crate does not sleep and does not open `SMBus`.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// `SMBus` address on every detector row.
pub const ADDRESS: u8 = 0x4B;
/// Identity register. Any successful byte, including `0x00` and `0xFF`, passes.
pub const IDENTITY_REGISTER: u8 = 0x10;
/// Version block register. The read is 32 bytes.
pub const VERSION_REGISTER: u8 = 0xF0;
/// `I2C` block maximum used for the version string.
pub const VERSION_LEN: u8 = 32;
/// Commit register.
pub const COMMIT_REGISTER: u8 = 0x17;
/// First staged register. Sixteen registers follow through `0x2F`.
pub const STAGE_REGISTER: u8 = 0x20;
/// Native gap between staged bytes, in microseconds. The crate does not sleep.
pub const DELAY_US: u64 = 3_000;
/// Native gap after commit, in microseconds. The crate does not sleep.
pub const COMMIT_DELAY_US: u64 = 10_000;
/// Product vendor string.
pub const VENDOR: &str = "ZOTAC";
/// Fallback version and the version used when the block is not printable.
pub const VERSION_UNKNOWN: &str = "Unknown";
/// Constructor leaves `active_mode` at the first mode.
pub const ACTIVE_MODE: usize = 0;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_HAS_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_DIRECTION_LR`.
pub const FLAG_HAS_DIRECTION_LR: u32 = 1 << 1;
/// `OpenRGB` `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_HAS_BRIGHTNESS: u32 = 1 << 4;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_AUTOMATIC_SAVE`.
pub const FLAG_AUTOMATIC_SAVE: u32 = 1 << 9;

/// Wire direction for every UI direction except right.
pub const DIR_LEFT: u8 = 0x00;
/// Wire direction for UI right.
pub const DIR_RIGHT: u8 = 0x01;

/// Static.
pub const MODE_STATIC: u8 = 0x01;
/// Breathe.
pub const MODE_BREATHE: u8 = 0x02;
/// Fade.
pub const MODE_FADE: u8 = 0x03;
/// Wink.
pub const MODE_WINK: u8 = 0x04;
/// Glide.
pub const MODE_GLIDE: u8 = 0x08;
/// Prism.
pub const MODE_PRISM: u8 = 0x09;
/// Bokeh.
pub const MODE_BOKEH: u8 = 0x0A;
/// Beacon.
pub const MODE_BEACON: u8 = 0x0B;
/// Tandem.
pub const MODE_TANDEM: u8 = 0x18;
/// Tidal.
pub const MODE_TIDAL: u8 = 0x19;
/// Astra.
pub const MODE_ASTRA: u8 = 0x20;
/// Cosmic.
pub const MODE_COSMIC: u8 = 0x21;
/// Volta.
pub const MODE_VOLTA: u8 = 0x22;

const COLOR_PER_LED: u8 = 1;
const COLOR_NONE: u8 = 0;
const COLOR_MODE: u8 = 2;

/// One PCI detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    /// Product name.
    pub name: &'static str,
    /// PCI vendor.
    pub vendor: u16,
    /// PCI device.
    pub device: u16,
    /// PCI subsystem vendor.
    pub subsystem_vendor: u16,
    /// PCI subsystem device.
    pub subsystem_device: u16,
    /// `SMBus` address.
    pub address: u8,
}

/// One staged or commit byte.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteWrite {
    /// Register.
    pub register: u8,
    /// Data byte.
    pub value: u8,
}

/// UI mode metadata. Unset fields stay at the native constructor zero.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// Wire mode.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// Brightness minimum.
    pub brightness_min: u8,
    /// Brightness default.
    pub brightness: u8,
    /// Brightness maximum stored on the mode. The wire byte is not clamped to it.
    pub brightness_max: u8,
    /// Speed minimum.
    pub speed_min: u8,
    /// Speed default.
    pub speed: u8,
    /// Speed maximum stored on the mode. The wire byte is not clamped to it.
    pub speed_max: u8,
    /// `MODE_COLORS_*` value.
    pub color_mode: u8,
}

/// Rejected before any write is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Zone index is outside this card's zone list.
    ZoneOutOfRange,
    /// A per-LED update indexed a missing zone color.
    MissingZoneColor,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ZoneOutOfRange => "ZOTAC Blackwell zone is outside this card",
            Self::MissingZoneColor => "ZOTAC Blackwell per-LED update needs that zone color",
        })
    }
}

impl std::error::Error for PrepareError {}

/// Shipped detector rows, in native registration order.
pub static DETECTORS: &[Detector] = &[
    Detector {
        name: "ZOTAC GAMING GeForce RTX 5080 AMP Extreme INFINITY",
        vendor: 0x10DE,
        device: 0x2C02,
        subsystem_vendor: 0x19DA,
        subsystem_device: 0x1762,
        address: ADDRESS,
    },
    Detector {
        name: "ZOTAC GAMING GeForce RTX 5090 SOLID OC",
        vendor: 0x10DE,
        device: 0x2B85,
        subsystem_vendor: 0x19DA,
        subsystem_device: 0x1761,
        address: ADDRESS,
    },
    Detector {
        name: "ZOTAC GAMING GeForce RTX 5090 D SOLID OC",
        vendor: 0x10DE,
        device: 0x2B87,
        subsystem_vendor: 0x19DA,
        subsystem_device: 0x2761,
        address: 0x4B,
    },
];

const RTX5080_ZONES: &[&str] = &["Logo", "Side Bar", "Infinity Mirror"];
const RTX5090_ZONES: &[&str] = &["ZOTAC Gaming", "Logo"];
const FALLBACK_ZONES: &[&str] = &["Zone 0", "Zone 1", "Zone 2"];

const PER_LED: u32 =
    FLAG_AUTOMATIC_SAVE | FLAG_HAS_BRIGHTNESS | FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR;
const PER_LED_DIR: u32 = PER_LED | FLAG_HAS_DIRECTION_LR;

/// UI modes in registration order.
pub const MODES: [ModeSpec; 13] = [
    mode(
        "Static",
        MODE_STATIC,
        FLAG_AUTOMATIC_SAVE | FLAG_HAS_BRIGHTNESS | FLAG_HAS_PER_LED_COLOR,
        100,
        0,
        0,
        COLOR_PER_LED,
    ),
    mode("Breathe", MODE_BREATHE, PER_LED, 100, 0, 100, COLOR_PER_LED),
    mode(
        "Fade",
        MODE_FADE,
        FLAG_AUTOMATIC_SAVE | FLAG_HAS_SPEED,
        0,
        0,
        100,
        COLOR_NONE,
    ),
    mode("Wink", MODE_WINK, PER_LED, 100, 0, 100, COLOR_PER_LED),
    mode("Glide", MODE_GLIDE, PER_LED_DIR, 100, 0, 100, COLOR_PER_LED),
    mode(
        "Prism",
        MODE_PRISM,
        FLAG_AUTOMATIC_SAVE | FLAG_HAS_SPEED | FLAG_HAS_DIRECTION_LR,
        0,
        0,
        100,
        COLOR_NONE,
    ),
    mode("Bokeh", MODE_BOKEH, PER_LED, 100, 0, 100, COLOR_PER_LED),
    mode("Beacon", MODE_BEACON, PER_LED, 100, 0, 100, COLOR_PER_LED),
    mode("Tandem", MODE_TANDEM, PER_LED, 100, 0, 100, COLOR_PER_LED),
    mode("Tidal", MODE_TIDAL, PER_LED_DIR, 100, 0, 100, COLOR_PER_LED),
    mode("Astra", MODE_ASTRA, PER_LED, 100, 0, 100, COLOR_PER_LED),
    mode("Cosmic", MODE_COSMIC, PER_LED, 100, 0, 100, COLOR_PER_LED),
    mode("Volta", MODE_VOLTA, PER_LED, 100, 0, 100, COLOR_PER_LED),
];

const fn mode(
    name: &'static str,
    value: u8,
    flags: u32,
    brightness: u8,
    speed_min: u8,
    speed_max: u8,
    color_mode: u8,
) -> ModeSpec {
    let speed = if speed_max == 0 { 0 } else { 20 };
    ModeSpec {
        name,
        value,
        flags,
        brightness_min: 0,
        brightness,
        brightness_max: brightness,
        speed_min,
        speed,
        speed_max,
        color_mode,
    }
}

/// Byte-data bus. The version read is a block read of at most 32 bytes.
pub trait BlackwellBus {
    /// Transport error. Failed writes are ignored and later writes still run.
    type Error: Send + Sync + 'static;

    /// Write one register.
    ///
    /// # Errors
    /// Returns the bus error. Packet apply keeps going.
    fn write_byte_data(&mut self, address: u8, register: u8, value: u8) -> Result<(), Self::Error>;

    /// Read one register.
    ///
    /// # Errors
    /// Returns the bus error. A failed identity read does not read the version.
    fn read_byte_data(&mut self, address: u8, register: u8) -> Result<u8, Self::Error>;

    /// Read an `I2C` block.
    ///
    /// # Errors
    /// Returns the bus error. The version then stays `Unknown`.
    fn read_block(&mut self, address: u8, register: u8, length: u8)
    -> Result<Vec<u8>, Self::Error>;
}

/// First detector row for this PCI 4-tuple.
#[must_use]
pub fn match_detector(
    vendor: u16,
    device: u16,
    subsystem_vendor: u16,
    subsystem_device: u16,
) -> Option<&'static Detector> {
    DETECTORS.iter().find(|row| {
        row.vendor == vendor
            && row.device == device
            && row.subsystem_vendor == subsystem_vendor
            && row.subsystem_device == subsystem_device
    })
}

/// Zone names for a PCI device. An unknown pair uses the three generic zones.
#[must_use]
pub fn zone_names(device: u16, subdevice: u16) -> &'static [&'static str] {
    if device == 0x2C02 && subdevice == 0x1762 {
        RTX5080_ZONES
    } else if device == 0x2B85 && subdevice == 0x1761 {
        RTX5090_ZONES
    } else {
        FALLBACK_ZONES
    }
}

/// LED label. Native appends ` LED` to the zone name.
#[must_use]
pub fn led_name(zone: &str) -> String {
    format!("{zone} LED")
}

/// Description includes the firmware version string.
#[must_use]
pub fn description(version: &str) -> String {
    format!("ZOTAC RTX 50 series RGB GPU Device ({version})")
}

/// CLI mode name.
#[must_use]
pub fn mode_from_name(name: &str) -> Option<u8> {
    MODES
        .iter()
        .find(|mode| mode.name.eq_ignore_ascii_case(name))
        .map(|mode| mode.value)
}

/// `true` only for UI right. Every other direction value stays left on the wire.
#[must_use]
pub const fn direction_byte(ui_direction: u32) -> u8 {
    if ui_direction == 1 {
        DIR_RIGHT
    } else {
        DIR_LEFT
    }
}

/// Trim the version block the way the native constructor does.
#[must_use]
pub fn parse_version(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return VERSION_UNKNOWN.to_string();
    }
    let mut length = 0;
    while length < bytes.len() && bytes[length] != 0x00 {
        length += 1;
    }
    while length > 0 && (bytes[length - 1] == 0xFF || bytes[length - 1] == b' ') {
        length -= 1;
    }
    let mut index = 0;
    while index < length {
        if bytes[index] < 0x20 || bytes[index] > 0x7E {
            return VERSION_UNKNOWN.to_string();
        }
        index += 1;
    }
    if length == 0 {
        VERSION_UNKNOWN.to_string()
    } else {
        String::from_utf8_lossy(&bytes[..length]).into_owned()
    }
}

/// Identity read. `Ok` with any byte passes. `Err` does not read the version.
pub fn identity_present<B: BlackwellBus>(bus: &mut B, address: u8) -> bool {
    bus.read_byte_data(address, IDENTITY_REGISTER).is_ok()
}

/// Constructor path. A failed identity read does not issue the version block.
#[must_use]
pub fn controller_version<B: BlackwellBus>(bus: &mut B, address: u8) -> Option<String> {
    if !identity_present(bus, address) {
        return None;
    }
    let bytes = bus
        .read_block(address, VERSION_REGISTER, VERSION_LEN)
        .unwrap_or_default();
    Some(parse_version(&bytes))
}

/// Sixteen staged bytes plus the commit byte.
#[must_use]
pub fn staged_update(
    zone: u8,
    mode: u8,
    primary: Rgb8,
    secondary: Rgb8,
    brightness: u8,
    speed: u8,
    direction: u8,
) -> Vec<ByteWrite> {
    let mut writes = Vec::with_capacity(17);
    let payload = [
        0x00,
        zone,
        mode,
        primary.r,
        primary.g,
        primary.b,
        secondary.r,
        secondary.g,
        secondary.b,
        brightness,
        speed,
        direction,
        0x00,
        0x00,
        0x00,
        0x00,
    ];
    let mut register = STAGE_REGISTER;
    for value in payload {
        writes.push(ByteWrite { register, value });
        register = register.wrapping_add(1);
    }
    writes.push(ByteWrite {
        register: COMMIT_REGISTER,
        value: 0x01,
    });
    writes
}

/// Brightness, speed, and UI direction passed through to one update.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Apply {
    /// Brightness byte. Not clamped to 100.
    pub brightness: u8,
    /// Speed byte. Not clamped to 100.
    pub speed: u8,
    /// `OpenRGB` direction. Only right (`1`) becomes wire `0x01`.
    pub ui_direction: u32,
}

/// `DeviceUpdateZoneLEDs` for one zone, including the commit.
///
/// # Errors
/// The zone must belong to the card. A per-LED mode also needs `colors[zone]`.
pub fn update_zone(
    zone: usize,
    zone_count: usize,
    mode: u8,
    colors: &[Rgb8],
    mode_colors: &[Rgb8],
    apply: Apply,
) -> Result<Vec<ByteWrite>, PrepareError> {
    if zone >= zone_count {
        return Err(PrepareError::ZoneOutOfRange);
    }
    let zone_byte = u8::try_from(zone).map_err(|_| PrepareError::ZoneOutOfRange)?;
    let (primary, secondary) = select_colors(color_kind(mode), zone, colors, mode_colors)?;
    Ok(staged_update(
        zone_byte,
        mode,
        primary,
        secondary,
        apply.brightness,
        apply.speed,
        direction_byte(apply.ui_direction),
    ))
}

/// `DeviceUpdateMode`. One staged update and commit per zone.
///
/// # Errors
/// A per-LED mode needs one color per zone before any zone is built.
pub fn update_all(
    zone_count: usize,
    mode: u8,
    colors: &[Rgb8],
    mode_colors: &[Rgb8],
    apply: Apply,
) -> Result<Vec<ByteWrite>, PrepareError> {
    if color_kind(mode) == COLOR_PER_LED && colors.len() != zone_count {
        return Err(PrepareError::MissingZoneColor);
    }
    let mut writes = Vec::new();
    for zone in 0..zone_count {
        writes.extend(update_zone(
            zone,
            zone_count,
            mode,
            colors,
            mode_colors,
            apply,
        )?);
    }
    Ok(writes)
}

/// Apply every write. A failed write does not stop the commit.
pub fn apply_writes<B: BlackwellBus>(bus: &mut B, address: u8, writes: &[ByteWrite]) -> usize {
    let mut attempts = 0;
    for write in writes {
        let _ = bus.write_byte_data(address, write.register, write.value);
        attempts += 1;
    }
    attempts
}

fn color_kind(mode: u8) -> u8 {
    MODES
        .iter()
        .find(|spec| spec.value == mode)
        .map_or(COLOR_NONE, |spec| spec.color_mode)
}

/// Color pair for a `MODE_COLORS_*` value.
///
/// # Errors
/// Per-LED mode needs `colors[zone]`.
pub fn select_colors(
    kind: u8,
    zone: usize,
    colors: &[Rgb8],
    mode_colors: &[Rgb8],
) -> Result<(Rgb8, Rgb8), PrepareError> {
    match kind {
        COLOR_PER_LED => {
            let Some(primary) = colors.get(zone).copied() else {
                return Err(PrepareError::MissingZoneColor);
            };
            Ok((primary, Rgb8::BLACK))
        }
        COLOR_MODE => Ok((
            mode_colors.first().copied().unwrap_or(Rgb8::BLACK),
            mode_colors.get(1).copied().unwrap_or(Rgb8::BLACK),
        )),
        _ => Ok((Rgb8::BLACK, Rgb8::BLACK)),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ACTIVE_MODE, ADDRESS, Apply, BlackwellBus, COLOR_MODE, COLOR_NONE, COLOR_PER_LED,
        COMMIT_DELAY_US, DELAY_US, DETECTORS, DIR_LEFT, DIR_RIGHT, FALLBACK_ZONES,
        FLAG_HAS_BRIGHTNESS, FLAG_HAS_SPEED, IDENTITY_REGISTER, MODE_FADE, MODE_GLIDE, MODE_PRISM,
        MODE_STATIC, MODES, VENDOR, VERSION_REGISTER, VERSION_UNKNOWN, apply_writes, color_kind,
        controller_version, description, direction_byte, led_name, match_detector, mode_from_name,
        parse_version, select_colors, update_all, update_zone, zone_names,
    };

    use openrustygb_domain::Rgb8;

    fn color(red: u8, green: u8, blue: u8) -> Rgb8 {
        Rgb8::new(red, green, blue)
    }

    fn at(write: super::ByteWrite, register: u8, value: u8) {
        assert_eq!((write.register, write.value), (register, value));
    }

    #[test]
    fn detectors_zones_modes_and_version_follow_native() {
        assert_eq!(DETECTORS.len(), 3);
        assert_eq!(DETECTORS[0].device, 0x2C02);
        assert_eq!(DETECTORS[0].subsystem_device, 0x1762);
        assert_eq!(DETECTORS[1].device, 0x2B85);
        assert_eq!(DETECTORS[1].subsystem_device, 0x1761);
        assert!(DETECTORS.iter().all(|row| row.vendor == 0x10DE
            && row.subsystem_vendor == 0x19DA
            && row.address == ADDRESS));
        assert_eq!(
            match_detector(0x10DE, 0x2C02, 0x19DA, 0x1762).map(|row| row.name),
            Some(DETECTORS[0].name)
        );
        assert_eq!(match_detector(0x10DE, 0x2C02, 0x19DA, 0x1761), None);
        assert_eq!(
            zone_names(0x2C02, 0x1762),
            ["Logo", "Side Bar", "Infinity Mirror"]
        );
        assert_eq!(zone_names(0x2B85, 0x1761), ["ZOTAC Gaming", "Logo"]);
        assert_eq!(zone_names(0x2C02, 0x0000), FALLBACK_ZONES);
        assert_eq!(led_name("Logo"), "Logo LED");
        assert_eq!(
            description("N762E"),
            "ZOTAC RTX 50 series RGB GPU Device (N762E)"
        );
        assert_eq!(VENDOR, "ZOTAC");
        assert_eq!(ACTIVE_MODE, 0);
        assert_eq!(MODES.len(), 13);
        assert_eq!(MODES[0].flags & FLAG_HAS_SPEED, 0);
        assert_eq!(MODES[0].speed, 0);
        assert_eq!(MODES[0].brightness, 100);
        assert_eq!(MODES[2].flags & FLAG_HAS_BRIGHTNESS, 0);
        assert_eq!(MODES[2].brightness, 0);
        assert_eq!(MODES[2].speed, 20);
        assert_eq!(MODES[4].speed, 20);
        assert_eq!(mode_from_name("prism"), Some(MODE_PRISM));
        assert_eq!(mode_from_name("rainbow"), None);
        assert_eq!(color_kind(MODE_FADE), COLOR_NONE);
        assert_eq!(color_kind(MODE_STATIC), COLOR_PER_LED);
        assert_eq!(color_kind(0x7F), COLOR_NONE);
        assert_eq!(parse_version(b"N762E   \xff\xff"), "N762E");
        assert_eq!(parse_version(b"N762E\x00MORE"), "N762E");
        assert_eq!(parse_version(b"   "), VERSION_UNKNOWN);
        assert_eq!(parse_version(b"N7\x01E"), VERSION_UNKNOWN);
        assert_eq!(parse_version(b""), VERSION_UNKNOWN);
        assert_eq!(parse_version(&[0xFF; 32]), VERSION_UNKNOWN);
        assert_eq!(DELAY_US, 3_000);
        assert_eq!(COMMIT_DELAY_US, 10_000);
        assert_eq!(direction_byte(1), DIR_RIGHT);
        assert_eq!(direction_byte(0), DIR_LEFT);
        assert_eq!(direction_byte(2), DIR_LEFT);

        let mut missed = Bus {
            fail_identity: true,
            ..Bus::default()
        };
        assert_eq!(controller_version(&mut missed, ADDRESS), None);
        assert_eq!(missed.reads, vec![IDENTITY_REGISTER]);
        assert_eq!(missed.blocks, []);

        let mut found = Bus {
            version: b"N762E   \xff".to_vec(),
            ..Bus::default()
        };
        assert_eq!(
            controller_version(&mut found, ADDRESS).as_deref(),
            Some("N762E")
        );
        assert_eq!(found.reads, vec![IDENTITY_REGISTER]);
        assert_eq!(found.blocks, vec![(VERSION_REGISTER, 32)]);
        let mut blank = Bus {
            identity: Some(0xFF),
            version_err: true,
            ..Bus::default()
        };
        assert_eq!(
            controller_version(&mut blank, ADDRESS).as_deref(),
            Some(VERSION_UNKNOWN)
        );
    }

    #[test]
    fn staged_bytes_keep_color_zone_and_commit_rules() {
        let packet = update_zone(
            1,
            3,
            MODE_STATIC,
            &[color(1, 1, 1), color(0x11, 0x22, 0x33), color(2, 2, 2)],
            &[],
            Apply {
                brightness: 0xFF,
                speed: 0x00,
                ui_direction: 1,
            },
        )
        .unwrap();
        assert_eq!(packet.len(), 17);
        at(packet[0], 0x20, 0x00);
        at(packet[1], 0x21, 0x01);
        at(packet[2], 0x22, MODE_STATIC);
        at(packet[3], 0x23, 0x11);
        at(packet[6], 0x26, 0x00);
        at(packet[9], 0x29, 0xFF);
        at(packet[10], 0x2A, 0x00);
        at(packet[11], 0x2B, DIR_RIGHT);
        at(packet[15], 0x2F, 0x00);
        at(packet[16], 0x17, 0x01);
        assert!(packet.iter().all(|write| write.register != 0x11));
        let quiet = Apply {
            brightness: 1,
            speed: 1,
            ui_direction: 0,
        };
        assert_eq!(
            update_zone(3, 3, MODE_STATIC, &[color(1, 2, 3); 3], &[], quiet),
            Err(super::PrepareError::ZoneOutOfRange)
        );
        assert_eq!(
            update_zone(1, 3, MODE_STATIC, &[color(1, 2, 3)], &[], quiet),
            Err(super::PrepareError::MissingZoneColor)
        );

        let fade = update_zone(
            0,
            2,
            MODE_FADE,
            &[color(9, 9, 9), color(8, 8, 8)],
            &[],
            Apply {
                brightness: 50,
                speed: 20,
                ui_direction: 0,
            },
        )
        .unwrap();
        at(fade[2], 0x22, MODE_FADE);
        at(fade[3], 0x23, 0x00);
        at(fade[6], 0x26, 0x00);
        at(fade[11], 0x2B, DIR_LEFT);

        assert_eq!(
            select_colors(COLOR_MODE, 0, &[], &[color(1, 2, 3)]),
            Ok((color(1, 2, 3), Rgb8::BLACK))
        );
        assert_eq!(
            select_colors(COLOR_MODE, 0, &[], &[color(1, 2, 3), color(4, 5, 6)]),
            Ok((color(1, 2, 3), color(4, 5, 6)))
        );
        assert_eq!(
            select_colors(COLOR_MODE, 0, &[], &[]),
            Ok((Rgb8::BLACK, Rgb8::BLACK))
        );
        assert_eq!(color_kind(MODE_GLIDE), COLOR_PER_LED);
    }

    #[test]
    fn every_zone_is_staged_and_committed() {
        let all = update_all(
            2,
            MODE_PRISM,
            &[],
            &[],
            Apply {
                brightness: 0,
                speed: 20,
                ui_direction: 4,
            },
        )
        .unwrap();
        assert_eq!(all.len(), 34);
        at(all[1], 0x21, 0x00);
        at(all[18], 0x21, 0x01);
        at(all[3], 0x23, 0x00);
        assert_eq!(
            update_all(
                2,
                MODE_STATIC,
                &[color(1, 2, 3)],
                &[],
                Apply {
                    brightness: 100,
                    speed: 0,
                    ui_direction: 0
                }
            ),
            Err(super::PrepareError::MissingZoneColor)
        );
        let both = update_all(
            2,
            MODE_GLIDE,
            &[color(0xAA, 0, 0), color(0, 0xBB, 0)],
            &[],
            Apply {
                brightness: 100,
                speed: 255,
                ui_direction: 1,
            },
        )
        .unwrap();
        at(both[3], 0x23, 0xAA);
        at(both[20], 0x23, 0x00);
        at(both[21], 0x24, 0xBB);
        at(both[11], 0x2B, DIR_RIGHT);
        assert_eq!(COLOR_MODE, 2);
    }

    #[derive(Default)]
    struct Bus {
        fail_identity: bool,
        identity: Option<u8>,
        version: Vec<u8>,
        version_err: bool,
        fail_writes: bool,
        reads: Vec<u8>,
        blocks: Vec<(u8, u8)>,
        writes: Vec<(u8, u8)>,
    }

    impl BlackwellBus for Bus {
        type Error = &'static str;

        fn write_byte_data(
            &mut self,
            address: u8,
            register: u8,
            value: u8,
        ) -> Result<(), Self::Error> {
            assert_eq!(address, ADDRESS);
            self.writes.push((register, value));
            if self.fail_writes {
                Err("nack")
            } else {
                Ok(())
            }
        }

        fn read_byte_data(&mut self, address: u8, register: u8) -> Result<u8, Self::Error> {
            assert_eq!(address, ADDRESS);
            self.reads.push(register);
            if self.fail_identity {
                Err("nack")
            } else {
                Ok(self.identity.unwrap_or(0))
            }
        }

        fn read_block(
            &mut self,
            address: u8,
            register: u8,
            length: u8,
        ) -> Result<Vec<u8>, Self::Error> {
            assert_eq!(address, ADDRESS);
            self.blocks.push((register, length));
            if self.version_err {
                Err("nack")
            } else {
                Ok(self.version.clone())
            }
        }
    }

    #[test]
    fn failed_writes_still_reach_commit() {
        let packet = update_zone(
            0,
            1,
            MODE_STATIC,
            &[color(1, 2, 3)],
            &[],
            Apply {
                brightness: 100,
                speed: 0,
                ui_direction: 0,
            },
        )
        .unwrap();
        let mut bus = Bus {
            fail_writes: true,
            ..Bus::default()
        };
        let attempts = apply_writes(&mut bus, ADDRESS, &packet);
        assert_eq!(attempts, 17);
        assert_eq!(bus.writes.len(), 17);
        assert_eq!(bus.writes[0], (0x20, 0x00));
        assert_eq!(bus.writes[16], (0x17, 0x01));
    }
}
