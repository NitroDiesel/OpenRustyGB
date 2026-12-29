//! `PowerColor` Red Devil `GPU` (native `PowerColorGPUController`).
//!
//! Eleven `REGISTER_I2C_PCI_DETECTOR` rows at address `0x22`. V1 and V2 both
//! require an `AMD` `GPU` `I2C` bus name before the magic read. Each register
//! access is a 3-byte `SMBus` block. This crate does not open a bus and does
//! not sleep.

#![forbid(unsafe_code)]

use std::fmt;

use openrustygb_domain::Rgb8;

/// `AMD` `GPU` vendor.
pub const AMD_VENDOR: u16 = 0x1002;
/// `PowerColor` subsystem vendor.
pub const POWERCOLOR_SUBVENDOR: u16 = 0x148C;
/// Navi 10. V1 sync exists only when the PCI device is greater than this.
pub const NAVI10: u16 = 0x731F;
/// Detector address for both protocols.
pub const ADDRESS: u8 = 0x22;

/// Vendor string.
pub const VENDOR: &str = "PowerColor";
/// V1 description.
pub const DESCRIPTION_V1: &str = "PowerColor Red Devil GPU Device";
/// V2 description.
pub const DESCRIPTION_V2: &str = "PowerColor Red Devil V2 GPU Device";
/// V1 zone and LED name.
pub const V1_ZONE_NAME: &str = "GPU";

/// V1 pause after every register access. This crate does not wait.
pub const V1_GAP_MS: u64 = 32;
/// V2 pause after every register access. This crate does not wait.
pub const V2_GAP_MS: u64 = 50;

/// V1 magic. V2 also accepts this value.
pub const MAGIC_V1: [u8; 3] = [0x01, 0x05, 0x00];
/// V2-only magic.
pub const MAGIC_V2: [u8; 3] = [0x01, 0x32, 0x00];

/// V1 read offset added to a write register.
pub const V1_READ_OFFSET: u8 = 0x80;
/// V1 mode register.
pub const V1_REG_MODE: u8 = 0x01;
/// V1 first LED register.
pub const V1_REG_LED_1: u8 = 0x02;
/// V1 all-LED register.
pub const V1_REG_LED_ALL: u8 = 0x0E;
/// V1 mode-color register.
pub const V1_REG_MODE_COLOR: u8 = 0x0F;
/// V1 motherboard-sync register.
pub const V1_REG_MB_SYNC: u8 = 0x12;
/// V1 magic register.
pub const V1_REG_MAGIC: u8 = 0x90;
/// `GetLEDColor` always reads this register. The LED index does not select it.
pub const V1_LED_READ_REGISTER: u8 = 0x82;
/// Largest V1 LED index that still writes. The comparison is `>`, so 12 is included.
pub const V1_LED_MAX: i32 = 12;

/// V2 LED count.
pub const V2_LED_COUNT: usize = 24;
/// V2 mode write register.
pub const V2_REG_MODE: u8 = 0x01;
/// V2 sync write register.
pub const V2_REG_SYNC: u8 = 0x04;
/// V2 first LED write register.
pub const V2_REG_RGBX: u8 = 0x10;
/// V2 all-LED registers. Both are written.
pub const V2_REG_RGB1: u8 = 0x30;
/// Second all-LED register.
pub const V2_REG_RGB2: u8 = 0x31;
/// V2 mode read register.
pub const V2_REG_READ_MODE: u8 = 0x81;
/// V2 magic read register.
pub const V2_REG_READ_MAGIC: u8 = 0x82;
/// V2 sync read register.
pub const V2_REG_READ_SYNC: u8 = 0x84;
/// V2 first LED read register.
pub const V2_REG_READ_RGBX: u8 = 0x90;

/// V1 and V2 off.
pub const MODE_OFF: u8 = 0x00;
/// Static.
pub const MODE_STATIC: u8 = 0x01;
/// Breathing.
pub const MODE_BREATHING: u8 = 0x02;
/// V2 secret rainbow. V1 uses this value for neon.
pub const MODE_NEON: u8 = 0x03;
/// V1 blink. V2 uses this value for radiance.
pub const MODE_BLINK: u8 = 0x04;
/// V1 double blink. V2 uses this value for diffuse.
pub const MODE_DOUBLE_BLINK: u8 = 0x05;
/// Color shift.
pub const MODE_COLOR_SHIFT: u8 = 0x06;
/// Meteor.
pub const MODE_METEOR: u8 = 0x07;
/// Ripple.
pub const MODE_RIPPLE: u8 = 0x08;
/// V1 seven colors. V2 uses this value for rainbow.
pub const MODE_SEVEN_COLORS: u8 = 0x09;
/// Motherboard sync.
pub const MODE_SYNC: u8 = 0xFF;

