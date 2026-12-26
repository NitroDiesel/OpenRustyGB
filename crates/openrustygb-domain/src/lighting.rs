//! Deterministic software lighting, shared by the editor and the device writer.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    Solid,
    Breathe,
    Spectrum,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Lighting {
    pub color: [u8; 3],
    pub effect: Effect,
    pub brightness: u8,
    pub period_ms: u32,
}

impl Default for Lighting {
    fn default() -> Self {
        Self::solid([255, 0, 255])
    }
}

impl Lighting {
    #[must_use]
    pub const fn solid(color: [u8; 3]) -> Self {
        Self {
            color,
            effect: Effect::Solid,
            brightness: 100,
            period_ms: 2000,
        }
    }

    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.brightness <= 100 && self.period_ms >= 500 && self.period_ms <= 10_000
    }

    /// Sample wall-clock phase without accumulating drift across delayed frames.
    #[must_use]
    pub fn sample(self, elapsed_ms: u64) -> [u8; 3] {
        if !self.is_valid() {
            return [0; 3];
        }
        let period = self.period_ms;
        let phase = u32::try_from(elapsed_ms % u64::from(period)).unwrap_or_default();
        let mut gain = u32::from(self.brightness);
        let color = match self.effect {
            Effect::Solid => self.color,
            Effect::Breathe => {
                // Smoothstep the distance from the midpoint. Both ends are fully lit.
                let x = phase.abs_diff(period - phase) * 1000 / period;
                let envelope = (x * x * (3000 - 2 * x) + 500_000) / 1_000_000;
                gain *= envelope;
                self.color
            }
            Effect::Spectrum => {
                let step = phase * 6;
                let up = u8::try_from((step % period) * 255 / period).unwrap_or_default();
                let down = 255 - up;
                match step / period {
                    0 => [255, up, 0],
                    1 => [down, 255, 0],
                    2 => [0, 255, up],
                    3 => [0, down, 255],
                    4 => [up, 0, 255],
                    _ => [255, 0, down],
                }
            }
        };
        let scale = if self.effect == Effect::Breathe {
            100_000
        } else {
            100
        };
        color.map(|value| {
            u8::try_from((u32::from(value) * gain + scale / 2) / scale).unwrap_or_default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_stays_in_phase_and_applies_brightness_once() {
        let mut light = Lighting {
            brightness: 50,
            effect: Effect::Breathe,
            period_ms: 3000,
            ..Lighting::default()
        };
        assert_eq!(light.sample(0), [128, 0, 128]);
        assert_eq!(light.sample(750), [64, 0, 64]);
        assert_eq!(light.sample(1500), [0; 3]);
        assert_eq!(light.sample(3000), light.sample(0));
        light.effect = Effect::Spectrum;
        assert_eq!(light.sample(0), [128, 0, 0]);
        assert_eq!(light.sample(1000), [0, 128, 0]);
        assert_eq!(light.sample(2000), [0, 0, 128]);
        assert_eq!(light.sample(u64::MAX), light.sample(u64::MAX % 3000));
        light.period_ms = 0;
        assert_eq!(light.sample(100), [0; 3]);
    }
}
