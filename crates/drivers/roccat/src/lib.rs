//! Roccat and Turtle Beach HID devices (native `RoccatController`).
//!
//! Vulcan keyboards pair a control interface with a separate LED interface.
//! This crate records that pairing and the color packets. It does not open HID.

#![forbid(unsafe_code)]

pub mod direct;

/// The four-LED XTD and 69-key Mini need their own LED maps.
/// Keep these endpoints out of the standard family writer.
pub const DEDICATED_LIGHTING: &[(openrustygb_driver_api::HidDeviceMatch, &str)] = &[
    (
        openrustygb_driver_api::HidDeviceMatch {
            vendor_id: ROCCAT_VID,
            product_id: 0x2E22,
            interface_number: Some(0),
            usage_page: Some(0x000B),
            usage: Some(0),
        },
        "Roccat Kone XTD",
    ),
    (
        openrustygb_driver_api::HidDeviceMatch {
            vendor_id: ROCCAT_VID,
            product_id: 0x2F09,
            interface_number: Some(1),
            usage_page: Some(0xFF01),
            usage: None,
        },
        "Roccat Vulcan II Mini",
    ),
];

use std::fmt;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::HidEndpointInfo;

/// Roccat vendor.
pub const ROCCAT_VID: u16 = 0x1E7D;
/// Turtle Beach vendor used by Vulcan II keyboards.
pub const TURTLE_BEACH_VID: u16 = 0x10F5;

/// One compiled `REGISTER_HID_DETECTOR` row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Detector {
    /// Detector name.
    pub name: &'static str,
    /// USB vendor.
    pub vendor: u16,
    /// USB product.
    pub product: u16,
    /// HID interface.
    pub interface: i32,
    /// Usage page.
    pub usage_page: u16,
    /// Usage. `REGISTER_HID_DETECTOR_IP` rows leave this unset.
    pub usage: Option<u16>,
    /// Device family used by the color commands.
    pub kind: Kind,
}

/// Which packet builder applies.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Horde Aimo keyboard.
    Horde,
    /// Vulcan, Magma, Pyro, and Turtle Beach Vulcan keyboards.
    Vulcan,
    /// Burst Core. One LED.
    BurstCore,
    /// Burst Pro. Two LEDs.
    BurstPro,
    /// Burst Pro Air.
    BurstProAir,
    /// Kone Aimo and Kone Aimo 16K.
    KoneAimo,
    /// Kone Pro.
    KonePro,
    /// Kone Pro Air, wireless or wired.
    KoneProAir,
    /// Kone XP.
    KoneXp,
    /// Kova.
    Kova,
    /// Sense Aimo mat.
    Sense,
    /// Elo 7.1 headset.
    Elo,
}

/// Control and LED interfaces for one Vulcan keyboard.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VulcanLink {
    /// LED interface number.
    pub led_interface: i32,
    /// LED usage page.
    pub led_page: u16,
    /// Control interface number.
    pub ctrl_interface: i32,
    /// Control usage page.
    pub ctrl_page: u16,
}

/// One Vulcan LED. `value` is the hardware index.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VulcanLed {
    /// Hardware LED index.
    pub index: u32,
    /// Color.
    pub color: Rgb8,
}

/// Rejected before a packet byte is returned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareError {
    /// Color count does not match the device.
    ColorCount,
    /// Profile buffer is not 28 bytes.
    Profile,
    /// A Vulcan LED index does not fit in the packet.
    Index,
}

impl fmt::Display for PrepareError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ColorCount => "Roccat color count does not match the device",
            Self::Profile => "Roccat Kova profile must be 28 bytes",
            Self::Index => "Roccat Vulcan LED index does not fit in the packet",
        })
    }
}

impl std::error::Error for PrepareError {}

const fn row(
    name: &'static str,
    vendor: u16,
    product: u16,
    interface: i32,
    usage_page: u16,
    usage: Option<u16>,
    kind: Kind,
) -> Detector {
    Detector {
        name,
        vendor,
        product,
        interface,
        usage_page,
        usage,
        kind,
    }
}

