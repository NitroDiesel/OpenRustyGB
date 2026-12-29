//! Frame of the desktop: colors, the top bar, and the change between pages.

mod glyphs;

use super::*;
pub(super) use glyphs::{Glyph, glyph};
use kit::{DISPLAY, Glide, ROUND, STRONG, settle, spring, tip, toggled};
use scene::{BAR, Plan, Room};

/// From this width the bar has room for its name, the counts, and the refresh command.
const ROOMY: f32 = 1100.;
/// Space between the three groups of pages.
const GROUP: f32 = 12.;
/// The pages with the widths of their tabs in a narrow and in a wide window. The mouse comes
/// first, then what can be set on it, then everything else.
const TABS: [(Tab, &str, [f32; 2]); 8] = [
    (Tab::Devices, "Devices", [66., 74.]),
    (Tab::Lighting, "Lighting", [66., 74.]),
    (Tab::Performance, "Performance", [96., 104.]),
    (Tab::Buttons, "Buttons", [66., 74.]),
    (Tab::Profiles, "Profiles", [65., 73.]),
    (Tab::Inventory, "Inventory", [77., 101.]),
    (Tab::Plugins, "Plugins", [61., 82.]),
    (Tab::Report, "Report", [58., 66.]),
];

/// One page in the bar.
#[derive(Clone, Copy)]
struct Item {
    tab: Tab,
    label: &'static str,
    /// Left edge in the row, and width.
    place: [f32; 2],
    /// Space before it, where a group starts.
    gap: f32,
}

/// Places of the offered pages from left to right.
fn arrange(pages: impl Iterator<Item = (Tab, &'static str, [f32; 2])>, roomy: bool) -> Vec<Item> {
    let mut left = 0.;
    pages
        .map(|(tab, label, widths)| {
            let starts = matches!(tab, Tab::Lighting | Tab::Inventory) && left > 0.;
            let gap = if starts { GROUP } else { 0. };
            let width = widths[usize::from(roomy)];
            let place = [left + gap, width];
            left += gap + width;
            Item {
                tab,
                label,
                place,
                gap,
            }
        })
        .collect()
}

/// These pages share one picture of the mouse, which stays while they change.
fn of_the_mouse(tab: Tab) -> bool {
    matches!(tab, Tab::Devices | Tab::Performance | Tab::Buttons)
}

/// One tab stop follows the selection. Keys wrap within the visible pages.
fn destination(pages: &[Tab], current: Tab, key: &str) -> Option<Tab> {
    let index = pages.iter().position(|tab| *tab == current)?;
    let last = pages.len() - 1;
    let next = match key {
        "left" => index.checked_sub(1).unwrap_or(last),
        "right" => (index + 1) % pages.len(),
        "home" => 0,
        "end" => last,
        _ => return None,
    };
    Some(pages[next])
}

/// Colors of the desktop as `0xRRGGBB`.
///
/// Walls and text are gray. The accent is the light being edited, so the interface never
/// competes with the color that the user looks at.
#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub(super) light: bool,
    /// Top of the room. It falls off to `bg`.
    pub(super) wall: u32,
    pub(super) bg: u32,
    pub(super) panel: u32,
    pub(super) line: u32,
    pub(super) text: u32,
    pub(super) muted: u32,
    pub(super) accent: u32,
    pub(super) on_accent: u32,
}

const DARK: Palette = Palette {
    light: false,
    wall: 0x1d_1d_21,
    bg: 0x11_11_13,
    panel: 0x16_16_19,
    line: 0x36_36_3d,
    text: 0xf6_f5_f3,
    muted: 0xb4_b3_ba,
    accent: 0xff_ff_ff,
    on_accent: 0x11_11_13,
};

const LIGHT: Palette = Palette {
    light: true,
    wall: 0xf4_f4_f6,
    bg: 0xdd_de_e3,
    panel: 0xff_ff_ff,
    line: 0xc6_c7_cf,
    text: 0x16_16_1a,
    muted: 0x4f_4f_59,
    accent: 0x00_00_00,
    on_accent: 0xff_ff_ff,
};

/// What the frame remembers between two draws.
#[derive(Default)]
pub(super) struct Chrome {
    shown: Option<Tab>,
    /// The open page is left of the one before it.
    backward: bool,
}

