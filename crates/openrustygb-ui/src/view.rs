//! Window layout, filtering, and the background refresh, preview, and plugin scan.
//!
//! Row text is prepared when the model changes, and lists draw only the rows in
//! view, so the cost of a frame does not grow with the number of entries.

mod chrome;
mod mouse;

use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use eframe::egui::{
    self, Align, Button, CentralPanel, CollapsingHeader, Color32, Event, Frame, Id, Key, Label,
    Layout, Modifiers, RichText, ScrollArea, TextEdit, TextStyle, Theme, TopBottomPanel, Ui,
};
use openrustygb_domain::Lighting;

use crate::lighting::{LightingEditor, describe, spinner};
use crate::plugins::{PluginError, Scan, is_manifest_name, scan_directory};
use crate::profiles::{ProfilePanel, ProfileStore, profile_name_id};
use crate::shell::{DeviceList, DeviceSource, ShellModel, WINDOW_TITLE, WheelPreview, shell_lines};
use crate::text::clean_text;

/// Width of the "Valid" / "Refused" column.
const STATUS_WIDTH: f32 = 64.0;
/// The device and profile lists keep this height. In a short window the whole tab scrolls.
pub(crate) const MIN_LIST_HEIGHT: f32 = 72.0;
/// Below this tab height the editor uses a small swatch, and the Profiles tab starts with
/// its editor closed.
const TALL_TAB: f32 = 360.0;

const QUIT_NGENUITY: &str = "Quit NGENUITY first. Nothing is saved to the mouse.";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Tab {
    Lighting,
    Profiles,
    Devices,
    Plugins,
    Report,
}

/// One plugin row. The status word is drawn separately from the text.
struct PluginRow {
    refused: bool,
    text: String,
}

/// Outcome of the last plugin scan started from this window.
enum ScanState {
    /// No scan has been started here. The lists come from startup.
    Startup,
    Running(ScanJob),
    Finished(PathBuf),
    /// The lists still show the scan before this one.
    Failed(String),
}

struct ScanJob {
    directory: PathBuf,
    result: Receiver<Result<Scan, PluginError>>,
}

/// Outcome of the last device refresh started from this window.
///
/// Whether the list itself is out of date is [`ShellModel::inventory_failed`].
enum RefreshState {
    /// No refresh has been started here. The list comes from startup.
    Startup,
    Running(Receiver<Result<DeviceList, String>>),
    /// What the refresh changed.
    Finished(String),
    Failed(String),
}

/// Outcome of the last wheel preview. Starting a refresh clears it.
enum PreviewState {
    Idle,
    Running(JoinHandle<Result<Lighting, String>>),
    /// What was sent. This is not evidence of a visible change.
    Sent(String),
    Failed(String),
}

/// Everything the window remembers between frames.
pub(crate) struct ShellView {
    model: ShellModel,
    /// Absent when the device list is fixed. Refresh is not offered then.
    source: Option<DeviceSource>,
    refresh: RefreshState,
    /// Absent when the caller offers no wheel preview.
    wheel_preview: Option<WheelPreview>,
    /// Shared by the Lighting and Profiles tabs.
    editor: LightingEditor,
    artwork: mouse::Artwork,
    preview: PreviewState,
    /// Absent when the caller offers no profile storage. The tab is hidden then.
    profiles: Option<ProfilePanel>,
    tab: Tab,
    devices: Vec<String>,
    device_filter: String,
    /// Indices into `devices` that match `device_filter`.
    visible_devices: Vec<usize>,
    plugins: Vec<PluginRow>,
    plugin_folder: String,
    scan: ScanState,
    report: Vec<String>,
    /// Feedback for copy and drop actions. Cleared when the tab changes.
    notice: String,
    /// Focused control that was last scrolled into view.
    revealed: Option<Id>,
}

impl ShellView {
    pub(crate) fn new(
        model: ShellModel,
        source: Option<DeviceSource>,
        wheel_preview: Option<WheelPreview>,
        profiles: Option<ProfileStore>,
    ) -> Self {
        let tab = if wheel_preview.is_some() || profiles.is_some() {
            Tab::Lighting
        } else {
            Tab::Devices
        };
        let mut view = Self {
            source,
            refresh: RefreshState::Startup,
            wheel_preview,
            editor: LightingEditor::new(Lighting::default()),
            artwork: mouse::Artwork::default(),
            preview: PreviewState::Idle,
            profiles: profiles.map(ProfilePanel::new),
            visible_devices: Vec::new(),
            devices: Vec::new(),
            tab,
            device_filter: String::new(),
            plugins: Vec::new(),
            plugin_folder: String::new(),
            scan: ScanState::Startup,
            report: Vec::new(),
            notice: String::new(),
            revealed: None,
            model,
        };
        view.update_device_rows();
        view.update_plugin_rows();
        view.report = shell_lines(&view.model);
        view
    }