/// Compiled detector rows, in source order. Usage page `11` is decimal 11.
pub const DETECTORS: &[Detector] = &[
    row(
        "Roccat Horde Aimo",
        ROCCAT_VID,
        0x303E,
        1,
        0x000B,
        Some(0),
        Kind::Horde,
    ),
    row(
        "Roccat Magma",
        ROCCAT_VID,
        0x3124,
        1,
        0xFF01,
        None,
        Kind::Vulcan,
    ),
    row(
        "Roccat Magma Mini",
        ROCCAT_VID,
        0x69A0,
        1,
        0xFF01,
        None,
        Kind::Vulcan,
    ),
    row(
        "Roccat Pyro",
        ROCCAT_VID,
        0x314C,
        1,
        0xFF01,
        None,
        Kind::Vulcan,
    ),
    row(
        "Roccat Vulcan 100 Aimo",
        ROCCAT_VID,
        0x307A,
        1,
        11,
        None,
        Kind::Vulcan,
    ),
    row(
        "Roccat Vulcan 120-Series Aimo",
        ROCCAT_VID,
        0x3098,
        1,
        11,
        None,
        Kind::Vulcan,
    ),
    row(
        "Roccat Vulcan TKL",
        ROCCAT_VID,
        0x2FEE,
        1,
        11,
        None,
        Kind::Vulcan,
    ),
    row(
        "Roccat Vulcan Pro",
        ROCCAT_VID,
        0x30F7,
        1,
        0xFF01,
        None,
        Kind::Vulcan,
    ),
    row(
        "Roccat Vulcan TKL Pro",
        ROCCAT_VID,
        0x311A,
        1,
        0xFF01,
        None,
        Kind::Vulcan,
    ),
    row(
        "Roccat Vulcan II",
        ROCCAT_VID,
        0x2F4E,
        1,
        0xFF01,
        None,
        Kind::Vulcan,
    ),
    row(
        "Roccat Vulcan II Max",
        ROCCAT_VID,
        0x2EE2,
        1,
        0xFF01,
        None,
        Kind::Vulcan,
    ),
    row(
        "Turtle Beach Vulcan II",
        TURTLE_BEACH_VID,
        0x501B,
        1,
        0xFF01,
        None,
        Kind::Vulcan,
    ),
    row(
        "Turtle Beach Vulcan II TKL",
        TURTLE_BEACH_VID,
        0x5023,
        1,
        11,
        None,
        Kind::Vulcan,
    ),
    row(
        "Turtle Beach Vulcan II TKL Pro",
        TURTLE_BEACH_VID,
        0x5001,
        1,
        0x0001,
        None,
        Kind::Vulcan,
    ),
    row(
        "Roccat Burst Core",
        ROCCAT_VID,
        0x2DE6,
        3,
        0xFF01,
        Some(1),
        Kind::BurstCore,
    ),
    row(
        "Roccat Burst Pro",
        ROCCAT_VID,
        0x2DE1,
        3,
        0xFF01,
        Some(1),
        Kind::BurstPro,
    ),
    row(
        "Roccat Burst Pro Air",
        ROCCAT_VID,
        0x2CA6,
        0,
        0x0001,
        Some(2),
        Kind::BurstProAir,
    ),
    row(
        "Roccat Kone Aimo",
        ROCCAT_VID,
        0x2E27,
        0,
        0x000B,
        Some(0),
        Kind::KoneAimo,
    ),
    row(
        "Roccat Kone Aimo 16K",
        ROCCAT_VID,
        0x2E2C,
        0,
        0x000B,
        Some(0),
        Kind::KoneAimo,
    ),
    row(
        "Roccat Kone Pro",
        ROCCAT_VID,
        0x2C88,
        3,
        0xFF01,
        Some(1),
        Kind::KonePro,
    ),
    row(
        "Roccat Kone Pro Air",
        ROCCAT_VID,
        0x2C8E,
        2,
        0xFF00,
        Some(1),
        Kind::KoneProAir,
    ),
    row(
        "Roccat Kone Pro Air (Wired)",
        ROCCAT_VID,
        0x2C92,
        1,
        0xFF13,
        Some(1),
        Kind::KoneProAir,
    ),
    row(
        "Roccat Kone XP",
        ROCCAT_VID,
        0x2C8B,
        3,
        0xFF01,
        Some(1),
        Kind::KoneXp,
    ),
    row(
        "Roccat Kova White",
        ROCCAT_VID,
        0x2CEF,
        0,
        0x000B,
        Some(0),
        Kind::Kova,
    ),
    row(
        "Roccat Kova",
        ROCCAT_VID,
        0x2CEE,
        0,
        0x000B,
        Some(0),
        Kind::Kova,
    ),
    row(
        "Roccat Sense Aimo Mid",
        ROCCAT_VID,
        0x343A,
        0,
        0xFF01,
        Some(1),
        Kind::Sense,
    ),
    row(
        "Roccat Sense Aimo XXL",
        ROCCAT_VID,
        0x343B,
        0,
        0xFF01,
        Some(1),
        Kind::Sense,
    ),
    row(
        "Roccat Elo 7.1",
        ROCCAT_VID,
        0x3A34,
        3,
        0x000C,
        Some(1),
        Kind::Elo,
    ),
];

