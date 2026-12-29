//! The supporting pages. They stand directly in the room, without boxes around their parts.
use super::{
    Desktop, Effect, Field, Lighting, Palette, Tab, clean_text, kit, scene, shell_lines, values,
};
use gpui::{
    AnyElement, ClipboardItem, Context, Div, ExternalPaths, ObjectFit, PathPromptOptions, Role,
    Stateful, Window, canvas, div, img, prelude::*, px, rgb,
};
use kit::{ROUND, button, heading, masthead, note};
use openrustygb_domain::validate_profile_name;
use scene::Plan;

const COPIED: &str = "Copied to the clipboard.";

fn row() -> Div {
    div().flex().items_center().gap(px(12.)).w_full()
}

/// Rows of text with a fine line between them.
fn lines(p: Palette, items: impl IntoIterator<Item = AnyElement>) -> Div {
    div()
        .flex()
        .flex_col()
        .children(items.into_iter().map(|item| {
            div()
                .py(px(11.))
                .border_b_1()
                .border_color(rgb(p.line))
                .child(item)
        }))
}

/// Says what belongs in an empty place and how it gets there.
fn empty(title: &'static str, about: &'static str, p: Palette) -> Div {
    div()
        .py(px(20.))
        .child(heading(title))
        .child(note(about, p).mt(px(4.)).max_w(px(420.)))
}

/// Name of a field above it.
fn label(text: &'static str) -> Div {
    div().text_size(px(13.)).line_height(px(18.)).child(text)
}

