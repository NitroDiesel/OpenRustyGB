//! `Lian Li` Uni Hub, Strimer, screen, and GA II family (native `LianLiController`).
//!
//! Startup registrations are the two `USB` detectors and the nine `HID` rows.
//! The AL v1.0 firmware path constructs the AL10 `USB` detector only after that
//! string is read. This crate does not open `HID` or `USB`.

#![forbid(unsafe_code)]

mod detect;
mod packet;

pub use detect::{
    AlFirmware, DETECTORS, Detector, ENE_VID, Kind, NUVOTON_VID, al_firmware, match_hid, match_usb,
    sl_keeps_controller,
};
pub use packet::{
    ApplyError, ControlWrite, PrepareError, ReportSink, ScreenUpdate, SlColor, al_color,
    al10_fan_colors, al10_fan_count, al10_init, al10_mode_index, gaii_rainbow, gaii_static,
    hub_color, hub_commit, hub_fan_count, infinity_start, screen_packets, sl_activate, sl_color,
    sl_mode, slv2_start, strimer_apply, strimer_direct, strimer_mode, write_sl_color,
};