/// The registered control-interface row. Usage is ignored when the row has none.
#[must_use]
pub fn match_detector(endpoint: &HidEndpointInfo) -> Option<&'static Detector> {
    DETECTORS.iter().find(|detector| {
        endpoint.vendor_id == detector.vendor
            && endpoint.product_id == detector.product
            && endpoint.interface_number == detector.interface
            && endpoint.usage_page == detector.usage_page
            && detector.usage.is_none_or(|usage| endpoint.usage == usage)
    })
}

/// LED and control interfaces. The registered row is the control interface.
#[must_use]
pub fn vulcan_link(product: u16) -> VulcanLink {
    match product {
        0x2F09 | 0x30F7 | 0x311A | 0x314C | 0x3124 | 0x69A0 | 0x2F4E | 0x2EE2 | 0x501B => {
            VulcanLink {
                led_interface: 3,
                led_page: 0xFF00,
                ctrl_interface: 1,
                ctrl_page: 0xFF01,
            }
        }
        0x5001 => VulcanLink {
            led_interface: 4,
            led_page: 0xFF00,
            ctrl_interface: 1,
            ctrl_page: 0x0001,
        },
        _ => VulcanLink {
            led_interface: 3,
            led_page: 0x0001,
            ctrl_interface: 1,
            ctrl_page: 0x000B,
        },
    }
}

/// Direct enable feature report. Pro-family keyboards use a 5-byte report.
#[must_use]
pub fn vulcan_enable(product: u16, enabled: bool) -> Vec<u8> {
    let on = u8::from(enabled);
    match product {
        0x2F09 | 0x314C | 0x3124 | 0x69A0 | 0x30F7 | 0x311A | 0x2F4E | 0x2EE2 | 0x501B | 0x5001 => {
            vec![0x0E, 0x05, on, 0x00, 0x00]
        }
        _ => vec![0x15, 0x00, on],
    }
}

/// `version_major >= 1` and `version_minor >= 16`. Minor 0 on a later major stays little-endian.
#[must_use]
pub const fn vulcan_big_endian(major: i32, minor: i32) -> bool {
    major >= 1 && minor >= 16
}