/// V1 slowest speed. It is numerically larger than the fastest speed.
pub const V1_SPEED_SLOWEST: u8 = 0x64;
/// Shared default speed.
pub const SPEED_DEFAULT: u8 = 0x32;
/// Fastest speed.
pub const SPEED_FASTEST: u8 = 0x00;
/// V2 slowest speed.
pub const V2_SPEED_SLOWEST: u8 = 0xFF;
/// Brightness maximum and default.
pub const BRIGHTNESS_MAX: u8 = 0xFF;

/// `MODE_FLAG_HAS_SPEED`.
pub const FLAG_SPEED: u32 = 1 << 0;
/// `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_BRIGHTNESS: u32 = 1 << 4;
/// `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_PER_LED: u32 = 1 << 5;
/// `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_MODE_SPECIFIC: u32 = 1 << 6;
/// `MODE_FLAG_AUTOMATIC_SAVE`.
pub const FLAG_AUTOMATIC_SAVE: u32 = 1 << 9;
/// `MODE_COLORS_NONE`.
pub const COLOR_NONE: u32 = 0;
/// `MODE_COLORS_PER_LED`.
pub const COLOR_PER_LED: u32 = 1;
/// `MODE_COLORS_MODE_SPECIFIC`.
pub const COLOR_MODE_SPECIFIC: u32 = 2;

/// Bus-name prefixes. The match is a case-sensitive prefix.
pub const AMD_BUS_PREFIXES: [&str; 3] = [
    "AMD ADL",
    "AMDGPU DM i2c OEM bus",
    "AMDGPU i2c bit bus OEM 0x97",
];

/// Hellstone matrix, row then column. The second row runs right to left.
pub const HELLSTONE_MAP: [[u8; 7]; 2] = [[0, 1, 2, 3, 4, 5, 6], [13, 12, 11, 10, 9, 8, 7]];

/// V1 or V2.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Protocol {
    /// Address `0x22`, magic register `0x90`.
    V1,
    /// Address `0x22`, magic register `0x82`.
    V2,
}

/// One detector row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PciCard {
    /// Detector name.
    pub name: &'static str,
    /// PCI device.
    pub device: u16,
    /// PCI subsystem device.
    pub subdevice: u16,
    /// Protocol.
    pub protocol: Protocol,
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
    /// Brightness minimum.
    pub brightness_min: u8,
    /// Brightness maximum.
    pub brightness_max: u8,
    /// Brightness default.
    pub brightness: u8,
    /// Speed minimum. Zero when the mode has no speed flag.
    pub speed_min: u8,
    /// Speed maximum.
    pub speed_max: u8,
    /// Speed default.
    pub speed: u8,
}

/// One 3-byte register write.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegWrite {
    /// Register.
    pub register: u8,
    /// Three data bytes.
    pub data: [u8; 3],
}

/// Rejected before a write is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// V1 sync was requested on a Navi 10 card.
    Sync,
    /// The color list is empty, or a mixed V2 list is not 24 colors.
    Colors,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Sync => "PowerColor Red Devil V1 sync is not present on this device",
            Self::Colors => "PowerColor Red Devil color list is empty or not 24 mixed colors",
        })
    }
}

impl std::error::Error for PrepareError {}

/// `SMBus` block bus. A failed register does not stop the next register.
pub trait RedDevilBus {
    /// Transport error.
    type Error: Send + Sync + 'static;

    /// `i2c_smbus_write_i2c_block_data` of 3 bytes.
    ///
    /// # Errors
    /// Returns the bus error. Later registers still run.
    fn write_block(&mut self, address: u8, register: u8, data: &[u8; 3])
    -> Result<(), Self::Error>;
}

const fn card(name: &'static str, device: u16, subdevice: u16, protocol: Protocol) -> PciCard {
    PciCard {
        name,
        device,
        subdevice,
        protocol,
    }
}

const fn row(
    name: &'static str,
    value: u8,
    flags: u32,
    color_mode: u32,
    speed_min: u8,
    speed_max: u8,
    speed: u8,
) -> ModeSpec {
    let bright = (flags & FLAG_BRIGHTNESS) != 0;
    ModeSpec {
        name,
        value,
        flags,
        color_mode,
        brightness_min: 0,
        brightness_max: if bright { BRIGHTNESS_MAX } else { 0 },
        brightness: if bright { BRIGHTNESS_MAX } else { 0 },
        speed_min,
        speed_max,
        speed,
    }
}

