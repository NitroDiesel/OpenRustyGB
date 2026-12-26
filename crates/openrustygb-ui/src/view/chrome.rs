//! Desktop navigation and canvas. Compact windows keep the same editor and actions.

use eframe::egui::{
    self, Align, Align2, Button, Color32, FontId, Frame, Layout, Margin, Painter, Pos2, Rect,
    RichText, Sense, SidePanel, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType, vec2,
};

use super::{RefreshState, ShellView, Tab, WINDOW_TITLE};

const fn rgb(hex: u32) -> Color32 {
    let [_, r, g, b] = hex.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

pub(super) fn theme(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        let pair = |dark, light| rgb(if v.dark_mode { dark } else { light });
        let text = pair(0xe9_ed_f5, 0x17_22_33);
        let quiet = pair(0xb2_bb_cd, 0x45_55_6b);
        let edge = pair(0x33_3b_4c, 0xd0_d7_e0);
        let hover = pair(0x37_43_58, 0xdc_e5_ee);
        let active = pair(0x20_43_3f, 0xc9_ee_e6);
        v.panel_fill = pair(0x11_14_1b, 0xf3_f6_f9);
        v.window_fill = pair(0x19_1d_26, 0xff_ff_ff);
        v.extreme_bg_color = pair(0x0f_13_1b, 0xff_ff_ff);
        v.faint_bg_color = pair(0x1d_23_30, 0xe9_ee_f4);
        v.hyperlink_color = pair(0x73_e6_cb, 0x00_66_55);
        v.selection.bg_fill = active;
        v.selection.stroke = Stroke::new(1.5_f32, pair(0x50_e3_c2, 0x00_66_55));
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, edge);
        v.widgets.noninteractive.fg_stroke.color = quiet;
        v.widgets.inactive.weak_bg_fill = pair(0x29_31_41, 0xe4_ea_f2);
        v.widgets.inactive.bg_fill = pair(0x47_53_68, 0x91_a0_b6);
        v.widgets.inactive.fg_stroke.color = text;
        v.widgets.hovered.weak_bg_fill = hover;
        v.widgets.hovered.fg_stroke.color = text;
        v.widgets.hovered.bg_stroke = v.selection.stroke;
        v.widgets.active.weak_bg_fill = active;
        v.widgets.active.fg_stroke.color = text;
        v.widgets.active.bg_stroke = v.selection.stroke;
        v.window_stroke = Stroke::new(1.0_f32, edge);
        for widget in [
            &mut v.widgets.inactive,
            &mut v.widgets.active,
            &mut v.widgets.hovered,
        ] {
            widget.corner_radius = 6.into();
        }
    });
}

pub(super) fn accent(ui: &Ui) -> Color32 {
    ui.visuals().selection.stroke.color
}

pub(super) fn on_accent(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        rgb(0x09_28_21)
    } else {
        Color32::WHITE
    }
}

fn mark(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
    for (x, height, color) in [
        (4., 10., 0x7c_91_ff),
        (13., 22., 0x36_c9_b1),
        (22., 15., 0xf4_76_aa),
    ] {
        let c = r.left_center() + vec2(x, 0.);
        ui.painter()
            .rect_filled(Rect::from_center_size(c, vec2(6., height)), 3, rgb(color));
    }
}

fn icon(p: &Painter, tab: Tab, center: Pos2, color: Color32) {
    let s = Stroke::new(1.6_f32, color);
    let at = |x, y| center + vec2(x, y);
    let line = |a, b| {
        p.line_segment([a, b], s);
    };
    match tab {
        Tab::Lighting => {
            p.circle_stroke(center, 4., s);
            for d in [
                vec2(1., 0.),
                vec2(0., 1.),
                vec2(0.707, 0.707),
                vec2(0.707, -0.707),
            ] {
                for sign in [-1., 1.] {
                    line(center + d * (6.5 * sign), center + d * (9. * sign));
                }
            }
        }
        Tab::Profiles => {
            for (y, x) in [(-6., -2.), (0., 4.), (6., -4.)] {
                line(at(-8., y), at(x - 2., y));
                line(at(x + 2., y), at(8., y));
                p.circle_stroke(at(x, y), 2., s);
            }
        }
        Tab::Devices => {
            p.rect_stroke(
                Rect::from_center_size(center, vec2(13., 18.)),
                6,
                s,
                StrokeKind::Middle,
            );
            line(at(0., -5.), at(0., -1.));
        }
        Tab::Plugins => {
            for x in [-5., 5.] {
                for y in [-5., 5.] {
                    p.rect_stroke(
                        Rect::from_center_size(at(x, y), vec2(6., 6.)),
                        1,
                        s,
                        StrokeKind::Middle,
                    );
                }
            }
        }
        Tab::Report => {
            p.rect_stroke(
                Rect::from_center_size(center, vec2(14., 18.)),
                2,
                s,
                StrokeKind::Middle,
            );
            for y in [-4., 0., 4.] {
                line(at(-3.5, y), at(if y > 0. { 1. } else { 3.5 }, y));
            }
        }
    }
}