/// Vulcan direct color writes. Each report is 65 bytes. A short Turtle Beach index is skipped.
///
/// # Errors
///
/// Returns [`PrepareError::Index`] before any report when a non-Turtle Beach index does not fit.
pub fn vulcan_colors(
    product: u16,
    major: i32,
    minor: i32,
    leds: &[VulcanLed],
) -> Result<Vec<[u8; 65]>, PrepareError> {
    let profile = vulcan_profile(product);
    let packets = usize::from(profile.length).div_ceil(64);
    let mut reports = vec![[0_u8; 65]; packets];
    if profile.protocol > 1 {
        for (index, report) in reports.iter_mut().enumerate() {
            report[1] = 0xA1;
            report[2] = low_u8(index + 1);
        }
    } else if let Some(first) = reports.first_mut() {
        first[1] = 0xA1;
        first[2] = 0x01;
    }
    let header = if profile.length > 255 { 4 } else { 3 };
    if let Some(first) = reports.first_mut() {
        if header == 3 {
            first[3] = low_u8(usize::from(profile.length));
        } else if product != 0x2F09 && vulcan_big_endian(major, minor) {
            let bytes = profile.length.to_be_bytes();
            first[3] = bytes[0];
            first[4] = bytes[1];
        } else {
            let bytes = profile.length.to_le_bytes();
            first[3] = bytes[0];
            first[4] = bytes[1];
        }
    }
    let data_length = 64 - header;
    let hw_leds = turtle_led_count(product, leds);
    for led in leds {
        if profile.turtle {
            if led.index >= hw_leds {
                continue;
            }
            place_channel(&mut reports, led.index, header, data_length, led.color.r)?;
            place_channel(
                &mut reports,
                led.index + hw_leds,
                header,
                data_length,
                led.color.g,
            )?;
            place_channel(
                &mut reports,
                led.index + hw_leds * 2,
                header,
                data_length,
                led.color.b,
            )?;
        } else {
            let mut mapped = *led;
            if product == 0x2F09 {
                let Some(&slot) = usize::try_from(led.index)
                    .ok()
                    .and_then(|idx| direct::MINI_SLOTS.get(idx))
                else {
                    continue;
                };
                mapped.index = slot;
            }
            place_matrix(&mut reports, profile, header, data_length, mapped)?;
        }
    }
    Ok(reports)
}

/// Horde Aimo color feature report. The checksum covers the first 22 bytes.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] before a byte when `colors` is not 6 long.
pub fn horde_colors(colors: &[Rgb8]) -> Result<[u8; 24], PrepareError> {
    if colors.len() != 6 {
        return Err(PrepareError::ColorCount);
    }
    let mut report = [0_u8; 24];
    report[0] = 0x18;
    report[1] = 24;
    report[2] = 0xFF;
    report[3] = 0xFF;
    for (index, color) in colors.iter().enumerate() {
        let at = 4 + index * 3;
        report[at] = color.r;
        report[at + 1] = color.g;
        report[at + 2] = color.b;
    }
    let sum = checksum16(&report[..22]);
    let bytes = sum.to_le_bytes();
    report[22] = bytes[0];
    report[23] = bytes[1];
    Ok(report)
}

/// Burst Pro Air direct colors. LED numbers are 1-based and each slot starts with `FF`.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` is not 4 long.
pub fn burst_pro_air_colors(colors: &[Rgb8]) -> Result<[u8; 30], PrepareError> {
    if colors.len() != 4 {
        return Err(PrepareError::ColorCount);
    }
    let mut report = [0_u8; 30];
    report[0] = 0x06;
    report[1] = 0x01;
    report[2] = 0x4C;
    report[3] = 0x06;
    report[4] = 0x14;
    for (index, color) in colors.iter().enumerate() {
        let at = 5 + index * 5;
        report[at] = low_u8(index + 1);
        report[at + 1] = 0xFF;
        report[at + 2] = color.r;
        report[at + 3] = color.g;
        report[at + 4] = color.b;
    }
    Ok(report)
}

/// Burst or Kone Pro direct colors. The packet is 11 bytes and unused LEDs stay 0.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` is not `led_count` long.
pub fn mouse_direct(led_count: usize, colors: &[Rgb8]) -> Result<[u8; 11], PrepareError> {
    if colors.len() != led_count || led_count > 3 {
        return Err(PrepareError::ColorCount);
    }
    let mut report = [0_u8; 11];
    report[0] = 0x0D;
    report[1] = 0x0B;
    for (index, color) in colors.iter().enumerate() {
        let at = 2 + index * 3;
        report[at] = color.r;
        report[at + 1] = color.g;
        report[at + 2] = color.b;
    }
    Ok(report)
}

