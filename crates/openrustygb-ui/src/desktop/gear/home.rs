//! The mouse itself, with a line from each part of it to what can be set there.

use super::*;
use chrome::{Glyph, glyph};

/// One way from the mouse to a page.
struct Door {
    tab: Tab,
    name: &'static str,
    summary: String,
    /// The part of the mouse that it is about.
    part: [f32; 2],
    left: f32,
    /// Middle of the text.
    middle: f32,
    /// A small picture of the setting.
    picture: AnyElement,
}

impl Desktop {
    pub(super) fn home(&self, frame: Frame, cx: &Context<Self>) -> AnyElement {
        let p = self.palette();
        let height = if frame.tall { 78. } else { 66. };
        let doors = if self.editable() {
            self.doors(frame, height)
        } else {
            Vec::new()
        };
        let side = frame.plan.side();
        let lines: Vec<_> = doors
            .iter()
            .map(|door| {
                let near = if door.left < frame.stand.x {
                    door.left + side
                } else {
                    door.left
                };
                [frame.stand.at(door.part), [near, door.middle]]
            })
            .collect();
        div()
            .absolute()
            .inset_0()
            .child(overlay(move |window, bounds| {
                for line in lines {
                    art::leader(window, bounds, line, p);
                }
            }))
            .child(self.identity(frame))
            .children(
                doors
                    .into_iter()
                    .map(|door| self.door(door, [side, height], cx)),
            )
            .child(self.others(frame, cx))
            .children(self.profile(frame, cx))
            .into_any_element()
    }