/// V1 modes without motherboard sync. Navi 10 does not append sync.
pub const V1_MODES: [ModeSpec; 10] = [
    row("Off", MODE_OFF, FLAG_AUTOMATIC_SAVE, COLOR_NONE, 0, 0, 0),
    row(
        "Static",
        MODE_STATIC,
        FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        COLOR_PER_LED,
        0,
        0,
        0,
    ),
    row(
        "Breathing",
        MODE_BREATHING,
        FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_AUTOMATIC_SAVE,
        COLOR_PER_LED,
        V1_SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_DEFAULT,
    ),
    row(
        "Neon",
        MODE_NEON,
        FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_AUTOMATIC_SAVE,
        COLOR_NONE,
        V1_SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_DEFAULT,
    ),
    row(
        "Blink",
        MODE_BLINK,
        FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_AUTOMATIC_SAVE,
        COLOR_PER_LED,
        V1_SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_DEFAULT,
    ),
    row(
        "Double Blink",
        MODE_DOUBLE_BLINK,
        FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_AUTOMATIC_SAVE,
        COLOR_PER_LED,
        V1_SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_DEFAULT,
    ),
    row(
        "Color Shift",
        MODE_COLOR_SHIFT,
        FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_AUTOMATIC_SAVE,
        COLOR_NONE,
        V1_SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_DEFAULT,
    ),
    row(
        "Meteor",
        MODE_METEOR,
        FLAG_MODE_SPECIFIC | FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_AUTOMATIC_SAVE,
        COLOR_MODE_SPECIFIC,
        V1_SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_DEFAULT,
    ),
    row(
        "Ripple",
        MODE_RIPPLE,
        FLAG_MODE_SPECIFIC | FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_AUTOMATIC_SAVE,
        COLOR_MODE_SPECIFIC,
        V1_SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_DEFAULT,
    ),
    row(
        "Seven Colors",
        MODE_SEVEN_COLORS,
        FLAG_BRIGHTNESS | FLAG_SPEED | FLAG_AUTOMATIC_SAVE,
        COLOR_NONE,
        V1_SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_DEFAULT,
    ),
];

/// V1 sync mode. It is appended only when the PCI device is greater than Navi 10.
pub const V1_SYNC: ModeSpec = ModeSpec {
    name: "Sync with Motherboard",
    value: MODE_SYNC,
    flags: FLAG_AUTOMATIC_SAVE,
    color_mode: COLOR_NONE,
    brightness_min: 0,
    brightness_max: 0,
    brightness: 0,
    speed_min: 0,
    speed_max: 0,
    speed: 0,
};

const fn v2_speed(name: &'static str, value: u8, flags: u32, color_mode: u32) -> ModeSpec {
    row(
        name,
        value,
        flags,
        color_mode,
        V2_SPEED_SLOWEST,
        SPEED_FASTEST,
        SPEED_DEFAULT,
    )
}

/// V2 modes. Sync is always present and its UI index is 10.
pub const V2_MODES: [ModeSpec; 11] = [
    row("Off", MODE_OFF, FLAG_AUTOMATIC_SAVE, COLOR_NONE, 0, 0, 0),
    row(
        "Custom",
        MODE_STATIC,
        FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        COLOR_PER_LED,
        0,
        0,
        0,
    ),
    v2_speed(
        "Breathing",
        MODE_BREATHING,
        FLAG_SPEED | FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        COLOR_PER_LED,
    ),
    v2_speed(
        "Secret Rainbow",
        MODE_NEON,
        FLAG_SPEED | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        COLOR_NONE,
    ),
    v2_speed(
        "Radiance",
        MODE_BLINK,
        FLAG_SPEED | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        COLOR_NONE,
    ),
    v2_speed(
        "Diffuse",
        MODE_DOUBLE_BLINK,
        FLAG_SPEED | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        COLOR_NONE,
    ),
    v2_speed(
        "Color Shift",
        MODE_COLOR_SHIFT,
        FLAG_SPEED | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        COLOR_NONE,
    ),
    v2_speed(
        "Meteor",
        MODE_METEOR,
        FLAG_SPEED | FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        COLOR_PER_LED,
    ),
    v2_speed(
        "Ripple",
        MODE_RIPPLE,
        FLAG_SPEED | FLAG_PER_LED | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        COLOR_PER_LED,
    ),
    v2_speed(
        "Rainbow",
        MODE_SEVEN_COLORS,
        FLAG_SPEED | FLAG_BRIGHTNESS | FLAG_AUTOMATIC_SAVE,
        COLOR_NONE,
    ),
    ModeSpec {
        name: "Sync with motherboard",
        value: MODE_SYNC,
        flags: FLAG_AUTOMATIC_SAVE,
        color_mode: COLOR_NONE,
        brightness_min: 0,
        brightness_max: 0,
        brightness: 0,
        speed_min: 0,
        speed_max: 0,
        speed: 0,
    },
];