/// Kone Aimo color buffer. Eleven LEDs are stored as RGB plus a zero alpha byte.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` is not 11 long.
pub fn kone_aimo_colors(colors: &[Rgb8]) -> Result<[u8; 46], PrepareError> {
    if colors.len() != 11 {
        return Err(PrepareError::ColorCount);
    }
    let mut report = [0_u8; 46];
    report[0] = 0x0D;
    report[1] = 0x2E;
    for (index, color) in colors.iter().enumerate() {
        let at = 2 + index * 4;
        report[at] = color.r;
        report[at + 1] = color.g;
        report[at + 2] = color.b;
    }
    Ok(report)
}

/// Kone Pro Air direct report. Byte 0 stays 0 because this is `hid_write`.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` is not 2 long.
pub fn kone_pro_air_direct(colors: &[Rgb8]) -> Result<[u8; 16], PrepareError> {
    if colors.len() != 2 {
        return Err(PrepareError::ColorCount);
    }
    let mut report = [0_u8; 16];
    report[1] = 0x10;
    report[2] = 0x10;
    report[3] = 0x0B;
    report[5] = 0x09;
    report[6] = 0x64;
    report[7] = 0x64;
    report[8] = 0x64;
    report[9] = 0x0B;
    for (index, color) in colors.iter().enumerate() {
        let at = 10 + index * 3;
        report[at] = color.r;
        report[at + 1] = color.g;
        report[at + 2] = color.b;
    }
    Ok(report)
}

/// Kone XP direct colors. Each LED is RGB followed by three `FF` bytes.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` is not 20 long.
pub fn kone_xp_direct(colors: &[Rgb8]) -> Result<[u8; 0x7A], PrepareError> {
    if colors.len() != 20 {
        return Err(PrepareError::ColorCount);
    }
    let mut report = [0_u8; 0x7A];
    report[0] = 0x0D;
    report[1] = 0x7A;
    for (index, color) in colors.iter().enumerate() {
        let at = 2 + index * 6;
        report[at] = color.r;
        report[at + 1] = color.g;
        report[at + 2] = color.b;
        report[at + 3] = 0xFF;
        report[at + 4] = 0xFF;
        report[at + 5] = 0xFF;
    }
    Ok(report)
}

/// Sense Aimo direct colors. Alpha is forced to `FF`.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` is not 2 long.
pub fn sense_direct(colors: &[Rgb8]) -> Result<[u8; 9], PrepareError> {
    if colors.len() != 2 {
        return Err(PrepareError::ColorCount);
    }
    let mut report = [0_u8; 9];
    report[0] = 0x03;
    for (index, color) in colors.iter().enumerate() {
        let at = 1 + index * 4;
        report[at] = color.r;
        report[at + 1] = color.g;
        report[at + 2] = color.b;
        report[at + 3] = 0xFF;
    }
    Ok(report)
}

/// Elo color output report.
///
/// # Errors
///
/// Returns [`PrepareError::ColorCount`] when `colors` is not one color.
pub fn elo_color(colors: &[Rgb8]) -> Result<[u8; 16], PrepareError> {
    let &[color] = colors else {
        return Err(PrepareError::ColorCount);
    };
    let mut report = [0_u8; 16];
    report[0] = 0xFF;
    report[1] = 0x04;
    report[4] = color.r;
    report[5] = color.g;
    report[6] = color.b;
    Ok(report)
}

