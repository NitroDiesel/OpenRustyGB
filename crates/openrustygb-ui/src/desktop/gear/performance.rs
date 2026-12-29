//! Sensitivity stages on one scale, and how often the mouse reports.

use super::{
    AnimationExt, AnyElement, Bounds, Context, Desktop, Div, FluentBuilder, Frame, HALF_BODY,
    InteractiveElement, IntoElement, KeyDownEvent, MouseSetup, PARTS, Palette, ParentElement,
    Pixels, ROUND, Role, Stand, Stateful, StatefulInteractiveElement, Styled, Window, art, canvas,
    chrome, div, kit, note, overlay, px, rgb, title, transparent_black,
};
use chrome::{Glyph, glyph};
use gpui::{DispatchPhase, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent};
use gpui::{MouseUpEvent, WeakEntity};
use kit::{spring, toggled};

/// Ends of the scale. The setup keeps every stage between them.
const LEAST: f32 = 200.;
const MOST: f32 = 26_000.;
const STEP: u16 = 50;
/// Space at both ends of the scale for half a handle.
const INSET: f32 = 14.;
const HANDLE: f32 = 26.;
/// Marks of the scale. Each is twice the one before it, and so are their distances.
const TICKS: [u16; 8] = [200, 400, 800, 1600, 3200, 6400, 12_800, 26_000];
/// Part of a movement that the picture of the reports shows, in milliseconds.
const SPAN_MS: u16 = 8;

/// Place on the scale from 0 to 1. Equal distances are equal ratios, as the hand feels them.
fn place(dpi: u16) -> f32 {
    ((f32::from(dpi) / LEAST).ln() / (MOST / LEAST).ln()).clamp(0., 1.)
}

