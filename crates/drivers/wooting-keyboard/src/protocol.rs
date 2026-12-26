//! HID report builders for the Wooting direct protocol.
//!
//! Feature reports use `hid_send_feature_report`. Direct frames use `hid_write`.
//! This module only builds bytes; it does not open a device.

use std::fmt;
use std::time::Duration;

use openrustygb_domain::Rgb8;
use openrustygb_driver_api::OutputReport;

use crate::matrix::{PWM_MEM_MAP, V1_KEY_CODES};

pub const COMMAND_LEN: usize = 8;
pub const RAW_COLORS_REPORT: u8 = 11;
pub const SINGLE_COLOR_COMMAND: u8 = 30;
pub const SINGLE_RESET_COMMAND: u8 = 31;
pub const RESET_ALL_COMMAND: u8 = 32;
pub const COLOR_INIT_COMMAND: u8 = 33;

pub const RGB_ROWS: usize = 6;
pub const RGB_COLUMNS: usize = 21;
pub const FRAMEBUFFER_LEN: usize = RGB_ROWS * RGB_COLUMNS;

pub const V1_REPORT_LEN: usize = 129;
pub const V1_RAW_BUFFER_LEN: usize = 96;
/// Native `WOOTING_ONE_KEY_CODE_LIMIT`. The V1 constructor does not use it.
pub const V1_ONE_KEY_CODE_LIMIT: u8 = 95;
/// Native `WOOTING_TWO_KEY_CODE_LIMIT`, assigned by the V1 constructor.
pub const V1_TWO_KEY_CODE_LIMIT: u8 = 116;
pub const V1_KEY_CODE_LIMIT: u8 = V1_TWO_KEY_CODE_LIMIT;

pub const V2_REPORT_LEN: usize = 257;
pub const V3_REPORT_LEN: usize = 2046;
pub const V3_REPORT_ID: u8 = 4;

/// Native V2/V3 `NA` marker. The direct-report loops do not read it.
pub const V2_UNUSED_KEY: u8 = 0x7D;

/// `SendInitialize` waits this long after the color-init feature report.
pub const COLOR_INIT_DELAY: Duration = Duration::from_millis(50);

const PART_COUNT_WITHOUT_BANK4: usize = 4;
const PART_COUNT_WITH_BANK4: usize = 5;
const MAGIC_D0: u8 = 0xD0;
const MAGIC_DA: u8 = 0xDA;
const MAGIC_D1: u8 = 0xD1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReportEncodeError {
    pub framebuffer_index: usize,
    pub report_len: usize,
}

impl fmt::Display for ReportEncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "framebuffer index {} does not fit in a {}-byte direct report",
            self.framebuffer_index, self.report_len
        )
    }
}

impl std::error::Error for ReportEncodeError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PwmOffsetError {
    pub led_index: u8,
    pub offset: u8,
}

impl fmt::Display for PwmOffsetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "PWM offset 0x{:02X} for V1 LED {} falls outside the 96-byte bank",
            self.offset, self.led_index
        )
    }
}

impl std::error::Error for PwmOffsetError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum V1EncodeError {
    KeyMap { framebuffer_index: usize },
    Pwm(PwmOffsetError),
}

