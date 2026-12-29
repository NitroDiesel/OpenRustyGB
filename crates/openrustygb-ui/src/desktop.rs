//! The native GPUI shell. Only explicit actions may start device or disk work.
mod catalog;
mod chrome;
mod effect;
mod explorer;
mod fields;
mod gear;
mod history;
mod input_check;
mod jobs;
mod kit;
mod pages;
mod scene;
mod studio;
mod values;

use crate::{
    DeviceList, DeviceSource, ProfileStore, ShellModel, WINDOW_TITLE, WheelPreview, scan_directory,
    shell_lines, text::clean_text,
};
use chrome::Palette;
use fields::Field;
use gpui::{
    Animation, AnimationExt, AnyElement, App, Application, Background, Bounds, BoxShadow, Canvas,
    ClipboardItem, Corners, Div, ElementInputHandler, EntityInputHandler, ExternalPaths,
    FocusHandle, FontWeight, KeyDownEvent, LineCap, LineJoin, Orientation, PathBuilder, PathStyle,
    Pixels, Platform, Point, RenderImage, Rgba, Role, SharedString, SpringAnimation, SpringConfig,
    SpringPlayback, SpringTarget, Stateful, StrokeOptions, Toggled, UTF16Selection, Window,
    WindowBounds, WindowOptions, canvas, div, ease_in_out, ease_out_quint, fill, linear_color_stop,
    linear_gradient, point, prelude::*, px, relative, rgb, size, transparent_black,
};
use openrustygb_domain::{Binding, DeviceProfile, Effect, Lighting, MouseSetup};
use std::{
    cell::RefCell,
    io,
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Eq, PartialEq, Debug)]
enum Tab {
    Devices,
    Lighting,
    Performance,
    Buttons,
    Profiles,
    Inventory,
    Plugins,
    Report,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum InventoryView {
    List,
    Layouts,
    Input,
    Catalog,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum ProfileScope {
    Lighting,
    MouseAndLighting,
}

impl ProfileScope {
    fn of(profile: DeviceProfile) -> Self {
        if profile.mouse.is_some() {
            Self::MouseAndLighting
        } else {
            Self::Lighting
        }
    }
}

#[cfg(windows)]
#[derive(Default)]
enum Picture {
    #[default]
    Unrequested,
    Requested(Option<Arc<RenderImage>>),
}

struct Desktop {
    mode: WindowMode,
    model: ShellModel,
    source: Option<DeviceSource>,
    preview: Option<WheelPreview>,
    profiles: Option<ProfileStore>,
    current: Option<String>,
    current_scope: ProfileScope,
    setup: MouseSetup,
    setup_baseline: MouseSetup,
    include_mouse: bool,
    gear: gear::Gear,
    baseline: Lighting,
    lighting: Lighting,
    history: history::History,
    phase_start: Instant,
    tab: Tab,
    light: bool,
    reduced: bool,
    inventory: InventoryView,
    hardware_page: usize,
    input: input_check::InputCheck,
    explorer: explorer::Explorer,
    studio: studio::Studio,
    chrome: chrome::Chrome,
    status: String,
    focus: FocusHandle,
    nav_focus: FocusHandle,
    fields: fields::Fields,
    names: Vec<String>,
    catalog: catalog::Catalog,
    work: Option<jobs::Job>,
    player: Option<gpui::Entity<effect::Player>>,
    playback: Option<(Instant, Lighting)>,
    #[cfg(windows)]
    pictures: [Picture; 7],
}

impl Desktop {
    fn simulated(&self) -> bool {
        matches!(self.mode, WindowMode::OfflinePreview(_))
    }

    fn go(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if tab != Tab::Lighting && self.comparing() {
            self.toggle_compare(cx);
        }
        if self.tab != tab && !self.busy() {
            self.status.clear();
        }
        if tab != Tab::Inventory {
            self.input.reset();
        }
        if tab != Tab::Plugins {
            self.pause_effect(cx);
        }
        if tab == Tab::Profiles
            && (matches!(self.tab, Tab::Performance | Tab::Buttons)
                || self.setup != self.setup_baseline)
        {
            self.include_mouse = true;
        }
        self.tab = tab;
        window.focus(&self.focus, cx);
        self.fields.reset_hex();
        if tab == Tab::Profiles {
            self.reload(cx);
        }
        cx.notify();
    }

    fn save_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.profiles.is_some() && !self.comparing() {
            self.go(Tab::Profiles, window, cx);
            self.fields.focus(Field::Name, window, cx);
        }
    }

    fn profile_draft(&self) -> DeviceProfile {
        DeviceProfile {
            lighting: self.lighting,
            mouse: self.include_mouse.then_some(self.setup),
        }
    }

    fn revert(&mut self, cx: &mut Context<Self>) {
        if self.busy() || self.comparing() {
            return;
        }
        self.lighting = self.baseline;
        self.studio.reset_edit();
        self.fields.reset_hex();
        self.phase_start = Instant::now();
        self.status.clear();
        cx.notify();
    }

    #[cfg(windows)]
    fn picture(&mut self, index: usize, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        let entry = self.pictures.get_mut(index)?;
        if let Picture::Requested(image) = entry {
            return image.clone();
        }
        *entry = Picture::Requested(None);
        let (name, hash) = if index < 2 {
            crate::artwork::mouse_resource(index == 1)
        } else {
            explorer::resource(index - 2)
        };
        let load = cx
            .background_executor()
            .spawn(async move { crate::artwork::load_image(name, hash).map(Arc::new) });
        cx.spawn(async move |this, cx| {
            let image = load.await;
            let _ = this.update(cx, |this, cx| {
                this.pictures[index] = Picture::Requested(image);
                cx.notify();
            });
        })
        .detach();
        None
    }

    #[cfg(not(windows))]
    #[allow(clippy::unused_self)]
    fn picture(&mut self, _: usize, _: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        None
    }
}

impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.history.observe(self.lighting, self.studio.dragging());
        div()
            .id("desktop")
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::keyboard))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                if let [path] = paths.paths() {
                    this.go(Tab::Plugins, window, cx);
                    this.scan(path.clone(), cx);
                } else {
                    this.status = "Drop one plugin folder at a time.".into();
                    cx.notify();
                }
            }))
            .child(self.shell(window, cx))
    }
}

