use openrustygb_domain::{ModeColorMode, Rgb8};
use openrustygb_driver_api::OutputReport;

use crate::ColorCountError;

pub const REPORT_8291_LEN: usize = 8;
pub const ROW_8291_LEN: usize = 65;
pub const REPORT_829X_LEN: usize = 6;
pub const ROWS: usize = 6;
pub const COLS_8291: usize = 21;
pub const COLS_829X: usize = 20;
pub const LEDS_8291: usize = ROWS * COLS_8291;
pub const LEDS_829X: usize = ROWS * COLS_829X;
pub const BRIGHTNESS_MIN: u8 = 0x00;
pub const BRIGHTNESS_MAX_8291: u8 = 0x32;
pub const BRIGHTNESS_MAX_829X: u8 = 0x0A;
pub const SPEED_MIN: u8 = 0x00;
pub const SPEED_MAX: u8 = 0x0A;
pub const SPEED_DEFAULT: u8 = 0x00;
pub const DIRECT_MODE: u8 = 0x33;
pub const OFF_MODE: u8 = 0xFF;
pub const REPORT_ID_829X: u8 = 0xCC;

pub const CMD_8291_MODE: u8 = 0x08;
pub const CMD_8291_COLOR: u8 = 0x14;
pub const CMD_8291_ROW: u8 = 0x16;
pub const POWER_OFF_8291: u8 = 0x01;
pub const POWER_ON_8291: u8 = 0x02;
pub const MODE_FLAG_8291: u8 = 0x08;

pub const CMD_829X_SET_LED: u8 = 0x01;
pub const CMD_829X_BRIGHTNESS: u8 = 0x09;
pub const CMD_829X_ANIM: u8 = 0x00;
pub const CMD_829X_CLEAR: u8 = 0x0C;
pub const CMD_829X_WAVE_COLOR: u8 = 0x15;
pub const CMD_829X_SNAKE_COLOR: u8 = 0x16;
pub const CMD_829X_SCAN_COLOR: u8 = 0x17;
pub const CMD_829X_RANDOM_COLOR: u8 = 0x18;
pub const CMD_829X_SAVE_BIOS: u8 = 0x20;
pub const CMD_829X_STOP_ANIM: u8 = 0x03;
pub const COLOR_CUSTOM_829X: u8 = 0xAA;
pub const COLOR_SLOT_BASE_829X: u8 = 0xA1;
pub const PRESET_SLOT_BASE_829X: u8 = 0x71;

pub const MODE_8291_BREATH: u8 = 0x02;
pub const MODE_8291_WAVE: u8 = 0x03;
pub const MODE_8291_REACTIVE: u8 = 0x04;
pub const MODE_8291_RAINBOW: u8 = 0x05;
pub const MODE_8291_RIPPLE: u8 = 0x06;
pub const MODE_8291_MARQUEE: u8 = 0x09;
pub const MODE_8291_RAINDROP: u8 = 0x0A;
pub const MODE_8291_AURORA: u8 = 0x0E;
pub const MODE_8291_SPARK: u8 = 0x11;

pub const MODE_829X_WAVE: u8 = 0xA0;
pub const MODE_829X_BREATH: u8 = 0xA1;
pub const MODE_829X_BLINK: u8 = 0xA2;
pub const MODE_829X_RANDOM: u8 = 0xA3;
pub const MODE_829X_SCAN: u8 = 0xA4;
pub const MODE_829X_SNAKE: u8 = 0xA6;
pub const MODE_829X_RAINBOW_CYCLE: u8 = 0xA7;
pub const MODE_829X_RAINBOW_GRAD: u8 = 0xA8;
pub const MODE_829X_FN_COLOR: u8 = 0xAF;

const FN_KEYS_829X: [u8; 19] = [
    0x01, 0x02, 0x03, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0B, 0x0C, 0x21, 0x23, 0x31, 0x32, 0x33,
    0x53, 0x73, 0xA2,
];

