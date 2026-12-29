//! The lighting page. The mouse stands in its own light, with finished looks at its left,
//! the precise controls at its right, and the commands below.

use super::*;

pub(super) mod color;
mod controls;
mod looks;
mod paint;

use chrome::{Glyph, glyph};
use color::{byte, from_spot, to_spot};
use controls::Track;
use kit::{ROUND, spring, toggled};
use paint::Scene;
use scene::{DECK, Plan, led, millis};
use std::mem::discriminant;

/// Fully saturated colors, which LEDs show best, in the order of the hues.
const PRESETS: [(&str, [u8; 3]); 9] = [
    ("Red", [255, 0, 0]),
    ("Orange", [255, 128, 0]),
    ("Yellow", [255, 255, 0]),
    ("Green", [0, 255, 0]),
    ("Cyan", [0, 255, 255]),
    ("Blue", [0, 0, 255]),
    ("Purple", [128, 0, 255]),
    ("Magenta", [255, 0, 255]),
    ("White", [255, 255, 255]),
];
/// Length of a wheel preview. It starts with the cycle.
pub(super) const PREVIEW_MS: u16 = 3000;
/// Space on both ends of a slider, so that its handle stays inside.
const INSET: f32 = 9.;
/// From this width the commands have their long names.
const ROOMY: f32 = 1000.;

/// State of the page that is not part of the lighting.
#[derive(Default)]
pub(super) struct Studio {
    /// The picture shows the white shell.
    white: bool,
    /// Last second color. It is kept while another effect is chosen.
    second: Option<[u8; 3]>,
    /// The color controls edit the second color, if there is one.
    edit_second: bool,
    /// Control that follows the pointer.
    drag: Option<Track>,
    /// Where the band was taken: the pointer, and the position in the cycle.
    grip: (f32, f32),
    /// Position in the cycle, in milliseconds, while the light stands still.
    still: u64,
    /// Hue, tint, and level chosen last, and their color. White and black alone would lose
    /// their hue.
    spot: Option<([u8; 3], [f32; 3])>,
}

impl Studio {
    /// The picture of the whole mouse uses the same shell.
    pub(super) fn white_shell(&self) -> bool {
        self.white
    }

    /// The pointer holds a control, so the edit is not finished.
    pub(super) fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Forget what belongs to the lighting that was edited until now. The shell stays, and so
    /// does the second color that Alternating returns to.
    pub(super) fn reset_edit(&mut self) {
        *self = Self {
            white: self.white,
            second: self.second,
            ..Self::default()
        };
    }
}

/// Place of `part`, from 0 to 1, on a slider of this length.
fn along(length: Pixels, part: f32) -> f32 {
    INSET + (length.as_f32() - 2. * INSET).max(0.) * part
}

// Brightness is applied by the output sampler. Baking it into the picked hue would dim it twice.
fn spectrum_hue(light: Lighting, position: u64) -> [u8; 3] {
    Lighting {
        brightness: 100,
        ..light
    }
    .sample(position)
}

fn tenths(period_ms: u32) -> u8 {
    byte(millis(period_ms) / 100.).clamp(5, 100)
}

/// Part of a cycle that a preview shows, or `None` if it shows all of it.
fn shown_part(lighting: Lighting) -> Option<f32> {
    let shown = f32::from(PREVIEW_MS) / millis(lighting.period_ms).max(1.);
    (lighting.effect != Effect::Solid && shown < 1.).then_some(shown)
}

/// One line about what a preview has time for.
fn coverage(lighting: Lighting) -> String {
    let cycle = millis(lighting.period_ms).max(1.) / 1000.;
    if lighting.effect == Effect::Solid {
        "Preview holds this color for 3 s".into()
    } else if let Some(shown) = shown_part(lighting) {
        format!("Preview shows 3 of {cycle:.1} s ({:.0}%)", shown * 100.)
    } else if lighting.period_ms == u32::from(PREVIEW_MS) {
        "Preview shows one full cycle in 3 s".into()
    } else {
        format!("Preview shows {:.1} cycles in 3 s", 3. / cycle)
    }
}

impl Desktop {
    /// Color that the hex field, the presets, and the color field edit.
    pub(super) fn edited_color(&self) -> [u8; 3] {
        match self.lighting.effect {
            Effect::Alternating(second) if self.studio.edit_second => second,
            _ => self.lighting.color,
        }
    }

