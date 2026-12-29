//! What each button does, and an area to try them.

use super::{
    AnyElement, Binding, Context, Desktop, Div, FluentBuilder, Frame, InteractiveElement,
    IntoElement, MouseSetup, ParentElement, ROUND, Role, SharedString, Stand, Stateful,
    StatefulInteractiveElement, Styled, art, div, kit, note, overlay, px, relative, rgb, title,
    transparent_black,
};
use gpui::{MouseButton, MouseDownEvent, NavigationDirection, ScrollEvent};
use kit::toggled;

/// Events that the test area keeps.
const KEPT: usize = 5;

/// One event of the test area.
pub(super) struct Heard {
    source: &'static str,
    result: SharedString,
}

/// The assignments by what they are for.
const GROUPS: [(&str, &[Binding]); 4] = [
    (
        "Mouse",
        &[
            Binding::Secondary,
            Binding::Middle,
            Binding::Back,
            Binding::Forward,
        ],
    ),
    (
        "Sensitivity",
        &[
            Binding::DpiDown,
            Binding::DpiUp,
            Binding::CycleDpi,
            Binding::Disabled,
        ],
    ),
    (
        "Editing",
        &[Binding::Copy, Binding::Paste, Binding::Undo, Binding::Redo],
    ),
    ("Media", &[Binding::PlayPause, Binding::Mute]),
];

/// Area of a button in the picture that takes a click: left, top, width, and height.
const AREAS: [[f32; 4]; 6] = [
    [-196., 6., 160., 390.],
    [36., 6., 160., 390.],
    [-32., 92., 64., 146.],
    [-262., 280., 60., 118.],
    [-262., 404., 60., 146.],
    [-32., 284., 64., 76.],
];

fn place_of(button: MouseButton) -> usize {
    match button {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
        MouseButton::Navigate(NavigationDirection::Forward) => 3,
        MouseButton::Navigate(NavigationDirection::Back) => 4,
    }
}

impl Desktop {
    pub(super) fn buttons(&self, frame: Frame, cx: &Context<Self>) -> AnyElement {
        let p = self.palette();
        let stand = frame.stand;
        let testing = self.gear.testing;
        let pressed = self.gear.pressed;
        let shown = if testing {
            pressed
        } else {
            Some(self.gear.selected)
        };
        let gap = if frame.tall { 18. } else { 8. };
        let list = frame
            .column()
            .left(px(frame.plan.margin))
            .flex()
            .flex_col()
            .gap(px(gap))
            .child(title(
                frame,
                "Buttons",
                "Choose one here or on the mouse.",
                p,
            ))
            .child(self.button_list(frame, cx));
        let panel = frame
            .column()
            .right(px(frame.plan.margin))
            .flex()
            .flex_col()
            .gap(px(gap))
            .child(self.modes(cx));
        let panel = if testing {
            panel.child(self.test_area(frame, cx))
        } else {
            panel.child(self.assignments(frame, cx))
        };
        div()
            .absolute()
            .inset_0()
            .child(overlay(move |window, bounds| {
                if let Some(part) = shown {
                    art::mark(window, bounds, stand, part, pressed.is_some(), p);
                }
            }))
            .children((!testing).then(|| self.areas(stand, cx)))
            .child(list)
            .child(panel)
            .into_any_element()
    }

