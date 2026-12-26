//! Gigabyte `RGB` Fusion 2 Blackwell `GPU` (native `GigabyteRGBFusion2BlackwellGPUController`).
//!
//! 33 `REGISTER_I2C_PCI_DETECTOR` rows share address `0x75`. Identity
//! writes 64 bytes and then reads 4. A failed write still reads. An `AMD` card
//! whose bus name does not start with a recognized `OEM` prefix is rejected
//! before that write. This crate does not open a bus.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// `I2C` address on every row.
pub const ADDRESS: u8 = 0x75;
/// NVIDIA vendor.
pub const NVIDIA_VENDOR: u16 = 0x10DE;
/// `AMD` `GPU` vendor.
pub const AMD_VENDOR: u16 = 0x1002;
/// Gigabyte subsystem vendor.
pub const GIGABYTE_SUBVENDOR: u16 = 0x1458;
/// Raw block length.
pub const PACKET_LEN: usize = 64;
/// Mode-register type. Direct uses the color register instead.
pub const REG_MODE: u8 = 0x12;
/// Color-register type. Faster updates, used for Direct.
pub const REG_COLOR: u8 = 0x16;
/// Stored zone slots. Native leaves them uninitialized. This crate starts them black.
pub const ZONE_SLOTS: usize = 6;
/// Colors carried in one config. The native array is 8 long.
pub const MAX_COLORS: usize = 8;
/// Vendor string.
pub const VENDOR: &str = "Gigabyte";
/// Device description.
pub const DESCRIPTION: &str = "Gigabyte RGB Fusion 2 Blackwell GPU Device";

/// Single side zone.
pub const LAYOUT_SINGLE: u8 = 0;
/// Four UI zones and six hardware packets.
pub const LAYOUT_GAMING: u8 = 1;
/// Waterforce. Dazzle is registered. The header comment says otherwise.
pub const LAYOUT_WATERFORCE: u8 = 2;
/// `AORUS` waterforce. Hardware zone 0 is skipped. Dazzle is absent.
pub const LAYOUT_AORUS_WATERFORCE: u8 = 3;
/// `AORUS` 5080 master. Color bytes start at offset 11.
pub const LAYOUT_MASTER_5080: u8 = 4;
/// `AORUS` 5090 D V2 ICE. Direct is rewritten to Static.
pub const LAYOUT_5090D: u8 = 5;

/// Direct. Also the Off comment value.
pub const MODE_DIRECT: u8 = 0x00;
/// Static.
pub const MODE_STATIC: u8 = 0x01;
/// Pulse on the UI. Breathing on the wire.
pub const MODE_BREATHING: u8 = 0x02;
/// Flash.
pub const MODE_FLASHING: u8 = 0x03;
/// Double flash.
pub const MODE_DUAL_FLASHING: u8 = 0x04;
/// Color cycle.
pub const MODE_CYCLE: u8 = 0x05;
/// Wave. Absent on the single-zone layout.
pub const MODE_WAVE: u8 = 0x06;
/// Gradient.
pub const MODE_GRADIENT: u8 = 0x07;
/// Color shift.
pub const MODE_COLOR_SHIFT: u8 = 0x08;
/// Defined and not registered.
pub const MODE_TRICOLOR: u8 = 0x09;
/// Dazzle. Absent on single-zone and `AORUS` waterforce.
pub const MODE_DAZZLE: u8 = 0x0A;
/// Claws. Only the 5080 master layout.
pub const MODE_CLAWS: u8 = 0x0C;

/// Slowest speed.
pub const SPEED_SLOWEST: u8 = 0x01;
/// Normal speed.
pub const SPEED_NORMAL: u8 = 0x03;
/// Fastest speed.
pub const SPEED_FASTEST: u8 = 0x06;
/// Minimum brightness.
pub const BRIGHTNESS_MIN: u8 = 0x01;
/// Maximum brightness. Pulse forces this onto the wire.
pub const BRIGHTNESS_MAX: u8 = 0x0A;

/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;
/// `MODE_COLORS_MODE_SPECIFIC`.
pub const COLOR_SPECIFIC: u32 = 2;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_BRIGHTNESS: u32 = 1 << 4;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_SPECIFIC: u32 = 1 << 6;
/// `OpenRGB` `MODE_FLAG_MANUAL_SAVE`.
pub const FLAG_MANUAL_SAVE: u32 = 1 << 8;

const GATE_ALWAYS: u8 = 0;
const GATE_NOT_SINGLE: u8 = 1;
const GATE_DAZZLE: u8 = 2;
const GATE_CLAWS: u8 = 3;

/// Bus names that may carry `AMD` `GPU` lighting. Match is a prefix.
pub const AMD_BUS_PREFIXES: [&str; 3] = [
    "AMD ADL",
    "AMDGPU DM i2c OEM bus",
    "AMDGPU i2c bit bus OEM 0x97",
];

