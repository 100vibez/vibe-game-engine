//! Impacts by modal synthesis (ADR-0124): a sum of exponentially damped sinusoids, one for
//! each mode of the object struck, excited by the force of the contact, over a burst of
//! noise of the contact itself.

pub(crate) mod description;
mod modes;
mod voice;

#[cfg(test)]
mod tests;

pub use voice::ImpactVoice;

use description::{ImpactBody, ImpactClick, ImpactDescription};

use super::envelope::finite;

/// `value` if it is a finite number, else `default`, kept from `low` to `high`.
fn kept(value: f32, default: f32, low: f32, high: f32) -> f32 {
    finite(value, default).clamp(low, high)
}

impl ImpactDescription {
    /// The description with every value that is not a finite number taken as its default, and
    /// every value kept within its range.
    pub(crate) fn checked(&self) -> Self {
        let d = Self::default();
        let fundamental = kept(self.fundamental, d.fundamental, 10.0, 20_000.0);
        Self {
            modes: self.modes,
            fundamental,
            size: kept(self.size, d.size, 0.01, 100.0),
            count: self.count.clamp(1, 128),
            top: kept(self.top, d.top, fundamental, 100_000.0),
            aspect: kept(self.aspect, d.aspect, 1.0, 8.0),
            stiffness_ratio: kept(self.stiffness_ratio, d.stiffness_ratio, 0.05, 1.0),
            damping: kept(self.damping, d.damping, 0.5, 10_000.0),
            internal_friction: kept(self.internal_friction, d.internal_friction, 0.0, 0.5),
            rolloff: kept(self.rolloff, d.rolloff, -6.0, 24.0),
            twins: kept(self.twins, d.twins, 0.0, 0.1),
            contact: kept(self.contact, d.contact, 1e-5, 0.05),
            detune: kept(self.detune, d.detune, 0.0, 12.0),
            volume: kept(self.volume, d.volume, 0.0, 1.0),
            click: self.click.checked(),
            body: self.body.map(|body| body.checked()),
        }
    }
}

impl ImpactClick {
    fn checked(&self) -> Self {
        let d = Self::default();
        Self {
            level: kept(self.level, d.level, 0.0, 4.0),
            frequency: kept(self.frequency, d.frequency, 20.0, 20_000.0),
            length: kept(self.length, d.length, 0.000_2, 0.05),
        }
    }
}

impl ImpactBody {
    fn checked(&self) -> Self {
        let d = Self::default();
        Self {
            frequency: kept(self.frequency, d.frequency, 10.0, 20_000.0),
            damping: kept(self.damping, d.damping, 0.5, 10_000.0),
            level: kept(self.level, d.level, 0.0, 4.0),
        }
    }
}
