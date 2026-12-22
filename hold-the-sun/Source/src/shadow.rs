//! A steady light settles a shadow. A closed lid keeps it until opened elsewhere.
use crate::projection::Path;
use glam::{Vec2, Vec3};

#[derive(Debug, Default)]
pub struct Shadow {
    anchor: Option<Vec3>,
    still: f32,
    solid: Option<Path>,
    footing: Option<Path>,
}

impl Shadow {
    /// Supply feet only when standing on the receiver. A finished shadow tolerates 3 cm
    /// of motion; the stillness needed to make a new one is measured within 2 mm.
    pub fn update(
        &mut self,
        open: bool,
        light: Vec3,
        preview: Option<&Path>,
        feet: Option<Vec2>,
        seconds: f32,
    ) {
        self.footing = self
            .footing
            .take()
            .filter(|p| feet.is_some_and(|f| p.contains(f)));
        if !open {
            return;
        }
        let tolerance = if self.solid.is_some() { 0.03 } else { 0.002 };
        if self
            .anchor
            .is_none_or(|old| old.distance(light) > tolerance)
            || (self.solid.is_some() && preview.is_none())
        {
            if let Some((path, foot)) = self.solid.take().zip(feet).filter(|(p, f)| p.contains(*f))
            {
                self.footing = Some(path.foothold(foot));
            }
            self.anchor = Some(light);
            self.still = 0.0;
            return;
        }
        self.still += seconds.max(0.0);
        if self.still >= 0.25 && self.solid.is_none() {
            self.solid = preview.cloned();
        }
    }
    /// Both drawing and collision consume these same footprints.
    pub fn surfaces(&self) -> impl Iterator<Item = &Path> {
        self.solid.iter().chain(self.footing.iter())
    }
}
