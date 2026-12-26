//! Logitech `HID` family (native `LogitechController`).
//!
//! The matcher follows the 63 compiled detector rows. Specific vendor and product
//! rows run before generic `HID++` rows. Packet builders reproduce the per-model
//! reports. This crate does not open `HID`.

#![forbid(unsafe_code)]

mod detect;
mod packet;

pub use detect::{
    DETECTORS, Detector, Kind, LOGITECH_VID, X56_VID, active_detectors, match_detector,
};
pub use packet::{
    ApplyError, BuiltReport, FAP_LEN, G203L_LEN, G600_LEN, G810_FRAME_LEN, G810_ORION, G815_LEN,
    G910_ORION, G915_WIRED, G915_WIRELESS, G915Link, G933_LEN, HidppWave, OrionBytes, PrepareError,
    ReportSink, SinkError, X56_LEN, apply_reports, fap_direct, g203l_colors, g203l_mode,
    g213_direct, g600_mode, g810_commit, g810_frame, g810_mode, g815_commit, g815_led, g915_led,
    g933_direct, g933_mode, hidpp_static, hidpp_wave, lightsync_mode, x56_color, x56_save,
};
