//! A collider that asks for the contacts that start with force (REQ-PHYS-032).

use super::Collider;

impl Collider {
    /// Sends a `ContactImpact` for each contact of this collider that starts with an
    /// impulse along its normal above `threshold`, in N·s. A threshold below zero is zero.
    ///
    /// A body at rest pushes on what it lies on with its weight times the step, m·g·dt
    /// (0.16 N·s for 1 kg at 60 steps a second). A threshold above that keeps it silent.
    #[must_use]
    pub fn with_impact_events(mut self, threshold: f32) -> Self {
        self.impact_events = true;
        self.impact_threshold = threshold;
        self
    }
}