    /// Draw one frame.
    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        let tab_before = self.tab;
        self.poll_refresh();
        self.poll_preview(ctx);
        if let Some(profiles) = &mut self.profiles {
            profiles.poll(ctx, &mut self.editor.lighting);
        }
        self.poll_scan();
        self.take_dropped_folder(ctx);
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::F)) {
            self.tab = Tab::Devices;
            ctx.memory_mut(|memory| memory.request_focus(device_filter_id()));
        }
        if self.profiles.is_some()
            && ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::S))
        {
            self.open_save_field(ctx);
        }
        if self.source.is_some() && ctx.input(f5_pressed) {
            // These tabs show the progress of a refresh themselves.
            if !matches!(self.tab, Tab::Lighting | Tab::Profiles) {
                self.tab = Tab::Devices;
            }
            self.start_refresh(ctx);
        }

        let wide = ctx.content_rect().width() >= 944.0 && ctx.content_rect().height() >= 470.0;
        if wide {
            self.sidebar(ctx);
        } else {
            TopBottomPanel::top("tabs").show(ctx, |ui| self.show_tabs(ui));
        }
        if self.tab != tab_before {
            // The other tab can have its editor closed, with no field to finish the code in.
            self.editor.match_hex();
        }
        if self.tab == Tab::Profiles
            && tab_before != Tab::Profiles
            && let Some(profiles) = &mut self.profiles
        {
            // Files can change while another tab is open.
            profiles.reload();
        }
        if wide {
            self.workspace(ctx);
            return;
        }
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let offers = (self.wheel_preview.is_some(), self.profiles.is_some());
                ui.label(match offers {
                    (true, true) => "Only Preview changes lighting. Only Save writes a file.",
                    (true, false) => "Read-only, except for the wheel preview button.",
                    (false, true) => {
                        "This window does not change lighting. Only Save writes a file."
                    }
                    (false, false) => {
                        "Read-only: this window does not open devices or change lighting."
                    }
                });
                if !self.notice.is_empty() {
                    ui.separator();
                    ui.label(&self.notice);
                }
            });
        });
        CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Lighting => self.show_lighting(ui),
            Tab::Devices => self.show_devices(ui),
            Tab::Profiles => self.show_profiles(ui),
            Tab::Plugins => self.show_plugins(ui),
            Tab::Report => self.show_report(ui),
        });
    }

    fn show_tabs(&mut self, ui: &mut Ui) {
        let before = self.tab;
        ui.horizontal_wrapped(|ui| {
            ui.heading(WINDOW_TITLE);
            ui.separator();
            for (tab, label) in [
                (Tab::Lighting, "Lighting".to_string()),
                (Tab::Profiles, "Profiles".to_string()),
                (
                    Tab::Devices,
                    if self.model.inventory_failed {
                        "HID products".to_string()
                    } else {
                        format!("HID products ({})", self.devices.len())
                    },
                ),
                (
                    Tab::Plugins,
                    format!("Plugins ({})", self.model.plugins.len()),
                ),
                (Tab::Report, "Report".to_string()),
            ] {
                let offered = match tab {
                    Tab::Lighting => self.wheel_preview.is_some() || self.profiles.is_some(),
                    Tab::Profiles => self.profiles.is_some(),
                    Tab::Devices | Tab::Plugins | Tab::Report => true,
                };
                if !offered {
                    continue;
                }
                ui.selectable_value(&mut self.tab, tab, label);
            }
        });
        if self.tab != before {
            self.notice.clear();
        }
    }

    fn show_devices(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        ScrollArea::vertical()
            .id_salt("devices-tab")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let bottom = ui.cursor().top() + height;
                self.show_device_content(ui, bottom);
                self.reveal_focus(ui);
            });
    }

    /// `bottom` is where the tab ends when it is not scrolled.
    fn show_device_content(&mut self, ui: &mut Ui, bottom: f32) {
        ui.label(
            "A snapshot of the HID products the operating system lists. Entries with the same \
             name and VID:PID are combined. A listing does not mean OpenRustyGB can control \
             the lighting.",
        );
        self.show_refresh(ui);
        if self.devices.is_empty() {
            let (title, detail) = match (self.model.inventory_failed, self.source.is_some()) {
                (true, true) => (
                    "HID inventory unavailable",
                    "Choose Refresh to try again. Plugin checks are still available.",
                ),
                (true, false) => (
                    "HID inventory unavailable",
                    "Reopen the window to try again. Plugin checks are still available.",
                ),
                (false, true) => (
                    "No HID products were listed",
                    "Connect a device, then choose Refresh.",
                ),
                (false, false) => (
                    "No HID products were listed",
                    "Connect a device, then close and reopen this window.",
                ),
            };
            empty_state(ui, title, detail);
            return;
        }

        self.show_device_tools(ui);
        if self.visible_devices.is_empty() {
            empty_state(
                ui,
                "No products match this filter",
                "Clear the filter to see every listed product.",
            );
            return;
        }
        if self.visible_devices.len() < self.devices.len() {
            ui.label(format!(
                "Showing {} of {}",
                self.visible_devices.len(),
                self.devices.len()
            ));
        }
        let height = (bottom - ui.cursor().top()).floor().max(MIN_LIST_HEIGHT);
        rows(
            ui,
            "devices",
            height,
            self.visible_devices.len(),
            |ui, range| {
                for index in &self.visible_devices[range] {
                    ui.add(Label::new(&self.devices[*index]).truncate());
                }
            },
        );
    }

    /// Refresh button and its result. The row keeps its place in every state, so the
    /// button does not move when a refresh fails or the list becomes empty.
    fn show_refresh(&mut self, ui: &mut Ui) {
        if self.source.is_some() {
            ui.horizontal_wrapped(|ui| {
                let busy = matches!(self.refresh, RefreshState::Running(_)) || self.previewing();
                let clicked = ui
                    .add_enabled(!busy, Button::new("Refresh"))
                    .on_hover_text("List connected HID products again (F5). Nothing is written.")
                    .clicked();
                if clicked {
                    self.start_refresh(ui.ctx());
                }
                match &self.refresh {
                    RefreshState::Startup => {}
                    RefreshState::Running(_) => {
                        spinner(ui);
                        ui.label("Checking for HID products…");
                    }
                    RefreshState::Finished(summary) => {
                        ui.label(summary);
                    }
                    RefreshState::Failed(message) => {
                        ui.label(RichText::new(message).color(ui.visuals().error_fg_color));
                    }
                }
            });
        }
        if self.model.inventory_failed && !self.devices.is_empty() {
            ui.label("The list below is from an earlier check and may be out of date.");
        }
    }

    /// Lighting editor and preview. Everything but the preview works without a device.
    fn show_lighting(&mut self, ui: &mut Ui) {
        let tall = ui.available_height() >= TALL_TAB;
        ScrollArea::vertical()
            .id_salt("lighting-tab")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.editor.show_swatch(ui, if tall { 96.0 } else { 24.0 });
                    let enabled = !self.previewing();
                    ui.add_enabled_ui(enabled, |ui| self.editor.show_controls(ui));
                    ui.horizontal_wrapped(|ui| {
                        self.show_preview_button(ui);
                        self.show_save_link(ui);
                    });
                    self.show_hint(ui);
                    if let Some(profiles) = &mut self.profiles {
                        profiles.show_current(ui, self.editor.lighting);
                    }
                });
                self.reveal_focus(ui);
            });
    }

    /// The same editor, the save field, and the saved profiles.
    fn show_profiles(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        ScrollArea::vertical()
            .id_salt("profiles-tab")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let bottom = ui.cursor().top() + height;
                let enabled = !self.previewing();
                let tall = height >= TALL_TAB;
                if !tall {
                    // Brings the first profiles into the smallest window.
                    ui.spacing_mut().item_spacing.y = 3.0;
                }
                Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // The closed editor still says what will be saved or previewed.
                    CollapsingHeader::new(describe(self.editor.lighting))
                        .id_salt("profile-lighting")
                        .default_open(tall)
                        .show_unindented(ui, |ui| {
                            ui.add_enabled_ui(enabled, |ui| self.editor.show_controls(ui));
                        });
                    ui.horizontal(|ui| {
                        self.show_preview_button(ui);
                        self.editor.show_swatch(ui, 24.0);
                    });
                    self.show_hint(ui);
                    if let Some(profiles) = &mut self.profiles {
                        profiles.show_current(ui, self.editor.lighting);
                    }
                });
                if let Some(profiles) = &mut self.profiles {
                    profiles.show_save(ui, self.editor.lighting);
                    profiles.show_list(ui, self.editor.lighting, enabled, bottom);
                }
                self.reveal_focus(ui);
            });
    }

    fn show_preview_button(&mut self, ui: &mut Ui) {
        if self.wheel_preview.is_none() {
            return;
        }
        let button = if self.can_preview() {
            Button::new(
                RichText::new("Preview for 3 seconds")
                    .color(chrome::on_accent(ui))
                    .strong(),
            )
            .fill(chrome::accent(ui))
        } else {
            Button::new("Preview for 3 seconds")
        };
        let response = ui
            .add_enabled(self.can_preview(), button)
            .on_hover_text("Show this on the wheel once. A longer cycle is cut off.");
        if response.clicked() {
            // A held Enter or Space key must not start the next preview.
            response.surrender_focus();
            self.start_preview();
        }
    }

    /// Way from the Lighting tab to the save field.
    fn show_save_link(&mut self, ui: &mut Ui) {
        let clicked = self.profiles.is_some()
            && ui
                .button("Save as profile…")
                .on_hover_text("Name this lighting and keep it on this computer (Ctrl+S)")
                .clicked();
        if clicked {
            self.open_save_field(ui.ctx());
        }
    }

    /// Show the Profiles tab with the name field ready for typing.
    fn open_save_field(&mut self, ctx: &egui::Context) {
        self.tab = Tab::Profiles;
        ctx.memory_mut(|memory| memory.request_focus(profile_name_id()));
    }

    /// Result of the last preview, or what a preview needs.
    ///
    /// A refresh and a preview never run together, and a refresh clears the last result.
    fn show_hint(&mut self, ui: &mut Ui) {
        if self.wheel_preview.is_none() {
            return;
        }
        if matches!(self.refresh, RefreshState::Running(_)) {
            ui.horizontal(|ui| {
                spinner(ui);
                ui.label("Checking for HID products…");
            });
            return;
        }
        match &self.preview {
            PreviewState::Running(_) => {
                ui.horizontal(|ui| {
                    spinner(ui);
                    ui.label("Previewing… Closing the window waits for this to end.");
                });
            }
            PreviewState::Sent(message) => {
                ui.label(message);
            }
            PreviewState::Failed(message) => {
                ui.label(RichText::new(message).color(ui.visuals().error_fg_color));
            }
            PreviewState::Idle if self.model.wheel_available && !self.model.inventory_failed => {
                ui.label(QUIT_NGENUITY);
            }
            PreviewState::Idle => self.show_missing_wheel(ui),
        }
    }

    /// Why the preview is off, with the way to check again.
    fn show_missing_wheel(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if let RefreshState::Failed(message) = &self.refresh {
                ui.label(RichText::new(message).color(ui.visuals().error_fg_color));
            } else if self.model.inventory_failed {
                ui.label("Preview is off because the device check failed.");
            } else {
                ui.label("Preview needs one listed Haste 2.");
            }
            if self.source.is_some() {
                let clicked = ui
                    .button("Check again")
                    .on_hover_text("List connected HID products again (F5). Nothing is written.")
                    .clicked();
                if clicked {
                    self.start_refresh(ui.ctx());
                }
            }
        });
    }

    /// Scroll a control into view when the keyboard reaches it. `egui` leaves a focused
    /// control where it is, which hides it in a short window.
    fn reveal_focus(&mut self, ui: &Ui) {
        let focused = ui.memory(egui::Memory::focused);
        if focused == self.revealed {
            return;
        }
        self.revealed = focused;
        if let Some(response) = focused.and_then(|id| ui.ctx().read_response(id))
            && response.layer_id == ui.layer_id()
            && ui.min_rect().contains_rect(response.rect)
        {
            response.scroll_to_me(None);
        }
    }

    fn previewing(&self) -> bool {
        matches!(self.preview, PreviewState::Running(_))
    }

    /// Whether the current listing is good and nothing else is using the device.
    fn can_preview(&self) -> bool {
        self.wheel_preview.is_some()
            && self.model.wheel_available
            && !self.model.inventory_failed
            && !matches!(self.refresh, RefreshState::Running(_))
            && !self.previewing()
            // The lighting in use is not the one the user just chose or is typing.
            && !self.profiles.as_ref().is_some_and(ProfilePanel::loading)
            && !self.editor.hex_unfinished()
    }

    /// Send the chosen lighting once, on a worker thread that [`Drop`] joins.
    fn start_preview(&mut self) {
        let Some(preview) = self.wheel_preview else {
            return;
        };
        if !self.can_preview() {
            return;
        }
        let lighting = self.editor.lighting;
        let worker = thread::Builder::new()
            .name("wheel-preview".to_string())
            .spawn(move || preview(lighting).map(|()| lighting));
        self.notice.clear();
        self.editor.restart();
        self.preview = match worker {
            Ok(worker) => PreviewState::Running(worker),
            Err(error) => PreviewState::Failed(format!("The preview could not start: {error}")),
        };
    }

    fn poll_preview(&mut self, ctx: &egui::Context) {
        self.preview = match std::mem::replace(&mut self.preview, PreviewState::Idle) {
            PreviewState::Running(worker) if worker.is_finished() => match worker.join() {
                Ok(Ok(sent)) => PreviewState::Sent(format!(
                    "Sent {}. Check the wheel to confirm it.",
                    describe(sent)
                )),
                Ok(Err(reason)) => {
                    PreviewState::Failed(format!("Preview failed: {}", clean_text(&reason)))
                }
                Err(_) => PreviewState::Failed("The preview ended without a result.".to_string()),
            },
            PreviewState::Running(worker) => {
                // Also covers other tabs and a worker that panics.
                ctx.request_repaint_after(Duration::from_millis(50));
                PreviewState::Running(worker)
            }
            other => other,
        };
    }

    fn show_device_tools(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let label = ui.label("Filter");
            let width = (ui.available_width() - 160.0).max(120.0);
            let response = ui
                .add(
                    TextEdit::singleline(&mut self.device_filter)
                        .id(device_filter_id())
                        .desired_width(width)
                        .hint_text("Name or VID:PID"),
                )
                .labelled_by(label.id);
            let cleared = ui
                .add_enabled(!self.device_filter.is_empty(), Button::new("Clear"))
                .clicked();
            if cleared {
                self.device_filter.clear();
            }
            if response.changed() || cleared {
                self.visible_devices = matching(&self.devices, &self.device_filter);
            }
            let copy = ui
                .add_enabled(!self.visible_devices.is_empty(), Button::new("Copy list"))
                .on_hover_text("Copy the products shown below");
            if copy.clicked() {
                let names: Vec<_> = self
                    .visible_devices
                    .iter()
                    .map(|index| self.devices[*index].as_str())
                    .collect();
                ui.ctx().copy_text(names.join("\n"));
                self.notice = format!("Copied {}.", count(names.len(), "product"));
            }
        });
    }

    fn show_plugins(&mut self, ui: &mut Ui) {
        ui.label(
            "Reads *.orp.json manifests from one folder. Plugin code is not run, and native \
             or Qt plugin binaries are refused.",
        );
        self.show_folder_input(ui);
        self.show_scan_state(ui);
        if self.plugins.is_empty() {
            match self.scan {
                ScanState::Startup => empty_state(
                    ui,
                    "No plugin manifests are listed",
                    "Choose a folder to check the manifests in it.",
                ),
                ScanState::Finished(_) => empty_state(
                    ui,
                    "No plugin files in this folder",
                    "Manifest names end in .orp.json. Subfolders are not searched.",
                ),
                ScanState::Running(_) | ScanState::Failed(_) => {}
            }
            return;
        }
        ui.label(format!(
            "{}, {} refused",
            count(self.model.plugins.len(), "valid manifest"),
            self.model.refused.len()
        ));
        rows(
            ui,
            "plugins",
            f32::INFINITY,
            self.plugins.len(),
            |ui, range| {
                for row in &self.plugins[range] {
                    plugin_row(ui, row);
                }
            },
        );
    }

    fn show_folder_input(&mut self, ui: &mut Ui) {
        let running = matches!(self.scan, ScanState::Running(_));
        ui.horizontal(|ui| {
            let label = ui.label("Folder");
            let width = (ui.available_width() - 120.0).max(120.0);
            let response = ui
                .add_enabled(
                    !running,
                    TextEdit::singleline(&mut self.plugin_folder)
                        .id(Id::new("plugin-folder"))
                        .desired_width(width)
                        .hint_text("Type a path or drop a folder here"),
                )
                .labelled_by(label.id);
            if running {
                if ui.button("Stop waiting").clicked() {
                    self.scan = ScanState::Failed("Stopped waiting for the scan.".to_string());
                }
                return;
            }
            let directory = folder_from_input(&self.plugin_folder);
            let clicked = ui
                .add_enabled(directory.is_some(), Button::new("Scan folder"))
                .clicked();
            let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            if let Some(directory) = directory
                && (clicked || entered)
            {
                self.start_scan(directory, ui.ctx());
            }
        });
    }

    fn show_scan_state(&self, ui: &mut Ui) {
        match &self.scan {
            ScanState::Startup => {}
            ScanState::Running(job) => {
                ui.horizontal(|ui| {
                    spinner(ui);
                    let text = format!("Scanning {}", show_path(&job.directory));
                    ui.add(Label::new(text).truncate());
                });
            }
            ScanState::Finished(directory) => {
                let text = format!("Scanned {}", show_path(directory));
                ui.add(Label::new(text).truncate());
            }
            ScanState::Failed(message) => {
                ui.label(RichText::new(message).color(ui.visuals().error_fg_color));
                if !self.plugins.is_empty() {
                    ui.label("The list below is from before this scan.");
                }
            }
        }
    }

    fn show_report(&mut self, ui: &mut Ui) {
        ui.label("Plain text for a bug report. Check it for names you do not want to share.");
        if ui.button("Copy report").clicked() {
            ui.ctx().copy_text(self.report.join("\n"));
            self.notice = "Copied the report.".to_string();
        }
        ui.separator();
        rows(
            ui,
            "report",
            f32::INFINITY,
            self.report.len(),
            |ui, range| {
                for line in &self.report[range] {
                    ui.add(Label::new(line).truncate());
                }
            },
        );
    }

    /// Rebuild the device rows. The filter stays, and its indices follow the new rows.
    fn update_device_rows(&mut self) {
        self.devices = self
            .model
            .devices
            .iter()
            .map(|name| clean_text(name))
            .collect();
        self.visible_devices = matching(&self.devices, &self.device_filter);
    }

    fn update_plugin_rows(&mut self) {
        let valid = self.model.plugins.iter().map(|plugin| {
            let mut text = format!(
                "{} {}",
                clean_text(&plugin.name),
                clean_text(&plugin.version)
            );
            if !plugin.description.trim().is_empty() {
                text.push_str(" - ");
                text.push_str(&clean_text(&plugin.description));
            }
            PluginRow {
                refused: false,
                text,
            }
        });
        let refused = self.model.refused.iter().map(|entry| PluginRow {
            refused: true,
            text: clean_text(entry),
        });
        self.plugins = valid.chain(refused).collect();
    }

    /// List devices on a worker thread. A driver can make enumeration slow.
    ///
    /// Does nothing without a source or while a refresh or a preview is running, so
    /// repeated requests cannot pile up.
    fn start_refresh(&mut self, ctx: &egui::Context) {
        let Some(source) = self.source else {
            return;
        };
        if matches!(self.refresh, RefreshState::Running(_)) || self.previewing() {
            return;
        }
        self.preview = PreviewState::Idle;
        let (sender, result) = mpsc::channel();
        let ctx = ctx.clone();
        let worker = thread::Builder::new()
            .name("device-refresh".to_string())
            .spawn(move || {
                // Sending fails when the window has closed. The result is unwanted then.
                let _ = sender.send(source());
                ctx.request_repaint();
            });
        self.notice.clear();
        match worker {
            Ok(_) => self.refresh = RefreshState::Running(result),
            Err(error) => self.fail_refresh(&error.to_string()),
        }
    }

    fn poll_refresh(&mut self) {
        let RefreshState::Running(result) = &self.refresh else {
            return;
        };
        match result.try_recv() {
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.fail_refresh("the check ended without a result");
            }
            Ok(Err(reason)) => self.fail_refresh(&reason),
            Ok(Ok(list)) => {
                let before = std::mem::take(&mut self.devices);
                self.model.devices = list.products;
                self.model.wheel_available = list.wheel_available;
                self.model.inventory_failed = false;
                self.update_device_rows();
                self.report = shell_lines(&self.model);
                self.refresh = RefreshState::Finished(describe_change(&before, &self.devices));
            }
        }
    }

    /// Keep the earlier list, but stop presenting it as current.
    fn fail_refresh(&mut self, reason: &str) {
        self.model.inventory_failed = true;
        self.report = shell_lines(&self.model);
        self.refresh = RefreshState::Failed(format!("Could not refresh: {}", clean_text(reason)));
    }

    /// Scan on a worker thread. A slow or offline drive must not freeze the window.
    fn start_scan(&mut self, directory: PathBuf, ctx: &egui::Context) {
        let (sender, result) = mpsc::channel();
        let ctx = ctx.clone();
        let target = directory.clone();
        let worker = thread::Builder::new()
            .name("plugin-scan".to_string())
            .spawn(move || {
                // Sending fails when the user stopped waiting. The result is unwanted then.
                let _ = sender.send(scan_directory(&target));
                ctx.request_repaint();
            });
        self.notice.clear();
        self.scan = match worker {
            Ok(_) => ScanState::Running(ScanJob { directory, result }),
            Err(error) => ScanState::Failed(format!("The scan could not start: {error}")),
        };
    }

    fn poll_scan(&mut self) {
        let ScanState::Running(job) = &self.scan else {
            return;
        };
        let directory = &job.directory;
        self.scan = match job.result.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                ScanState::Failed("The scan ended without a result.".to_string())
            }
            Ok(Err(error)) => {
                ScanState::Failed(format!("Could not scan {}: {error}", show_path(directory)))
            }
            Ok(Ok(scan)) => {
                let directory = directory.clone();
                self.model.set_scan(scan);
                self.update_plugin_rows();
                self.report = shell_lines(&self.model);
                ScanState::Finished(directory)
            }
        };
    }

    /// Scan a folder dropped on the window. A dropped manifest means its folder.
    fn take_dropped_folder(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .find_map(|file| file.path.clone())
        });
        let Some(mut path) = dropped else {
            return;
        };
        self.tab = Tab::Plugins;
        if matches!(self.scan, ScanState::Running(_)) {
            self.notice = "Another scan was running. Drop the folder again.".to_string();
            return;
        }
        let is_manifest = path
            .file_name()
            .is_some_and(|name| is_manifest_name(&name.to_string_lossy()));
        if is_manifest {
            path.pop();
        }
        self.open_plugin_folder(path, ctx);
    }

    /// Show the Plugins tab with this folder and start scanning it.
    pub(crate) fn open_plugin_folder(&mut self, directory: PathBuf, ctx: &egui::Context) {
        self.tab = Tab::Plugins;
        self.plugin_folder = directory.display().to_string();
        self.start_scan(directory, ctx);
    }
}

