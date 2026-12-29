//! Controls of the lighting page. Each works with the pointer and the keyboard.

use super::{
    Desktop, Effect, INSET, PRESETS, Palette, Plan, ROUND, byte, kit, led, millis, paint, scene,
    spring, tenths, toggled, values,
};
use gpui::{
    AnimationExt, AnyElement, Bounds, Context, DispatchPhase, Div, Hitbox, HitboxBehavior,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role,
    Stateful, WeakEntity, Window, canvas, div, prelude::*, px, rgb, transparent_black,
};
use kit::Glide;

/// The effects with the parts of the width that their names need.
const EFFECTS: [(&str, f32); 4] = [
    ("Solid", 50.),
    ("Breathe", 60.),
    ("Alternating", 82.),
    ("Spectrum", 72.),
];
/// Height of the row with the colors in use.
const ROW: f32 = 34.;

/// Something that follows the pointer while it is held.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Track {
    Brightness,
    Cycle,
    /// Tint across, level up.
    Field,
    Hue,
    /// The band of light. Pulling it looks at another moment of the cycle.
    Band,
}

/// Position of the pointer: across and down from 0 to 1, and across in pixels.
type Reach = [f32; 3];

/// Watch the pointer over `bounds`. A drag keeps going outside of it until the release.
fn follow(
    window: &mut Window,
    track: Track,
    bounds: Bounds<Pixels>,
    hitbox: Hitbox,
    view: &WeakEntity<Desktop>,
) {
    let place = move |at: Point<Pixels>| -> Reach {
        let part = |from: Pixels, length: Pixels| {
            let room = (length.as_f32() - 2. * INSET).max(1.);
            ((from.as_f32() - INSET) / room).clamp(0., 1.)
        };
        [
            part(at.x - bounds.left(), bounds.size.width),
            part(at.y - bounds.top(), bounds.size.height),
            at.x.as_f32(),
        ]
    };
    window.on_mouse_event({
        let view = view.clone();
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && event.button == MouseButton::Left
                && hitbox.is_hovered(window)
            {
                let _ = view.update(cx, |this, cx| {
                    let reach = place(event.position);
                    this.grab(track, reach[2]);
                    this.slide(track, reach, cx);
                });
            }
        }
    });
    window.on_mouse_event({
        let view = view.clone();
        move |event: &MouseMoveEvent, phase, _, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            let _ = view.update(cx, |this, cx| {
                if this.studio.drag != Some(track) {
                    return;
                }
                if event.dragging() {
                    this.slide(track, place(event.position), cx);
                } else {
                    // The release happened outside of the window.
                    this.let_go(cx);
                }
            });
        }
    });
    window.on_mouse_event({
        let view = view.clone();
        move |event: &MouseUpEvent, phase, _, cx| {
            if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                return;
            }
            let _ = view.update(cx, |this, cx| {
                if this.studio.drag == Some(track) {
                    this.let_go(cx);
                }
            });
        }
    });
}

impl Desktop {
    fn grab(&mut self, track: Track, at: f32) {
        if track == Track::Band {
            self.studio.still = self.cycle_position();
            self.studio.grip = (at, millis(self.studio.still));
        }
        self.studio.drag = Some(track);
    }

    fn let_go(&mut self, cx: &mut Context<Self>) {
        if self.studio.drag.take() == Some(Track::Band) {
            self.go_on_from(self.studio.still);
        }
        cx.notify();
    }

    fn slide(&mut self, track: Track, [across, down, at]: Reach, cx: &mut Context<Self>) {
        match track {
            Track::Brightness => self.lighting.brightness = byte(across * 100.),
            Track::Cycle => self.set_tenths(byte(5. + across * 95.)),
            Track::Field => {
                let [hue, ..] = self.spot();
                self.set_spot([hue, across, 1. - down], cx);
            }
            Track::Hue => {
                let [_, tint, level] = self.spot();
                self.set_spot([across, tint, level], cx);
            }
            Track::Band => {
                // The band sticks to the pointer, so pulling it right goes back in time.
                let (grip, start) = self.studio.grip;
                self.studio.still = self.moment(start - (at - grip) / scene::SPEED);
            }
        }
        cx.notify();
    }

