//! Offline explorer for three `HyperX` products. It never opens, reads or changes a device.
//!
//! Product pictures come from a local NGENUITY installation and are never bundled.
//! Without them, the layout, effect and light details still work.

mod catalog;

use std::{sync::Arc, time::Duration};

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, ClickEvent, Div, ElementId, FontWeight,
    KeyDownEvent, ObjectFit, RenderImage, Role, SharedString, Stateful, Toggled, Window, canvas,
    div, ease_out_quint, img, linear_color_stop, linear_gradient, prelude::*, px, relative, rgb,
    transparent_black, white,
};

use self::catalog::{
    COLUMNS, EFFECTS, HEADSET, KEY_FIELD, LAYOUTS, MICROPHONE, PICTURES, Picture, ROWS, TOPICS,
    fractions, locate, neighbor,
};
use super::{Desktop, Palette, kit, scene, scene::led};
use kit::{ROUND, heading, note, segment, segments};
use openrustygb_domain::Lighting;

/// The parent stores the mouse pictures before these.
const FIRST_PICTURE: usize = 2;

const STRONG: FontWeight = FontWeight::SEMIBOLD;

/// Widths of the parts of both small choices.
const TOPIC: f32 = 88.;
const MODE: f32 = 122.;

const NO_PICTURE: &str = if cfg!(windows) {
    "Picture not loaded. It needs matching NGENUITY artwork on this PC."
} else {
    "No picture. NGENUITY artwork is available only on Windows."
};

/// Resource name and SHA-256 of a picture, for the parent's loader.
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn resource(index: usize) -> (&'static str, [u8; 32]) {
    let picture = &PICTURES[index];
    (picture.resource, picture.hash)
}

#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Product {
    #[default]
    Keyboard,
    Headset,
    Microphone,
}

/// View state only. Nothing here is saved or sent.
#[derive(Default)]
pub(super) struct Explorer {
    product: Product,
    layout: usize,
    topic: usize,
    on_headset: bool,
    effect: usize,
    light: u8,
}

impl Explorer {
    /// Switches between software and device effects. Software-only choices fall back to Solid.
    fn run_on_headset(&mut self, on_headset: bool) {
        self.on_headset = on_headset;
        if on_headset && self.adjustable().is_none() {
            self.effect = 0;
        }
    }

    /// Indexes of the effects offered in the current mode.
    fn effects(&self) -> impl Iterator<Item = usize> + use<> {
        let on_headset = self.on_headset;
        (0..EFFECTS.len()).filter(move |index| !on_headset || EFFECTS[*index].1.is_some())
    }

    /// Whether color and speed can be changed on the headset. `None` for software-only effects.
    fn adjustable(&self) -> Option<(bool, bool)> {
        EFFECTS[self.effect].1
    }
}

impl Desktop {
    pub(super) fn explorer(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette();
        let product = self.explorer.product;
        let body = match product {
            Product::Keyboard => self.keyboard_view(&p, cx),
            Product::Headset => self.headset_view(&p, cx),
            Product::Microphone => self.microphone_view(&p, cx),
        };
        let mut tiles = div()
            .id("explorer-products")
            .role(Role::RadioGroup)
            .aria_label("Product")
            .flex()
            .gap(px(8.));
        for (index, (option, name, detail)) in [
            (Product::Keyboard, "Alloy Rise 75", "Key layouts"),
            (Product::Headset, "Cloud Flight 2", "Light effects"),
            (Product::Microphone, "QuadCast 2 S", "Light map"),
        ]
        .into_iter()
        .enumerate()
        {
            let active = option == product;
            tiles = tiles.child(
                choice(("explorer-product", index), name, active, &p)
                    .flex_1()
                    .min_w_0()
                    .px(px(14.))
                    .py(px(9.))
                    .child(kit::display(18.).child(name))
                    .child(div().text_size(px(12.5)).line_height(px(18.)).child(detail))
                    .on_click(pick(cx, move |explorer| explorer.product = option)),
            );
        }
        let panel = div().w_full().mt(px(12.)).child(body);
        column()
            .w_full()
            .gap(px(10.))
            .text_size(px(13.5))
            .text_color(rgb(p.text))
            .child(tiles)
            .child(reveal(
                self.reduced,
                ("explorer-panel", product as usize),
                panel,
            ))
            .into_any_element()
    }