/// Eleven PCI rows.
pub const CARDS: [PciCard; 12] = [
    card("PowerColor Red Devil RX5700", 0x731F, 0x2399, Protocol::V1),
    card(
        "PowerColor Red Devil RX5700XT",
        0x731F,
        0x2398,
        Protocol::V1,
    ),
    card(
        "PowerColor Red Devil RX6700XT",
        0x73DF,
        0x2409,
        Protocol::V1,
    ),
    card(
        "PowerColor Red Devil RX6750XT",
        0x73DF,
        0x2419,
        Protocol::V1,
    ),
    card(
        "PowerColor Red Devil RX6800XT",
        0x73BF,
        0x2406,
        Protocol::V1,
    ),
    card(
        "PowerColor Red Devil RX6900XT",
        0x73BF,
        0x2408,
        Protocol::V1,
    ),
    card(
        "PowerColor Red Devil RX6900XT",
        0x73AF,
        0x2408,
        Protocol::V1,
    ),
    card(
        "PowerColor Red Devil RX6900XT Ultimate",
        0x73AF,
        0x2414,
        Protocol::V1,
    ),
    card(
        "PowerColor Red Devil RX7900XTX",
        0x744C,
        0x2422,
        Protocol::V2,
    ),
    card(
        "PowerColor Red Devil RX9070XT",
        0x7550,
        0x2435,
        Protocol::V2,
    ),
    card("PowerColor Red Devil RX9070", 0x7550, 0x2436, Protocol::V2),
    card(
        "PowerColor Red Devil RX7800XT",
        0x747E,
        0x2427,
        Protocol::V2,
    ),
];

fn named<'a>(modes: &'a [ModeSpec], name: &str) -> Option<&'a ModeSpec> {
    modes.iter().find(|mode| {
        let hyphenated = mode.name.to_ascii_lowercase().replace(' ', "-");
        name.eq_ignore_ascii_case(mode.name) || name.eq_ignore_ascii_case(&hyphenated)
    })
}

/// V1 UI mode. `double-blink` matches `Double Blink`. Sync is included only when `has_sync` is set.
#[must_use]
pub fn v1_mode(name: &str, has_sync: bool) -> Option<&'static ModeSpec> {
    if has_sync
        && (name.eq_ignore_ascii_case(V1_SYNC.name)
            || name.eq_ignore_ascii_case("sync-with-motherboard"))
    {
        return Some(&V1_SYNC);
    }
    named(&V1_MODES, name)
}

/// V2 UI mode. `secret-rainbow` matches `Secret Rainbow`.
#[must_use]
pub fn v2_mode(name: &str) -> Option<&'static ModeSpec> {
    named(&V2_MODES, name)
}

/// True when the PCI device id is greater than Navi 10. Equality does not enable sync.
#[must_use]
pub const fn v1_has_sync(device: u16) -> bool {
    device > NAVI10
}

/// Match a PCI 4-tuple. The vendor must be `AMD` and the subsystem vendor must be `PowerColor`.
#[must_use]
pub fn match_pci(
    vendor: u16,
    device: u16,
    subvendor: u16,
    subdevice: u16,
) -> Option<&'static PciCard> {
    if vendor != AMD_VENDOR || subvendor != POWERCOLOR_SUBVENDOR {
        return None;
    }
    CARDS
        .iter()
        .find(|row| row.device == device && row.subdevice == subdevice)
}

/// `is_amd_gpu_i2c_bus`. The name must start with a recognized prefix.
#[must_use]
pub fn amd_bus_allowed(bus_name: &str) -> bool {
    AMD_BUS_PREFIXES
        .iter()
        .any(|prefix| bus_name.starts_with(prefix))
}

fn magic_matches(raw_len: i32, data: &[u8], magic: [u8; 3]) -> bool {
    raw_len == 3
        && data.len() >= 3
        && data[0] == magic[0]
        && data[1] == magic[1]
        && data[2] == magic[2]
}

/// V1 identity. A rejected bus does not read. The length compare is exact, not truncated.
#[must_use]
pub fn v1_identity(bus_name: &str, raw_len: i32, data: &[u8]) -> bool {
    amd_bus_allowed(bus_name) && magic_matches(raw_len, data, MAGIC_V1)
}

/// V2 identity. V1 magic is also accepted. A rejected bus does not read.
#[must_use]
pub fn v2_identity(bus_name: &str, raw_len: i32, data: &[u8]) -> bool {
    amd_bus_allowed(bus_name)
        && (magic_matches(raw_len, data, MAGIC_V1) || magic_matches(raw_len, data, MAGIC_V2))
}

