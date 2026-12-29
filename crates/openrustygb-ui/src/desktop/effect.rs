//! Explicit plugin previews. Only a completed strip of RGB pixels reaches GPUI.
use super::{Context, Desktop, Duration, Instant, Palette, Window, div, kit, px, rgb};
use crate::ScannedEffect;
use gpui::{Task, prelude::*};
use openrustygb_domain::Rgb8;
use openrustygb_plugins::{FrameInput, Limits};

const LEDS: usize = 32;
const FRAMES: usize = 75;
const STEP: Duration = Duration::from_millis(40);
const BUDGET: Duration = Duration::from_secs(5);

pub(super) struct Clip {
    name: String,
    color: [u8; 3],
    frames: Vec<[Rgb8; LEDS]>,
}

/// Runs on the existing single worker. Replaying never reopens the module.
pub(super) fn render(source: &ScannedEffect, color: [u8; 3]) -> Result<Clip, String> {
    let deadline = Instant::now() + BUDGET;
    let module = source.open().map_err(|e| e.to_string())?;
    let mut effect = module
        .instantiate(LEDS, Limits::default())
        .map_err(|e| e.to_string())?;
    let mut frames = Vec::with_capacity(FRAMES);
    let [r, g, b] = color;
    let mut time = Duration::ZERO;
    for _ in 0..FRAMES {
        if Instant::now() >= deadline {
            return Err("Effect exceeded its five-second render budget.".into());
        }
        let row = effect
            .render(FrameInput {
                time,
                color: Rgb8::new(r, g, b),
            })
            .map_err(|e| e.to_string())?;
        frames.push(
            row.try_into()
                .map_err(|_| "Unexpected effect frame size.")?,
        );
        time += STEP;
    }
    Ok(Clip {
        name: module.name().into(),
        color,
        frames,
    })
}

impl Desktop {
    pub(super) fn pause_effect(&self, cx: &mut Context<Self>) {
        if let Some(player) = &self.player {
            player.update(cx, |player, cx| {
                if player.playback.take().is_some() {
                    cx.notify();
                }
            });
        }
    }
}

/// Keep playback invalidations local to the strip, even for a large plugin folder.
pub(super) struct Player {
    pub(super) palette: Palette,
    clip: Clip,
    frame: usize,
    playback: Option<Task<()>>,
}

fn frame_at(start: usize, elapsed: Duration) -> usize {
    let steps = usize::try_from(elapsed.as_millis() / STEP.as_millis()).unwrap_or(usize::MAX);
    start.saturating_add(steps).min(FRAMES - 1)
}

impl Player {
    pub(super) fn new(clip: Clip, palette: Palette) -> Self {
        Self {
            palette,
            clip,
            frame: 0,
            playback: None,
        }
    }

    fn seek(&mut self, frame: usize, cx: &mut Context<Self>) {
        self.playback = None;
        self.frame = frame.min(FRAMES - 1);
        cx.notify();
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.playback.take().is_some() {
            cx.notify();
            return;
        }
        if self.frame == FRAMES - 1 {
            self.frame = 0;
        }
        let start = self.frame;
        let clock = Instant::now();
        self.playback = Some(cx.spawn(async move |this, cx| {
            let mut next = STEP;
            loop {
                cx.background_executor()
                    .timer(next.saturating_sub(clock.elapsed()))
                    .await;
                let elapsed = clock.elapsed();
                let frame = frame_at(start, elapsed);
                let done = elapsed >= STEP * u32::try_from(FRAMES - start).unwrap_or_default();
                if this
                    .update(cx, |player, cx| {
                        player.frame = frame;
                        if done {
                            player.playback = None;
                        }
                        cx.notify();
                    })
                    .is_err()
                    || done
                {
                    break;
                }
                // Skip frames missed during a slow draw, without accumulating drift.
                next = STEP * u32::try_from(frame - start + 1).unwrap_or_default();
            }
        }));
        cx.notify();
    }
}

impl Render for Player {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.palette;
        let index = self.frame;
        let playing = self.playback.is_some();
        let action = if playing {
            "Pause"
        } else if index == FRAMES - 1 {
            "Replay"
        } else {
            "Play"
        };
        let [r, g, b] = self.clip.color;
        let strip = div()
            .flex()
            .w_full()
            .gap(px(3.))
            .h(px(56.))
            .p(px(8.))
            .rounded(px(6.))
            .bg(rgb(0x0a_0a_0c))
            .children(self.clip.frames[index].iter().map(|led| {
                div()
                    .flex_1()
                    .h_full()
                    .rounded(px(3.))
                    .bg(rgb(u32::from_be_bytes([0, led.r, led.g, led.b])))
            }));
        let title = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                kit::display(18.)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(self.clip.name.clone()),
            )
            .child(kit::note(
                format!("32 LEDs    ·    25 fps    ·    Base #{r:02X}{g:02X}{b:02X}"),
                p,
            ));
        let controls = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                kit::button("play-effect", action, true, true, p)
                    .w(px(80.))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle(cx))),
            )
            .child(
                kit::button("prev-frame", "Previous", false, index > 0, p).on_click(
                    cx.listener(|this, _, _, cx| this.seek(this.frame.saturating_sub(1), cx)),
                ),
            )
            .child(
                kit::button("next-frame", "Next", false, index + 1 < FRAMES, p)
                    .on_click(cx.listener(|this, _, _, cx| this.seek(this.frame + 1, cx))),
            )
            .child(
                kit::numbers(14.)
                    .ml(px(6.))
                    .child(format!("Frame {} / {FRAMES}", index + 1)),
            )
            .child(div().flex_1())
            .child(kit::note("On screen only. No device output.", p));
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .mt(px(18.))
            .child(title)
            .child(strip)
            .child(controls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_uses_elapsed_time_and_stops_at_the_last_sample() {
        assert_eq!(frame_at(0, Duration::from_millis(39)), 0);
        assert_eq!(frame_at(0, STEP), 1);
        assert_eq!(frame_at(17, STEP * 9), 26);
        assert_eq!(frame_at(70, STEP * 5), 74);
        assert_eq!(frame_at(0, Duration::MAX), 74);
    }
}
