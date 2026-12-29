//! The room behind every page. The light being edited is the only light in it.
//!
//! A band of that light crosses the window at the height of the wheel. Time runs along it:
//! the color at the wheel is the color now, what comes next is at its right, and the band
//! moves through the wheel. It fades toward the edges of the window, and a ruler below it
//! marks every half second. On the other pages the same band rests as a thin line under the
//! top bar.

use super::studio::color::{byte, light};
use super::*;

/// Height of the top bar.
pub(super) const BAR: f32 = 56.;
/// Height of the bar with the commands below the mouse.
pub(super) const DECK: f32 = 76.;
/// Size of the part of the artwork that shows the mouse, in its own pixels.
pub(super) const PICTURE_WIDTH: f32 = 500.;
pub(super) const PICTURE_HEIGHT: f32 = 868.;
/// Middle of the wheel, from the top middle of the artwork.
pub(super) const WHEEL_X: f32 = -0.5;
pub(super) const WHEEL_Y: f32 = 168.5;
/// Half the width of the mouse with its side buttons.
const HALF_BODY: f32 = 236.;
/// Least and greatest width of the columns beside the mouse.
const COLUMN: [f32; 2] = [268., 340.];
/// The columns stay together in a tall window.
const TALLEST: f32 = 520.;
/// Pixels that the band moves in a millisecond. A shorter cycle makes shorter stretches of
/// light and not a faster band.
pub(super) const SPEED: f32 = 0.11;
/// Least space between the mouse and the columns beside it.
const AIR: f32 = 16.;

/// Where things are on the lighting page. It depends only on the size of the window.
#[derive(Clone, Copy)]
pub(super) struct Plan {
    pub(super) width: f32,
    pub(super) height: f32,
    /// Free space at the left and right edges.
    pub(super) margin: f32,
    /// Size of an artwork pixel.
    pub(super) scale: f32,
    /// Middle of the wheel.
    pub(super) wheel: [f32; 2],
}

impl Plan {
    pub(super) fn new(window: gpui::Size<Pixels>) -> Self {
        let (width, height) = (window.width.as_f32(), window.height.as_f32());
        let margin = margin(width);
        // The whole mouse is in view at every size. The columns keep their width first.
        let edge = if height < 640. { 8. } else { 14. };
        let room = height - DECK - BAR - 2. * edge;
        let beside = 2. * (margin + AIR + COLUMN[0]);
        let scale = (room / PICTURE_HEIGHT)
            .min((width - beside) / (2. * HALF_BODY))
            .clamp(0.4, 1.);
        let top = BAR + edge + ((room - PICTURE_HEIGHT * scale) / 2.).max(0.);
        Self {
            width,
            height,
            margin,
            scale,
            wheel: [width / 2. + WHEEL_X * scale, top + WHEEL_Y * scale],
        }
    }

    /// Upper edge of the bar with the commands.
    pub(super) fn deck(&self) -> f32 {
        self.height - DECK
    }

    pub(super) fn half_band(&self) -> f32 {
        (22. * self.scale).clamp(9., 16.)
    }

    /// Lower edge of the names above the band, from the bottom of the window.
    pub(super) fn names(&self) -> f32 {
        self.height - (self.wheel[1] - self.half_band() - 14.)
    }

    /// Upper edge and height of the columns below the band.
    pub(super) fn columns(&self) -> [f32; 2] {
        // Snap the controls to a whole pixel, keeping the full 290 px at minimum height.
        let top = (self.wheel[1] + self.half_band() + 18.).floor();
        [top, (self.deck() - 12. - top).min(TALLEST)]
    }

    /// Size of the names above the band.
    pub(super) fn title(&self) -> f32 {
        if self.height < 640. { 21. } else { 26. }
    }

    /// Width of the columns beside the mouse.
    pub(super) fn side(&self) -> f32 {
        (self.width / 2. - HALF_BODY * self.scale - AIR - self.margin).clamp(COLUMN[0], COLUMN[1])
    }
}