/// Keep the active number legible even when several stages share a DPI.
/// The row below the scale always offers a separate target for every stage.
fn numbered(positions: [f32; 5], count: usize, active: usize) -> [bool; 5] {
    let mut visible = [false; 5];
    let slots = 0..count.min(positions.len());
    for index in slots
        .clone()
        .filter(|&i| i == active)
        .chain(slots.filter(|&i| i != active))
    {
        visible[index] = !visible.iter().enumerate().any(|(other, &shown)| {
            shown && (positions[index] - positions[other]).abs() < HANDLE + 2.
        });
    }
    visible
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn dpi_at(part: f32) -> u16 {
    (LEAST * (MOST / LEAST).powf(part.clamp(0., 1.))).round() as u16
}

/// Time between two reports.
fn interval(rate: u16) -> String {
    format!("{} ms", 1000. / f32::from(rate.max(1)))
}

impl Desktop {
    pub(super) fn performance(&self, frame: Frame, cx: &Context<Self>) -> AnyElement {
        let p = self.palette();
        let Frame { plan, stand, .. } = frame;
        let left = stand.x + HALF_BODY * stand.scale + if frame.tall { 48. } else { 32. };
        let width = plan.width - plan.margin - left;
        let editor = div()
            .absolute()
            .top(px(frame.top()))
            .bottom(px(Frame::BOTTOM))
            .left(px(left))
            .w(px(width))
            .flex()
            .flex_col()
            .gap(px(if frame.tall { 26. } else { 10. }))
            .child(title(
                frame,
                "Performance",
                "Up to five sensitivity stages, and how often the mouse reports.",
                p,
            ))
            .child(self.sensitivity(frame, width, cx))
            .child(self.reports(frame, width, cx));
        div()
            .absolute()
            .inset_0()
            .child(overlay(move |window, bounds| {
                art::mark(window, bounds, stand, 5, false, p);
            }))
            .child(self.stage_button(stand, cx))
            .child(editor)
            .into_any_element()
    }

    /// The button behind the wheel. A click on it goes to the next stage.
    fn stage_button(&self, stand: Stand, cx: &Context<Self>) -> Stateful<Div> {
        const SIDE: f32 = 44.;
        let p = self.palette();
        let [x, y] = stand.at(PARTS[5]);
        div()
            .id("next-stage")
            .role(Role::Button)
            .aria_label("Next stage")
            .tab_index(0)
            .absolute()
            .left(px(x - SIDE / 2.))
            .top(px(y - SIDE / 2.))
            .size(px(SIDE))
            .rounded(px(ROUND))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .focus_visible(move |style| style.border_color(rgb(p.text)))
            .tooltip(kit::tip("Next stage", None, p))
            .on_click(cx.listener(|this, _, _, cx| {
                let next = (this.setup.active + 1) % this.setup.count.max(1);
                this.setup.select(next);
                cx.notify();
            }))
    }

    fn sensitivity(&self, frame: Frame, width: f32, cx: &Context<Self>) -> Div {
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(if frame.tall { 16. } else { 6. }))
            .child(self.stage_value(frame, cx))
            .child(self.scale(width, cx))
            .child(self.stages(cx))
    }

    /// The chosen stage as a number, and what it means for the hand.
    fn stage_value(&self, frame: Frame, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let dpi = self.setup.dpi();
        let sweep = 1920. / f32::from(dpi.max(1)) * 2.54;
        let step = |id: &'static str, name: &'static str, icon: Glyph, up: bool| {
            kit::press(id, name, false, true, p)
                .size(px(34.))
                .px_0()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.shift_dpi(if up { 1 } else { -1 }, cx);
                }))
                .child(glyph(icon, 16.))
        };
        div()
            .flex()
            .items_center()
            .gap(px(20.))
            .child(
                div()
                    .flex_none()
                    .w(px(if frame.tall { 218. } else { 186. }))
                    .flex()
                    .items_baseline()
                    .gap(px(6.))
                    .child(kit::numbers(if frame.tall { 54. } else { 44. }).child(dpi.to_string()))
                    .child(kit::display(17.).text_color(rgb(p.muted)).child("DPI")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .child(step("dpi-less", "Lower by 50 DPI", Glyph::Less, false))
                    .child(step("dpi-more", "Raise by 50 DPI", Glyph::More, true)),
            )
            .child(
                note(
                    format!("{sweep:.1} cm to move 1920 pixels at 1:1, without acceleration."),
                    p,
                )
                .flex_1()
                .min_w_0()
                .max_w(px(250.)),
            )
    }

    fn shift_dpi(&mut self, steps: i32, cx: &mut Context<Self>) {
        let dpi = i32::from(self.setup.dpi()) + steps * i32::from(STEP);
        self.setup
            .set_dpi(u16::try_from(dpi.max(0)).unwrap_or(u16::MAX));
        cx.notify();
    }

    fn scale_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let steps = match event.keystroke.key.as_str() {
            "left" | "down" => -1,
            "right" | "up" => 1,
            "pagedown" => -10,
            "pageup" => 10,
            "home" => -1000,
            "end" => 1000,
            _ => return,
        };
        self.shift_dpi(steps, cx);
        cx.stop_propagation();
    }

    /// Take the handle under the pointer. Beside all of them, the chosen one comes to it.
    fn take_stage(&mut self, x: f32, width: f32, cx: &mut Context<Self>) {
        let length = width - 2. * INSET;
        let far = |index: &usize| {
            let at = INSET + length * place(self.setup.stages[*index]);
            // The chosen one is in front of the others.
            (x - at).abs() - if *index == self.setup.active { 1. } else { 0. }
        };
        let nearest = (0..self.setup.count.min(self.setup.stages.len()))
            .min_by(|one, other| far(one).total_cmp(&far(other)))
            .filter(|index| far(index) <= HANDLE / 2.);
        if let Some(index) = nearest {
            self.setup.select(index);
        } else {
            self.setup.set_dpi(dpi_at((x - INSET) / length.max(1.)));
        }
        self.gear.sliding = true;
        cx.notify();
    }

    /// All stages on one scale. Each has a handle with its number.
    fn scale(&self, width: f32, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let setup = self.setup;
        let length = width - 2. * INSET;
        let view = cx.entity().downgrade();
        let done = place(setup.dpi());
        let line = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                art::rail(window, bounds, INSET, &TICKS.map(place), done, p);
                follow(window, bounds, hitbox, &view);
            },
        );
        let positions = setup.stages.map(|dpi| INSET + length * place(dpi));
        let labels_visible = numbered(positions, setup.count, setup.active);
        let slots = 0..setup.count.min(positions.len());
        let order = slots
            .clone()
            .filter(|&i| i != setup.active)
            .chain(slots.filter(|&i| i == setup.active));
        let handles = order.map(|index| {
            let chosen = index == setup.active;
            let left = positions[index] - HANDLE / 2.;
            let held = chosen && self.gear.sliding;
            handle(index, chosen, labels_visible[index], p).with_spring(
                ("stage-handle", index),
                spring(px(left), self.reduced || held),
                gpui::Styled::left,
            )
        });
        let labels = TICKS.map(|tick| {
            div()
                .absolute()
                .top(px(50.))
                .left(px(INSET + length * place(tick) - 30.))
                .w(px(60.))
                .text_center()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(rgb(p.muted))
                .child(tick.to_string())
        });
        div()
            .id("dpi-scale")
            .role(Role::Slider)
            .aria_label(format!("Sensitivity of stage {}", setup.active + 1))
            .aria_value(format!("{} DPI", setup.dpi()))
            .aria_numeric_value(f64::from(setup.dpi()))
            .aria_min_numeric_value(f64::from(LEAST))
            .aria_max_numeric_value(f64::from(MOST))
            .tab_index(0)
            .relative()
            .flex_none()
            .w_full()
            .h(px(68.))
            .rounded(px(ROUND))
            .border_1()
            .border_color(transparent_black())
            .cursor_pointer()
            .focus_visible(move |style| style.border_color(rgb(p.text)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                this.scale_key(event, cx);
            }))
            .child(line.absolute().inset_0())
            .children(labels)
            .children(handles)
    }

    /// The stages by number. Up to five of them can be used.
    fn stages(&self, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let setup = self.setup;
        let slots = setup.stages.into_iter().enumerate().take(setup.count);
        let slots = slots.map(|(index, dpi)| {
            let chosen = index == setup.active;
            div()
                .id(("stage", index))
                .role(Role::RadioButton)
                .aria_label(format!("Stage {}, {dpi} DPI", index + 1))
                .aria_toggled(toggled(chosen))
                .tab_index(0)
                .flex_1()
                .min_w_0()
                .h(px(44.))
                .px(px(7.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(ROUND))
                .border_1()
                .border_color(transparent_black())
                .cursor_pointer()
                .when(chosen, |slot| {
                    slot.bg(rgb(p.text).opacity(if p.light { 0.1 } else { 0.13 }))
                })
                .when(!chosen, |slot| {
                    slot.text_color(rgb(p.muted))
                        .hover(move |style| style.text_color(rgb(p.text)))
                })
                .focus_visible(move |style| style.border_color(rgb(p.text)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.setup.select(index);
                    cx.notify();
                }))
                .child(
                    kit::numbers(12.)
                        .flex_none()
                        .opacity(0.75)
                        .child((index + 1).to_string()),
                )
                .child(kit::numbers(17.).truncate().child(dpi.to_string()))
        });
        let more = setup.count < setup.stages.len();
        let less = setup.count > 1;
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .id("stages")
                    .role(Role::RadioGroup)
                    .aria_label("Stage")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .gap(px(4.))
                    .children(slots),
            )
            .child(
                kit::press("remove-stage", "Remove this stage", false, less, p)
                    .size(px(34.))
                    .px_0()
                    .ml(px(8.))
                    .tooltip(kit::tip("Remove this stage", None, p))
                    .when(less, |button| {
                        button.on_click(cx.listener(|this, _, _, cx| {
                            this.setup.remove_stage();
                            cx.notify();
                        }))
                    })
                    .child(glyph(Glyph::Less, 16.)),
            )
            .child(
                kit::press("add-stage", "Add a stage", false, more, p)
                    .size(px(34.))
                    .px_0()
                    .tooltip(kit::tip("Add a stage", None, p))
                    .when(more, |button| {
                        button.on_click(cx.listener(|this, _, _, cx| {
                            this.setup.add_stage();
                            cx.notify();
                        }))
                    })
                    .child(glyph(Glyph::More, 16.)),
            )
    }

    /// Reports in a second, and the points of a movement that they catch.
    fn reports(&self, frame: Frame, width: f32, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let rate = self.setup.rate;
        let rates = MouseSetup::RATES;
        let chosen = rates.iter().position(|known| *known == rate);
        let part = ((width - 2. * kit::PAD) / kit::step(rates.len())).floor();
        let choice = kit::segments(
            "report-rate",
            "Report rate in hertz",
            chosen.unwrap_or_default(),
            part,
            p,
            self.reduced,
        )
        .children(rates.into_iter().map(|value| {
            let label = rate_label(value);
            kit::segment(label, label, value == rate, part, p)
                .child(value.to_string())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.setup.set_rate(value);
                    cx.notify();
                }))
        }));
        let reports = rate / (1000 / SPAN_MS);
        let picture = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| art::movement(window, bounds, reports, p),
        );
        let about = format!(
            "One every {}. The line is {SPAN_MS} ms of movement. High rates use more processor time.",
            interval(rate)
        );
        div()
            .flex_none()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(6.))
                    .child(kit::display(17.).child("Report rate"))
                    .child(kit::numbers(17.).ml(px(6.)).child(rate.to_string()))
                    .child(kit::display(13.).text_color(rgb(p.muted)).child("Hz")),
            )
            .child(choice.mt(px(6.)).w_full())
            .child(
                div()
                    .mt(px(if frame.tall { 16. } else { 4. }))
                    .h(px(if frame.tall { 64. } else { 32. }))
                    .child(picture.size_full()),
            )
            .child(
                note(about, p)
                    .mt(px(if frame.tall { 10. } else { 2. }))
                    .truncate(),
            )
    }
}

