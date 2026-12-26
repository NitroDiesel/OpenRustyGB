//! Lighting editor shared by the Lighting and Profiles tabs.
//!
//! It edits a value and draws it on screen. Nothing here can reach a device.

use std::time::Duration;

use eframe::egui::{
    self, Align, Align2, Button, Color32, CornerRadius, DragValue, EventFilter, Id, Key, Label,
    Layout, Mesh, Modifiers, Popup, PopupCloseBehavior, Rect, Response, Rgba, RichText, Sense,
    Shape, Slider, Stroke, StrokeKind, Style, TextEdit, TextStyle, Ui, WidgetInfo, WidgetType,
    color_picker::{Alpha, color_picker_color32},
    style::ScrollAnimation,
    text::{CCursor, CCursorRange},
};
use openrustygb_domain::{Effect, Lighting};

/// Color square in the picker. The open picker fits the smallest window.
const PICKER_WIDTH: f32 = 150.0;
/// Column that holds the names of the controls.
const LABEL_WIDTH: f32 = 76.0;
/// Number box beside a slider. Fixed, so both sliders end at the same place.
const VALUE_WIDTH: f32 = 60.0;
/// Widest useful column of controls. Every row ends at the same right edge.
const COLUMN_WIDTH: f32 = 400.0;
/// Text part of the hex field.
const HEX_WIDTH: f32 = 72.0;
/// From this window height the rows are taller and the presets get a row of their own.
const ROOMY: f32 = 560.0;
/// Preset in the color row of a short window, and the gap between presets.
const SMALL_PRESET: f32 = 18.0;
const PRESET_GAP: f32 = 5.0;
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
/// Time between frames of the animated swatch, about 30 per second.
const FRAME: Duration = Duration::from_millis(33);
/// Columns of the still picture of one cycle. A multiple of six hits every Spectrum corner.
const COLUMNS: u16 = 96;

/// Lighting being edited, with the state of its controls.
pub(crate) struct LightingEditor {
    pub(crate) lighting: Lighting,
    /// Contents of the hex field. It can be unfinished while the user types.
    hex: String,
    /// Color that `hex` was last matched with.
    hex_color: [u8; 3],
    /// Position in the cycle, from 0 to 1. Changing the period keeps it, so the swatch
    /// does not flicker while the slider moves.
    phase: f64,
    /// Time of the last swatch frame, in seconds.
    drawn_at: f64,
}

impl LightingEditor {
    pub(crate) fn new(lighting: Lighting) -> Self {
        Self {
            lighting,
            hex: hex(lighting.color),
            hex_color: lighting.color,
            phase: 0.0,
            drawn_at: 0.0,
        }
    }

    /// Start the on-screen cycle again, as a preview does on the wheel.
    pub(crate) fn restart(&mut self) {
        self.phase = 0.0;
    }

    #[cfg(test)]
    pub(crate) fn phase(&self) -> f64 {
        self.phase
    }

    /// Whether the user is still typing a color that is not in use yet.
    pub(crate) fn hex_unfinished(&self) -> bool {
        self.hex_color == self.lighting.color && parse_hex(&self.hex) != Some(self.lighting.color)
    }

    /// Show the color in use in the hex field. This drops an unfinished code.
    pub(crate) fn match_hex(&mut self) {
        self.hex = hex(self.lighting.color);
        self.hex_color = self.lighting.color;
    }

    /// Whether the user wants still pictures. The style is the only record of this choice,
    /// so `egui` and this crate agree on it.
    pub(crate) fn reduced(ui: &Ui) -> bool {
        ui.style().animation_time <= 0.0
    }

    /// Color of the swatch now. With reduced motion it is the start of the cycle and does
    /// not change by itself.
    pub(crate) fn live_color(&self) -> Color32 {
        let elapsed = Duration::from_millis(self.lighting.period_ms.into()).mul_f64(self.phase);
        let elapsed = u64::try_from(elapsed.as_millis()).unwrap_or_default();
        rgb(self.lighting.sample(elapsed))
    }