/// `I2C:` plus the bus name. There is no space after the colon.
#[must_use]
pub fn location(bus_name: &str, address: u8) -> String {
    format!("I2C:{bus_name}, address {address:#04X}")
}

fn rgb(color: Rgb8) -> [u8; 3] {
    [color.r, color.g, color.b]
}

fn write(register: u8, data: [u8; 3]) -> RegWrite {
    RegWrite { register, data }
}

fn low_byte(value: i32) -> u8 {
    value.to_le_bytes()[0]
}

/// V1 LED write register. Index 12 reaches the all-LED register. A larger index writes nothing.
#[must_use]
pub fn v1_led_write_register(led: i32) -> Option<u8> {
    if led > V1_LED_MAX {
        None
    } else {
        Some(low_byte(i32::from(V1_REG_LED_1).wrapping_add(led)))
    }
}

/// V1 LED color read. Every in-range index reads `0x82`.
#[must_use]
pub fn v1_led_read_register(led: i32) -> Option<u8> {
    if led > V1_LED_MAX {
        None
    } else {
        Some(V1_LED_READ_REGISTER)
    }
}

/// V1 all-LED color.
#[must_use]
pub fn v1_all_color(color: Rgb8) -> RegWrite {
    write(V1_REG_LED_ALL, rgb(color))
}

/// V1 mode update.
///
/// Meteor and ripple write the mode color only when it is not black. Sync writes
/// `{1, 0, 1}` and does not write the mode register. Every other mode clears
/// motherboard sync and then writes mode, brightness, and speed.
///
/// # Errors
/// Returns [`PrepareError::Sync`] before a byte is built when sync is requested without the Navi 2 flag.
pub fn v1_mode_writes(
    mode: u8,
    brightness: u8,
    speed: u8,
    mode_color: Option<Rgb8>,
    has_sync: bool,
) -> Result<Vec<RegWrite>, PrepareError> {
    if mode == MODE_SYNC && !has_sync {
        return Err(PrepareError::Sync);
    }
    let mut writes = Vec::new();
    if matches!(mode, MODE_METEOR | MODE_RIPPLE)
        && let Some(color) = mode_color
        && color != Rgb8::new(0, 0, 0)
    {
        writes.push(write(V1_REG_MODE_COLOR, rgb(color)));
    }
    if mode == MODE_SYNC {
        writes.push(write(V1_REG_MB_SYNC, [1, 0, 1]));
    } else {
        writes.push(write(V1_REG_MB_SYNC, [0, 0, 0]));
        writes.push(write(V1_REG_MODE, [mode, brightness, speed]));
    }
    Ok(writes)
}

/// V1 `GetMode`. A non-zero sync byte selects motherboard sync only when `has_sync` is set, and that result is brightness 0 and speed 0.
#[must_use]
pub fn v1_read_mode(sync_byte: u8, mode_bytes: [u8; 3], has_sync: bool) -> (u8, u8, u8) {
    if sync_byte != 0 && has_sync {
        (MODE_SYNC, 0, 0)
    } else {
        (mode_bytes[0], mode_bytes[1], mode_bytes[2])
    }
}

/// V2 sync read. All three bytes must be non-zero.
#[must_use]
pub fn v2_sync_enabled(data: [u8; 3]) -> bool {
    data[0] != 0 && data[1] != 0 && data[2] != 0
}

/// V2 active-mode index. Sync forces index 10. A mode byte of 10 or more keeps `previous`.
#[must_use]
pub const fn v2_active_mode(sync: bool, mode_byte: u8, previous: u8) -> u8 {
    if sync {
        10
    } else if mode_byte < 10 {
        mode_byte
    } else {
        previous
    }
}

/// V2 LED write register. Index 24 or more writes nothing. A negative index still forms a register.
#[must_use]
pub fn v2_led_write_register(led: i32) -> Option<u8> {
    if led >= 24 {
        None
    } else {
        Some(low_byte(i32::from(V2_REG_RGBX).wrapping_add(led)))
    }
}

/// V2 LED read register. Index 24 or more reads LED 0. A negative index does not.
#[must_use]
pub fn v2_led_read_register(led: i32) -> u8 {
    let led = if led >= 24 { 0 } else { led };
    low_byte(i32::from(V2_REG_READ_RGBX).wrapping_add(led))
}

/// V2 mode update. Sync only turns sync on. Every other mode clears sync and then writes the mode bytes.
#[must_use]
pub fn v2_mode_writes(mode: u8, brightness: u8, speed: u8) -> Vec<RegWrite> {
    if mode == MODE_SYNC {
        vec![write(V2_REG_SYNC, [1, 1, 1])]
    } else {
        vec![
            write(V2_REG_SYNC, [0, 0, 0]),
            write(V2_REG_MODE, [mode, brightness, speed]),
        ]
    }
}