    pub(super) fn set_edited_color(&mut self, color: [u8; 3]) {
        match &mut self.lighting.effect {
            Effect::Alternating(second) if self.studio.edit_second => *second = color,
            _ => self.lighting.color = color,
        }
    }

    /// The names are above the band of light, the looks and the controls below it, and the
    /// whole mouse stands between them.
    pub(super) fn studio(
        &mut self,
        plan: Plan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette();
        let listed = self.model.wheel_available && !self.model.inventory_failed;
        let pictures = if listed {
            // Both start to load at once.
            let shells = [self.picture(0, cx), self.picture(1, cx)];
            let [black, white] = shells;
            black.zip(white)
        } else {
            None
        };
        let has_art = pictures.is_some();
        let [top, space] = plan.columns();
        let column = || {
            div()
                .absolute()
                .top(px(top))
                .w(px(plan.side()))
                .h(px(space))
        };
        let looks = column().left(px(plan.margin)).child(self.looks(space, cx));
        let editor = column()
            .right(px(plan.margin))
            .flex()
            .flex_col()
            .gap(px(if space > 380. { 10. } else { 5. }))
            .child(self.effect_menu(plan.side(), cx))
            .children(self.levels(cx))
            .children(self.colors(space > 380., window, cx));
        div()
            .id("studio")
            .absolute()
            .inset_0()
            .text_size(px(13.5))
            .line_height(px(20.))
            .child(self.hero(plan, pictures))
            .children((!has_art).then(|| light_zone(plan, p)))
            .child(self.scrubber(plan, p, cx))
            .child(self.model_name(plan, listed, has_art, cx))
            .child(self.draft(plan, cx))
            .child(looks)
            .child(editor)
            .child(self.deck(plan, cx))
            .into_any_element()
    }

    /// The light changes by itself.
    pub(super) fn light_moves(&self) -> bool {
        !self.reduced
            && self.studio.drag != Some(Track::Band)
            && self.lighting.effect != Effect::Solid
            && self.lighting.brightness > 0
    }

    /// Position in the cycle, in milliseconds. A light that stands still shows its start or
    /// the moment that the band was pulled to.
    pub(super) fn cycle_position(&self) -> u64 {
        let elapsed = if self.reduced || self.studio.drag == Some(Track::Band) {
            self.studio.still
        } else {
            u64::try_from(self.phase_start.elapsed().as_millis()).unwrap_or_default()
        };
        elapsed % u64::from(self.lighting.period_ms.max(1))
    }

    /// Whole milliseconds of a moment inside the cycle. It turns around at both ends.
    fn moment(&self, position: f32) -> u64 {
        let cycle = millis(self.lighting.period_ms).max(1.);
        let seconds = position.rem_euclid(cycle) / 1000.;
        Duration::try_from_secs_f32(seconds)
            .ok()
            .and_then(|time| u64::try_from(time.as_millis()).ok())
            .unwrap_or_default()
    }

    /// Let the light move on from this position in its cycle.
    fn go_on_from(&mut self, position: u64) {
        let now = Instant::now();
        self.phase_start = now
            .checked_sub(Duration::from_millis(position))
            .unwrap_or(now);
    }

    /// Change the length of the cycle, but not the position in it. The light would flicker
    /// otherwise while the slider moves.
    fn set_tenths(&mut self, tenths: u8) {
        let (old, new) = (self.lighting.period_ms.max(1), u32::from(tenths) * 100);
        let position = self.cycle_position() * u64::from(new) / u64::from(old);
        self.lighting.period_ms = new;
        self.studio.still = position;
        self.go_on_from(position);
    }

    fn set_effect(&mut self, effect: Effect, cx: &mut Context<Self>) {
        if let Effect::Alternating(second) = self.lighting.effect {
            self.studio.second = Some(second);
        }
        if discriminant(&effect) != discriminant(&self.lighting.effect) {
            self.lighting.effect = effect;
            self.phase_start = Instant::now();
            self.studio.still = 0;
            self.edit_side(false, cx);
        }
    }

    /// Point the color controls at one of two colors. This drops an unfinished hex code.
    fn edit_side(&mut self, second: bool, cx: &mut Context<Self>) {
        self.studio.edit_second = second;
        self.fields.reset_hex();
        cx.notify();
    }