/// Names of the rates for assistive technology.
fn rate_label(rate: u16) -> &'static str {
    match rate {
        125 => "125 hertz",
        250 => "250 hertz",
        500 => "500 hertz",
        1000 => "1000 hertz",
        2000 => "2000 hertz",
        4000 => "4000 hertz",
        8000 => "8000 hertz",
        _ => "Other rate",
    }
}

/// Number of a stage on the scale. A short stem leads to the line.
fn handle(index: usize, chosen: bool, numbered: bool, p: Palette) -> Div {
    let (paint, ink) = if chosen {
        (rgb(p.text), p.bg)
    } else {
        (rgb(if p.light { 0xcb_cc_d3 } else { 0x3a_3a_42 }), p.text)
    };
    let marker = div()
        .absolute()
        .top_0()
        .w(px(HANDLE))
        .flex()
        .flex_col()
        .items_center()
        .h(px(43.))
        .justify_end();
    if !numbered {
        return marker
            .child(div().size(px(6.)).rounded_full().bg(rgb(p.muted)))
            .child(div().w(px(2.)).h(px(8.)).bg(rgb(p.muted)));
    }
    marker
        .child(
            kit::numbers(13.)
                .size(px(HANDLE))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(paint)
                .text_color(rgb(ink))
                .child((index + 1).to_string()),
        )
        .child(div().w(px(2.)).h(px(17.)).bg(paint))
}