/// One detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciCard {
    /// Detector name.
    pub name: &'static str,
    /// PCI vendor.
    pub vendor: u16,
    /// PCI device.
    pub device: u16,
    /// PCI subsystem device.
    pub subdevice: u16,
    /// Zone layout.
    pub layout: u8,
}

/// UI mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// Wire mode before layout rewrites.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// `MODE_COLORS_*`.
    pub color_mode: u32,
    /// Speed minimum. Modes without the speed flag stay 0.
    pub speed_min: u8,
    /// Speed maximum.
    pub speed_max: u8,
    /// Speed default.
    pub speed: u8,
    /// Brightness minimum.
    pub brightness_min: u8,
    /// Brightness maximum.
    pub brightness_max: u8,
    /// Brightness default.
    pub brightness: u8,
    /// Initial mode-color count. Color Shift and Dazzle resize to 8. Claws does not.
    pub colors: u8,
    /// Layout gate.
    gate: u8,
}

/// Rejected before any block is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Color count is outside the native array.
    ColorCount,
    /// Hardware zone is outside 0 through 5.
    Zone,
    /// Layout is not one of the six detector layouts.
    Layout,
    /// A specific-color update indexed past the mode colors.
    ModeColors,
    /// The LED buffer is not the layout's LED count.
    Leds,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ColorCount => "Gigabyte Fusion 2 Blackwell color count is outside 0 through 8",
            Self::Zone => "Gigabyte Fusion 2 Blackwell zone is outside 0 through 5",
            Self::Layout => "Gigabyte Fusion 2 Blackwell layout is not registered",
            Self::ModeColors => {
                "Gigabyte Fusion 2 Blackwell mode colors are shorter than the packet"
            }
            Self::Leds => "Gigabyte Fusion 2 Blackwell LED count does not match the layout",
        })
    }
}

impl std::error::Error for PrepareError {}

/// Raw `I2C` block bus. A failed block does not stop the next block.
pub trait FusionBus {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// `i2c_write_block`.
    ///
    /// # Errors
    /// Returns the bus error. Later blocks still run.
    fn write_block(&mut self, address: u8, data: &[u8]) -> Result<(), Self::Error>;
}

const fn mode_row(
    name: &'static str,
    value: u8,
    flags: u32,
    color_mode: u32,
    has_speed: bool,
    colors: u8,
    gate: u8,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        speed_min: if has_speed { SPEED_SLOWEST } else { 0 },
        speed_max: if has_speed { SPEED_FASTEST } else { 0 },
        speed: if has_speed { SPEED_NORMAL } else { 0 },
        brightness_min: BRIGHTNESS_MIN,
        brightness_max: BRIGHTNESS_MAX,
        brightness: BRIGHTNESS_MAX,
        colors,
        gate,
    }
}

const PER_LED_BRIGHT: u32 = FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE;
const SPEED_PER_LED: u32 = FLAG_SPEED | FLAG_PER_LED | FLAG_MANUAL_SAVE;
const SPEED_BRIGHT: u32 = FLAG_SPEED | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE;
const SPEED_PER_LED_BRIGHT: u32 = FLAG_SPEED | FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE;
const SPEED_SPECIFIC: u32 = FLAG_SPEED | FLAG_SPECIFIC | FLAG_BRIGHTNESS | FLAG_MANUAL_SAVE;

/// UI modes in registration order. Layout gates remove some of them.
pub const MODES: [ModeSpec; 10] = [
    mode_row(
        "Static",
        MODE_STATIC,
        PER_LED_BRIGHT,
        COLOR_PER_LED,
        false,
        0,
        GATE_ALWAYS,
    ),
    mode_row(
        "Direct",
        MODE_DIRECT,
        PER_LED_BRIGHT,
        COLOR_PER_LED,
        false,
        0,
        GATE_ALWAYS,
    ),
    mode_row(
        "Pulse",
        MODE_BREATHING,
        SPEED_PER_LED,
        COLOR_PER_LED,
        true,
        0,
        GATE_ALWAYS,
    ),
    mode_row(
        "Flash",
        MODE_FLASHING,
        SPEED_PER_LED_BRIGHT,
        COLOR_PER_LED,
        true,
        0,
        GATE_ALWAYS,
    ),
    mode_row(
        "Double Flash",
        MODE_DUAL_FLASHING,
        SPEED_PER_LED_BRIGHT,
        COLOR_PER_LED,
        true,
        0,
        GATE_ALWAYS,
    ),
    mode_row(
        "Color Cycle",
        MODE_CYCLE,
        SPEED_BRIGHT,
        COLOR_NONE,
        true,
        0,
        GATE_ALWAYS,
    ),
    mode_row(
        "Wave",
        MODE_WAVE,
        SPEED_BRIGHT,
        COLOR_NONE,
        true,
        0,
        GATE_NOT_SINGLE,
    ),
    mode_row(
        "Gradient",
        MODE_GRADIENT,
        SPEED_PER_LED_BRIGHT,
        COLOR_PER_LED,
        true,
        0,
        GATE_NOT_SINGLE,
    ),
    mode_row(
        "Color Shift",
        MODE_COLOR_SHIFT,
        SPEED_SPECIFIC,
        COLOR_SPECIFIC,
        true,
        8,
        GATE_NOT_SINGLE,
    ),
    mode_row(
        "Dazzle",
        MODE_DAZZLE,
        SPEED_SPECIFIC,
        COLOR_SPECIFIC,
        true,
        8,
        GATE_DAZZLE,
    ),
];