    /// On-screen picture of the lighting, with the switch that holds it still.
    pub(crate) fn show_swatch(&mut self, ui: &mut Ui, height: f32) {
        let size = egui::vec2(ui.available_width(), height);
        ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), |ui| {
            // Square, whatever rounding the theme gives to buttons. A round box reads as a
            // radio button.
            let widgets = &mut ui.visuals_mut().widgets;
            for widget in [
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
            ] {
                widget.corner_radius = CornerRadius::same(3);
            }
            let mut reduced = Self::reduced(ui);
            let toggled = ui
                .checkbox(&mut reduced, "Reduce motion")
                .on_hover_text(
                    "Show one whole cycle as a still picture. The wheel preview still moves.",
                )
                .changed();
            if toggled {
                reduce_motion(ui.ctx(), reduced);
            }
            let size = egui::vec2(ui.available_width(), height);
            let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
            response.on_hover_text("Shown on screen only");
            self.paint_swatch(ui, rect, reduced);
        });
    }

    fn paint_swatch(&mut self, ui: &Ui, rect: Rect, reduced: bool) {
        let now = ui.input(|input| input.time);
        let period = f64::from(self.lighting.period_ms.max(1)) / 1000.0;
        self.phase = if reduced {
            0.0
        } else {
            (self.phase + (now - self.drawn_at).max(0.0) / period).fract()
        };
        self.drawn_at = now;
        if !ui.is_rect_visible(rect) {
            return;
        }
        let mut radius = CornerRadius::same(4);
        let moves = self.lighting.effect != Effect::Solid;
        if moves && reduced {
            radius = CornerRadius::ZERO;
            ui.painter().add(cycle_picture(self.lighting, rect));
        } else {
            ui.painter().rect_filled(rect, radius, self.live_color());
            self.request_animation(ui);
        }
        // Keeps a dark color visible on a dark background.
        let stroke = ui.visuals().widgets.noninteractive.fg_stroke;
        ui.painter()
            .rect_stroke(rect, radius, stroke, StrokeKind::Inside);
    }

    /// Called for each visible preview. The wheel can remain visible after the swatch scrolls away.
    pub(crate) fn request_animation(&self, ui: &Ui) {
        if self.lighting.effect != Effect::Solid
            && self.lighting.brightness > 0
            && !Self::reduced(ui)
            && !ui.input(|input| input.viewport().minimized == Some(true))
        {
            ui.ctx().request_repaint_after(FRAME);
        }
    }

    /// Effect, color, brightness, and cycle. A control that the effect does not use is
    /// disabled in place, so the rows do not move.
    pub(crate) fn show_controls(&mut self, ui: &mut Ui) {
        // The height of the window, because the space here changes while a header opens.
        let roomy = ui.ctx().content_rect().height() >= ROOMY;
        ui.scope(|ui| {
            if roomy {
                ui.spacing_mut().interact_size.y = 28.0;
                ui.spacing_mut().item_spacing.y = 10.0;
            }
            row(ui, "Effect", |ui, _| {
                show_effects(ui, &mut self.lighting.effect);
            });
            row(ui, "Color", |ui, label| {
                self.show_color(ui, label, roomy);
                if !roomy {
                    self.show_presets(ui, false);
                }
            });
            if roomy {
                row(ui, "", |ui, _| self.show_presets(ui, true));
            }
            row(ui, "Brightness", |ui, label| {
                let brightness = &mut self.lighting.brightness;
                show_slider(ui, label, Slider::new(brightness, 0..=100));
                let value = DragValue::new(brightness).range(0..=100).suffix("%");
                show_value(ui, label, value);
            });
            row(ui, "Cycle", |ui, label| self.show_cycle(ui, label));
        });
    }

    fn show_cycle(&mut self, ui: &mut Ui, label: Id) {
        // Tenths of a second make one arrow key press a useful step. A stored value
        // between two steps stays as it is until the user moves the slider.
        let mut tenths = tenths(self.lighting.period_ms);
        let changed = ui
            .add_enabled_ui(self.lighting.effect != Effect::Solid, |ui| {
                let slider = show_slider(ui, label, Slider::new(&mut tenths, 5..=100))
                    .on_hover_text("Time for one full cycle")
                    .on_disabled_hover_text("Solid does not move");
                let value = DragValue::new(&mut tenths)
                    .range(5..=100)
                    .custom_formatter(|value, _| format!("{:.1}", value / 10.0))
                    .custom_parser(|text| {
                        let seconds = text.trim().trim_end_matches('s').trim_end();
                        seconds.parse::<f64>().ok().map(|seconds| seconds * 10.0)
                    })
                    .suffix(" s");
                slider.changed() | show_value(ui, label, value).changed()
            })
            .inner;
        if changed {
            self.lighting.period_ms = tenths * 100;
        }
    }

    /// Picker button and hex field. Both edit the same color.
    fn show_color(&mut self, ui: &mut Ui, label: Id, roomy: bool) {
        if self.hex_color != self.lighting.color {
            // A profile, a preset, or the picker changed the color.
            self.match_hex();
        }
        let used = self.lighting.effect != Effect::Spectrum;
        let output = ui
            .add_enabled_ui(used, |ui| {
                let field = TextEdit::singleline(&mut self.hex)
                    .id(hex_field_id())
                    .font(TextStyle::Monospace)
                    .vertical_align(Align::Center)
                    .min_size(egui::vec2(0.0, ui.spacing().interact_size.y))
                    .desired_width(HEX_WIDTH);
                // Outside the text there is a margin of 4 on both sides.
                let beside = HEX_WIDTH + 8.0 + ui.spacing().item_spacing.x;
                let width = if roomy {
                    column_width(ui) - beside
                } else {
                    0.0
                };
                show_picker(ui, &mut self.lighting.color, width);
                field.show(ui)
            })
            .inner;
        let response = output.response.labelled_by(label);
        if response.gained_focus() {
            // Typing or pasting replaces the whole code.
            let end = CCursor::new(self.hex.chars().count());
            let all = CCursorRange::two(CCursor::default(), end);
            let mut state = output.state;
            state.cursor.set_char_range(Some(all));
            state.store(ui.ctx(), response.id);
        }
        if response.changed()
            && let Some(color) = parse_hex(&self.hex)
        {
            self.lighting.color = color;
            self.hex_color = color;
        }
        if !response.has_focus() && self.hex_color == self.lighting.color {
            self.match_hex();
        }
        let unfinished = used && self.hex_unfinished();
        if unfinished || !response.has_focus() {
            let stroke = if unfinished {
                Stroke::new(1.5_f32, ui.visuals().error_fg_color)
            } else {
                ui.visuals().widgets.noninteractive.bg_stroke
            };
            let radius = ui.visuals().widgets.inactive.corner_radius;
            ui.painter()
                .rect_stroke(response.rect, radius, stroke, StrokeKind::Inside);
        }
    }

    /// Ready-made colors, or the reason why there are none to choose now.
    ///
    /// They are not keyboard stops. The arrow keys on the picker button step through them.
    fn show_presets(&mut self, ui: &mut Ui, fill: bool) {
        if self.lighting.effect == Effect::Spectrum {
            ui.add(Label::new("Uses every hue").truncate());
            return;
        }
        if self.hex_unfinished() {
            let text = RichText::new("Use #RRGGBB").color(ui.visuals().error_fg_color);
            ui.add(Label::new(text).truncate());
            return;
        }
        ui.spacing_mut().item_spacing.x = PRESET_GAP;
        let width = if fill {
            // Eight gaps between nine presets.
            ((column_width(ui) - 8.0 * PRESET_GAP) / 9.0).max(SMALL_PRESET)
        } else {
            SMALL_PRESET
        };
        let height = if fill { 24.0 } else { SMALL_PRESET };
        for (name, color) in PRESETS {
            // A narrow row shows the first ones. A half cell would look broken.
            if ui.available_width() < width - 0.5 {
                break;
            }
            let chosen = color == self.lighting.color;
            if show_preset(ui, egui::vec2(width, height), name, color, chosen).clicked() {
                self.lighting.color = color;
                self.match_hex();
            }
        }
    }
}

