//! egui/eframe window.
//!
//! `run_desktop` is the desktop entry. Tests drive `paint_shell` and the window
//! layout through an `egui` context and do not open a window.

use std::path::PathBuf;

use eframe::egui;
use openrustygb_domain::Lighting;

use crate::plugins::{PluginRecord, Scan};
use crate::profiles::ProfileStore;
use crate::text::clean_text;
use crate::view::{ShellView, apply_style};

/// Window title passed to `eframe`.
pub const WINDOW_TITLE: &str = "OpenRustyGB";

/// Result of one read-only device enumeration.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DeviceList {
    /// Product labels, one per row.
    pub products: Vec<String>,
    /// Exactly one Haste 2 lighting endpoint was listed, so a preview is offered.
    pub wheel_available: bool,
}

/// Lists devices for the Refresh button, or gives the reason it could not.
///
/// It runs on a worker thread, one call at a time. It must only enumerate: the
/// window tells the user that a refresh does not open devices or change lighting.
pub type DeviceSource = fn() -> Result<DeviceList, String>;

/// Shows one lighting on the Haste 2 wheel for three seconds, without saving it.
///
/// It runs on a worker thread, only after the user presses the preview button, and
/// never while a refresh or another preview runs. It must check the device again and
/// return by itself after about three seconds: closing the window waits for it.
/// An effect starts at the beginning of its cycle, as the picture in the window does.
/// `Ok` means the lighting was sent, not that the wheel visibly changed.
pub type WheelPreview = fn(Lighting) -> Result<(), String>;

/// State drawn by the shell.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShellModel {
    /// Device names from a read-only enumeration.
    pub devices: Vec<String>,
    /// The latest enumeration failed. Any `devices` are from an earlier one.
    pub inventory_failed: bool,
    /// The listing holds exactly one Haste 2 lighting endpoint. Not used while
    /// `inventory_failed` is set.
    pub wheel_available: bool,
    /// Loaded Rust plugin manifests.
    pub plugins: Vec<PluginRecord>,
    /// Refused plugin files. [`ShellModel::from_scan`] writes `name: reason`.
    pub refused: Vec<String>,
}

impl ShellModel {
    /// Build the model from device names and a plugin scan.
    #[must_use]
    pub fn from_scan(devices: Vec<String>, scan: Scan) -> Self {
        let mut model = Self {
            devices,
            inventory_failed: false,
            wheel_available: false,
            plugins: Vec::new(),
            refused: Vec::new(),
        };
        model.set_scan(scan);
        model
    }

    /// Replace the plugin lists with a newer scan.
    pub(crate) fn set_scan(&mut self, scan: Scan) {
        self.plugins = scan.loaded;
        self.refused = scan
            .refused
            .into_iter()
            .map(|(name, error)| {
                // Leave room for the reason and preserve the file extension.
                let mut label = clean_text(&name);
                if let Some((cut, _)) = label.char_indices().nth(96)
                    && let Some((tail, _)) = label.char_indices().rev().nth(19)
                    && tail > cut
                {
                    label.replace_range(cut..tail, "…");
                }
                format!("{label}: {error}")
            })
            .collect();
    }
}

/// Lines of the plain-text report. The painter and the tests share this list.
///
/// Each device, plugin, or refused file takes one line, whatever its name holds.
#[must_use]
pub fn shell_lines(model: &ShellModel) -> Vec<String> {
    let mut lines = vec![
        WINDOW_TITLE.to_string(),
        "This window does not load Qt plugins.".to_string(),
        "Enumeration does not write.".to_string(),
        "Devices are HID products, grouped by name and VID:PID. Lighting support is not confirmed."
            .to_string(),
    ];
    match (model.inventory_failed, model.devices.is_empty()) {
        (true, true) => lines.push("HID inventory unavailable.".to_string()),
        (true, false) => lines.push(
            "The latest HID check failed. These devices are from an earlier check.".to_string(),
        ),
        (false, true) => lines.push("No devices enumerated.".to_string()),
        (false, false) => {}
    }
    for device in &model.devices {
        lines.push(format!("Device {}", clean_text(device)));
    }
    for plugin in &model.plugins {
        lines.push(format!(
            "Plugin {} {}",
            clean_text(&plugin.name),
            clean_text(&plugin.version)
        ));
    }
    for refused in &model.refused {
        lines.push(format!("Refused {}", clean_text(refused)));
    }
    lines
}