/// Kova profile update. Off does not write the mode byte. The checksum covers the first 26 bytes.
///
/// # Errors
///
/// Returns [`PrepareError::Profile`] before a byte when `profile` is not 28 bytes.
pub fn kova_colors(
    profile: &[u8],
    wheel: Rgb8,
    stripe: Rgb8,
    mode: u8,
    speed: u8,
    color_flow: bool,
) -> Result<[u8; 28], PrepareError> {
    if profile.len() != 28 {
        return Err(PrepareError::Profile);
    }
    let mut report = [0_u8; 28];
    report.copy_from_slice(profile);
    report[0] = 6;
    report[1] = 28;
    report[14] |= 0b0011_0000;
    if mode == 0 {
        report[14] &= !0b0000_0011;
    } else {
        report[14] |= 0b0000_0011;
        report[16] = mode;
    }
    report[15] = u8::from(color_flow);
    report[17] = speed;
    report[18] = 0;
    report[19] = stripe.r;
    report[20] = stripe.g;
    report[21] = stripe.b;
    report[22] = 0;
    report[23] = wheel.r;
    report[24] = wheel.g;
    report[25] = wheel.b;
    let sum = checksum16(&report[..26]);
    let bytes = sum.to_le_bytes();
    report[26] = bytes[0];
    report[27] = bytes[1];
    Ok(report)
}

#[derive(Clone, Copy)]
struct VulcanProfile {
    length: u16,
    column: u32,
    protocol: u8,
    turtle: bool,
}

fn vulcan_profile(product: u16) -> VulcanProfile {
    match product {
        0x3124 | 0x69A0 => VulcanProfile {
            length: 64,
            column: 5,
            protocol: 2,
            turtle: false,
        },
        0x2F09 => VulcanProfile {
            length: 345,
            column: 1,
            protocol: 2,
            turtle: false,
        },
        0x314C => VulcanProfile {
            length: 378,
            column: 1,
            protocol: 2,
            turtle: false,
        },
        0x30F7 | 0x311A => VulcanProfile {
            length: 384,
            column: 12,
            protocol: 2,
            turtle: false,
        },
        0x2F4E | 0x501B => VulcanProfile {
            length: 396,
            column: 1,
            protocol: 2,
            turtle: false,
        },
        0x2EE2 => VulcanProfile {
            length: 567,
            column: 1,
            protocol: 2,
            turtle: false,
        },
        0x5001 => VulcanProfile {
            length: 320,
            column: 1,
            protocol: 2,
            turtle: true,
        },
        _ => VulcanProfile {
            length: 436,
            column: 12,
            protocol: 1,
            turtle: false,
        },
    }
}

