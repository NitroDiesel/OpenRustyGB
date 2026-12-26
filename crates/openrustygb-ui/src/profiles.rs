//! Named lighting profiles: browse, load, and save as new.
//!
//! Nothing here can reach a device. Loading a profile only changes the lighting
//! shown in the window. Store calls run on worker threads because a disk can be slow.

use std::ops::Range;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use eframe::egui::{
    self, Align, Button, Event, EventFilter, FocusDirection, Id, Key, Label, Layout, Rect,
    RichText, ScrollArea, TextEdit, Ui, UiBuilder,
};
use openrustygb_domain::Lighting;

use crate::lighting::spinner;
use crate::text::clean_text;
use crate::view::{MIN_LIST_HEIGHT, empty_state};

/// Longest profile name, in characters.
const MAX_NAME: usize = 64;
/// Closing the window waits this long for a save that is still running.
const SAVE_GRACE: Duration = Duration::from_secs(2);
/// Height of one profile, and the space below it.
const ROW_HEIGHT: f32 = 20.0;
const ROW_GAP: f32 = 2.0;

/// Storage for named lighting profiles.
///
/// Every function runs on a worker thread and must not touch a device. Calls can overlap:
/// `list` runs beside the others, and a call the user stopped waiting for keeps running.
/// Errors are shown to the user after "Could not …:".
#[derive(Clone, Copy, Debug)]
pub struct ProfileStore {
    /// Names of the saved profiles, in any order. No profiles is `Ok`, not an error.
    pub list: fn() -> Result<Vec<String>, String>,
    /// Lighting of one listed profile.
    pub load: fn(&str) -> Result<Lighting, String>,
    /// Create a profile. It must fail when the name is taken: the window checks its own
    /// list first, but that list can be out of date.
    pub save: fn(&str, Lighting) -> Result<(), String>,
}

type Job<T> = Receiver<Result<T, String>>;

/// The last load or save. They share one state, so they cannot overlap.
enum Action {
    Idle,
    Loading(Load),
    LoadFailed {
        message: String,
        /// Lighting shown at the failure. The message is dropped once it changes.
        shown: Lighting,
    },
    Saving(Save),
    SaveFailed(String),
    Saved(String),
}

struct Load {
    name: String,
    job: Job<Lighting>,
    /// Lighting shown at the click. A later edit by the user wins over the result.
    shown: Lighting,
    /// A profile chosen while this one was loading. It replaces this result.
    next: Option<String>,
}

struct Save {
    name: String,
    lighting: Lighting,
    job: Job<()>,
}

/// Profile list, name field, and the running store calls.
pub(crate) struct ProfilePanel {
    store: ProfileStore,
    // Stopping a wait cannot cancel a blocked filesystem call. Keep counting
    // abandoned calls until their threads actually return.
    workers: Arc<()>,
    /// Sorted by lowercase name.
    names: Vec<String>,
    /// Whether `names` ever came from the store.
    listed: bool,
    listing: Option<Job<Vec<String>>>,
    list_error: Option<String>,
    action: Action,
    /// Contents of the name field.
    name: String,
    /// Profile last loaded or saved, with its stored lighting.
    current: Option<(String, Lighting)>,
    /// Row with the keyboard focus, and its widget.
    focused_row: Option<(usize, Id)>,
}

impl ProfilePanel {
    pub(crate) fn new(store: ProfileStore) -> Self {
        Self {
            store,
            workers: Arc::new(()),
            names: Vec::new(),
            listed: false,
            listing: None,
            list_error: None,
            action: Action::Idle,
            name: String::new(),
            current: None,
            focused_row: None,
        }
    }

    /// Whether the lighting shown is about to be replaced by a profile.
    pub(crate) fn loading(&self) -> bool {
        matches!(self.action, Action::Loading(_))
    }

    #[cfg(test)]
    pub(crate) fn busy(&self) -> bool {
        self.listing.is_some() || matches!(self.action, Action::Loading(_) | Action::Saving(_))
    }

    #[cfg(test)]
    pub(crate) fn current_name(&self) -> Option<&str> {
        self.current.as_ref().map(|(name, _)| name.as_str())
    }

    #[cfg(test)]
    pub(crate) fn replace_store(&mut self, store: ProfileStore) {
        self.store = store;
    }

