//! Pictures of the mouse pages. Positions on the mouse are pixels of the artwork, counted
//! from its middle and its upper edge.

use super::studio::color::light;
use super::{Palette, scene};
use gpui::{
    Bounds, Corners, Path, PathBuilder, Pixels, Point, RenderImage, Rgba, Window, black, fill,
    point, px, rgb, size, white,
};
use scene::{PICTURE_HEIGHT, PICTURE_WIDTH, WHEEL_X, WHEEL_Y, block, glow, led};
use std::sync::Arc;

/// Where the mouse stands in the window.
#[derive(Clone, Copy)]
pub(super) struct Stand {
    /// Middle of the mouse.
    pub(super) x: f32,
    /// Upper edge of the mouse.
    pub(super) top: f32,
    /// Size of an artwork pixel.
    pub(super) scale: f32,
}

impl Stand {
    /// Place in the window of a point on the mouse.
    pub(super) fn at(self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.x + x * self.scale, self.top + y * self.scale]
    }

    fn on(self, bounds: Bounds<Pixels>, place: [f32; 2]) -> Point<Pixels> {
        let [x, y] = self.at(place);
        bounds.origin + point(px(x), px(y))
    }
}

/// Middle of the visible part of each button, in the order of the buttons of a setup.
pub(super) const PARTS: [[f32; 2]; 6] = [
    [-116., 200.],
    [116., 200.],
    [0., WHEEL_Y],
    [-218., 338.],
    [-217., 478.],
    [-1., 321.],
];
const OUTLINE: [[f32; 2]; 17] = [
    [0., 2.],
    [36., 2.],
    [110., 24.],
    [165., 52.],
    [192., 84.],
    [201., 120.],
    [211., 160.],
    [215., 300.],
    [219., 440.],
    [229., 560.],
    [232., 640.],
    [222., 715.],
    [202., 755.],
    [165., 805.],
    [105., 845.],
    [50., 863.],
    [0., 867.],
];
/// Outline of the right button. The left one is its mirror image.
const BUTTON: [[f32; 2]; 10] = [
    [36., 3.],
    [110., 26.],
    [165., 54.],
    [190., 86.],
    [197., 122.],
    [188., 396.],
    [158., 401.],
    [38., 306.],
    [34., 240.],
    [34., 90.],
];

fn polygon(
    mut path: PathBuilder,
    stand: Stand,
    bounds: Bounds<Pixels>,
    points: impl Iterator<Item = [f32; 2]>,
) -> Option<Path> {
    for (index, place) in points.enumerate() {
        let to = stand.on(bounds, place);
        if index == 0 {
            path.move_to(to);
        } else {
            path.line_to(to);
        }
    }
    path.close();
    path.build().ok()
}

/// The real picture, or a plain diagram that does not pretend to be one.
pub(super) fn mouse(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    stand: Stand,
    picture: Option<Arc<RenderImage>>,
    p: Palette,
) {
    let Stand { scale, .. } = stand;
    let middle = stand.on(bounds, [0., PICTURE_HEIGHT / 2.]);
    // Light on the wall shows the outline of a black shell. The shade puts it on the floor.
    let lift = [PICTURE_WIDTH, PICTURE_HEIGHT * 0.8].map(|side| side * scale);
    let strength = if p.light { 0.55 } else { 0.06 };
    glow(
        window,
        middle,
        lift,
        90. * scale,
        rgb(0xff_ff_ff).opacity(strength),
    );
    let Some(picture) = picture else {
        diagram(window, bounds, stand, p);
        return;
    };
    let shade = black().opacity(if p.light { 0.3 } else { 0.45 });
    let extent = [PICTURE_WIDTH * 0.78 * scale, PICTURE_HEIGHT * 0.94 * scale];
    glow(
        window,
        middle + point(px(0.), px(8.)),
        extent,
        20.,
        shade.into(),
    );
    let file = picture.size(0);
    let pixel = |count: u32| f32::from(u16::try_from(count).unwrap_or_default());
    let (width, height) = (pixel(file.width.into()), pixel(file.height.into()));
    if width > 0. && height > 0. {
        let tall = PICTURE_HEIGHT * scale;
        let body = Bounds::centered_at(middle, size(px(tall * width / height), px(tall)));
        // Without its texture the shell is missing for a frame.
        let _ = window.paint_image(body, body, Corners::default(), picture, 0, false);
    }
}

fn diagram(window: &mut Window, bounds: Bounds<Pixels>, stand: Stand, p: Palette) {
    let mirrored = OUTLINE.iter().rev().map(|[x, y]| [-x, *y]);
    let body = || OUTLINE.into_iter().chain(mirrored.clone());
    if let Some(path) = polygon(PathBuilder::fill(), stand, bounds, body()) {
        window.paint_path(path, rgb(p.text).opacity(0.05));
    }
    let line = rgb(p.text).opacity(0.45);
    if let Some(path) = polygon(PathBuilder::stroke(px(1.5)), stand, bounds, body()) {
        window.paint_path(path, line);
    }
    for part in 0..PARTS.len() {
        outline(window, bounds, stand, part, line, 1.);
    }
}

/// Edge of one button.
fn outline(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    stand: Stand,
    part: usize,
    color: Rgba,
    width: f32,
) {
    let path = PathBuilder::stroke(px(width));
    let path = match part {
        0 | 1 => polygon(path, stand, bounds, button(part == 0)),
        _ => capsule(path, stand, bounds, part),
    };
    if let Some(path) = path {
        window.paint_path(path, color);
    }
}

fn button(left: bool) -> impl Iterator<Item = [f32; 2]> {
    let side = if left { -1. } else { 1. };
    BUTTON.into_iter().map(move |[x, y]| [x * side, y])
}

