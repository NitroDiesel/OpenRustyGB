//! Gigabyte RGB Fusion 2 GPU lighting (native `GigabyteRGBFusion2GPUController`).
//!
//! Detection may write an `AB` block and then read four bytes. AMD GPUs skip
//! that probe unless the bus name starts with a known AMD GPU `I2C` name.
//! Lighting commands are raw `I2C` blocks. This crate does not open `I2C`.

#![forbid(unsafe_code)]

mod detectors;

pub use detectors::{DETECTORS, Detector};

use std::fmt;

use openrustygb_domain::Rgb8;

/// AMD GPU PCI vendor. Other vendors skip the bus-name gate.
pub const AMD_GPU_VENDOR: u16 = 0x1002;
/// Gigabyte subsystem vendor on every detector row.
pub const GIGABYTE_SUBSYSTEM: u16 = 0x1458;
/// Zones created by the RGB controller. Names are `GPU zone 1` through `GPU zone 5`.
pub const ZONE_COUNT: usize = 5;
/// Product vendor string.
pub const VENDOR: &str = "Gigabyte";
/// Device description.
pub const DESCRIPTION: &str = "Gigabyte RGB Fusion 2 GPU Device";
/// Constructor leaves `active_mode` at Direct.
pub const ACTIVE_MODE: usize = 0;

/// Static, labeled Direct.
pub const MODE_STATIC: u8 = 0x01;
/// Breathing, labeled Pulse. Brightness on the wire is forced to `0x63`.
pub const MODE_BREATHING: u8 = 0x02;
/// Color cycle. One mode block and no color block.
pub const MODE_COLOR_CYCLE: u8 = 0x03;
/// Flashing, labeled Flash.
pub const MODE_FLASHING: u8 = 0x04;
/// Gradient. Mystery flag `0x08`.
pub const MODE_GRADIENT: u8 = 0x05;
/// Color shift.
pub const MODE_COLOR_SHIFT: u8 = 0x06;
/// Wave.
pub const MODE_WAVE: u8 = 0x07;
/// Dual flashing, labeled Double Flash.
pub const MODE_DUAL_FLASHING: u8 = 0x08;
/// Tricolor. Mystery flag `0x08`.
pub const MODE_TRICOLOR: u8 = 0x0B;

/// Slowest speed.
pub const SPEED_SLOWEST: u8 = 0x00;
/// Default speed.
pub const SPEED_NORMAL: u8 = 0x02;
/// Fastest speed.
pub const SPEED_FASTEST: u8 = 0x05;
/// Brightness minimum.
pub const BRIGHTNESS_MIN: u8 = 0x00;
/// Brightness maximum. Pulse writes this even when the caller passes another value.
pub const BRIGHTNESS_MAX: u8 = 0x63;

/// `OpenRGB` `MODE_FLAG_HAS_SPEED`.
pub const FLAG_HAS_SPEED: u32 = 1 << 0;
/// `OpenRGB` `MODE_FLAG_HAS_BRIGHTNESS`.
pub const FLAG_HAS_BRIGHTNESS: u32 = 1 << 4;
/// `OpenRGB` `MODE_FLAG_HAS_PER_LED_COLOR`.
pub const FLAG_HAS_PER_LED_COLOR: u32 = 1 << 5;
/// `OpenRGB` `MODE_FLAG_HAS_MODE_SPECIFIC_COLOR`.
pub const FLAG_HAS_MODE_SPECIFIC_COLOR: u32 = 1 << 6;
/// `OpenRGB` `MODE_FLAG_MANUAL_SAVE`.
pub const FLAG_MANUAL_SAVE: u32 = 1 << 8;

const MODE_REGISTER: u8 = 0x88;
const COLOR_REGISTER: u8 = 0x40;
const LEFT_MID_REGISTER: u8 = 0xB0;
const RIGHT_REGISTER: u8 = 0xB1;
const BANK_BASE: u8 = 0xB0;

const AMD_BUS_PREFIXES: [&str; 3] = [
    "AMD ADL",
    "AMDGPU DM i2c OEM bus",
    "AMDGPU i2c bit bus OEM 0x97",
];