    /// Read the list again unless that is already happening.
    pub(crate) fn reload(&mut self) {
        if self.listing.is_none() {
            self.start_list();
        }
    }

    /// Replaces a running list, whose result may predate a save.
    fn start_list(&mut self) {
        match spawn(&self.workers, "profile-list", self.store.list) {
            Ok(job) => self.listing = Some(job),
            Err(reason) => self.fail_list(&reason),
        }
    }

    fn fail_list(&mut self, reason: &str) {
        self.listing = None;
        self.list_error = Some(format!("Could not read profiles: {}", clean_text(reason)));
    }

    /// Take finished results. A loaded profile replaces `lighting`.
    pub(crate) fn poll(&mut self, ctx: &egui::Context, lighting: &mut Lighting) {
        match self.listing.as_ref().and_then(finished) {
            None => {}
            Some(Err(reason)) => self.fail_list(&reason),
            Some(Ok(mut names)) => {
                names.sort_by_cached_key(|name| name.to_lowercase());
                self.names = names;
                self.listed = true;
                self.listing = None;
                self.list_error = None;
            }
        }
        match std::mem::replace(&mut self.action, Action::Idle) {
            Action::Loading(load) => self.poll_load(load, lighting),
            Action::Saving(save) => self.poll_save(save),
            // The user moved on. The action stays idle.
            Action::LoadFailed { shown, .. } if shown != *lighting => {}
            other => self.action = other,
        }
        if self.listing.is_some() || matches!(self.action, Action::Loading(_) | Action::Saving(_)) {
            // Also covers other tabs and a worker that panics.
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    fn poll_load(&mut self, load: Load, lighting: &mut Lighting) {
        let Some(result) = finished(&load.job) else {
            self.action = Action::Loading(load);
            return;
        };
        let name = quoted(load.next.as_ref().unwrap_or(&load.name));
        if *lighting != load.shown {
            self.action = Action::LoadFailed {
                message: format!(
                    "{name} was not loaded because you changed the lighting. Choose it again to load it."
                ),
                shown: *lighting,
            };
        } else if let Some(next) = load.next {
            self.start_load(next, *lighting);
        } else {
            match result {
                Ok(loaded) => {
                    *lighting = loaded;
                    self.current = Some((load.name, loaded));
                }
                Err(reason) => {
                    self.action = Action::LoadFailed {
                        message: format!("Could not load {name}: {}", clean_text(&reason)),
                        shown: *lighting,
                    };
                }
            }
        }
    }

    fn poll_save(&mut self, save: Save) {
        self.action = match finished(&save.job) {
            None => Action::Saving(save),
            Some(Err(reason)) => Action::SaveFailed(format!(
                "Could not save {}: {}",
                quoted(&save.name),
                clean_text(&reason)
            )),
            Some(Ok(())) => {
                // Keep a name typed for the next profile while this one was saving.
                if self.name.trim() == save.name {
                    self.name.clear();
                }
                self.start_list();
                let message = format!("Saved {}.", quoted(&save.name));
                self.current = Some((save.name, save.lighting));
                Action::Saved(message)
            }
        };
    }

    /// Load one profile. A choice made during a load waits, so clicks start no extra
    /// threads and the last one wins.
    fn start_load(&mut self, name: String, shown: Lighting) {
        match &mut self.action {
            Action::Saving(_) => return,
            Action::Loading(load) => {
                load.shown = shown;
                load.next = (name != load.name).then_some(name);
                return;
            }
            _ => {}
        }
        let load = self.store.load;
        let wanted = name.clone();
        self.action = match spawn(&self.workers, "profile-load", move || load(&wanted)) {
            Ok(job) => Action::Loading(Load {
                name,
                job,
                shown,
                next: None,
            }),
            Err(reason) => Action::LoadFailed {
                message: format!("Could not load the profile: {reason}"),
                shown,
            },
        };
    }

    /// Save under the typed name. Does nothing while a store call runs or when the name
    /// is not usable.
    fn start_save(&mut self, lighting: Lighting) {
        if !self.can_save() {
            return;
        }
        let name = self.name.trim().to_string();
        let save = self.store.save;
        let wanted = name.clone();
        self.action = match spawn(&self.workers, "profile-save", move || {
            save(&wanted, lighting)
        }) {
            Ok(job) => Action::Saving(Save {
                name,
                lighting,
                job,
            }),
            Err(reason) => Action::SaveFailed(format!("Could not save the profile: {reason}")),
        };
    }

    fn can_save(&self) -> bool {
        !matches!(self.action, Action::Loading(_) | Action::Saving(_))
            && check_name(self.name.trim(), &self.names).is_ok()
    }

    /// Which profile the lighting belongs to, or how loading one is going.
    pub(crate) fn show_current(&mut self, ui: &mut Ui, lighting: Lighting) {
        let mut stop = false;
        match &self.action {
            Action::Loading(load) => {
                let name = load.next.as_ref().unwrap_or(&load.name);
                stop = progress(ui, &format!("Loading {}…", quoted(name)));
            }
            // The lighting can change earlier in this frame, after `poll`.
            Action::LoadFailed { message, shown } if *shown == lighting => error(ui, message),
            _ => {
                let text = match &self.current {
                    None => "Not from a saved profile".to_string(),
                    Some((name, stored)) if *stored == lighting => {
                        format!("Profile: {}", clean_text(name))
                    }
                    Some((name, _)) => format!("Changed from profile: {}", clean_text(name)),
                };
                // The same height as the progress line, so the rows below do not jump.
                ui.horizontal(|ui| ui.add(Label::new(text).truncate()));
            }
        }
        if stop {
            self.action = Action::LoadFailed {
                message: "Stopped waiting for the profile.".to_string(),
                shown: lighting,
            };
        }
    }

    /// Name field, save button, and the result.
    pub(crate) fn show_save(&mut self, ui: &mut Ui, lighting: Lighting) {
        ui.horizontal(|ui| {
            let label = ui.label("New profile");
            let width = (ui.available_width() - 120.0).max(120.0);
            let response = ui
                .add(
                    TextEdit::singleline(&mut self.name)
                        .id(profile_name_id())
                        .desired_width(width)
                        .hint_text("Name this lighting"),
                )
                .labelled_by(label.id);
            if response.changed() && matches!(self.action, Action::SaveFailed(_) | Action::Saved(_))
            {
                self.action = Action::Idle;
            }
            let clicked = ui
                .add_enabled(self.can_save(), Button::new("Save as new"))
                .on_hover_text("Save the lighting above to this computer (Ctrl+S to name it)")
                .clicked();
            let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            if clicked || entered {
                self.start_save(lighting);
            }
        });
        let mut stop = false;
        let name = self.name.trim();
        match &self.action {
            Action::Saving(save) => stop = progress(ui, &format!("Saving {}…", quoted(&save.name))),
            Action::SaveFailed(message) => error(ui, message),
            Action::Saved(message) if name.is_empty() => {
                ui.horizontal(|ui| ui.add(Label::new(message).truncate()));
            }
            _ => match check_name(name, &self.names) {
                Err(reason) if !name.is_empty() => error(ui, &reason),
                _ => {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Letters, numbers, spaces, - and _. Up to 64 characters.");
                    });
                }
            },
        }
        if stop {
            self.action = Action::SaveFailed(
                "Stopped waiting. The profile may still be saved. Choose Reload to check."
                    .to_string(),
            );
        }
    }