    /// Lighting and sensitivity are at the right, and the side buttons are at the left, where
    /// they are on the mouse.
    fn doors(&self, frame: Frame, height: f32) -> Vec<Door> {
        let p = self.palette();
        let (lighting, position) = (self.lighting, self.cycle_position());
        let effect = match lighting.effect {
            Effect::Solid => "Solid",
            Effect::Breathe => "Breathe",
            Effect::Alternating(_) => "Alternating",
            Effect::Spectrum => "Spectrum",
        };
        let setup = self.setup;
        let usual = MouseSetup::default().bindings;
        let changed: Vec<_> = setup
            .bindings
            .iter()
            .zip(usual)
            .map(|(now, usual)| *now != usual)
            .collect();
        let count = changed.iter().filter(|changed| **changed).count();
        let light = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| scene::flow(window, bounds, lighting, position, 2.),
        );
        let marks = |marks: Vec<bool>| {
            div()
                .flex()
                .justify_end()
                .gap(px(4.))
                .children(marks.into_iter().map(|on| {
                    div()
                        .size(px(6.))
                        .rounded_full()
                        .bg(rgb(p.text).opacity(if on { 1. } else { 0.25 }))
                }))
                .into_any_element()
        };
        let right = frame.plan.width - frame.plan.margin - frame.plan.side();
        let [_, wheel] = frame.stand.at(PARTS[2]);
        let [_, stages] = frame.stand.at(PARTS[5]);
        let [_, sides] = frame.stand.at([0., 408.]);
        vec![
            Door {
                tab: Tab::Lighting,
                name: "Lighting",
                summary: format!("{effect}, {} %", lighting.brightness),
                part: [28., PARTS[2][1]],
                left: right,
                middle: wheel,
                picture: div().h(px(8.)).child(light.size_full()).into_any_element(),
            },
            Door {
                tab: Tab::Performance,
                name: "Performance",
                summary: format!("{} DPI, {} Hz", setup.dpi(), setup.rate),
                part: [14., PARTS[5][1]],
                left: right,
                middle: stages.max(wheel + height + 10.),
                picture: marks((0..setup.count).map(|i| i == setup.active).collect()),
            },
            Door {
                tab: Tab::Buttons,
                name: "Buttons",
                summary: match count {
                    0 => "Usual assignments".into(),
                    1 => "1 of 6 changed".into(),
                    count => format!("{count} of 6 changed"),
                },
                part: [-222., 408.],
                left: frame.plan.margin,
                middle: sides,
                picture: marks(changed),
            },
        ]
    }

    fn door(&self, door: Door, [width, height]: [f32; 2], cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let tab = door.tab;
        div()
            .id(door.name)
            .role(Role::Button)
            .aria_label(format!("{}. {}", door.name, door.summary))
            .tab_index(0)
            .absolute()
            .left(px(door.left))
            .top(px(door.middle - height / 2.))
            .w(px(width))
            .h(px(height))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(px(ROUND))
            .border_1()
            .border_color(transparent_black())
            .bg(rgb(p.text).opacity(0.05))
            .cursor_pointer()
            .hover(move |style| style.bg(rgb(p.text).opacity(0.11)))
            .active(|style| style.opacity(0.7))
            .focus_visible(move |style| style.border_color(rgb(p.text)))
            .on_click(cx.listener(move |this, _, window, cx| this.go(tab, window, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(kit::display(19.).truncate().child(door.name))
                    .child(note(door.summary, p).truncate()),
            )
            .child(div().flex_none().w(px(54.)).child(door.picture))
            .child(glyph(Glyph::Forward, 16.))
    }

    /// Name of the mouse, and how this window knows about it.
    fn identity(&self, frame: Frame) -> Div {
        let p = self.palette();
        let link = self.link();
        let solid = matches!(link, Link::Simulated | Link::Connected);
        let dot = div()
            .flex_none()
            .size(px(8.))
            .rounded_full()
            .border_1()
            .border_color(rgb(p.text))
            .when(solid, |dot| dot.bg(rgb(p.text)));
        frame
            .column()
            .left(px(frame.plan.margin))
            .child(title(frame, "Pulsefire Haste 2", "HyperX, wired mouse", p))
            .child(
                div()
                    .mt(px(if frame.tall { 12. } else { 5. }))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(dot)
                    .child(kit::display(14.).child(link.name())),
            )
            .child(note(link.about(), p).mt(px(2.)).max_w(px(290.)))
    }

    /// Everything else that was found. It can be listed, but not set up.
    fn others(&self, frame: Frame, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let found = self.model.devices.len();
        let text = match (self.model.inventory_failed, found) {
            _ if self.simulated() => "Discovery is off in this preview.".into(),
            (true, _) => "The last device check failed.".into(),
            (false, 0) => "The list is empty.".into(),
            (false, 1) => "1 product in inventory.".into(),
            (false, found) => format!("{found} products in inventory."),
        };
        let open = |name: &'static str, view: InventoryView| {
            kit::button(name, name, false, true, p).on_click(cx.listener(
                move |this, _, window, cx| {
                    this.inventory = view;
                    this.go(Tab::Inventory, window, cx);
                },
            ))
        };
        corner(frame, "All hardware", text, p)
            .left(px(frame.plan.margin))
            .child(
                div()
                    .mt(px(8.))
                    .flex()
                    .gap(px(8.))
                    .child(open("Inventory", InventoryView::List))
                    .child(open("Input check", InventoryView::Input)),
            )
    }

    fn profile(&self, frame: Frame, cx: &Context<Self>) -> Option<Div> {
        self.profiles?;
        let p = self.palette();
        let (name, about) = match &self.current {
            Some(name) if self.current_scope == super::ProfileScope::MouseAndLighting => {
                (clean_text(name), "Lighting, sensitivity, and buttons.")
            }
            Some(name) => (clean_text(name), "Lighting only"),
            None => ("No profile".into(), "Save this draft to keep all of it."),
        };
        let open = kit::button("open-profiles", "Profiles", false, true, p)
            .on_click(cx.listener(|this, _, window, cx| this.go(Tab::Profiles, window, cx)));
        Some(
            corner(frame, name, about, p)
                .right(px(frame.plan.margin))
                .child(div().mt(px(8.)).flex().child(open)),
        )
    }
}

/// Text at the lower end of a column.
fn corner(
    frame: Frame,
    name: impl Into<SharedString>,
    about: impl Into<SharedString>,
    p: Palette,
) -> Div {
    div()
        .absolute()
        .bottom(px(Frame::BOTTOM))
        .w(px(frame.plan.side()))
        .child(kit::display(16.).truncate().child(name.into()))
        .child(note(about, p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ways_from_the_mouse_do_not_touch_the_text_above_and_below() {
        for (width, height) in [(840., 560.), (840., 740.), (1140., 740.), (1920., 1080.)] {
            let plan = Plan::new(size(px(width), px(height)));
            let frame = Frame::new(plan, Tab::Devices);
            let half = if frame.tall { 39. } else { 33. };
            let [_, wheel] = frame.stand.at(PARTS[2]);
            let [_, stages] = frame.stand.at(PARTS[5]);
            let [_, sides] = frame.stand.at([0., 408.]);
            let corner = height - Frame::BOTTOM - 82.;
            assert!(wheel - half > BAR, "{width} x {height}");
            let lowest = stages.max(wheel + 2. * half + 10.) + half;
            assert!(lowest < corner, "{width} x {height}");
            assert!(sides + half < corner, "{width} x {height}");
            // Name, model, state, and two lines about it.
            assert!(sides - half > frame.top() + 105., "{width} x {height}");
        }
    }
}