/// Space at the sides of the content. Very wide windows keep it together.
pub(super) fn margin(width: f32) -> f32 {
    ((width - 1280.) / 2.).max(if width < 1000. { 24. } else { 32. })
}

pub(super) fn led([red, green, blue]: [u8; 3]) -> Rgba {
    rgb(u32::from_be_bytes([0, red, green, blue]))
}

/// Milliseconds of a cycle as a number for drawing.
pub(super) fn millis(time: impl TryInto<u16>) -> f32 {
    f32::from(time.try_into().unwrap_or(u16::MAX))
}

fn between(from: f32, to: f32, part: f32) -> f32 {
    from + (to - from) * part
}

/// Soft light or shade around a rounded shape.
pub(super) fn glow(
    window: &mut Window,
    at: Point<Pixels>,
    extent: [f32; 2],
    blur: f32,
    color: Rgba,
) {
    let [width, height] = extent;
    let bounds = Bounds::centered_at(at, size(px(width), px(height)));
    let shade = BoxShadow::new(px(0.), px(0.), color.into()).blur_radius(px(blur));
    let round = Corners::all(px(width.min(height) / 2.));
    window.paint_drop_shadows(bounds, round, &[shade]);
}

/// Filled shape around `at`.
pub(super) fn block(
    window: &mut Window,
    at: Point<Pixels>,
    extent: [f32; 2],
    round: f32,
    paint: impl Into<Background>,
) {
    let [width, height] = extent;
    let bounds = Bounds::centered_at(at, size(px(width), px(height)));
    window.paint_quad(fill(bounds, paint).corner_radii(px(round)));
}

pub(super) fn blend(angle: f32, from: Rgba, to: Rgba) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(from, 0.),
        linear_color_stop(to, 1.),
    )
}

/// `span` milliseconds of a lighting from left to right, from the start of its cycle.
pub(super) fn ribbon(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    lighting: Lighting,
    span: u32,
    columns: u16,
    round: f32,
) {
    strip(window, bounds, columns, round, |column| {
        let elapsed = u64::from(span) * u64::from(column) / u64::from(columns);
        led(lighting.sample(elapsed))
    });
}

/// One cycle around `position`, which is in the middle, as the band shows it at the wheel.
pub(super) fn flow(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    lighting: Lighting,
    position: u64,
    round: f32,
) {
    const COLUMNS: u16 = 24;
    let period = u64::from(lighting.period_ms.max(1));
    strip(window, bounds, COLUMNS, round, |column| {
        let ahead = period / 2 + period * u64::from(column) / u64::from(COLUMNS);
        veil(lighting.sample(position + ahead))
    });
}

/// A light in front of a wall. A dim one is a thin veil and not a black bar.
fn veil(color: [u8; 3]) -> Rgba {
    let (hue, strength) = light(color);
    led(hue).opacity(strength)
}

/// Gradient through the colors at the edges of its columns.
fn strip(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    columns: u16,
    round: f32,
    sample: impl Fn(u16) -> Rgba,
) {
    let edge =
        |column: u16| bounds.left() + bounds.size.width * (f32::from(column) / f32::from(columns));
    for column in 0..columns {
        let mut corners = Corners::all(px(0.));
        if column == 0 {
            corners.top_left = px(round);
            corners.bottom_left = px(round);
        }
        if column + 1 == columns {
            corners.top_right = px(round);
            corners.bottom_right = px(round);
        }
        let part = Bounds::from_corners(
            point(edge(column), bounds.top()),
            point(edge(column + 1), bounds.bottom()),
        );
        let paint = blend(90., sample(column), sample(column + 1));
        window.paint_quad(fill(part, paint).corner_radii(corners));
    }
}

/// What one frame of the room shows.
#[derive(Clone, Copy)]
pub(super) struct Room {
    pub(super) plan: Plan,
    pub(super) palette: Palette,
    pub(super) lighting: Lighting,
    /// Position in the cycle, in milliseconds.
    pub(super) position: u64,
    /// Time since a running preview started, in milliseconds.
    pub(super) preview: Option<f32>,
}