/// V2 all-LED color. Both factory registers are written, RGB1 then RGB2.
#[must_use]
pub fn v2_all_color(color: Rgb8) -> [RegWrite; 2] {
    [
        write(V2_REG_RGB1, rgb(color)),
        write(V2_REG_RGB2, rgb(color)),
    ]
}

/// V2 `DeviceUpdateLEDs`.
///
/// One color, or any list whose entries are identical, uses the two all-LED registers.
/// A mixed list must contain 24 colors. Only entries that differ from `previous` are written.
/// A missing previous entry counts as changed.
///
/// # Errors
/// Returns [`PrepareError::Colors`] before a byte is built when the list is empty or mixed and not 24 long.
pub fn v2_color_writes(colors: &[Rgb8], previous: &[Rgb8]) -> Result<Vec<RegWrite>, PrepareError> {
    if colors.is_empty() {
        return Err(PrepareError::Colors);
    }
    let all_same = colors.windows(2).all(|pair| pair[0] == pair[1]);
    if all_same {
        return Ok(v2_all_color(colors[0]).to_vec());
    }
    if colors.len() != V2_LED_COUNT {
        return Err(PrepareError::Colors);
    }
    let mut writes = Vec::new();
    for (index, color) in colors.iter().enumerate() {
        let changed = previous.get(index).is_none_or(|prior| prior != color);
        if changed {
            let register =
                v2_led_write_register(i32::try_from(index).unwrap_or(0)).unwrap_or(V2_REG_RGBX);
            writes.push(write(register, rgb(*color)));
        }
    }
    Ok(writes)
}

/// V2 LED name. Stripe, Hellstone, and Devil numbering starts at 1.
#[must_use]
pub fn v2_led_name(index: usize) -> Option<String> {
    let (zone, number) = match index {
        0..=2 => ("Stripe 1", index + 1),
        3..=5 => ("Stripe 2", index - 2),
        6..=19 => ("Hellstone", index - 5),
        20..=23 => ("Devil", index - 19),
        _ => return None,
    };
    Some(format!("{zone} {number}"))
}

/// Attempt every write. The count includes a register whose transfer failed.
pub fn apply_writes<B: RedDevilBus>(bus: &mut B, address: u8, writes: &[RegWrite]) -> usize {
    let mut attempts = 0usize;
    for write in writes {
        attempts += 1;
        let _ = bus.write_block(address, write.register, &write.data);
    }
    attempts
}

#[cfg(test)]
mod tests {
    use super::{
        ADDRESS, AMD_VENDOR, BRIGHTNESS_MAX, CARDS, COLOR_MODE_SPECIFIC, COLOR_NONE,
        DESCRIPTION_V1, DESCRIPTION_V2, FLAG_AUTOMATIC_SAVE, HELLSTONE_MAP, MAGIC_V1, MAGIC_V2,
        MODE_METEOR, MODE_NEON, MODE_OFF, MODE_RIPPLE, MODE_STATIC, MODE_SYNC, NAVI10,
        POWERCOLOR_SUBVENDOR, PrepareError, SPEED_DEFAULT, SPEED_FASTEST, V1_GAP_MS,
        V1_LED_READ_REGISTER, V1_REG_LED_ALL, V1_REG_MAGIC, V1_REG_MB_SYNC, V1_REG_MODE,
        V1_REG_MODE_COLOR, V1_SPEED_SLOWEST, V2_GAP_MS, V2_LED_COUNT, V2_REG_MODE,
        V2_REG_READ_MAGIC, V2_REG_RGB1, V2_REG_RGB2, V2_REG_RGBX, V2_REG_SYNC, V2_SPEED_SLOWEST,
        VENDOR, apply_writes, location, match_pci, v1_all_color, v1_has_sync, v1_identity,
        v1_led_read_register, v1_led_write_register, v1_mode, v1_mode_writes, v1_read_mode,
        v2_active_mode, v2_all_color, v2_color_writes, v2_identity, v2_led_name,
        v2_led_read_register, v2_led_write_register, v2_mode, v2_mode_writes, v2_sync_enabled,
    };
    use openrustygb_domain::Rgb8;