    /// The buttons of the picture. The list offers the same to the keyboard.
    fn areas(&self, stand: Stand, cx: &Context<Self>) -> Div {
        let p = self.palette();
        div()
            .absolute()
            .inset_0()
            .children(AREAS.into_iter().enumerate().map(|(index, area)| {
                let [x, y, width, height] = area;
                let [left, top] = stand.at([x, y]);
                div()
                    .id(("area", index))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(width * stand.scale))
                    .h(px(height * stand.scale))
                    .cursor_pointer()
                    .tooltip(kit::tip(MouseSetup::BUTTONS[index], None, p))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.gear.selected = index;
                        cx.notify();
                    }))
            }))
    }

    /// All buttons with their assignments. In a test, a row stands in for its button.
    fn button_list(&self, frame: Frame, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let testing = self.gear.testing;
        let usual = MouseSetup::default().bindings;
        let rows = MouseSetup::BUTTONS.into_iter().enumerate();
        div()
            .id("buttons")
            .role(if testing {
                Role::Group
            } else {
                Role::RadioGroup
            })
            .aria_label("Buttons of the mouse")
            .flex_none()
            .mx(px(-10.))
            .children(rows.map(|(index, name)| {
                let action = self.setup.bindings[index];
                let chosen = !testing && index == self.gear.selected;
                let changed = action != usual[index];
                div()
                    .id(("button", index))
                    .role(if testing {
                        Role::Button
                    } else {
                        Role::RadioButton
                    })
                    .aria_label(format!("{name}, does {}", action.label()))
                    .when(!testing, |row| row.aria_toggled(toggled(chosen)))
                    .tab_index(0)
                    .h(px(if frame.tall { 50. } else { 43. }))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .rounded(px(ROUND))
                    .border_1()
                    .border_color(transparent_black())
                    .cursor_pointer()
                    .when(chosen, |row| {
                        row.bg(rgb(p.text).opacity(if p.light { 0.1 } else { 0.13 }))
                    })
                    .when(!chosen, |row| {
                        row.hover(move |style| style.bg(rgb(p.text).opacity(0.06)))
                    })
                    .active(|style| style.opacity(0.7))
                    .focus_visible(move |style| style.border_color(rgb(p.text)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.gear.testing {
                            this.hear(index, cx);
                        } else {
                            this.gear.selected = index;
                            cx.notify();
                        }
                    }))
                    .child(kit::display(16.).flex_none().child(name))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .when(!changed, |label| label.text_color(rgb(p.muted)))
                            .child(action.label()),
                    )
            }))
    }

    fn modes(&self, cx: &Context<Self>) -> Div {
        const WIDTH: f32 = 74.;
        let p = self.palette();
        let testing = self.gear.testing;
        let choice = kit::segments(
            "button-mode",
            "Mode",
            usize::from(testing),
            WIDTH,
            p,
            self.reduced,
        )
        .children([(false, "Assign"), (true, "Test")].map(|(mode, name)| {
            kit::segment(name, name, mode == testing, WIDTH, p)
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.gear.testing = mode;
                    this.gear.pressed = None;
                    cx.notify();
                }))
        }));
        div().flex_none().flex().child(choice)
    }

    /// What the chosen button can do.
    fn assignments(&self, frame: Frame, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let index = self.gear.selected;
        let usual = MouseSetup::default().bindings[index];
        let page = div()
            .id("assignments")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(if frame.tall { 14. } else { 5. }))
            .child(
                div()
                    .flex_none()
                    .child(kit::display(19.).child(MouseSetup::BUTTONS[index]))
                    .when(frame.tall || index == 0, |head| {
                        head.child(note(
                            if index == 0 {
                                "It always stays the left click, so you can still use the \
                                 computer."
                                    .to_owned()
                            } else {
                                format!("Usually {}", usual.label())
                            },
                            p,
                        ))
                    }),
            );
        if index == 0 {
            return page;
        }
        page.children(GROUPS.map(|(name, actions)| {
            div()
                .id(name)
                .role(Role::RadioGroup)
                .aria_label(name)
                .flex_none()
                .child(note(name, p))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .children(actions.iter().map(|action| self.action(frame, *action, cx))),
                )
        }))
    }

    fn action(&self, frame: Frame, action: Binding, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let index = self.gear.selected;
        let chosen = self.setup.bindings[index] == action;
        let label = action.label();
        div()
            .id(label)
            .role(Role::RadioButton)
            .aria_label(label)
            .aria_toggled(toggled(chosen))
            .tab_index(0)
            .w(relative(0.5))
            .h(px(if frame.tall { 32. } else { 26. }))
            .px(px(9.))
            .flex()
            .items_center()
            .rounded(px(ROUND))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .font_family(kit::DISPLAY)
            .text_size(px(14.))
            .when(chosen, |action| {
                action.bg(rgb(p.text)).text_color(rgb(p.bg))
            })
            .when(!chosen, |action| {
                action.hover(move |style| style.bg(rgb(p.text).opacity(0.09)))
            })
            .active(|style| style.opacity(0.7))
            .focus_visible(move |style| {
                style.border_color(rgb(if chosen { p.accent } else { p.text }))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.setup.bind(index, action);
                cx.notify();
            }))
            .child(label)
    }

    /// Note a press, and do what the draft can do by itself: change the stage.
    fn hear(&mut self, index: usize, cx: &mut Context<Self>) {
        let action = self.setup.trigger(index);
        let result = match action {
            Binding::CycleDpi | Binding::DpiUp | Binding::DpiDown => {
                format!("{}, now {} DPI", action.label(), self.setup.dpi()).into()
            }
            action => action.label().into(),
        };
        self.note_event(MouseSetup::BUTTONS[index], result, cx);
    }

    fn note_event(&mut self, source: &'static str, result: SharedString, cx: &mut Context<Self>) {
        self.gear.heard.insert(0, Heard { source, result });
        self.gear.heard.truncate(KEPT);
        cx.notify();
    }

    fn release(&mut self, cx: &mut Context<Self>) {
        if self.gear.pressed.take().is_some() {
            cx.notify();
        }
    }

    /// Shows the buttons that this window receives. It sees nothing outside of this area.
    fn test_area(&self, frame: Frame, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let held = self.gear.pressed.is_some();
        let latest = self.gear.heard.first();
        let (source, result) = latest.map_or_else(
            || ("Press a button here".into(), "Or turn the wheel.".into()),
            |heard| (SharedString::from(heard.source), heard.result.clone()),
        );
        let older = self.gear.heard.iter().skip(1).map(|heard| {
            div()
                .flex()
                .justify_between()
                .gap(px(10.))
                .text_color(rgb(p.muted))
                .child(div().flex_none().child(heard.source))
                .child(div().min_w_0().truncate().child(heard.result.clone()))
        });
        // A button can also be released outside of the area.
        let area = MouseButton::all()
            .into_iter()
            .fold(div(), |area, button| {
                area.on_mouse_up_out(button, cx.listener(|this, _, _, cx| this.release(cx)))
            })
            .capture_any_mouse_up(cx.listener(|this, _, _, cx| this.release(cx)))
            .id("test-area")
            .role(Role::Status)
            .aria_label(format!("Test area. {source}. {result}"))
            .flex_1()
            .min_h_0()
            .p(px(14.))
            .flex()
            .flex_col()
            .justify_between()
            .overflow_hidden()
            .rounded(px(ROUND))
            .border_1()
            .border_color(rgb(p.text).opacity(if held { 0.9 } else { 0.3 }))
            .bg(rgb(p.text).opacity(if held { 0.12 } else { 0.05 }))
            .on_any_mouse_down(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                let index = place_of(event.button);
                this.gear.pressed = Some(index);
                this.hear(index, cx);
                cx.stop_propagation();
            }))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                let turn = event.delta.pixel_delta(px(20.)).y;
                if turn != px(0.) {
                    let source = if turn > px(0.) {
                        "Wheel up"
                    } else {
                        "Wheel down"
                    };
                    this.note_event(source, "Scroll".into(), cx);
                }
                cx.stop_propagation();
            }))
            .child(div().child(kit::display(22.).child(source)).child(result))
            .child(div().children(older));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(if frame.tall { 12. } else { 8. }))
            .child(area)
            .child(
                note(
                    "Shows the draft. No action runs, except that the stage changes. The DPI \
                     button is not visible to programs, so press it in the list.",
                    p,
                )
                .flex_none(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::super::PARTS;
    use super::*;

    #[test]
    fn every_assignment_is_offered_once() {
        let offered: Vec<_> = GROUPS.iter().flat_map(|(_, actions)| *actions).collect();
        assert_eq!(offered.len(), Binding::CHOICES.len());
        for action in &Binding::CHOICES {
            assert_eq!(offered.iter().filter(|other| **other == action).count(), 1);
        }
    }

    #[test]
    fn the_test_area_names_the_button_that_was_pressed() {
        let buttons = MouseButton::all();
        let names = buttons
            .into_iter()
            .map(|button| MouseSetup::BUTTONS[place_of(button)]);
        for name in names {
            assert_ne!(name, "DPI button", "programs cannot see it");
        }
        assert_eq!(place_of(MouseButton::Left), 0);
        assert_eq!(
            place_of(MouseButton::Navigate(NavigationDirection::Back)),
            4
        );
    }

    #[test]
    fn each_part_of_the_picture_lies_in_its_own_area() {
        let inside = |[x, y]: [f32; 2], [left, top, width, height]: [f32; 4]| {
            (left..=left + width).contains(&x) && (top..=top + height).contains(&y)
        };
        for (index, part) in PARTS.into_iter().enumerate() {
            for (other, area) in AREAS.into_iter().enumerate() {
                assert_eq!(inside(part, area), index == other, "{index} in {other}");
            }
        }
    }
}