/// Walls, the light on them, and the band. `open` is 1 on the lighting page and 0 on others.
pub(super) fn room(window: &mut Window, bounds: Bounds<Pixels>, room: Room, open: f32) {
    let p = room.palette;
    let walls = blend(180., rgb(p.wall), rgb(p.bg));
    window.paint_quad(fill(bounds, walls));
    let wheel = bounds.origin + point(px(room.plan.wheel[0]), px(room.plan.wheel[1]));
    let (hue, strength) = light(room.lighting.sample(room.position));
    let shown = open.clamp(0., 1.);
    let reach = 300. * room.plan.scale;
    glow(
        window,
        wheel,
        [reach, reach * 0.6],
        reach * 0.5,
        led(hue).opacity(0.14 * strength * shown),
    );
    // A plain light on the wall behind the mouse shows the outline of a black shell.
    let body = wheel
        + point(
            px(0.),
            px((PICTURE_HEIGHT / 2. - WHEEL_Y) * room.plan.scale),
        );
    let lift = [PICTURE_WIDTH, PICTURE_HEIGHT * 0.8].map(|side| side * room.plan.scale);
    let strength = if p.light { 0.55 } else { 0.05 };
    glow(
        window,
        body,
        lift,
        90. * room.plan.scale,
        rgb(0xff_ff_ff).opacity(strength * shown),
    );
    band(window, bounds, room, open);
    fade(window, bounds, room, shown);
}

/// The wall takes the band back toward both edges. What is over fades earlier than what comes.
fn fade(window: &mut Window, bounds: Bounds<Pixels>, room: Room, shown: f32) {
    let Room { plan, palette, .. } = room;
    if shown <= 0. {
        return;
    }
    let [x, y] = plan.wheel;
    let part = y / plan.height.max(1.);
    let [_, top_red, top_green, top_blue] = palette.wall.to_be_bytes();
    let [_, red, green, blue] = palette.bg.to_be_bytes();
    let wall = led([(top_red, red), (top_green, green), (top_blue, blue)]
        .map(|(top, bottom)| byte(between(f32::from(top), f32::from(bottom), part))));
    let half = plan.half_band() + 40.;
    let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
    let clear = wall.opacity(0.);
    let trailing = Bounds::from_corners(at(0., y - half), at(x * 0.7, y + half));
    let coming = Bounds::from_corners(at(plan.width - x * 0.6, y - half), at(plan.width, y + half));
    window.paint_quad(fill(
        trailing,
        blend(90., wall.opacity(0.88 * shown), clear),
    ));
    window.paint_quad(fill(coming, blend(90., clear, wall.opacity(0.7 * shown))));
}

