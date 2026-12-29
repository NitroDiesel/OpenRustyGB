//! Single-line native input for hexadecimal colors, profile names, paths and search.
use super::*;
use std::ops::Range;
use values::{hex, parse_hex};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Field {
    Hex,
    Name,
    Search,
    ProfileFilter,
    Path,
}
const ALL: [Field; 5] = [
    Field::Hex,
    Field::Name,
    Field::Search,
    Field::ProfileFilter,
    Field::Path,
];

pub(super) struct Fields {
    handles: [FocusHandle; ALL.len()],
    pub(super) filter: String,
    pub(super) name: String,
    pub(super) path: String,
    pub(super) search: String,
    color: Option<[u8; 3]>,
    hex: String,
    selection: Range<usize>,
    marked: Option<Range<usize>>,
    active: Field,
}

impl Fields {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            handles: ALL.map(|_| cx.focus_handle().tab_stop(true)),
            name: String::new(),
            path: String::new(),
            search: String::new(),
            filter: String::new(),
            color: None,
            hex: String::new(),
            selection: 0..0,
            marked: None,
            active: Field::Hex,
        }
    }

    fn text(&self, field: Field) -> &str {
        match field {
            Field::Hex => &self.hex,
            Field::Name => &self.name,
            Field::Search => &self.search,
            Field::ProfileFilter => &self.filter,
            Field::Path => &self.path,
        }
    }

    fn select(&mut self, field: Field) {
        self.active = field;
        self.selection = 0..self.text(field).len();
        self.marked = None;
    }

    pub(super) fn focus(&mut self, field: Field, window: &mut Window, cx: &mut App) {
        self.select(field);
        window.focus(&self.handles[field as usize], cx);
    }

    pub(super) fn reset_hex(&mut self) {
        self.color = None;
        self.hex.clear();
        if self.active == Field::Hex {
            self.select(Field::Hex);
        }
    }

    pub(super) fn unfinished(&self) -> bool {
        self.color.is_some() && parse_hex(&self.hex).is_none()
    }

    fn range(&self) -> Range<usize> {
        let text = self.text(self.active);
        if text.get(self.selection.clone()).is_some() {
            self.selection.clone()
        } else {
            text.len()..text.len()
        }
    }

    fn range_bytes(&self, range: Range<usize>) -> Range<usize> {
        let text = self.text(self.active);
        let convert = |n: usize| {
            let mut sum = 0;
            for (i, c) in text.char_indices() {
                sum += c.len_utf16();
                if sum > n {
                    return i;
                }
            }
            text.len()
        };
        convert(range.start)..convert(range.end.max(range.start))
    }

    fn range_utf16(&self, range: Range<usize>) -> Range<usize> {
        let text = self.text(self.active);
        let convert = |n| text.get(..n).unwrap_or(text).encode_utf16().count();
        convert(range.start)..convert(range.end)
    }
}

