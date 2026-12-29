//! The pages of the mouse: what it is, how it moves, and what its buttons do.
//!
//! One picture of it stays on all of them and moves to where the page needs it. Everything
//! set here is a draft in this window. A profile can save it. Nothing is read from the mouse
//! or written to it, and no input of other programs is watched.

use super::*;
use kit::{ROUND, note, settle};
use scene::{BAR, DECK, Plan};

mod art;
mod buttons;
mod home;
mod performance;

use art::{PARTS, Stand};

/// Half the width of the mouse with its side buttons, in pixels of the artwork.
const HALF_BODY: f32 = 236.;

/// What the pages remember that is not part of the setup.
pub(super) struct Gear {
    /// The button that the assignments belong to.
    selected: usize,
    /// The test area takes the place of the assignments.
    testing: bool,
    /// Button held in the test area.
    pressed: Option<usize>,
    /// Latest events of the test area, newest first.
    heard: Vec<buttons::Heard>,
    /// The pointer holds the handle of a stage.
    sliding: bool,
}

impl Default for Gear {
    fn default() -> Self {
        Self {
            // The first two are the clicks that nobody wants to lose.
            selected: 3,
            testing: false,
            pressed: None,
            heard: Vec::new(),
            sliding: false,
        }
    }
}

/// What is known about the mouse. Only a device check of this window counts.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Link {
    Simulated,
    Unknown,
    Connected,
    Offline,
}

impl Link {
    fn name(self) -> &'static str {
        match self {
            Self::Simulated => "Simulated",
            Self::Unknown => "Device check failed",
            Self::Connected => "Connected",
            Self::Offline => "Offline editor",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Self::Simulated => "Previewing a sample setup. Hardware access is off.",
            Self::Unknown => "The connection is not known. You can still prepare a setup.",
            Self::Connected => "Found by the last device check. Its own settings are not read.",
            Self::Offline => "No unique Haste 2 lighting endpoint. You can still prepare a setup.",
        }
    }
}

/// Sizes that all of these pages share.
#[derive(Clone, Copy)]
struct Frame {
    plan: Plan,
    stand: Stand,
    /// There is height for more air.
    tall: bool,
}

impl Frame {
    fn new(plan: Plan, tab: Tab) -> Self {
        let scale = plan.scale;
        let x = if tab == Tab::Performance {
            plan.margin + HALF_BODY * scale
        } else {
            plan.width / 2.
        };
        let top = plan.wheel[1] - scene::WHEEL_Y * scale;
        Self {
            plan,
            stand: Stand { x, top, scale },
            tall: plan.height >= 680.,
        }
    }

    /// Upper edge of the page below the bar with the pages.
    fn top(self) -> f32 {
        BAR + if self.tall { 34. } else { 16. }
    }

    /// Lower edge of the page, from the bottom of the window.
    const BOTTOM: f32 = DECK + 12.;

    /// A column beside the mouse. The caller sets its side.
    fn column(self) -> Div {
        div()
            .absolute()
            .top(px(self.top()))
            .bottom(px(Self::BOTTOM))
            .w(px(self.plan.side()))
    }
}

impl Desktop {
    fn link(&self) -> Link {
        if self.simulated() {
            Link::Simulated
        } else if self.model.inventory_failed {
            Link::Unknown
        } else if self.model.wheel_available {
            Link::Connected
        } else {
            Link::Offline
        }
    }

    pub(super) fn gear(
        &mut self,
        plan: Plan,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let frame = Frame::new(plan, self.tab);
        let picture = self.picture(usize::from(self.studio.white_shell()), cx);
        let content = match self.tab {
            Tab::Performance => self.performance(frame, cx),
            Tab::Buttons => self.buttons(frame, cx),
            _ => self.home(frame, cx),
        };
        let reduced = self.reduced;
        let content = div().absolute().inset_0().child(content).with_animation(
            ("gear", self.tab as usize),
            Animation::new(Duration::from_millis(150)).with_easing(ease_out_quint()),
            move |content, shown| content.opacity(if reduced { 1. } else { shown }),
        );
        div()
            .id("gear")
            .absolute()
            .inset_0()
            .text_size(px(13.5))
            .line_height(px(20.))
            .child(self.mouse(frame, picture))
            .child(content)
            .child(self.foot(plan, cx))
            .into_any_element()
    }