/// The three effects as one bar. Each is a keyboard stop.
fn show_effects(ui: &mut Ui, effect: &mut Effect) {
    let height = ui.spacing().interact_size.y;
    let (bar, _) = ui.allocate_exact_size(egui::vec2(column_width(ui), height), Sense::hover());
    let edge = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter().rect(
        bar,
        7,
        ui.visuals().extreme_bg_color,
        edge,
        StrokeKind::Inside,
    );
    let part = egui::vec2(bar.width() / 3.0, height);
    let mut rect = Rect::from_min_size(bar.min, part);
    for (value, name, detail) in [
        (Effect::Solid, "Solid", "One steady color"),
        (Effect::Breathe, "Breathe", "Fade the color out and back in"),
        (Effect::Spectrum, "Spectrum", "Move through every hue"),
    ] {
        let response = ui.interact(rect, ui.id().with(name), Sense::click());
        if response.clicked() {
            *effect = value;
        }
        let chosen = *effect == value;
        let enabled = ui.is_enabled();
        response
            .widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, enabled, chosen, name));

        let visuals = ui.visuals();
        let inner = rect.shrink(2.0);
        let text = if chosen {
            let stroke = Stroke::new(1.0_f32, visuals.selection.stroke.color);
            ui.painter().rect(
                inner,
                5,
                visuals.selection.bg_fill,
                stroke,
                StrokeKind::Inside,
            );
            visuals.selection.stroke.color
        } else if response.hovered() {
            let hovered = &visuals.widgets.hovered;
            ui.painter().rect_filled(inner, 5, hovered.weak_bg_fill);
            hovered.fg_stroke.color
        } else {
            visuals.text_color()
        };
        let font = TextStyle::Button.resolve(ui.style());
        ui.painter()
            .text(rect.center(), Align2::CENTER_CENTER, name, font, text);
        focus_ring(ui, &response, inner);
        response.on_hover_text(detail);
        rect = rect.translate(egui::vec2(part.x, 0.0));
    }
}