/// Saved zone colors. Native leaves this array uninitialized. This crate starts at black.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FusionState {
    /// Colors last stored for zones 0 through 3. Zone 4 is not stored.
    pub zone_color: [Rgb8; 4],
}

impl Default for FusionState {
    fn default() -> Self {
        Self {
            zone_color: [Rgb8::BLACK; 4],
        }
    }
}

/// UI mode metadata.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ModeSpec {
    /// UI name.
    pub name: &'static str,
    /// Wire mode.
    pub value: u8,
    /// Mode flags.
    pub flags: u32,
    /// Speed minimum.
    pub speed_min: u8,
    /// Speed default. Direct leaves this at 0.
    pub speed: u8,
    /// Speed maximum.
    pub speed_max: u8,
    /// Brightness minimum.
    pub brightness_min: u8,
    /// Brightness default.
    pub brightness: u8,
    /// Brightness maximum.
    pub brightness_max: u8,
    /// Minimum mode-color count. Zero when the mode is not mode-specific.
    pub colors_min: u8,
    /// Maximum mode-color count.
    pub colors_max: u8,
}

/// Rejected before any block is built.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// `DeviceUpdateLEDs` needs one color for each of the five zones.
    ZoneColors,
    /// Color Shift needs 1 through 8 mode colors. Tricolor needs 1 through 3.
    ModeColors,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ZoneColors => "Gigabyte Fusion 2 GPU update needs five zone colors",
            Self::ModeColors => "Gigabyte Fusion 2 GPU mode colors are outside the native range",
        })
    }
}

impl std::error::Error for PrepareError {}

/// Raw `I2C` block bus.
pub trait FusionBus {
    /// Transport error. A failed block does not stop later blocks.
    type Error: Send + Sync + 'static;

    /// Write one 8-byte block.
    ///
    /// # Errors
    /// Returns the bus error. Packet apply keeps going.
    fn write_block(&mut self, address: u8, data: &[u8; 8]) -> Result<(), Self::Error>;

    /// Read a block. Identity asks for four bytes.
    ///
    /// # Errors
    /// Returns the bus error. Identity then fails after the write already ran.
    fn read_block(&mut self, address: u8, length: u8) -> Result<Vec<u8>, Self::Error>;
}

const fn mode_row(
    name: &'static str,
    value: u8,
    flags: u32,
    speed: u8,
    speed_max: u8,
    colors_min: u8,
    colors_max: u8,
) -> ModeSpec {
    ModeSpec {
        name,
        value,
        flags,
        speed_min: SPEED_SLOWEST,
        speed,
        speed_max,
        brightness_min: BRIGHTNESS_MIN,
        brightness: BRIGHTNESS_MAX,
        brightness_max: BRIGHTNESS_MAX,
        colors_min,
        colors_max,
    }
}

