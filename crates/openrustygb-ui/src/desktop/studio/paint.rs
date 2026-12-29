//! Custom drawing of the lighting page. Nothing here reads the mouse.

use super::color::{from_spot, light};
use super::{Effect, INSET, Lighting, PREVIEW_MS, Palette, Plan, ROUND, along, led, scene};
use gpui::{
    BorderStyle, Bounds, Corners, PathBuilder, Pixels, Point, RenderImage, Rgba, Window, black,
    fill, linear_color_stop, linear_gradient, point, px, quad, rgb, size, white,
};
use scene::{PICTURE_HEIGHT, PICTURE_WIDTH, WHEEL_X, WHEEL_Y, blend, block, glow};
use std::sync::Arc;

/// Rails of light at the sides of the wheel. They were measured on the Haste 2 Series RGB
/// reference (x 618/663, y 110..227).
const RAIL_X: f32 = 22.5;
const RAIL_HALF: f32 = 58.5;

/// Height of the wheel in the diagram, in pixels of the artwork.
const DIAGRAM: f32 = 158.;

/// What one frame of the mouse shows.
#[derive(Clone, Copy)]
pub(super) struct Scene {
    /// The real picture is there. Otherwise only the light zone is drawn.
    pub(super) picture: bool,
    pub(super) color: [u8; 3],
    pub(super) plan: Plan,
    pub(super) palette: Palette,
}

impl Scene {
    /// Middle of the wheel, and the size of a pixel of its drawing. `origin` moves while the
    /// mouse comes in.
    fn wheel(&self, origin: Point<Pixels>) -> (Point<Pixels>, f32) {
        let [x, y] = self.plan.wheel;
        let enlarged = if self.picture { 1. } else { 2. };
        (origin + point(px(x), px(y)), self.plan.scale * enlarged)
    }
}

/// Lower edge of the diagram that takes the place of a missing picture.
pub(super) fn below_diagram(plan: Plan) -> f32 {
    plan.wheel[1] + DIAGRAM * plan.scale
}

/// The shadow that lifts the mouse off the band, and the diagram if there is no picture.
pub(super) fn behind(window: &mut Window, bounds: Bounds<Pixels>, scene: Scene) {
    let (wheel, scale) = scene.wheel(bounds.origin);
    let shade = black().opacity(if scene.palette.light { 0.3 } else { 0.45 });
    if scene.picture {
        let middle = wheel + point(px(0.), px((PICTURE_HEIGHT / 2. - WHEEL_Y) * scale + 8.));
        let extent = [PICTURE_WIDTH * 0.78 * scale, PICTURE_HEIGHT * 0.94 * scale];
        glow(window, middle, extent, 20., shade.into());
    } else {
        let extent = [80. * scale, DIAGRAM * scale];
        glow(window, wheel, extent, 16., shade.into());
        zone_diagram(window, wheel, scale);
    }
}

/// Only the wheel and its housing. No mouse is drawn without its real picture.
fn zone_diagram(window: &mut Window, center: Point<Pixels>, scale: f32) {
    let housing = [80. * scale, DIAGRAM * scale];
    let metal = linear_gradient(
        180.,
        linear_color_stop(rgb(0x3b_3b_41), 0.),
        linear_color_stop(rgb(0x1b_1b_1f), 1.),
    );
    let bounds = Bounds::centered_at(center, size(px(housing[0]), px(housing[1])));
    window.paint_quad(quad(
        bounds,
        px(40. * scale),
        metal,
        px(1.),
        rgb(0x56_56_5f),
        BorderStyle::Solid,
    ));
    let well = [62. * scale, 138. * scale];
    block(window, center, well, 31. * scale, rgb(0x0a_0a_0b));
    // Ridges of a turning cylinder: close together and darker toward both ends.
    for step in -7_i8..=7 {
        let (across, facing) = (f32::from(step) * 0.19).sin_cos();
        let at = center + point(px(0.), px(across * 62. * scale));
        let gray = white().opacity(0.08 + 0.3 * facing * facing);
        let height = (2.4 * scale * facing).max(1.);
        block(window, at, [27. * scale, height], 0., gray);
    }
}