    fn nudge(&mut self, track: Track, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let [across, up]: [f32; 2] = match event.keystroke.key.as_str() {
            "left" => [-1., 0.],
            "right" => [1., 0.],
            "down" => [0., -1.],
            "up" => [0., 1.],
            "pagedown" => [0., -10.],
            "pageup" => [0., 10.],
            "home" => [-1000., 0.],
            "end" => [1000., 0.],
            _ => return,
        };
        let step = across + up;
        match track {
            Track::Brightness => {
                let value = f32::from(self.lighting.brightness) + step;
                self.lighting.brightness = byte(value.clamp(0., 100.));
            }
            Track::Cycle => {
                let value = f32::from(tenths(self.lighting.period_ms)) + step;
                self.set_tenths(byte(value.clamp(5., 100.)));
            }
            Track::Field => {
                let [hue, tint, level] = self.spot();
                let part = |from: f32, by: f32| (from + by / 100.).clamp(0., 1.);
                self.set_spot([hue, part(tint, across), part(level, up)], cx);
            }
            Track::Hue => {
                let [hue, tint, level] = self.spot();
                self.set_spot([(hue + step / 360.).clamp(0., 1.), tint, level], cx);
            }
            Track::Band => {
                let cycle = millis(self.lighting.period_ms);
                let position = millis(self.cycle_position());
                self.studio.still = if step.abs() > 100. {
                    0
                } else {
                    self.moment(position + step * cycle / 40.)
                };
                self.go_on_from(self.studio.still);
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The band can be pulled through the wheel to look at any moment of the cycle.
    pub(super) fn scrubber(&self, plan: Plan, p: Palette, cx: &Context<Self>) -> Stateful<Div> {
        let enabled = self.lighting.effect != Effect::Solid && self.preview_time().is_none();
        let view = cx.entity().downgrade();
        let position = millis(self.cycle_position()) / 1000.;
        let grip = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                if enabled {
                    follow(window, Track::Band, bounds, hitbox, &view);
                }
            },
        );
        div()
            .id("band")
            .role(Role::Slider)
            .aria_label("Position in the cycle")
            .aria_value(format!("{position:.1} s"))
            .aria_numeric_value(f64::from(position))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(f64::from(millis(self.lighting.period_ms) / 1000.))
            .absolute()
            .left_0()
            .right_0()
            .top(px(plan.wheel[1] - plan.half_band() - 8.))
            .h(px(2. * (plan.half_band() + 8.)))
            .border_2()
            .border_color(transparent_black())
            .when(enabled, |band| {
                band.tab_index(0)
                    .cursor_ew_resize()
                    .focus_visible(move |style| style.border_color(rgb(p.text)))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        this.nudge(Track::Band, event, cx);
                    }))
            })
            .child(grip.size_full())
    }

    /// Name, track, and value of one number in a line. `part` is its place from 0 to 1.
    pub(super) fn slider(
        &self,
        track: Track,
        part: f32,
        [value, unit]: [String; 2],
        cx: &Context<Self>,
    ) -> Div {
        let p = self.palette();
        // Brightness fades in the light itself. The cycle has no color.
        let (id, name, enabled, first, last, run) = if track == Track::Cycle {
            let moves = self.lighting.effect != Effect::Solid;
            let plain = rgb(p.text).opacity(0.62);
            ("cycle-length", "Cycle", moves, 0.5, 10., [plain; 2])
        } else {
            let full = rgb(p.accent);
            let run = [full.opacity(0.2), full];
            ("brightness", "Brightness", true, 0., 100., run)
        };
        let part = part.clamp(0., 1.);
        let held = self.studio.drag == Some(track);
        let view = cx.entity().downgrade();
        // The handle is at the pointer while it is held and glides to any other value.
        let bar = div().size_full().with_spring(
            "handle",
            spring(part, self.reduced || held),
            move |bar, part: f32| {
                let picture = canvas(
                    |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    move |bounds, hitbox, window, _| {
                        paint::track(window, bounds, part.clamp(0., 1.), held, run, p);
                        if enabled {
                            follow(window, track, bounds, hitbox, &view);
                        }
                    },
                );
                bar.child(picture.size_full())
            },
        );
        let control = div()
            .id(id)
            .role(Role::Slider)
            .aria_label(name)
            .aria_value(format!("{value} {unit}"))
            .aria_numeric_value(f64::from(first + part * (last - first)))
            .aria_min_numeric_value(f64::from(first))
            .aria_max_numeric_value(f64::from(last))
            .flex_1()
            .min_w_0()
            .h(px(26.))
            .rounded(px(ROUND))
            .border_1()
            .border_color(transparent_black())
            .when(enabled, |slider| {
                slider
                    .tab_index(0)
                    .cursor_pointer()
                    .focus_visible(move |style| style.border_color(rgb(p.text)))
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                        this.nudge(track, event, cx);
                    }))
            })
            .child(bar);
        let number = div()
            .flex_none()
            .w(px(54.))
            .flex()
            .items_baseline()
            .justify_end()
            .gap(px(3.))
            .child(kit::numbers(17.).child(value))
            .child(kit::display(12.5).text_color(rgb(p.muted)).child(unit));
        div()
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .when(!enabled, |row| row.opacity(0.38))
            .child(
                div()
                    .flex_none()
                    .w(px(76.))
                    .text_color(rgb(p.muted))
                    .child(name),
            )
            .child(control)
            .child(number)
    }

    /// Tint and level of one hue. The hex field, the hues, and the presets show the same color.
    pub(super) fn color_field(&self, p: Palette, cx: &Context<Self>) -> Stateful<Div> {
        let spot = self.spot();
        let [_, tint, level] = spot.map(|part| (part * 100.).round());
        let view = cx.entity().downgrade();
        let picture = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                paint::field(window, bounds, spot, p);
                follow(window, Track::Field, bounds, hitbox, &view);
            },
        );
        div()
            .id("color-field")
            .role(Role::Slider)
            .aria_label("Saturation and level")
            .aria_value(format!("Saturation {tint} %, level {level} %"))
            .flex_1()
            .min_h_0()
            .p(px(1.))
            .rounded(px(ROUND + 2.))
            .border_1()
            .border_color(transparent_black())
            .tab_index(0)
            .cursor_crosshair()
            .focus_visible(move |style| style.border_color(rgb(p.text)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                this.nudge(Track::Field, event, cx);
            }))
            .child(picture.size_full())
    }

    pub(super) fn hue_track(&self, p: Palette, cx: &Context<Self>) -> Stateful<Div> {
        let [hue, ..] = self.spot();
        let degrees = (hue * 360.).round();
        let view = cx.entity().downgrade();
        let picture = canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, _| {
                paint::hues(window, bounds, hue);
                follow(window, Track::Hue, bounds, hitbox, &view);
            },
        );
        div()
            .id("hue")
            .role(Role::Slider)
            .aria_label("Hue")
            .aria_value(format!("{degrees}°"))
            .aria_numeric_value(f64::from(degrees))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(360.)
            .flex_none()
            .h(px(24.))
            .rounded(px(ROUND))
            .border_1()
            .border_color(transparent_black())
            .tab_index(0)
            .cursor_pointer()
            .focus_visible(move |style| style.border_color(rgb(p.text)))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                this.nudge(Track::Hue, event, cx);
            }))
            .child(picture.size_full())
    }

    /// The four effects in one line. The mark slides to the chosen one.
    pub(super) fn effect_menu(&self, width: f32, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let (chosen, effects) = {
            let effects = [
                Effect::Solid,
                Effect::Breathe,
                Effect::Alternating(self.second_color()),
                Effect::Spectrum,
            ];
            let now = std::mem::discriminant(&self.lighting.effect);
            let same = |effect: &Effect| std::mem::discriminant(effect) == now;
            (effects.iter().position(same).unwrap_or_default(), effects)
        };
        let unit = (width - 2. * kit::PAD) / EFFECTS.iter().map(|(_, part)| part).sum::<f32>();
        let mut left = kit::PAD;
        let places: Vec<_> = EFFECTS
            .iter()
            .map(|(_, part)| {
                left += part * unit;
                [left - part * unit, part * unit]
            })
            .collect();
        let parts =
            effects
                .into_iter()
                .zip(EFFECTS)
                .enumerate()
                .map(|(index, (effect, (name, part)))| {
                    kit::segment(name, name, index == chosen, part * unit, p)
                        .on_click(cx.listener(move |this, _, _, cx| this.set_effect(effect, cx)))
                        .child(name)
                });
        let mark = kit::mark(p).top(px(kit::PAD)).h(px(24.)).with_spring(
            "effect-mark",
            spring(Glide { places, chosen }, self.reduced),
            |mark, [left, width]| mark.left(px(left)).w(px(width)),
        );
        kit::rail("effects", "Effect", p)
            .w_full()
            .child(mark)
            .children(parts)
    }

    /// The colors in use, joined by the way the light takes between them, and the code of
    /// the one being edited.
    pub(super) fn color_row(
        &mut self,
        window: &mut Window,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let lighting = self.lighting;
        let first = lighting.color;
        let link = || {
            let picture = canvas(
                |_, _, _| (),
                move |bounds, (), window, _| paint::link(window, bounds, lighting),
            );
            div()
                .flex_1()
                .min_w(px(8.))
                .h(px(4.))
                .child(picture.size_full())
        };
        let colors = div().flex_1().min_w_0().flex().items_center().gap(px(4.));
        let colors = if let Effect::Alternating(other) = lighting.effect {
            let second = self.studio.edit_second;
            colors
                .id("colors")
                .role(Role::RadioGroup)
                .aria_label("Color to edit")
                .child(
                    stop("first", "First", first, !second, p)
                        .on_click(cx.listener(|this, _, _, cx| this.edit_side(false, cx))),
                )
                .child(link())
                .child(swap_button(p, cx))
                .child(link())
                .child(
                    stop("second", "Second", other, second, p)
                        .on_click(cx.listener(|this, _, _, cx| this.edit_side(true, cx))),
                )
                .into_any_element()
        } else {
            let end = if lighting.effect == Effect::Breathe {
                "Off"
            } else {
                "Steady"
            };
            colors
                .child(div().flex_none().p(px(4.)).child(dot(first, p, 24.)))
                .child(link())
                .child(
                    div()
                        .flex_none()
                        .pl(px(4.))
                        .text_color(rgb(p.muted))
                        .child(end),
                )
                .into_any_element()
        };
        div()
            .flex_none()
            .h(px(ROW))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(colors)
            .child(self.hex_input(window, cx))
    }

    /// Color editing for the selected effect.
    pub(super) fn colors(
        &mut self,
        roomy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let p = self.palette();
        if self.lighting.effect == Effect::Spectrum {
            return vec![self.spectrum_sample(p, roomy, cx).into_any_element()];
        }
        let mut parts = vec![
            self.color_row(window, p, cx).into_any_element(),
            self.color_field(p, cx).into_any_element(),
            self.hue_track(p, cx).into_any_element(),
            self.presets(p, cx).into_any_element(),
        ];
        if roomy {
            parts.push(self.readout(p).into_any_element());
        }
        parts
    }

    /// Use the hue displayed on this frame, even if the next frame has a different hue.
    fn spectrum_sample(&self, p: Palette, roomy: bool, cx: &Context<Self>) -> Div {
        let light = self.lighting;
        let position = self.cycle_position();
        let hue = super::spectrum_hue(light, position);
        let sample = div()
            .w_full()
            .h(px(if roomy { 80. } else { 42. }))
            .rounded(px(ROUND))
            .bg(led(light.sample(position)));
        let enabled = !self.busy() && !self.comparing();
        let keep =
            kit::button("keep-hue", "Keep as solid", false, enabled, p).when(enabled, |button| {
                button.on_click(cx.listener(move |ui, _, _, cx| {
                    ui.set_effect(Effect::Solid, cx);
                    ui.pick(hue, cx);
                }))
            });
        div()
            .mt(px(6.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(sample)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(kit::numbers(16.).child(values::hex(hue)))
                    .child(keep),
            )
            .child(kit::note(
                "Keep the current hue at your chosen brightness. Undo to return to Spectrum.",
                p,
            ))
    }

    /// The parts of the edited color as numbers. The arrow keys change them one by one.
    fn readout(&self, p: Palette) -> Div {
        let [hue, tint, level] = self.spot();
        let parts = [
            ("Hue", format!("{:.0}°", hue * 360.)),
            ("Saturation", format!("{:.0} %", tint * 100.)),
            ("Level", format!("{:.0} %", level * 100.)),
        ];
        div()
            .flex_none()
            .flex()
            .justify_between()
            .text_size(px(12.5))
            .line_height(px(18.))
            .text_color(rgb(p.muted))
            .children(parts.map(|(name, value)| {
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(5.))
                    .child(name)
                    .child(kit::numbers(13.).text_color(rgb(p.text)).child(value))
            }))
    }

    /// The pure colors of an LED. A ring marks the one in use.
    pub(super) fn presets(&self, p: Palette, cx: &Context<Self>) -> Div {
        let edited = self.edited_color();
        div()
            .flex_none()
            .flex()
            .justify_between()
            // The dots align with the edges of the field above them.
            .mx(px(-4.))
            .children(PRESETS.map(|(name, color)| {
                let chosen = color == edited;
                ring(name, chosen, p)
                    .role(Role::Button)
                    .aria_label(name)
                    .aria_toggled(toggled(chosen))
                    .size(px(26.))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(color, cx)))
                    .child(dot(color, p, 16.))
            }))
    }

    /// Black or white. It only changes the picture.
    pub(super) fn shell_choice(&self, p: Palette, cx: &Context<Self>) -> Stateful<Div> {
        let white = self.studio.white;
        div()
            .id("shell")
            .role(Role::RadioGroup)
            .aria_label("Shell in the picture")
            .flex_none()
            .flex()
            .mr(px(-4.))
            .children(
                [
                    (false, "Black shell", 0x1c_1c_1f),
                    (true, "White shell", 0xf0_f0_f0),
                ]
                .map(|(side, name, shell)| {
                    let color = div()
                        .size(px(14.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgb(p.muted))
                        .bg(rgb(shell));
                    ring(name, white == side, p)
                        .role(Role::RadioButton)
                        .aria_label(name)
                        .aria_toggled(toggled(white == side))
                        .size(px(24.))
                        .tooltip(kit::tip(name, None, p))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.studio.white = side;
                            cx.notify();
                        }))
                        .child(color)
                }),
            )
    }

    /// The lighting before the edit, or the edit. Choosing one never changes the other.
    pub(super) fn compare_choice(&self, p: Palette, cx: &Context<Self>) -> Stateful<Div> {
        const WIDTH: f32 = 66.;
        let (enabled, original) = (self.can_compare(), self.comparing());
        kit::segments(
            "compare",
            "Compare",
            usize::from(!original),
            WIDTH,
            p,
            self.reduced,
        )
        .when(!enabled, |choice| {
            choice
                .opacity(0.42)
                .aria_description("Available after an edit")
        })
        .tooltip(kit::tip(
            "Compare with the original",
            Some(if cfg!(target_os = "macos") {
                "⌘B"
            } else {
                "Ctrl B"
            }),
            p,
        ))
        .children([(true, "Original"), (false, "Edit")].map(|(side, name)| {
            kit::segment(name, name, original == side, WIDTH, p)
                .tab_stop(enabled)
                .when(!enabled, gpui::Styled::cursor_default)
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.comparing() != side {
                        this.toggle_compare(cx);
                    }
                }))
        }))
    }

    /// Undo, or redo.
    pub(super) fn turn_button(
        &self,
        forward: bool,
        p: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let mac = cfg!(target_os = "macos");
        let (name, key, enabled) = if forward {
            let key = if mac { "⇧⌘Z" } else { "Ctrl Y" };
            ("Redo", key, self.can_redo())
        } else {
            let key = if mac { "⌘Z" } else { "Ctrl Z" };
            ("Undo", key, self.can_undo())
        };
        let sign = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| paint::turn_sign(window, bounds, forward, rgb(p.text)),
        );
        kit::press(name, name, false, enabled, p)
            .w(px(34.))
            .px_0()
            .tooltip(kit::tip(name, Some(key), p))
            .when(enabled, |button| {
                button.on_click(cx.listener(move |this, _, _, cx| {
                    if forward {
                        this.redo(cx);
                    } else {
                        this.undo(cx);
                    }
                }))
            })
            .child(sign.size_full())
    }
}