    fn keyboard_view(&mut self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (layout, topic) = (self.explorer.layout, self.explorer.topic);
        // Asking for all three keeps the picture steady when the layout changes.
        let mut images = [0, 1, 2].map(|index| self.picture(FIRST_PICTURE + index, cx));
        let image = images[layout].take();
        let picture = &PICTURES[layout];
        let middle = u64::from(self.lighting.period_ms / 2);
        let mut marks = div().absolute().inset_0();
        for mark in TOPICS[topic].marks[layout] {
            marks = marks.child(
                pin(div(), fractions(*mark, picture.crop))
                    .rounded(px(4.))
                    .border_2()
                    .border_color(white())
                    .bg(white().opacity(0.28)),
            );
        }
        let plate = frame(picture, 600., p)
            .when(image.is_some(), |plate| {
                // A decorative backlight, visible through the clear legends and key gaps.
                let light = linear_gradient(
                    90.,
                    linear_color_stop(led(self.lighting.color), 0.),
                    linear_color_stop(led(self.lighting.sample(middle)), 1.),
                );
                plate.child(pin(div(), fractions(KEY_FIELD, picture.crop)).bg(light))
            })
            .child(artwork(picture, image, p))
            .child(reveal(
                self.reduced,
                ("explorer-marks", layout * TOPICS.len() + topic),
                marks,
            ));

        let mut topics = segments(
            "explorer-topics",
            "Compare layouts",
            topic,
            TOPIC,
            *p,
            self.reduced,
        );
        for (index, option) in TOPICS.iter().enumerate() {
            let id = ("explorer-topic", index);
            topics = topics.child(
                segment(id, option.name, index == topic, TOPIC, *p)
                    .child(option.name)
                    .on_click(pick(cx, move |explorer| explorer.topic = index)),
            );
        }
        let title = title(
            "Alloy Rise 75",
            "OpenRustyGB does not support this keyboard yet.",
            p,
        );
        column()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(title.flex_1().min_w(px(220.)))
                    .child(topics),
            )
            .child(self.stage().w_full().child(plate))
            .child(self.layout_cards(p, cx))
    }

    /// Selects the layout and compares the chosen part across all three.
    fn layout_cards(&self, p: &Palette, cx: &Context<Self>) -> Stateful<Div> {
        let topic = &TOPICS[self.explorer.topic];
        let mut cards = div()
            .id("explorer-layouts")
            .role(Role::RadioGroup)
            .aria_label("Keyboard layout")
            .flex()
            .gap(px(8.));
        for (index, (name, keys)) in LAYOUTS.into_iter().enumerate() {
            let active = index == self.explorer.layout;
            let detail = topic.notes[index];
            let keys = format!("{keys} keys and a dial");
            let label = format!("{name}, {keys}. {}: {detail}", topic.name);
            let title = div()
                .flex()
                .flex_wrap()
                .items_baseline()
                .gap_x(px(8.))
                .child(kit::display(16.).child(name))
                .child(div().text_size(px(12.5)).child(keys));
            cards = cards.child(
                choice(("explorer-layout", index), label, active, p)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .p(px(12.))
                    .child(title)
                    .child(div().text_size(px(12.5)).line_height(px(18.)).child(detail))
                    .on_click(pick(cx, move |explorer| explorer.layout = index)),
            );
        }
        cards
    }

    fn headset_view(&mut self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let image = self.picture(FIRST_PICTURE + HEADSET, cx);
        let picture = &PICTURES[HEADSET];
        let on_headset = self.explorer.on_headset;
        let mut modes = segments(
            "explorer-modes",
            "Where effects run",
            usize::from(on_headset),
            MODE,
            *p,
            self.reduced,
        );
        for (index, name) in ["Software effects", "Device effects"]
            .into_iter()
            .enumerate()
        {
            let device = index == 1;
            modes = modes.child(
                segment(
                    ("explorer-mode", index),
                    name,
                    device == on_headset,
                    MODE,
                    *p,
                )
                .child(name)
                .on_click(pick(cx, move |explorer| explorer.run_on_headset(device))),
            );
        }
        let mut effects = div()
            .id("explorer-effects")
            .role(Role::RadioGroup)
            .aria_label("Effect")
            .grid()
            .grid_cols(3)
            .gap(px(6.));
        for index in self.explorer.effects() {
            let name = EFFECTS[index].0;
            let active = index == self.explorer.effect;
            effects = effects.child(
                choice(("explorer-effect", index), name, active, p)
                    .h(px(34.))
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .child(name)
                    .on_click(pick(cx, move |explorer| explorer.effect = index)),
            );
        }
        let mode = if on_headset {
            "Stored on the headset. They run without NGENUITY."
        } else {
            "NGENUITY runs these from the PC."
        };
        let details = column()
            .flex_1()
            .min_w_0()
            .child(div().flex().child(modes))
            .child(note(mode, *p))
            // Three rows in both modes, so the details below stay in place.
            .child(div().min_h(px(114.)).child(effects))
            .child(self.effect_details(p));
        let headset = frame(picture, 340., p).child(artwork(picture, image, p));
        column()
            .child(title(
                "Cloud Flight 2 PC/PS",
                "OpenRustyGB does not support this headset yet. These are NGENUITY's effects.",
                p,
            ))
            .child(
                div()
                    .flex()
                    .gap(px(32.))
                    .child(self.stage().w(relative(0.42)).child(headset))
                    .child(details),
            )
    }

    fn effect_details(&self, p: &Palette) -> AnyElement {
        let explorer = &self.explorer;
        let name = kit::display(22.).child(EFFECTS[explorer.effect].0);
        let mut details = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .pt(px(12.))
            .border_t_1()
            .border_color(rgb(p.line))
            .child(name);
        match explorer.adjustable() {
            Some((color, speed)) if explorer.on_headset => {
                for (setting, adjustable) in [("Color", color), ("Speed", speed)] {
                    let (state, tone) = if adjustable {
                        ("Adjustable", p.text)
                    } else {
                        ("Fixed", p.muted)
                    };
                    details = details.child(
                        div()
                            .id(setting)
                            .role(Role::Label)
                            .aria_label(format!("{setting}: {state}"))
                            .flex()
                            .justify_between()
                            .child(note(setting, *p))
                            .child(div().font_weight(STRONG).text_color(rgb(tone)).child(state)),
                    );
                }
            }
            Some(_) => details = details.child("Also available as a device effect."),
            None => details = details.child("Software only."),
        }
        let key = explorer.effect * 2 + usize::from(explorer.on_headset);
        reveal(self.reduced, ("explorer-details", key), details)
    }

    fn microphone_view(&mut self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let image = self.picture(FIRST_PICTURE + MICROPHONE, cx);
        let picture = &PICTURES[MICROPHONE];
        let microphone = frame(picture, 126., p).child(artwork(picture, image, p));
        let (row, position, led) = locate(self.explorer.light);
        let readout = div()
            .flex()
            .items_baseline()
            .gap(px(12.))
            .child(kit::numbers(28.).child(format!("LED {led}")))
            .child(format!("Row {row}, column {position}"));
        let details = column()
            .flex_1()
            .min_w_0()
            .child(readout)
            .child(self.light_map(p, cx))
            .child(note(
                "Click a light or use the arrow keys. LED numbers start at 0.",
                *p,
            ));
        column()
            .child(title(
                "QuadCast 2 S",
                "The Rust driver has not been tested on a physical microphone.",
                p,
            ))
            .child(
                div()
                    .flex()
                    .gap(px(32.))
                    .child(self.stage().w(relative(0.3)).child(microphone))
                    .child(details),
            )
    }

    /// The place of a product, with the light of the editor behind it as on the first page.
    fn stage(&self) -> Div {
        let lighting: Lighting = self.lighting;
        let band = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                scene::ribbon(window, bounds, lighting, lighting.period_ms, 48, 0.);
            },
        );
        div()
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(relative(0.5))
                    .mt(px(-22.))
                    .h(px(44.))
                    .child(band.size_full()),
            )
    }

    /// One focus stop for the whole map. Arrow keys move the choice while it has focus.
    fn light_map(&self, p: &Palette, cx: &Context<Self>) -> Stateful<Div> {
        let (row, column, led) = locate(self.explorer.light);
        let axis = |number: u8, active: bool| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(if active { p.text } else { p.muted }))
                .when(active, |label| label.font_weight(STRONG))
                .child(number.to_string())
        };
        let mut header = div()
            .flex()
            .gap(px(3.))
            .h(px(18.))
            .child(div().flex_none().w(px(20.)));
        for number in 1..=COLUMNS {
            header = header.child(axis(number, number == column).flex_1().min_w_0());
        }
        let mut map = div()
            .id("explorer-lights")
            .role(Role::Grid)
            .aria_label(format!("Light map, row {row}, column {column}, LED {led}"))
            .tab_index(0)
            .w_full()
            .max_w(px(580.))
            .flex()
            .flex_col()
            .gap(px(3.))
            .p(px(4.))
            .rounded(px(ROUND + 4.))
            .border_1()
            .border_color(transparent_black())
            .focus_visible(|style| style.border_color(rgb(p.text)))
            .text_size(px(12.))
            .font_family(kit::DISPLAY)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                let stroke = &event.keystroke;
                if stroke.modifiers.modified() {
                    return;
                }
                if let Some(light) = neighbor(this.explorer.light, &stroke.key) {
                    this.explorer.light = light;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(header);
        for its_row in 1..=ROWS {
            let label = axis(its_row, its_row == row).flex_none().w(px(20.));
            let mut cells = div().flex().gap(px(3.)).h(px(24.)).child(label);
            for its_column in 1..=COLUMNS {
                let light = (its_row - 1) * COLUMNS + its_column - 1;
                let crossed = its_row == row || its_column == column;
                cells = cells.child(self.light_cell(light, crossed, p, cx));
            }
            map = map.child(cells);
        }
        map
    }

    /// One light. `crossed` ones share the row or column of the selected light.
    fn light_cell(
        &self,
        light: u8,
        crossed: bool,
        p: &Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let (fill, text) = if light == self.explorer.light {
            (rgb(p.accent), p.on_accent)
        } else if crossed {
            (rgb(p.text).opacity(0.24), p.text)
        } else {
            (rgb(p.text).opacity(0.09), p.text)
        };
        div()
            .id(("explorer-light", usize::from(light)))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(3.))
            .border_1()
            .border_color(transparent_black())
            .hover(|style| style.border_color(rgb(p.text)))
            .cursor_pointer()
            .bg(fill)
            .text_color(rgb(text))
            .child(locate(light).2.to_string())
            .on_click(pick(cx, move |explorer| explorer.light = light))
    }
}