impl Drop for ShellView {
    /// Wait for a running preview so that no writer outlives the window. The
    /// [`WheelPreview`] contract limits the wait to about three seconds.
    fn drop(&mut self) {
        if let PreviewState::Running(worker) =
            std::mem::replace(&mut self.preview, PreviewState::Idle)
        {
            // Nobody is left to read the result.
            let _ = worker.join();
        }
    }
}

/// Spacing that suits a list-heavy window. The theme follows the system.
pub(crate) fn apply_style(ctx: &egui::Context) {
    chrome::theme(ctx);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = 24.0;
    });
    // The default pure red is hard to read on a dark background.
    ctx.style_mut_of(Theme::Dark, |style| {
        style.visuals.error_fg_color = Color32::from_rgb(255, 128, 118);
    });
}

fn device_filter_id() -> Id {
    Id::new("device-filter")
}

/// Whether F5 went down in this frame. Holding the key does not refresh repeatedly.
fn f5_pressed(input: &egui::InputState) -> bool {
    input.events.iter().any(|event| {
        matches!(
            event,
            Event::Key { key: Key::F5, pressed: true, repeat: false, modifiers, .. }
                if modifiers.is_none()
        )
    })
}

/// What a refresh changed, as shown beside the button.
fn describe_change(before: &[String], after: &[String]) -> String {
    let old: HashSet<_> = before.iter().collect();
    let new: HashSet<_> = after.iter().collect();
    let added = new.difference(&old).count();
    let removed = old.difference(&new).count();
    match (added, removed) {
        (0, 0) => "Checked. No changes to this list.".to_string(),
        (_, 0) => format!("List updated: {added} added."),
        (0, _) => format!("List updated: {removed} removed."),
        _ => format!("List updated: {added} added, {removed} removed."),
    }
}

/// Rows that contain every word of the filter, ignoring case.
fn matching(rows: &[String], filter: &str) -> Vec<usize> {
    let filter = filter.to_lowercase();
    let words: Vec<_> = filter.split_whitespace().collect();
    rows.iter()
        .enumerate()
        .filter(|(_, row)| {
            let row = row.to_lowercase();
            words.iter().all(|word| row.contains(word))
        })
        .map(|(index, _)| index)
        .collect()
}