    #[test]
    fn pci_rows_and_magic_identity() {
        assert_eq!(CARDS.len(), 12);
        assert_eq!(CARDS[0].protocol, super::Protocol::V1);
        assert!(!v1_has_sync(CARDS[0].device));
        assert_eq!(CARDS[0].device, NAVI10);
        assert!(v1_has_sync(CARDS[2].device));
        assert_eq!(CARDS[5].name, CARDS[6].name);
        assert_ne!(CARDS[5].device, CARDS[6].device);
        assert_eq!(CARDS[6].subdevice, CARDS[5].subdevice);
        assert_eq!(CARDS[10].protocol, super::Protocol::V2);
        assert_eq!((CARDS[10].device, CARDS[10].subdevice), (0x7550, 0x2436));
        for (left, row) in CARDS.iter().enumerate() {
            for other in CARDS.iter().skip(left + 1) {
                assert_ne!((row.device, row.subdevice), (other.device, other.subdevice));
            }
        }
        let matched = match_pci(AMD_VENDOR, 0x73AF, POWERCOLOR_SUBVENDOR, 0x2408).unwrap();
        assert_eq!(matched.protocol, super::Protocol::V1);
        assert!(match_pci(0x10DE, 0x731F, POWERCOLOR_SUBVENDOR, 0x2399).is_none());
        assert!(!v1_identity("card", 3, &MAGIC_V1));
        assert!(v1_identity("AMD ADL bus", 3, &MAGIC_V1));
        assert!(!v1_identity("AMD ADL bus", 3, &MAGIC_V2));
        assert!(!v1_identity("AMD ADL bus", 259, &MAGIC_V1));
        assert!(v2_identity("AMDGPU DM i2c OEM bus", 3, &MAGIC_V1));
        assert!(v2_identity(
            "AMDGPU i2c bit bus OEM 0x97 extra",
            3,
            &MAGIC_V2
        ));
        assert!(!v2_identity("xAMD ADL", 3, &MAGIC_V2));
        assert_eq!(V1_REG_MAGIC, 0x90);
        assert_eq!(V2_REG_READ_MAGIC, 0x82);
        assert_eq!(v1_mode("sync-with-motherboard", false), None);
        assert_eq!(
            v1_mode("sync-with-motherboard", true).unwrap().value,
            MODE_SYNC
        );
        assert_eq!(
            v1_mode("meteor", false).unwrap().color_mode,
            COLOR_MODE_SPECIFIC
        );
        assert!(
            v1_mode("breathing", false).unwrap().speed_min
                > v1_mode("breathing", false).unwrap().speed_max
        );
        assert_eq!(
            (V1_SPEED_SLOWEST, SPEED_FASTEST, SPEED_DEFAULT),
            (0x64, 0x00, 0x32)
        );
        let rainbow = v2_mode("secret-rainbow").unwrap();
        assert_eq!(rainbow.value, MODE_NEON);
        assert!(rainbow.speed_min > rainbow.speed_max);
        assert_eq!(V2_SPEED_SLOWEST, 0xFF);
        assert_eq!(v2_mode("sync with motherboard").unwrap().value, MODE_SYNC);
        assert_eq!(v2_mode("custom").unwrap().brightness, BRIGHTNESS_MAX);
        assert_eq!(VENDOR, "PowerColor");
        assert_eq!(DESCRIPTION_V1, "PowerColor Red Devil GPU Device");
        assert_eq!(DESCRIPTION_V2, "PowerColor Red Devil V2 GPU Device");
        assert_eq!(location("bus", ADDRESS), "I2C:bus, address 0x22");
        assert_eq!(v2_led_name(0).as_deref(), Some("Stripe 1 1"));
        assert_eq!(v2_led_name(5).as_deref(), Some("Stripe 2 3"));
        assert_eq!(v2_led_name(6).as_deref(), Some("Hellstone 1"));
        assert_eq!(v2_led_name(23).as_deref(), Some("Devil 4"));
        assert_eq!(HELLSTONE_MAP[1], [13, 12, 11, 10, 9, 8, 7]);
        assert!(v2_led_name(24).is_none());
        assert_eq!(v1_mode("off", true).unwrap().flags, FLAG_AUTOMATIC_SAVE);
        assert_eq!(v2_mode("off").unwrap().color_mode, COLOR_NONE);
        assert_eq!((V1_GAP_MS, V2_GAP_MS), (32, 50));
    }