    fn swap_colors(&mut self, cx: &mut Context<Self>) {
        if let Effect::Alternating(second) = &mut self.lighting.effect {
            std::mem::swap(second, &mut self.lighting.color);
            self.fields.reset_hex();
            cx.notify();
        }
    }

    fn pick(&mut self, color: [u8; 3], cx: &mut Context<Self>) {
        self.set_edited_color(color);
        self.fields.reset_hex();
        cx.notify();
    }

    /// Second color in use, or the one that Alternating starts with.
    fn second_color(&self) -> [u8; 3] {
        const CYAN: [u8; 3] = [0, 255, 255];
        const MAGENTA: [u8; 3] = [255, 0, 255];
        if let Effect::Alternating(second) = self.lighting.effect {
            return second;
        }
        // Without an earlier choice it differs from the first color, so the effect shows.
        self.studio
            .second
            .unwrap_or(if self.lighting.color == CYAN {
                MAGENTA
            } else {
                CYAN
            })
    }

    /// Hue, tint, and level of the edited color. A color typed or loaded has no remembered
    /// ones.
    fn spot(&self) -> [f32; 3] {
        let color = self.edited_color();
        match self.studio.spot {
            Some((known, spot)) if known == color => spot,
            _ => to_spot(color),
        }
    }

    fn set_spot(&mut self, spot: [f32; 3], cx: &mut Context<Self>) {
        let color = from_spot(spot);
        self.studio.spot = Some((color, spot));
        self.pick(color, cx);
    }