const ANIM_MODES_829X: [(u8, u8); 6] = [
    (MODE_829X_WAVE, 0x04),
    (MODE_829X_RANDOM, 0x09),
    (MODE_829X_SCAN, 0x0A),
    (MODE_829X_SNAKE, 0x0B),
    (MODE_829X_RAINBOW_CYCLE, 0x02),
    (MODE_829X_RAINBOW_GRAD, 0x04),
];

const WAVE_DIRECTION_IDX: [u8; 10] = [6, 7, 4, 5, 6, 4, 0, 1, 2, 3];
const SNAKE_DIRECTION_IDX: [u8; 10] = [0, 0, 0, 0, 0, 0, 0, 1, 2, 3];

#[must_use]
pub const fn clamp_brightness_8291(brightness: u8) -> u8 {
    if brightness > BRIGHTNESS_MAX_8291 {
        BRIGHTNESS_MAX_8291
    } else {
        brightness
    }
}

#[must_use]
pub const fn clamp_brightness_829x(brightness: u8) -> u8 {
    if brightness > BRIGHTNESS_MAX_829X {
        BRIGHTNESS_MAX_829X
    } else {
        brightness
    }
}

#[must_use]
pub const fn led_id_829x(row: u8, col: u8) -> u8 {
    ((row & 0x07) << 5) | (col & 0x1F)
}

pub const BUFFER_MAP_LEN_829X: usize = 0xB4;

#[must_use]
pub const fn wave_behaviour_8291(direction: u8) -> u8 {
    direction.saturating_add(1)
}

#[must_use]
pub fn command_829x(cmd: u8, d0: u8, d1: u8, d2: u8, d3: u8) -> OutputReport<REPORT_829X_LEN> {
    OutputReport::from_array([REPORT_ID_829X, cmd, d0, d1, d2, d3])
}

#[must_use]
pub fn off_8291() -> OutputReport<REPORT_8291_LEN> {
    OutputReport::from_array([CMD_8291_MODE, POWER_OFF_8291, 0, 0, 0, 0, 0, 0])
}

#[must_use]
pub fn off_829x() -> OutputReport<REPORT_829X_LEN> {
    command_829x(CMD_829X_BRIGHTNESS, 0, 0, 0, 0)
}

#[must_use]
pub fn mode_8291(
    mode: u8,
    brightness: u8,
    speed: u8,
    behaviour: u8,
) -> OutputReport<REPORT_8291_LEN> {
    OutputReport::from_array([
        CMD_8291_MODE,
        POWER_ON_8291,
        mode,
        speed,
        brightness,
        MODE_FLAG_8291,
        behaviour,
        0,
    ])
}

#[must_use]
pub fn mode_color_8291(color_idx: u8, color: Rgb8) -> OutputReport<REPORT_8291_LEN> {
    OutputReport::from_array([
        CMD_8291_COLOR,
        0,
        color_idx,
        color.r,
        color.g,
        color.b,
        0,
        0,
    ])
}

#[must_use]
pub fn row_select_8291(row: u8) -> OutputReport<REPORT_8291_LEN> {
    OutputReport::from_array([CMD_8291_ROW, 0, row, 0, 0, 0, 0, 0])
}

#[must_use]
pub fn brightness_speed_829x(brightness: u8, speed: u8) -> OutputReport<REPORT_829X_LEN> {
    command_829x(
        CMD_829X_BRIGHTNESS,
        clamp_brightness_829x(brightness),
        speed,
        0,
        0,
    )
}

#[must_use]
pub fn brightness_speed_829x_if_changed(
    previous_brightness: u8,
    previous_speed: u8,
    brightness: u8,
    speed: u8,
) -> Option<OutputReport<REPORT_829X_LEN>> {
    let brightness = clamp_brightness_829x(brightness);
    if brightness == previous_brightness && speed == previous_speed {
        None
    } else {
        Some(command_829x(CMD_829X_BRIGHTNESS, brightness, speed, 0, 0))
    }
}

#[must_use]
pub fn save_bios_829x() -> OutputReport<REPORT_829X_LEN> {
    command_829x(CMD_829X_SAVE_BIOS, 0x01, 0, 0, 0)
}

