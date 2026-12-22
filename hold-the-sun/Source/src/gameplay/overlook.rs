//! The first pulse runs to the great bowl, then its ember answers the carried sun.
use vibe_engine::prelude::*;

#[derive(Default)]
pub(super) struct Glow {
    travel: f32,
    level: f32,
    fade_from: f32,
    closing: f32,
    open: bool,
    elapsed: f32,
}
impl Glow {
    pub(super) fn advance(&mut self, here: bool, open: bool, dt: f32) {
        if !here {
            *self = Self::default();
            return;
        }
        self.elapsed = (self.elapsed + dt) % 4.0;
        if open != self.open {
            self.travel = 0.0;
            self.fade_from = self.level;
            self.closing = 0.0;
            self.open = open;
        }
        if open {
            let previous = self.travel;
            self.travel = (previous + dt).min(3.0);
            let rise = (self.travel - 2.0).max(0.0) - (previous - 2.0).max(0.0);
            self.level = (self.level + rise).min(1.0);
        } else {
            self.closing = (self.closing + dt).min(3.0);
            self.level = self.fade_from * (1.0 - self.closing / 3.0);
        }
    }

    fn output(&self) -> f32 {
        self.level * (0.985 + 0.015 * (self.elapsed * std::f32::consts::FRAC_PI_2).cos())
    }

    /// The front of the light, from the player (0) to the bowl (1).
    pub(super) fn front(&self) -> Option<f32> {
        (self.open && self.travel < 2.0).then_some(self.travel / 2.0)
    }
}

pub(super) struct GreatBowl {
    state: Glow,
    lamp: Entity,
    inside: Option<(Entity, f32)>,
}
impl GreatBowl {
    pub(super) fn new(world: &mut World, inside: Option<Entity>) -> Self {
        let t = Transform::from_xyz(52.0, 1.70, -14.0);
        let lamp = world.spawn((Name::new("Great bowl glow"), t, GlobalTransform::from(t)));
        let inside = inside.and_then(|e| {
            let mut material = world.get_mut::<Material>(e)?;
            let maximum = material.emissive_intensity;
            material.emissive_intensity = 0.0;
            Some((e, maximum))
        });
        Self {
            state: Glow::default(),
            lamp,
            inside,
        }
    }

    pub(super) fn advance(&mut self, world: &mut World, here: bool, open: bool, dt: f32) {
        let old = self.state.output();
        self.state.advance(here, open, dt);
        let level = self.state.output();
        if old == level {
            return;
        }
        if level == 0.0 {
            world.remove::<PointLight>(self.lamp);
        } else if let Some(mut light) = world.get_mut::<PointLight>(self.lamp) {
            light.intensity = 6000.0 * level;
        } else {
            world.insert(
                self.lamp,
                PointLight {
                    color: Vec3::new(1.0, 0.32, 0.08),
                    intensity: 6000.0 * level,
                    range: 120.0,
                    cast_shadows: true,
                    ..Default::default()
                },
            );
        }
        if let Some((entity, maximum)) = self.inside {
            world
                .get_mut::<Material>(entity)
                .expect("great bowl interior")
                .emissive_intensity = maximum * level;
        }
    }

    pub(super) fn front(&self) -> Option<f32> {
        self.state.front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_wave_precedes_the_light_and_leaving_the_ledge_ends_both() {
        let mut glow = Glow::default();
        glow.advance(true, true, 1.0);
        assert_eq!((glow.front(), glow.level), (Some(0.5), 0.0));
        glow.advance(true, true, 1.5);
        assert_eq!((glow.front(), glow.level), (None, 0.5));
        glow.advance(true, false, 1.5);
        assert_eq!(glow.level, 0.25);
        glow.advance(true, false, 1.5);
        assert_eq!(glow.level, 0.0);
        glow.advance(true, true, 4.0);
        assert_eq!(glow.level, 1.0);
        glow.advance(false, true, 0.01);
        assert_eq!((glow.front(), glow.level), (None, 0.0));
    }
    #[test]
    fn a_closed_lid_cancels_the_travelling_light_before_it_can_wake_the_bowl() {
        let mut glow = Glow::default();
        glow.advance(true, true, 1.99);
        glow.advance(true, false, 4.0);
        assert_eq!((glow.front(), glow.level), (None, 0.0));
    }
}