/// Claws is appended only for the 5080 master layout, after the shared list.
pub const CLAWS: ModeSpec = mode_row(
    "Claws",
    MODE_CLAWS,
    SPEED_SPECIFIC,
    COLOR_SPECIFIC,
    true,
    0,
    GATE_CLAWS,
);

const fn card(name: &'static str, vendor: u16, device: u16, subdevice: u16, layout: u8) -> PciCard {
    PciCard {
        name,
        vendor,
        device,
        subdevice,
        layout,
    }
}

/// 33 PCI rows.
pub const CARDS: [PciCard; 33] = [
    card(
        "Gigabyte GeForce RTX 5060 Ti Aero OC",
        NVIDIA_VENDOR,
        0x2D04,
        0x4192,
        LAYOUT_SINGLE,
    ),
    card(
        "Gigabyte GeForce RTX 5060 Ti Gaming OC",
        NVIDIA_VENDOR,
        0x2D04,
        0x4191,
        LAYOUT_SINGLE,
    ),
    card(
        "Gigabyte GeForce RTX 5070 Aero OC",
        NVIDIA_VENDOR,
        0x2F04,
        0x4184,
        LAYOUT_SINGLE,
    ),
    card(
        "Gigabyte GeForce RTX 5070 Eagle OC",
        NVIDIA_VENDOR,
        0x2F04,
        0x417D,
        LAYOUT_SINGLE,
    ),
    card(
        "Gigabyte GeForce RTX 5070 Eagle OC SFF 12G",
        NVIDIA_VENDOR,
        0x2C09,
        0x417D,
        LAYOUT_SINGLE,
    ),
    card(
        "Gigabyte GeForce RTX 5070 Eagle OC ICE",
        NVIDIA_VENDOR,
        0x2F04,
        0x4185,
        LAYOUT_SINGLE,
    ),
    card(
        "Gigabyte GeForce RTX 5070 Gaming OC",
        NVIDIA_VENDOR,
        0x2F04,
        0x4174,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte GeForce RTX 5070 Ti Eagle OC",
        NVIDIA_VENDOR,
        0x2C05,
        0x4180,
        LAYOUT_SINGLE,
    ),
    card(
        "Gigabyte GeForce RTX 5070 Ti Eagle OC ICE",
        NVIDIA_VENDOR,
        0x2C05,
        0x4182,
        LAYOUT_SINGLE,
    ),
    card(
        "Gigabyte GeForce RTX 5070 Ti Aero OC",
        NVIDIA_VENDOR,
        0x2C05,
        0x417F,
        LAYOUT_SINGLE,
    ),
    card(
        "Gigabyte GeForce RTX 5070 Ti Gaming OC",
        NVIDIA_VENDOR,
        0x2C05,
        0x4181,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte GeForce RTX 5080 Aero OC",
        NVIDIA_VENDOR,
        0x2C02,
        0x4179,
        LAYOUT_SINGLE,
    ),
    card(
        "Gigabyte GeForce RTX 5080 Gaming OC",
        NVIDIA_VENDOR,
        0x2C02,
        0x4176,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte AORUS GeForce RTX 5080 MASTER",
        NVIDIA_VENDOR,
        0x2C02,
        0x4178,
        LAYOUT_MASTER_5080,
    ),
    card(
        "Gigabyte AORUS GeForce RTX 5080 XTREME WATERFORCE",
        NVIDIA_VENDOR,
        0x2C02,
        0x418A,
        LAYOUT_AORUS_WATERFORCE,
    ),
    card(
        "Gigabyte GeForce RTX 5080 XTREME WATERFORCE",
        NVIDIA_VENDOR,
        0x2C02,
        0x418B,
        LAYOUT_WATERFORCE,
    ),
    card(
        "Gigabyte AORUS GeForce RTX 5080 MASTER ICE",
        NVIDIA_VENDOR,
        0x2C02,
        0x418C,
        LAYOUT_MASTER_5080,
    ),
    card(
        "Gigabyte GeForce RTX 5090 Gaming OC",
        NVIDIA_VENDOR,
        0x2B85,
        0x416F,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte GeForce RTX 5090 XTREME WATERFORCE",
        NVIDIA_VENDOR,
        0x2B85,
        0x4171,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte GeForce RTX 5090 XTREME WATERFORCE WB",
        NVIDIA_VENDOR,
        0x2B85,
        0x4172,
        LAYOUT_WATERFORCE,
    ),
    card(
        "Gigabyte AORUS GeForce RTX 5090 MASTER",
        NVIDIA_VENDOR,
        0x2B85,
        0x416E,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte AORUS GeForce RTX 5090 MASTER ICE",
        NVIDIA_VENDOR,
        0x2B85,
        0x4199,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte AORUS GeForce RTX 5090 D V2 MASTER ICE",
        NVIDIA_VENDOR,
        0x2B8C,
        0x41CA,
        LAYOUT_5090D,
    ),
    card(
        "Gigabyte Radeon RX 9060 GAMING OC 8G",
        AMD_VENDOR,
        0x7590,
        0x2430,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte Radeon RX 9060 XT GAMING",
        AMD_VENDOR,
        0x7590,
        0x2434,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte Radeon RX 9060 XT GAMING OC",
        AMD_VENDOR,
        0x7590,
        0x2429,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte Radeon RX 9060 XT GAMING OC ICE 16G",
        AMD_VENDOR,
        0x7590,
        0x2438,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte Radeon RX 9070 GRE GAMING OC 12G",
        AMD_VENDOR,
        0x7550,
        0x242E,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte AORUS Radeon RX 9070 XT Elite",
        AMD_VENDOR,
        0x7550,
        0x2426,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte Radeon RX 9070 XT GAMING OC",
        AMD_VENDOR,
        0x7550,
        0x2424,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte Radeon RX 9070 XT GAMING OC ICE",
        AMD_VENDOR,
        0x7550,
        0x2437,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte Radeon RX 9070 XT GAMING",
        AMD_VENDOR,
        0x7550,
        0x2431,
        LAYOUT_GAMING,
    ),
    card(
        "Gigabyte Radeon RX 9070 GAMING OC",
        AMD_VENDOR,
        0x7550,
        0x2425,
        LAYOUT_GAMING,
    ),
];