/// The band of light. Its edges are sharp, with only a faint reflection on the wall.
fn band(window: &mut Window, bounds: Bounds<Pixels>, room: Room, open: f32) {
    const MAX_PARTS: u8 = 16;
    let Room {
        plan,
        palette,
        lighting,
        ..
    } = room;
    let shown = open.clamp(0., 1.);
    let middle = between(BAR - 1.5, plan.wheel[1], open);
    let half = between(1.5, plan.half_band(), open).max(1.);
    let reach = between(6., 38. * plan.scale, open).max(1.);
    let soft = if palette.light { 0.16 } else { 0.11 };
    let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
    let mut stretch = |from: f32, to: f32, colors: [[u8; 3]; 2]| {
        let (from, to) = (from.max(0.), to.min(plan.width));
        if from >= to {
            return;
        }
        let [start, end] = colors.map(veil);
        let core = Bounds::from_corners(at(from, middle - half), at(to, middle + half));
        window.paint_quad(fill(core, blend(90., start, end)));
        // Two lengths of glow together fall off as light does.
        for part in [1., 0.42] {
            let far = reach * part;
            let above = Bounds::from_corners(at(from, middle - half - far), at(to, middle - half));
            let below = Bounds::from_corners(at(from, middle + half), at(to, middle + half + far));
            let (none, full) = (start.opacity(0.), start.opacity(soft));
            window.paint_quad(fill(above, blend(180., none, full)));
            window.paint_quad(fill(below, blend(180., full, none)));
        }
    };

    let wheel = plan.wheel[0];
    if lighting.effect == Effect::Solid {
        stretch(0., plan.width, [lighting.sample(0); 2]);
    } else {
        let period = lighting.period_ms.max(1);
        let cycle = (millis(period) * SPEED).max(1.);
        // Six parts keep the corners of the spectrum exact.
        // Sample once per cycle and reuse the colors across the window without
        // allocating a new vector on every animation frame.
        let steps = u16::from(byte(cycle / 48.).clamp(2, MAX_PARTS)) * 6;
        let mut samples = [[0; 3]; MAX_PARTS as usize * 6 + 1];
        let colors = &mut samples[..=usize::from(steps)];
        for (step, color) in (0..=steps).zip(colors.iter_mut()) {
            *color = lighting.sample(u64::from(period) * u64::from(step) / u64::from(steps));
        }
        let width = cycle / f32::from(steps);
        let mut start = wheel - millis(room.position) * SPEED;
        while start > 0. {
            start -= cycle;
        }
        let first = start;
        while start < plan.width {
            let mut from = start;
            for pair in colors.windows(2) {
                stretch(from, from + width, [pair[0], pair[1]]);
                from += width;
            }
            start += cycle;
        }
        // A thin cut where each cycle starts, and a ruler with a tick for each half second.
        let mut cut = first;
        while cut < plan.width && open > 0.3 {
            let line = rgb(palette.wall).opacity(0.6 * shown);
            block(window, at(cut, middle), [2., half * 2.], 0., line);
            for tick in 0..period.div_ceil(500) {
                let long = if tick == 0 { 9. } else { 5. };
                let x = cut + millis(tick * 500) * SPEED;
                let line = rgb(palette.text).opacity(0.4 * shown);
                let y = middle + half + 3. + long / 2.;
                block(window, at(x, y), [1., long], 0., line);
            }
            cut += cycle;
        }
    }

    // The end of a running preview comes closer until it reaches the wheel.
    if let Some(elapsed) = room.preview {
        let end = wheel + (f32::from(super::studio::PREVIEW_MS) - elapsed) * SPEED;
        if end > wheel && open > 0.3 {
            let rest = Bounds::from_corners(
                at(end.min(plan.width), middle - half),
                at(plan.width, middle + half),
            );
            window.paint_quad(fill(rest, rgb(palette.wall).opacity(0.72)));
            block(
                window,
                at(end, middle),
                [3., half * 2. + 16.],
                1.5,
                rgb(palette.text),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(width: f32, height: f32) -> Plan {
        Plan::new(size(px(width), px(height)))
    }

    #[test]
    fn the_whole_mouse_stands_between_the_columns_at_every_size() {
        for (width, height) in [
            (840., 560.),
            (840., 740.),
            (1000., 560.),
            (1140., 740.),
            (1280., 1400.),
            (1920., 1080.),
            (3440., 1440.),
        ] {
            let plan = plan(width, height);
            let size = format!("{width} x {height}");
            let head = plan.wheel[1] - WHEEL_Y * plan.scale;
            assert!(head >= BAR + 7.9, "{size}");
            assert!(head + PICTURE_HEIGHT * plan.scale <= plan.deck(), "{size}");
            let free = plan.width / 2. - HALF_BODY * plan.scale - plan.margin;
            assert!(plan.side() + AIR <= free + 0.1, "{size}");
        }
    }

    #[test]
    fn the_names_and_controls_have_room_around_the_band() {
        for (width, height) in [(840., 560.), (840., 740.), (1140., 740.), (3440., 1440.)] {
            let plan = plan(width, height);
            // A name and one line below it.
            let names = plan.height - plan.names() - BAR;
            assert!(names >= plan.title() * 1.2 + 24., "{width} x {height}");
            let [top, space] = plan.columns();
            assert!(space >= 290., "{width} x {height}");
            assert!(top + space <= plan.deck(), "{width} x {height}");
        }
    }
}