    /// The mouse with the light of the draft. It glides to its place on the open page.
    fn mouse(&self, frame: Frame, picture: Option<Arc<RenderImage>>) -> impl IntoElement + use<> {
        const RISE: f32 = 16.;
        let p = self.palette();
        let live = self.tab == Tab::Devices;
        let color = self
            .lighting
            .sample(if live { self.cycle_position() } else { 0 });
        let pictured = picture.is_some();
        // A mouse that is not there is only a pale image of the model.
        let present = matches!(self.link(), Link::Simulated | Link::Connected);
        let strength = if present || !pictured { 1. } else { 0.5 };
        let body = div().absolute().inset_0().with_spring(
            "stand",
            settle(frame.stand.x, self.reduced),
            move |body, x: f32| {
                let stand = Stand { x, ..frame.stand };
                let picture = canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        art::mouse(window, bounds, stand, picture, p);
                        art::wheel(window, bounds, stand, color);
                    },
                );
                body.child(picture.size_full())
            },
        );
        // The clock of the cycle gives the color. This only asks for the frames.
        let clock = (live && self.light_moves()).then(|| {
            div().with_animation(
                "clock",
                Animation::new(Duration::from_secs(1)).repeat(),
                |clock, _| clock,
            )
        });
        let reduced = self.reduced;
        div()
            .absolute()
            .inset_0()
            .child(body)
            .children(clock)
            .with_animation(
                ("arrival", usize::from(pictured)),
                Animation::new(Duration::from_millis(400)).with_easing(ease_out_quint()),
                move |mouse, shown| {
                    let rise = if reduced { 0. } else { RISE * (1. - shown) };
                    mouse.top(px(rise)).opacity(shown * strength)
                },
            )
    }

    /// Where the draft stands, and the way to keep it.
    fn foot(&self, plan: Plan, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let edited = self.setup != self.setup_baseline;
        let saves = self.profiles.is_some();
        let state = if !self.status.is_empty() {
            self.status.clone()
        } else if edited || self.lighting != self.baseline {
            "Unsaved changes".into()
        } else if let Some(name) = &self.current {
            format!("Profile {}", clean_text(name))
        } else {
            "Default setup".into()
        };
        let about = if self.simulated() {
            "Preview only. Profiles last until you close this window."
        } else if saves {
            "Profiles stay on this computer. DPI and button changes are local only."
        } else {
            "Local draft. Profiles are not available here, so it ends with this window."
        };
        // A long message takes the place of the explanation.
        let about = self.status.is_empty().then(|| note(about, p).line_clamp(2));
        let revert = kit::button("revert-setup", "Reset mouse edits", false, edited, p)
            .h(px(40.))
            .when(edited, |button| {
                button.on_click(cx.listener(|this, _, _, cx| {
                    this.setup = this.setup_baseline;
                    cx.notify();
                }))
            });
        let save = kit::button("save-setup", "Save profile…", true, saves, p)
            .h(px(40.))
            .when(saves, |button| {
                button.on_click(cx.listener(|this, _, window, cx| this.save_page(window, cx)))
            });
        div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(DECK))
            .px(px(plan.margin))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(rgb(p.panel))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .mr(px(16.))
                    .child(
                        div()
                            .id("setup-state")
                            .role(Role::Status)
                            .aria_label(state.clone())
                            .line_clamp(if self.status.is_empty() { 1 } else { 3 })
                            .child(state),
                    )
                    .children(about),
            )
            .child(revert)
            .child(save)
    }
}

/// Name of a page with one line about it.
fn title(frame: Frame, name: &'static str, about: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .flex_none()
        .child(
            kit::display(if frame.tall { 28. } else { 22. })
                .id("page-title")
                .role(Role::Heading)
                .aria_level(1)
                .aria_label(name)
                .truncate()
                .child(name),
        )
        .child(note(about, p))
}

/// A drawing over the mouse on one page.
fn overlay(draw: impl FnOnce(&mut Window, Bounds<Pixels>) + 'static) -> impl IntoElement + 'static {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| draw(window, bounds),
    )
    .absolute()
    .inset_0()
}