/// UI modes in registration order.
pub const MODES: [ModeSpec; 9] = [
    mode_row(
        "Direct",
        MODE_STATIC,
        FLAG_HAS_PER_LED_COLOR | FLAG_HAS_BRIGHTNESS | FLAG_MANUAL_SAVE,
        0,
        0,
        0,
        0,
    ),
    mode_row(
        "Pulse",
        MODE_BREATHING,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR | FLAG_MANUAL_SAVE,
        SPEED_NORMAL,
        SPEED_FASTEST,
        0,
        0,
    ),
    mode_row(
        "Flash",
        MODE_FLASHING,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR | FLAG_HAS_BRIGHTNESS | FLAG_MANUAL_SAVE,
        SPEED_NORMAL,
        SPEED_FASTEST,
        0,
        0,
    ),
    mode_row(
        "Double Flash",
        MODE_DUAL_FLASHING,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR | FLAG_HAS_BRIGHTNESS | FLAG_MANUAL_SAVE,
        SPEED_NORMAL,
        SPEED_FASTEST,
        0,
        0,
    ),
    mode_row(
        "Color Cycle",
        MODE_COLOR_CYCLE,
        FLAG_HAS_SPEED | FLAG_HAS_BRIGHTNESS,
        SPEED_NORMAL,
        SPEED_FASTEST,
        0,
        0,
    ),
    mode_row(
        "Gradient",
        MODE_GRADIENT,
        FLAG_HAS_SPEED | FLAG_HAS_PER_LED_COLOR | FLAG_HAS_BRIGHTNESS | FLAG_MANUAL_SAVE,
        SPEED_NORMAL,
        SPEED_FASTEST,
        0,
        0,
    ),
    mode_row(
        "Wave",
        MODE_WAVE,
        FLAG_HAS_SPEED | FLAG_HAS_BRIGHTNESS | FLAG_MANUAL_SAVE,
        SPEED_NORMAL,
        SPEED_FASTEST,
        0,
        0,
    ),
    mode_row(
        "Color Shift",
        MODE_COLOR_SHIFT,
        FLAG_HAS_SPEED | FLAG_HAS_MODE_SPECIFIC_COLOR | FLAG_HAS_BRIGHTNESS | FLAG_MANUAL_SAVE,
        SPEED_NORMAL,
        SPEED_FASTEST,
        1,
        8,
    ),
    mode_row(
        "Tricolor",
        MODE_TRICOLOR,
        FLAG_HAS_SPEED | FLAG_HAS_MODE_SPECIFIC_COLOR | FLAG_HAS_BRIGHTNESS | FLAG_MANUAL_SAVE,
        SPEED_NORMAL,
        SPEED_FASTEST,
        1,
        3,
    ),
];

/// Zone label. The LED uses the same string.
#[must_use]
pub fn zone_name(index: usize) -> String {
    format!("GPU zone {}", index + 1)
}

/// CLI mode name.
#[must_use]
pub fn mode_from_name(name: &str) -> Option<u8> {
    match name {
        "direct" => Some(MODE_STATIC),
        "pulse" => Some(MODE_BREATHING),
        "flash" => Some(MODE_FLASHING),
        "double-flash" => Some(MODE_DUAL_FLASHING),
        "color-cycle" => Some(MODE_COLOR_CYCLE),
        "gradient" => Some(MODE_GRADIENT),
        "wave" => Some(MODE_WAVE),
        "color-shift" => Some(MODE_COLOR_SHIFT),
        "tricolor" => Some(MODE_TRICOLOR),
        _ => None,
    }
}

/// Every detector row for this PCI 4-tuple, in registration order.
#[must_use]
pub fn match_detectors(
    vendor: u16,
    device: u16,
    subsystem_vendor: u16,
    subsystem_device: u16,
) -> Vec<&'static Detector> {
    DETECTORS
        .iter()
        .filter(|row| {
            row.vendor == vendor
                && row.device == device
                && row.subsystem_vendor == subsystem_vendor
                && row.subsystem_device == subsystem_device
        })
        .collect()
}

/// `true` when `device_name` starts with a recognized AMD GPU `I2C` bus name.
#[must_use]
pub fn amd_gpu_bus(device_name: &str) -> bool {
    AMD_BUS_PREFIXES
        .iter()
        .any(|prefix| device_name.starts_with(prefix))
}

/// AMD vendor on any other bus name does not reach the identity write.
#[must_use]
pub fn identity_bus_allowed(vendor: u16, device_name: &str) -> bool {
    vendor != AMD_GPU_VENDOR || amd_gpu_bus(device_name)
}

