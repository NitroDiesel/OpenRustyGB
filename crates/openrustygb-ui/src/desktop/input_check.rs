//! A focus-scoped input test. No global listeners, raw device handles or typed history.
use super::{Desktop, kit};
use gpui::{
    Context, Div, FocusHandle, KeyDownEvent, KeyUpEvent, MouseButton, ScrollDelta, ScrollEvent,
    Window, div, prelude::*, px, rgb,
};
use std::collections::BTreeSet;

#[derive(Default)]
struct Counts {
    held: BTreeSet<String>,
    presses: usize,
    peak: usize,
    clicks: [usize; 5],
    scroll: [usize; 2],
}

impl Counts {
    fn down(&mut self, key: &str, repeat: bool) {
        if !repeat && self.held.len() < 64 && self.held.insert(key.to_owned()) {
            self.presses = self.presses.saturating_add(1);
            self.peak = self.peak.max(self.held.len());
        }
    }

    fn scroll(&mut self, delta: ScrollDelta) {
        let y = match delta {
            ScrollDelta::Pixels(point) => point.y.as_f32(),
            ScrollDelta::Lines(point) => point.y,
        };
        if y != 0. {
            let count = &mut self.scroll[usize::from(y < 0.)];
            *count = count.saturating_add(1);
        }
    }
}

pub(super) struct InputCheck {
    focus: FocusHandle,
    counts: Counts,
}

impl InputCheck {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Desktop>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);
        cx.on_blur(&focus, window, |ui, _, cx| {
            ui.input.counts.held.clear();
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |ui, window, cx| {
            if !window.is_window_active() && ui.input.focus.is_focused(window) {
                ui.input.counts.held.clear();
                window.focus(&ui.focus, cx);
                cx.notify();
            }
        })
        .detach();
        Self {
            focus,
            counts: Counts::default(),
        }
    }

    pub(super) fn reset(&mut self) {
        self.counts = Counts::default();
    }
}

impl Desktop {
    fn input_pad(&self, window: &Window, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let p = self.palette();
        let counts = &self.input.counts;
        let focused = self.input.focus.is_focused(window);
        let message = if !focused {
            "Click here to begin".to_owned()
        } else if counts.held.is_empty() {
            "Press any keys together".to_owned()
        } else {
            counts
                .held
                .iter()
                .map(|key| key.to_uppercase())
                .collect::<Vec<_>>()
                .join("  +  ")
        };
        let mut pad = div()
            .id("input-check")
            .track_focus(&self.input.focus)
            .w_full()
            .h(px(140.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .bg(rgb(p.panel))
            .rounded(px(kit::ROUND))
            .border_1()
            .border_color(rgb(if focused { p.accent } else { p.line }))
            .cursor_pointer()
            .child(kit::display(28.).max_w_full().truncate().child(message))
            .child(
                kit::note(
                    "Click or scroll inside this area. Esc releases keyboard focus.",
                    p,
                )
                .mt(px(8.)),
            )
            .on_key_down(cx.listener(|ui, event: &KeyDownEvent, _, cx| {
                let key = &event.keystroke.key;
                if matches!(key.as_str(), "escape" | "tab") {
                    ui.input.counts.held.clear();
                    cx.notify();
                    return;
                }
                ui.input.counts.down(key, event.is_held);
                cx.stop_propagation();
                cx.notify();
            }))
            .on_key_up(cx.listener(|ui, event: &KeyUpEvent, _, cx| {
                if ui.input.counts.held.remove(&event.keystroke.key) {
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(|ui, event: &ScrollEvent, window, cx| {
                if ui.input.focus.is_focused(window) {
                    ui.input.counts.scroll(event.delta);
                    cx.stop_propagation();
                    cx.notify();
                }
            }));
        for (i, button) in MouseButton::all().into_iter().enumerate() {
            pad = pad.on_mouse_down(
                button,
                cx.listener(move |ui, _, window, cx| {
                    if ui.input.focus.is_focused(window) {
                        if let Some(count) = ui.input.counts.clicks.get_mut(i) {
                            *count = count.saturating_add(1);
                        }
                    } else {
                        window.focus(&ui.input.focus, cx);
                    }
                    cx.stop_propagation();
                    cx.notify();
                }),
            );
        }
        pad
    }

    pub(super) fn input_check(&self, window: &Window, cx: &Context<Self>) -> Div {
        let pad = self.input_pad(window, cx);
        let p = self.palette();
        let counts = &self.input.counts;
        let metrics = |title: &'static str, value: usize| {
            div()
                .flex_1()
                .min_w_0()
                .child(kit::note(title, p))
                .child(kit::numbers(24.).child(value.to_string()))
        };
        let row = || {
            div()
                .mt(px(18.))
                .flex()
                .items_center()
                .w_full()
                .gap(px(10.))
        };
        div().child(pad)
            .child(row()
                .child(metrics("Key presses", counts.presses))
                .child(metrics("Held now", counts.held.len()))
                .child(metrics("Most held", counts.peak))
                .child(kit::button("clear-input","Reset counts",false,true,p)
                    .on_click(cx.listener(|ui,_,window,cx| {
                        ui.input.reset();
                        window.focus(&ui.input.focus,cx);
                        cx.notify();
                    }))))
            .child(row().border_t_1().border_color(rgb(p.line)).pt(px(14.))
                .children(["Left","Right","Middle","Back","Forward"].into_iter().zip(counts.clicks)
                    .map(|(title,n)|metrics(title,n)))
                .child(metrics("Scroll up", counts.scroll[0]))
                .child(metrics("Scroll down", counts.scroll[1])))
            .child(kit::note("Counts combine devices. Only held keys are shown. Leaving this page clears the test.",p).mt(px(16.)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_keys_do_not_inflate_the_rollover_count() {
        let mut counts = Counts::default();
        counts.down("a", false);
        counts.down("a", true);
        counts.down("a", false);
        counts.down("s", false);
        counts.held.remove("a");
        counts.down("a", false);
        assert_eq!((counts.presses, counts.peak), (3, 2));
        counts.scroll(ScrollDelta::Lines(gpui::point(1., 0.)));
        counts.scroll(ScrollDelta::Pixels(gpui::point(px(0.), px(-2.))));
        counts.scroll(ScrollDelta::Lines(gpui::point(0., 1.)));
        assert_eq!(counts.scroll, [1, 1]);
    }
}
