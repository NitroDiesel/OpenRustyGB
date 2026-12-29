//! Lighting history belongs to the editor. It never replays I/O, even for profile loads.
use super::{Desktop, Lighting};
use gpui::Context;
use std::collections::VecDeque;
use std::time::Instant;

const LIMIT: usize = 64;

#[derive(Clone, Copy)]
struct Snapshot {
    light: Lighting,
    name: Option<&'static str>,
}

pub(super) struct History {
    draft: Snapshot,
    past: VecDeque<Snapshot>,
    future: Vec<Snapshot>,
    // The comparison is a temporary view. The draft and redo stack stay intact.
    reference: Option<Lighting>,
}

impl History {
    pub(super) fn new(light: Lighting) -> Self {
        Self {
            draft: Snapshot { light, name: None },
            past: VecDeque::new(),
            future: Vec::new(),
            reference: None,
        }
    }

    /// Commit on release. A drag may span hundreds of frames and still costs one undo.
    pub(super) fn observe(&mut self, light: Lighting, dragging: bool) {
        if !dragging && self.reference != Some(light) {
            self.record(light, None);
        }
    }

    fn record(&mut self, light: Lighting, name: Option<&'static str>) {
        self.reference = None;
        if self.draft.light == light {
            if name.is_some() {
                self.draft.name = name;
            }
            return;
        }
        if self.past.len() == LIMIT {
            self.past.pop_front();
        }
        self.past.push_back(self.draft);
        self.draft = Snapshot { light, name };
        self.future.clear();
    }

    fn step(&mut self, forward: bool) -> Lighting {
        if forward {
            if let Some(next) = self.future.pop() {
                self.past.push_back(self.draft);
                self.draft = next;
            }
        } else if let Some(prev) = self.past.pop_back() {
            self.future.push(self.draft);
            self.draft = prev;
        }
        self.draft.light
    }

    fn compare(&mut self, baseline: Lighting) -> Lighting {
        if self.reference.take().is_some() {
            self.draft.light
        } else {
            self.reference = Some(baseline);
            baseline
        }
    }
}

impl Desktop {
    fn can_step(&self) -> bool {
        !self.busy() && !self.comparing() && !self.studio.dragging()
    }

    pub(super) fn can_undo(&self) -> bool {
        self.can_step() && !self.history.past.is_empty()
    }

    pub(super) fn can_redo(&self) -> bool {
        self.can_step() && !self.history.future.is_empty()
    }

    fn display_edit(&mut self, light: Lighting, cx: &mut Context<Self>) {
        self.lighting = light;
        self.studio.reset_edit();
        self.fields.reset_hex();
        self.phase_start = Instant::now();
        if !self.busy() {
            self.status.clear();
        }
        cx.notify();
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        if self.can_undo() {
            let light = self.history.step(false);
            self.display_edit(light, cx);
        }
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        if self.can_redo() {
            let light = self.history.step(true);
            self.display_edit(light, cx);
        }
    }

    pub(super) fn comparing(&self) -> bool {
        self.history.reference.is_some()
    }

    pub(super) fn can_compare(&self) -> bool {
        self.comparing()
            || (self.can_step() && !self.fields.unfinished() && self.lighting != self.baseline)
    }

    pub(super) fn toggle_compare(&mut self, cx: &mut Context<Self>) {
        if self.can_compare() {
            self.history.observe(self.lighting, false);
            let light = self.history.compare(self.baseline);
            self.display_edit(light, cx);
        }
    }

    pub(super) fn apply_look(
        &mut self,
        name: &'static str,
        light: Lighting,
        cx: &mut Context<Self>,
    ) {
        if !self.busy() && light.is_valid() {
            self.history.record(light, Some(name));
            self.display_edit(light, cx);
        }
    }

    pub(super) fn look_name(&self) -> Option<&'static str> {
        if self.comparing() || self.history.draft.light != self.lighting {
            None
        } else {
            self.history.draft.name
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{History, LIMIT, Lighting};

    const A: Lighting = Lighting::solid([0, 64, 255]);
    const B: Lighting = Lighting::solid([255, 120, 0]);
    const C: Lighting = Lighting::solid([0, 240, 180]);

    #[test]
    fn drag_and_idle_frames_make_one_undo_step() {
        let mut h = History::new(A);
        for red in 1..=255 {
            h.observe(Lighting::solid([red, 0, 0]), true);
        }
        h.observe(B, false);
        h.observe(B, false);
        assert_eq!(h.past.len(), 1);
        assert_eq!(h.step(false), A);
        assert_eq!(h.step(true), B);
        h.observe(C, true);
        h.observe(B, false);
        assert_eq!(h.past.len(), 1);
    }

    #[test]
    fn compare_preserves_named_draft_and_redo() {
        let mut h = History::new(A);
        h.record(B, Some("Sunrise"));
        h.observe(C, false);
        assert_eq!(h.step(false), B);
        assert_eq!(h.compare(A), A);
        h.observe(A, false);
        assert_eq!(h.compare(A), B);
        assert_eq!(h.draft.name, Some("Sunrise"));
        assert_eq!(h.step(true), C);
    }

    #[test]
    fn editing_a_comparison_can_be_undone() {
        let mut h = History::new(A);
        h.observe(B, false);
        h.compare(A);
        h.observe(C, false);
        assert!(h.reference.is_none());
        assert_eq!(h.step(false), B);
        h.observe(A, false);
        assert_eq!(h.step(true), A);
    }

    #[test]
    fn history_retains_only_the_last_64_edits() {
        let mut h = History::new(A);
        for red in 1..=128 {
            h.observe(Lighting::solid([red, 0, 0]), false);
        }
        assert_eq!(h.past.len(), LIMIT);
        for _ in 0..=LIMIT {
            h.step(false);
        }
        assert_eq!(h.draft.light, Lighting::solid([64, 0, 0]));
    }
}