/// Button filled with the color, at least `width` wide. It opens a picker that fits the
/// smallest window, which the picker of the stock `egui` color button does not.
fn show_picker(ui: &mut Ui, current: &mut [u8; 3], width: f32) {
    let mut color = rgb(*current);
    // Linear light, so that the text stays readable on red and magenta too.
    let text = if Rgba::from(color).intensity() > 0.2 {
        Color32::BLACK
    } else {
        Color32::WHITE
    };
    // Keeps a dark color visible on a dark background.
    let edge = Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.fg_stroke.color);
    let button = Button::new(RichText::new("Choose…").color(text))
        .fill(color)
        .stroke(edge)
        .corner_radius(6);
    let height = ui.spacing().interact_size.y;
    let response = if width > 0.0 {
        ui.add_sized([width, height], button)
    } else {
        ui.add(button)
    };
    let response =
        response.on_hover_text("Open the color picker. Left and Right step through the presets.");
    focus_ring(ui, &response, response.rect);

    let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
    if response.has_focus() && !open {
        let filter = EventFilter {
            horizontal_arrows: true,
            ..EventFilter::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, filter));
        let (left, right) = ui.input_mut(|input| {
            (
                input.consume_key(Modifiers::NONE, Key::ArrowLeft),
                input.consume_key(Modifiers::NONE, Key::ArrowRight),
            )
        });
        if left != right {
            *current = next_preset(*current, right);
        }
    }

    Popup::menu(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.spacing_mut().slider_width = PICKER_WIDTH;
            if color_picker_color32(ui, &mut color, Alpha::Opaque) {
                let [red, green, blue, _] = color.to_array();
                *current = [red, green, blue];
            }
        });
}

