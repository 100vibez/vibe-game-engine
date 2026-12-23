//! After the first rise, the moving ring assemblies seat once in their bearings.
use std::collections::HashMap;
use vibe_engine::prelude::*;

pub(super) struct Settle {
    parts: Vec<(Entity, Transform, Vec3, Vec3)>,
    elapsed: f32,
    finished: bool,
    angle: f32,
}
impl Settle {
    pub(super) fn new(world: &World, names: &HashMap<String, Entity>) -> Self {
        let centre = Vec3::new(52.0, 1.0, -14.0);
        let mut parts = Vec::new();
        for (name, &entity) in names {
            let Some(t) = world.get::<Transform>(entity).copied() else {
                continue;
            };
            let dressed = ["Wheel ", "Ring 2 ", "Ring 3 ", "Ring 4 "]
                .iter()
                .any(|prefix| name.starts_with(prefix));
            let block = name.starts_with("Orbit block ")
                || name.ends_with(" planet")
                || name.ends_with(" planet arm");
            if dressed {
                parts.push((entity, t, t.position, t.rotation * Vec3::Y));
            } else if block {
                parts.push((entity, t, centre, Vec3::new(-0.8, 0.0, 0.6)));
            }
        }
        Self {
            parts,
            elapsed: 0.0,
            finished: false,
            angle: 0.0,
        }
    }

    pub(super) fn advance(&mut self, world: &mut World, awake: bool, dt: f32) -> bool {
        if self.finished {
            return false;
        }
        let previous = self.elapsed;
        self.elapsed = if awake { (previous + dt).min(6.0) } else { 0.0 };
        let fraction = ((self.elapsed - 3.0) / 3.0).clamp(0.0, 1.0);
        let swing = (fraction * std::f32::consts::TAU).sin()
            * (fraction * std::f32::consts::PI).sin().powi(2);
        let angle = if awake {
            swing * 0.024
        } else {
            self.angle * (1.0 - dt * 10.0).max(0.0)
        };
        let angle = if angle.abs() < 1e-6 { 0.0 } else { angle };
        if angle != self.angle {
            for &(entity, rest, centre, axis) in &self.parts {
                let turn = Quat::from_axis_angle(axis, angle);
                let mut pose = world.get_mut::<Transform>(entity).expect("ring");
                pose.position = centre + turn * (rest.position - centre);
                pose.rotation = turn * rest.rotation;
            }
        }
        self.angle = angle;
        self.finished = self.elapsed >= 6.0;
        previous < 5.55 && self.elapsed >= 5.55
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rings_hold_the_first_three_seconds_then_settle_only_once() {
        let mut world = World::new();
        let rest = Transform::from_xyz(32.0, 12.0, -14.0);
        let ring = world.spawn(rest);
        let fixed = world.spawn(rest);
        let names = HashMap::from([
            ("Orbit block 00".to_owned(), ring),
            ("Bearing tower".to_owned(), fixed),
        ]);
        let mut motion = Settle::new(&world, &names);
        assert!(!motion.advance(&mut world, true, 3.0));
        assert_eq!(
            world.get::<Transform>(ring).expect("assembly").to_matrix(),
            rest.to_matrix()
        );
        assert!(!motion.advance(&mut world, true, 0.75));
        assert_ne!(
            world.get::<Transform>(ring).expect("assembly").to_matrix(),
            rest.to_matrix()
        );
        assert_eq!(
            world.get::<Transform>(fixed).expect("assembly").to_matrix(),
            rest.to_matrix()
        );
        assert!(motion.advance(&mut world, true, 2.25));
        assert_eq!(
            world.get::<Transform>(ring).expect("assembly").to_matrix(),
            rest.to_matrix()
        );
        for open in [true, false, true] {
            assert!(!motion.advance(&mut world, open, 6.0));
            assert_eq!(
                world.get::<Transform>(ring).expect("assembly").to_matrix(),
                rest.to_matrix()
            );
        }
    }
}
