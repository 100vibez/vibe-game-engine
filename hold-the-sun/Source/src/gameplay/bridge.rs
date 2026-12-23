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
    support: Option<Entity>,
    outline: super::outline::Outline,
}

impl Bridge {
    pub(super) fn is_support(&self, ground: Entity) -> bool {
        self.support == Some(ground)
    }

    pub(super) fn clear(&mut self, world: &mut World) {
        for e in self.entities.drain(..) {
            world.despawn(e);
        }
        self.support = None;
        self.shapes.clear();
        self.outline.clear(world);
    }
    pub(super) fn sync(
        &mut self,
        world: &mut World,
        plane: Receiver,
        shadow: &Shadow,
        preview: Option<&Path>,
        landing: f32,
        dt: f32,
    ) {
        let mut next: Vec<_> = shadow.surfaces().map(|p| (p.clone(), true)).collect();
        if let Some(p) = preview.filter(|p| !next.iter().any(|(s, _)| s == *p)) {
            next.push((p.clone(), false));
        }
        let closed = preview.is_none();
        if next == self.shapes {
            self.outline.animate(world, closed, dt);
            return;
        }
        let caught = self.support.is_none() && next.iter().any(|(_, firm)| *firm);
        self.clear(world);
        if caught {
            self.outline.catch();
        }
        for (path, firm) in &next {
            if *firm {
                let ground = spawn_support(world, plane, path);
                self.support = Some(ground);
                self.entities.push(ground);
            }
            self.outline.build(world, plane, path, landing);
            self.draw(world, plane, path, *firm);
        }
        self.shapes = next;
        self.outline.animate(world, closed, dt);
    }
    fn draw(&mut self, world: &mut World, plane: Receiver, path: &Path, firm: bool) {
        let (lo, hi) = path
            .0
            .iter()
            .map(|p| p.y)
            .fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        let steps = ((hi - lo) / 0.08).ceil().max(1.0) as usize;
        let depth = (hi - lo) / steps as f32;
        let mat = super::sheen::material(firm);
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

fn spawn_support(world: &mut World, plane: Receiver, path: &Path) -> Entity {
    let normal = plane.across.cross(plane.along);
    let points = path
        .0
        .iter()
        .flat_map(|&p| {
            let v = plane.world(p);
            [v, v - normal * 0.09]
        })
        .collect();
    world.spawn((
        Transform::default(),
        GlobalTransform::default(),
        RigidBodyType::Static,
        Collider::new(ColliderShape::ConvexHull { points }),
        vibe_engine::audio::Surface::new("Content/Sounds/shadow.vsurface"),
    ))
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