/// Neighbor of a preset. Any other color starts at the near end.
fn next_preset(color: [u8; 3], forward: bool) -> [u8; 3] {
    let last = PRESETS.len() - 1;
    let index = match (
        PRESETS.iter().position(|(_, preset)| *preset == color),
        forward,
    ) {
        (Some(index), true) if index < last => index + 1,
        (Some(index), false) if index > 0 => index - 1,
        (_, true) => 0,
        (_, false) => last,
    };
    PRESETS[index].1
}

fn show_preset(
    ui: &mut Ui,
    size: egui::Vec2,
    name: &'static str,
    color: [u8; 3],
    chosen: bool,
) -> Response {
    // `CLICK` alone leaves out the keyboard stop. Screen readers can still press it.
    let (rect, response) = ui.allocate_exact_size(size, Sense::CLICK);
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, enabled, chosen, name));
    let visuals = ui.visuals();
    let mut fill = rect;
    if chosen {
        // The gap inside the ring shows the choice without relying on color.
        let ring = Stroke::new(2.0_f32, visuals.strong_text_color());
        ui.painter().rect_stroke(rect, 6, ring, StrokeKind::Inside);
        fill = rect.shrink(4.0);
    }
    let edge = if response.hovered() && !chosen {
        Stroke::new(2.0_f32, visuals.strong_text_color())
    } else {
        Stroke::new(1.0_f32, visuals.widgets.noninteractive.fg_stroke.color)
    };
    ui.painter().rect(
        fill,
        if chosen { 3 } else { 6 },
        rgb(color),
        edge,
        StrokeKind::Inside,
    );
    response.on_hover_ui(|ui| {
        ui.label(name);
    })
}

/// Slider that leaves room for [`show_value`] at the end of the row.
fn show_slider(ui: &mut Ui, label: Id, slider: Slider<'_>) -> Response {
    ui.scope(|ui| {
        let width = column_width(ui) - VALUE_WIDTH - ui.spacing().item_spacing.x;
        ui.spacing_mut().slider_width = width.max(80.0);
        // The filled part and a handle in use take the accent, which text selections do not.
        let visuals = ui.visuals_mut();
        let accent = visuals.selection.stroke.color;
        visuals.selection.bg_fill = accent;
        visuals.widgets.hovered.bg_fill = accent;
        visuals.widgets.active.bg_fill = accent;
        let response = ui
            .add(slider.show_value(false).trailing_fill(true))
            .labelled_by(label);
        focus_ring(ui, &response, response.rect);
        response
    })
    .inner
}

fn show_value(ui: &mut Ui, label: Id, value: DragValue<'_>) -> Response {
    let size = [VALUE_WIDTH, ui.spacing().interact_size.y];
    ui.spacing_mut().interact_size.x = VALUE_WIDTH;
    ui.add_sized(size, value).labelled_by(label)
}

/// Outline of the control that takes the keys, in a color no other outline uses.
fn focus_ring(ui: &Ui, response: &Response, rect: Rect) {
    if response.has_focus() {
        let stroke = Stroke::new(2.0_f32, ui.visuals().strong_text_color());
        ui.painter()
            .rect_stroke(rect, 6, stroke, StrokeKind::Outside);
    }
}