impl Desktop {
    pub(super) fn content(
        &mut self,
        plan: Plan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let page = match self.tab {
            Tab::Devices | Tab::Performance | Tab::Buttons => return self.gear(plan, window, cx),
            Tab::Lighting => return self.studio(plan, window, cx),
            Tab::Profiles => self.library(plan, window, cx),
            Tab::Plugins => self.plugins_page(window, cx),
            Tab::Report => self.report_page(cx),
            Tab::Inventory => self.devices_page(window, cx),
        };
        div()
            .id(("page", self.tab as usize))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(plan.margin))
            .pt(px(26.))
            .pb(px(32.))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(page)
            .into_any_element()
    }

    pub(super) fn savable(&self) -> bool {
        let name = &self.fields.name;
        !self.busy()
            && !self.comparing()
            && !self.fields.unfinished()
            && self.profile_draft().is_valid()
            && validate_profile_name(name).is_ok()
            && !self.catalog.taken(name)
    }

    /// The lighting in the editor at the left, and the saved ones at the right.
    fn library(&mut self, plan: Plan, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        let draft = self.draft_form(window, cx);
        let saved = self.saved_list(window, cx);
        let roomy = plan.width >= 1000.;
        div()
            .child(masthead(
                "Profiles",
                if self.simulated() {
                    "Profiles stay in memory until you close this preview."
                } else {
                    "Saved on this computer. Loading a profile changes the editor only."
                },
                p,
            ))
            .child(
                div()
                    .mt(px(28.))
                    .flex()
                    .items_start()
                    .gap(px(if roomy { 64. } else { 36. }))
                    .child(draft.flex_none().w(px(if roomy { 440. } else { 372. })))
                    .child(saved.flex_1().min_w_0()),
            )
    }

    fn draft_form(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        let save = self.savable();
        let changed = self.lighting != self.baseline || self.setup != self.setup_baseline;
        let title = match (&self.current, changed, self.look_name()) {
            (Some(name), false, _) => clean_text(name),
            (_, _, Some(name)) => name.to_owned(),
            (Some(name), true, _) => format!("{} (edited)", clean_text(name)),
            _ => "New profile".to_owned(),
        };
        let lighting = self.lighting;
        // One whole cycle, like the band on the lighting page.
        let cycle = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                scene::ribbon(window, bounds, lighting, lighting.period_ms, 48, ROUND);
            },
        );
        let issue = if self.fields.name.is_empty() {
            None
        } else if self.catalog.taken(&self.fields.name) {
            Some("Name already taken. Choose a new name to keep both profiles.")
        } else {
            validate_profile_name(&self.fields.name).err()
        };
        let helper = issue.unwrap_or("Up to 64 letters, numbers, spaces, hyphens or underscores.");
        let field = self.field(Field::Name, "Profile name", window, cx);
        div()
            .child(div().h(px(72.)).child(cycle.size_full()))
            .child(kit::display(24.).mt(px(14.)).truncate().child(title))
            .child(note(describe(lighting), p))
            .child(self.profile_scope(cx))
            .child(
                row()
                    .mt(px(14.))
                    .child(
                        button("edit-lighting", "Edit lighting", false, true, p)
                            .on_click(cx.listener(|ui, _, w, cx| ui.go(Tab::Lighting, w, cx))),
                    )
                    .when(changed, |row| {
                        row.child(button("revert", "Revert", false, !self.busy(), p).on_click(
                            cx.listener(|ui, _, _, cx| {
                                if !ui.busy() {
                                    ui.setup = ui.setup_baseline;
                                    ui.revert(cx);
                                }
                            }),
                        ))
                    }),
            )
            .child(label("Save as a new profile").mt(px(32.)))
            .child(
                row()
                    .mt(px(6.))
                    .child(div().flex_1().min_w_0().child(field))
                    .child(
                        button("save-new", "Save", true, save, p)
                            .on_click(cx.listener(|ui, _, _, cx| ui.save(cx))),
                    ),
            )
            .child(
                note(helper, p)
                    .mt(px(6.))
                    .when(issue.is_some(), |helper| helper.text_color(rgb(p.text))),
            )
    }

    fn profile_scope(&self, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let full = self.include_mouse;
        let toggle = kit::segments(
            "profile-scope",
            "Save with profile",
            usize::from(!full),
            144.,
            p,
            self.reduced,
        )
        .children([(true, "Mouse + lighting"), (false, "Lighting only")].map(
            |(mouse, title)| {
                kit::segment(title, title, full == mouse, 144., p)
                    .child(title)
                    .on_click(cx.listener(move |ui, _, _, cx| {
                        ui.include_mouse = mouse;
                        cx.notify();
                    }))
            },
        ));
        let detail = if full {
            format!(
                "Haste 2   ·   {} DPI   ·   {} Hz   ·   6 buttons",
                self.setup.dpi(),
                self.setup.rate
            )
        } else {
            "Loading keeps the current DPI and button assignments.".into()
        };
        div()
            .mt(px(16.))
            .child(toggle)
            .child(note(detail, p).mt(px(7.)))
    }

    fn saved_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        let idle = !self.busy();
        let filter = self.field(Field::ProfileFilter, "Find a profile", window, cx);
        let head = row().child(div().flex_1().min_w_0().child(filter)).child(
            button("reload", "Reload", false, idle, p)
                .on_click(cx.listener(|ui, _, _, cx| ui.reload(cx))),
        );
        let mut list = div().child(head.mb(px(8.)));
        if self.names.is_empty() && idle {
            list = list.child(empty(
                "No profiles yet",
                "Give your setup a name and save it here.",
                p,
            ));
        }
        if self.catalog.visible().is_empty() && !self.names.is_empty() {
            list = list.child(empty("No matching profiles", "Try part of the name.", p));
        }
        for &i in self.catalog.visible() {
            list = list.child(self.profile_row(i, cx));
        }
        self.with_page_controls(list, cx)
    }

    fn profile_row(&self, i: usize, cx: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let idle = !self.busy();
        let name = &self.names[i];
        let shown = clean_text(name);
        let sample = self.catalog.samples.get(name).copied();
        let active =
            self.current.as_ref() == Some(name) && sample.flatten() == Some(self.profile_draft());
        let thumbnail = sample.flatten().map(|profile| {
            let light = profile.lighting;
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    scene::ribbon(window, bounds, light, light.period_ms, 24, ROUND);
                },
            )
            .size_full()
        });
        let detail = match sample {
            Some(Some(profile)) => match profile.mouse {
                Some(mouse) => format!(
                    "{} DPI   {} Hz   {}",
                    mouse.dpi(),
                    mouse.rate,
                    effect_summary(profile.lighting)
                ),
                None => effect_summary(profile.lighting),
            },
            Some(None) => "Unavailable".to_owned(),
            None => "Reading…".to_owned(),
        };
        let name = name.clone();
        row()
            .id(("saved", i))
            .role(Role::Button)
            .aria_label(format!("Load {shown}, {detail}"))
            .h(px(58.))
            .px(px(12.))
            .rounded(px(ROUND))
            .border_1()
            .border_color(gpui::transparent_black())
            .when(active, |row| row.bg(rgb(p.text).opacity(0.08)))
            .child(
                div()
                    .w(px(68.))
                    .h(px(30.))
                    .flex_none()
                    .rounded(px(ROUND))
                    .bg(rgb(p.text).opacity(0.08))
                    .children(thumbnail),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(kit::display(17.).truncate().child(shown))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .truncate()
                            .text_color(rgb(p.muted))
                            .child(detail),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(13.))
                    .when(!active, |state| state.text_color(rgb(p.muted)))
                    .child(if active { "Current" } else { "Load" }),
            )
            .when(idle, |row| {
                row.tab_index(0)
                    .cursor_pointer()
                    .when(!active, |row| row.hover(|s| s.bg(rgb(p.text).opacity(0.1))))
                    .focus_visible(|s| s.border_color(rgb(p.text)))
                    .on_click(cx.listener(move |ui, _, _, cx| ui.load(name.clone(), cx)))
            })
    }

    fn with_page_controls(&self, mut list: Div, cx: &Context<Self>) -> Div {
        let p = self.palette();
        let (page, pages) = self.catalog.position();
        if pages > 1 {
            list = list.child(
                row()
                    .mt(px(10.))
                    .child(
                        button("previous-page", "Previous", false, page > 1, p).on_click(
                            cx.listener(move |ui, _, _, cx| ui.change_page(page - 1, cx)),
                        ),
                    )
                    .child(note(format!("{page} / {pages}"), p).flex_1().text_center())
                    .child(
                        button("next-page", "Next", false, page < pages, p).on_click(
                            cx.listener(move |ui, _, _, cx| ui.change_page(page + 1, cx)),
                        ),
                    ),
            );
        }
        list
    }

    fn devices_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        use super::InventoryView::{Catalog, Input, Layouts, List};
        const WIDTH: f32 = 100.;
        let p = self.palette();
        let view = self.inventory;
        let views = kit::segments(
            "device-views",
            "View",
            view as usize,
            WIDTH,
            p,
            self.reduced,
        )
        .children(
            [
                (List, "Device list"),
                (Layouts, "Layouts"),
                (Input, "Input check"),
                (Catalog, "Catalog"),
            ]
            .map(|(section, name)| {
                kit::segment(name, name, section == view, WIDTH, p)
                    .child(name)
                    .on_click(cx.listener(move |ui, _, window, cx| {
                        ui.inventory = section;
                        ui.input.reset();
                        window.focus(&ui.focus, cx);
                        cx.notify();
                    }))
            }),
        );
        let (title, about) = match view {
            Catalog => (
                "Hardware catalog",
                "Offline registrations. Controls and hardware tests vary by model.",
            ),
            Layouts => (
                "Layout explorer",
                "Offline. This view never reads or changes a device.",
            ),
            List if self.simulated() => (
                "Inventory",
                "Example device only. Hardware discovery is off.",
            ),
            List => (
                "Inventory",
                "HID products from a read-only check. Not every product supports lighting.",
            ),
            Input => (
                "Input check",
                "Test the keyboard and mouse events this window receives.",
            ),
        };
        let page = div().child(masthead(title, about, p).child(views));
        let body = match view {
            Catalog => self.hardware_catalog(window, cx),
            Layouts => div().child(self.explorer(window, cx)),
            List => self.device_list(window, cx),
            Input => self.input_check(window, cx),
        };
        page.child(body.mt(px(24.)))
    }

    fn hardware_catalog(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        const PAGE: usize = 20;
        let p = self.palette();
        let field = self.field(Field::Search, "Find a model, driver or ID", window, cx);
        let matches = openrustygb_domain::hardware::search(&self.fields.search).collect::<Vec<_>>();
        let count = matches.len();
        let pages = count.div_ceil(PAGE).max(1);
        let page = self.hardware_page.min(pages - 1);
        let controls = row()
            .child(div().flex_1().min_w_0().child(field))
            .child(note(format!("{count} matches"), p))
            .child(
                button("hardware-prev", "Previous", false, page > 0, p).on_click(cx.listener(
                    move |ui, _, _, cx| {
                        ui.hardware_page = page.saturating_sub(1);
                        cx.notify();
                    },
                )),
            )
            .child(kit::numbers(14.).child(format!("{} / {pages}", page + 1)))
            .child(
                button("hardware-next", "Next", false, page + 1 < pages, p).on_click(cx.listener(
                    move |ui, _, _, cx| {
                        ui.hardware_page = (page + 1).min(pages - 1);
                        cx.notify();
                    },
                )),
            );
        let rows = matches
            .into_iter()
            .skip(page * PAGE)
            .take(PAGE)
            .map(|entry| {
                let ids = if entry.ids == "-" { "" } else { entry.ids };
                let detail = if entry.selectors == "-" {
                    ""
                } else {
                    entry.selectors
                };
                row()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(kit::display(16.).child(entry.name))
                            .child(note(
                                if entry.restriction().is_empty() {
                                    entry.driver.to_owned()
                                } else {
                                    format!("{}  ·  {}", entry.driver, entry.restriction())
                                },
                                p,
                            )),
                    )
                    .when(entry.condition != "-", |v| {
                        v.child(note(entry.condition, p))
                    })
                    .child(note(entry.transport, p))
                    .child(
                        div()
                            .w(px(196.))
                            .text_right()
                            .child(kit::numbers(14.).child(ids))
                            .child(note(detail, p)),
                    )
                    .into_any_element()
            });
        div()
            .child(controls)
            .when(count == 0, |view| {
                view.child(empty(
                    "No matching registrations",
                    "Try a shorter model name or the vendor ID on its own.",
                    p,
                ))
            })
            .child(lines(p, rows).mt(px(8.)))
    }

    fn device_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        let field = self.field(Field::Search, "Filter by name or USB ID", window, cx);
        let products = self
            .model
            .devices
            .iter()
            .map(|n| clean_text(n))
            .collect::<Vec<_>>();
        let visible = values::matching(&products, &self.fields.search)
            .into_iter()
            .map(|i| products[i].clone())
            .collect::<Vec<_>>();
        let copy = visible.join("\n");
        let mut list = div().flex_1().min_w_0().child(
            row()
                .child(div().flex_1().min_w_0().child(field))
                .child(self.copy_button("copy-list", "Copy list", copy, false, cx)),
        );
        if self.model.inventory_failed {
            list = list.child(empty(
                "Device check failed",
                "Any results shown are from the previous check. Refresh to try again.",
                p,
            ));
        } else if products.is_empty() {
            list = list.child(empty(
                "No devices listed",
                "Connect a device, then refresh.",
                p,
            ));
        } else if visible.is_empty() {
            list = list.child(empty(
                "No matches",
                "Try a shorter part of the name or USB ID.",
                p,
            ));
        }
        let rows = visible.into_iter().map(|product| {
            // The USB ID stands apart from the name, which leads.
            let (name, id) = match product
                .rsplit_once("  ")
                .or_else(|| product.strip_suffix(')').and_then(|t| t.rsplit_once(" (")))
            {
                Some((name, id)) => (name.to_owned(), id.to_owned()),
                None => (product, String::new()),
            };
            row()
                .child(div().flex_1().min_w_0().child(name))
                .child(
                    kit::numbers(13.)
                        .flex_none()
                        .text_color(rgb(p.muted))
                        .child(id),
                )
                .into_any_element()
        });
        list = list.child(lines(p, rows).mt(px(8.)));
        div()
            .flex()
            .items_start()
            .gap(px(48.))
            .child(list)
            .children(self.matched_mouse(cx))
    }

    /// The one product with a preview, as a whole. Its picture is optional.
    fn matched_mouse(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.model.wheel_available || self.model.inventory_failed {
            return None;
        }
        let picture = self.picture(usize::from(self.studio.white_shell()), cx);
        let p = self.palette();
        let state = if self.simulated() {
            "Simulated"
        } else {
            "Wheel lighting"
        };
        Some(
            div()
                .flex_none()
                .w(px(240.))
                .flex()
                .flex_col()
                .items_center()
                .children(picture.map(|picture| {
                    img(picture)
                        .w(px(196.))
                        .h(px(340.))
                        .object_fit(ObjectFit::Contain)
                }))
                .child(heading("Pulsefire Haste 2").mt(px(14.)))
                .child(note(state, p))
                .child(
                    button("edit-lighting", "Edit lighting", true, true, p)
                        .mt(px(12.))
                        .on_click(cx.listener(|ui, _, w, cx| ui.go(Tab::Lighting, w, cx))),
                ),
        )
    }

    /// Its name confirms the copy until another message comes.
    fn copy_button(
        &self,
        id: &'static str,
        name: &'static str,
        text: String,
        strong: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let label = if self.status == COPIED {
            "Copied"
        } else {
            name
        };
        button(id, label, strong, !text.is_empty(), self.palette())
            .min_w(px(104.))
            .on_click(cx.listener(move |ui, _, _, cx| ui.copy(text.clone(), cx)))
    }

    fn copy(&mut self, text: String, cx: &mut Context<Self>) {
        if text.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.status = COPIED.into();
        cx.notify();
    }

    fn report_page(&self, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        let report = shell_lines(&self.model);
        let copy = report.join("\n");
        let rows = report.into_iter().map(IntoElement::into_any_element);
        div()
            .child(
                masthead("Report", "Plain text to read or copy.", p).child(self.copy_button(
                    "copy-report",
                    "Copy report",
                    copy,
                    true,
                    cx,
                )),
            )
            .child(lines(p, rows).mt(px(20.)).max_w(px(760.)))
    }

    fn plugins_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette();
        let field = self.field(Field::Path, "Path to plugin folder", window, cx);
        let path = values::folder_from_input(&self.fields.path);
        let idle = !self.busy();
        let scan = path.is_some() && idle;
        // The whole window takes a folder. This place shows where.
        let drop =
            div()
                .p(px(14.))
                .rounded(px(ROUND + 3.))
                .border_1()
                .border_dashed()
                .border_color(rgb(p.muted))
                .drag_over::<ExternalPaths>(move |style, _, _, _| {
                    style
                        .border_color(rgb(p.accent))
                        .bg(rgb(p.accent).opacity(0.12))
                })
                .child(note(
                    "Drop a plugin folder here or choose one to check its manifests.",
                    p,
                ))
                .child(
                    row()
                        .mt(px(8.))
                        .child(div().min_w_0().flex_1().child(field))
                        .child(
                            button("browse", "Browse…", false, idle, p)
                                .on_click(cx.listener(|ui, _, _, cx| ui.browse(cx))),
                        )
                        .child(button("scan", "Check folder", true, scan, p).on_click(
                            cx.listener(move |ui, _, _, cx| {
                                if let Some(path) = path.clone() {
                                    ui.scan(path, cx);
                                }
                            }),
                        )),
                );
        let accepted = self
            .model
            .plugins
            .iter()
            .enumerate()
            .map(|(index, plugin)| {
                row()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(kit::display(16.).truncate().child(clean_text(&plugin.name)))
                            .child(note(clean_text(&plugin.description), p).truncate()),
                    )
                    .when_some(plugin.effect.as_ref(), |row, source| {
                        row.child(
                            note(clean_text(source.filename()), p)
                                .max_w(px(176.))
                                .truncate(),
                        )
                    })
                    .child(
                        kit::numbers(13.)
                            .flex_none()
                            .text_color(rgb(p.muted))
                            .child(clean_text(&plugin.version)),
                    )
                    .child(if plugin.effect.is_some() {
                        kit::press(
                            ("render-effect", index),
                            format!("Render {} on screen", clean_text(&plugin.name)),
                            false,
                            idle,
                            p,
                        )
                        .child("Render")
                        .on_click(cx.listener(move |ui, _, _, cx| ui.render_effect(index, cx)))
                        .into_any_element()
                    } else {
                        note("Metadata", p).into_any_element()
                    })
                    .into_any_element()
            });
        let refused = self.model.refused.iter().map(|reason| {
            row()
                .items_start()
                .child(div().flex_1().min_w_0().child(clean_text(reason)))
                .child(div().flex_none().text_color(rgb(p.muted)).child("Refused"))
                .into_any_element()
        });
        div()
            .child(masthead(
                "Plugins",
                "Scanning reads metadata only. Render runs a sandboxed WebAssembly effect using your lighting color.",
                p,
            ))
            .child(drop.mt(px(14.)))
            .children(self.player.clone())
            .child(lines(p, accepted.chain(refused)).mt(px(10.)))
    }

    fn browse(&self, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose plugin folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = paths.await;
            let _ = this.update(cx, |ui, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        ui.scan(path, cx);
                    }
                }
                Ok(Ok(None)) => {}
                _ => {
                    ui.status =
                        "Could not open the folder picker. Paste a folder path instead.".into();
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

fn describe(light: Lighting) -> String {
    let color = values::hex(light.color);
    let effect = match light.effect {
        Effect::Solid => return format!("Solid   {color}   {}%", light.brightness),
        Effect::Breathe => format!("Breathe   {color}"),
        Effect::Alternating(other) => format!("Alternating   {color}   {}", values::hex(other)),
        Effect::Spectrum => "Spectrum".to_owned(),
    };
    format!(
        "{effect}   {}%   {:.1} s",
        light.brightness,
        f64::from(light.period_ms) / 1000.
    )
}

fn effect_summary(light: Lighting) -> String {
    let name = match light.effect {
        Effect::Solid => return format!("Solid   {}%", light.brightness),
        Effect::Breathe => "Breathe",
        Effect::Alternating(_) => "Alternating",
        Effect::Spectrum => "Spectrum",
    };
    format!(
        "{name}   {}%   {:.1} s",
        light.brightness,
        f64::from(light.period_ms) / 1000.
    )
}