impl Desktop {
    pub(super) fn hex_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let color = self.edited_color();
        if self.fields.color != Some(color) {
            self.fields.color = Some(color);
            self.fields.hex = hex(color);
            if self.fields.active == Field::Hex {
                self.fields.select(Field::Hex);
            }
        }
        div()
            .w(px(96.))
            .font_family(kit::DISPLAY)
            .flex_none()
            .child(self.field(Field::Hex, "#RRGGBB", window, cx))
            .into_any_element()
    }

    pub(super) fn field(
        &mut self,
        field: Field,
        hint: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette();
        let focus = self.fields.handles[field as usize].clone();
        let entity = cx.entity();
        let active = focus.is_focused(window);
        if active && self.fields.active != field {
            self.fields.select(field);
        }
        let text = self.fields.text(field);
        let border = if field == Field::Hex && self.fields.unfinished() {
            rgb(if p.light { 0xb4_23_23 } else { 0xf2_8b_82 })
        } else if active {
            rgb(p.text)
        } else {
            rgb(p.muted).opacity(0.7)
        };
        let mut node = div()
            .id(("field", field as usize))
            .relative()
            .track_focus(&focus)
            .flex()
            .items_center()
            .w_full()
            .h(px(34.))
            .px(px(10.))
            .rounded(px(kit::ROUND))
            .bg(rgb(if p.light { p.panel } else { p.bg }))
            .border_1()
            .border_color(border)
            .cursor_text()
            .text_size(px(14.))
            .text_color(rgb(p.text))
            .overflow_hidden()
            .whitespace_nowrap()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.fields.focus(field, window, cx);
                cx.notify();
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, cx| {
                        window.handle_input(
                            &focus,
                            ElementInputHandler::new(bounds, entity.clone()),
                            cx,
                        );
                    },
                )
                .absolute()
                .size_full(),
            );
        if active {
            let r = self.fields.range();
            node = node
                .child(text[..r.start].to_string())
                .child(
                    div()
                        .bg(rgb(p.accent))
                        .text_color(rgb(p.on_accent))
                        .min_w(px(1.))
                        .h(px(19.))
                        .child(text[r.clone()].to_string()),
                )
                .child(text[r.end..].to_string());
        } else if text.is_empty() {
            node = node.text_color(rgb(p.muted)).child(hint);
        } else {
            node = node.child(text.to_owned());
        }
        node.into_any_element()
    }

    fn insert(&mut self, range: Option<Range<usize>>, input: &str, cx: &mut Context<Self>) {
        let f = &mut self.fields;
        let current = f.text(f.active);
        let r = range
            .map(|r| f.range_bytes(r))
            .or_else(|| f.marked.clone())
            .filter(|r| current.get(r.clone()).is_some())
            .unwrap_or_else(|| f.range());
        if input.chars().any(char::is_control) {
            return;
        }
        let limit = match f.active {
            Field::Hex => 7,
            Field::Name => 64,
            Field::Path => 32768,
            Field::Search | Field::ProfileFilter => 256,
        };
        if input.chars().count() + current.chars().count() - current[r.clone()].chars().count()
            > limit
        {
            return;
        }
        let mut text = current.to_owned();
        text.replace_range(r.clone(), input);
        let end = r.start + input.len();
        f.selection = end..end;
        f.marked = None;
        match f.active {
            Field::Name => f.name = text,
            Field::Search => {
                f.search = text;
                self.hardware_page = 0;
            }
            Field::ProfileFilter => {
                f.filter = text;
                self.catalog.search(&f.filter);
                self.fetch_samples(cx);
            }
            Field::Path => f.path = text,
            Field::Hex => {
                f.hex = text;
                if let Some(color) = parse_hex(&f.hex) {
                    f.color = Some(color);
                    self.set_edited_color(color);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn keyboard(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        let cmd = if cfg!(target_os = "macos") {
            m.platform
        } else {
            m.control
        };
        if self.tab == Tab::Lighting && cmd && !m.alt {
            match key {
                "z" if m.shift => self.redo(cx),
                "z" if self.fields.unfinished() => {
                    self.fields.reset_hex();
                    cx.notify();
                }
                "z" => self.undo(cx),
                "y" => self.redo(cx),
                "b" if !event.is_held => self.toggle_compare(cx),
                _ => return self.editor_key(event, window, cx, cmd),
            }
            cx.stop_propagation();
            return;
        }
        self.editor_key(event, window, cx, cmd);
    }

    fn editor_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
        cmd: bool,
    ) {
        let key = event.keystroke.key.as_str();
        let m = event.keystroke.modifiers;
        match key {
            "f5" if !event.is_held => {
                self.refresh(cx);
                return;
            }
            "f" if cmd => {
                if self.tab == Tab::Profiles {
                    self.fields.focus(Field::ProfileFilter, window, cx);
                    cx.notify();
                    return;
                }
                if self.tab != Tab::Inventory || self.inventory != InventoryView::Catalog {
                    self.inventory = InventoryView::List;
                }
                self.input.reset();
                self.go(Tab::Inventory, window, cx);
                self.fields.focus(Field::Search, window, cx);
                return;
            }
            "s" if cmd => {
                self.save_page(window, cx);
                return;
            }
            "tab" => {
                if m.shift {
                    window.focus_prev(cx);
                } else {
                    window.focus_next(cx);
                }
                return;
            }
            "escape" => {
                if self.comparing() {
                    self.toggle_compare(cx);
                }
                self.fields.reset_hex();
                window.focus(&self.focus, cx);
                cx.notify();
                return;
            }
            _ => {}
        }
        self.edit_key(event, cmd, window, cx);
    }

    fn edit_key(
        &mut self,
        event: &KeyDownEvent,
        cmd: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let Some(field) = ALL
            .into_iter()
            .find(|f| self.fields.handles[*f as usize].is_focused(window))
        else {
            return;
        };
        if field != self.fields.active {
            self.fields.select(field);
        }
        let text = self.fields.text(field);
        let mut r = self.fields.range();
        let before = || {
            text[..r.start]
                .char_indices()
                .next_back()
                .map_or(0, |(i, _)| i)
        };
        let after = || {
            text[r.end..]
                .chars()
                .next()
                .map_or(r.end, |c| r.end + c.len_utf8())
        };
        match key {
            "a" if cmd => self.fields.select(field),
            "c" | "x" if cmd => {
                if !r.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(text[r].to_owned()));
                    if key == "x" {
                        self.insert(None, "", cx);
                    }
                }
            }
            "v" if cmd => {
                if let Some(text) = cx.read_from_clipboard().and_then(|i| i.text()) {
                    self.insert(None, text.trim_end_matches(['\n', '\r']), cx);
                }
            }
            "backspace" | "delete" => {
                if r.is_empty() {
                    r = if key == "backspace" {
                        before()..r.end
                    } else {
                        r.start..after()
                    };
                }
                self.fields.selection = r;
                self.insert(None, "", cx);
            }
            "left" | "right" | "home" | "end" => {
                let pos = match key {
                    "home" => 0,
                    "end" => text.len(),
                    "left" if !r.is_empty() => r.start,
                    "left" => before(),
                    _ if !r.is_empty() => r.end,
                    _ => after(),
                };
                self.fields.selection = pos..pos;
            }
            "enter" if !event.is_held => match field {
                Field::Name => self.save(cx),
                Field::ProfileFilter => {
                    if let Some(index) = self.catalog.single_result() {
                        self.load(self.names[index].clone(), cx);
                    }
                }
                Field::Path => {
                    if let Some(path) = values::folder_from_input(text) {
                        self.scan(path, cx);
                    }
                }
                _ => window.focus(&self.focus, cx),
            },
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl EntityInputHandler for Desktop {
    fn text_for_range(
        &mut self,
        r: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let r = self.fields.range_bytes(r);
        *actual = Some(self.fields.range_utf16(r.clone()));
        Some(self.fields.text(self.fields.active)[r].to_owned())
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.fields.range_utf16(self.fields.range()),
            reversed: false,
        })
    }
    fn set_selected_text_range(&mut self, r: Range<usize>, _: &mut Window, cx: &mut Context<Self>) {
        self.fields.selection = self.fields.range_bytes(r);
        cx.notify();
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.fields.text(self.fields.active).encode_utf16().count())
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.fields
            .marked
            .clone()
            .map(|r| self.fields.range_utf16(r))
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.fields.marked = None;
        cx.notify();
    }
    fn replace_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.insert(r, s, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        r: Option<Range<usize>>,
        s: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.insert(r, s, cx);
        let end = self.fields.selection.end;
        let marked = end.saturating_sub(s.len())..end;
        if !s.is_empty() && self.fields.text(self.fields.active).get(marked.clone()) == Some(s) {
            self.fields.marked = Some(marked);
        }
    }
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
    }
    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