/// A round choice. The ring around it marks the chosen one.
fn ring(id: &'static str, chosen: bool, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .tab_index(0)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_2()
        .border_color(rgb(p.text).opacity(if chosen { 1. } else { 0. }))
        .cursor_pointer()
        .hover(move |style| style.border_color(rgb(if chosen { p.text } else { p.muted })))
        .active(|style| style.opacity(0.7))
        .focus_visible(move |style| style.border_color(rgb(p.accent)))
}

/// A color as a round surface with a thin edge, so that black and white keep an outline.
fn dot(color: [u8; 3], p: Palette, side: f32) -> Div {
    div()
        .flex_none()
        .size(px(side))
        .rounded_full()
        .border_1()
        .border_color(rgb(p.text).opacity(0.22))
        .bg(led(color))
}

/// One of the two colors of the blend. The color controls edit the chosen one.
fn stop(
    id: &'static str,
    name: &'static str,
    color: [u8; 3],
    chosen: bool,
    p: Palette,
) -> Stateful<Div> {
    ring(id, chosen, p)
        .role(Role::RadioButton)
        .aria_label(format!("{name} color, {}", values::hex(color)))
        .aria_toggled(toggled(chosen))
        .size(px(32.))
        .tooltip(kit::tip(format!("{name} color"), None, p))
        .child(dot(color, p, 24.))
}

fn swap_button(p: Palette, cx: &Context<Desktop>) -> Stateful<Div> {
    let sign = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| paint::swap_sign(window, bounds, rgb(p.text)),
    );
    kit::press("swap", "Swap the two colors", false, true, p)
        .size(px(26.))
        .px_0()
        .tooltip(kit::tip("Swap the two colors", None, p))
        .on_click(cx.listener(|this, _, _, cx| this.swap_colors(cx)))
        .child(sign.size_full())
}