    /// Saved profiles. `bottom` is where the tab ends when it is not scrolled.
    pub(crate) fn show_list(
        &mut self,
        ui: &mut Ui,
        lighting: Lighting,
        enabled: bool,
        bottom: f32,
    ) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(if self.listed && self.list_error.is_none() {
                format!("Saved profiles ({})", self.names.len())
            } else {
                "Saved profiles".to_string()
            });
            let clicked = ui
                .add_enabled(self.listing.is_none(), Button::new("Reload"))
                .on_hover_text("Read the saved profiles again")
                .clicked();
            if clicked {
                self.reload();
            }
            if self.listing.is_some() {
                spinner(ui);
                ui.label("Reading…");
            }
        });
        if let Some(message) = &self.list_error {
            error(ui, message);
            if !self.names.is_empty() {
                ui.label("The list below is from an earlier check and may be out of date.");
            }
        }
        if self.names.is_empty() {
            if self.listed && self.list_error.is_none() {
                empty_state(
                    ui,
                    "No saved profiles yet",
                    "Set the lighting above, name it, then choose Save as new.",
                );
            }
            return;
        }

        let enabled = enabled && !matches!(self.action, Action::Saving(_));
        let height = (bottom - ui.cursor().top()).floor();
        let chosen = if height < MIN_LIST_HEIGHT {
            // The tab scrolls as a whole. A list with its own scroll bar could not bring
            // a focused row into view here.
            self.show_rows(ui, lighting, enabled)
        } else {
            ScrollArea::vertical()
                .id_salt("profiles")
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| self.show_rows(ui, lighting, enabled))
                .inner
        };
        if let Some(name) = chosen {
            self.start_load(name, lighting);
        }
    }

    /// Returns the profile chosen in this frame.
    ///
    /// Only the rows in view are laid out, and the ones around the keyboard focus. `egui`
    /// drops the focus of a widget that is not drawn.
    fn show_rows(&mut self, ui: &mut Ui, lighting: Lighting, enabled: bool) -> Option<String> {
        let moved_to = self.move_row_focus(ui);
        let current = self
            .current
            .as_ref()
            .filter(|(_, stored)| *stored == lighting)
            .map(|(name, _)| name);
        let mut chosen = None;
        let mut focused_row = None;
        ui.add_enabled_ui(enabled, |ui| {
            ui.spacing_mut().interact_size.y = ROW_HEIGHT;
            ui.spacing_mut().button_padding.y = 2.0;
            let count = self.names.len();
            let size = egui::vec2(ui.available_width(), row_top(count) - ROW_GAP);
            let (_, area) = ui.allocate_space(size);

            let focus = moved_to.or(self.focused_row.map(|(row, _)| row));
            let mut rows: Vec<usize> = around(rows_in_view(area, ui.clip_rect()), count).collect();
            if let Some(row) = focus {
                // The Tab key moves to the next row that is drawn.
                rows.extend(around(row..row + 1, count));
                rows.sort_unstable();
                rows.dedup();
            }
            for row in rows {
                let name = &self.names[row];
                let corner = area.min + egui::vec2(0.0, row_top(row));
                let place = UiBuilder::new()
                    // The same row keeps its widget when other rows are drawn.
                    .id_salt(row_salt(row))
                    .global_scope(true)
                    .max_rect(Rect::from_min_size(
                        corner,
                        egui::vec2(area.width(), ROW_HEIGHT),
                    ))
                    .layout(Layout::top_down_justified(Align::Min));
                let button = Button::selectable(current == Some(name), clean_text(name));
                let response = ui.new_child(place).add(button.truncate());
                if moved_to == Some(row) {
                    // Without this `egui` would move the focus once more.
                    ui.memory_mut(|memory| memory.move_focus(FocusDirection::None));
                    response.request_focus();
                    // A focus request does not count as `gained_focus`.
                    response.scroll_to_me(None);
                }
                if response.gained_focus() {
                    response.scroll_to_me(None);
                }
                if response.clicked() {
                    // So that the arrow keys continue from a clicked row.
                    response.request_focus();
                    chosen = Some(name.clone());
                }
                if response.has_focus() {
                    let arrows = EventFilter {
                        vertical_arrows: true,
                        ..EventFilter::default()
                    };
                    ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, arrows));
                    focused_row = Some((row, response.id));
                }
            }
        });
        self.focused_row = focused_row;
        chosen
    }

    /// Row that the arrow, Home, and End keys of this frame lead to. The focus search in
    /// `egui` can miss rows that are scrolled out of view.
    fn move_row_focus(&self, ui: &Ui) -> Option<usize> {
        let (from, id) = self.focused_row?;
        if !ui.memory(|memory| memory.has_focus(id)) {
            return None;
        }
        let last = self.names.len().checked_sub(1)?;
        let to = ui.input(|input| {
            input.events.iter().fold(from, |row, event| match event {
                Event::Key {
                    key, pressed: true, ..
                } => match key {
                    Key::ArrowUp => row.saturating_sub(1),
                    Key::ArrowDown => (row + 1).min(last),
                    Key::Home => 0,
                    Key::End => last,
                    _ => row,
                },
                _ => row,
            })
        });
        (to != from).then_some(to)
    }
}