    /// The mouse with the light being edited. Nothing here follows the device.
    fn hero(
        &self,
        plan: Plan,
        pictures: Option<(Arc<RenderImage>, Arc<RenderImage>)>,
    ) -> AnyElement {
        /// Distance that the mouse comes up.
        const RISE: f32 = 16.;
        let scene = Scene {
            picture: pictures.is_some(),
            color: self.lighting.sample(self.cycle_position()),
            plan,
            palette: self.palette(),
        };
        let layer = |draw: fn(&mut Window, Bounds<Pixels>, Scene)| {
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| draw(window, bounds, scene),
            )
            .absolute()
            .inset_0()
        };
        let reduced = self.reduced;
        div()
            .absolute()
            .inset_0()
            .child(layer(paint::behind))
            .children(pictures.map(|pictures| self.shells(scene, pictures)))
            .child(layer(paint::wheel_light))
            .with_animation(
                ("arrival", usize::from(scene.picture)),
                Animation::new(Duration::from_millis(400)).with_easing(ease_out_quint()),
                move |mouse, shown| {
                    let rise = if reduced { 0. } else { RISE * (1. - shown) };
                    mouse.top(px(rise)).opacity(shown)
                },
            )
            .into_any_element()
    }

    /// Both shells. The upper one fades, because their outlines are the same.
    fn shells(&self, scene: Scene, (black, white): (Arc<RenderImage>, Arc<RenderImage>)) -> Div {
        let layer = |picture: Arc<RenderImage>| {
            let picture = canvas(
                |_, _, _| (),
                move |bounds, (), window, _| paint::shell(window, bounds, scene, picture),
            );
            div().absolute().inset_0().child(picture.size_full())
        };
        let choice = spring(self.studio.white, self.reduced);
        let below = layer(black).with_spring("black", choice.clone(), |layer, white| {
            // Its dark edge would show around the white shell.
            layer.opacity(if white.0 > 0.995 { 0. } else { 1. })
        });
        let above = layer(white).with_spring("white", choice, |layer, white| {
            layer.opacity(white.0.clamp(0., 1.))
        });
        div().absolute().inset_0().child(below).child(above)
    }

    /// Name of the mouse, whether it can show a preview, and the shell in its picture.
    fn model_name(&self, plan: Plan, listed: bool, pictured: bool, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let state = if self.playback.is_some() {
            "Playing on screen"
        } else if self.preview_time().is_some() {
            "Previewing on the wheel"
        } else if self.busy() {
            "Working…"
        } else if self.model.inventory_failed {
            "Device check failed"
        } else if self.simulated() {
            "Simulated"
        } else if self.can_preview() {
            "Ready to preview"
        } else if listed {
            "Connected"
        } else {
            "No matching wheel"
        };
        let name = if listed {
            "HyperX Pulsefire Haste 2"
        } else {
            "Scroll wheel simulator"
        };
        let shells = pictured.then(|| self.shell_choice(p, cx));
        names(
            plan,
            ("model", 1),
            name,
            format!("Lighting, {name}"),
            state,
            p,
        )
        .left(px(plan.margin))
        .children(shells.map(|shells| shells.absolute().right_0().bottom(px(-2.))))
    }

    /// The lighting being edited, by the name of its profile or look.
    fn draft(&self, plan: Plan, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let changed = self.lighting != self.baseline;
        let (name, state) = match (&self.current, self.look_name()) {
            (current, _) if self.comparing() => (
                current
                    .as_deref()
                    .map_or_else(|| "New lighting".into(), clean_text),
                "Original, before the edit",
            ),
            (_, Some(look)) if changed => (look.into(), "Look on screen"),
            (Some(name), _) if changed => (clean_text(name), "Edited on screen"),
            (Some(name), _) => (clean_text(name), "Saved profile"),
            (None, Some(look)) => (look.into(), "Look on screen"),
            (None, None) => ("New lighting".into(), "Draft on screen"),
        };
        let can_revert = changed && !self.busy() && !self.comparing();
        let revert = can_revert.then(|| {
            kit::button("revert", "Revert", false, true, p)
                .absolute()
                .right_0()
                .bottom_0()
                .h(px(26.))
                .px(px(10.))
                .on_click(cx.listener(|this, _, _, cx| this.revert(cx)))
        });
        let label = format!("Lighting in the editor, {name}");
        names(plan, ("draft", 2), name, label, state, p)
            .right(px(plan.margin))
            .children(revert)
    }

    /// Brightness and cycle. The cycle stays in place but is off while the light is steady.
    fn levels(&self, cx: &Context<Self>) -> [Div; 2] {
        let brightness = self.lighting.brightness;
        let cycle = f32::from(tenths(self.lighting.period_ms));
        [
            self.slider(
                Track::Brightness,
                f32::from(brightness) / 100.,
                [brightness.to_string(), "%".into()],
                cx,
            ),
            self.slider(
                Track::Cycle,
                (cycle - 5.) / 95.,
                [format!("{:.1}", cycle / 10.), "s".into()],
                cx,
            ),
        ]
    }

    /// The history at the left, what happens in the middle, and the results at the right.
    fn deck(&self, plan: Plan, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let roomy = plan.width >= ROOMY;
        let history = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(self.turn_button(false, p, cx))
            .child(self.turn_button(true, p, cx))
            .child(self.compare_choice(p, cx).ml(px(10.)));
        let saves = self.profiles.is_some() && !self.comparing();
        let label = if roomy { "Save profile…" } else { "Save…" };
        let save = kit::press("save", "Save profile", false, saves, p)
            .h(px(40.))
            .child(label)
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
            .gap(px(if roomy { 28. } else { 16. }))
            .bg(rgb(p.panel))
            .child(history)
            .child(self.notes(p).flex_1().min_w_0())
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(px(8.))
                    .child(save)
                    .child(self.preview_command(cx)),
            )
    }

    /// Result of the last operation, or what a preview needs.
    fn hint(&self) -> String {
        if !self.status.is_empty() {
            return self.status.clone();
        }
        if self.comparing() {
            "This is the original. Your edit is kept."
        } else if self.simulated() {
            "Simulated mouse. Nothing is sent to hardware."
        } else if self.preview.is_none() {
            "Preview is not available here."
        } else if self.model.inventory_failed {
            "Preview is off because the device check failed."
        } else if !self.model.wheel_available {
            "Preview needs one listed Haste 2."
        } else if self.fields.unfinished() {
            "Finish the color code, such as #00E5CF."
        } else {
            "Quit NGENUITY first. Nothing is saved to the mouse."
        }
        .into()
    }

    /// What a preview has time for, and the hint.
    fn notes(&self, p: Palette) -> Div {
        let hint = self.hint();
        // A message takes the place of the detail, so a long one stays in view.
        let quiet = self.status.is_empty();
        let detail = quiet.then(|| div().truncate().child(coverage(self.lighting)));
        div()
            .text_size(px(12.5))
            .line_height(px(18.))
            .children(detail)
            .child(
                div()
                    .id("preview-hint")
                    .role(Role::Status)
                    .aria_label(hint.clone())
                    .line_clamp(if quiet { 2 } else { 3 })
                    .when(quiet, |line| line.text_color(rgb(p.muted)))
                    .child(hint),
            )
    }

    /// The preview and a strip of what it sends. Its name and the strip follow a running one.
    fn preview_command(&self, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let ready = self.can_preview();
        let running = self.preview_time();
        let label = if running.is_some() {
            "Previewing…"
        } else if self.simulated() {
            "Play 3 s on screen"
        } else {
            "Preview for 3 s"
        };
        let button = kit::press("preview", label, true, ready, p)
            .w_full()
            .h(px(40.))
            .pr(px(16.))
            .text_size(px(14.5))
            // Full strength tells a running preview from one that is not available.
            .when(running.is_some(), |button| button.opacity(1.))
            .children(running.is_none().then(|| glyph(Glyph::Play, 15.)))
            .child(label)
            .when(ready, |button| {
                button.on_click(cx.listener(|this, _, _, cx| this.start_preview(cx)))
            });
        let lighting = self.preview_lighting();
        let elapsed = running.filter(|_| !self.reduced);
        let strip = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| paint::sent(window, bounds, lighting, elapsed, p),
        );
        // The strip hangs below, so both buttons of the row stay in line.
        let strip = div()
            .absolute()
            .left(px(2.))
            .right(px(2.))
            .top(px(45.))
            .h(px(4.))
            .child(strip.size_full());
        div()
            .relative()
            .flex_none()
            .w(px(204.))
            .child(button)
            .child(strip)
    }
}