/// Draw the plain-text report into an `egui` UI.
pub fn paint_shell(ui: &mut egui::Ui, model: &ShellModel) {
    for line in shell_lines(model) {
        ui.label(line);
    }
}

struct ShellApp {
    view: ShellView,
    smoke_test: bool,
}

impl eframe::App for ShellApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.view.show(ctx);
        if self.smoke_test {
            if ctx.cumulative_frame_nr() >= 2 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }
    }
}

/// Open the native `eframe` window with a fixed device list.
///
/// # Errors
///
/// Returns the `eframe` error when the window cannot be created.
pub fn run_shell(model: ShellModel) -> Result<(), eframe::Error> {
    run_shell_with_plugins(model, None)
}

/// Open a fixed inventory with an optional background plugin scan.
///
/// # Errors
///
/// Returns the `eframe` error when the window cannot be created.
pub fn run_shell_with_plugins(
    model: ShellModel,
    directory: Option<PathBuf>,
) -> Result<(), eframe::Error> {
    open_window(model, directory, None, None, None)
}

/// Open the native `eframe` window and scan a plugin folder in the background.
///
/// With a folder, the window opens on the Plugins tab and shows the folder and the
/// scan result, including a failure. A slow folder does not delay the window.
///
/// The device source runs only when the user asks for a refresh. With a wheel preview,
/// the window has a Lighting tab. Editing works without a device, and the preview button
/// works while the listing holds one Haste 2. If a preview is running when the window
/// closes, this waits for it before returning.
///
/// # Errors
///
/// Returns the `eframe` error when the window cannot be created. A folder that
/// cannot be scanned is shown in the window and is not returned here.
pub fn run_live_shell(
    model: ShellModel,
    directory: Option<PathBuf>,
    source: DeviceSource,
    preview: Option<WheelPreview>,
) -> Result<(), eframe::Error> {
    open_window(model, directory, Some(source), preview, None)
}

/// Open the same window as [`run_live_shell`] with a tab for named lighting profiles.
///
/// Profiles can be browsed, loaded, and saved without a connected wheel. Loading one
/// changes the lighting shown in the window and never starts a preview. If a save is
/// running when the window closes, this waits up to two seconds for it.
///
/// # Errors
///
/// Returns the `eframe` error when the window cannot be created. Folder and profile
/// errors are shown in the window and are not returned here.
pub fn run_desktop(
    model: ShellModel,
    directory: Option<PathBuf>,
    source: DeviceSource,
    preview: Option<WheelPreview>,
    profiles: ProfileStore,
) -> Result<(), eframe::Error> {
    open_window(model, directory, Some(source), preview, Some(profiles))
}

fn open_window(
    model: ShellModel,
    directory: Option<PathBuf>,
    source: Option<DeviceSource>,
    preview: Option<WheelPreview>,
    profiles: Option<ProfileStore>,
) -> Result<(), eframe::Error> {
    run_window(
        ShellView::new(model, source, preview, profiles),
        directory,
        false,
    )
}

/// Launch the native renderer, paint the offline editor and close automatically.
/// There are no device, plugin or filesystem callbacks in this mode.
///
/// # Errors
///
/// Returns the native window or renderer error if startup fails.
pub fn check_desktop() -> Result<(), eframe::Error> {
    let model = ShellModel {
        devices: Vec::new(),
        inventory_failed: false,
        wheel_available: false,
        plugins: Vec::new(),
        refused: Vec::new(),
    };
    let offline = ProfileStore {
        list: || Ok(Vec::new()),
        load: |_| Err("Offline check".into()),
        save: |_, _| Err("Offline check".into()),
    };
    run_window(ShellView::new(model, None, None, Some(offline)), None, true)
}

