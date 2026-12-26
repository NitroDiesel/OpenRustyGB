//! `SteelSeries` `HID` family (native `SteelSeriesController`).
//!
//! The matcher follows the compiled detector rows. `_I` rows match vendor, product,
//! and interface. `_IPU` rows also match usage page `FFC0` and usage 1. Packet
//! builders reproduce the native color reports. This crate does not open `HID`.

#![forbid(unsafe_code)]

mod detect;
mod packet;

pub use detect::{
    AeroxWireless, AeroxWirelessModel, DETECTORS, Detector, Kind, STEELSERIES_VID,
    aerox_wireless_from_product, match_detector,
};
pub use packet::{
    ApexQuirk, ApplyError, Color32, NovaUpdate, PrepareError, ReportSink, SinkError,
    aerox_wireless_brightness, aerox_wireless_color, aerox_wireless_effect, aerox_wireless_save,
    aerox3_brightness, aerox3_color, aerox3_save, aerox5_brightness, aerox5_color, aerox5_save,
    apex_brightness, apex_deinit, apex_direct, apex_firmware_quirk, apex_init, apex_m_direct,
    apex_m_enable, apex_quirk, apex_region_product, apex8_brightness, apex8_color, arctis5_color,
    nova3_blue, nova3_breathe, nova3_direct, nova3_off, nova3_orange, nova3_rainbow, nova3_save,
    old_apex_zones, qck_colors, rival_color, rival_effect, rival_save, rival3_color, rival3_effect,
    rival5_brightness, rival5_direct, rival5_rainbow, rival5_reactive, rival5_zone, rival600_color,
    rival650_color, rival700_color, sensei_color, sensei_effect, sensei_save, siberia_color,
    tzone_color, tzone_save, write_aerox5, write_qck,
};