impl fmt::Display for V1EncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::KeyMap { framebuffer_index } => {
                write!(
                    formatter,
                    "V1 key-code table has no entry for framebuffer index {framebuffer_index}"
                )
            }
            Self::Pwm(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for V1EncodeError {}

/// CRC-16/CCITT (XMODEM) with the native zero seed and `0x1021` polynomial.
#[must_use]
pub fn crc16_ccitt(buffer: &[u8]) -> u16 {
    let mut crc = 0u16;
    for byte in buffer {
        crc ^= u16::from(*byte) << 8;
        for _ in 0..8 {
            if crc & 0x8000 == 0 {
                crc = crc.wrapping_shl(1);
            } else {
                crc = crc.wrapping_shl(1) ^ 0x1021;
            }
        }
    }
    crc
}

/// Low eight bits of a native `unsigned char` key-code assignment.
///
/// Values above `key_code_limit` are skipped, matching `led_index > key_code_limit`.
#[must_use]
pub const fn truncated_v1_led_index(code: u32, key_code_limit: u8) -> Option<u8> {
    let [led, _, _, _] = code.to_le_bytes();
    if led > key_code_limit {
        None
    } else {
        Some(led)
    }
}

/// Eight-byte feature report.
///
/// `arguments` is native parameter0, parameter1, parameter2, parameter3.
/// The wire stores those bytes reversed.
#[must_use]
pub const fn feature_report(command: u8, arguments: [u8; 4]) -> OutputReport<COMMAND_LEN> {
    let [first, second, third, fourth] = arguments;
    OutputReport::from_array([0, MAGIC_D0, MAGIC_DA, command, fourth, third, second, first])
}

/// Native color-init feature report. Callers wait [`COLOR_INIT_DELAY`] afterwards.
#[must_use]
pub const fn color_init_report() -> OutputReport<COMMAND_LEN> {
    feature_report(COLOR_INIT_COMMAND, [0, 0, 0, 0])
}

/// Native `RGB32ToRGBcolor16` on an `0x00BBGGRR` color.
#[must_use]
pub fn rgb565(color: Rgb8) -> u16 {
    let packed = u32::from(color.r) | (u32::from(color.g) << 8) | (u32::from(color.b) << 16);
    let encoded =
        ((packed & 0x00F8) << 8) | ((packed & 0xFC00) >> 5) | ((packed & 0x00F8_0000) >> 19);
    let [low, high, _, _] = encoded.to_le_bytes();
    u16::from_le_bytes([low, high])
}

/// V2 `hid_write` buffer: `00 D0 DA 0B` plus 126 little-endian RGB565 colors.
///
/// # Errors
///
/// Returns [`ReportEncodeError`] when a color pair does not fit. The 257-byte
/// native buffer fits all 126 framebuffer colors.
pub fn v2_direct_report(
    framebuffer: &[Rgb8; FRAMEBUFFER_LEN],
) -> Result<OutputReport<V2_REPORT_LEN>, ReportEncodeError> {
    let mut report = [0u8; V2_REPORT_LEN];
    write_header(&mut report, 0, MAGIC_D0);
    encode_pairs(&mut report, framebuffer)?;
    Ok(OutputReport::from_array(report))
}

/// V3 `hid_write` buffer: report id `04`, magic `D1 DA`, then the same RGB565 body.
///
/// # Errors
///
/// Returns [`ReportEncodeError`] when a color pair does not fit. The 2046-byte
/// native buffer fits all 126 framebuffer colors.
pub fn v3_direct_report(
    framebuffer: &[Rgb8; FRAMEBUFFER_LEN],
) -> Result<OutputReport<V3_REPORT_LEN>, ReportEncodeError> {
    let mut report = [0u8; V3_REPORT_LEN];
    write_header(&mut report, V3_REPORT_ID, MAGIC_D1);
    encode_pairs(&mut report, framebuffer)?;
    Ok(OutputReport::from_array(report))
}

fn write_header(report: &mut [u8], report_id: u8, magic0: u8) {
    if let Some(cell) = report.get_mut(0) {
        *cell = report_id;
    }
    if let Some(cell) = report.get_mut(1) {
        *cell = magic0;
    }
    if let Some(cell) = report.get_mut(2) {
        *cell = MAGIC_DA;
    }
    if let Some(cell) = report.get_mut(3) {
        *cell = RAW_COLORS_REPORT;
    }
}

/// V1 direct banks using the constructor's key-code limit of 116.
///
/// Part 4 is included because `116 > WOOTING_ONE_KEY_CODE_LIMIT`.
///
/// # Errors
///
/// Returns [`V1EncodeError`] when the key table or PWM map cannot place a color.
pub fn v1_direct_reports(
    framebuffer: &[Rgb8; FRAMEBUFFER_LEN],
) -> Result<Vec<OutputReport<V1_REPORT_LEN>>, V1EncodeError> {
    v1_direct_reports_with_limit(framebuffer, V1_KEY_CODE_LIMIT)
}

/// V1 direct banks honoring the native `key_code_limit` comparisons.
///
/// Banks 0 through 3 are always queued. Bank 4 is queued only when
/// `key_code_limit > 95`. Key codes are truncated to eight bits before the
/// limit check, matching the native `unsigned char` assignment.
///
/// # Errors
///
/// Returns [`V1EncodeError`] when the key table or PWM map cannot place a color.
pub fn v1_direct_reports_with_limit(
    framebuffer: &[Rgb8; FRAMEBUFFER_LEN],
    key_code_limit: u8,
) -> Result<Vec<OutputReport<V1_REPORT_LEN>>, V1EncodeError> {
    let mut banks = [[0u8; V1_RAW_BUFFER_LEN]; PART_COUNT_WITH_BANK4];
    for (index, color) in framebuffer.iter().enumerate() {
        let code = V1_KEY_CODES
            .get(index)
            .copied()
            .ok_or(V1EncodeError::KeyMap {
                framebuffer_index: index,
            })?;
        let Some(led_index) = truncated_v1_led_index(code, key_code_limit) else {
            continue;
        };
        let Some(bank) = banks.get_mut(v1_bank(led_index)) else {
            return Err(V1EncodeError::Pwm(PwmOffsetError {
                led_index,
                offset: led_index,
            }));
        };
        paint_v1_led(bank, led_index, *color)?;
    }

    let part_count = if key_code_limit > V1_ONE_KEY_CODE_LIMIT {
        PART_COUNT_WITH_BANK4
    } else {
        PART_COUNT_WITHOUT_BANK4
    };
    let mut reports = Vec::with_capacity(part_count);
    for (part, bank) in banks.iter().take(part_count).enumerate() {
        reports.push(v1_bank_report(part, bank));
    }
    Ok(reports)
}

fn encode_pairs(
    report: &mut [u8],
    framebuffer: &[Rgb8; FRAMEBUFFER_LEN],
) -> Result<(), ReportEncodeError> {
    for (index, color) in framebuffer.iter().enumerate() {
        let start = 4 + index * 2;
        let end = start + 2;
        let Some(slot) = report.get_mut(start..end) else {
            return Err(ReportEncodeError {
                framebuffer_index: index,
                report_len: report.len(),
            });
        };
        slot.copy_from_slice(&rgb565(*color).to_le_bytes());
    }
    Ok(())
}

const fn v1_bank(led_index: u8) -> usize {
    if led_index >= 96 {
        4
    } else if led_index >= 72 {
        3
    } else if led_index >= 48 {
        2
    } else if led_index >= 24 {
        1
    } else {
        0
    }
}

fn paint_v1_led(
    bank: &mut [u8; V1_RAW_BUFFER_LEN],
    led_index: u8,
    color: Rgb8,
) -> Result<(), V1EncodeError> {
    let map_index = usize::from(led_index % 24);
    let slot = PWM_MEM_MAP
        .get(map_index)
        .copied()
        .ok_or(V1EncodeError::Pwm(PwmOffsetError {
            led_index,
            offset: led_index,
        }))?;
    let channels = [color.r, color.g, color.b];
    let channel_bases = [0u16, 0x10, 0x20];
    for (base, channel) in channel_bases.iter().zip(channels) {
        let offset = u16::from(slot) + base;
        let Some(cell) = bank.get_mut(usize::from(offset)) else {
            return Err(V1EncodeError::Pwm(PwmOffsetError {
                led_index,
                offset: slot,
            }));
        };
        *cell = channel;
    }
    Ok(())
}

fn v1_bank_report(part: usize, bank: &[u8; V1_RAW_BUFFER_LEN]) -> OutputReport<V1_REPORT_LEN> {
    // Slave and register address for PART0..PART4. Address 96 is `RGB_RAW_BUFFER_SIZE`.
    let (slave, address) = match part {
        1 => (0, 96),
        2 => (1, 0),
        3 => (1, 96),
        4 => (2, 0),
        _ => (0, 0),
    };
    let mut report = [0u8; V1_REPORT_LEN];
    if let Some(cell) = report.get_mut(1) {
        *cell = MAGIC_D0;
    }
    if let Some(cell) = report.get_mut(2) {
        *cell = MAGIC_DA;
    }
    if let Some(cell) = report.get_mut(3) {
        *cell = RAW_COLORS_REPORT;
    }
    if let Some(cell) = report.get_mut(4) {
        *cell = slave;
    }
    if let Some(cell) = report.get_mut(5) {
        *cell = address;
    }
    if let Some(payload) = report.get_mut(6..6 + V1_RAW_BUFFER_LEN) {
        payload.copy_from_slice(bank);
    }
    let crc = match report.get(..V1_REPORT_LEN - 2) {
        Some(covered) => crc16_ccitt(covered),
        None => 0,
    };
    let crc_bytes = crc.to_le_bytes();
    if let Some(cell) = report.get_mut(127) {
        *cell = crc_bytes[0];
    }
    if let Some(cell) = report.get_mut(128) {
        *cell = crc_bytes[1];
    }
    OutputReport::from_array(report)
}