    #[test]
    fn mode_bytes_keep_sync_and_duplicate_all_write() {
        assert_eq!(v1_led_read_register(0), Some(V1_LED_READ_REGISTER));
        assert_eq!(v1_led_read_register(12), Some(V1_LED_READ_REGISTER));
        assert_eq!(v1_led_read_register(13), None);
        assert_eq!(v1_led_write_register(11), Some(0x0D));
        assert_eq!(v1_led_write_register(12), Some(V1_REG_LED_ALL));
        assert_eq!(v1_led_write_register(13), None);
        assert_eq!(v1_led_write_register(-1), Some(0x01));
        let red = Rgb8::new(1, 2, 3);
        assert_eq!(v1_all_color(red).data, [1, 2, 3]);
        let meteor = v1_mode_writes(MODE_METEOR, 9, 0x64, Some(red), true).unwrap();
        assert_eq!(meteor[0].register, V1_REG_MODE_COLOR);
        assert_eq!(meteor[1].data, [0, 0, 0]);
        assert_eq!(meteor[1].register, V1_REG_MB_SYNC);
        assert_eq!(
            meteor[2],
            super::RegWrite {
                register: V1_REG_MODE,
                data: [MODE_METEOR, 9, 0x64]
            }
        );
        let skipped = v1_mode_writes(MODE_RIPPLE, 1, 2, Some(Rgb8::new(0, 0, 0)), false).unwrap();
        assert_eq!(skipped[0].register, V1_REG_MB_SYNC);
        assert_eq!(skipped.len(), 2);
        let sync = v1_mode_writes(MODE_SYNC, 9, 9, Some(red), true).unwrap();
        assert_eq!(
            sync,
            vec![super::RegWrite {
                register: V1_REG_MB_SYNC,
                data: [1, 0, 1]
            }]
        );
        assert_eq!(
            v1_mode_writes(MODE_SYNC, 0, 0, None, false),
            Err(PrepareError::Sync)
        );
        assert_eq!(
            v1_read_mode(1, [MODE_STATIC, 4, 5], true),
            (MODE_SYNC, 0, 0)
        );
        assert_eq!(
            v1_read_mode(1, [MODE_STATIC, 4, 5], false),
            (MODE_STATIC, 4, 5)
        );
        assert_eq!(v1_read_mode(0, [MODE_OFF, 0, 0], true), (MODE_OFF, 0, 0));
        assert!(!v2_sync_enabled([1, 1, 0]));
        assert!(v2_sync_enabled([2, 3, 4]));
        assert_eq!(v2_active_mode(true, MODE_STATIC, 0), 10);
        assert_eq!(v2_active_mode(false, 9, 0), 9);
        assert_eq!(v2_active_mode(false, 10, 3), 3);
        let sync_mode = v2_mode_writes(MODE_SYNC, 9, 9);
        assert_eq!(sync_mode.len(), 1);
        assert_eq!(sync_mode[0].data, [1, 1, 1]);
        let breathing = v2_mode_writes(MODE_STATIC, 8, 0x32);
        assert_eq!(breathing[0].register, V2_REG_SYNC);
        assert_eq!(breathing[0].data, [0, 0, 0]);
        assert_eq!(breathing[1].register, V2_REG_MODE);
        assert_eq!(breathing[1].data, [MODE_STATIC, 8, 0x32]);
        let all = v2_all_color(red);
        assert_eq!(all[0].register, V2_REG_RGB1);
        assert_eq!(all[1].register, V2_REG_RGB2);
        let same = v2_color_writes(&[red, red], &[]).unwrap();
        assert_eq!(same.len(), 2);
        let mut mixed = vec![red; V2_LED_COUNT];
        mixed[3] = Rgb8::new(9, 9, 9);
        let previous = vec![red; V2_LED_COUNT];
        let changed = v2_color_writes(&mixed, &previous).unwrap();
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].register, V2_REG_RGBX + 3);
        assert_eq!(v2_color_writes(&[], &[]), Err(PrepareError::Colors));
        assert_eq!(
            v2_color_writes(&[red, Rgb8::new(0, 0, 1)], &[]),
            Err(PrepareError::Colors)
        );
        assert_eq!(v2_led_write_register(24), None);
        assert_eq!(v2_led_write_register(-1), Some(0x0F));
        assert_eq!(v2_led_read_register(24), 0x90);
        assert_eq!(v2_led_read_register(-1), 0x8F);
    }

    #[test]
    fn failed_register_still_attempts_the_rest() {
        let writes = v2_mode_writes(MODE_STATIC, 1, 2);
        let mut bus = Bus {
            fail: true,
            count: 0,
        };
        assert_eq!(apply_writes(&mut bus, ADDRESS, &writes), 2);
        assert_eq!(bus.count, 2);
        let colors = v2_color_writes(&[Rgb8::new(1, 2, 3)], &[]).unwrap();
        assert_eq!(apply_writes(&mut bus, ADDRESS, &colors), 2);
        assert_eq!(bus.count, 4);
    }

    struct Bus {
        fail: bool,
        count: usize,
    }

    impl super::RedDevilBus for Bus {
        type Error = &'static str;

        fn write_block(
            &mut self,
            address: u8,
            _register: u8,
            data: &[u8; 3],
        ) -> Result<(), Self::Error> {
            assert_eq!(address, ADDRESS);
            assert_eq!(data.len(), 3);
            self.count += 1;
            if self.fail { Err("nack") } else { Ok(()) }
        }
    }
}