/// One shell. Its middle is the middle of the artwork, whatever the width of the file is.
pub(super) fn shell(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    scene: Scene,
    picture: Arc<RenderImage>,
) {
    let (wheel, scale) = scene.wheel(bounds.origin);
    let file = picture.size(0);
    let (width, height) = (u32::from(file.width), u32::from(file.height));
    let pixel = |count: u32| f32::from(u16::try_from(count).unwrap_or_default());
    if width == 0 || height == 0 {
        return;
    }
    let extent = size(
        px(PICTURE_HEIGHT * scale * pixel(width) / pixel(height).max(1.)),
        px(PICTURE_HEIGHT * scale),
    );
    let middle = wheel
        + point(
            px(-WHEEL_X * scale),
            px((PICTURE_HEIGHT / 2. - WHEEL_Y) * scale),
        );
    let body = Bounds::centered_at(middle, extent);
    // Without its texture the shell is missing for a frame. There is nothing else to do.
    let _ = window.paint_image(body, body, Corners::default(), picture, 0, false);
}

/// The light of the wheel itself, in front of the mouse.
pub(super) fn wheel_light(window: &mut Window, bounds: Bounds<Pixels>, scene: Scene) {
    let (wheel, scale) = scene.wheel(bounds.origin);
    let (hue, strength) = light(scene.color);
    let hue = led(hue);
    let spill = hue.opacity(0.22 * strength);
    glow(
        window,
        wheel,
        [48. * scale, 104. * scale],
        20. * scale,
        spill,
    );
    // The diagram has round ends, so its rails are shorter than the measured ones.
    let length = 2. * scale * if scene.picture { RAIL_HALF } else { 44. };
    for side in [-1., 1.] {
        let rail = wheel + point(px(side * RAIL_X * scale), px(0.));
        let near = hue.opacity(0.75 * strength);
        glow(window, rail, [7. * scale, length], 6. * scale, near);
        // The colored rail and the hot core of a bright LED.
        for (width, paint) in [
            (5_f32, led(scene.color)),
            (1.6, Rgba::from(white()).opacity(0.5 * strength)),
        ] {
            let width = (width * scale).max(1.);
            block(window, rail, [width, length], width / 2., paint);
        }
    }
}

/// One hue. It gets stronger to the right and brighter to the top.
pub(super) fn field(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    [hue, tint, level]: [f32; 3],
    p: Palette,
) {
    let layers = [
        led(from_spot([hue, 1., 1.])).into(),
        blend(90., white().into(), white().opacity(0.).into()),
        blend(180., black().opacity(0.).into(), black().into()),
    ];
    for (index, paint) in layers.into_iter().enumerate() {
        // One edge around all layers hides the seam of their round corners.
        let edge = px(if index == 2 { 1. } else { 0. });
        let line = rgb(p.text).opacity(0.14);
        window.paint_quad(quad(
            bounds,
            px(ROUND),
            paint,
            edge,
            line,
            BorderStyle::Solid,
        ));
    }
    let at = bounds.origin
        + point(
            px(along(bounds.size.width, tint)),
            px(along(bounds.size.height, 1. - level)),
        );
    knob(window, at, led(from_spot([hue, tint, level])));
}

/// Every hue. The ends reach past the handle, and both are red.
pub(super) fn hues(window: &mut Window, bounds: Bounds<Pixels>, hue: f32) {
    let center = bounds.center().y;
    let bar = Bounds::from_corners(
        point(bounds.left(), center - px(5.)),
        point(bounds.right(), center + px(5.)),
    );
    window.paint_quad(fill(bar, rgb(0xff_00_00)).corner_radii(px(5.)));
    let inner = Bounds::from_corners(
        point(bar.left() + px(INSET), bar.top()),
        point(bar.right() - px(INSET), bar.bottom()),
    );
    let every = Lighting {
        effect: Effect::Spectrum,
        ..Lighting::default()
    };
    scene::ribbon(window, inner, every, every.period_ms, 24, 0.);
    let at = point(bounds.left() + px(along(bounds.size.width, hue)), center);
    knob(window, at, led(from_spot([hue, 1., 1.])));
}

/// Handle that shows the color under it. Its two edges are visible on any color.
fn knob(window: &mut Window, at: Point<Pixels>, color: Rgba) {
    for (side, paint) in [
        (18., rgb(0x00_00_00).opacity(0.55)),
        (16., rgb(0xff_ff_ff)),
        (11., color),
    ] {
        block(window, at, [side; 2], side / 2., paint);
    }
}