/// The wheel, the button behind it, and the side buttons are long and round.
fn capsule(
    mut path: PathBuilder,
    stand: Stand,
    bounds: Bounds<Pixels>,
    part: usize,
) -> Option<Path> {
    let [x, y] = *PARTS.get(part)?;
    let [half, reach] = match part {
        2 => [33., 72.],
        5 => [18., 34.],
        _ => [11., 62.],
    };
    let radius = px(half * stand.scale);
    let radii = point(radius, radius);
    let to = |x: f32, y: f32| stand.on(bounds, [x, y]);
    path.move_to(to(x - half, y - reach + half));
    path.arc_to(radii, px(0.), false, true, to(x + half, y - reach + half));
    path.line_to(to(x + half, y + reach - half));
    path.arc_to(radii, px(0.), false, true, to(x - half, y + reach - half));
    path.close();
    path.build().ok()
}

/// Shows which button is meant. A pressed one is filled more.
pub(super) fn mark(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    stand: Stand,
    part: usize,
    pressed: bool,
    p: Palette,
) {
    let filled = match part {
        0 | 1 => polygon(PathBuilder::fill(), stand, bounds, button(part == 0)),
        _ => capsule(PathBuilder::fill(), stand, bounds, part),
    };
    if let Some(path) = filled {
        let strength = if pressed { 0.5 } else { 0.16 };
        window.paint_path(path, rgb(p.accent).opacity(strength));
    }
    // The dark edge keeps the line visible on a white shell and on a light of its own color.
    outline(
        window,
        bounds,
        stand,
        part,
        black().opacity(0.45).into(),
        4.,
    );
    outline(window, bounds, stand, part, rgb(p.accent), 2.);
}

/// The light of the wheel, as it is in the editor and not as the mouse reports it.
pub(super) fn wheel(window: &mut Window, bounds: Bounds<Pixels>, stand: Stand, color: [u8; 3]) {
    let scale = stand.scale;
    let middle = stand.on(bounds, [WHEEL_X, WHEEL_Y]);
    let (hue, strength) = light(color);
    let hue = led(hue);
    let spill = hue.opacity(0.22 * strength);
    glow(
        window,
        middle,
        [48. * scale, 104. * scale],
        20. * scale,
        spill,
    );
    // The same rails as on the lighting page.
    let length = 117. * scale;
    for side in [-1., 1.] {
        let rail = middle + point(px(side * 22.5 * scale), px(0.));
        let near = hue.opacity(0.75 * strength);
        glow(window, rail, [7. * scale, length], 6. * scale, near);
        let core = Rgba::from(white()).opacity(0.5 * strength);
        for (width, paint) in [(5., led(color)), (1.6, core)] {
            let width = f32::max(width * scale, 1.);
            block(window, rail, [width, length], width / 2., paint);
        }
    }
}

/// Thin line from a part of the mouse to the text about it, with one bend.
pub(super) fn leader(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    [from, to]: [[f32; 2]; 2],
    p: Palette,
) {
    let at = |[x, y]: [f32; 2]| bounds.origin + point(px(x), px(y));
    let side = if to[0] > from[0] { 1. } else { -1. };
    // The bend is close to the text, so the line leaves the mouse level.
    let bend = to[0] - side * ((to[1] - from[1]).abs() + 8.);
    for (width, color) in [
        (3., black().opacity(0.35).into()),
        (1., rgb(if p.light { p.muted } else { p.text })),
    ] {
        let mut path = PathBuilder::stroke(px(width));
        path.move_to(at(from));
        path.line_to(at([bend, from[1]]));
        path.line_to(at([to[0] - side * 8., to[1]]));
        path.line_to(at(to));
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
    block(window, at(from), [9.; 2], 4.5, black().opacity(0.6));
    block(window, at(from), [7.; 2], 3.5, rgb(0xff_ff_ff));
}

/// Line of the sensitivity with a tick at each part of it, from 0 to 1.
pub(super) fn rail(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    inset: f32,
    ticks: &[f32],
    done: f32,
    p: Palette,
) {
    let length = bounds.size.width.as_f32() - 2. * inset;
    let at = |part: f32, y: f32| bounds.origin + point(px(inset + length * part), px(y));
    let line = |from: Point<Pixels>, to: Point<Pixels>| {
        Bounds::from_corners(from - point(px(0.), px(1.5)), to + point(px(0.), px(1.5)))
    };
    let quiet = rgb(p.text).opacity(0.22);
    window.paint_quad(fill(line(at(0., 38.), at(1., 38.)), quiet).corner_radii(px(1.5)));
    window.paint_quad(fill(line(at(0., 38.), at(done, 38.)), rgb(p.text)).corner_radii(px(1.5)));
    for part in ticks {
        block(window, at(*part, 46.), [1., 6.], 0., rgb(p.muted));
    }
}

/// One movement of the hand as the computer sees it: `reports` points along the same path.
pub(super) fn movement(window: &mut Window, bounds: Bounds<Pixels>, reports: u16, p: Palette) {
    let at = |part: f32| {
        // A single swing. It starts and ends level, as a hand does.
        let height = (part * std::f32::consts::TAU).cos();
        let y = bounds.size.height.as_f32() * (0.5 + 0.36 * height);
        point(
            bounds.left() + bounds.size.width * part,
            bounds.top() + px(y),
        )
    };
    let mut path = PathBuilder::stroke(px(1.));
    path.move_to(at(0.));
    for step in 1..=48_u8 {
        path.line_to(at(f32::from(step) / 48.));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, rgb(p.text).opacity(0.25));
    }
    let side = if reports > 32 { 4. } else { 6. };
    for report in 0..reports {
        let part = (f32::from(report) + 0.5) / f32::from(reports.max(1));
        block(window, at(part), [side; 2], side / 2., rgb(p.accent));
    }
}
