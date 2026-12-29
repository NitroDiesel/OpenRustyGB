//! The brand mark and the icons, drawn as strokes on a 24-unit grid.

use super::*;

/// Side of the grid that every icon is drawn on.
const GRID: f32 = 24.0;

#[derive(Clone, Copy)]
pub(in crate::desktop) enum Glyph {
    Sun,
    Moon,
    Motion,
    /// The same ball at rest.
    Still,
    Refresh,
    Play,
    /// Leads to another page.
    Forward,
    Less,
    More,
}

/// Collects the strokes of one icon in grid units.
struct Pen {
    path: PathBuilder,
    origin: Point<Pixels>,
    scale: f32,
}

impl Pen {
    fn new(bounds: Bounds<Pixels>, width: f32) -> Self {
        let scale = f32::from(bounds.size.width) / GRID;
        let style = StrokeOptions {
            line_width: width * scale,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..StrokeOptions::default()
        };
        Self {
            path: PathBuilder::default().with_style(PathStyle::Stroke(style)),
            origin: bounds.origin,
            scale,
        }
    }

    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        point(
            self.origin.x + px(x * self.scale),
            self.origin.y + px(y * self.scale),
        )
    }

    fn start(&mut self, x: f32, y: f32) {
        self.path.move_to(self.at(x, y));
    }

    fn line(&mut self, points: &[(f32, f32)]) {
        for (index, (x, y)) in points.iter().enumerate() {
            let to = self.at(*x, *y);
            if index == 0 {
                self.path.move_to(to);
            } else {
                self.path.line_to(to);
            }
        }
    }

    fn arc(&mut self, radius: f32, large: bool, clockwise: bool, x: f32, y: f32) {
        let radius = px(radius * self.scale);
        let to = self.at(x, y);
        self.path
            .arc_to(point(radius, radius), px(0.0), large, clockwise, to);
    }

    fn circle(&mut self, x: f32, y: f32, radius: f32) {
        self.start(x + radius, y);
        self.arc(radius, false, true, x - radius, y);
        self.arc(radius, false, true, x + radius, y);
        self.path.close();
    }

    fn paint(self, window: &mut Window, color: impl Into<Background>) {
        // An empty or broken outline only leaves the icon out.
        if let Ok(path) = self.path.build() {
            window.paint_path(path, color);
        }
    }
}

/// An icon in the text color around it.
pub(in crate::desktop) fn glyph(kind: Glyph, side: f32) -> Canvas<()> {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let color = window.text_style().color;
            // The same stroke at every size, to match the weight of the text beside it.
            let mut pen = Pen::new(bounds, 1.6 * GRID / side);
            match kind {
                Glyph::Sun => draw_sun(&mut pen),
                Glyph::Moon => {
                    pen.start(12.9, 4.6);
                    pen.arc(8.0, true, false, 19.0, 15.2);
                    pen.arc(6.6, false, true, 12.9, 4.6);
                    pen.path.close();
                }
                Glyph::Motion => {
                    pen.circle(15.5, 12.0, 5.0);
                    pen.line(&[(3.5, 7.5), (8.5, 7.5)]);
                    pen.line(&[(2.0, 12.0), (7.0, 12.0)]);
                    pen.line(&[(3.5, 16.5), (8.5, 16.5)]);
                }
                Glyph::Still => {
                    pen.circle(12.0, 11.0, 5.0);
                    pen.line(&[(5.0, 19.5), (19.0, 19.5)]);
                }
                Glyph::Play => {
                    pen.line(&[(7.0, 5.0), (19.0, 12.0), (7.0, 19.0)]);
                    pen.path.close();
                }
                Glyph::Forward => {
                    pen.line(&[(5.0, 12.0), (19.0, 12.0)]);
                    pen.line(&[(13.0, 6.0), (19.0, 12.0), (13.0, 18.0)]);
                }
                Glyph::Less => pen.line(&[(5.0, 12.0), (19.0, 12.0)]),
                Glyph::More => {
                    pen.line(&[(5.0, 12.0), (19.0, 12.0)]);
                    pen.line(&[(12.0, 5.0), (12.0, 19.0)]);
                }
                Glyph::Refresh => {
                    pen.start(18.5, 8.25);
                    pen.arc(7.5, true, true, 12.0, 4.5);
                    pen.line(&[(9.8, 1.7), (12.8, 4.5), (9.8, 7.3)]);
                }
            }
            pen.paint(window, color);
        },
    )
    .flex_none()
    .size(px(side))
}

fn draw_sun(pen: &mut Pen) {
    pen.circle(12.0, 12.0, 4.0);
    for (x, y) in [(1.0, 0.0), (0.0, 1.0), (0.707, 0.707), (0.707, -0.707)] {
        for reach in [-1.0, 1.0] {
            let (near, far) = (7.2 * reach, 9.6 * reach);
            pen.line(&[
                (12.0 + x * near, 12.0 + y * near),
                (12.0 + x * far, 12.0 + y * far),
            ]);
        }
    }
}

/// A scroll wheel with a band of light through it.
pub(super) fn mark(palette: Palette, side: f32) -> Div {
    let picture = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let unit = side / GRID;
            let middle = bounds.center();
            for (width, height, round, color) in [
                (24., 6., 0., palette.accent),
                (13., 24., 6.5, palette.wall),
                (9., 20., 4.5, palette.text),
                (2.6, 7., 1.3, palette.wall),
            ] {
                let extent = [width * unit, height * unit];
                scene::block(window, middle, extent, round * unit, rgb(color));
            }
        },
    )
    .size_full();
    div().flex_none().size(px(side)).child(picture)
}