/// Match one PCI 4-tuple.
#[must_use]
pub fn match_pci(
    vendor: u16,
    device: u16,
    subvendor: u16,
    subdevice: u16,
) -> Option<&'static PciCard> {
    if subvendor != GIGABYTE_SUBVENDOR {
        return None;
    }
    CARDS
        .iter()
        .find(|row| row.vendor == vendor && row.device == device && row.subdevice == subdevice)
}

/// `AMD` cards must use a recognized bus. NVIDIA does not check the name.
#[must_use]
pub fn amd_bus_allowed(vendor: u16, bus_name: &str) -> bool {
    if vendor != AMD_VENDOR {
        return true;
    }
    AMD_BUS_PREFIXES
        .iter()
        .any(|prefix| bus_name.starts_with(prefix))
}

/// Identity write. The result is ignored. The read still runs.
#[must_use]
pub fn identity_packet() -> [u8; PACKET_LEN] {
    let mut packet = [0u8; PACKET_LEN];
    packet[0] = 0x10;
    packet[1] = 0x01;
    packet
}

/// Identity read. Byte 3 is ignored. A negative read fails. A negative write does not.
#[must_use]
pub fn identity(vendor: u16, bus_name: &str, read_result: i32, read: &[u8]) -> bool {
    if !amd_bus_allowed(vendor, bus_name) {
        return false;
    }
    if read_result < 0 {
        return false;
    }
    let byte = |index: usize| read.get(index).copied().unwrap_or(0);
    byte(0) == 0x01 && (byte(1) == 0x01 || byte(1) == 0x02) && byte(2) == 0x01
}

fn gate_allows(layout: u8, gate: u8) -> bool {
    match gate {
        GATE_ALWAYS => true,
        GATE_NOT_SINGLE => layout != LAYOUT_SINGLE,
        GATE_DAZZLE => layout != LAYOUT_SINGLE && layout != LAYOUT_AORUS_WATERFORCE,
        GATE_CLAWS => layout == LAYOUT_MASTER_5080,
        _ => false,
    }
}

/// UI mode for this layout. `double-flash` matches `Double Flash`.
#[must_use]
pub fn mode_from_name(layout: u8, name: &str) -> Option<&'static ModeSpec> {
    let find = |mode: &'static ModeSpec| {
        let hyphenated = mode.name.to_ascii_lowercase().replace(' ', "-");
        gate_allows(layout, mode.gate)
            && (name.eq_ignore_ascii_case(mode.name) || name.eq_ignore_ascii_case(&hyphenated))
    };
    MODES
        .iter()
        .find(|mode| find(mode))
        .or(if find(&CLAWS) { Some(&CLAWS) } else { None })
}

/// LED counts for the UI zones.
#[must_use]
pub fn zone_leds(layout: u8) -> Option<&'static [u8]> {
    match layout {
        LAYOUT_SINGLE => Some(&[1]),
        LAYOUT_GAMING | LAYOUT_AORUS_WATERFORCE => Some(&[1, 1, 1, 1]),
        LAYOUT_WATERFORCE => Some(&[1, 1]),
        LAYOUT_MASTER_5080 => Some(&[8, 8, 8, 1, 1]),
        LAYOUT_5090D => Some(&[1, 1, 1, 1, 1]),
        _ => None,
    }
}

