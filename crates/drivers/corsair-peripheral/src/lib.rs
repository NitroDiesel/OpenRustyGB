//! Corsair peripheral V1 HID (`Controllers/CorsairPeripheralController`).
//!
//! Detection follows the native family: interface 1 usage page `0xFFC2` for
//! keyboards and mice, usage page only for MM800/ST100, interface only for
//! K65 Mini, and interface 1 usage page `0xFF42` for K55 RGB PRO XT. This crate
//! does not open HID devices. Packet builders and `OutputWriter` calls are the
//! send path.

#![forbid(unsafe_code)]

mod devices;
mod protocol;

#[cfg(test)]
mod tests;

pub use devices::{
    DEVICES, Device, GLAIVE_RGB_PID, GLAIVE_RGB_PRO_PID, HARPOON_RGB_PID, HARPOON_RGB_PRO_PID,
    INTERFACE, IRONCLAW_RGB_PID, K55_PRO_XT_USAGE_PAGE, K55_RGB_PID, K55_RGB_PRO_XT_PID,
    K65_LUX_RGB_PID, K65_MINI_PID, K65_RGB_PID, K65_RGB_RAPIDFIRE_PID, K68_RED_PID,
    K68_RED_SHADOW_PID, K68_RGB_PID, K70_LUX_PID, K70_LUX_RGB_PID, K70_RGB_MK2_LP_PID,
    K70_RGB_MK2_PID, K70_RGB_MK2_SE_PID, K70_RGB_PID, K70_RGB_RAPIDFIRE_PID, K95_PLATINUM_PID,
    K95_PLATINUM_SE_PID, K95_RGB_PID, KeyboardLayout, Kind, M65_PID, M65_PRO_PID,
    M65_RGB_ELITE_PID, MATCHES, MM800_RGB_POLARIS_PID, NIGHTSWORD_PID, SABRE_RGB_PID,
    SCIMITAR_ELITE_RGB_PID, SCIMITAR_PRO_RGB_PID, SCIMITAR_RGB_PID, ST100_PID, STRAFE_MK2_PID,
    STRAFE_PID, STRAFE_RED_PID, USAGE_PAGE, VID, match_model, matches,
};
pub use protocol::{
    COLOR_BANK_BYTES, COLOR_BANK_SIZE, COMMAND_STREAM, COMMAND_WRITE, K55_PRO_XT_FIRST_PAYLOAD,
    K55_PRO_XT_NEXT_PAYLOAD, K55_PRO_XT_WIRE_BYTES, K65_MINI_POSITIONS, K65_MINI_REPORT_LEN,
    K65_WRITE_COMMAND, LIGHTING_CONTROL_SOFTWARE, PLANE_LEN, PROPERTY_LIGHTING_CONTROL,
    PROPERTY_SPECIAL_FUNCTION, PROPERTY_SUBMIT_KBZONES_COLOR_24, PROPERTY_SUBMIT_KEYBOARD_COLOR_24,
    PROPERTY_SUBMIT_MOUSE_COLOR, REPORT_LEN, ReportError, WriteError, apply_direct, apply_k65_mini,
    direct_reports, k55_k95_identifier_reports, k55_k95_setup_header, k55_pro_xt_init,
    k55_zone_report, k65_mini_direct_reports, k65_mini_init, lighting_control_report, mouse_report,
    mousemat_report, special_function_report,
};