/// One line about a lighting. It leaves out what the effect does not use.
pub(crate) fn describe(lighting: Lighting) -> String {
    let seconds = f64::from(tenths(lighting.period_ms)) / 10.0;
    let color = hex(lighting.color);
    let brightness = lighting.brightness;
    match lighting.effect {
        Effect::Solid => format!("Solid {color}, {brightness}%"),
        Effect::Breathe => format!("Breathe {color}, {brightness}%, {seconds:.1} s cycle"),
        Effect::Spectrum => format!("Spectrum, {brightness}%, {seconds:.1} s cycle"),
    }
}

/// Tenths of a second, as every text about the cycle shows them.
fn tenths(period_ms: u32) -> u32 {
    period_ms.saturating_add(50) / 100
}

/// Spinner for running work. It is left out when motion is reduced, because every
/// spinner has a text beside it.
pub(crate) fn spinner(ui: &mut Ui) {
    if !LightingEditor::reduced(ui) {
        ui.spinner();
    }
}

fn reduce_motion(ctx: &egui::Context, reduced: bool) {
    let default = Style::default();
    ctx.all_styles_mut(|style| {
        if reduced {
            style.animation_time = 0.0;
            style.scroll_animation = ScrollAnimation::none();
            style.visuals.text_cursor.blink = false;
        } else {
            style.animation_time = default.animation_time;
            style.scroll_animation = default.scroll_animation;
            style.visuals.text_cursor.blink = default.visuals.text_cursor.blink;
        }
    });
}

/// One cycle from left to right.
fn cycle_picture(lighting: Lighting, rect: Rect) -> Shape {
    let mut mesh = Mesh::default();
    for column in 0..=COLUMNS {
        let elapsed = u64::from(lighting.period_ms) * u64::from(column) / u64::from(COLUMNS);
        let color = rgb(lighting.sample(elapsed));
        let x = rect.left() + rect.width() * f32::from(column) / f32::from(COLUMNS);
        mesh.colored_vertex(egui::pos2(x, rect.top()), color);
        mesh.colored_vertex(egui::pos2(x, rect.bottom()), color);
        if column > 0 {
            let right = u32::from(column) * 2;
            mesh.add_triangle(right - 2, right - 1, right);
            mesh.add_triangle(right - 1, right, right + 1);
        }
    }
    Shape::mesh(mesh)
}

/// One named control. The names line up in a column.
fn row(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui, Id)) {
    ui.horizontal(|ui| {
        let size = egui::vec2(LABEL_WIDTH, ui.spacing().interact_size.y);
        let label = ui
            .allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_width(LABEL_WIDTH);
                ui.label(name)
            })
            .inner;
        add(ui, label.id);
    });
}

/// Width of the controls beside the names, from the start of a row.
fn column_width(ui: &Ui) -> f32 {
    ui.available_width().min(COLUMN_WIDTH)
}

pub(crate) fn hex_field_id() -> Id {
    Id::new("lighting-hex")
}

fn rgb([red, green, blue]: [u8; 3]) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