/// One cycle of a look, streaming through a small wheel as in the picture above.
pub(super) fn look(window: &mut Window, bounds: Bounds<Pixels>, lighting: Lighting, position: u64) {
    let middle = bounds.center();
    let band = Bounds::centered_at(middle, size(bounds.size.width, px(12.)));
    scene::flow(window, band, lighting, position, 2.);
    let color = lighting.sample(position);
    let (hue, strength) = light(color);
    block(window, middle, [21., 32.], 10.5, rgb(0x3a_3a_41));
    block(window, middle, [19., 30.], 9.5, rgb(0x11_11_13));
    glow(
        window,
        middle,
        [11., 16.],
        5.,
        led(hue).opacity(0.5 * strength),
    );
    for side in [-1., 1.] {
        let rail = middle + point(px(side * 5.), px(0.));
        block(window, rail, [2.5, 17.], 1.25, led(color));
    }
    // Ridges of the wheel between its lights.
    for step in -2_i8..=2 {
        let ridge = middle + point(px(0.), px(f32::from(step) * 3.5));
        block(window, ridge, [4., 1.], 0., white().opacity(0.3));
    }
}

/// How one color becomes the other in half a cycle, or how it fades when it breathes.
pub(super) fn link(window: &mut Window, bounds: Bounds<Pixels>, lighting: Lighting) {
    let full = Lighting {
        brightness: 100,
        ..lighting
    };
    scene::ribbon(window, bounds, full, full.period_ms / 2, 12, 2.);
}

/// Track of a slider with its handle. The part before the handle goes through `run`.
pub(super) fn track(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    part: f32,
    held: bool,
    run: [Rgba; 2],
    p: Palette,
) {
    let center = bounds.center().y;
    let handle = bounds.left() + px(along(bounds.size.width, part));
    let bar = |from: Pixels, to: Pixels| {
        Bounds::from_corners(point(from, center - px(2.)), point(to, center + px(2.)))
    };
    let width = if held { 7. } else { 5. };
    // A gap around the handle separates it from both parts of the track.
    let gap = px(width / 2. + 3.);
    let done = bar(bounds.left(), (handle - gap).max(bounds.left()));
    let rest = bar((handle + gap).min(bounds.right()), bounds.right());
    window.paint_quad(fill(done, blend(90., run[0], run[1])).corner_radii(px(2.)));
    window.paint_quad(fill(rest, rgb(p.text).opacity(0.2)).corner_radii(px(2.)));
    let height = if held { 20. } else { 16. };
    let at = point(handle, center);
    block(window, at, [width, height], width / 2., rgb(p.text));
}

/// What the wheel receives in a preview, with the position of a running one.
pub(super) fn sent(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    lighting: Lighting,
    elapsed: Option<f32>,
    p: Palette,
) {
    scene::ribbon(window, bounds, lighting, PREVIEW_MS.into(), 72, 2.);
    if let Some(elapsed) = elapsed {
        let part = (elapsed / f32::from(PREVIEW_MS)).clamp(0., 1.);
        let from = bounds.left() + bounds.size.width * part;
        let rest = Bounds::from_corners(point(from, bounds.top()), bounds.bottom_right());
        window.paint_quad(fill(rest, rgb(p.panel).opacity(0.75)));
        let at = point(from, bounds.center().y);
        let height = bounds.size.height.as_f32() + 4.;
        block(window, at, [3., height], 1.5, rgb(p.text));
    }
}

/// Two arrows. The fonts have no such sign.
pub(super) fn swap_sign(window: &mut Window, bounds: Bounds<Pixels>, color: Rgba) {
    let mut path = PathBuilder::stroke(px(1.5));
    for side in [-1., 1.] {
        let at = |x: f32, y: f32| bounds.center() + point(px(x * side), px((y - 3.) * side));
        path.move_to(at(-6., 0.));
        path.line_to(at(6., 0.));
        path.move_to(at(3., -3.));
        path.line_to(at(6., 0.));
        path.line_to(at(3., 3.));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// A bent arrow: back for undo, and mirrored for redo.
pub(super) fn turn_sign(window: &mut Window, bounds: Bounds<Pixels>, forward: bool, color: Rgba) {
    let side = if forward { -1. } else { 1. };
    let at = |x: f32, y: f32| bounds.center() + point(px(x * side), px(y));
    let mut path = PathBuilder::stroke(px(1.6));
    path.move_to(at(-6.5, -2.5));
    path.line_to(at(2., -2.5));
    path.cubic_bezier_to(at(2., 6.), at(7.8, -2.5), at(7.8, 6.));
    path.line_to(at(-2., 6.));
    path.move_to(at(-3., -6.));
    path.line_to(at(-6.5, -2.5));
    path.line_to(at(-3., 1.));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