/// Watch the pointer over the scale. A drag keeps going outside of it until the release.
fn follow(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    hitbox: gpui::Hitbox,
    view: &WeakEntity<Desktop>,
) {
    let (left, width) = (bounds.left(), bounds.size.width.as_f32());
    window.on_mouse_event({
        let view = view.clone();
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && hitbox.is_hovered(window)
            {
                let x = (event.position.x - left).as_f32();
                let _ = view.update(cx, |this, cx| this.take_stage(x, width, cx));
            }
        }
    });
    window.on_mouse_event({
        let view = view.clone();
        move |event: &MouseMoveEvent, phase, _, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            let x = (event.position.x - left).as_f32();
            let held = event.dragging();
            let _ = view.update(cx, |this, cx| {
                if !this.gear.sliding {
                    return;
                }
                if held {
                    let length = (width - 2. * INSET).max(1.);
                    this.setup.set_dpi(dpi_at((x - INSET) / length));
                } else {
                    // The release happened outside of the window.
                    this.gear.sliding = false;
                }
                cx.notify();
            });
        }
    });
    window.on_mouse_event({
        let view = view.clone();
        move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                let _ = view.update(cx, |this, cx| {
                    if this.gear.sliding {
                        this.gear.sliding = false;
                        cx.notify();
                    }
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_stages_keep_the_active_label_and_do_not_hide_distant_stages() {
        assert_eq!(
            numbered([100.; 5], 5, 3),
            [false, false, false, true, false]
        );
        assert_eq!(
            numbered([90., 120., 128., 100., 200.], 5, 2),
            [true, false, true, false, true]
        );
        assert_eq!(
            numbered([0., 30., 60., 90., 120.], 2, 1),
            [true, true, false, false, false]
        );
    }

    #[test]
    fn the_scale_covers_every_stage_and_returns_the_same_value() {
        assert!(place(200) <= 0. && place(26_000) >= 1.);
        assert_eq!((dpi_at(-1.), dpi_at(2.)), (200, 26_000));
        for dpi in (200..=26_000).step_by(50) {
            let mut setup = MouseSetup::default();
            setup.set_dpi(dpi_at(place(dpi)));
            assert_eq!(setup.dpi(), dpi);
        }
    }

    #[test]
    fn every_rate_has_a_name_and_whole_reports_in_the_picture() {
        for rate in MouseSetup::RATES {
            assert_ne!(rate_label(rate), "Other rate");
            assert_eq!(rate % (1000 / SPAN_MS), 0);
        }
        assert_eq!(interval(1000), "1 ms");
        assert_eq!(interval(8000), "0.125 ms");
    }
}
