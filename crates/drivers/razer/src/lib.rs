//! Razer `HID` family (native `RazerController`).
//!
//! The matcher follows the 200 compiled detector rows. Packet builders reproduce
//! the standard report, the Kraken reports, and the Hanbo zone report. This crate
//! does not open `HID`.

#![forbid(unsafe_code)]

mod detect;
mod devices;
mod packet;

pub use detect::{DETECTORS, Detector, Kind, RAZER_VID, match_detector};
pub use devices::{DEVICES, Device, Matrix, device, led_id, max_brightness, report_index};
pub use packet::{
    ARGB_REPORT_LEN, ApplyError, BuiltReport, HANBO_REPORT_LEN, KRAKEN_REPORT_LEN,
    KRAKEN_V3_REPORT_LEN, KRAKEN_V4_REPORT_LEN, PrepareError, REPORT_LEN, ReportSink, SinkError,
    addressable_sizes, addressable_startup, apply_direct, direct_reports, hanbo_zone,
    kraken_static, kraken_v3_direct, kraken_v3_wave, kraken_v4_direct, kraken_v4_wave, off_reports,
    static_reports, wave_reports,
};
