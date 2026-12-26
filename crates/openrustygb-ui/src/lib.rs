//! egui/eframe shell and the Rust plugin host.
//!
//! The window is drawn with `eframe`. Plugin manifests are `.orp.json` text files.
//! Shared libraries and `Qt` plugin binaries are refused and are not loaded.
//! This crate does not open a device or a socket. The caller supplies the functions
//! that list devices, preview wheel lighting, and store named profiles.

#![forbid(unsafe_code)]

mod lighting;
mod plugins;
mod profiles;
mod shell;
mod text;
mod view;

pub use plugins::{PluginError, PluginRecord, Scan, load_manifest, scan_directory};
pub use profiles::ProfileStore;
pub use shell::{
    DeviceList, DeviceSource, ShellModel, WINDOW_TITLE, WheelPreview, check_desktop, paint_shell,
    run_desktop, run_live_shell, run_shell, run_shell_with_plugins, shell_lines,
};