/// Total LEDs.
#[must_use]
pub fn led_count(layout: u8) -> Option<usize> {
    zone_leds(layout).map(|zones| zones.iter().map(|count| usize::from(*count)).sum())
}

/// Hardware packets. `AORUS` waterforce still walks five indexes and skips 0.
#[must_use]
pub fn hardware_zone_count(layout: u8) -> Option<u8> {
    match layout {
        LAYOUT_SINGLE => Some(1),
        LAYOUT_GAMING | LAYOUT_MASTER_5080 | LAYOUT_5090D => Some(6),
        LAYOUT_WATERFORCE => Some(3),
        LAYOUT_AORUS_WATERFORCE => Some(5),
        _ => None,
    }
}

/// Zone labels.
#[must_use]
pub fn zone_names(layout: u8) -> Option<Vec<String>> {
    let names: &[&str] = match layout {
        LAYOUT_SINGLE => &["Side"],
        LAYOUT_GAMING => &["Right fan", "Left fan", "Center fan", "Side"],
        LAYOUT_WATERFORCE => &["Waterblock", "Backplate"],
        LAYOUT_AORUS_WATERFORCE => &["Bottom Logo", "Radiator Fans", "Top Logo", "Side Logo"],
        LAYOUT_MASTER_5080 => &[
            "Right Fan",
            "Left Fan",
            "Middle Fan",
            "Side Logo",
            "Top Logo",
        ],
        LAYOUT_5090D => &[
            "Right Fan",
            "Left Fan",
            "Middle Fan",
            "Backplate",
            "Side Logo",
        ],
        _ => return None,
    };
    Some(names.iter().map(|name| (*name).to_owned()).collect())
}

fn color_origin(layout: u8) -> usize {
    if layout == LAYOUT_MASTER_5080 || layout == LAYOUT_5090D {
        11
    } else {
        12
    }
}

/// One `SetZone` block.
///
/// Zero colors with a zero count reads `colors[0]` in native code. That is rejected
/// here. More than 8 colors is rejected. Pulse forces brightness `0x0A`. The 5090 D
/// layout rewrites Direct to Static before choosing the register.
///
/// # Errors
/// Returns [`PrepareError`] before any byte is built.
pub fn set_zone(
    layout: u8,
    zone: u8,
    mode: u8,
    levels: (u8, u8),
    color_count: u8,
    colors: &[Rgb8],
    stored: &mut [Rgb8; ZONE_SLOTS],
) -> Result<[u8; PACKET_LEN], PrepareError> {
    if zone_leds(layout).is_none() {
        return Err(PrepareError::Layout);
    }
    if usize::from(zone) >= ZONE_SLOTS {
        return Err(PrepareError::Zone);
    }
    if usize::from(color_count) > MAX_COLORS || colors.len() < usize::from(color_count.max(1)) {
        return Err(PrepareError::ColorCount);
    }
    let origin = color_origin(layout);
    if color_count > 0 && origin + usize::from(color_count) * 3 > PACKET_LEN {
        return Err(PrepareError::ColorCount);
    }
    let (speed, mut brightness) = levels;
    if mode == MODE_BREATHING {
        brightness = BRIGHTNESS_MAX;
    }
    let mut mode = mode;
    if layout == LAYOUT_5090D && mode == MODE_DIRECT {
        mode = MODE_STATIC;
    }
    let kind = if mode == MODE_DIRECT {
        REG_COLOR
    } else {
        REG_MODE
    };
    if color_count == 0 {
        stored[usize::from(zone)] = colors[0];
    }
    let header = stored[usize::from(zone)];
    let mut packet = [0u8; PACKET_LEN];
    packet[0] = kind;
    packet[1] = 0x01;
    packet[2] = mode;
    packet[3] = speed;
    packet[4] = brightness;
    packet[5] = header.r;
    packet[6] = header.g;
    packet[7] = header.b;
    packet[9] = zone;
    packet[10] = color_count;
    if color_count > 0 {
        let mut cursor = origin;
        for color in colors.iter().take(usize::from(color_count)) {
            packet[cursor] = color.r;
            packet[cursor + 1] = color.g;
            packet[cursor + 2] = color.b;
            cursor += 3;
        }
    }
    Ok(packet)
}

