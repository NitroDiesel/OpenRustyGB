//! ASUS Aura `USB` `HID` family (native `AsusAuraUSBController`).
//!
//! The matcher follows the 99 compiled detector rows. Packet builders reproduce
//! the direct and effect reports. This crate does not open `HID`.

#![forbid(unsafe_code)]

pub mod lc_iii;

mod detect;
mod packet;

pub use detect::{AURA_VID, DETECTORS, Detector, Kind, match_detector, tuf_per_led};
pub use packet::{
    ApplyError, MouseMode, PrepareError, ReportSink, addressable_effect, ally_brightness,
    ally_init, ally_leds, ally_mode, direct_packets, headset_direct, keyboard_frames,
    mainboard_color, mainboard_commit, mainboard_effect, monitor_apply, monitor_begin, monitor_led,
    mouse_direct, mouse_mode, mouse_save, mousemat_direct, ryuo_direct, ryuo_mode, spatha_direct,
    strix_direct, strix_mode, tuf_leds, write_mousemat,
};