/// Thin bar that travels along the top of the window while work runs.
fn progress(palette: Palette, reduced: bool) -> Div {
    let light = div().absolute().top_0().h_full().bg(rgb(palette.text));
    let track = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(3.))
        .overflow_hidden();
    if reduced {
        track.child(light.left_0().w_full())
    } else {
        track.child(
            light.w(relative(0.3)).with_animation(
                "progress",
                Animation::new(Duration::from_millis(1100))
                    .repeat()
                    .with_easing(ease_in_out),
                |light, turn| light.left(relative(turn * 1.3 - 0.3)),
            ),
        )
    }
}

impl Desktop {
    pub(super) fn palette(&self) -> Palette {
        let accent = studio::color::accent(self.lighting.color, self.light);
        let [red, green, blue] = accent;
        Palette {
            accent: u32::from_be_bytes([0, red, green, blue]),
            ..if self.light { LIGHT } else { DARK }
        }
    }

    /// The whole window: the room, the open page in it, and the top bar.
    pub(super) fn shell(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if self.chrome.shown != Some(self.tab) {
            self.chrome.backward = self
                .chrome
                .shown
                .is_some_and(|before| before as usize > self.tab as usize);
            self.chrome.shown = Some(self.tab);
        }
        let palette = self.palette();
        let plan = Plan::new(window.viewport_size());
        let content = self.content(plan, window, cx);
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(palette.bg))
            .text_color(rgb(palette.text))
            .text_size(px(14.))
            .child(self.room(plan))
            .child(self.page(plan, content))
            .child(self.top_bar(plan, cx))
            .children(self.busy().then(|| progress(palette, self.reduced)))
            .into_any_element()
    }

    /// The light behind the pages. It opens around the wheel on the lighting page.
    fn room(&self, plan: Plan) -> AnyElement {
        let room = Room {
            plan,
            palette: self.palette(),
            lighting: self.lighting,
            position: self.cycle_position(),
            preview: self.preview_time().filter(|_| !self.reduced),
        };
        let open = if self.tab == Tab::Lighting { 1. } else { 0. };
        let walls = div().absolute().inset_0().with_spring(
            "band",
            settle(open, self.reduced),
            move |walls, open: f32| {
                let picture = canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| scene::room(window, bounds, room, open),
                );
                walls.child(picture.size_full())
            },
        );
        if self.tab == Tab::Lighting && (self.light_moves() || room.preview.is_some()) {
            // The animation only asks for frames. The clock of the cycle gives the position.
            walls
                .with_animation(
                    "cycle",
                    Animation::new(Duration::from_secs(1)).repeat(),
                    |walls, _| walls,
                )
                .into_any_element()
        } else {
            walls.into_any_element()
        }
    }

    fn page(&self, plan: Plan, content: AnyElement) -> impl IntoElement + use<> {
        let reduced = self.reduced;
        // These pages fill the window, have their own entrance, and show messages themselves.
        let mouse = of_the_mouse(self.tab);
        let full = mouse || self.tab == Tab::Lighting;
        let id = if mouse { Tab::Devices } else { self.tab };
        let travel = match (full, self.chrome.backward) {
            (true, _) => 0.,
            (false, true) => -8.,
            (false, false) => 8.,
        };
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .flex()
            .flex_col()
            .when(!full, |page| page.pt(px(BAR)))
            .child(content)
            .children(self.status_line(plan))
            .with_animation(
                ("page", id as usize),
                Animation::new(Duration::from_millis(150)).with_easing(ease_out_quint()),
                move |page, shown| {
                    // The wrapper stays with reduced motion, so the page keeps its focus.
                    let shown = if reduced { 1. } else { shown };
                    let shift = travel * (1. - shown);
                    page.opacity(shown).left(px(shift)).right(px(-shift))
                },
            )
    }

    /// The latest message. The pages that fill the window show it beside their commands.
    fn status_line(&self, plan: Plan) -> Option<Stateful<Div>> {
        if self.status.is_empty() || self.tab == Tab::Lighting || of_the_mouse(self.tab) {
            return None;
        }
        let p = self.palette();
        let text = SharedString::from(self.status.clone());
        Some(
            div()
                .id("notice")
                .role(Role::Status)
                .aria_label(text.clone())
                .flex_none()
                // A long message scrolls and leaves the page its room.
                .max_h(px(86.))
                .overflow_y_scroll()
                .px(px(plan.margin))
                .py(px(12.))
                .border_t_1()
                .border_color(rgb(p.line))
                .bg(rgb(p.panel))
                .text_size(px(13.5))
                .line_height(px(20.))
                .child(text),
        )
    }

    fn top_bar(&self, plan: Plan, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        let roomy = plan.width >= ROOMY;
        // Both ends have the same width, so the pages are above the wheel of the mouse.
        let brand = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(7.))
            .child(glyphs::mark(p, 28.))
            .when(roomy, |brand| {
                brand.child(kit::display(17.).whitespace_nowrap().child("OpenRustyGB"))
            });
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(BAR))
            .px(px(plan.margin))
            .flex()
            .items_center()
            .child(brand)
            .child(self.navigation(roomy, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(if roomy { 4. } else { 2. }))
                    .children(
                        self.source
                            .is_some()
                            .then(|| self.refresh_button(roomy, cx)),
                    )
                    .child(self.motion_switch(cx))
                    .child(self.theme_switch(cx)),
            )
    }

    /// Settings can be edited, because they can be previewed or saved.
    pub(super) fn editable(&self) -> bool {
        self.preview.is_some() || self.profiles.is_some()
    }

    fn available_tabs(&self) -> impl Iterator<Item = (Tab, &'static str, [f32; 2])> + use<> {
        let (profiles, editable) = (self.profiles.is_some(), self.editable());
        TABS.into_iter().filter(move |(tab, ..)| match tab {
            Tab::Lighting | Tab::Performance | Tab::Buttons => editable,
            Tab::Profiles => profiles,
            Tab::Devices | Tab::Inventory | Tab::Plugins | Tab::Report => true,
        })
    }

    fn navigate(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let pages: Vec<_> = self.available_tabs().map(|(tab, ..)| tab).collect();
        if let Some(tab) = destination(&pages, self.tab, &event.keystroke.key) {
            if tab != self.tab {
                self.go(tab, window, cx);
                window.focus(&self.nav_focus, cx);
            }
            cx.stop_propagation();
        }
    }

    fn navigation(&self, roomy: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let items = arrange(self.available_tabs(), roomy);
        let places = items.iter().map(|item| item.place).collect();
        let chosen = items.iter().position(|item| item.tab == self.tab);
        let gaps: Vec<_> = items
            .iter()
            .filter(|item| item.gap > 0.)
            .map(|item| {
                div()
                    .absolute()
                    .left(px(item.place[0] - item.gap / 2.))
                    .top(px(9.))
                    .w(px(1.))
                    .h(px(14.))
                    .bg(rgb(p.text).opacity(0.22))
            })
            .collect();
        let slab = chosen.map(|chosen| {
            div()
                .absolute()
                .top_0()
                .h_full()
                .rounded(px(ROUND))
                .bg(rgb(p.text).opacity(if p.light { 0.09 } else { 0.11 }))
                .with_spring(
                    "tab",
                    spring(Glide { places, chosen }, self.reduced),
                    |slab, [left, width]| slab.left(px(left)).w(px(width)),
                )
        });
        let size = items.len();
        let tabs = items
            .into_iter()
            .enumerate()
            .map(|(index, item)| self.tab(item, [index + 1, size], roomy, cx));
        div()
            .id("navigation")
            .role(Role::TabList)
            .on_key_down(cx.listener(Self::navigate))
            .aria_label("Pages")
            .aria_orientation(Orientation::Horizontal)
            .relative()
            .flex_none()
            .h(px(32.))
            .flex()
            .children(slab)
            .children(gaps)
            .children(tabs)
    }

    fn tab(
        &self,
        item: Item,
        [place, size]: [usize; 2],
        roomy: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let Item { tab, label, .. } = item;
        let p = self.palette();
        let active = self.tab == tab;
        let count = match tab {
            Tab::Inventory if !self.model.inventory_failed => Some(self.model.devices.len()),
            Tab::Plugins => Some(self.model.plugins.len()),
            _ => None,
        };
        let name = count.map_or_else(
            || SharedString::from(label),
            |count| format!("{label}, {count}").into(),
        );
        div()
            .id(label)
            .role(Role::Tab)
            .aria_label(name)
            .aria_selected(active)
            .aria_position_in_set(place)
            .aria_size_of_set(size)
            .when(active, |item| {
                item.track_focus(&self.nav_focus).tab_index(0)
            })
            .relative()
            .flex_none()
            .ml(px(item.gap))
            .w(px(item.place[1]))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .rounded(px(ROUND))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .font_family(DISPLAY)
            .font_weight(STRONG)
            .text_size(px(14.))
            .text_color(rgb(if active { p.text } else { p.muted }))
            .hover(|style| style.text_color(rgb(p.text)))
            .active(|style| style.opacity(0.7))
            .focus_visible(|style| style.border_color(rgb(p.text)))
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.tab != tab {
                    this.go(tab, window, cx);
                }
                window.focus(&this.nav_focus, cx);
            }))
            .child(label)
            .children(count.filter(|_| roomy).map(|count| {
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(count.to_string())
            }))
    }

    fn refresh_button(&self, roomy: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let busy = self.busy();
        self.bar_button(
            "refresh-devices",
            "Refresh devices",
            "Check for devices again",
        )
        .role(Role::Button)
        .aria_keyshortcuts("F5")
        .when(busy, |button| {
            // It stays in the tab order while it waits, so the focus is not lost.
            button
                .opacity(0.45)
                .cursor_default()
                .aria_description("Waits for the running work")
        })
        .on_click(cx.listener(|this, _, _, cx| {
            if !this.busy() {
                this.refresh(cx);
            }
        }))
        .child(glyph(Glyph::Refresh, 17.))
        .when(roomy, |button| button.child("Refresh"))
    }

    fn motion_switch(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let (icon, about) = if self.reduced {
            (Glyph::Still, "Motion is reduced")
        } else {
            (Glyph::Motion, "Reduce motion")
        };
        self.bar_button("reduce-motion", "Reduce motion", about)
            .role(Role::Switch)
            .aria_toggled(toggled(self.reduced))
            .on_click(cx.listener(|this, _, _, cx| {
                this.reduced = !this.reduced;
                if this.reduced {
                    this.pause_effect(cx);
                }
                cx.set_reduce_motion(this.reduced);
                cx.notify();
            }))
            .child(glyph(icon, 18.))
    }

    fn theme_switch(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let (icon, about) = if self.light {
            (Glyph::Moon, "Use the dark theme")
        } else {
            (Glyph::Sun, "Use the light theme")
        };
        self.bar_button("theme", "Light theme", about)
            .role(Role::Switch)
            .aria_toggled(toggled(self.light))
            .on_click(cx.listener(|this, _, _, cx| {
                this.light = !this.light;
                if let Some(player) = &this.player {
                    player.update(cx, |player, cx| {
                        player.palette = this.palette();
                        cx.notify();
                    });
                }
                cx.notify();
            }))
            .child(glyph(icon, 18.))
    }

    /// A quiet control of the top bar with a tip. The caller adds its icon and action.
    fn bar_button(
        &self,
        id: &'static str,
        label: &'static str,
        about: &'static str,
    ) -> Stateful<Div> {
        let p = self.palette();
        div()
            .id(id)
            .aria_label(label)
            .tab_index(0)
            .flex_none()
            .h(px(32.))
            .min_w(px(34.))
            .px(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(7.))
            .rounded(px(ROUND))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .font_family(DISPLAY)
            .text_size(px(13.))
            .whitespace_nowrap()
            .text_color(rgb(p.muted))
            .hover(|style| style.bg(rgb(p.text).opacity(0.1)).text_color(rgb(p.text)))
            .active(|style| style.opacity(0.7))
            .focus_visible(|style| style.border_color(rgb(p.text)))
            .tooltip(tip(about, (id == "refresh-devices").then_some("F5"), p))
    }
}