/// `DeviceUpdateLEDs`. An invalid layout or a short LED list builds nothing.
///
/// `numberOfColors` is not cleared between zones. A later zone keeps the count
/// from an earlier mixed fan. Hardware zones past the UI use the last LED.
///
/// # Errors
/// Returns [`PrepareError`] before any block is returned.
pub fn update_leds(
    layout: u8,
    spec: &ModeSpec,
    speed: u8,
    brightness: u8,
    leds: &[Rgb8],
    mode_colors: &[Rgb8],
    stored: &mut [Rgb8; ZONE_SLOTS],
) -> Result<Vec<[u8; PACKET_LEN]>, PrepareError> {
    let Some(zones) = zone_leds(layout) else {
        return Err(PrepareError::Layout);
    };
    let Some(packets) = hardware_zone_count(layout) else {
        return Err(PrepareError::Layout);
    };
    let expected = led_count(layout).unwrap_or(0);
    if leds.len() != expected {
        return Err(PrepareError::Leds);
    }
    let mut count = if spec.color_mode == COLOR_SPECIFIC {
        u8::try_from(mode_colors.len()).unwrap_or(u8::MAX)
    } else {
        0
    };
    if usize::from(count) > MAX_COLORS {
        return Err(PrepareError::ColorCount);
    }
    let mut buffer = [Rgb8::BLACK; MAX_COLORS];
    let mut built = Vec::new();
    for index in 0..packets {
        let (hardware, ui) = mapped_zone(layout, index);
        let Some(hardware) = hardware else {
            continue;
        };
        if usize::from(ui) >= zones.len() {
            buffer[0] = leds[leds.len() - 1];
        } else {
            let start = zones
                .iter()
                .take(usize::from(ui))
                .map(|leds| usize::from(*leds))
                .sum::<usize>();
            let width = usize::from(zones[usize::from(ui)]);
            buffer[..width].copy_from_slice(&leds[start..start + width]);
            if !buffer[..width].iter().all(|color| *color == buffer[0]) {
                count = u8::try_from(width).unwrap_or(u8::MAX);
            }
        }
        if spec.color_mode == COLOR_SPECIFIC {
            if mode_colors.len() < usize::from(count) {
                return Err(PrepareError::ModeColors);
            }
            let slots = usize::from(count);
            buffer[..slots].copy_from_slice(&mode_colors[..slots]);
        }
        built.push(set_zone(
            layout,
            hardware,
            spec.value,
            (speed, brightness),
            count,
            &buffer,
            stored,
        )?);
    }
    Ok(built)
}

fn mapped_zone(layout: u8, index: u8) -> (Option<u8>, u8) {
    if layout == LAYOUT_AORUS_WATERFORCE {
        if index == 0 {
            return (None, 0);
        }
        return (Some(index), index - 1);
    }
    if (layout == LAYOUT_MASTER_5080 || layout == LAYOUT_5090D) && index == 5 {
        return (Some(index), index - 1);
    }
    (Some(index), index)
}

/// `SaveConfig`. Sixty-four bytes, `13 01` and zeros. Colors are not sent.
#[must_use]
pub fn save_packet() -> [u8; PACKET_LEN] {
    let mut packet = [0u8; PACKET_LEN];
    packet[0] = 0x13;
    packet[1] = 0x01;
    packet
}

