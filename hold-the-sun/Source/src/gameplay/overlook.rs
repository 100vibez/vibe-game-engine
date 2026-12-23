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
    inlays: [Option<Entity>; 4],
    right: Vec3,
    hand_phase: f32,
    ledge_phase: f32,
}
impl GreatBowl {
    pub(super) fn answering(&self) -> bool {
        self.state.open && self.state.level > 0.0
    }

    pub(super) fn new(
        world: &mut World,
        names: &std::collections::HashMap<String, Entity>,
    ) -> Self {
        let t = names
            .get("Great bowl glow")
            .or_else(|| names.get("Great bowl emitter"))
            .and_then(|e| world.get::<Transform>(*e))
            .copied()
            .unwrap_or_else(|| Transform::from_xyz(50.208, 3.258, -12.656));
        let right = names
            .get("Reveal ledge")
            .and_then(|e| world.get::<Transform>(*e))
            .map(|ledge| {
                (t.position - ledge.position)
                    .cross(Vec3::Y)
                    .normalize_or_zero()
            })
            .unwrap_or(Vec3::Z);
        let inlays = ["Wheel edge", "Ring 2 edge", "Ring 3 edge", "Ring 4 edge"]
            .map(|name| names.get(name).copied());
        let lamp = names.get("Great bowl glow").copied().unwrap_or_else(|| {
            world.spawn((Name::new("Great bowl glow"), t, GlobalTransform::from(t)))
        });
        let inside = names.get("Great bowl interior").copied().and_then(|e| {
            let mut material = world.get_mut::<Material>(e)?;
            let maximum = material.emissive_intensity;
            material.emissive_intensity = 0.0;
            Some((e, maximum))
        });
        Self {
            state: Glow::default(),
            lamp,
            inside,
            inlays,
            right,
            hand_phase: 0.0,
            ledge_phase: 0.0,
        }
    }

    pub(super) fn advance(&mut self, world: &mut World, here: bool, open: bool, dt: f32) {
        let approach = if here { 1.0 } else { -1.0 };
        self.ledge_phase = (self.ledge_phase + approach * dt * 2.0).clamp(0.0, 1.0);
        let direction = if here && open { 1.0 } else { -1.0 };
        self.hand_phase = (self.hand_phase + direction * dt * 0.5).clamp(0.0, 1.0);
        let old = self.state.output();
        let front = self.state.front();
        self.state.advance(here, open, dt);
        if front != self.state.front() {
            self.draw_wave(world);
        }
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

    /// The bearing comes from the machine and ledge, so a head turn does not move the lamp.
    pub(super) fn hand_offset(&self) -> Vec3 {
        let t = self.hand_phase;
        let a = self.ledge_phase;
        (Vec3::Y * 0.075 - self.right * 0.055) * (a * a * (3.0 - 2.0 * a))
            - (self.right * 0.010 + Vec3::Y * 0.025) * (t * t * (3.0 - 2.0 * t))
    }

    fn draw_wave(&self, world: &mut World) {
        for (index, entity) in self.inlays.iter().enumerate() {
            let Some(mut material) = entity.and_then(|e| world.get_mut::<Material>(e)) else {
                continue;
            };
            material.emissive = Vec3::new(1.0, 0.38, 0.09);
            material.emissive_intensity = inlay_light(self.state.front(), index);
        }
    }

    pub(super) fn front(&self) -> Option<f32> {
        self.state.front()
    }
}

fn inlay_light(front: Option<f32>, index: usize) -> f32 {
    let Some(front) = front else { return 0.0 };
    let distance = (front * 4.0 - (index as f32 + 0.5)).abs();
    let envelope = (1.0 - distance / 0.65).clamp(0.0, 1.0);
    envelope * envelope * (3.0 - 2.0 * envelope)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inlays_light_in_order_and_go_dark_after_the_wave() {
        for index in 0..4 {
            let centre = Some((index as f32 + 0.5) / 4.0);
            for edge in 0..4 {
                assert_eq!(inlay_light(centre, edge), u8::from(index == edge) as f32);
                assert_eq!(inlay_light(None, edge), 0.0);
            }
        }
    }
    fn machine(world: &mut World) -> std::collections::HashMap<String, Entity> {
        let edges = ["Wheel edge", "Ring 2 edge", "Ring 3 edge", "Ring 4 edge"];
        let mut names: std::collections::HashMap<_, _> = edges
            .into_iter()
            .map(|name| (name.to_owned(), world.spawn((Material::default(),))))
            .collect();
        let interior = Material {
            emissive_intensity: 2.0,
            ..Default::default()
        };
        names.insert("Great bowl interior".into(), world.spawn((interior,)));
        names
    }

    #[test]
    fn the_authored_inlays_and_interior_answer_the_lamp() {
        let mut world = World::new();
        let mut names = machine(&mut world);
        let location = Transform::from_xyz(3.0, 4.0, 5.0);
        names.insert("Great bowl emitter".into(), world.spawn((location,)));
        let mut bowl = GreatBowl::new(&mut world, &names);
        assert_eq!(
            world
                .get::<Transform>(bowl.lamp)
                .expect("lamp anchor")
                .position,
            location.position
        );
        let emission = |world: &World, name: &str| {
            world
                .get::<Material>(names[name])
                .expect("inlay")
                .emissive_intensity
        };
        bowl.advance(&mut world, true, true, 0.25);
        assert_eq!(emission(&world, "Wheel edge"), 1.0);
        assert_eq!(emission(&world, "Ring 2 edge"), 0.0);
        assert!(world.get::<PointLight>(bowl.lamp).is_none());
        bowl.advance(&mut world, true, false, 0.05);
        assert_eq!(emission(&world, "Wheel edge"), 0.0);
        bowl.advance(&mut world, true, true, 3.0);
        let cd = world
            .get::<PointLight>(bowl.lamp)
            .expect("awake lamp")
            .intensity;
        assert!((emission(&world, "Great bowl interior") - cd / 3000.0).abs() < 1e-5);
        bowl.advance(&mut world, true, false, 3.0);
        assert_eq!(emission(&world, "Great bowl interior"), 0.0);
        assert!(world.get::<PointLight>(bowl.lamp).is_none());
    }
    #[test]
    fn leaving_mid_wave_returns_the_hand_continuously() {
        let mut world = World::new();
        let names = machine(&mut world);
        let mut bowl = GreatBowl::new(&mut world, &names);
        bowl.advance(&mut world, true, true, 1.0);
        let halfway = bowl.hand_offset();
        assert!((halfway - (Vec3::NEG_Z * 0.060 + Vec3::Y * 0.0625)).length() < 1e-5);
        bowl.advance(&mut world, false, true, 1.0 / 60.0);
        assert!(bowl.hand_offset().distance(halfway) < 0.0025);
        bowl.advance(&mut world, false, true, 1.0);
        assert_eq!(bowl.hand_offset(), Vec3::ZERO);
    }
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