fn turtle_led_count(product: u16, leds: &[VulcanLed]) -> u32 {
    if product != 0x5001 {
        return 0;
    }
    leds.iter()
        .map(|led| led.index)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

fn place_matrix(
    reports: &mut [[u8; 65]],
    profile: VulcanProfile,
    header: usize,
    data_length: usize,
    led: VulcanLed,
) -> Result<(), PrepareError> {
    let column = led.index / profile.column;
    let row = led.index % profile.column;
    let mut offset = column * 3 * profile.column + row;
    if profile.protocol == 1 {
        offset += u32::try_from(header).unwrap_or(u32::MAX);
    }
    for channel in [led.color.r, led.color.g, led.color.b] {
        write_offset(
            reports,
            profile.protocol,
            header,
            data_length,
            offset,
            channel,
        )?;
        offset += profile.column;
    }
    Ok(())
}

fn place_channel(
    reports: &mut [[u8; 65]],
    logical: u32,
    header: usize,
    data_length: usize,
    byte: u8,
) -> Result<(), PrepareError> {
    let Ok(position) = usize::try_from(logical) else {
        return Err(PrepareError::Index);
    };
    let packet = position / data_length;
    let index = position % data_length + header + 1;
    let Some(report) = reports.get_mut(packet) else {
        return Ok(());
    };
    if let Some(slot) = report.get_mut(index) {
        *slot = byte;
    }
    Ok(())
}

fn write_offset(
    reports: &mut [[u8; 65]],
    protocol: u8,
    header: usize,
    data_length: usize,
    offset: u32,
    byte: u8,
) -> Result<(), PrepareError> {
    let Ok(offset) = usize::try_from(offset) else {
        return Err(PrepareError::Index);
    };
    let (packet, index) = if protocol == 1 {
        (offset / 64, offset % 64 + 1)
    } else {
        (offset / data_length, offset % data_length + header + 1)
    };
    let Some(report) = reports.get_mut(packet) else {
        return Err(PrepareError::Index);
    };
    let Some(slot) = report.get_mut(index) else {
        return Err(PrepareError::Index);
    };
    *slot = byte;
    Ok(())
}

fn checksum16(bytes: &[u8]) -> u16 {
    bytes
        .iter()
        .fold(0_u16, |sum, byte| sum.wrapping_add(u16::from(*byte)))
}

fn low_u8(value: usize) -> u8 {
    u8::try_from(value).unwrap_or(u8::MAX)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn endpoint(
        vendor: u16,
        product: u16,
        interface: i32,
        page: u16,
        usage: u16,
    ) -> HidEndpointInfo {
        HidEndpointInfo::new(
            Arc::from(&b"hid"[..]),
            vendor,
            product,
            interface,
            page,
            usage,
            None,
            None,
            None,
        )
    }

    fn color() -> Rgb8 {
        Rgb8::new(0x11, 0x22, 0x33)
    }

    #[test]
    fn matcher_ignores_usage_only_on_ip_rows() {
        assert_eq!(DETECTORS.len(), 28);
        let vulcan = match_detector(&endpoint(ROCCAT_VID, 0x307A, 1, 11, 0x99)).unwrap();
        assert_eq!(vulcan.name, "Roccat Vulcan 100 Aimo");
        assert!(match_detector(&endpoint(ROCCAT_VID, 0x307A, 3, 0x0001, 0)).is_none());
        assert!(match_detector(&endpoint(ROCCAT_VID, 0x303E, 1, 0x000B, 1)).is_none());
        assert_eq!(
            match_detector(&endpoint(ROCCAT_VID, 0x303E, 1, 0x000B, 0))
                .unwrap()
                .kind,
            Kind::Horde
        );
        assert_eq!(
            match_detector(&endpoint(TURTLE_BEACH_VID, 0x5001, 1, 0x0001, 0))
                .unwrap()
                .name,
            "Turtle Beach Vulcan II TKL Pro"
        );
        assert!(match_detector(&endpoint(ROCCAT_VID, 0x0001, 1, 11, 0)).is_none());
        assert_eq!(
            vulcan_link(0x3124),
            VulcanLink {
                led_interface: 3,
                led_page: 0xFF00,
                ctrl_interface: 1,
                ctrl_page: 0xFF01
            }
        );
        assert_eq!(vulcan_link(0x307A).ctrl_page, 0x000B);
        assert_eq!(vulcan_link(0x5001).led_interface, 4);
        assert_eq!(vulcan_enable(0x307A, true), vec![0x15, 0x00, 1]);
        assert_eq!(vulcan_enable(0x3124, false), vec![0x0E, 0x05, 0, 0, 0]);
        assert!(vulcan_big_endian(1, 16));
        assert!(!vulcan_big_endian(2, 0));
        assert!(!vulcan_big_endian(1, 15));
    }

    #[test]
    fn vulcan_and_horde_packets_keep_native_layout() {
        let led = VulcanLed {
            index: 0,
            color: color(),
        };
        let big = vulcan_colors(0x307A, 1, 16, &[led]).unwrap();
        assert_eq!(big.len(), 7);
        assert_eq!(big[0][3], 0x01);
        assert_eq!(big[0][4], 0xB4);
        assert_eq!(big[0][5], 0x11);
        assert_eq!(big[0][17], 0x22);
        assert_eq!(big[0][29], 0x33);
        let little = vulcan_colors(0x307A, 2, 0, &[led]).unwrap();
        assert_eq!(little[0][3], 0xB4);
        assert_eq!(little[0][4], 0x01);
        let magma = vulcan_colors(0x3124, 1, 0, &[led]).unwrap();
        assert_eq!(magma.len(), 1);
        assert_eq!(magma[0][1], 0xA1);
        assert_eq!(magma[0][2], 1);
        assert_eq!(magma[0][3], 64);
        assert_eq!(magma[0][4], 0x11);
        assert_eq!(magma[0][9], 0x22);
        let turtle = vulcan_colors(
            0x5001,
            1,
            0,
            &[
                led,
                VulcanLed {
                    index: 5,
                    color: Rgb8::new(9, 8, 7),
                },
            ],
        )
        .unwrap();
        assert_eq!(turtle[0][5], 0x11);
        assert_eq!(turtle[0][11], 0x22);
        assert_eq!(turtle[0][17], 0x33);
        assert_eq!(turtle[0][10], 9);
        assert!(
            vulcan_colors(
                0x307A,
                1,
                0,
                &[VulcanLed {
                    index: 10_000,
                    color: color()
                }]
            )
            .is_err()
        );
        let horde = horde_colors(&[
            color(),
            Rgb8::BLACK,
            Rgb8::BLACK,
            Rgb8::BLACK,
            Rgb8::BLACK,
            Rgb8::BLACK,
        ])
        .unwrap();
        assert_eq!(horde[0], 0x18);
        assert_eq!(&horde[4..7], &[0x11, 0x22, 0x33]);
        assert_eq!(horde[22], 0x94);
        assert_eq!(horde[23], 0x02);
        assert_eq!(
            horde_colors(&[color()]).unwrap_err(),
            PrepareError::ColorCount
        );
    }

    #[test]
    fn mice_and_mats_reject_a_short_color_list() {
        let burst = mouse_direct(1, &[color()]).unwrap();
        assert_eq!(&burst[..5], &[0x0D, 0x0B, 0x11, 0x22, 0x33]);
        assert_eq!(
            mouse_direct(2, &[color()]).unwrap_err(),
            PrepareError::ColorCount
        );
        let air_burst =
            burst_pro_air_colors(&[color(), Rgb8::BLACK, Rgb8::BLACK, Rgb8::BLACK]).unwrap();
        assert_eq!(&air_burst[..7], &[0x06, 0x01, 0x4C, 0x06, 0x14, 1, 0xFF]);
        assert_eq!(&air_burst[7..10], &[0x11, 0x22, 0x33]);
        let aimo = kone_aimo_colors(&[color(); 11]).unwrap();
        assert_eq!(aimo[0], 0x0D);
        assert_eq!(aimo[1], 0x2E);
        assert_eq!(&aimo[2..5], &[0x11, 0x22, 0x33]);
        assert_eq!(aimo[5], 0);
        let air = kone_pro_air_direct(&[color(), Rgb8::new(1, 2, 3)]).unwrap();
        assert_eq!(air[0], 0);
        assert_eq!(air[2], 0x10);
        assert_eq!(air[5], 0x09);
        assert_eq!(&air[10..13], &[0x11, 0x22, 0x33]);
        let xp = kone_xp_direct(&[color(); 20]).unwrap();
        assert_eq!(&xp[2..8], &[0x11, 0x22, 0x33, 0xFF, 0xFF, 0xFF]);
        assert_eq!(
            kone_xp_direct(&[color()]).unwrap_err(),
            PrepareError::ColorCount
        );
        let sense = sense_direct(&[color(), Rgb8::BLACK]).unwrap();
        assert_eq!(&sense[..5], &[0x03, 0x11, 0x22, 0x33, 0xFF]);
        let elo = elo_color(&[color()]).unwrap();
        assert_eq!(elo[0], 0xFF);
        assert_eq!(elo[1], 0x04);
        assert_eq!(&elo[4..7], &[0x11, 0x22, 0x33]);
        let mut profile = [0_u8; 28];
        profile[14] = 0x01;
        let off = kova_colors(&profile, color(), Rgb8::BLACK, 0, 2, false).unwrap();
        assert_eq!(off[14] & 0b0000_0011, 0);
        assert_eq!(off[16], 0);
        assert_eq!(&off[23..26], &[0x11, 0x22, 0x33]);
        let sum = checksum16(&off[..26]);
        assert_eq!(off[26], sum.to_le_bytes()[0]);
        assert_eq!(
            kova_colors(&[0; 4], color(), color(), 1, 1, false).unwrap_err(),
            PrepareError::Profile
        );
    }
}