#[cfg(test)]
mod navigation_tests {
    use super::{TABS, Tab, arrange, destination};

    #[test]
    fn all_pages_fit_beside_the_controls_at_the_least_widths() {
        // Window, its margins, the brand or the commands at the wider end.
        for (roomy, room, end) in [(false, 840. - 48., 106.), (true, 1100. - 64., 163.)] {
            let items = arrange(TABS.into_iter(), roomy);
            let [left, width] = items.last().unwrap().place;
            assert!(left + width + 2. * end <= room, "{roomy}: {}", left + width);
            assert!(items.windows(2).all(|pair| {
                let [left, width] = pair[0].place;
                (left + width + pair[1].gap - pair[1].place[0]).abs() < 1e-3
            }));
        }
    }

    #[test]
    fn arrow_keys_and_endpoints_follow_visible_pages() {
        use Tab::{Devices, Plugins, Report};
        let pages = [Devices, Plugins, Report];
        assert_eq!(destination(&pages, Devices, "left"), Some(Report));
        assert_eq!(destination(&pages, Report, "right"), Some(Devices));
        assert_eq!(destination(&pages, Plugins, "home"), Some(Devices));
        assert_eq!(destination(&pages, Plugins, "end"), Some(Report));
        assert_eq!(destination(&pages, Plugins, "tab"), None);
        assert_eq!(destination(&[], Devices, "left"), None);
    }
}