impl Drop for ProfilePanel {
    /// Give a save that was just requested time to finish before the process exits. The
    /// wait is bounded because a disk may never answer.
    fn drop(&mut self) {
        if let Action::Saving(save) = &self.action {
            // Nobody is left to read the result.
            let _ = save.job.recv_timeout(SAVE_GRACE);
        }
    }
}

/// Name of the widget scope of one profile row.
fn row_salt(row: usize) -> (&'static str, usize) {
    ("profile-row", row)
}

#[cfg(test)]
pub(crate) fn row_id(row: usize) -> Id {
    Id::new(row_salt(row))
}

/// Distance from the top of the list to a row.
#[expect(
    clippy::cast_precision_loss,
    reason = "a list never gets near the 16 million rows where f32 loses whole numbers"
)]
fn row_top(row: usize) -> f32 {
    row as f32 * (ROW_HEIGHT + ROW_GAP)
}

/// Rows of a list at `area` that `view` cuts or holds. The end can lie past the list.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the values are not negative, and the cast saturates"
)]
fn rows_in_view(area: Rect, view: Rect) -> Range<usize> {
    let row_at = |y: f32| ((y - area.top()).max(0.0) / (ROW_HEIGHT + ROW_GAP)) as usize;
    row_at(view.top())..row_at(view.bottom()) + 1
}