/// A name and one line below it, just above the band of light. The caller sets its side.
fn names(
    plan: Plan,
    (id, level): (&'static str, usize),
    name: impl Into<SharedString>,
    label: String,
    state: &'static str,
    p: Palette,
) -> Div {
    let title = kit::display(plan.title())
        .id(id)
        .role(Role::Heading)
        .aria_level(level)
        .aria_label(label)
        .truncate()
        .child(name.into());
    div()
        .absolute()
        .bottom(px(plan.names()))
        .w(px(plan.side()))
        .child(title)
        .child(div().text_color(rgb(p.muted)).child(state))
}

/// Says what the diagram is. No mouse is drawn without its real picture.
fn light_zone(plan: Plan, p: Palette) -> Div {
    const WIDTH: f32 = 180.;
    div()
        .absolute()
        .top(px(paint::below_diagram(plan) + 16.))
        .left(px(plan.wheel[0] - WIDTH / 2.))
        .w(px(WIDTH))
        .flex()
        .flex_col()
        .items_center()
        .text_center()
        .child(kit::display(15.).child("Wheel light"))
        .child(kit::note(
            "The scroll wheel is the only light on this mouse.",
            p,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeping_a_spectrum_hue_preserves_the_wheel_color() {
        for brightness in [0, 1, 42, 75, 100] {
            let light = Lighting {
                effect: Effect::Spectrum,
                brightness,
                ..Lighting::default()
            };
            for position in [0, 411, 999, 1999, 2000] {
                let held = Lighting {
                    effect: Effect::Solid,
                    color: spectrum_hue(light, position),
                    ..light
                };
                assert_eq!(held.sample(0), light.sample(position));
            }
        }
    }

    #[test]
    fn coverage_says_how_much_of_the_cycle_a_preview_shows() {
        let mut lighting = Lighting {
            period_ms: 10_000,
            ..Lighting::default()
        };
        assert_eq!(coverage(lighting), "Preview holds this color for 3 s");
        assert_eq!(shown_part(lighting), None);
        lighting.effect = Effect::Spectrum;
        for (period_ms, text) in [
            (500, "Preview shows 6.0 cycles in 3 s"),
            (2000, "Preview shows 1.5 cycles in 3 s"),
            (3000, "Preview shows one full cycle in 3 s"),
            (6000, "Preview shows 3 of 6.0 s (50%)"),
            (10_000, "Preview shows 3 of 10.0 s (30%)"),
        ] {
            lighting.period_ms = period_ms;
            assert_eq!(coverage(lighting), text);
            assert_eq!(shown_part(lighting).is_some(), period_ms > 3000);
        }
    }

    #[test]
    fn the_cycle_slider_covers_the_valid_periods() {
        assert_eq!(tenths(500), 5);
        assert_eq!(tenths(2049), 20);
        assert_eq!(tenths(10_000), 100);
    }
}