/// A click handler that changes the view state and redraws.
fn pick(
    cx: &Context<Desktop>,
    change: impl Fn(&mut Explorer) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |this, _: &ClickEvent, _, cx| {
        change(&mut this.explorer);
        cx.notify();
    })
}

/// Fades an element in when its key changes. Reduced motion shows it at once.
fn reveal(reduced: bool, key: (&'static str, usize), element: Div) -> AnyElement {
    if reduced {
        return element.into_any_element();
    }
    let fade = Animation::new(Duration::from_millis(150)).with_easing(ease_out_quint());
    element
        .with_animation(key, fade, gpui::Styled::opacity)
        .into_any_element()
}

/// One option of a set, focusable by keyboard. The caller adds size, content and action.
fn choice(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    p: &Palette,
) -> Stateful<Div> {
    let (fill, ink) = if active {
        (rgb(p.accent), p.on_accent)
    } else {
        (rgb(p.text).opacity(0.07), p.text)
    };
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(label)
        .aria_toggled(Toggled::from(active))
        .tab_index(0)
        .cursor_pointer()
        .rounded(px(ROUND))
        .border_2()
        .border_color(transparent_black())
        .bg(fill)
        .text_color(rgb(ink))
        .when(!active, |option| {
            option.hover(|style| style.bg(rgb(p.text).opacity(0.14)))
        })
        .focus_visible(|style| style.border_color(rgb(p.text)))
}

fn column() -> Div {
    div().flex().flex_col().gap(px(12.))
}

fn title(name: &'static str, status: &'static str, p: &Palette) -> Div {
    div()
        .child(
            heading(name)
                .id("explorer-heading")
                .role(Role::Heading)
                .aria_label(name),
        )
        .child(note(status, *p))
}

/// A box with the proportions of the cropped picture, up to `width` wide.
fn frame(picture: &Picture, width: f32, p: &Palette) -> Stateful<Div> {
    let [left, top, right, bottom] = picture.crop;
    div()
        .id("explorer-picture")
        .role(Role::Image)
        .aria_label(picture.alt)
        .relative()
        .flex_none()
        .w_full()
        .max_w(px(width))
        .aspect_ratio((right - left) / (bottom - top))
        .overflow_hidden()
        .text_color(rgb(p.muted))
}

/// The cropped picture for a [`frame`], or an outline that says why there is none.
fn artwork(picture: &Picture, image: Option<Arc<RenderImage>>, p: &Palette) -> AnyElement {
    let Some(image) = image else {
        return div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(10.))
            .rounded(px(ROUND))
            .bg(rgb(p.panel))
            .text_size(px(12.5))
            .text_center()
            .child(div().max_w(px(240.)).child(NO_PICTURE))
            .into_any_element();
    };
    let [width, height] = picture.size;
    pin(
        img(image).object_fit(ObjectFit::Fill),
        fractions([0., 0., width, height], picture.crop),
    )
    .into_any_element()
}

