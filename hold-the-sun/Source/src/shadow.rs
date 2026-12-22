//! Closing captures the visible projection. An open bowl supports it only on a pedestal.
use crate::projection::Path;
use glam::Vec3;

#[derive(Debug, Default)]
pub struct Shadow {
    was_open: bool,
    preview: Option<Path>,
    anchor: Option<Vec3>,
    still: f32,
    solid: Option<Path>,
}

impl Shadow {
    /// Capture the current footprint on the closing input, independently of settling time.
    pub fn update(
        &mut self,
        open: bool,
        resting: bool,
        light: Vec3,
        preview: Option<&Path>,
        seconds: f32,
    ) {
        if !open && self.was_open {
            self.solid = self.preview.take();
        }
        if open {
            self.preview = preview.cloned();
        }
        let reopened = open && !self.was_open;
        self.was_open = open;
        if !open {
            return;
        }
        if !resting || reopened || preview.is_none() {
            self.solid = None;
            self.anchor = None;
            self.still = 0.0;
        }
        if !resting {
            return;
        }
        let tolerance = if self.solid.is_some() { 0.03 } else { 0.002 };
        if self
            .anchor
            .is_none_or(|old| old.distance(light) > tolerance)
        {
            self.anchor = Some(light);
            self.still = 0.0;
            self.solid = None;
        }
        self.still += seconds.max(0.0);
        if self.still >= 0.25 && self.solid.is_none() {
            self.solid = preview.cloned();
        }
    }

    /// The same polygon drives collision, edge protection and the visible surface.
    pub fn surfaces(&self) -> impl Iterator<Item = &Path> {
        self.solid.iter()
    }
}
