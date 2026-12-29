//! Type and controls that every page shares.

use super::*;
use gpui::{AnyView, ElementId, FontFeatures};

/// Engineered letters for names, numbers, and commands. All of these come with the system,
/// and GPUI falls back to the interface font where one is missing.
pub(super) const DISPLAY: &str = if cfg!(windows) {
    "Bahnschrift"
} else if cfg!(target_os = "macos") {
    "DIN Alternate"
} else {
    ".SystemUIFont"
};
pub(super) const STRONG: FontWeight = FontWeight::SEMIBOLD;
/// Corners are tight, like the edges of the hardware.
pub(super) const ROUND: f32 = 5.;
/// Space around the mark of a small choice.
pub(super) const PAD: f32 = 2.;

/// Quick, without a visible bounce. It turns around from where it is.
pub(super) fn spring<T: SpringTarget>(target: T, reduced: bool) -> SpringAnimation<T> {
    moving(SpringConfig::new(460., 43., 1.), target, reduced)
}

/// Slower, for things as large as the window.
pub(super) fn settle<T: SpringTarget>(target: T, reduced: bool) -> SpringAnimation<T> {
    moving(SpringConfig::new(240., 31., 1.), target, reduced)
}

fn moving<T: SpringTarget>(config: SpringConfig, target: T, reduced: bool) -> SpringAnimation<T> {
    SpringAnimation::new(config)
        .to(target)
        .with_epsilon(0.004)
        .playback(if reduced {
            SpringPlayback::Completed
        } else {
            SpringPlayback::Running
        })
}

/// Travels along a row of places that differ in width. Each is a left edge and a width.
pub(super) struct Glide {
    pub(super) places: Vec<[f32; 2]>,
    pub(super) chosen: usize,
}

impl SpringTarget for Glide {
    type Output = [f32; 2];

    fn target(&self) -> f32 {
        step(self.chosen)
    }

    fn resolve(&self, value: f32) -> [f32; 2] {
        // Each place weighs as much as the value is close to it, so this lies between two.
        let end = step(self.places.len().saturating_sub(1));
        let value = value.clamp(0., end);
        let mut found = [0.; 2];
        for (index, place) in self.places.iter().enumerate() {
            let weight = (1. - (value - step(index)).abs()).max(0.);
            found[0] += place[0] * weight;
            found[1] += place[1] * weight;
        }
        found
    }
}

pub(super) fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

/// Place in a short list as a number for drawing.
pub(super) fn step(index: usize) -> f32 {
    f32::from(u16::try_from(index).unwrap_or(u16::MAX))
}

/// Text in the display letters.
pub(super) fn display(size: f32) -> Div {
    div()
        .font_family(DISPLAY)
        .font_weight(STRONG)
        .text_size(px(size))
        .line_height(px((size * 1.2).round()))
}

/// Figures of one width, so that a changing value does not move.
pub(super) fn numbers(size: f32) -> Div {
    display(size).font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
}

pub(super) fn note(text: impl Into<SharedString>, p: Palette) -> Div {
    div()
        .text_size(px(12.5))
        .line_height(px(18.))
        .text_color(rgb(p.muted))
        .child(text.into())
}