/// Folder typed by the user. Explorer's "Copy as path" adds quotes.
fn folder_from_input(input: &str) -> Option<PathBuf> {
    let input = input.trim();
    let input = input
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(input);
    (!input.is_empty()).then(|| PathBuf::from(input))
}

fn show_path(path: &Path) -> String {
    clean_text(&path.to_string_lossy())
}

fn count(number: usize, noun: &str) -> String {
    let plural = if number == 1 { "" } else { "s" };
    format!("{number} {noun}{plural}")
}

pub(crate) fn empty_state(ui: &mut Ui, title: &str, detail: &str) {
    ui.add_space(24.0);
    ui.label(RichText::new(title).strong().size(16.0));
    ui.label(detail);
}

/// Scrolling list that draws only the visible one-line rows.
fn rows(
    ui: &mut Ui,
    id: &str,
    max_height: f32,
    total: usize,
    draw: impl FnOnce(&mut Ui, Range<usize>),
) {
    let height = ui.text_style_height(&TextStyle::Body);
    ScrollArea::vertical()
        .id_salt(id)
        .max_height(max_height)
        .auto_shrink([false, false])
        .show_rows(ui, height, total, draw);
}

fn plugin_row(ui: &mut Ui, row: &PluginRow) {
    let height = ui.text_style_height(&TextStyle::Body);
    let (status, color) = if row.refused {
        ("Refused", ui.visuals().error_fg_color)
    } else {
        ("Valid", ui.visuals().text_color())
    };
    let layout = Layout::left_to_right(Align::Center);
    let row_size = egui::vec2(ui.available_width(), height);
    ui.allocate_ui_with_layout(row_size, layout, |ui| {
        let status_size = egui::vec2(STATUS_WIDTH, height);
        ui.allocate_ui_with_layout(status_size, layout, |ui| {
            ui.set_min_width(STATUS_WIDTH);
            ui.label(RichText::new(status).color(color));
        });
        ui.add(Label::new(&row.text).truncate());
    });
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use eframe::egui::{
        self, Color32, DroppedFile, Event, Key, Modifiers, Order, OutputCommand, PointerButton,
        Pos2, RawInput, Rect, Shape, Vec2,
    };
    use openrustygb_domain::{Effect, Lighting};

    use super::{
        PreviewState, RefreshState, ScanJob, ScanState, ShellView, apply_style, describe_change,
        folder_from_input, matching,
    };
    use crate::lighting::hex_field_id;
    use crate::plugins::test_support::TempDir;
    use crate::plugins::{PluginRecord, Scan};
    use crate::profiles::{ProfilePanel, ProfileStore, row_id};
    use crate::shell::{DeviceList, ShellModel, WheelPreview};

    /// The window without a native window: input goes in, painted text comes out.
    struct Window {
        ctx: egui::Context,
        view: ShellView,
        painted: Vec<(Rect, String)>,
        copied: Vec<String>,
        swatch: Vec<Color32>,
        /// How long the window would wait before it draws again by itself.
        repaint: Duration,
        size: Vec2,
    }

    impl Window {
        fn open(devices: Vec<String>, scan: Scan) -> Self {
            let ctx = egui::Context::default();
            apply_style(&ctx);
            let mut window = Self {
                ctx,
                view: ShellView::new(ShellModel::from_scan(devices, scan), None, None, None),
                painted: Vec::new(),
                copied: Vec::new(),
                swatch: Vec::new(),
                repaint: Duration::MAX,
                size: Vec2::new(760.0, 520.0),
            };
            window.frame(Vec::new());
            window
        }

        fn frame(&mut self, events: Vec<Event>) {
            self.run(RawInput {
                events,
                ..RawInput::default()
            });
        }

        fn run(&mut self, input: RawInput) {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                ..input
            };
            let view = &mut self.view;
            let output = self.ctx.run(input, |ctx| view.show(ctx));
            self.painted.clear();
            self.swatch.clear();
            self.repaint = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
            for clipped in &output.shapes {
                match &clipped.shape {
                    // Nothing else in the window is this wide and has no outline.
                    Shape::Rect(rect) if is_swatch(rect) => self.swatch = vec![rect.fill],
                    Shape::Mesh(mesh) => {
                        self.swatch = mesh.vertices.iter().map(|vertex| vertex.color).collect();
                    }
                    _ => {}
                }
                collect_text(&clipped.shape, &mut self.painted);
            }
            for command in output.platform_output.commands {
                if let OutputCommand::CopyText(text) = command {
                    self.copied.push(text);
                }
            }
        }

        fn lighting(&mut self) -> &mut Lighting {
            &mut self.view.editor.lighting
        }

        /// Where a text starts, for controls that have no text of their own.
        fn find(&self, text: &str) -> Rect {
            let found = self
                .painted
                .iter()
                .find(|(_, shown)| shown.starts_with(text));
            found.unwrap_or_else(|| panic!("{text:?} is not shown")).0
        }

        /// The part of the window above the status bar, where the tabs are drawn.
        fn tab_area(&self, status: &str) -> Rect {
            let mut area = Rect::from_min_size(Pos2::ZERO, self.size);
            let status = self.find(status);
            assert!(area.contains_rect(status), "{status:?}");
            area.max.y = status.top();
            area
        }

        fn shows(&self, text: &str) -> bool {
            self.painted.iter().any(|(_, shown)| shown.contains(text))
        }

        fn click(&mut self, text: &str) {
            let position = self
                .painted
                .iter()
                .find(|(_, shown)| shown.starts_with(text))
                .map_or_else(
                    || panic!("{text:?} is not shown"),
                    |(rect, _)| rect.center(),
                );
            self.frame(vec![Event::PointerMoved(position)]);
            for pressed in [true, false] {
                self.frame(vec![Event::PointerButton {
                    pos: position,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
            self.frame(Vec::new());
        }

        fn press(&mut self, key: Key, modifiers: Modifiers) {
            self.run(RawInput {
                modifiers,
                events: vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..RawInput::default()
            });
        }

        /// A window with a Refresh button. Each test sets the source it needs.
        fn open_live(devices: Vec<String>) -> Self {
            let mut window = Self::open(devices, no_plugins());
            window.view.source = Some(|| Ok(listed(two_devices())));
            window.frame(Vec::new());
            window
        }

        /// A live window that lists one supported wheel.
        fn open_wheel(preview: WheelPreview) -> Self {
            let mut window = Self::open_live(two_devices());
            window.view.source = Some(|| Ok(with_wheel()));
            window.view.wheel_preview = Some(preview);
            window.view.model.wheel_available = true;
            window.frame(Vec::new());
            window.click("Lighting");
            window
        }

        /// The Profiles tab, without a listed wheel.
        fn open_profiles(store: ProfileStore) -> Self {
            Self::open_profiles_at(Vec2::new(760.0, 520.0), store)
        }

        fn open_profiles_at(size: Vec2, store: ProfileStore) -> Self {
            let mut window = Self::open_live(two_devices());
            window.size = size;
            window.view.profiles = Some(ProfilePanel::new(store));
            window.frame(Vec::new());
            window.click("Profiles");
            window.wait_for_store();
            window
        }

        /// Let scrolling and other short animations end.
        fn settle(&mut self) {
            for _ in 0..90 {
                self.frame(Vec::new());
            }
        }

        fn tab(&mut self, back: bool) {
            let modifiers = if back {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            };
            self.press(Key::Tab, modifiers);
            self.frame(Vec::new());
        }

        fn wait_for_store(&mut self) {
            let deadline = Instant::now() + Duration::from_secs(10);
            while self.view.profiles.as_ref().unwrap().busy() {
                assert!(Instant::now() < deadline, "profile store did not finish");
                std::thread::sleep(Duration::from_millis(1));
                self.frame(Vec::new());
            }
            self.frame(Vec::new());
        }

        fn profile(&self) -> Option<&str> {
            self.view.profiles.as_ref().unwrap().current_name()
        }

        fn type_text(&mut self, text: &str) {
            self.frame(vec![Event::Text(text.to_string())]);
            self.frame(Vec::new());
        }

        fn release(&mut self, key: Key) {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }

        fn wait_for_preview(&mut self) {
            let deadline = Instant::now() + Duration::from_secs(10);
            while self.view.previewing() {
                assert!(Instant::now() < deadline, "preview did not finish");
                std::thread::sleep(Duration::from_millis(1));
                self.frame(Vec::new());
            }
            self.frame(Vec::new());
        }

        fn wait_for_refresh(&mut self) {
            let deadline = Instant::now() + Duration::from_secs(10);
            while matches!(self.view.refresh, RefreshState::Running(_)) {
                assert!(Instant::now() < deadline, "refresh did not finish");
                std::thread::sleep(Duration::from_millis(1));
                self.frame(Vec::new());
            }
            self.frame(Vec::new());
        }

        fn wait_for_scan(&mut self) {
            let deadline = Instant::now() + Duration::from_secs(10);
            while matches!(self.view.scan, ScanState::Running(_)) {
                assert!(Instant::now() < deadline, "plugin scan did not finish");
                std::thread::sleep(Duration::from_millis(1));
                self.frame(Vec::new());
            }
            self.frame(Vec::new());
        }
    }

    /// The filled part of the on-screen picture, by the rounding that only it uses.
    fn is_swatch(rect: &egui::epaint::RectShape) -> bool {
        rect.corner_radius == egui::CornerRadius::same(4)
            && rect.fill != Color32::TRANSPARENT
            && rect.rect.width() > 200.0
    }

    fn collect_text(shape: &Shape, found: &mut Vec<(Rect, String)>) {
        match shape {
            Shape::Text(text) => found.push((
                text.galley.rect.translate(text.pos.to_vec2()),
                text.galley.text().to_string(),
            )),
            Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_text(shape, found);
                }
            }
            _ => {}
        }
    }

    fn no_plugins() -> Scan {
        Scan {
            loaded: Vec::new(),
            refused: Vec::new(),
        }
    }

    fn two_devices() -> Vec<String> {
        vec![
            "Example Keyboard (046D:C33F)".to_string(),
            "Example Mouse (03F0:0B97)".to_string(),
        ]
    }

    fn listed(products: Vec<String>) -> DeviceList {
        DeviceList {
            products,
            wheel_available: false,
        }
    }

    fn with_wheel() -> DeviceList {
        DeviceList {
            products: two_devices(),
            wheel_available: true,
        }
    }

    #[test]
    fn preview_sends_the_chosen_lighting_once_per_press() {
        static SENT: Mutex<Vec<Lighting>> = Mutex::new(Vec::new());
        let mut window = Window::open_wheel(|lighting| {
            SENT.lock().unwrap().push(lighting);
            Ok(())
        });
        assert!(window.shows("Quit NGENUITY first. Nothing is saved"));
        assert!(!window.shows("does not open devices or change lighting"));
        // Opening, refreshing, switching tabs, and every edit write nothing.
        window.click("HID products");
        window.click("Refresh");
        window.wait_for_refresh();
        window.click("Plugins");
        window.click("Lighting");
        window.click("Choose…");
        window.press(Key::Escape, Modifiers::NONE);
        window.frame(Vec::new());
        for effect in ["Spectrum", "Solid", "Breathe"] {
            window.click(effect);
        }
        window.click("#FF00FF");
        window.type_text("#0080ff");
        window.press(Key::Enter, Modifiers::NONE);
        window.frame(Vec::new());
        assert!(SENT.lock().unwrap().is_empty());

        let sent = Lighting {
            effect: Effect::Breathe,
            ..Lighting::solid([0, 128, 255])
        };
        window.click("Preview for 3 seconds");
        // An edit during the preview must not relabel what was submitted.
        window.lighting().color = [0, 255, 0];
        window.wait_for_preview();
        assert!(window.shows("Sent Breathe #0080FF, 100%, 2.0 s cycle. Check the wheel"));
        window.press(Key::Enter, Modifiers::NONE);
        window.press(Key::Space, Modifiers::NONE);
        window.wait_for_preview();
        assert_eq!(*SENT.lock().unwrap(), [sent]);
    }

    #[test]
    fn running_preview_blocks_edits_refresh_and_other_previews() {
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        static GATE: Mutex<()> = Mutex::new(());
        let mut window = Window::open_wheel(|_| {
            CALLS.fetch_add(1, Ordering::SeqCst);
            drop(GATE.lock().unwrap());
            Err("mouse\nunplugged".to_string())
        });
        // Declared after the window, so a failed assertion releases the worker before
        // dropping the window joins it.
        let gate = GATE.lock().unwrap();
        window.click("Preview for 3 seconds");
        assert!(window.shows("Previewing"));
        window.click("Preview for 3 seconds");
        window.click("Spectrum");
        assert_eq!(*window.lighting(), Lighting::default());
        window.press(Key::F5, Modifiers::NONE);
        window.click("HID products");
        window.click("Refresh");
        assert!(matches!(window.view.refresh, RefreshState::Startup));
        window.click("Plugins");
        assert!(window.shows("No plugin manifests are listed"));
        window.click("Lighting");

        drop(gate);
        window.wait_for_preview();
        assert!(window.shows("Preview failed: mouse\u{FFFD}unplugged"));
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);
        // Without a release, egui would mark the next press as a repeat.
        window.release(Key::F5);
        window.press(Key::F5, Modifiers::NONE);
        window.wait_for_refresh();
        assert!(!window.shows("Preview failed"));
    }

    #[test]
    fn preview_needs_a_current_listing_with_the_wheel() {
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        let mut window = Window::open_wheel(|_| {
            CALLS.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });
        let (sender, result) = std::sync::mpsc::channel();
        window.view.refresh = RefreshState::Running(result);
        window.frame(Vec::new());
        window.click("Preview for 3 seconds");
        sender.send(Err("stopped".to_string())).unwrap();
        window.frame(Vec::new());
        assert!(window.shows("Could not refresh: stopped"));
        window.click("Preview for 3 seconds");

        // Editing stays available without the wheel.
        window.view.source = Some(|| Ok(listed(two_devices())));
        window.click("Check again");
        window.wait_for_refresh();
        assert!(window.shows("Preview needs one listed Haste 2."));
        window.click("Preview for 3 seconds");
        window.click("Spectrum");
        assert_eq!(window.lighting().effect, Effect::Spectrum);
        assert!(matches!(window.view.preview, PreviewState::Idle));
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);

        window.view.source = Some(|| Ok(with_wheel()));
        window.click("Check again");
        window.wait_for_refresh();
        window.click("Preview for 3 seconds");
        window.wait_for_preview();
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn closing_the_window_waits_for_the_preview() {
        static DONE: AtomicUsize = AtomicUsize::new(0);
        let mut window = Window::open_wheel(|_| {
            std::thread::sleep(Duration::from_millis(200));
            DONE.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });
        window.view.start_preview();
        assert!(window.view.previewing());
        drop(window);
        assert_eq!(DONE.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn crashed_preview_is_reported() {
        let mut window = Window::open_wheel(|_| Ok(()));
        window.view.preview = PreviewState::Running(std::thread::spawn(|| {
            std::panic::resume_unwind(Box::new("lost"))
        }));
        window.wait_for_preview();
        assert!(window.shows("The preview ended without a result."));
    }

    #[test]
    fn lighting_controls_and_picker_fit_the_smallest_window() {
        let mut window = Window::open_wheel(|_| Ok(()));
        window.view.profiles = Some(ProfilePanel::new(two_profiles()));
        window.size = Vec2::new(420.0, 320.0);
        window.frame(Vec::new());
        window.frame(Vec::new());
        let area = window.tab_area("Only Preview");
        for text in [
            "Reduce motion",
            "Effect",
            "Spectrum",
            "#FF00FF",
            "100%",
            "2.0 s",
            "Preview for 3 seconds",
            "Save as profile…",
        ] {
            let rect = window.find(text);
            assert!(area.contains_rect(rect), "{text:?} at {rect:?}, {area:?}");
        }

        window.click("Choose…");
        window.frame(Vec::new());
        assert!(window.shows("R 255"));
        let popup = window
            .ctx
            .memory(|memory| {
                memory
                    .areas()
                    .visible_layer_ids()
                    .into_iter()
                    .filter(|layer| layer.order == Order::Foreground)
                    .find_map(|layer| memory.area_rect(layer.id))
            })
            .expect("the picker is open");
        assert!(popup.height() > 150.0, "{popup:?}");
        let screen = Rect::from_min_size(Pos2::ZERO, window.size);
        assert!(screen.contains_rect(popup), "{popup:?}");
    }

    #[test]
    fn hex_field_replaces_the_color_and_drops_an_unfinished_code() {
        static SENT: AtomicUsize = AtomicUsize::new(0);
        let mut window = Window::open_wheel(|_| {
            SENT.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });
        // A click selects the whole code, so typing replaces it.
        window.click("#FF00FF");
        window.type_text("12ab");
        assert!(window.shows("Use #RRGGBB"));
        assert_eq!(window.lighting().color, [255, 0, 255]);
        assert!(!window.view.can_preview());
        window.type_text("34");
        assert!(!window.shows("Use #RRGGBB"));
        assert_eq!(window.lighting().color, [0x12, 0xab, 0x34]);

        window.press(Key::Enter, Modifiers::NONE);
        window.frame(Vec::new());
        assert!(window.shows("#12AB34"));
        window.click("#12AB34");
        window.type_text("zz");
        window.click("HID products");
        window.click("Lighting");
        assert!(window.shows("#12AB34"));
        assert!(window.view.can_preview());
        assert_eq!(SENT.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn keyboard_edits_every_value_and_unused_ones_are_off() {
        let mut window = Window::open_wheel(|_| Ok(()));
        window.lighting().period_ms = 2345;
        let focus = hex_field_id();
        window.ctx.memory_mut(|memory| memory.request_focus(focus));
        window.frame(Vec::new());
        // Solid has no cycle: the next stops are brightness, its number box, and Preview.
        window.tab(false);
        for _ in 0..3 {
            window.press(Key::ArrowLeft, Modifiers::NONE);
            window.frame(Vec::new());
        }
        assert_eq!(window.lighting().brightness, 97);
        assert_eq!(window.lighting().period_ms, 2345);

        // Backwards from the hex field: the picker, then Spectrum.
        window.ctx.memory_mut(|memory| memory.request_focus(focus));
        window.frame(Vec::new());
        window.tab(true);
        window.tab(true);
        window.press(Key::Space, Modifiers::NONE);
        window.frame(Vec::new());
        assert_eq!(window.lighting().effect, Effect::Spectrum);
        assert!(window.shows("Uses every hue"));
        assert!(window.shows("2.3 s"));

        // Spectrum has no color: brightness, its number box, then the cycle.
        for _ in 0..3 {
            window.tab(false);
        }
        assert_eq!(window.lighting().period_ms, 2345);
        window.press(Key::ArrowRight, Modifiers::NONE);
        window.frame(Vec::new());
        assert_eq!(window.lighting().period_ms, 2400);
    }

    #[test]
    fn swatch_follows_the_effect_and_can_be_held_still() {
        let mut window = Window::open_wheel(|_| Ok(()));
        window.frame(Vec::new());
        assert_eq!(window.swatch, [Color32::from_rgb(255, 0, 255)]);
        window.lighting().brightness = 50;
        for _ in 0..60 {
            window.frame(Vec::new());
        }
        assert_eq!(window.swatch, [Color32::from_rgb(128, 0, 128)]);
        // A steady color must not keep the window drawing.
        assert_eq!(window.repaint, Duration::MAX);

        window.lighting().effect = Effect::Breathe;
        let mut seen = std::collections::HashSet::new();
        for _ in 0..60 {
            window.frame(Vec::new());
            assert_eq!(window.swatch.len(), 1);
            seen.insert(window.swatch[0]);
        }
        assert!(seen.len() > 20, "{} colors", seen.len());
        assert!(window.repaint <= Duration::from_millis(40));

        // Moving the cycle slider must not make the picture jump.
        let before = window.view.editor.phase();
        window.lighting().period_ms = 10_000;
        window.frame(Vec::new());
        assert!((window.view.editor.phase() - before).abs() < 0.01);

        // These colors fall on whole milliseconds.
        window.lighting().period_ms = 3000;
        window.lighting().effect = Effect::Spectrum;
        window.click("Reduce motion");
        for _ in 0..60 {
            window.frame(Vec::new());
        }
        let still = window.swatch.clone();
        assert!(still.contains(&Color32::from_rgb(128, 0, 0)));
        assert!(still.contains(&Color32::from_rgb(0, 128, 0)));
        assert!(still.contains(&Color32::from_rgb(0, 0, 128)));
        window.frame(Vec::new());
        assert_eq!(window.swatch, still);
        assert_eq!(window.repaint, Duration::MAX);
        window.click("Reduce motion");
        assert_eq!(window.swatch.len(), 1);
    }

    #[test]
    fn only_a_visible_moving_picture_keeps_the_window_drawing() {
        let mut window = Window::open_profiles(two_profiles());
        window.view.wheel_preview = Some(|_| Ok(()));
        window.lighting().effect = Effect::Spectrum;
        for (tab, moves) in [
            ("Lighting", true),
            ("Profiles", true),
            ("HID products", false),
            ("Plugins", false),
            ("Report", false),
        ] {
            window.click(tab);
            window.wait_for_store();
            window.settle();
            assert_eq!(window.repaint < Duration::MAX, moves, "{tab}");
        }

        window.click("Profiles");
        window.wait_for_store();
        for lighting in [
            Lighting::default(),
            Lighting {
                effect: Effect::Breathe,
                brightness: 0,
                ..Lighting::default()
            },
        ] {
            *window.lighting() = lighting;
            window.settle();
            assert_eq!(window.repaint, Duration::MAX, "{lighting:?}");
        }

        window.lighting().brightness = 100;
        window.frame(Vec::new());
        assert!(window.repaint < Duration::MAX);
        let mut input = RawInput::default();
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .minimized = Some(true);
        window.run(input);
        assert_eq!(window.repaint, Duration::MAX);
    }

    #[test]
    fn long_profile_lists_lay_out_only_the_rows_near_the_view_or_the_focus() {
        let mut store = two_profiles();
        store.list = || Ok((0..4096).map(|index| format!("Color {index:04}")).collect());
        store.load = |_| Ok(Lighting::solid([9; 3]));
        for size in [Vec2::new(760.0, 520.0), Vec2::new(420.0, 320.0)] {
            let mut window = Window::open_profiles_at(size, store);
            let drawn = |window: &Window| -> Vec<usize> {
                (0..4096)
                    .filter(|row| window.ctx.read_response(row_id(*row)).is_some())
                    .collect()
            };
            assert!(drawn(&window).len() < 40, "{:?}", drawn(&window));
            assert!(window.shows("Color 0000"));

            window.click("Color 0000");
            window.wait_for_store();
            window.press(Key::End, Modifiers::NONE);
            window.settle();
            assert!(window.shows("Color 4095"));
            assert!(drawn(&window).len() < 40, "{:?}", drawn(&window));

            // The wheel can leave the focused row far behind. It keeps the focus.
            window.press(Key::Home, Modifiers::NONE);
            window.settle();
            let row = window.find("Color 0001").center();
            window.frame(vec![
                Event::PointerMoved(row),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(0.0, -20_000.0),
                    modifiers: Modifiers::NONE,
                },
            ]);
            window.settle();
            assert!(!window.shows("Color 0001"));
            window.press(Key::ArrowDown, Modifiers::NONE);
            window.settle();
            assert!(window.shows("Color 0001"));
            window.tab(false);
            window.press(Key::Enter, Modifiers::NONE);
            window.wait_for_store();
            assert_eq!(window.profile(), Some("Color 0002"));
        }
    }

    #[test]
    fn preview_starts_the_picture_with_the_wheel() {
        let mut window = Window::open_wheel(|_| Ok(()));
        window.lighting().effect = Effect::Breathe;
        for _ in 0..30 {
            window.frame(Vec::new());
        }
        assert!(window.view.editor.phase() > 0.1);
        window.view.start_preview();
        assert!(window.view.editor.phase() <= 0.0);
        window.wait_for_preview();
    }

    #[test]
    fn keyboard_focus_is_scrolled_into_view_in_a_short_window() {
        let mut window = Window::open_profiles(two_profiles());
        window.size = Vec2::new(420.0, 320.0);
        window.frame(Vec::new());
        window.press(Key::S, Modifiers::COMMAND);
        for _ in 0..60 {
            window.frame(Vec::new());
        }
        let area = window.tab_area("This window does not change");
        for text in ["Save as new", "#FF00FF"] {
            if text == "#FF00FF" {
                let focus = hex_field_id();
                window.ctx.memory_mut(|memory| memory.request_focus(focus));
                for _ in 0..60 {
                    window.frame(Vec::new());
                }
            }
            let rect = window.find(text);
            assert!(area.contains_rect(rect), "{text:?} at {rect:?}, {area:?}");
        }
    }

    #[test]
    fn both_tabs_edit_the_same_lighting() {
        let mut window = Window::open_profiles(two_profiles());
        window.click("Breathe");
        assert!(window.shows("Breathe #FF00FF, 100%, 2.0 s cycle"));
        assert!(!window.shows("Preview for 3 seconds"));
        window.click("Lighting");
        assert_eq!(window.lighting().effect, Effect::Breathe);
        window.click("Save as profile…");
        assert_eq!(window.view.tab, super::Tab::Profiles);
        window.type_text("Dusk");
        assert!(window.painted.iter().any(|(_, shown)| shown == "Dusk"));
    }

    fn night() -> Lighting {
        Lighting {
            color: [0, 0, 64],
            effect: Effect::Breathe,
            brightness: 40,
            period_ms: 6050,
        }
    }

    /// Loads and lists two profiles. Tests that save bring their own functions.
    fn two_profiles() -> ProfileStore {
        ProfileStore {
            list: || Ok(vec!["night".to_string(), "Day".to_string()]),
            load: |name| match name {
                "Day" => Ok(Lighting::solid([255, 200, 0])),
                "night" => Ok(night()),
                _ => Err("missing".to_string()),
            },
            save: |_, _| Err("disk\nfull".to_string()),
        }
    }

    #[test]
    fn desktop_sidebar_preserves_the_selected_profile() {
        for width in [944., 1060.] {
            let mut window = Window::open_profiles_at(Vec2::new(width, 670.), two_profiles());
            assert!(window.shows("Saved profiles (2)"));
            window.click("Day");
            window.wait_for_store();
            window.click("Lighting");
            assert!(window.shows("Wheel lighting"));
            assert_eq!(window.view.editor.lighting, Lighting::solid([255, 200, 0]));
            window.click("Profiles");
            assert!(window.shows("Day"));
        }
    }

    #[test]
    fn profile_changes_the_lighting_but_only_the_button_sends_it() {
        static SENT: Mutex<Vec<Lighting>> = Mutex::new(Vec::new());
        let mut window = Window::open_profiles(two_profiles());
        window.view.wheel_preview = Some(|lighting| {
            SENT.lock().unwrap().push(lighting);
            Ok(())
        });
        window.frame(Vec::new());
        assert!(window.shows("Saved profiles (2)"));
        assert!(window.shows("Not from a saved profile"));
        assert!(window.shows("Only Preview changes lighting. Only Save writes a file."));

        // Without a wheel the profile still loads, and the preview stays off.
        window.click("Day");
        window.wait_for_store();
        assert!(window.shows("#FFC800"));
        assert!(window.shows("Profile: Day"));
        assert!(window.shows("Preview needs one listed Haste 2."));
        window.click("Preview for 3 seconds");
        assert!(!window.view.previewing());

        window.view.model.wheel_available = true;
        window.click("night");
        window.wait_for_store();
        assert!(window.shows("Breathe #000040, 40%, 6.1 s cycle"));
        // Drawing the editor must not round the stored values.
        assert_eq!(*window.lighting(), night());
        assert!(SENT.lock().unwrap().is_empty());
        window.click("Preview for 3 seconds");
        window.wait_for_preview();
        assert_eq!(*SENT.lock().unwrap(), [night()]);

        window.lighting().brightness = 41;
        window.frame(Vec::new());
        assert!(window.shows("Changed from profile: night"));
    }

    #[test]
    fn keyboard_saves_a_new_profile_and_loads_another() {
        static SAVED: Mutex<Vec<(String, Lighting)>> = Mutex::new(Vec::new());
        let mut window = Window::open_profiles(ProfileStore {
            list: || {
                let saved = SAVED.lock().unwrap();
                Ok(saved.iter().map(|(name, _)| name.clone()).collect())
            },
            load: |_| Ok(Lighting::solid([1, 2, 3])),
            save: |name, lighting| {
                SAVED.lock().unwrap().push((name.to_string(), lighting));
                Ok(())
            },
        });
        assert!(window.shows("No saved profiles yet"));
        let look = Lighting {
            effect: Effect::Breathe,
            brightness: 60,
            ..Lighting::default()
        };
        *window.lighting() = look;
        window.click("HID products");
        window.press(Key::S, Modifiers::COMMAND);
        window.frame(Vec::new());
        window.type_text(" Desk ");
        window.press(Key::Enter, Modifiers::NONE);
        window.wait_for_store();
        assert_eq!(*SAVED.lock().unwrap(), [("Desk".to_string(), look)]);
        assert!(window.shows("Saved \"Desk\"."));
        assert!(window.shows("Profile: Desk"));
        assert!(window.shows("Saved profiles (1)"));

        // The same name in another case is refused before the store is asked.
        window.press(Key::S, Modifiers::COMMAND);
        window.type_text("desk");
        assert!(window.shows("\"Desk\" already exists. Use another name."));
        window.press(Key::Enter, Modifiers::NONE);
        window.click("Save as new");
        window.wait_for_store();
        assert_eq!(SAVED.lock().unwrap().len(), 1);

        // From the name field: Reload, then the first row.
        window.press(Key::S, Modifiers::COMMAND);
        window.type_text("/");
        assert!(window.shows("Use only letters, numbers"));
        for _ in 0..2 {
            window.press(Key::Tab, Modifiers::NONE);
            window.frame(Vec::new());
        }
        window.press(Key::Enter, Modifiers::NONE);
        window.wait_for_store();
        assert!(window.shows("#010203"));
    }

    #[test]
    fn store_errors_keep_the_color_the_name_and_the_list() {
        let mut window = Window::open_profiles(two_profiles());
        window.click("Name this lighting");
        window.type_text("Dusk");
        window.click("Save as new");
        window.wait_for_store();
        assert!(window.shows("Could not save \"Dusk\": disk\u{FFFD}full"));
        assert!(window.painted.iter().any(|(_, shown)| shown == "Dusk"));

        let mut store = two_profiles();
        store.list = || Err("offline".to_string());
        store.load = |_| Err("damaged".to_string());
        window.view.profiles.as_mut().unwrap().replace_store(store);
        window.click("Reload");
        window.wait_for_store();
        assert!(window.shows("Could not read profiles: offline"));
        assert!(window.shows("from an earlier check and may be out of date"));
        window.click("Day");
        window.wait_for_store();
        assert!(window.shows("Could not load \"Day\": damaged"));
        assert!(window.shows("#FF00FF"));
    }

    #[test]
    fn late_profile_results_do_not_replace_newer_choices() {
        static GATE: Mutex<()> = Mutex::new(());
        static LOADS: AtomicUsize = AtomicUsize::new(0);
        static SENT: AtomicUsize = AtomicUsize::new(0);
        let mut store = two_profiles();
        store.load = |name| {
            LOADS.fetch_add(1, Ordering::SeqCst);
            drop(GATE.lock().unwrap());
            Ok(Lighting::solid(if name == "Day" { [1; 3] } else { [2; 3] }))
        };
        let mut window = Window::open_profiles(store);
        window.view.model.wheel_available = true;
        window.view.wheel_preview = Some(|_| {
            SENT.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });
        window.frame(Vec::new());

        // The last click wins, and clicks during a load start no extra workers.
        let gate = GATE.lock().unwrap();
        window.click("Day");
        window.click("night");
        window.click("Day");
        window.click("night");
        assert!(window.shows("Loading \"night\""));
        // The button would send the color from before the click.
        window.click("Preview for 3 seconds");
        drop(gate);
        window.wait_for_store();
        assert!(window.shows("#020202"));
        assert_eq!(LOADS.load(Ordering::SeqCst), 2);
        assert_eq!(SENT.load(Ordering::SeqCst), 0);

        // A color picked during a load stays.
        let gate = GATE.lock().unwrap();
        window.click("Day");
        window.lighting().color = [255, 0, 0];
        drop(gate);
        window.wait_for_store();
        assert!(window.shows("#FF0000"));
        assert!(window.shows("\"Day\" was not loaded because you changed the lighting."));

        // So does the color when the user stops waiting.
        let gate = GATE.lock().unwrap();
        window.click("Day");
        window.click("Stop waiting");
        drop(gate);
        window.wait_for_store();
        assert!(window.shows("#FF0000"));
        assert!(window.shows("Stopped waiting for the profile."));
    }

    #[test]
    fn edit_clears_an_old_load_failure() {
        let mut store = two_profiles();
        store.load = |name| match name {
            "night" => Ok(night()),
            _ => Err("damaged".to_string()),
        };
        let mut window = Window::open_profiles(store);
        window.click("night");
        window.wait_for_store();
        window.click("Day");
        window.wait_for_store();
        assert!(window.shows("Could not load \"Day\": damaged"));

        window.lighting().color = [255, 0, 0];
        window.frame(Vec::new());
        assert!(!window.shows("Could not load"));
        assert!(window.shows("Changed from profile: night"));
        // Going back to the earlier lighting does not bring the message back.
        *window.lighting() = night();
        window.frame(Vec::new());
        assert!(!window.shows("Could not load"));
        assert!(window.shows("Profile: night"));
    }

    #[test]
    fn f5_on_the_profiles_tab_stays_there_and_reports_the_refresh() {
        static GATE: Mutex<()> = Mutex::new(());
        static SENT: AtomicUsize = AtomicUsize::new(0);
        let mut window = Window::open_profiles(two_profiles());
        window.view.wheel_preview = Some(|_| {
            SENT.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });
        window.view.source = Some(|| {
            drop(GATE.lock().unwrap());
            Err("service\nstopped".to_string())
        });
        let gate = GATE.lock().unwrap();
        window.press(Key::F5, Modifiers::NONE);
        assert_eq!(window.view.tab, super::Tab::Profiles);
        assert!(window.shows("Checking for HID products"));
        assert!(!window.shows("Preview needs one listed Haste 2."));
        drop(gate);
        window.wait_for_refresh();
        assert_eq!(window.view.tab, super::Tab::Profiles);
        assert!(window.shows("Could not refresh: service\u{FFFD}stopped"));
        assert!(window.shows("Check again"));

        window.view.source = Some(|| Ok(with_wheel()));
        // Without a release, egui would mark the next press as a repeat.
        window.release(Key::F5);
        window.press(Key::F5, Modifiers::NONE);
        window.wait_for_refresh();
        assert_eq!(window.view.tab, super::Tab::Profiles);
        assert!(!window.shows("Could not refresh"));
        assert!(window.shows("Quit NGENUITY first."));
        assert_eq!(SENT.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn closing_the_window_lets_a_save_finish() {
        static DONE: AtomicUsize = AtomicUsize::new(0);
        let mut store = two_profiles();
        store.save = |_, _| {
            std::thread::sleep(Duration::from_millis(200));
            DONE.fetch_add(1, Ordering::SeqCst);
            Ok(())
        };
        let mut window = Window::open_profiles(store);
        window.click("Name this lighting");
        window.type_text("Dusk");
        window.click("Save as new");
        assert!(window.shows("Saving \"Dusk\""));
        drop(window);
        assert_eq!(DONE.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn profile_controls_fit_the_smallest_window_and_arrows_reach_every_row() {
        let mut store = two_profiles();
        store.list = || Ok((0..40).map(|index| format!("Color {index:02}")).collect());
        store.load = |_| Ok(Lighting::solid([9; 3]));
        let mut window = Window::open_profiles_at(Vec2::new(420.0, 320.0), store);
        window.view.model.wheel_available = true;
        window.view.wheel_preview = Some(|_| Ok(()));
        window.frame(Vec::new());
        window.frame(Vec::new());
        // The editor starts closed here, so the profiles are in reach.
        let area = window.tab_area("Only Preview");
        for text in [
            "Solid #FF00FF, 100%",
            "Preview for 3 seconds",
            "Not from a saved profile",
            "Save as new",
            "Reload",
            "Color 00",
        ] {
            let rect = window.find(text);
            assert!(area.contains_rect(rect), "{text:?} at {rect:?}, {area:?}");
        }

        window.click("Color 00");
        window.wait_for_store();
        for (key, presses, name) in [
            (Key::ArrowDown, 1, "Color 01"),
            (Key::ArrowDown, 20, "Color 21"),
            (Key::ArrowUp, 2, "Color 19"),
        ] {
            for _ in 0..presses {
                window.press(key, Modifiers::NONE);
                window.frame(Vec::new());
            }
            window.press(Key::Enter, Modifiers::NONE);
            window.wait_for_store();
            assert_eq!(window.profile(), Some(name));
        }
        window.press(Key::End, Modifiers::NONE);
        // The list scrolls with a short animation.
        for _ in 0..60 {
            window.frame(Vec::new());
        }
        window.press(Key::Enter, Modifiers::NONE);
        window.wait_for_store();
        assert_eq!(window.profile(), Some("Color 39"));
        // The focused row was scrolled into view.
        assert!(window.painted.iter().any(|(_, shown)| shown == "Color 39"));
        window.press(Key::Home, Modifiers::NONE);
        window.frame(Vec::new());
        window.press(Key::Space, Modifiers::NONE);
        window.wait_for_store();
        assert_eq!(window.profile(), Some("Color 00"));
    }

    #[test]
    fn profiles_are_hidden_without_a_store() {
        let mut window = Window::open_live(two_devices());
        assert!(!window.shows("Profiles"));
        window.press(Key::S, Modifiers::COMMAND);
        assert!(window.shows("Example Mouse"));
    }

    #[test]
    fn device_view_states_what_a_listing_means() {
        let window = Window::open(two_devices(), no_plugins());
        assert!(window.shows("HID products (2)"));
        assert!(window.shows("same name and VID:PID are combined"));
        assert!(window.shows("does not mean OpenRustyGB can control the lighting"));
        assert!(window.shows("does not open devices or change lighting"));

        let mut empty = Window::open(Vec::new(), no_plugins());
        assert!(empty.shows("No HID products were listed"));
        empty.view.model.inventory_failed = true;
        empty.frame(Vec::new());
        assert!(empty.shows("HID inventory unavailable"));
        empty.click("Plugins");
        assert!(empty.shows("No plugin manifests are listed"));
    }

    #[test]
    fn keyboard_filter_narrows_the_list_and_copy_follows_it() {
        let mut window = Window::open(two_devices(), no_plugins());
        window.press(Key::F, Modifiers::COMMAND);
        window.frame(vec![Event::Text("0b97".to_string())]);
        window.frame(Vec::new());
        assert!(window.shows("Example Mouse"));
        assert!(!window.shows("Example Keyboard"));
        assert!(window.shows("Showing 1 of 2"));

        window.click("Copy list");
        assert_eq!(window.copied, ["Example Mouse (03F0:0B97)"]);
        assert!(window.shows("Copied 1 product."));

        window.click("Clear");
        assert!(window.shows("Example Keyboard"));
    }

    #[test]
    fn refresh_updates_the_list_the_count_and_the_report() {
        let mut window = Window::open_live(Vec::new());
        assert!(window.shows("Connect a device, then choose Refresh."));
        window.click("Refresh");
        window.wait_for_refresh();
        assert!(window.shows("List updated: 2 added."));
        assert!(window.shows("HID products (2)"));
        assert!(window.shows("Example Mouse"));

        window.press(Key::F5, Modifiers::NONE);
        window.wait_for_refresh();
        assert!(window.shows("Checked. No changes to this list."));

        window.click("Report");
        window.click("Copy report");
        assert!(window.copied[0].contains("Device Example Mouse"));
    }

    #[test]
    fn disconnected_products_leave_the_filtered_list() {
        let mut window = Window::open_live(two_devices());
        window.press(Key::F, Modifiers::COMMAND);
        window.frame(vec![Event::Text("0b97".to_string())]);
        window.frame(Vec::new());
        // The filter matched the second row, which no longer exists after this.
        window.view.source = Some(|| Ok(listed(vec!["Example Keyboard (046D:C33F)".to_string()])));
        window.click("Refresh");
        window.wait_for_refresh();
        assert!(window.shows("List updated: 1 removed."));
        assert!(window.shows("No products match this filter"));
        assert!(window.shows("0b97"));

        window.view.source = Some(|| Ok(listed(two_devices())));
        window.click("Refresh");
        window.wait_for_refresh();
        assert!(window.shows("Example Mouse"));
        assert!(window.shows("Showing 1 of 2"));

        window.view.source = Some(|| Ok(listed(Vec::new())));
        window.click("Refresh");
        window.wait_for_refresh();
        assert!(window.shows("List updated: 2 removed."));
        assert!(window.shows("No HID products were listed"));
    }

    #[test]
    fn failed_refresh_keeps_the_list_and_marks_it_until_one_succeeds() {
        let mut window = Window::open_live(two_devices());
        window.view.source = Some(|| Err("service\nstopped".to_string()));
        window.click("Refresh");
        window.wait_for_refresh();
        assert!(window.shows("Could not refresh: service\u{FFFD}stopped"));
        assert!(window.shows("from an earlier check and may be out of date"));
        assert!(window.shows("Example Mouse"));
        assert!(!window.shows("HID products (2)"));
        assert!(window.view.report.join("\n").contains("earlier check"));

        window.view.source = Some(|| Ok(listed(two_devices())));
        window.click("Refresh");
        window.wait_for_refresh();
        assert!(!window.shows("Could not refresh"));
        assert!(!window.shows("may be out of date"));
        assert!(window.shows("HID products (2)"));
    }

    #[test]
    fn startup_failure_can_be_retried() {
        let mut window = Window::open_live(Vec::new());
        window.view.model.inventory_failed = true;
        window.frame(Vec::new());
        assert!(window.shows("HID inventory unavailable"));
        assert!(window.shows("Choose Refresh to try again."));
        window.click("Refresh");
        window.wait_for_refresh();
        assert!(!window.shows("HID inventory unavailable"));
        assert!(window.shows("Example Keyboard"));
    }

    #[test]
    fn repeated_requests_wait_for_the_running_refresh() {
        let mut window = Window::open_live(two_devices());
        // A worker that has not answered yet. A second worker would replace this channel.
        let (sender, result) = std::sync::mpsc::channel();
        window.view.refresh = RefreshState::Running(result);
        window.frame(Vec::new());
        assert!(window.shows("Checking for HID products"));
        assert!(window.shows("Example Mouse"));
        window.click("Refresh");
        window.click("Refresh");
        window.press(Key::F5, Modifiers::NONE);
        // The rest of the window still responds.
        window.click("Plugins");
        assert!(window.shows("No plugin manifests are listed"));
        window.click("HID products");

        sender
            .send(Ok(listed(vec!["Only answer".to_string()])))
            .unwrap();
        window.frame(Vec::new());
        assert!(window.shows("Only answer"));
        assert!(window.shows("List updated: 1 added, 2 removed."));
    }

    #[test]
    fn crashed_refresh_is_reported_and_can_be_retried() {
        let mut window = Window::open_live(two_devices());
        let (sender, result) = std::sync::mpsc::channel();
        window.view.refresh = RefreshState::Running(result);
        drop(sender);
        window.frame(Vec::new());
        assert!(window.shows("Could not refresh: the check ended without a result"));
        assert!(window.shows("Example Mouse"));
        window.click("Refresh");
        window.wait_for_refresh();
        assert!(window.shows("Checked. No changes to this list."));
    }

    #[test]
    fn fixed_list_offers_no_refresh() {
        let mut window = Window::open(two_devices(), no_plugins());
        assert!(!window.shows("Refresh"));
        window.click("Plugins");
        window.press(Key::F5, Modifiers::NONE);
        assert!(matches!(window.view.refresh, RefreshState::Startup));
        assert!(window.shows("No plugin manifests are listed"));

        let empty = Window::open(Vec::new(), no_plugins());
        assert!(!empty.shows("Refresh"));
        assert!(empty.shows("close and reopen this window"));
    }

    #[test]
    fn holding_f5_refreshes_once() {
        let mut window = Window::open_live(two_devices());
        window.press(Key::F5, Modifiers::NONE);
        window.wait_for_refresh();
        // No release was sent, so egui marks the next press as a repeat.
        window.press(Key::F5, Modifiers::NONE);
        assert!(matches!(window.view.refresh, RefreshState::Finished(_)));
    }

    #[test]
    fn change_summary_ignores_order() {
        let mut reversed = two_devices();
        reversed.reverse();
        assert_eq!(
            describe_change(&two_devices(), &reversed),
            "Checked. No changes to this list."
        );
    }

    #[test]
    fn filter_needs_every_word() {
        let rows = two_devices();
        assert_eq!(matching(&rows, ""), [0, 1]);
        assert_eq!(matching(&rows, " EXAMPLE  046d "), [0]);
        assert!(matching(&rows, "mouse 046d").is_empty());
    }

    #[test]
    fn long_lists_draw_only_visible_rows() {
        let devices = (0..5000).map(|index| format!("Device {index}")).collect();
        let window = Window::open(devices, no_plugins());
        assert!(window.shows("Device 0"));
        let drawn = window.painted.len();
        assert!(drawn < 100, "{drawn} text shapes");
    }

    #[test]
    fn typed_folder_is_scanned_and_reasons_are_shown() {
        let directory = TempDir::new();
        directory.write(
            "good.orp.json",
            br#"{"name":"Good","version":"2","description":"Waves","api_version":1}"#,
        );
        directory.write("bad.dll", b"MZ");

        let mut window = Window::open(two_devices(), no_plugins());
        window.click("Plugins");
        assert!(window.shows("No plugin manifests are listed"));
        window.click("Type a path");
        let typed = format!("\"{}\"", directory.path().display());
        window.frame(vec![Event::Text(typed)]);
        window.press(Key::Enter, Modifiers::NONE);
        window.wait_for_scan();
        assert!(window.shows("Plugins (1)"));
        assert!(window.shows("1 valid manifest, 1 refused"));
        assert!(window.shows("Good 2 - Waves"));
        assert!(window.shows("bad.dll: native and Qt plugin binaries are not loaded"));

        window.click("Report");
        window.click("Copy report");
        assert!(window.copied[0].contains("Plugin Good 2"));
        assert!(window.copied[0].contains("Refused bad.dll"));
    }

    #[test]
    fn failed_scan_keeps_the_earlier_list_and_says_so() {
        let directory = TempDir::new();
        let startup = Scan {
            loaded: vec![PluginRecord {
                name: "Startup".to_string(),
                version: "1".to_string(),
                description: String::new(),
                api_version: 1,
            }],
            refused: Vec::new(),
        };
        let mut window = Window::open(Vec::new(), startup);
        window.click("Plugins");
        window.click("Type a path");
        let missing = directory.path().join("missing").display().to_string();
        window.frame(vec![Event::Text(missing)]);
        window.frame(Vec::new());
        window.click("Scan folder");
        window.wait_for_scan();
        assert!(window.shows("plugin directory could not be read"));
        assert!(window.shows("The list below is from before this scan."));
        assert!(window.shows("Startup 1"));
    }

    #[test]
    fn dropped_manifest_scans_its_folder() {
        let directory = TempDir::new();
        directory.write("drop.orp.json", br#"{"name":"Dropped","api_version":1}"#);
        let mut window = Window::open(Vec::new(), no_plugins());
        window.run(RawInput {
            dropped_files: vec![DroppedFile {
                path: Some(directory.path().join("drop.orp.json")),
                ..DroppedFile::default()
            }],
            ..RawInput::default()
        });
        window.wait_for_scan();
        assert!(window.shows("Dropped 0"));
    }

    #[test]
    fn startup_folder_opens_the_plugins_tab_and_reports_its_result() {
        let directory = TempDir::new();
        directory.write("first.orp.json", br#"{"name":"First","api_version":1}"#);
        let mut window = Window::open(two_devices(), no_plugins());
        let folder = directory.path().to_path_buf();
        window.view.open_plugin_folder(folder.clone(), &window.ctx);
        window.wait_for_scan();
        assert!(window.shows("First 0"));
        assert!(window.shows(&format!("Scanned {}", folder.display())));
        assert_eq!(window.view.plugin_folder, folder.display().to_string());

        let missing = folder.join("missing");
        window.view.open_plugin_folder(missing, &window.ctx);
        window.wait_for_scan();
        assert!(window.shows("plugin directory could not be read"));
    }

    #[test]
    fn waiting_can_be_stopped() {
        let mut window = Window::open(Vec::new(), no_plugins());
        window.click("Plugins");
        // A worker that has not answered yet, such as one on an offline share.
        let (sender, result) = std::sync::mpsc::channel();
        window.view.scan = ScanState::Running(ScanJob {
            directory: PathBuf::from("offline"),
            result,
        });
        window.frame(Vec::new());
        assert!(window.shows("Scanning offline"));
        window.click("Stop waiting");
        assert!(window.shows("Stopped waiting for the scan."));
        assert!(sender.send(Ok(no_plugins())).is_err());
    }

    #[test]
    fn lost_worker_is_reported() {
        let mut window = Window::open(Vec::new(), no_plugins());
        window.click("Plugins");
        let (sender, result) = std::sync::mpsc::channel();
        window.view.scan = ScanState::Running(ScanJob {
            directory: PathBuf::from("lost"),
            result,
        });
        drop(sender);
        window.wait_for_scan();
        assert!(window.shows("The scan ended without a result."));
    }

    #[test]
    fn folder_input_drops_quotes_and_blanks() {
        assert_eq!(
            folder_from_input(" \"C:\\My Plugins\" "),
            Some(PathBuf::from("C:\\My Plugins"))
        );
        assert_eq!(folder_from_input("\"\""), None);
        assert_eq!(folder_from_input("  "), None);
    }
}
