//! Cooler Master HID family (native `CoolerMasterController`).
//!
//! Every device here writes 65-byte HID output reports (`hid_write`). This crate
//! does not open a HID device and does not send feature reports. GPU detectors
//! match interface only. MP750 mats match usage only. Commented MM531 does not match.
//!
//! [`apply_direct`] dispatches on [`DirectRequest`], which is the kind a single
//! `set-cooler-master` command can switch on.

#![forbid(unsafe_code)]

pub mod v3;

mod apply;
mod argb;
mod desk;
mod detect;
mod error;
mod gen2;
mod gpu;
mod keyboard;
mod monitor;
mod mouse;
mod mousemat;
mod report;
mod rgb;
mod small_argb;

pub use apply::{DirectRequest, apply_direct, direct_reports};
pub use argb::{
    ARGB_FW0023, ARGB_FW0028, ARGB_PORT_COUNT, ARGB_PORT_MAX_LEDS, apply_argb,
    argb_enter_direct_report, argb_firmware_supported, argb_reports,
};
pub use desk::{GD160_LED_COUNT, GD160_LEDS_PER_SIDE, apply_gd160, gd160_reports};
pub use detect::{
    DEDICATED_LIGHTING, DETECTOR_COUNT, DETECTORS, Detector, IFACE_0, IFACE_1, IFACE_3, Kind,
    PID_ARGB, PID_ARGB_GEN2_A1, PID_ARGB_GEN2_A1_MINI, PID_ARGB_GEN2_A1_V2, PID_GD160,
    PID_GM27_FQS, PID_GPU_6000, PID_GPU_6900, PID_KEYBOARD_CK530, PID_KEYBOARD_CK530_V2,
    PID_KEYBOARD_CK550_V2, PID_KEYBOARD_CK552, PID_KEYBOARD_MK730, PID_KEYBOARD_MK750,
    PID_KEYBOARD_MK850, PID_KEYBOARD_PRO_L, PID_KEYBOARD_PRO_L_WHITE, PID_KEYBOARD_PRO_S,
    PID_KEYBOARD_SK620_B, PID_KEYBOARD_SK620_W, PID_KEYBOARD_SK622_B, PID_KEYBOARD_SK622_W,
    PID_KEYBOARD_SK630, PID_KEYBOARD_SK650, PID_KEYBOARD_SK652, PID_KEYBOARD_SK653, PID_MM530,
    PID_MM531, PID_MM711, PID_MM712, PID_MM720, PID_MM730, PID_MP750_L, PID_MP750_MEDIUM,
    PID_MP750_XL, PID_RGB, PID_SMALL_ARGB, USAGE_1, USAGE_2, USAGE_PAGE_FF00, USAGE_PAGE_FF0A,
    USAGE_PAGE_FF01, VID, match_detector, match_kind, matches,
};
pub use error::{ApplyError, ColorCount, ProtocolError};
pub use gen2::{
    GEN2_CHANNEL_COUNT, GEN2_CHANNEL_GAP_MS, GEN2_CHANNEL_MAX_LEDS, GEN2_MODE_GAP_MS,
    GEN2_PACKET_GAP_MS, GEN2_PACKETS_PER_CHANNEL, apply_argb_gen2_a1, argb_gen2_a1_reports,
    gen2_direct_mode_report,
};
pub use gpu::{
    GPU_DIRECT_BRIGHTNESS, GPU_DIRECT_MODE, GPU_DIRECT_SPEED, GPU_LED_COUNT, apply_gpu,
    gpu_direct_reports, gpu_reports,
};
pub use keyboard::{
    KEYBOARD_V1_LED_COUNT, KEYBOARD_V2_LED_COUNT, KEYBOARD_V2_WIRE_COLOR_BYTES, apply_keyboard_v1,
    apply_keyboard_v2, keyboard_v1_reports, keyboard_v2_reports,
};
pub use monitor::{MONITOR_LED_COUNT, apply_monitor, monitor_reports};
pub use mouse::{
    apply_mouse, apply_mouse_711, apply_mouse_712, mouse_711_reports, mouse_712_reports,
    mouse_led_count, mouse_reports,
};
pub use mousemat::{
    MOUSEMAT_LED_COUNT, MOUSEMAT_NORMAL_SPEED, apply_mousemat, mousemat_report, mousemat_reports,
};
pub use report::REPORT_LEN;
pub use rgb::{RGB_LED_COUNT, apply_rgb, rgb_reports};
pub use small_argb::{
    SMALL_ARGB_DIRECT_FIRMWARE, SMALL_ARGB_MAX_LEDS, apply_small_argb, small_argb_direct_supported,
    small_argb_reports,
};

#[cfg(test)]
mod tests;