/// The rows and one more on each side, within a list of `count` rows.
fn around(rows: Range<usize>, count: usize) -> Range<usize> {
    rows.start.saturating_sub(1).min(count)..(rows.end + 1).min(count)
}

pub(crate) fn profile_name_id() -> Id {
    Id::new("profile-name")
}

/// Why a trimmed name cannot be used for a new profile.
///
/// Case is ignored because some file systems ignore it. `taken` is sorted by lowercase
/// name, so that a long list costs little in every frame.
fn check_name(name: &str, taken: &[String]) -> Result<(), String> {
    if name.is_empty() {
        return Err("Type a name.".to_string());
    }
    let allowed =
        |character: char| character.is_alphanumeric() || matches!(character, ' ' | '-' | '_');
    if !name.chars().all(allowed) {
        return Err("Use only letters, numbers, spaces, - and _.".to_string());
    }
    let length = name.chars().count();
    if length > MAX_NAME {
        return Err(format!(
            "Use at most {MAX_NAME} characters. This name has {length}."
        ));
    }
    let folded = name.to_lowercase();
    if let Ok(index) = taken.binary_search_by_key(&folded, |taken| taken.to_lowercase()) {
        return Err(format!(
            "{} already exists. Use another name.",
            quoted(&taken[index])
        ));
    }
    Ok(())
}

/// Run one store call on its own thread. The result is dropped when nobody waits.
fn spawn<T: Send + 'static>(
    workers: &Arc<()>,
    thread_name: &str,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<Job<T>, String> {
    // Only the UI thread starts jobs. The panel itself owns one reference.
    const MAX_WORKERS: usize = 4;
    if Arc::strong_count(workers) > MAX_WORKERS {
        return Err("The disk is still busy with earlier requests. Try again later.".into());
    }
    let slot = Arc::clone(workers);
    let (sender, job) = mpsc::channel();
    thread::Builder::new()
        .name(thread_name.to_string())
        .spawn(move || {
            let result = work();
            drop(slot);
            let _ = sender.send(result);
        })
        .map(|_| job)
        .map_err(|error| error.to_string())
}

fn finished<T>(job: &Job<T>) -> Option<Result<T, String>> {
    match job.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("it ended without a result".to_string())),
    }
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", clean_text(name))
}

fn error(ui: &mut Ui, message: &str) {
    ui.label(RichText::new(message).color(ui.visuals().error_fg_color));
}

/// Progress line. Returns whether the user stopped waiting.
fn progress(ui: &mut Ui, text: &str) -> bool {
    ui.horizontal(|ui| {
        // The button comes first so that a long name cannot push it out of view.
        let stop = ui.button("Stop waiting").clicked();
        spinner(ui);
        ui.add(Label::new(text).truncate());
        stop
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::check_name;

    #[test]
    fn names_follow_the_storage_rules() {
        let taken = ["day", "Night", "Ocean"].map(str::to_string);
        assert_eq!(check_name("Desk 2_a-b", &taken), Ok(()));
        assert_eq!(check_name(&"夕".repeat(64), &taken), Ok(()));
        for name in [
            "",
            "a/b",
            "..",
            "a.b",
            "a\tb",
            "DAY",
            "night",
            "ocean",
            &"a".repeat(65),
        ] {
            assert!(check_name(name, &taken).is_err(), "{name:?}");
        }
    }
}