fn hex([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

/// Six hex digits, with or without `#`.
fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let [_, red, green, blue] = u32::from_str_radix(digits, 16).ok()?.to_be_bytes();
    Some([red, green, blue])
}

#[cfg(test)]
mod tests {
    use eframe::egui::{
        self, CentralPanel, Event, Frame, Key, Modifiers, Pos2, RawInput, Rect, Vec2,
    };
    use openrustygb_domain::{Effect, Lighting};

    use super::{LightingEditor, PRESETS, describe, hex_field_id, parse_hex, reduce_motion, rgb};

    /// Draw the editor alone in a column. Returns the area that the controls take.
    fn draw(
        ctx: &egui::Context,
        editor: &mut LightingEditor,
        size: Vec2,
        events: Vec<Event>,
    ) -> Rect {
        let mut used = Rect::NOTHING;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..RawInput::default()
        };
        let _ = ctx.run(input, |ctx| {
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                editor.show_swatch(ui, 24.0);
                used = ui.scope(|ui| editor.show_controls(ui)).response.rect;
            });
        });
        used
    }

    fn key(key: Key, modifiers: Modifiers) -> Vec<Event> {
        [true, false]
            .map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            })
            .to_vec()
    }

    #[test]
    fn rows_stay_inside_the_column() {
        for effect in [Effect::Solid, Effect::Breathe, Effect::Spectrum] {
            for width in [300.0, 364.0, 380.0, 450.0, 760.0] {
                for height in [320.0, 670.0] {
                    let ctx = egui::Context::default();
                    let mut editor = LightingEditor::new(Lighting {
                        effect,
                        ..Lighting::default()
                    });
                    let size = Vec2::new(width, height);
                    draw(&ctx, &mut editor, size, Vec::new());
                    let used = draw(&ctx, &mut editor, size, Vec::new());
                    assert!(used.right() <= width + 0.5, "{effect:?} {size:?} {used:?}");
                }
            }
        }
    }

    #[test]
    fn arrow_keys_on_the_picker_step_through_the_presets() {
        for height in [320.0, 670.0] {
            let ctx = egui::Context::default();
            let size = Vec2::new(420.0, height);
            let mut editor = LightingEditor::new(Lighting::solid([1, 2, 3]));
            draw(&ctx, &mut editor, size, Vec::new());
            ctx.memory_mut(|memory| memory.request_focus(hex_field_id()));
            draw(&ctx, &mut editor, size, Vec::new());
            draw(&ctx, &mut editor, size, key(Key::Tab, Modifiers::SHIFT));
            // The picker holds on to the arrow keys from its second frame with the focus.
            for _ in 0..2 {
                draw(&ctx, &mut editor, size, Vec::new());
            }

            let right = || key(Key::ArrowRight, Modifiers::NONE);
            for (_, color) in PRESETS.iter().chain(&PRESETS[..1]) {
                draw(&ctx, &mut editor, size, right());
                assert_eq!(editor.lighting.color, *color);
            }
            draw(
                &ctx,
                &mut editor,
                size,
                key(Key::ArrowLeft, Modifiers::NONE),
            );
            assert_eq!(editor.lighting.color, PRESETS[PRESETS.len() - 1].1);
            draw(&ctx, &mut editor, size, Vec::new());
            assert!(!editor.hex_unfinished());
        }
    }

    #[test]
    fn live_color_moves_with_the_swatch_and_rests_at_the_start() {
        let ctx = egui::Context::default();
        let size = Vec2::new(420.0, 670.0);
        let mut editor = LightingEditor::new(Lighting {
            effect: Effect::Spectrum,
            ..Lighting::default()
        });
        for _ in 0..30 {
            draw(&ctx, &mut editor, size, Vec::new());
        }
        assert_ne!(editor.live_color(), rgb(editor.lighting.sample(0)));
        reduce_motion(&ctx, true);
        for _ in 0..30 {
            draw(&ctx, &mut editor, size, Vec::new());
            assert_eq!(editor.live_color(), rgb(editor.lighting.sample(0)));
        }
    }

    #[test]
    fn hex_needs_exactly_six_digits() {
        assert_eq!(parse_hex(" #0080ff "), Some([0, 128, 255]));
        assert_eq!(parse_hex("0080FF"), Some([0, 128, 255]));
        for text in [
            "", "#", "#FFF", "#0080F", "#0080FF0", "+080FF", "##080FF", "#00é0F",
        ] {
            assert_eq!(parse_hex(text), None, "{text:?}");
        }
    }

    #[test]
    fn description_names_only_what_the_effect_uses() {
        let mut lighting = Lighting::solid([255, 0, 0]);
        assert_eq!(describe(lighting), "Solid #FF0000, 100%");
        lighting.effect = Effect::Breathe;
        assert_eq!(describe(lighting), "Breathe #FF0000, 100%, 2.0 s cycle");
        lighting.effect = Effect::Spectrum;
        assert_eq!(describe(lighting), "Spectrum, 100%, 2.0 s cycle");
    }
}