pub(crate) fn open_window(
    model: ShellModel,
    directory: Option<PathBuf>,
    source: Option<DeviceSource>,
    preview: Option<WheelPreview>,
    profiles: Option<ProfileStore>,
) -> io::Result<()> {
    run_window(
        model,
        directory,
        source,
        preview,
        profiles,
        WindowMode::Normal,
    )
}

#[derive(Clone, Copy)]
pub(crate) enum WindowMode {
    Normal,
    SmokeTest,
    OfflinePreview(Lighting),
}

#[cfg(not(target_os = "macos"))]
fn try_platform() -> io::Result<Rc<dyn Platform>> {
    #[cfg(windows)]
    {
        gpui_platform_windows::WindowsPlatform::new(false)
            .map(|p| Rc::new(p) as Rc<dyn Platform>)
            .map_err(|e| io::Error::other(e.to_string()))
    }
    #[cfg(target_os = "linux")]
    {
        if ["WAYLAND_DISPLAY", "WAYLAND_SOCKET", "DISPLAY"]
            .iter()
            .all(|key| std::env::var_os(key).is_none_or(|v| v.is_empty()))
        {
            return Err(io::Error::other("A Wayland or X11 display is required."));
        }
        Ok(gpui_platform_linux::current_platform(false))
    }
}

fn window_options(cx: &App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(1140.), px(740.)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(840.), px(560.))),
        ..Default::default()
    }
}

pub(crate) fn run_window(
    model: ShellModel,
    directory: Option<PathBuf>,
    source: Option<DeviceSource>,
    preview: Option<WheelPreview>,
    profiles: Option<ProfileStore>,
    mode: WindowMode,
) -> io::Result<()> {
    let failure = Rc::new(RefCell::new(None));
    let startup_error = failure.clone();
    #[cfg(target_os = "macos")]
    let platform: Rc<dyn Platform> = Rc::new(gpui_platform_macos::MacPlatform::new(false));
    #[cfg(not(target_os = "macos"))]
    let platform = try_platform()?;
    Application::with_platform(platform).run(move |cx| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let opened = cx.open_window(window_options(cx), move |window, cx| {
            let simulated = matches!(mode, WindowMode::OfflinePreview(_));
            let initial = match mode {
                WindowMode::OfflinePreview(lighting) => lighting,
                _ => Lighting::default(),
            };
            window.set_window_title(if simulated {
                "OpenRustyGB  •  Offline preview  •  Simulated mouse and temporary profiles"
            } else {
                WINDOW_TITLE
            });
            cx.new(|cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                let tab = if directory.is_some() {
                    Tab::Plugins
                } else {
                    Tab::Devices
                };
                let mut ui = Desktop {
                    mode,
                    model,
                    source,
                    preview,
                    profiles,
                    tab,
                    focus,
                    nav_focus: cx.focus_handle().tab_stop(true),
                    current: None,
                    current_scope: ProfileScope::Lighting,
                    setup: MouseSetup::default(),
                    setup_baseline: MouseSetup::default(),
                    include_mouse: true,
                    gear: gear::Gear::default(),
                    baseline: initial,
                    lighting: initial,
                    history: history::History::new(initial),
                    phase_start: Instant::now(),
                    reduced: false,
                    light: false,
                    inventory: InventoryView::List,
                    hardware_page: 0,
                    input: input_check::InputCheck::new(window, cx),
                    explorer: explorer::Explorer::default(),
                    studio: studio::Studio::default(),
                    chrome: chrome::Chrome::default(),
                    status: String::new(),
                    fields: fields::Fields::new(cx),
                    names: Vec::new(),
                    catalog: catalog::Catalog::default(),
                    work: None,
                    player: None,
                    playback: None,
                    #[cfg(windows)]
                    pictures: Default::default(),
                };
                if let Some(path) = directory {
                    ui.scan(path, cx);
                }
                if matches!(mode, WindowMode::SmokeTest) {
                    cx.spawn_in(window, async |_, cx| {
                        let _ = cx.update(|window, cx| {
                            window.draw(cx).clear(cx);
                            window.remove_window();
                            cx.quit();
                        });
                    })
                    .detach();
                }
                ui
            })
        });
        cx.spawn(async move |cx| {
            if let Err(error) = opened.await {
                startup_error.replace(Some(io::Error::other(error.to_string())));
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
    failure.take().map_or(Ok(()), Err)
}