/// A button without its content. A strong one is solid. It stays neutral, because the only
/// color in the window is the light.
pub(super) fn press(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    strong: bool,
    enabled: bool,
    p: Palette,
) -> Stateful<Div> {
    let (paint, ink) = if strong {
        (rgb(p.text), p.bg)
    } else {
        (rgb(p.text).opacity(0.09), p.text)
    };
    let button = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex_none()
        .h(px(34.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(9.))
        .rounded(px(ROUND))
        .border_2()
        .border_color(transparent_black())
        .bg(paint)
        .text_color(rgb(ink))
        .font_family(DISPLAY)
        .font_weight(STRONG)
        .text_size(px(13.5))
        .line_height(px(18.))
        .whitespace_nowrap();
    if enabled {
        button
            .tab_index(0)
            .cursor_pointer()
            .hover(move |style| {
                if strong {
                    style.opacity(0.88)
                } else {
                    style.bg(rgb(p.text).opacity(0.18))
                }
            })
            .active(|style| style.opacity(0.7))
            // The border of a solid button would not show in its own color.
            .focus_visible(move |style| {
                style.border_color(rgb(if strong { p.accent } else { p.text }))
            })
    } else {
        button
            .opacity(0.42)
            .cursor_default()
            .aria_description("Not available now")
    }
}

pub(super) fn button(
    id: impl Into<ElementId>,
    label: &'static str,
    strong: bool,
    enabled: bool,
    p: Palette,
) -> Stateful<Div> {
    press(id, label, strong, enabled, p).child(label)
}

/// Track of a small choice with a mark that slides to the chosen part.
pub(super) fn segments(
    id: &'static str,
    label: &'static str,
    chosen: usize,
    width: f32,
    p: Palette,
    reduced: bool,
) -> Stateful<Div> {
    let mark = mark(p).top(px(PAD)).w(px(width)).h(px(24.)).with_spring(
        "segment-mark",
        spring(px(PAD + width * step(chosen)), reduced),
        gpui::Styled::left,
    );
    rail(id, label, p).child(mark)
}

/// The mark behind the chosen part of a small choice.
pub(super) fn mark(p: Palette) -> Div {
    div()
        .absolute()
        .rounded(px(ROUND - PAD))
        .bg(rgb(p.text).opacity(if p.light { 0.13 } else { 0.18 }))
}

/// Track of a small choice.
pub(super) fn rail(id: &'static str, label: &'static str, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::RadioGroup)
        .aria_label(label)
        .relative()
        .flex_none()
        .h(px(24. + 2. * PAD))
        .p(px(PAD))
        .flex()
        .rounded(px(ROUND))
        .bg(rgb(p.text).opacity(0.07))
}

/// One part of [`segments`].
pub(super) fn segment(
    id: impl Into<ElementId>,
    label: &'static str,
    active: bool,
    width: f32,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::RadioButton)
        .aria_label(label)
        .aria_toggled(toggled(active))
        .tab_index(0)
        .relative()
        .flex_none()
        .w(px(width))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .rounded(px(ROUND - PAD))
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .font_family(DISPLAY)
        .text_size(px(12.5))
        .line_height(px(17.))
        .whitespace_nowrap()
        .text_color(rgb(if active { p.text } else { p.muted }))
        .hover(move |style| style.text_color(rgb(p.text)))
        .focus_visible(move |style| style.border_color(rgb(p.text)))
}

/// Large name of a page with one line about it. The caller adds its commands at the right.
pub(super) fn masthead(title: &'static str, about: &'static str, p: Palette) -> Div {
    div()
        .flex_none()
        .w_full()
        .flex()
        .items_end()
        .gap(px(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    display(34.)
                        .id("page-title")
                        .role(Role::Heading)
                        .aria_level(1)
                        .aria_label(title)
                        .truncate()
                        .child(title),
                )
                .child(note(about, p).mt(px(2.))),
        )
}

/// Name of a part of a page.
pub(super) fn heading(text: impl Into<SharedString>) -> Div {
    display(19.).child(text.into())
}

/// Short text beside a control that only has an icon.
struct Tip {
    text: SharedString,
    /// Key that does the same.
    key: Option<&'static str>,
    palette: Palette,
}

/// Builds the [`Tip`] of a control, with the key that does the same.
pub(super) fn tip(
    text: impl Into<SharedString>,
    key: Option<&'static str>,
    palette: Palette,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| {
        let text = text.clone();
        cx.new(|_| Tip { text, key, palette }).into()
    }
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        div()
            .mt(px(6.))
            .px(px(10.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(ROUND))
            .bg(rgb(p.text))
            .text_color(rgb(p.bg))
            .text_size(px(12.5))
            .line_height(px(17.))
            .child(self.text.clone())
            .children(self.key.map(|key| {
                div()
                    .px(px(5.))
                    .rounded(px(3.))
                    .bg(rgb(p.bg).opacity(0.16))
                    .font_family(DISPLAY)
                    .child(key)
            }))
            .with_animation(
                "tip",
                Animation::new(Duration::from_millis(150)).with_easing(ease_out_quint()),
                gpui::Styled::opacity,
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Glide, SpringTarget};

    #[test]
    fn a_mark_travels_between_places_of_different_width() {
        let near = |[left, width]: [f32; 2], place: [f32; 2]| {
            (left - place[0]).abs() < 1e-3 && (width - place[1]).abs() < 1e-3
        };
        let glide = Glide {
            places: vec![[2., 50.], [52., 60.], [112., 80.]],
            chosen: 2,
        };
        assert!(near(glide.resolve(glide.target()), [112., 80.]));
        assert!(near(glide.resolve(0.), [2., 50.]));
        assert!(near(glide.resolve(0.5), [27., 55.]));
        assert!(near(glide.resolve(9.), [112., 80.]), "it stays on the row");
    }
}