fn nav_item(ui: &mut Ui, current: &mut Tab, tab: Tab, title: &str, count: Option<usize>) {
    let active = *current == tab;
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, active, title));
    if response.clicked() {
        *current = tab;
    }
    if active || response.hovered() {
        ui.painter().rect_filled(
            r,
            8,
            if active {
                ui.visuals().selection.bg_fill
            } else {
                ui.visuals().widgets.hovered.weak_bg_fill
            },
        );
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(r, 8, ui.visuals().selection.stroke, StrokeKind::Inside);
    }
    let fg = if active {
        accent(ui)
    } else {
        ui.visuals().text_color()
    };
    icon(ui.painter(), tab, r.left_center() + vec2(21., 0.), fg);
    ui.painter().text(
        r.left_center() + vec2(42., 0.),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(15.),
        fg,
    );
    if let Some(n) = count {
        ui.painter().text(
            r.right_center() - vec2(13., 0.),
            Align2::RIGHT_CENTER,
            n.to_string(),
            FontId::monospace(13.),
            fg,
        );
    }
}

impl ShellView {
    pub(super) fn sidebar(&mut self, ctx: &egui::Context) {
        SidePanel::left("navigation")
            .exact_width(192.)
            .resizable(false)
            .frame(
                Frame::NONE
                    .fill(ctx.style().visuals.window_fill)
                    .inner_margin(Margin::symmetric(13, 21)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    mark(ui);
                    ui.label(RichText::new(WINDOW_TITLE).strong().size(19.));
                });
                ui.add_space(27.);
                let before = self.tab;
                if self.wheel_preview.is_some() || self.profiles.is_some() {
                    nav_item(ui, &mut self.tab, Tab::Lighting, "Lighting", None);
                }
                if self.profiles.is_some() {
                    nav_item(ui, &mut self.tab, Tab::Profiles, "Profiles", None);
                }
                nav_item(
                    ui,
                    &mut self.tab,
                    Tab::Devices,
                    "Devices",
                    (!self.model.inventory_failed).then_some(self.devices.len()),
                );
                nav_item(
                    ui,
                    &mut self.tab,
                    Tab::Plugins,
                    "Plugins",
                    Some(self.model.plugins.len()),
                );
                nav_item(ui, &mut self.tab, Tab::Report, "Report", None);
                if before != self.tab {
                    self.notice.clear();
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.add_space(3.);
                    let dark = ui.visuals().dark_mode;
                    if ui
                        .add_sized(
                            [ui.available_width(), 32.],
                            Button::new(if dark {
                                "Use light theme"
                            } else {
                                "Use dark theme"
                            }),
                        )
                        .clicked()
                    {
                        ctx.set_theme(if dark {
                            egui::Theme::Light
                        } else {
                            egui::Theme::Dark
                        });
                    }
                });
            });
    }

    pub(super) fn workspace(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(Margin::symmetric(24, 20)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().interact_size.y = 30.;
                ui.spacing_mut().item_spacing = vec2(9., 9.);
                ui.style_mut()
                    .text_styles
                    .insert(egui::TextStyle::Body, FontId::proportional(14.));
                ui.style_mut()
                    .text_styles
                    .insert(egui::TextStyle::Button, FontId::proportional(14.));
                ui.horizontal(|ui| {
                    let title = match self.tab {
                        Tab::Lighting => "Lighting",
                        Tab::Profiles => "Profiles",
                        Tab::Devices => "HID products",
                        Tab::Plugins => "Plugins",
                        Tab::Report => "Device report",
                    };
                    ui.label(RichText::new(title).size(27.).strong());
                    if self.source.is_some() && self.tab == Tab::Lighting {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !self.previewing()
                                        && !matches!(self.refresh, RefreshState::Running(_)),
                                    Button::new("Refresh devices  ·  F5"),
                                )
                                .clicked()
                            {
                                self.start_refresh(ctx);
                            }
                        });
                    }
                });
                ui.add_space(8.);
                if !self.notice.is_empty() {
                    ui.label(&self.notice);
                }
                match self.tab {
                    Tab::Lighting => self.lighting_workspace(ui),
                    Tab::Profiles => self.show_profiles(ui),
                    Tab::Devices => self.show_devices(ui),
                    Tab::Plugins => self.show_plugins(ui),
                    Tab::Report => self.show_report(ui),
                }
            });
    }

    fn wheel_status(&self) -> (&'static str, bool) {
        if self.previewing() {
            ("Preview running", true)
        } else if matches!(self.refresh, RefreshState::Running(_)) {
            ("Checking devices", false)
        } else if self.model.inventory_failed {
            ("Device check failed", false)
        } else if !self.model.wheel_available {
            ("No matching wheel", false)
        } else if matches!(self.preview, super::PreviewState::Failed(_)) {
            ("Preview failed", false)
        } else if self.can_preview() {
            ("Ready to preview", true)
        } else {
            ("Haste 2 detected", false)
        }
    }

    fn lighting_workspace(&mut self, ui: &mut Ui) {
        let height = ui.available_height();
        egui::ScrollArea::vertical()
            .id_salt("lighting-wide")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let width = ui.available_width();
                let controls = (width * 0.56).clamp(408., 510.);
                let left = width - controls - 16.;
                let card = Frame::NONE
                    .fill(ui.visuals().window_fill)
                    .inner_margin(18)
                    .corner_radius(14);
                let h = (height - 42.).max(392.);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.;
                    // Reserve the artwork first, then paint it using the edited color of this frame.
                    let mut art = Rect::NOTHING;
                    let online = self.model.wheel_available && !self.model.inventory_failed;
                    let picture = self.artwork.picture(ui.ctx(), online);
                    card.show(ui, |ui| {
                        ui.set_width(left - 36.);
                        ui.vertical(|ui| {
                            ui.set_min_height(h);
                            ui.spacing_mut().item_spacing.x = 8.;
                            ui.label(
                                RichText::new(if online {
                                    "HyperX Pulsefire Haste 2"
                                } else {
                                    "Wheel simulator"
                                })
                                .strong()
                                .size(18.),
                            );
                            self.artwork.caption(ui, picture.is_some());
                            let size = vec2(ui.available_width(), (h - 100.).max(220.));
                            art = ui.allocate_exact_size(size, Sense::hover()).0;
                            ui.vertical_centered(|ui| {
                                let (state, active) = self.wheel_status();
                                ui.label(RichText::new(state).color(if active {
                                    accent(ui)
                                } else {
                                    ui.visuals().text_color()
                                }));
                            });
                        });
                    });
                    card.show(ui, |ui| {
                        ui.set_width(controls - 36.);
                        ui.vertical(|ui| {
                            ui.set_min_height(h);
                            ui.spacing_mut().item_spacing.x = 8.;
                            ui.label(RichText::new("Wheel lighting").size(18.).strong());
                            self.editor.show_swatch(ui, 24.);
                            ui.add_space(5.);
                            ui.add_enabled_ui(!self.previewing(), |ui| {
                                self.editor.show_controls(ui);
                            });
                            ui.add_space(6.);
                            ui.horizontal_wrapped(|ui| {
                                self.show_preview_button(ui);
                                self.show_save_link(ui);
                            });
                            self.show_hint(ui);
                            if let Some(profiles) = &mut self.profiles {
                                profiles.show_current(ui, self.editor.lighting);
                            }
                        });
                    });
                    let color = self.editor.live_color();
                    if ui.is_rect_visible(art) {
                        self.editor.request_animation(ui);
                    }
                    super::mouse::draw(ui, art, picture, color);
                });
                self.reveal_focus(ui);
            });
    }
}