/// Positions an element by fractions of its parent: left, top, width and height.
fn pin<E: Styled>(element: E, [left, top, width, height]: [f32; 4]) -> E {
    element
        .absolute()
        .left(relative(left))
        .top(relative(top))
        .w(relative(width))
        .h(relative(height))
}

#[cfg(test)]
mod tests {
    use super::{EFFECTS, Explorer, FIRST_PICTURE, PICTURES, resource};

    fn select(explorer: &mut Explorer, name: &str) {
        explorer.effect = explorer
            .effects()
            .find(|index| EFFECTS[*index].0 == name)
            .unwrap_or_else(|| panic!("{name} is not offered"));
    }

    #[test]
    fn device_effects_leave_out_software_only_ones() {
        let mut explorer = Explorer::default();
        assert_eq!(explorer.effects().count(), EFFECTS.len());
        select(&mut explorer, "Twilight");
        assert_eq!(explorer.adjustable(), None);

        explorer.run_on_headset(true);
        assert_eq!(EFFECTS[explorer.effect].0, "Solid");
        assert_eq!(explorer.adjustable(), Some((true, false)));
        assert_eq!(explorer.effects().count(), 5);
        select(&mut explorer, "Wave");
        assert_eq!(explorer.adjustable(), Some((false, true)));

        explorer.run_on_headset(false);
        assert_eq!(EFFECTS[explorer.effect].0, "Wave");
    }

    #[test]
    fn the_parent_loader_reaches_every_picture() {
        assert_eq!(FIRST_PICTURE + PICTURES.len() - 1, 6);
        assert_eq!(resource(3).0, "/Headsets/CloudFlight2/RGB.png");
        for (index, picture) in PICTURES.iter().enumerate() {
            assert_eq!(resource(index), (picture.resource, picture.hash));
        }
    }
}