/// Attempt every block. The count includes blocks whose transfer failed.
pub fn apply_blocks<B: FusionBus>(bus: &mut B, address: u8, blocks: &[[u8; PACKET_LEN]]) -> usize {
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
        ADDRESS, AMD_VENDOR, BRIGHTNESS_MAX, CARDS, COLOR_NONE, COLOR_PER_LED, COLOR_SPECIFIC,
        DESCRIPTION, FLAG_BRIGHTNESS, FLAG_PER_LED, FLAG_SPEED, GIGABYTE_SUBVENDOR, LAYOUT_5090D,
        LAYOUT_AORUS_WATERFORCE, LAYOUT_GAMING, LAYOUT_MASTER_5080, LAYOUT_SINGLE,
        LAYOUT_WATERFORCE, MODE_DIRECT, MODE_STATIC, MODE_TRICOLOR, NVIDIA_VENDOR, PACKET_LEN,
        PrepareError, REG_COLOR, REG_MODE, VENDOR, ZONE_SLOTS, amd_bus_allowed, apply_blocks,
        hardware_zone_count, identity, identity_packet, led_count, match_pci, mode_from_name,
        save_packet, set_zone, update_leds, zone_names,
    };
    use openrustygb_domain::Rgb8;

    fn paint(red: u8) -> Rgb8 {
        Rgb8::new(red, 0, 0)
    }

    #[test]
    fn pci_rows_and_identity_read_after_a_failed_write() {
        assert_eq!(CARDS.len(), 33);
        assert_eq!(CARDS[0].layout, LAYOUT_SINGLE);
        assert_eq!((CARDS[4].device, CARDS[4].subdevice), (0x2C09, 0x417D));
        assert_eq!(CARDS[26].vendor, AMD_VENDOR);
        assert_ne!(CARDS[18].layout, CARDS[19].layout);
        for (left, row) in CARDS.iter().enumerate() {
            for other in CARDS.iter().skip(left + 1) {
                assert_ne!(
                    (row.vendor, row.device, row.subdevice),
                    (other.vendor, other.device, other.subdevice)
                );
            }
        }
        let gaming = match_pci(NVIDIA_VENDOR, 0x2F04, GIGABYTE_SUBVENDOR, 0x4174).unwrap();
        assert_eq!(gaming.layout, LAYOUT_GAMING);
        assert!(match_pci(NVIDIA_VENDOR, 0x2C05, NVIDIA_VENDOR, 0x205C).is_none());
        assert!(amd_bus_allowed(NVIDIA_VENDOR, "not an oem bus"));
        assert!(amd_bus_allowed(AMD_VENDOR, "AMD ADL bus 1"));
        assert!(amd_bus_allowed(AMD_VENDOR, "AMDGPU DM i2c OEM bus"));
        assert!(!amd_bus_allowed(AMD_VENDOR, "xAMD ADL"));
        assert!(!amd_bus_allowed(AMD_VENDOR, ""));
        let packet = identity_packet();
        assert_eq!(packet.len(), PACKET_LEN);
        assert_eq!(packet[0], 0x10);
        assert_eq!(packet[1], 0x01);
        assert!(packet[2..].iter().all(|byte| *byte == 0));
        assert!(identity(
            NVIDIA_VENDOR,
            "ignored",
            0,
            &[0x01, 0x01, 0x01, 0x00]
        ));
        assert!(identity(
            AMD_VENDOR,
            "AMDGPU i2c bit bus OEM 0x97",
            0,
            &[0x01, 0x02, 0x01, 0x10]
        ));
        assert!(!identity(AMD_VENDOR, "card", 0, &[0x01, 0x01, 0x01, 0x00]));
        assert!(!identity(NVIDIA_VENDOR, "", -1, &[0x01, 0x03, 0x01]));
        assert!(!identity(NVIDIA_VENDOR, "", -5, &[0x01, 0x01, 0x01]));
        assert!(!identity(NVIDIA_VENDOR, "", 0, &[0x01, 0x01]));
        assert_eq!(VENDOR, "Gigabyte");
        assert_eq!(DESCRIPTION, "Gigabyte RGB Fusion 2 Blackwell GPU Device");
        assert_eq!(ADDRESS, 0x75);
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn packets_keep_layout_rewrites_and_sticky_color_counts() {
        let mut stored = [Rgb8::BLACK; ZONE_SLOTS];
        let direct = set_zone(
            LAYOUT_SINGLE,
            0,
            MODE_DIRECT,
            (0, 5),
            0,
            &[paint(0x11)],
            &mut stored,
        )
        .unwrap();
        assert_eq!(direct[0], REG_COLOR);
        assert_eq!(direct[2], MODE_DIRECT);
        assert_eq!(direct[5], 0x11);
        assert_eq!(stored[0], paint(0x11));
        let pulse = set_zone(
            LAYOUT_SINGLE,
            0,
            0x02,
            (0x04, 0x01),
            0,
            &[paint(0x22)],
            &mut stored,
        )
        .unwrap();
        assert_eq!(pulse[0], REG_MODE);
        assert_eq!(pulse[4], BRIGHTNESS_MAX);
        assert_eq!(pulse[3], 0x04);
        let rewritten = set_zone(
            LAYOUT_5090D,
            1,
            MODE_DIRECT,
            (0, 3),
            0,
            &[paint(0x33)],
            &mut stored,
        )
        .unwrap();
        assert_eq!(rewritten[0], REG_MODE);
        assert_eq!(rewritten[2], MODE_STATIC);
        assert_eq!(rewritten[9], 1);
        let payload = set_zone(
            LAYOUT_GAMING,
            2,
            MODE_STATIC,
            (0, 4),
            2,
            &[paint(0x44), paint(0x55)],
            &mut stored,
        )
        .unwrap();
        assert_eq!(payload[5], 0);
        assert_eq!(payload[10], 2);
        assert_eq!(payload[12], 0x44);
        assert_eq!(payload[15], 0x55);
        let master = set_zone(
            LAYOUT_MASTER_5080,
            0,
            MODE_STATIC,
            (0, 4),
            1,
            &[paint(0x66)],
            &mut stored,
        )
        .unwrap();
        assert_eq!(master[11], 0x66);
        assert_eq!(master[12], 0);
        assert!(
            set_zone(
                LAYOUT_SINGLE,
                6,
                MODE_STATIC,
                (0, 1),
                0,
                &[paint(1)],
                &mut stored
            )
            .is_err()
        );
        assert!(set_zone(LAYOUT_SINGLE, 0, MODE_STATIC, (0, 1), 0, &[], &mut stored).is_err());
        assert_eq!(
            set_zone(
                LAYOUT_SINGLE,
                0,
                MODE_STATIC,
                (0, 1),
                9,
                &[paint(1); 9],
                &mut stored
            ),
            Err(PrepareError::ColorCount)
        );

        let static_mode = mode_from_name(LAYOUT_GAMING, "static").unwrap();
        assert_eq!(static_mode.speed_max, 0);
        assert_eq!(static_mode.flags & FLAG_SPEED, 0);
        assert_ne!(static_mode.flags & FLAG_BRIGHTNESS, 0);
        let pulse_mode = mode_from_name(LAYOUT_SINGLE, "pulse").unwrap();
        assert_eq!(pulse_mode.flags & FLAG_BRIGHTNESS, 0);
        assert_ne!(pulse_mode.flags & FLAG_PER_LED, 0);
        assert!(mode_from_name(LAYOUT_SINGLE, "wave").is_none());
        assert!(mode_from_name(LAYOUT_WATERFORCE, "dazzle").is_some());
        assert!(mode_from_name(LAYOUT_AORUS_WATERFORCE, "dazzle").is_none());
        assert!(mode_from_name(LAYOUT_GAMING, "claws").is_none());
        assert_eq!(
            mode_from_name(LAYOUT_MASTER_5080, "claws").unwrap().colors,
            0
        );
        assert_eq!(
            mode_from_name(LAYOUT_GAMING, "color-shift").unwrap().colors,
            8
        );
        assert_eq!(
            mode_from_name(LAYOUT_GAMING, "color-shift")
                .unwrap()
                .color_mode,
            COLOR_SPECIFIC
        );
        assert!(mode_from_name(LAYOUT_GAMING, "tricolor").is_none());
        assert_eq!(MODE_TRICOLOR, 0x09);
        assert_eq!(zone_names(LAYOUT_GAMING).unwrap()[2], "Center fan");
        assert_eq!(led_count(LAYOUT_MASTER_5080), Some(26));
        assert_eq!(hardware_zone_count(LAYOUT_AORUS_WATERFORCE), Some(5));

        let leds = [paint(1), paint(2), paint(3), paint(4)];
        let packets =
            update_leds(LAYOUT_GAMING, static_mode, 0, 7, &leds, &[], &mut stored).unwrap();
        assert_eq!(packets.len(), 6);
        assert_eq!(packets[0][5], 1);
        assert_eq!(packets[3][9], 3);
        assert_eq!(packets[4][5], 4);
        assert_eq!(packets[5][5], 4);
        assert_eq!(packets[4][9], 4);
        assert_eq!(packets[0][8], 0);
        let water = update_leds(
            LAYOUT_WATERFORCE,
            static_mode,
            0,
            7,
            &[paint(8), paint(9)],
            &[],
            &mut stored,
        )
        .unwrap();
        assert_eq!(water.len(), 3);
        assert_eq!(water[2][5], 9);
        let aorus = update_leds(
            LAYOUT_AORUS_WATERFORCE,
            static_mode,
            0,
            7,
            &[paint(1), paint(2), paint(3), paint(4)],
            &[],
            &mut stored,
        )
        .unwrap();
        assert_eq!(aorus.len(), 4);
        assert_eq!(aorus[0][9], 1);
        assert_eq!(aorus[0][5], 1);
        let mut mixed = vec![paint(1); 26];
        mixed[1] = paint(2);
        let shift = mode_from_name(LAYOUT_MASTER_5080, "color-shift").unwrap();
        let mode_colors = [paint(0x70); 8];
        let master_packets = update_leds(
            LAYOUT_MASTER_5080,
            shift,
            3,
            2,
            &mixed,
            &mode_colors,
            &mut [Rgb8::BLACK; ZONE_SLOTS],
        )
        .unwrap();
        assert_eq!(master_packets[0][10], 8);
        assert_eq!(master_packets[0][11], 0x70);
        assert_eq!(master_packets[0][5], 0);
        assert_eq!(master_packets[5][9], 5);
        assert_eq!(master_packets[5][10], 8);
        assert!(update_leds(LAYOUT_GAMING, static_mode, 0, 1, &[], &[], &mut stored).is_err());
        let claws = mode_from_name(LAYOUT_MASTER_5080, "claws").unwrap();
        assert_eq!(
            update_leds(LAYOUT_MASTER_5080, claws, 1, 1, &mixed, &[], &mut stored),
            Err(PrepareError::ModeColors)
        );
        assert_eq!(
            mode_from_name(LAYOUT_SINGLE, "static").unwrap().color_mode,
            COLOR_PER_LED
        );
        assert_eq!(
            mode_from_name(LAYOUT_GAMING, "wave").unwrap().color_mode,
            COLOR_NONE
        );
        let save = save_packet();
        assert_eq!(save[0], 0x13);
        assert_eq!(save[1], 0x01);
        assert!(save[2..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn failed_block_still_attempts_the_later_block() {
        let mut stored = [Rgb8::BLACK; ZONE_SLOTS];
        let first = set_zone(
            LAYOUT_SINGLE,
            0,
            MODE_STATIC,
            (0, 1),
            0,
            &[paint(1)],
            &mut stored,
        )
        .unwrap();
        let second = save_packet();
        let mut bus = Bus {
            fail: true,
            writes: 0,
        };
        assert_eq!(apply_blocks(&mut bus, ADDRESS, &[first, second]), 2);
        assert_eq!(bus.writes, 2);
    }

    struct Bus {
        fail: bool,
        writes: usize,
    }

    impl super::FusionBus for Bus {
        type Error = &'static str;

        fn write_block(&mut self, address: u8, data: &[u8]) -> Result<(), Self::Error> {
            assert_eq!(address, ADDRESS);
            assert_eq!(data.len(), PACKET_LEN);
            self.writes += 1;
            if self.fail { Err("nack") } else { Ok(()) }
        }
    }
}
