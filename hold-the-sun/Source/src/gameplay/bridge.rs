//! Draw the same clipped polygon that supplies the convex support collider.
use crate::{
    projection::{Path, Receiver},
    shadow::Shadow,
};
use vibe_engine::prelude::*;

#[derive(Default)]
pub(super) struct Bridge {
    shapes: Vec<(Path, bool)>,
    entities: Vec<Entity>,
}

impl Bridge {
    pub(super) fn clear(&mut self, world: &mut World) {
        for e in self.entities.drain(..) {
            world.despawn(e);
        }
        self.shapes.clear();
    }
    pub(super) fn sync(
        &mut self,
        world: &mut World,
        plane: Receiver,
        shadow: &Shadow,
        preview: Option<&Path>,
    ) {
        let mut next: Vec<_> = shadow.surfaces().map(|p| (p.clone(), true)).collect();
        if let Some(p) = preview.filter(|p| !next.iter().any(|(s, _)| s == *p)) {
            next.push((p.clone(), false));
        }
        if next == self.shapes {
            return;
        }
        self.clear(world);
        for (path, firm) in &next {
            if *firm {
                self.rim(world, plane, path);
                let normal = plane.across.cross(plane.along);
                let points = path
                    .0
                    .iter()
                    .flat_map(|&p| {
                        let v = plane.world(p);
                        [v, v - normal * 0.09]
                    })
                    .collect();
                self.entities.push(world.spawn((
                    Transform::default(),
                    GlobalTransform::default(),
                    RigidBodyType::Static,
                    Collider::new(ColliderShape::ConvexHull { points }),
                )));
            }
            self.draw(world, plane, path, *firm);
        }
        self.shapes = next;
    }
    fn rim(&mut self, world: &mut World, plane: Receiver, path: &Path) {
        let warm = Material {
            base_color: Vec3::new(0.13, 0.07, 0.035).extend(1.0),
            emissive: Vec3::new(1.0, 0.34, 0.11),
            emissive_intensity: 0.14,
            ..Default::default()
        };
        let end = path.0.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        for (&a, &b) in path.0.iter().zip(path.0.iter().cycle().skip(1)) {
            let from = plane.world(a);
            let to = plane.world(b);
            let delta = to - from;
            if delta.length_squared() < 1e-8 {
                continue;
            }
            let short_end =
                end < plane.max.y - 0.3 && (a.y - end).abs() < 0.01 && (b.y - end).abs() < 0.01;
            let width = if short_end { 0.055 } else { 0.023 };
            let t = Transform::from_position(from.lerp(to, 0.5) + Vec3::Y * 0.006)
                .with_rotation(Quat::from_rotation_arc(Vec3::Z, delta.normalize()))
                .with_scale(Vec3::new(width, 0.012, delta.length()));
            let mut material = warm.clone();
            if short_end {
                material.emissive_intensity = 3.0;
            }
            self.entities
                .push(world.spawn((t, GlobalTransform::from(t), Mesh::cube(), material)));
        }
    }

    fn draw(&mut self, world: &mut World, plane: Receiver, path: &Path, firm: bool) {
        let (lo, hi) = path
            .0
            .iter()
            .map(|p| p.y)
            .fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        let steps = ((hi - lo) / 0.08).ceil().max(1.0) as usize;
        let depth = (hi - lo) / steps as f32;
        let mat = Material {
            base_color: Vec3::splat(if firm { 0.018 } else { 0.035 }).extend(1.0),
            roughness: 0.98,
            ..Default::default()
        };
        for i in 0..steps {
            let y = lo + depth * (i as f32 + 0.5);
            let Some((a, b)) = span(path, y) else {
                continue;
            };
            let t = Transform::from_position(
                plane.world(Vec2::new(a.midpoint(b), y)) - Vec3::Y * 0.034,
            )
            .with_rotation(Quat::from_rotation_arc(Vec3::NEG_Z, plane.along))
            .with_scale(Vec3::new(b - a, 0.07, depth));
            self.entities.push(world.spawn((
                t,
                GlobalTransform::from(t),
                Mesh::cube(),
                mat.clone(),
            )));
        }
    }
}

fn span(path: &Path, y: f32) -> Option<(f32, f32)> {
    let mut edges = path
        .0
        .iter()
        .zip(path.0.iter().cycle().skip(1))
        .filter_map(|(a, b)| {
            if (a.y <= y) == (b.y <= y) {
                return None;
            }
            Some(a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y))
        });
    let x = edges.next()?;
    Some(edges.fold((x, x), |(low, high), v| (low.min(v), high.max(v))))
}