// winit expects these dynamically loaded libraries to be present. Use its
// fallible loaders first so missing desktop packages don't panic on startup.
#[cfg(target_os = "linux")]
fn check_keyboard_libraries() -> Result<(), eframe::Error> {
    let missing = |message: &'static str| eframe::Error::AppCreation(message.into());
    if xkbcommon_dl::xkbcommon_option().is_none()
        || xkbcommon_dl::xkbcommon_compose_option().is_none()
    {
        return Err(missing(
            "Install the libxkbcommon runtime (Debian/Ubuntu: libxkbcommon0).",
        ));
    }
    let wayland = std::env::var("WAYLAND_DISPLAY")
        .or_else(|_| std::env::var("WAYLAND_SOCKET"))
        .is_ok_and(|v| !v.is_empty());
    if !wayland
        && std::env::var("DISPLAY").is_ok_and(|v| !v.is_empty())
        && xkbcommon_dl::x11::xkbcommon_x11_option().is_none()
    {
        return Err(missing(
            "X11 needs libxkbcommon-x11 (Debian/Ubuntu: libxkbcommon-x11-0).",
        ));
    }
    Ok(())
}

fn run_window(
    mut view: ShellView,
    directory: Option<PathBuf>,
    smoke_test: bool,
) -> Result<(), eframe::Error> {
    #[cfg(target_os = "linux")]
    check_keyboard_libraries()?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1060.0, 670.0])
            .with_min_inner_size([420.0, 320.0]),
        ..eframe::NativeOptions::default()
    };
    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(move |creation| {
            apply_style(&creation.egui_ctx);
            if let Some(directory) = directory {
                view.open_plugin_folder(directory, &creation.egui_ctx);
            }
            Ok(Box::new(ShellApp { view, smoke_test }))
        }),
    )
}

#[cfg(test)]
mod tests {
    use eframe::egui::{self, CentralPanel, RawInput, Rect, Vec2};

    use super::{ShellModel, WINDOW_TITLE, paint_shell, shell_lines};
    use crate::plugins::{PluginError, PluginRecord, Scan};

    fn demo_model() -> ShellModel {
        ShellModel::from_scan(
            vec!["Demo Keyboard".to_string()],
            Scan {
                loaded: vec![PluginRecord {
                    name: "Demo".to_string(),
                    version: "1.0".to_string(),
                    description: "Rust plugin".to_string(),
                    api_version: 1,
                }],
                refused: vec![("demo.so".to_string(), PluginError::NativeBinary)],
            },
        )
    }

    #[test]
    fn shell_lines_and_egui_paint_include_the_no_qt_notice() {
        let model = demo_model();
        let lines = shell_lines(&model);
        assert!(
            lines
                .iter()
                .any(|line| line.contains("does not load Qt plugins"))
        );
        assert!(lines.iter().any(|line| line.contains("Demo Keyboard")));
        assert!(lines.iter().any(|line| line.contains("Refused demo.so")));
        assert_eq!(lines[0], WINDOW_TITLE);

        let ctx = egui::Context::default();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                Vec2::new(800.0, 600.0),
            )),
            ..RawInput::default()
        };
        let output = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| paint_shell(ui, &model));
        });
        assert!(!output.shapes.is_empty());
    }

    #[test]
    fn report_gives_reasons_and_makes_no_lighting_claim() {
        let lines = shell_lines(&demo_model());
        assert!(lines.contains(
            &"Refused demo.so: native and Qt plugin binaries are not loaded".to_string()
        ));
        assert!(
            lines
                .iter()
                .any(|line| line.contains("Lighting support is not confirmed"))
        );
    }

    #[test]
    fn report_separates_an_old_device_list_from_no_list() {
        let mut model = demo_model();
        model.inventory_failed = true;
        let report = shell_lines(&model).join("\n");
        assert!(report.contains("These devices are from an earlier check"));
        assert!(report.contains("Device Demo Keyboard"));

        model.devices.clear();
        let report = shell_lines(&model).join("\n");
        assert!(report.contains("HID inventory unavailable."));
        assert!(!report.contains("earlier check"));
    }

    #[test]
    fn a_device_name_cannot_add_report_lines() {
        let mut model = demo_model();
        let before = shell_lines(&model).len();
        model.devices[0] = "Mouse\nPlugin Fake 1.0".to_string();
        let lines = shell_lines(&model);
        assert_eq!(lines.len(), before);
        assert!(lines.iter().all(|line| !line.contains('\n')));
    }
}
