//! Corsair peripheral V2 HID (`Controllers/CorsairPeripheralV2Controller`).
//!
//! Detection is `REGISTER_HID_DETECTOR_IP`: VID `0x1B1C`, interface 1, usage
//! page `0xFF42`. Usage is not part of the detector. This crate does not open
//! HID devices.
//!
//! Direct is the path native actually sends. `UpdateHWMode` returns after
//! `SetRenderMode(SW)` when the mode is Direct. The hardware-effect body is
//! commented out, and `DeviceUpdateMode` is empty. Static is still advertised
//! on hardware controllers because the RGB controller registers the mode.

#![forbid(unsafe_code)]

mod devices;
mod protocol;

#[cfg(test)]
mod tests;

pub use devices::{
    ControllerFamily, DARK_CORE_RGB_PID, DARK_CORE_RGB_PRO_PID, DEVICES, Device,
    HARPOON_WIRELESS_PID, INTERFACE, IRONCLAW_WIRELESS_PID, K55_RGB_PRO_PID, K57_RGB_WIRED_PID,
    K57_RGB_WIRELESS_PID, K60_RGB_PRO_LP_PID, K60_RGB_PRO_PID, K60_RGB_PRO_TKL_B_PID,
    K60_RGB_PRO_TKL_W_PID, K70_CORE_RGB_PID, K70_CORE_RGB_TKL_PID, K70_RGB_PRO_PID,
    K70_RGB_PRO_V2_PID, K70_RGB_TKL_CS_PID, K70_RGB_TKL_PID, K95_PLATINUM_XT_PID, K100_MXRED_PID,
    K100_OPTICAL_V1_PID, K100_OPTICAL_V2_PID, KATAR_PRO_PID, KATAR_PRO_V2_PID, KATAR_PRO_XT_PID,
    M55_RGB_PRO_PID, M65_RGB_ULTRA_WIRED_PID, M65_RGB_ULTRA_WIRELESS_PID, M75_GAMING_MOUSE_PID,
    MATCHES, MM700_3XL_PID, MM700_PID, SLIPSTREAM_WIRELESS_PID1, SLIPSTREAM_WIRELESS_PID2,
    SLIPSTREAM_WIRELESS_V2_PID1, USAGE_PAGE, VID, Zone, match_model, matches,
};
pub use protocol::{
    ADDR_LAYOUT, ADDR_PRODUCT, ADDR_VENDOR, BLK_W1_DATA_OFFSET, BLK_WN_DATA_OFFSET, BRIGHTNESS_MAX,
    BRIGHTNESS_MIN, CMD_BLK_W1, CMD_BLK_WN, CMD_GET, CMD_SET, CMD_START_TX, CMD_STOP_TX,
    DRAIN_LIMIT, DirectLayout, DirectParams, Error, K57_WRITE_CMD, KEEPALIVE_POLL, KeyboardLayout,
    LAYOUT_ABNT, LAYOUT_ANSI, LAYOUT_ISO, LAYOUT_JIS, LIGHT_CTRL1, LIGHT_CTRL2, LIGHTING_INIT,
    LinkState, MODE_BREATHING, MODE_DIRECT, MODE_FLASHING, MODE_RAIN, MODE_RAINBOW, MODE_REACTIVE,
    MODE_RIPPLE, MODE_SPECTRUM, MODE_SPIRAL, MODE_STATIC, MODE_VISOR, MODE_WATERCOLOR, PACKET_SIZE,
    RenderMode, ReportError, TIMEOUT_MS, TIMEOUT_SHORT_MS, TRIPLET_HEADER_LEN, UPDATE_PERIOD,
    VALUE_MODE, WRITE_SIZE, WRITE_WIRED_ID, WRITE_WIRELESS_ID, address_report, apply_direct,
    block_write_reports, colour_block_payload, description, direct_layout, keyboard_layout,
    light_ctrl_after_probe, lighting_control, link_from_reported_pid, parse_address_reply,
    pkt_sze_from_read_len, protocol_error_string, render_mode, start_transaction, stop_transaction,
    triplet_payload,
};