#[must_use]
pub fn clear_bios_829x() -> OutputReport<REPORT_829X_LEN> {
    command_829x(CMD_829X_SAVE_BIOS, 0x00, 0, 0, 0)
}

#[must_use]
pub fn stop_animation_829x() -> OutputReport<REPORT_829X_LEN> {
    command_829x(CMD_829X_ANIM, CMD_829X_STOP_ANIM, 0, 0, 0)
}

#[must_use]
pub fn direct_mode_8291(brightness: u8) -> OutputReport<REPORT_8291_LEN> {
    OutputReport::from_array([
        CMD_8291_MODE,
        POWER_ON_8291,
        DIRECT_MODE,
        0,
        clamp_brightness_8291(brightness),
        0,
        0,
        0,
    ])
}

#[must_use]
pub fn row_data_8291(row_colors: &[u8]) -> OutputReport<ROW_8291_LEN> {
    let mut bytes = [0_u8; ROW_8291_LEN];
    for col in 0..COLS_8291 {
        let idx = col * 3;
        bytes[2 + col] = row_colors[idx + 2];
        bytes[2 + COLS_8291 + col] = row_colors[idx + 1];
        bytes[2 + COLS_8291 * 2 + col] = row_colors[idx];
    }
    OutputReport::from_array(bytes)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Direct8291 {
    pub mode: OutputReport<REPORT_8291_LEN>,
    pub rows: [(OutputReport<REPORT_8291_LEN>, OutputReport<ROW_8291_LEN>); ROWS],
}

impl Direct8291 {
    /// Builds the native Direct feature and output reports for ITE 8291.
    ///
    /// # Errors
    ///
    /// Returns [`ColorCountError`] unless `color_data` is `6 * 21 * 3` RGB bytes.
    pub fn from_packed(color_data: &[u8], brightness: u8) -> Result<Self, ColorCountError> {
        require_packed(color_data, LEDS_8291)?;
        let rows = std::array::from_fn(|row| {
            let start = row * COLS_8291 * 3;
            let end = start + COLS_8291 * 3;
            (
                row_select_8291(u8::try_from(row).unwrap_or(0)),
                row_data_8291(&color_data[start..end]),
            )
        });
        Ok(Self {
            mode: direct_mode_8291(brightness),
            rows,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Direct829x {
    pub brightness: OutputReport<REPORT_829X_LEN>,
    pub leds: Vec<OutputReport<REPORT_829X_LEN>>,
}

impl Direct829x {
    /// Builds the native Direct brightness and per-key feature reports for ITE 829x.
    ///
    /// # Errors
    ///
    /// Returns [`ColorCountError`] unless `color_data` is `6 * 20 * 3` RGB bytes.
    pub fn from_packed(
        color_data: &[u8],
        brightness: u8,
        speed: u8,
    ) -> Result<Self, ColorCountError> {
        require_packed(color_data, LEDS_829X)?;
        let mut leds = Vec::with_capacity(LEDS_829X);
        for row in 0..ROWS {
            for col in 0..COLS_829X {
                let idx = (row * COLS_829X + col) * 3;
                leds.push(command_829x(
                    CMD_829X_SET_LED,
                    led_id_829x(
                        u8::try_from(row).unwrap_or(0),
                        u8::try_from(col).unwrap_or(0),
                    ),
                    color_data[idx],
                    color_data[idx + 1],
                    color_data[idx + 2],
                ));
            }
        }
        Ok(Self {
            brightness: brightness_speed_829x(brightness, speed),
            leds,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Effect829xRequest<'a> {
    pub mode: u8,
    pub colors: &'a [Rgb8],
    pub direction: u8,
    pub color_mode: ModeColorMode,
    pub previous_mode: u8,
}

#[must_use]
pub fn effect_829x(request: Effect829xRequest<'_>) -> Vec<OutputReport<REPORT_829X_LEN>> {
    let mut reports = Vec::new();
    let mode_changed = request.mode != request.previous_mode;
    let use_custom_color =
        request.color_mode != ModeColorMode::Random && !request.colors.is_empty();

    if mode_changed
        && let Some((_, anim_id)) = ANIM_MODES_829X
            .iter()
            .copied()
            .find(|(mode, _)| *mode == request.mode)
    {
        reports.push(command_829x(CMD_829X_ANIM, anim_id, 0, 0, 0));
    }

    if request.mode == MODE_829X_WAVE || request.mode == MODE_829X_RAINBOW_GRAD {
        push_direction_color(
            &mut reports,
            CMD_829X_WAVE_COLOR,
            request.direction,
            &WAVE_DIRECTION_IDX,
            use_custom_color,
            request.colors.first().copied(),
        );
    }

    if request.mode == MODE_829X_SNAKE {
        push_direction_color(
            &mut reports,
            CMD_829X_SNAKE_COLOR,
            request.direction,
            &SNAKE_DIRECTION_IDX,
            use_custom_color,
            request.colors.first().copied(),
        );
    }

    if request.mode == MODE_829X_BREATH {
        reports.push(slot_or_plain(
            0x0A,
            COLOR_CUSTOM_829X,
            use_custom_color,
            request.colors.first().copied(),
        ));
    }

    if request.mode == MODE_829X_BLINK {
        reports.push(slot_or_plain(
            0x0B,
            COLOR_CUSTOM_829X,
            use_custom_color,
            request.colors.first().copied(),
        ));
    }

    if request.mode == MODE_829X_RANDOM
        && use_custom_color
        && let Some(color) = request.colors.first()
    {
        reports.push(command_829x(
            CMD_829X_RANDOM_COLOR,
            COLOR_SLOT_BASE_829X,
            color.r,
            color.g,
            color.b,
        ));
    }

    if request.mode == MODE_829X_SCAN {
        for (index, color) in request.colors.iter().take(2).enumerate() {
            reports.push(command_829x(
                CMD_829X_SCAN_COLOR,
                COLOR_SLOT_BASE_829X + u8::try_from(index).unwrap_or(0),
                color.r,
                color.g,
                color.b,
            ));
        }
    }

    if request.mode == MODE_829X_FN_COLOR
        && let Some(color) = request.colors.first()
    {
        reports.push(command_829x(CMD_829X_ANIM, CMD_829X_CLEAR, 0, 0, 0));
        for key in FN_KEYS_829X {
            reports.push(command_829x(
                CMD_829X_SET_LED,
                key,
                color.r,
                color.g,
                color.b,
            ));
        }
    }

    reports
}

fn push_direction_color(
    reports: &mut Vec<OutputReport<REPORT_829X_LEN>>,
    cmd: u8,
    direction: u8,
    table: &[u8],
    use_custom_color: bool,
    color: Option<Rgb8>,
) {
    let Some(&idx) = table.get(usize::from(direction)) else {
        return;
    };
    let base = if use_custom_color {
        COLOR_SLOT_BASE_829X
    } else {
        PRESET_SLOT_BASE_829X
    };
    let slot = base.saturating_add(idx);
    if use_custom_color {
        if let Some(color) = color {
            reports.push(command_829x(cmd, slot, color.r, color.g, color.b));
        }
    } else {
        reports.push(command_829x(cmd, slot, 0, 0, 0));
    }
}

fn slot_or_plain(
    cmd: u8,
    slot: u8,
    use_custom_color: bool,
    color: Option<Rgb8>,
) -> OutputReport<REPORT_829X_LEN> {
    if use_custom_color && let Some(color) = color {
        return command_829x(cmd, slot, color.r, color.g, color.b);
    }
    command_829x(cmd, 0, 0, 0, 0)
}

fn require_packed(color_data: &[u8], leds: usize) -> Result<(), ColorCountError> {
    let expected = leds * 3;
    if color_data.len() == expected {
        Ok(())
    } else {
        Err(ColorCountError {
            expected,
            actual: color_data.len(),
        })
    }
}
