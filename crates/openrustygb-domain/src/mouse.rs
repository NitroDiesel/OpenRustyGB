//! Portable local drafts. There is deliberately no I/O or input injection here.
use crate::Lighting;

/// A lighting-only file leaves the current mouse configuration alone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceProfile {
    pub lighting: Lighting,
    pub mouse: Option<MouseSetup>,
}

impl From<Lighting> for DeviceProfile {
    fn from(lighting: Lighting) -> Self {
        Self {
            lighting,
            mouse: None,
        }
    }
}

impl DeviceProfile {
    #[must_use]
    pub fn is_valid(self) -> bool {
        self.lighting.is_valid() && self.mouse.is_none_or(MouseSetup::is_valid)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Binding {
    Primary,
    Secondary,
    Middle,
    Forward,
    Back,
    CycleDpi,
    DpiUp,
    DpiDown,
    Copy,
    Paste,
    Undo,
    Redo,
    PlayPause,
    Mute,
    Disabled,
}

impl Binding {
    pub const CHOICES: [Self; 14] = [
        Self::Secondary,
        Self::Middle,
        Self::Forward,
        Self::Back,
        Self::CycleDpi,
        Self::DpiUp,
        Self::DpiDown,
        Self::Copy,
        Self::Paste,
        Self::Undo,
        Self::Redo,
        Self::PlayPause,
        Self::Mute,
        Self::Disabled,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Primary => "Left click",
            Self::Secondary => "Right click",
            Self::Middle => "Wheel click",
            Self::Forward => "Forward",
            Self::Back => "Back",
            Self::CycleDpi => "Cycle DPI",
            Self::DpiUp => "DPI up",
            Self::DpiDown => "DPI down",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::PlayPause => "Play / pause",
            Self::Mute => "Mute",
            Self::Disabled => "Disabled",
        }
    }
}

/// The wired Haste 2 sensor and rate limits come from the model's configuration.
/// Five draft slots are an editor limit. The primary click is always reserved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MouseSetup {
    pub stages: [u16; 5],
    pub count: usize,
    pub active: usize,
    pub rate: u16,
    pub bindings: [Binding; 6],
}

impl Default for MouseSetup {
    fn default() -> Self {
        Self {
            stages: [400, 800, 1600, 3200, 6400],
            count: 4,
            active: 1,
            rate: 1000,
            bindings: [
                Binding::Primary,
                Binding::Secondary,
                Binding::Middle,
                Binding::Forward,
                Binding::Back,
                Binding::CycleDpi,
            ],
        }
    }
}

impl MouseSetup {
    pub const RATES: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
    pub const BUTTONS: [&'static str; 6] = [
        "Left click",
        "Right click",
        "Wheel click",
        "Forward",
        "Back",
        "DPI button",
    ];

    #[must_use]
    pub fn is_valid(self) -> bool {
        self.active < self.count
            && self.count <= self.stages.len()
            && self
                .stages
                .iter()
                .all(|n| (200..=26_000).contains(n) && n.is_multiple_of(50))
            && Self::RATES.contains(&self.rate)
            && self.bindings[0] == Binding::Primary
            && !self.bindings[1..].contains(&Binding::Primary)
    }

    #[must_use]
    pub fn dpi(self) -> u16 {
        self.stages.get(self.active).copied().unwrap_or(800)
    }

    pub fn select(&mut self, index: usize) {
        if index < self.count.min(self.stages.len()) {
            self.active = index;
        }
    }

    pub fn set_dpi(&mut self, value: u16) {
        if let Some(stage) = self.stages.get_mut(self.active) {
            *stage = (value.clamp(200, 26_000) + 25) / 50 * 50;
        }
    }

    pub fn add_stage(&mut self) {
        if self.count < self.stages.len() {
            self.active = self.count;
            self.count += 1;
        }
    }

    pub fn remove_stage(&mut self) {
        if self.count > 1 && self.count <= self.stages.len() && self.active < self.count {
            self.stages[self.active..self.count].rotate_left(1);
            self.count -= 1;
            self.active = self.active.min(self.count - 1);
        }
    }

    pub fn set_rate(&mut self, rate: u16) {
        if Self::RATES.contains(&rate) {
            self.rate = rate;
        }
    }

    pub fn bind(&mut self, index: usize, action: Binding) {
        if (1..self.bindings.len()).contains(&index) && action != Binding::Primary {
            self.bindings[index] = action;
        }
    }

    /// Test an assignment in the draft. Only DPI actions have a local side effect.
    pub fn trigger(&mut self, index: usize) -> Binding {
        let action = self
            .bindings
            .get(index)
            .copied()
            .unwrap_or(Binding::Disabled);
        if self.active < self.count && self.count <= self.stages.len() {
            match action {
                Binding::CycleDpi => self.active = (self.active + 1) % self.count,
                Binding::DpiUp => self.active = (self.active + 1).min(self.count - 1),
                Binding::DpiDown => self.active = self.active.saturating_sub(1),
                _ => {}
            }
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages_remain_in_range_and_cycle_wraps() {
        let mut setup = MouseSetup::default();
        setup.set_dpi(0);
        assert_eq!(setup.dpi(), 200);
        setup.set_dpi(u16::MAX);
        assert_eq!(setup.dpi(), 26_000);
        setup.set_dpi(825);
        assert_eq!(setup.dpi(), 850);
        setup.remove_stage();
        assert_eq!(setup.dpi(), 1600);
        setup.add_stage();
        assert_eq!(setup.dpi(), 850);
        setup.trigger(5);
        assert_eq!(setup.dpi(), 400);
        for _ in 0..10 {
            setup.remove_stage();
        }
        assert_eq!(setup.count, 1);
        for _ in 0..10 {
            setup.add_stage();
        }
        assert_eq!(setup.count, 5);
        assert!(setup.is_valid());
    }

    #[test]
    fn primary_and_rate_are_protected_and_only_dpi_changes_the_draft() {
        let mut setup = MouseSetup::default();
        setup.set_rate(8000);
        setup.set_rate(999);
        setup.bind(0, Binding::Disabled);
        setup.bind(1, Binding::Primary);
        assert_eq!(setup.rate, 8000);
        assert_eq!(setup.trigger(0), Binding::Primary);
        assert_eq!(setup.trigger(1), Binding::Secondary);
        assert_eq!(setup.trigger(99), Binding::Disabled);
        for action in Binding::CHOICES {
            setup.bind(3, action);
            let original = setup;
            assert_eq!(setup.trigger(3), action);
            match action {
                Binding::DpiUp | Binding::CycleDpi => assert_eq!(setup.active, original.active + 1),
                Binding::DpiDown => assert_eq!(setup.active, original.active - 1),
                _ => assert_eq!(setup, original),
            }
            assert!(setup.is_valid());
        }
    }
}