/// Identity write. The read must start with `AB`.
#[must_use]
pub fn identity_write() -> [u8; 8] {
    [0xAB, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
}

/// `SaveConfig`.
#[must_use]
pub fn save_config() -> [u8; 8] {
    [0xAA, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
}

/// Run the native identity probe.
///
/// # Errors
/// This function does not return a bus error. A failed write still reads.
pub fn identity_present<B: FusionBus>(
    bus: &mut B,
    address: u8,
    vendor: u16,
    device_name: &str,
) -> bool {
    if !identity_bus_allowed(vendor, device_name) {
        return false;
    }
    let _ = bus.write_block(address, &identity_write());
    match bus.read_block(address, 4) {
        Ok(bytes) => bytes.first().copied() == Some(0xAB),
        Err(_) => false,
    }
}

/// `SetZone` for one zone. Unknown modes produce no blocks.
///
/// Color Shift and Tricolor read eight color slots. Slots the caller does not
/// provide are black. Native Tricolor leaves those slots uninitialized.
pub fn set_zone(
    state: &mut FusionState,
    zone: u8,
    mode: u8,
    colors: &[Rgb8],
    speed: u8,
    brightness: u8,
    color_count: u8,
) -> Vec<[u8; 8]> {
    match mode {
        MODE_STATIC | MODE_FLASHING | MODE_DUAL_FLASHING | MODE_WAVE => {
            set_mode(state, zone, mode, colors, speed, brightness, 0x00)
        }
        MODE_BREATHING => set_mode(state, zone, mode, colors, speed, BRIGHTNESS_MAX, 0x00),
        MODE_COLOR_CYCLE => vec![mode_packet(zone, mode, speed, brightness, 0x00)],
        MODE_GRADIENT => set_mode(state, zone, mode, colors, speed, brightness, 0x08),
        MODE_COLOR_SHIFT => shift_packets(zone, mode, colors, speed, brightness, color_count),
        MODE_TRICOLOR => shift_packets(zone, mode, colors, speed, brightness, 0x08),
        _ => Vec::new(),
    }
}

/// `DeviceUpdateLEDs`. Five zone colors are required for every mode.
///
/// # Errors
/// A short zone list, or a mode-color list outside the UI range, is rejected first.
pub fn update_leds(
    state: &mut FusionState,
    mode: u8,
    zone_colors: &[Rgb8],
    mode_colors: &[Rgb8],
    speed: u8,
    brightness: u8,
) -> Result<Vec<[u8; 8]>, PrepareError> {
    if zone_colors.len() != ZONE_COUNT {
        return Err(PrepareError::ZoneColors);
    }
    if !mode_color_count_ok(mode, mode_colors.len()) {
        return Err(PrepareError::ModeColors);
    }
    let mut blocks = Vec::new();
    for zone in 0..ZONE_COUNT {
        let source = if mode_specific(mode) {
            mode_colors
        } else {
            &zone_colors[zone..=zone]
        };
        let count = u8::try_from(mode_colors.len()).unwrap_or(u8::MAX);
        blocks.extend(set_zone(
            state,
            u8::try_from(zone).unwrap_or(u8::MAX),
            mode,
            source,
            speed,
            brightness,
            count,
        ));
    }
    Ok(blocks)
}

/// Apply every block. A failed write does not stop the later blocks.
pub fn apply_blocks<B: FusionBus>(bus: &mut B, address: u8, blocks: &[[u8; 8]]) -> usize {
    let mut attempts = 0;
    for block in blocks {
        let _ = bus.write_block(address, block);
        attempts += 1;
    }
    attempts
}

fn mode_specific(mode: u8) -> bool {
    matches!(mode, MODE_COLOR_SHIFT | MODE_TRICOLOR)
}

fn mode_color_count_ok(mode: u8, count: usize) -> bool {
    match mode {
        MODE_COLOR_SHIFT => (1..=8).contains(&count),
        MODE_TRICOLOR => (1..=3).contains(&count),
        _ => true,
    }
}

fn mode_packet(zone: u8, mode: u8, speed: u8, brightness: u8, mystery: u8) -> [u8; 8] {
    [
        MODE_REGISTER,
        mode,
        speed,
        brightness,
        mystery,
        zone.wrapping_add(1),
        0x00,
        0x00,
    ]
}

fn set_mode(
    state: &mut FusionState,
    zone: u8,
    mode: u8,
    colors: &[Rgb8],
    speed: u8,
    brightness: u8,
    mystery: u8,
) -> Vec<[u8; 8]> {
    let primary = colors.first().copied().unwrap_or(Rgb8::BLACK);
    if zone < 4 {
        state.zone_color[usize::from(zone)] = primary;
    }
    vec![
        mode_packet(zone, mode, speed, brightness, mystery),
        color_packet(state, zone, mode, primary),
    ]
}

fn color_packet(state: &FusionState, zone: u8, mode: u8, primary: Rgb8) -> [u8; 8] {
    let mut packet = [0; 8];
    match zone {
        0 | 1 => {
            packet[0] = LEFT_MID_REGISTER;
            packet[1] = mode;
            write_rgb(&mut packet, 2, state.zone_color[0]);
            write_rgb(&mut packet, 5, state.zone_color[1]);
        }
        2 => {
            packet[0] = RIGHT_REGISTER;
            packet[1] = mode;
            write_rgb(&mut packet, 2, state.zone_color[2]);
        }
        _ => {
            packet[0] = COLOR_REGISTER;
            write_rgb(&mut packet, 1, primary);
            packet[4] = zone.wrapping_add(1);
        }
    }
    packet
}

fn shift_packets(
    zone: u8,
    mode: u8,
    colors: &[Rgb8],
    speed: u8,
    brightness: u8,
    mystery: u8,
) -> Vec<[u8; 8]> {
    let mut blocks = vec![mode_packet(zone, mode, speed, brightness, mystery)];
    let base = BANK_BASE.wrapping_add(zone.wrapping_mul(4));
    for bank in 0..4 {
        let mut packet = [0; 8];
        packet[0] = base.wrapping_add(bank);
        packet[1] = mode;
        write_rgb(&mut packet, 2, color_at(colors, usize::from(bank) * 2));
        write_rgb(&mut packet, 5, color_at(colors, usize::from(bank) * 2 + 1));
        blocks.push(packet);
    }
    blocks
}

fn color_at(colors: &[Rgb8], index: usize) -> Rgb8 {
    colors.get(index).copied().unwrap_or(Rgb8::BLACK)
}

fn write_rgb(packet: &mut [u8; 8], offset: usize, color: Rgb8) {
    packet[offset] = color.r;
    packet[offset + 1] = color.g;
    packet[offset + 2] = color.b;
}

#[cfg(test)]
mod tests {
    use super::{
        ACTIVE_MODE, AMD_GPU_VENDOR, BRIGHTNESS_MAX, DESCRIPTION, DETECTORS, FLAG_HAS_BRIGHTNESS,
        FLAG_MANUAL_SAVE, FusionBus, FusionState, GIGABYTE_SUBSYSTEM, MODE_BREATHING,
        MODE_COLOR_CYCLE, MODE_COLOR_SHIFT, MODE_GRADIENT, MODE_STATIC, MODE_TRICOLOR, MODE_WAVE,
        MODES, SPEED_NORMAL, VENDOR, ZONE_COUNT, amd_gpu_bus, apply_blocks, identity_present,
        match_detectors, mode_from_name, save_config, set_zone, update_leds, zone_name,
    };

    use openrustygb_domain::Rgb8;

    fn color(red: u8, green: u8, blue: u8) -> Rgb8 {
        Rgb8::new(red, green, blue)
    }

    fn five() -> [Rgb8; 5] {
        [
            color(0x11, 0, 0),
            color(0, 0x22, 0),
            color(0, 0, 0x33),
            color(0x44, 0, 0),
            color(0, 0x55, 0),
        ]
    }

    #[test]
    fn detectors_and_identity_keep_the_amd_gate() {
        assert_eq!(DETECTORS.len(), 104);
        assert!(
            DETECTORS
                .iter()
                .all(|row| row.subsystem_vendor == GIGABYTE_SUBSYSTEM)
        );
        assert_eq!(DETECTORS[0].name, "Gigabyte AORUS GeForce RTX 2060 SUPER");
        assert_eq!(DETECTORS[0].address, 0x50);
        assert_eq!(
            match_detectors(0x1002, 0x7550, 0x1458, 0x242E)[0].name,
            "Gigabyte Radeon RX 9070 GRE GAMING OC 12G"
        );
        let dup = match_detectors(0x10DE, 0x2489, 0x1458, 0x405A);
        assert_eq!(dup.len(), 2);
        assert_eq!(dup[0].address, 0x32);
        assert_eq!(dup[1].address, 0x62);
        assert!(dup[0].name.contains("Rev 2"));
        assert_eq!(match_detectors(0x10DE, 0x0001, 0x1458, 0x0001).len(), 0);
        assert!(amd_gpu_bus("AMD ADL bus 1"));
        assert!(amd_gpu_bus("AMDGPU DM i2c OEM bus"));
        assert!(!amd_gpu_bus("not AMD ADL"));
        assert_eq!(VENDOR, "Gigabyte");
        assert_eq!(DESCRIPTION, "Gigabyte RGB Fusion 2 GPU Device");
        assert_eq!(ACTIVE_MODE, 0);
        assert_eq!(ZONE_COUNT, 5);
        assert_eq!(zone_name(0), "GPU zone 1");
        assert_eq!(zone_name(4), "GPU zone 5");
        assert_eq!(MODES[0].speed, 0);
        assert_eq!(MODES[1].flags & FLAG_HAS_BRIGHTNESS, 0);
        assert_eq!(MODES[4].flags & FLAG_MANUAL_SAVE, 0);
        assert_eq!(MODES[4].speed, SPEED_NORMAL);
        assert_eq!(mode_from_name("pulse"), Some(MODE_BREATHING));
        assert_eq!(mode_from_name("breathing"), None);
        assert_eq!(save_config()[0], 0xAA);

        let mut nvidia = Bus {
            read: Some(vec![0xAB, 0x11, 0x52, 0x03]),
            ..Bus::default()
        };
        assert!(identity_present(&mut nvidia, 0x50, 0x10DE, "NVIDIA"));
        assert_eq!(nvidia.writes.len(), 1);
        assert_eq!(nvidia.writes[0][0], 0xAB);
        assert_eq!(nvidia.read_lengths, vec![4]);

        let mut quiet = Bus::default();
        assert!(!identity_present(
            &mut quiet,
            0x62,
            AMD_GPU_VENDOR,
            "AMDGPU SMU"
        ));
        assert_eq!(quiet.writes.len(), 0);
        assert_eq!(quiet.read_lengths, []);

        let mut named = Bus {
            read: Some(vec![0x00, 0x00, 0x00, 0x00]),
            ..Bus::default()
        };
        assert!(!identity_present(
            &mut named,
            0x55,
            AMD_GPU_VENDOR,
            "AMDGPU DM i2c OEM bus 3"
        ));
        assert_eq!(named.writes.len(), 1);

        let mut failed = Bus {
            write_err: true,
            ..Bus::default()
        };
        assert!(!identity_present(&mut failed, 0x70, 0x10DE, ""));
        assert_eq!(failed.writes.len(), 1);
        assert_eq!(failed.read_lengths, vec![4]);
    }

    #[test]
    fn zone_packets_keep_stored_colors_and_mode_quirks() {
        let zones = five();
        let mut state = FusionState::default();
        let direct = update_leds(&mut state, MODE_STATIC, &zones, &[], 0x07, 0x10).unwrap();
        assert_eq!(direct.len(), 10);
        assert_eq!(
            direct[0],
            [0x88, MODE_STATIC, 0x07, 0x10, 0x00, 0x01, 0x00, 0x00]
        );
        assert_eq!(direct[1][0], 0xB0);
        assert_eq!(direct[1][2], 0x11);
        assert_eq!(direct[1][5], 0x00);
        assert_eq!(direct[3][0], 0xB0);
        assert_eq!(direct[3][2], 0x11);
        assert_eq!(direct[3][6], 0x22);
        assert_eq!(direct[5][0], 0xB1);
        assert_eq!(direct[5][4], 0x33);
        assert_eq!(direct[7], [0x40, 0x44, 0x00, 0x00, 0x04, 0x00, 0x00, 0x00]);
        assert_eq!(direct[9][0], 0x40);
        assert_eq!(direct[9][4], 0x05);
        assert_eq!(state.zone_color[0], zones[0]);
        assert_eq!(state.zone_color[3], zones[3]);

        let mut pulse_state = FusionState::default();
        let pulse = update_leds(&mut pulse_state, MODE_BREATHING, &zones, &[], 0x02, 0x01).unwrap();
        assert_eq!(pulse[0][3], BRIGHTNESS_MAX);

        let mut cycle_state = FusionState {
            zone_color: [color(9, 9, 9); 4],
        };
        let cycle =
            update_leds(&mut cycle_state, MODE_COLOR_CYCLE, &zones, &[], 0x02, 0x20).unwrap();
        assert_eq!(cycle.len(), 5);
        assert!(cycle.iter().all(|block| block[0] == 0x88));
        assert_eq!(cycle_state.zone_color[0], color(9, 9, 9));

        let mut gradient_state = FusionState::default();
        let gradient =
            update_leds(&mut gradient_state, MODE_GRADIENT, &zones, &[], 0x05, 0x04).unwrap();
        assert_eq!(gradient[0][4], 0x08);

        let shift_colors = [color(1, 2, 3), color(4, 5, 6)];
        let mut shift_state = FusionState {
            zone_color: [color(7, 7, 7); 4],
        };
        let shift = update_leds(
            &mut shift_state,
            MODE_COLOR_SHIFT,
            &zones,
            &shift_colors,
            0x02,
            0x10,
        )
        .unwrap();
        assert_eq!(shift.len(), 25);
        assert_eq!(shift[0][4], 0x02);
        assert_eq!(shift[1][0], 0xB0);
        assert_eq!(shift[1][2], 0x01);
        assert_eq!(shift[1][5], 0x04);
        assert_eq!(shift[2][2], 0x00);
        assert_eq!(shift[6][0], 0xB4);
        assert_eq!(shift_state.zone_color[0], color(7, 7, 7));

        let mut tri_state = FusionState::default();
        let tri = set_zone(
            &mut tri_state,
            2,
            MODE_TRICOLOR,
            &[color(8, 0, 0)],
            1,
            2,
            99,
        );
        assert_eq!(tri[0][4], 0x08);
        assert_eq!(tri[1][0], 0xB8);
        assert_eq!(tri_state.zone_color[2], Rgb8::BLACK);

        let mut wave_state = FusionState::default();
        let wave = update_leds(&mut wave_state, MODE_WAVE, &zones, &[], 0x01, 0x02).unwrap();
        assert_eq!(wave[1][2], 0x11);
        assert_eq!(
            update_leds(&mut wave_state, MODE_STATIC, &zones[..4], &[], 0, 0),
            Err(super::PrepareError::ZoneColors)
        );
        assert_eq!(
            update_leds(&mut wave_state, MODE_COLOR_SHIFT, &zones, &[], 0, 0),
            Err(super::PrepareError::ModeColors)
        );
        assert_eq!(
            update_leds(
                &mut wave_state,
                MODE_TRICOLOR,
                &zones,
                &[color(1, 1, 1); 4],
                0,
                0
            ),
            Err(super::PrepareError::ModeColors)
        );
        let mut unknown = FusionState {
            zone_color: [color(1, 2, 3); 4],
        };
        let none = update_leds(&mut unknown, 0x7F, &zones, &[], 0, 0).unwrap();
        assert_eq!(none.len(), 0);
        assert_eq!(unknown.zone_color[0], color(1, 2, 3));
    }

    #[derive(Default)]
    struct Bus {
        write_err: bool,
        read: Option<Vec<u8>>,
        writes: Vec<[u8; 8]>,
        read_lengths: Vec<u8>,
    }

    impl FusionBus for Bus {
        type Error = &'static str;

        fn write_block(&mut self, _address: u8, data: &[u8; 8]) -> Result<(), Self::Error> {
            self.writes.push(*data);
            if self.write_err { Err("nack") } else { Ok(()) }
        }

        fn read_block(&mut self, _address: u8, length: u8) -> Result<Vec<u8>, Self::Error> {
            self.read_lengths.push(length);
            self.read.clone().ok_or("nack")
        }
    }

    #[test]
    fn failed_blocks_still_continue() {
        let mut state = FusionState::default();
        let blocks = update_leds(&mut state, MODE_STATIC, &five(), &[], 0, 1).unwrap();
        let mut bus = Bus {
            write_err: true,
            ..Bus::default()
        };
        let attempts = apply_blocks(&mut bus, 0x71, &blocks);
        assert_eq!(attempts, blocks.len());
        assert_eq!(bus.writes.len(), blocks.len());
        assert_eq!(bus.writes[0][0], 0x88);
        assert_eq!(bus.writes.last().unwrap()[0], 0x40);
    }
}
