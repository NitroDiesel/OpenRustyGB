//! Finished lighting to start from. One click applies a look, and every part of it can then
//! be edited.

use super::{
    Context, Desktop, Div, Effect, Lighting, Palette, ROUND, Role, SharedString, Stateful, canvas,
    div, kit, paint, px, rgb, toggled, transparent_black,
};
use gpui::prelude::*;

pub(super) struct Look {
    pub(super) name: &'static str,
    /// What the eye sees, for the tip and for assistive technology.
    about: &'static str,
    pub(super) light: Lighting,
}

const fn look(
    name: &'static str,
    about: &'static str,
    color: u32,
    effect: Effect,
    brightness: u8,
    period_ms: u32,
) -> Look {
    let [_, red, green, blue] = color.to_be_bytes();
    Look {
        name,
        about,
        light: Lighting {
            color: [red, green, blue],
            effect,
            brightness,
            period_ms,
        },
    }
}

/// Few enough to compare at a glance: four blends, a pulse, two whites, and every hue.
/// Their colors are more saturated than on a screen, because LEDs wash pale colors out.
pub(super) const LOOKS: [Look; 8] = [
    look(
        "Afterglow",
        "Orange into hot pink, slowly",
        0xff_4a_00,
        Effect::Alternating([255, 0, 110]),
        100,
        5000,
    ),
    look(
        "Aurora",
        "Green into violet, slowly",
        0x00_ff_6e,
        Effect::Alternating([98, 0, 255]),
        100,
        7000,
    ),
    look(
        "Deep sea",
        "Blue into turquoise, like slow water",
        0x00_1e_ff,
        Effect::Alternating([0, 235, 190]),
        90,
        8000,
    ),
    look(
        "Voltage",
        "Electric blue into ice, fast",
        0x00_3c_ff,
        Effect::Alternating([150, 235, 255]),
        100,
        1500,
    ),
    look(
        "Magma",
        "A red pulse out of the dark",
        0xff_26_00,
        Effect::Breathe,
        100,
        3200,
    ),
    look(
        "Prism",
        "Every hue in turn",
        0xff_00_00,
        Effect::Spectrum,
        100,
        8000,
    ),
    look(
        "Filament",
        "Steady warm white",
        0xff_a0_46,
        Effect::Solid,
        70,
        4000,
    ),
    look(
        "Moonlight",
        "Steady cool white, dimmed",
        0xb4_d2_ff,
        Effect::Solid,
        55,
        4000,
    ),
];

impl Desktop {
    /// All looks in two columns. Each shows the light itself: one cycle through a small wheel.
    pub(super) fn looks(&self, space: f32, cx: &Context<Self>) -> Div {
        const HEADING: f32 = 34.;
        let p = self.palette();
        let height = ((space - HEADING) / 4.).floor().clamp(60., 88.);
        let (left, right) = LOOKS.split_at(LOOKS.len() / 2);
        let column = |looks: &'static [Look]| {
            div()
                .flex_1()
                .min_w_0()
                .children(looks.iter().map(|look| self.look(look, height, p, cx)))
        };
        div()
            .child(
                kit::heading("Looks")
                    .id("looks-title")
                    .role(Role::Heading)
                    .aria_level(2)
                    .h(px(HEADING)),
            )
            .child(
                div()
                    .id("looks")
                    .role(Role::Group)
                    .aria_label("Looks")
                    // The frames of the looks extend into the margin, so the light aligns.
                    .mx(px(-8.))
                    .flex()
                    .gap(px(4.))
                    .child(column(left))
                    .child(column(right)),
            )
    }

    fn look(
        &self,
        look: &'static Look,
        height: f32,
        p: Palette,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let chosen = self.look_name() == Some(look.name) && self.lighting == look.light;
        let enabled = !self.busy();
        // Only the chosen look moves. The others stand still around their first color.
        let position = if chosen { self.cycle_position() } else { 0 };
        let light = look.light;
        let picture = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| paint::look(window, bounds, light, position),
        );
        let label = SharedString::from(format!("{} look. {}", look.name, look.about));
        div()
            .id(look.name)
            .role(Role::Button)
            .aria_label(label)
            .aria_toggled(toggled(chosen))
            .h(px(height))
            .px(px(7.))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(5.))
            .rounded(px(ROUND))
            .border_1()
            .border_color(transparent_black())
            .when(chosen, |tile| {
                tile.bg(rgb(p.text).opacity(if p.light { 0.09 } else { 0.11 }))
                    .border_color(rgb(p.text).opacity(0.32))
            })
            .when(enabled, |tile| {
                tile.tab_index(0)
                    .cursor_pointer()
                    .when(!chosen, |tile| {
                        tile.hover(move |style| {
                            style.bg(rgb(p.text).opacity(0.06)).text_color(rgb(p.text))
                        })
                    })
                    .active(|style| style.opacity(0.7))
                    .focus_visible(move |style| style.border_color(rgb(p.text)))
                    .tooltip(kit::tip(look.about, None, p))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.apply_look(look.name, look.light, cx);
                    }))
            })
            .when(!enabled, |tile| tile.opacity(0.5))
            .text_color(rgb(if chosen { p.text } else { p.muted }))
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .h(px(30.))
                    .child(picture.size_full()),
            )
            .child(kit::display(13.).flex_none().truncate().child(look.name))
    }
}

#[cfg(test)]
mod tests {
    use super::{LOOKS, Lighting};
    use crate::desktop::studio::tenths;

    #[test]
    fn every_look_is_valid_different_and_exact_on_the_controls() {
        for (index, look) in LOOKS.iter().enumerate() {
            let Lighting { period_ms, .. } = look.light;
            assert!(look.light.is_valid(), "{}", look.name);
            // The controls show tenths of a second, so an edit of the color keeps the cycle.
            assert_eq!(
                u32::from(tenths(period_ms)) * 100,
                period_ms,
                "{}",
                look.name
            );
            for other in &LOOKS[..index] {
                assert_ne!(look.name, other.name);
                assert_ne!(look.light, other.light);
            }
        }
    }
}
